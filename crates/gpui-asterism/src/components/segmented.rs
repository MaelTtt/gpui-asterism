//! Astryx's `SegmentedControl`: segments on a neutral track, one selected.

use std::{cell::Cell, rc::Rc, time::Instant};

use asterism_tokens::{Color, Component, Property, Tokens, TypeStyle};
use gpui::{
    AnyElement, App, Axis, Bounds, ElementId, Entity, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement as _, Pixels, Refineable as _, RenderOnce, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, canvas, fill, point,
    prelude::FluentBuilder as _, px, size,
};

use crate::mirror::{self, div};

use super::{
    AstryxValue as _, ElementSize, astryx_values, drop_shadows,
    focus::{ControlFocus, is_focus_visible},
    keyboard_hint::KeyboardHint,
    nested_press::keep_presses,
    one_stop::OWN_ARROWS,
    padding_box, paint_outside,
    radio_keys::horizontal_radio_keys,
    tooltip::Tooltip,
    truncate::truncated_line,
};
use crate::{
    AsterismStyled as _,
    container::current_size,
    fade::{Fade, shown},
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _, shadows},
};

type ChangeHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// How a [`SegmentedControl`] sizes its segments, as in Astryx.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SegmentedControlLayout {
    /// The control and each segment hug their content, capped at the
    /// container's width; labels then shrink and end with an ellipsis.
    #[default]
    Hug,
    /// The segments share the container's width equally.
    Fill,
}

astryx_values!(SegmentedControlLayout { Hug => "hug", Fill => "fill" });

/// One segment of a [`SegmentedControl`]: a value, its label, and an
/// optional icon before the label.
pub struct SegmentedControlItem {
    value: SharedString,
    label: SharedString,
    label_hidden: bool,
    icon: Option<AnyElement>,
    disabled: bool,
}

