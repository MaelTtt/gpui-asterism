//! `Lightbox`.

use std::{
    cell::{Cell, RefCell},
    collections::BTreeSet,
    rc::Rc,
};

use gpui_asterism::{
    AnyElement, Button, IntoElement, Modifiers, MouseButton, ParentElement as _, Role, ScrollDelta,
    ScrollEvent, TestAppContext, VisualTestContext, div, point, px, test::TestQueryExt as _,
};

use crate::common::*;

use gpui::{Bounds, Image, ImageFormat, PinchEvent, Pixels, TouchPhase, size};
use gpui_asterism::{Lightbox, LightboxMedia};

const LONG: &str = "The lake an hour after dawn, before the wind came up and the ridge that \
                        had stood in the water all night went to pieces under the first boat of \
                        the day. It took ten minutes to come back together.";

/// A viewer of photos of 400 by 200, and what it told its owner.
#[derive(Clone)]
struct Shown {
    open: Rc<Cell<bool>>,
    zoom: bool,
    captions: &'static [&'static str],
    width: Rc<Cell<u32>>,
    turned: Rc<RefCell<Vec<usize>>>,
}

impl Shown {
    fn new(captions: &'static [&'static str], zoom: bool) -> Self {
        Self {
            open: Rc::new(Cell::new(false)),
            zoom,
            captions,
            width: Rc::new(Cell::new(400)),
            turned: Rc::default(),
        }
    }

    fn build(&self) -> AnyElement {
        let svg = format!(
            "<svg xmlns='http://www.w3.org/2000/svg' width='{}' height='200'/>",
            self.width.get()
        );
        let image = std::sync::Arc::new(Image::from_bytes(ImageFormat::Svg, svg.into()));
        let (open, close, turned) = (self.open.clone(), self.open.clone(), self.turned.clone());
        let media = self.captions.iter().enumerate();
        div()
            .child(Button::new("opener", "Open").on_click(move |_, _, _| open.set(true)))
            .child(
                Lightbox::new("photos")
                    .open(self.open.get())
                    .on_open_change(move |open, _, _| close.set(*open))
                    .on_index_change(move |index, _, _| turned.borrow_mut().push(*index))
                    .has_zoom(self.zoom)
                    .media(media.map(|(n, caption)| {
                        LightboxMedia::new(image.clone(), format!("Photo {}", n + 1))
                            .caption(*caption)
                    })),
            )
            .into_any_element()
    }

    /// Mounts it and opens it with the keyboard.
    fn open(self, cx: &mut TestAppContext) -> &mut VisualTestContext {
        let cx = mount_in_root(cx, move || self.build());
        cx.update(|_, cx| cx.set_reduce_motion(true));
        activate(cx);
        press(cx, "tab");
        press(cx, "enter");
        cx.run_until_parked();
        settle(cx);
        cx
    }
}

fn photo(cx: &mut VisualTestContext) -> Bounds<Pixels> {
    settle(cx);
    cx.update(|window, _| window.find_all_by_role(Role::Image)[0].bounds())
}

fn width(cx: &mut VisualTestContext) -> f32 {
    photo(cx).size.width.into()
}

fn double_click(cx: &mut VisualTestContext, at: gpui::Point<Pixels>) {
    for click_count in [1, 2] {
        cx.simulate_event(gpui::MouseDownEvent {
            position: at,
            button: MouseButton::Left,
            click_count,
            ..Default::default()
        });
        cx.simulate_event(gpui::MouseUpEvent {
            position: at,
            button: MouseButton::Left,
            click_count,
            ..Default::default()
        });
    }
    settle(cx);
}

#[gpui::test]
fn it_opens_on_its_close_button_and_gives_focus_back(cx: &mut TestAppContext) {
    let shown = Shown::new(&[""], false);
    let open = shown.open.clone();
    let cx = shown.open(cx);
    assert!(open.get());
    assert_eq!(focused_button(cx).as_deref(), Some("Close"));
    let images = nodes_with_role(cx, "Image");
    assert_eq!(images.len(), 1, "the photo is read out: {images:?}");
    press(cx, "enter");
    settle(cx);
    assert!(!open.get(), "Enter presses the close button");
    assert_eq!(focused_button(cx).as_deref(), Some("Open"));

    press(cx, "enter");
    settle(cx);
    assert!(open.get());
    press(cx, "escape");
    assert!(!open.get(), "Escape closes it");
}

