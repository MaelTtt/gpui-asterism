//! Opens a window where it was left. It needs only GPUI: copy this file into
//! an app that wants it.

use std::{
    cell::RefCell,
    fmt::{self, Display, Formatter},
    rc::Rc,
    str::FromStr,
    time::Duration,
};

use gpui_asterism::{
    App, AppContext as _, Bounds, Context, Entity, Pixels, PlatformDisplay, Subscription, Task,
    Window, WindowBounds, WindowOptions, point, px, size,
};

/// How long a window rests before its placement is reported: a drag or an
/// animated maximize moves it many times.
const SETTLE: Duration = Duration::from_millis(500);

/// Where a window sits, to open it there the next time: its size, position,
/// display, and whether it was maximized or full screen.
///
/// Turn it into text with `to_string` to save it, and back with `parse`.
///
/// Wayland never tells an app where its windows are and places them itself,
/// so there only the size and the maximized state come back.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct WindowPlacement {
    /// The state, with the bounds the window has when it is neither
    /// maximized nor full screen.
    pub bounds: WindowBounds,
    /// The display's identifier, stable between runs. Bounds count from it on
    /// macOS.
    pub display: Option<String>,
}

impl WindowPlacement {
    /// Where `window` is now. macOS and X11 report a maximized window's own
    /// bounds rather than the ones it returns to;
    /// [`observe`](Self::observe) remembers those.
    #[must_use]
    pub(crate) fn of(window: &Window, cx: &App) -> Self {
        Self {
            bounds: window.inner_window_bounds(),
            display: window
                .display(cx)
                .and_then(|display| display_name(&*display)),
        }
    }

    /// `options` opening a window here, moved and shrunk where needed to fit
    /// the displays connected now. A window whose display is gone opens
    /// centered on the main one.
    #[must_use]
    pub(crate) fn apply(&self, options: WindowOptions, cx: &App) -> WindowOptions {
        let displays = cx.displays();
        let own = displays
            .iter()
            .find(|display| self.display.is_some() && display_name(&***display) == self.display);
        let display = own.cloned().or_else(|| cx.primary_display());
        let bounds = self.bounds.get_bounds();
        let bounds = match &display {
            Some(display) => {
                let room = display.visible_bounds();
                let least = options.window_min_size.unwrap_or_default();
                let fitted = Bounds::new(
                    bounds.origin,
                    size(
                        bounds.size.width.min(room.size.width).max(least.width),
                        bounds.size.height.min(room.size.height).max(least.height),
                    ),
                );
                if own.is_some() {
                    kept_inside(fitted, room)
                } else {
                    Bounds::centered_at(room.center(), fitted.size)
                }
            }
            None => bounds,
        };
        WindowOptions {
            window_bounds: Some(with_bounds(self.bounds, bounds)),
            display_id: display.map(|display| display.id()).or(options.display_id),
            ..options
        }
    }

    /// Calls `save` with the window's placement each time it has moved,
    /// changed size or been maximized and then rested for half a second, and
    /// as it closes or the app quits with a change not yet reported.
    pub(crate) fn observe(
        window: &mut Window,
        cx: &mut App,
        save: impl Fn(&WindowPlacement, &mut App) + 'static,
    ) {
        let id = window.window_handle().window_id();
        let placement = Self::of(window, cx);
        let kept: Rc<RefCell<Option<Entity<Tracker>>>> = Rc::default();
        let tracker = cx.new(|cx| Tracker {
            normal: placement.bounds.get_bounds(),
            unsaved: None,
            settle: None,
            save: Rc::new(save),
            _subscriptions: [
                cx.observe_window_bounds(window, Tracker::moved),
                cx.on_app_quit(|this: &mut Tracker, cx| {
                    this.flush(cx);
                    async {}
                }),
                {
                    let kept = kept.clone();
                    cx.on_window_closed(move |cx, closed| {
                        if closed == id
                            && let Some(tracker) = kept.borrow_mut().take()
                        {
                            tracker.update(cx, |tracker, cx| tracker.flush(cx));
                        }
                    })
                },
            ],
        });
        *kept.borrow_mut() = Some(tracker);
    }
}