impl SegmentedControlItem {
    /// A segment; `value` is what [`SegmentedControl::on_change`] reports,
    /// `label` is shown on the segment and is its accessible name.
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            label_hidden: false,
            icon: None,
            disabled: false,
        }
    }

    /// Drawn before the label in a box of the control's icon size (14, 16
    /// or 18 pixels for `sm`, `md`, `lg`), centered. It inherits the
    /// segment's text color, already faded in a disabled control, as
    /// Astryx's `currentColor` icons do.
    #[must_use]
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    /// Draw only the icon; the label stays the accessible name.
    #[must_use]
    pub fn label_hidden(mut self, hidden: bool) -> Self {
        self.label_hidden = hidden;
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// An Astryx segmented control: a row of segments on a neutral track, at
/// most one selected, for picking one of a few values (a view mode, a time
/// range). It has radio group semantics; the label names the group and is
/// not drawn.
///
/// Controlled: `on_change` reports the value of the segment picked; store it
/// and pass it back through [`SegmentedControl::value`] on the next render.
/// The selected surface then slides to its new segment on the theme's motion
/// tokens, or moves at once under reduced motion.
///
/// ```no_run
/// # use gpui_asterism::*;
/// SegmentedControl::new("view", "View")
///     .value("week")
///     .item(SegmentedControlItem::new("day", "Day"))
///     .item(SegmentedControlItem::new("week", "Week"))
///     .on_change(|value, _, _| println!("{value}"));
/// ```
#[derive(IntoElement)]
pub struct SegmentedControl {
    id: ElementId,
    label: SharedString,
    value: Option<SharedString>,
    items: Vec<SegmentedControlItem>,
    size: Option<ElementSize>,
    layout: SegmentedControlLayout,
    disabled: bool,
    disabled_message: Option<SharedString>,
    on_change: Option<ChangeHandler>,
    style: StyleRefinement,
}

impl SegmentedControl {
    /// A segmented control; `label` names it for assistive technology.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value: None,
            items: Vec::new(),
            size: None,
            layout: SegmentedControlLayout::default(),
            disabled: false,
            disabled_message: None,
            on_change: None,
            style: StyleRefinement::default(),
        }
    }

    /// The selected segment's value. With none, or a value no segment has,
    /// nothing is selected.
    #[must_use]
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }

    #[must_use]
    pub fn item(mut self, item: SegmentedControlItem) -> Self {
        self.items.push(item);
        self
    }

    #[must_use]
    pub fn items(mut self, items: impl IntoIterator<Item = SegmentedControlItem>) -> Self {
        self.items.extend(items);
        self
    }

    #[must_use]
    pub fn size(mut self, size: ElementSize) -> Self {
        self.size = Some(size);
        self
    }

    #[must_use]
    pub fn layout(mut self, layout: SegmentedControlLayout) -> Self {
        self.layout = layout;
        self
    }

    /// Disable every segment and fade the control.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Why the control is disabled: a disabled control shows it in a tooltip
    /// above it on hover.
    #[must_use]
    pub fn disabled_message(mut self, message: impl Into<SharedString>) -> Self {
        self.disabled_message = Some(message.into());
        self
    }

    /// Called with the value of the segment picked, by reference so
    /// `cx.listener` fits. Picking the selected segment does not call it.
    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl Styled for SegmentedControl {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// What a control keeps across frames to slide its selected surface.
#[derive(Default)]
struct SelectionMotion {
    /// The value it last drew selected.
    shown: Option<SharedString>,
    slide: Option<Slide>,
    /// Each segment's box relative to the segment row, from the last
    /// prepaint, in item order.
    boxes: Vec<Bounds<Pixels>>,
}

struct Slide {
    /// The value selected before, whose label color eases back.
    previous: SharedString,
    /// Where the lens starts, relative to the segment row.
    from: Bounds<Pixels>,
    started: Instant,
}

/// The slide drawn this frame.
struct Sliding {
    previous: SharedString,
    from: Bounds<Pixels>,
    /// Eased, 0 at the start and 1 at rest.
    progress: f32,
}

impl RenderOnce for SegmentedControl {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let size = self.size.or_else(|| current_size(cx)).unwrap_or_default();
        let size_name = size.astryx_name();
        let track_props = [("size", size_name)];
        let track = t.component(Component::SegmentedControl, &track_props);
        let padding = track.edges(Property::Padding).unwrap_or([t.space.s0_5; 4]);
        let track_corners = track
            .edges(Property::BorderRadius)
            .unwrap_or([t.radius.element; 4]);
        // Segments are concentric with the track: its radius less its
        // padding. Astryx's theme compiler copies a theme's track radius and
        // padding into the variables it subtracts.
        let radius = (track_corners[0] - padding[0]).max(0.0);
        let (type_style, pad_inline, icon_size) = match size {
            ElementSize::Sm => (t.text.supporting, t.space.s2, 14.0),
            ElementSize::Md => (t.text.label, t.space.s3, 16.0),
            ElementSize::Lg => (t.text.label, t.space.s3, 18.0),
        };
        let selected = self
            .items
            .iter()
            .position(|item| self.value.as_ref() == Some(&item.value));
        // Astryx moves the selection at once under reduced motion when a
        // mouse or a key changes it, and a disabled control draws no lens.
        let animate = !self.disabled && !cx.reduce_motion();

        let motion_id = ElementId::Name(format!("{}-motion", self.id).into());
        let motion = window.use_keyed_state(motion_id, cx, |_, _| SelectionMotion::default());
        // The executor's clock, which tests can advance.
        let now = cx.background_executor().now();
        let duration = t.motion.duration.fast.as_secs_f32();
        let ease = t.motion.ease.standard;
        let elapsed = |started: Instant| {
            if duration > 0.0 {
                ((now - started).as_secs_f32() / duration).min(1.0)
            } else {
                1.0
            }
        };
        let items = &self.items;
        let value = self.value.clone();
        let sliding = motion.update(cx, |m, _| {
            if m.shown != value {
                let old = core::mem::replace(&mut m.shown, value);
                let from = old
                    .as_ref()
                    .filter(|_| animate && selected.is_some())
                    .and_then(|old| {
                        let index = items.iter().position(|item| &item.value == old)?;
                        let at = *m.boxes.get(index)?;
                        // A change mid-slide starts from where the lens is.
                        Some(match &m.slide {
                            Some(s) => lerp(s.from, at, ease.ease(elapsed(s.started))),
                            None => at,
                        })
                    });
                m.slide = from.zip(old).map(|(from, previous)| Slide {
                    previous,
                    from,
                    started: now,
                });
            }
            if !animate || m.slide.as_ref().is_some_and(|s| elapsed(s.started) >= 1.0) {
                m.slide = None;
            }
            m.slide.as_ref().map(|s| Sliding {
                previous: s.previous.clone(),
                from: s.from,
                progress: ease.ease(elapsed(s.started)),
            })
        });
        if sliding.is_some() {
            window.request_animation_frame();
        }

        // The tokens inside a segment: a theme recolors its text by state.
        let segment_tokens = |is_selected: bool, disabled: bool, cx: &App| {
            let mut props = vec![("size", size_name)];
            if is_selected {
                props.push(("selected", "selected"));
            }
            if disabled {
                props.push(("disabled", "disabled"));
            }
            let scoped = scoped_tokens(&t, Component::SegmentedControlItem, &props, cx);
            let themed = t.component(Component::SegmentedControlItem, &props);
            (
                scoped,
                themed.length(Property::Height),
                themed.shadow(Property::BoxShadow),
            )
        };
        let label_color = |tokens: &Tokens, is_selected: bool, disabled: bool| {
            let c = &tokens.color;
            if disabled {
                c.text_disabled
            } else if is_selected {
                c.text_primary
            } else {
                c.text_secondary
            }
        };

        let fade = self.disabled.then(|| Fade::new(0.5, cx));
        let track = t.color.neutral;
        let has_label = self.items.iter().any(|item| !item.label_hidden);
        let count = self.items.len();
        let fill_layout = self.layout == SegmentedControlLayout::Fill;
        let focuses: Vec<ControlFocus> = self
            .items
            .iter()
            .map(|item| {
                let id = ElementId::Name(format!("{}-{}", self.id, item.value).into());
                ControlFocus::new(&id, self.disabled || item.disabled, window, cx)
            })
            .collect();
        let focused = focuses
            .iter()
            .position(|focus| focus.handle.is_focused(window));
        let hint = KeyboardHint::new(
            &self.id,
            !self.disabled,
            focused.is_some(),
            focused.is_some_and(|i| is_focus_visible(&focuses[i].handle, window)),
            window,
            cx,
        );
        let keys = {
            let values: Vec<SharedString> = self.items.iter().map(|i| i.value.clone()).collect();
            let handles = self.items.iter().zip(&focuses).map(|(item, focus)| {
                let enabled = !self.disabled && !item.disabled;
                enabled.then(|| focus.handle.clone())
            });
            let on_change = self.on_change.clone();
            horizontal_radio_keys(handles.collect(), selected, move |index, window, cx| {
                if let Some(on_change) = &on_change {
                    on_change(&values[index], window, cx);
                }
            })
        };
        // The segment a press began on: the one it ends on is picked.
        let press = window
            .use_keyed_state((self.id.clone(), "press"), cx, |_, _| {
                Rc::new(Cell::new(None::<usize>))
            })
            .read(cx)
            .clone();
        let mut lens = None;
        let disabled_reason = self.disabled_message.clone().filter(|_| self.disabled);
        let segments: Vec<AnyElement> = self
            .items
            .into_iter()
            .zip(focuses)
            .enumerate()
            .map(|(i, (item, focus))| {
                let is_selected = selected == Some(i);
                let disabled = self.disabled || item.disabled;
                let (scoped, themed_height, themed_shadow) =
                    segment_tokens(is_selected, disabled, cx);
                let row_t = scoped.clone().unwrap_or_else(|| t.clone());
                let mut color = label_color(&row_t, is_selected, disabled);
                // Labels ease to their new color on the slide's clock, as
                // Astryx's color transition does.
                if let Some(s) = sliding.as_ref().filter(|_| !disabled) {
                    let was_selected = if is_selected {
                        Some(false)
                    } else {
                        (item.value == s.previous).then_some(true)
                    };
                    if let Some(was) = was_selected {
                        let before = segment_tokens(was, false, cx)
                            .0
                            .unwrap_or_else(|| t.clone());
                        color = label_color(&before, was, false).mix(color, s.progress);
                    }
                }
                // Astryx fades the whole control; GPUI paints what that shows.
                let surface = shown(fade, row_t.color.background_surface, track);
                let color = shown(fade, color, if is_selected { surface } else { track });
                let mut surface_shadows = shadows(themed_shadow.unwrap_or(row_t.shadow.low));
                if let Some(fade) = fade {
                    for shadow in &mut surface_shadows {
                        shadow.color.a *= fade.opacity;
                    }
                }
                if is_selected && let Some(s) = &sliding {
                    lens = Some(Lens {
                        from: s.from,
                        progress: s.progress,
                        index: i,
                        surface,
                        shadows: surface_shadows.clone(),
                    });
                }
                let paints_surface = is_selected && sliding.is_none();
                let (inset, outset): (Vec<_>, Vec<_>) =
                    surface_shadows.into_iter().partition(|s| s.inset);
                // `max(<height>, 1lh)`, in Astryx and in a theme's height:
                // a label line taller than the size grows the segment.
                let height = themed_height
                    .unwrap_or_else(|| size.element(&t) - 4.0)
                    .max(type_style.line_height());
                let weight = if is_selected {
                    t.font.weight.semibold
                } else {
                    t.font.weight.medium
                };
                let (hover, pressed) = (row_t.color.overlay_hover, row_t.color.overlay_pressed);
                let id = ElementId::Name(format!("{}-{}", self.id, item.value).into());
                let on_change = self.on_change.clone();
                let value = item.value;
                let corners = [radius; 4];
                let segment = mirror::Radio::new(id)
                    .checked(is_selected)
                    .disabled(disabled)
                    .track_focus(&focus.handle)
                    .accessibility_label(item.label.clone())
                    // Astryx describes the group and each segment with it.
                    .when_some(disabled_reason.clone(), |this, reason| {
                        this.aria_description(reason)
                    })
                    .set_position(i + 1, count)
                    .when(disabled, keep_presses)
                    .relative()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(t.space.s1))
                    .px(px(pad_inline))
                    .h(px(height))
                    .min_w_0()
                    .when(fill_layout, |this| this.flex_1())
                    .when(item.label_hidden, |this| this.flex_shrink_0())
                    .rounded(px(radius))
                    .whitespace_nowrap()
                    .type_style(&TypeStyle {
                        weight,
                        ..type_style
                    })
                    .text_color(color.hsla())
                    .when(paints_surface, |this| {
                        this.bg(surface.hsla())
                            .when(!outset.is_empty(), |this| {
                                this.child(drop_shadows(outset, corners, 0.0))
                            })
                            .when(!inset.is_empty(), |this| {
                                this.child(padding_box(0.0, corners).shadow(inset))
                            })
                    })
                    // The shared hover and pressed overlays, only where a
                    // press changes the selection.
                    .when(!disabled, |this| this.cursor_pointer())
                    .when(!is_selected && !disabled, |this| {
                        this.hover(move |s| s.bg(hover.hsla()))
                            .active(move |s| s.bg(pressed.hsla()))
                    })
                    .on_mouse_down(MouseButton::Left, {
                        let press = press.clone();
                        move |_, _, _| press.set(Some(i))
                    })
                    .when_some(on_change, |this, on_change| {
                        let (press, handle) = (press.clone(), focus.handle.clone());
                        let (lifted, picked) = (on_change.clone(), value.clone());
                        this.on_change(move |_, _, window, cx| on_change(&value, window, cx))
                            // A press that ends where it began is a click.
                            .on_mouse_up(MouseButton::Left, move |_, window, cx| {
                                let slid = press.take().is_some_and(|began| began != i);
                                if slid && !disabled {
                                    window.focus(&handle, cx);
                                    if !is_selected {
                                        lifted(&picked, window, cx);
                                    }
                                }
                            })
                    })
                    .when_some(item.icon, |this, icon| {
                        this.child(
                            div()
                                .flex()
                                .flex_none()
                                .items_center()
                                .justify_center()
                                .size(px(icon_size))
                                .child(icon),
                        )
                    })
                    .when(!item.label_hidden, |this| {
                        this.child(
                            div()
                                .min_w_0()
                                .overflow_hidden()
                                .child(truncated_line(item.label).own_direction()),
                        )
                    })
                    .children(focus.ring(&t, t.focus.outline_color, radius, 0.0))
                    .when(focused == Some(i), |this| this.child(hint.measure()));
                scope(scoped, segment)
            })
            .collect();

        let measured = motion.clone();
        let row = div()
            .relative()
            .flex()
            .items_center()
            .gap(px(t.space.s0_5))
            .min_w_0()
            .when(fill_layout, |this| this.flex_1())
            .when(animate, |this| {
                this.child(lens_layer(lens, radius, motion))
                    .on_children_prepainted(move |bounds, _, cx| {
                        let Some((layer, segments)) = bounds.split_first() else {
                            return;
                        };
                        let origin = layer.origin;
                        measured.update(cx, |m, _| {
                            m.boxes.clear();
                            m.boxes.extend(
                                segments
                                    .iter()
                                    .map(|b| Bounds::new(b.origin - origin, b.size)),
                            );
                        });
                    })
            })
            .children(segments);

        let [top, right, bottom, left] = padding;
        let style = self.style;
        let hint_layer = hint.element(Axis::Horizontal, window, cx);
        let message = self
            .disabled_message
            .filter(|_| self.disabled)
            .map(|message| {
                (
                    ElementId::Name(format!("{}-disabled-message", self.id).into()),
                    message,
                )
            });
        let sizing = if fill_layout {
            StyleRefinement::default().w_full()
        } else if has_label {
            // Icon-only segments cannot shrink, so only a control with a
            // label to truncate is capped.
            StyleRefinement::default().max_w_full().min_w_0()
        } else {
            StyleRefinement::default()
        };
        let control = mirror::RadioGroup::new(self.id)
            .axis(Axis::Horizontal)
            .aria_label(self.label)
            .when_some(disabled_reason, |this, reason| {
                this.aria_description(reason)
            })
            .key_context(OWN_ARROWS)
            .capture_key_down(hint.on_key_down())
            .capture_key_down(keys)
            .on_mouse_up(MouseButton::Left, {
                let press = press.clone();
                move |_, _, _| press.set(None)
            })
            .on_mouse_up_out(MouseButton::Left, move |_, _, _| press.set(None))
            .flex()
            .items_center()
            .pt(px(top))
            .pr(px(right))
            .pb(px(bottom))
            .pl(px(left))
            .rounded_tl(px(track_corners[0]))
            .rounded_tr(px(track_corners[1]))
            .rounded_br(px(track_corners[2]))
            .rounded_bl(px(track_corners[3]))
            .bg(shown(fade, track, Color::rgba(0)).hsla())
            .font_stack(cx.theme().body_font())
            .map(|mut this| {
                this.style().refine(&sizing);
                this
            })
            .child(row)
            .children(hint_layer)
            .map(|mut this| {
                this.style().refine(&style);
                this
            });
        match message {
            // Astryx's disabled-reason tooltip, above the whole control.
            Some((id, message)) => Tooltip::new(id, control)
                .content(message)
                .trigger_style(sizing)
                .into_any_element(),
            None => control.into_any_element(),
        }
    }
}