#[gpui::test]
fn a_click_beside_the_photo_closes_it(cx: &mut TestAppContext) {
    let shown = Shown::new(&["At dusk"], false);
    let open = shown.open.clone();
    let cx = shown.open(cx);
    let photo = photo(cx);
    assert_eq!(photo.size, size(px(400.0), px(200.0)), "at its own size");
    let center = photo.center();
    click(cx, center.x.into(), center.y.into());
    assert!(open.get(), "a click on the photo does not");
    let bottom = cx.update(|window, _| window.viewport_size().height);
    click(cx, center.x.into(), f32::from(bottom) - 20.0);
    assert!(open.get(), "nor one on its caption");
    click(cx, f32::from(photo.left()) - 20.0, center.y.into());
    assert!(!open.get());
}

#[gpui::test]
fn arrows_and_buttons_turn_to_the_photos_there_are(cx: &mut TestAppContext) {
    let shown = Shown::new(&["", "", ""], false);
    let turned = shown.turned.clone();
    let cx = shown.open(cx);
    press_settled(cx, "left");
    assert!(turned.borrow().is_empty(), "nothing before the first");
    press_settled(cx, "right");
    assert!(says(cx, "Photo 2, 2 of 3"), "{:?}", announced(cx));
    click_label(cx, "Next");
    click_label(cx, "Next");
    press_settled(cx, "right");
    assert_eq!(*turned.borrow(), [1, 2], "nothing after the last");
    click_label(cx, "Previous");
    assert_eq!(*turned.borrow(), [1, 2, 1]);
}

#[gpui::test]
fn right_to_left_the_left_arrow_goes_on(cx: &mut TestAppContext) {
    let shown = Shown::new(&["", ""], false);
    let turned = shown.turned.clone();
    let cx = shown.open(cx);
    cx.update(|window, cx| {
        gpui_asterism::base::LayoutDirection::Rtl.set_global(cx);
        window.refresh();
    });
    settle(cx);
    let (next, _) = center_of(cx, "Next");
    let (previous, _) = center_of(cx, "Previous");
    assert!(next < previous, "the next button is on the left");
    press_settled(cx, "left");
    press_settled(cx, "right");
    assert_eq!(*turned.borrow(), [1, 0]);
}

#[gpui::test]
fn tab_goes_through_it_in_reading_order(cx: &mut TestAppContext) {
    let shown = Shown::new(&["", LONG, ""], true);
    let cx = shown.open(cx);
    press_settled(cx, "right");
    let mut order = Vec::new();
    for _ in 0..6 {
        order.push(focused_button(cx).unwrap_or_default());
        press_settled(cx, "tab");
    }
    let expected = ["Close", "Previous", "Zoom", "more", "Next", "Close"];
    assert_eq!(order, expected);
}

#[gpui::test]
fn the_keyboard_zooms_and_pans(cx: &mut TestAppContext) {
    let cx = Shown::new(&["", ""], true).open(cx);
    let fitted = photo(cx);
    press(cx, "+");
    assert_eq!(width(cx), 800.0);
    let said = "Zoomed in, use arrow keys to pan";
    assert!(says(cx, said), "{:?}", announced(cx));
    press(cx, "+");
    assert_eq!(width(cx), 800.0, "it zooms once");
    press(cx, "-");
    assert_eq!(photo(cx), fitted);
    assert!(says(cx, "Zoomed out"), "{:?}", announced(cx));

    // Close, then the photo.
    press_settled(cx, "tab");
    press_settled(cx, "enter");
    assert_eq!(width(cx), 800.0);
    press(cx, "0");
    assert_eq!(photo(cx), fitted);
    press_settled(cx, "right");
    press(cx, "+");
    press_settled(cx, "right");
    assert_eq!(width(cx), 800.0, "an arrow pans rather than turn");
}

#[gpui::test]
fn another_photo_in_its_place_starts_unzoomed(cx: &mut TestAppContext) {
    let shown = Shown::new(&["Dusk"], true);
    let photo_width = shown.width.clone();
    let cx = shown.open(cx);
    press(cx, "+");
    assert_eq!(width(cx), 800.0);
    photo_width.set(300);
    settle(cx);
    cx.run_until_parked();
    assert_eq!(width(cx), 300.0);
}

#[gpui::test]
fn the_pointer_zooms_at_a_point_and_drags(cx: &mut TestAppContext) {
    let shown = Shown::new(&[""], true);
    let open = shown.open.clone();
    let cx = shown.open(cx);
    // A small window, so that a zoomed photo passes its edges.
    cx.simulate_resize(size(px(500.0), px(300.0)));
    let fitted = photo(cx);
    let at = fitted.center() + point(px(60.0), px(20.0));
    double_click(cx, at);
    let zoomed = photo(cx);
    assert_eq!(zoomed.size, size(px(800.0), px(400.0)));
    assert_eq!(zoomed.center(), fitted.center() - point(px(60.0), px(20.0)));

    drag(cx, (250.0, 150.0), (280.0, 160.0));
    assert_eq!(photo(cx).origin, zoomed.origin + point(px(30.0), px(10.0)));
    drag(cx, (100.0, 150.0), (480.0, 150.0));
    assert_eq!(photo(cx).left(), px(0.0), "it stops at its edge");
    assert!(open.get(), "a drag is no click");
    double_click(cx, point(px(250.0), px(150.0)));
    assert_eq!(photo(cx), fitted);
}