/// `state` with other bounds.
fn with_bounds(state: WindowBounds, bounds: Bounds<Pixels>) -> WindowBounds {
    match state {
        WindowBounds::Windowed(_) => WindowBounds::Windowed(bounds),
        WindowBounds::Maximized(_) => WindowBounds::Maximized(bounds),
        WindowBounds::Fullscreen(_) => WindowBounds::Fullscreen(bounds),
    }
}

fn display_name(display: &dyn PlatformDisplay) -> Option<String> {
    display.uuid().ok().map(|uuid| uuid.to_string())
}

/// `bounds` moved into `room`, its top-left corner winning where it does not
/// fit.
fn kept_inside(bounds: Bounds<Pixels>, room: Bounds<Pixels>) -> Bounds<Pixels> {
    let origin = point(
        bounds
            .origin
            .x
            .min(room.right() - bounds.size.width)
            .max(room.left()),
        bounds
            .origin
            .y
            .min(room.bottom() - bounds.size.height)
            .max(room.top()),
    );
    Bounds::new(origin, bounds.size)
}

type Save = Rc<dyn Fn(&WindowPlacement, &mut App)>;

/// Follows one window until it closes.
struct Tracker {
    /// The window's bounds when it last rested neither maximized nor full
    /// screen.
    normal: Bounds<Pixels>,
    unsaved: Option<WindowPlacement>,
    settle: Option<Task<()>>,
    save: Save,
    _subscriptions: [Subscription; 3],
}

impl Tracker {
    fn moved(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.unsaved = Some(WindowPlacement::of(window, cx));
        self.settle = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(SETTLE).await;
            this.update_in(cx, |this, window, cx| {
                // X11 can report a maximized window's size before its state.
                this.unsaved = Some(WindowPlacement::of(window, cx));
                this.flush(cx);
            })
            .ok();
        }));
    }

    fn flush(&mut self, cx: &mut Context<'_, Self>) {
        let Some(mut placement) = self.unsaved.take() else {
            return;
        };
        match placement.bounds {
            WindowBounds::Windowed(bounds) => self.normal = bounds,
            state => placement.bounds = with_bounds(state, self.normal),
        }
        let save = self.save.clone();
        save(&placement, cx);
    }
}

/// As `windowed 100,80 1280x860`, then the display's identifier if known.
impl Display for WindowPlacement {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let state = match self.bounds {
            WindowBounds::Windowed(_) => "windowed",
            WindowBounds::Maximized(_) => "maximized",
            WindowBounds::Fullscreen(_) => "fullscreen",
        };
        let Bounds { origin, size } = self.bounds.get_bounds();
        write!(
            f,
            "{state} {},{} {}x{}",
            f32::from(origin.x),
            f32::from(origin.y),
            f32::from(size.width),
            f32::from(size.height)
        )?;
        match &self.display {
            Some(display) => write!(f, " {display}"),
            None => Ok(()),
        }
    }
}

/// The text is not a [`WindowPlacement`]'s.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct WindowPlacementError;

impl Display for WindowPlacementError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("not a window placement, such as \"windowed 100,80 1280x860\"")
    }
}

impl std::error::Error for WindowPlacementError {}

impl FromStr for WindowPlacement {
    type Err = WindowPlacementError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let mut words = text.split_whitespace();
        let mut word = || words.next().ok_or(WindowPlacementError);
        let state = match word()? {
            "windowed" => WindowBounds::Windowed,
            "maximized" => WindowBounds::Maximized,
            "fullscreen" => WindowBounds::Fullscreen,
            _ => return Err(WindowPlacementError),
        };
        let (x, y) = pair(word()?, ',')?;
        let (width, height) = pair(word()?, 'x')?;
        if width < 1.0 || height < 1.0 {
            return Err(WindowPlacementError);
        }
        let display = words.next().map(str::to_owned);
        if words.next().is_some() {
            return Err(WindowPlacementError);
        }
        Ok(Self {
            bounds: state(Bounds::new(
                point(px(x), px(y)),
                size(px(width), px(height)),
            )),
            display,
        })
    }
}