/// The selected surface while it slides: from `from` to the `index`th
/// segment's box, `progress` of the way.
struct Lens {
    from: Bounds<Pixels>,
    progress: f32,
    index: usize,
    surface: Color,
    shadows: Vec<gpui::BoxShadow>,
}

/// Astryx's lens: the selected surface, drawn behind the segments while it
/// slides and hidden at rest, where the selected segment draws its own. It
/// is the segment row's first child, filling it, so its origin is the
/// row's; it reads the boxes this frame's prepaint measured.
fn lens_layer(
    lens: Option<Lens>,
    radius: f32,
    motion: Entity<SelectionMotion>,
) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, cx| {
            let Some(lens) = &lens else {
                return;
            };
            let Some(to) = motion.read(cx).boxes.get(lens.index).copied() else {
                return;
            };
            let mut at = lerp(lens.from, to, lens.progress);
            at.origin += bounds.origin;
            // Inset shadows are left out: no theme's low shadow has one, and
            // the segment draws them again once the lens lands.
            paint_outside(at, [radius; 4], &lens.shadows, window);
            window.paint_quad(fill(at, lens.surface.hsla()).corner_radii(px(radius)));
        },
    )
    .absolute()
    .inset_0()
}

fn lerp(from: Bounds<Pixels>, to: Bounds<Pixels>, progress: f32) -> Bounds<Pixels> {
    let mix = |a: Pixels, b: Pixels| a + (b - a) * progress;
    Bounds::new(
        point(
            mix(from.origin.x, to.origin.x),
            mix(from.origin.y, to.origin.y),
        ),
        size(
            mix(from.size.width, to.size.width),
            mix(from.size.height, to.size.height),
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segmented_control_builder() {
        let control = SegmentedControl::new("view", "View")
            .value("week")
            .item(SegmentedControlItem::new("day", "Day").icon(div()))
            .items([SegmentedControlItem::new("week", "Week")
                .label_hidden(true)
                .disabled(true)])
            .size(ElementSize::Lg)
            .layout(SegmentedControlLayout::Fill)
            .disabled(true)
            .on_change(|_, _, _| {});
        assert_eq!(control.label.as_ref(), "View");
        assert_eq!(control.value.as_deref(), Some("week"));
        assert_eq!(control.items.len(), 2);
        assert!(control.items[0].icon.is_some());
        assert!(control.items[1].label_hidden && control.items[1].disabled);
        assert_eq!(control.size, Some(ElementSize::Lg));
        assert_eq!(control.layout, SegmentedControlLayout::Fill);
        assert!(control.disabled);
        assert!(control.on_change.is_some());
    }

    #[test]
    fn lens_interpolates_position_and_size() {
        let a = Bounds::new(point(px(0.), px(2.)), size(px(40.), px(24.)));
        let b = Bounds::new(point(px(44.), px(2.)), size(px(60.), px(24.)));
        assert_eq!(lerp(a, b, 0.0), a);
        assert_eq!(lerp(a, b, 1.0), b);
        let mid = lerp(a, b, 0.5);
        assert_eq!(mid.origin.x, px(22.));
        assert_eq!(mid.size.width, px(50.));
    }
}