#[gpui::test]
fn the_wheel_and_a_pinch_zoom_under_the_pointer(cx: &mut TestAppContext) {
    let cx = Shown::new(&[""], true).open(cx);
    let fitted = photo(cx);
    let position = fitted.center();
    let scroll = |cx: &mut VisualTestContext, y: f32, modifiers: Modifiers| {
        cx.simulate_event(ScrollEvent {
            position,
            delta: ScrollDelta::Pixels(point(px(0.0), px(y))),
            modifiers,
            ..Default::default()
        });
        width(cx)
    };
    assert_eq!(scroll(cx, 50.0, Modifiers::default()), 400.0);
    let zoomed = scroll(cx, 50.0, Modifiers::control());
    assert!((zoomed - 400.0 * 0.5_f32.exp()).abs() < 1.0, "{zoomed}");
    // Its edges are on device pixels.
    let moved = photo(cx).center() - position;
    assert!(moved.x.abs() < px(0.5) && moved.y.abs() < px(0.5));
    assert_eq!(scroll(cx, -500.0, Modifiers::control()), 400.0);

    let pinch = |cx: &mut VisualTestContext, delta: f32, phase: TouchPhase| {
        cx.simulate_event(PinchEvent {
            position,
            delta,
            modifiers: Modifiers::default(),
            phase,
        });
        width(cx)
    };
    pinch(cx, 0.0, TouchPhase::Started);
    let zoomed = [
        pinch(cx, 0.5, TouchPhase::Moved),
        pinch(cx, 0.0, TouchPhase::Ended),
    ];
    assert!(zoomed.iter().all(|w| (w - 600.0).abs() < 1.0), "{zoomed:?}");
    pinch(cx, 0.0, TouchPhase::Started);
    let under = pinch(cx, -0.6, TouchPhase::Moved);
    assert!(under < 400.0, "it gives way past the limit: {under}");
    assert_eq!(pinch(cx, 0.0, TouchPhase::Ended), 400.0, "and comes back");
}

#[gpui::test]
fn without_zoom_the_photo_stays(cx: &mut TestAppContext) {
    let cx = Shown::new(&[""], false).open(cx);
    press(cx, "+");
    let center = photo(cx).center();
    double_click(cx, center);
    assert_eq!(width(cx), 400.0);
}

#[gpui::test]
fn a_long_caption_opens_and_closes(cx: &mut TestAppContext) {
    let cx = Shown::new(&[LONG, "Short"], false).open(cx);
    let buttons = |cx: &mut VisualTestContext| -> BTreeSet<String> {
        shown_buttons(cx).into_iter().collect()
    };
    assert!(buttons(cx).contains("more"));
    click_label(cx, "more");
    assert!(buttons(cx).contains("less"));
    click_label(cx, "less");
    assert!(buttons(cx).contains("more"));
    click_label(cx, "more");
    press_settled(cx, "right");
    // The link had focus, and is gone.
    cx.update(|window, cx| window.simulate_next_frame(cx));
    assert!(!buttons(cx).contains("less"), "a short one has no link");
    press_settled(cx, "left");
    assert!(buttons(cx).contains("more"), "it is closed again");
}

#[gpui::test]
fn content_of_its_own_takes_the_clicks_on_it(cx: &mut TestAppContext) {
    let (open, plays) = (Rc::new(Cell::new(true)), Rc::new(Cell::new(0)));
    let cx = mount_in_root(cx, {
        let (open, plays) = (open.clone(), plays.clone());
        move || {
            let (close, plays) = (open.clone(), plays.clone());
            Lightbox::new("film")
                .open(open.get())
                .on_open_change(move |open, _, _| close.set(*open))
                .has_zoom(true)
                .media([LightboxMedia::content("A film", move |_, _| {
                    let plays = plays.clone();
                    Button::new("play", "Play")
                        .on_click(move |_, _, _| plays.set(plays.get() + 1))
                        .into_any_element()
                })])
                .into_any_element()
        }
    });
    activate(cx);
    settle(cx);
    click_label(cx, "Play");
    assert_eq!((plays.get(), open.get()), (1, true));
    click(cx, 40.0, 300.0);
    assert!(!open.get());
}

#[gpui::test]
fn with_nothing_to_show_it_stays_closed(cx: &mut TestAppContext) {
    let cx = Shown::new(&[], false).open(cx);
    assert_eq!(shown_buttons(cx), ["Open"]);
}