fn pair(text: &str, separator: char) -> Result<(f32, f32), WindowPlacementError> {
    let number = |text: &str| {
        text.parse::<f32>()
            .ok()
            .filter(|number| number.is_finite())
            .ok_or(WindowPlacementError)
    };
    let (first, second) = text.split_once(separator).ok_or(WindowPlacementError)?;
    Ok((number(first)?, number(second)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_asterism::{Empty, TestAppContext};

    fn bounds(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
    }

    #[gpui::test]
    fn a_window_placement_reports_once_the_window_rests(cx: &mut TestAppContext) {
        let saved: Rc<RefCell<Vec<WindowPlacement>>> = Rc::default();
        let (_, cx) = cx.add_window_view(|_, _| Empty);
        cx.update({
            let saved = saved.clone();
            |window, cx| {
                WindowPlacement::observe(window, cx, move |placement, _| {
                    saved.borrow_mut().push(placement.clone());
                });
            }
        });
        for width in [500.0, 600.0, 700.0] {
            cx.simulate_resize(size(px(width), px(400.0)));
        }
        assert!(saved.borrow().is_empty());
        cx.executor().advance_clock(Duration::from_millis(600));
        cx.run_until_parked();
        let widths = |saved: &[WindowPlacement]| -> Vec<f32> {
            saved
                .iter()
                .map(|placement| placement.bounds.get_bounds().size.width.into())
                .collect()
        };
        assert_eq!(widths(&saved.borrow()), [700.0]);

        // A change just before the window closes is not lost.
        cx.simulate_resize(size(px(800.0), px(400.0)));
        cx.update(|window, _| window.remove_window());
        cx.run_until_parked();
        assert_eq!(widths(&saved.borrow()), [700.0, 800.0]);
    }

    #[gpui::test]
    fn a_window_placement_fits_the_displays_there_are(cx: &mut TestAppContext) {
        cx.update(|cx| {
            // The test display is 1920 by 1080.
            let display = cx.primary_display().unwrap();
            let mut placement = WindowPlacement {
                bounds: WindowBounds::Maximized(bounds(1700.0, 100.0, 800.0, 2000.0)),
                display: Some(display.uuid().unwrap().to_string()),
            };
            let options = placement.apply(WindowOptions::default(), cx);
            assert_eq!(options.display_id, Some(display.id()));
            assert_eq!(
                options.window_bounds,
                Some(WindowBounds::Maximized(bounds(1120.0, 0.0, 800.0, 1080.0)))
            );
            // Its display is gone: centered on the main one.
            placement.display = Some("unplugged".to_owned());
            let options = placement.apply(WindowOptions::default(), cx);
            assert_eq!(
                options.window_bounds,
                Some(WindowBounds::Maximized(bounds(560.0, 0.0, 800.0, 1080.0)))
            );
        });
    }

    #[test]
    fn placements_read_back_from_their_text() {
        for state in [
            WindowBounds::Windowed,
            WindowBounds::Maximized,
            WindowBounds::Fullscreen,
        ] {
            for display in [None, Some("a-display".to_owned())] {
                let placement = WindowPlacement {
                    bounds: state(bounds(-10.5, 20.0, 800.0, 600.25)),
                    display,
                };
                assert_eq!(placement.to_string().parse(), Ok(placement));
            }
        }
    }

    #[test]
    fn other_text_is_refused() {
        for text in [
            "",
            "windowed",
            "windowed 1,2",
            "floating 1,2 3x4",
            "windowed 1,2 0x4",
            "windowed 1,2 NaNx4",
            "windowed 1,inf 3x4",
            "windowed 1,2 3x4 display more",
        ] {
            assert_eq!(
                text.parse::<WindowPlacement>(),
                Err(WindowPlacementError),
                "{text:?}"
            );
        }
    }

    #[test]
    fn windows_stay_on_their_display() {
        let room = bounds(0.0, 30.0, 1000.0, 770.0);
        let kept = |x, y, w, h| kept_inside(bounds(x, y, w, h), room);
        assert_eq!(kept(100.0, 50.0, 400.0, 300.0).origin.x, px(100.0));
        assert_eq!(
            kept(900.0, 700.0, 400.0, 300.0),
            bounds(600.0, 500.0, 400.0, 300.0)
        );
        assert_eq!(
            kept(-50.0, 0.0, 400.0, 300.0),
            bounds(0.0, 30.0, 400.0, 300.0)
        );
        assert_eq!(
            kept(10.0, 40.0, 1200.0, 900.0),
            bounds(0.0, 30.0, 1200.0, 900.0)
        );
    }
}
