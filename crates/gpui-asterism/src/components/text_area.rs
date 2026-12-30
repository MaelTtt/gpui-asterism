use std::sync::Arc;

use asterism_tokens::{Component, Property, Tokens, TypeStyle};
use gpui::{
    AnyElement, App, AppContext as _, Bounds, CursorStyle, Edges, ElementId, EmptyView,
    Focusable as _, Font, FontWeight, Hsla, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, PathBuilder, Pixels, RenderOnce, SharedString,
    StatefulInteractiveElement as _, Styled as _, TextRun, Window,
    base::input::{IndentInline, OutdentInline, Paste, Textarea, TextareaState},
    canvas, point,
    prelude::FluentBuilder as _,
    px,
};

use crate::mirror::{div, is_rtl};
use unicode_segmentation::UnicodeSegmentation as _;

use super::{
    ElementSize, Spinner, SpinnerSize,
    copied::announcement_as,
    field::{FieldStatusVariant, LabelPress},
    focus::hover_group,
    icon::{Glyph, icon},
    text_field::{
        ChangeHandler, EditorSlot, FieldFrame, FieldProps, FocusChangeHandler, Handlers, Sync,
        editor_style, field_setters,
    },
    wrapped_text::wrapped_text,
};
use crate::{
    AsterismStyled as _,
    i18n::translate,
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _, FontStack},
};

/// How near its limit a text is. The counter is read out only as this
/// changes (`COUNTER_WARNING_THRESHOLD` in `TextArea.tsx`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum CounterZone {
    Under,
    Near,
    Over,
}

impl CounterZone {
    fn of(count: usize, limit: usize) -> Self {
        if count > limit {
            Self::Over
        } else if count * 5 >= limit * 4 {
            Self::Near
        } else {
            Self::Under
        }
    }

    fn message(self, count: usize, limit: usize, cx: &App) -> Option<SharedString> {
        let (key, count) = match self {
            Self::Under => return None,
            Self::Near => ("@astryx.textArea.charactersRemaining", limit - count),
            Self::Over => ("@astryx.textArea.charactersOverLimit", count - limit),
        };
        Some(translate(cx, key, &[("count", count.into())]))
    }
}

/// An Astryx text area: a label and an optional description above a
/// multi-line text field, with an optional status under it and an optional
/// character counter in it.
///
/// Controlled: `on_change` reports the text after each edit; store it and
/// pass it back through [`TextArea::value`] on the next render. Editing,
/// selection, clipboard and IME come from `gpui-base`'s input engine.
///
/// ```no_run
/// # use gpui_asterism::*;
/// # let bio = "";
/// TextArea::new("bio", "Bio")
///     .value(bio)
///     .rows(4)
///     .max_length(120)
///     .on_change(|text, _, _| println!("{text}"));
/// ```
#[derive(IntoElement)]
pub struct TextArea {
    field: FieldProps,
    rows: usize,
    max_length: Option<usize>,
    on_focus: Option<FocusChangeHandler>,
    on_blur: Option<FocusChangeHandler>,
    on_paste: Option<ChangeHandler>,
    start_icon: Option<AnyElement>,
    start_glyph: Option<Glyph>,
    loading: bool,
    status_variant: FieldStatusVariant,
    disabled_message: Option<SharedString>,
}

impl TextArea {
    /// A text area; `label` is shown above it and names it.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            field: FieldProps::new(id.into(), label.into()),
            rows: 3,
            max_length: None,
            on_focus: None,
            on_blur: None,
            on_paste: None,
            start_icon: None,
            start_glyph: None,
            loading: false,
            status_variant: FieldStatusVariant::default(),
            disabled_message: None,
        }
    }

    /// An icon at the start of the first line, in the secondary icon color
    /// at Astryx's `sm` icon size (1rem); the text keeps clear of it.
    #[must_use]
    pub fn start_icon(mut self, icon: impl IntoElement) -> Self {
        self.start_icon = Some(icon.into_any_element());
        self.start_glyph = None;
        self
    }

    #[doc(hidden)]
    #[must_use]
    pub fn start_icon_named(mut self, name: &str) -> Self {
        self.start_glyph = Glyph::by_name(name);
        self.start_icon = None;
        self
    }

    /// Show a spinner at the end of the first line, for work under way on
    /// the value. The field stays editable.
    #[must_use]
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// How the [`status`](Self::status) message shows: attached under the
    /// field (the default), in its own box below it, or in a tooltip on the
    /// status icon.
    #[must_use]
    pub fn status_variant(mut self, variant: FieldStatusVariant) -> Self {
        self.status_variant = variant;
        self
    }

    /// Why a disabled field is disabled, shown in a tooltip when the pointer
    /// is over it.
    #[must_use]
    pub fn disabled_message(mut self, message: impl Into<SharedString>) -> Self {
        self.disabled_message = Some(message.into());
        self
    }

    /// The visible text rows, which set the field's height. Defaults to 3.
    #[must_use]
    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = rows.max(1);
        self
    }

    /// Show a `count/limit` counter in the field, in user-perceived
    /// characters (an emoji counts as one). Past the limit the counter turns
    /// to the error color with a warning icon; the text is not cut, so
    /// validate in `on_change`.
    #[must_use]
    pub fn max_length(mut self, max_length: usize) -> Self {
        self.max_length = Some(max_length);
        self
    }

    /// Called when the field gains focus.
    #[must_use]
    pub fn on_focus(mut self, handler: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.on_focus = Some(std::rc::Rc::new(move |window, cx| handler(&(), window, cx)));
        self
    }

    /// Called when the field loses focus.
    #[must_use]
    pub fn on_blur(mut self, handler: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.on_blur = Some(std::rc::Rc::new(move |window, cx| handler(&(), window, cx)));
        self
    }

    /// Called with the clipboard's text when the user pastes into the
    /// field, before it is inserted; not while the field is disabled. The
    /// paste still goes ahead, and [`on_change`](Self::on_change) reports
    /// the result.
    #[must_use]
    pub fn on_paste(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_paste = Some(std::rc::Rc::new(handler));
        self
    }
}

field_setters!(TextArea);
/// gpui-base's `RIGHT_MARGIN`: the room its multi-line layout leaves after
/// the longest wrapped line.
pub(super) const ENGINE_WRAP_MARGIN: f32 = 10.0;

/// The corner Chrome draws a textarea's resizer in. Astryx leaves its
/// `resize: vertical` grip to the browser, so the grip here is Chromium's
/// (`ScrollableAreaPainter::DrawPlatformResizerImage`): two strokes across
/// this corner, a pixel in from its edges, in 60% black, each with a 60%
/// white copy a pixel below so it shows on any background.
const GRIP_CORNER: f32 = 16.0;

/// A hue no gray carries. A gray paints the same whatever its hue, so it
/// marks the grip's strokes, which `is_grip_ink` tells from the same black
/// and white another component paints (a spinner track at 30% black).
const GRIP_HUE: f32 = 0.271_828;

/// The grip's two stroke colors, at full strength.
const GRIP_INK: [Hsla; 2] = [
    Hsla {
        h: GRIP_HUE,
        s: 0.0,
        l: 0.0,
        a: 0.6,
    },
    Hsla {
        h: GRIP_HUE,
        s: 0.0,
        l: 1.0,
        a: 0.6,
    },
];

/// A disabled field dims its grip by half, as Astryx's opacity does: the
/// grip is a single layer over the field, so half its alpha is what the
/// faded group shows.
const DISABLED_GRIP: f32 = 0.5;

/// Whether `color` is one of the grip's strokes, at full or disabled
/// strength. Public for the parity renderer: Chrome paints its grip outside
/// the DOM, where the web side's extractor cannot see it.
#[doc(hidden)]
pub fn is_grip_ink(color: Hsla) -> bool {
    GRIP_INK.iter().any(|ink| {
        [1.0, DISABLED_GRIP].iter().any(|strength| {
            color
                == Hsla {
                    a: ink.a * strength,
                    ..*ink
                }
        })
    })
}

/// The height a dragged grip gave the text, and where the drag started.
#[derive(Default)]
struct Grip {
    height: Option<f32>,
    press: Option<(Pixels, f32)>,
}

/// A grip drag's payload, naming the field it resizes: every text area
/// listens for the same payload type.
struct GripDrag(ElementId);

/// Chrome's resizer strokes, in a box one pixel larger than its corner,
/// hugging the field's inner bottom-right corner, or right to left its
/// bottom-left one.
fn paint_grip(bounds: Bounds<Pixels>, strength: f32, rtl: bool, window: &mut Window) {
    let at = |x: f32, y: f32| {
        let x = if rtl {
            bounds.right() - px(x)
        } else {
            bounds.left() + px(x)
        };
        point(x, bounds.top() + px(y))
    };
    let c = GRIP_CORNER;
    for (dx, color) in [0.0, 1.0].into_iter().zip(GRIP_INK) {
        let mut path = PathBuilder::stroke(px(1.0));
        path.move_to(at(c - 1.0 + dx, c / 2.0));
        path.line_to(at(c / 2.0 + dx, c - 1.0));
        path.move_to(at(c - 1.0 + dx, c * 0.75));
        path.line_to(at(c * 0.75 + dx, c - 1.0));
        if let Ok(path) = path.build() {
            window.paint_path(
                path,
                Hsla {
                    a: color.a * strength,
                    ..color
                },
            );
        }
    }
}

/// Move focus as Tab and Shift-Tab do: through gpui-base's window root,
/// which keeps focus inside an open dialog, or straight on without one.
pub(super) fn tab_away(forward: bool, window: &mut Window, cx: &mut App) {
    let name = if forward {
        "root::Tab"
    } else {
        "root::TabPrev"
    };
    match cx.build_action(name, None) {
        Ok(action) if window.root::<gpui::base::Root>().flatten().is_some() => {
            window.dispatch_action(action, cx);
        }
        _ if forward => window.focus_next(cx),
        _ => window.focus_prev(cx),
    }
}

/// The width `text` paints at. A GPUI text box rounds its width up to whole
/// pixels, which moves end-aligned text off the place Chrome draws it.
fn line_width(
    text: &SharedString,
    stack: &FontStack,
    style: &TypeStyle,
    weight: f32,
    window: &Window,
) -> Pixels {
    let run = TextRun {
        len: text.len(),
        font: Font {
            fallbacks: Some(stack.fallbacks.clone()),
            weight: FontWeight(weight),
            ..gpui::font(stack.family.clone())
        },
        color: Hsla::default(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window
        .text_system()
        .shape_line(text.clone(), px(style.size), &[run], None)
        .width
}

/// The placeholder of an empty text of several lines, over the box the caller
/// places. The engine draws a placeholder on one line, cut at the box's end,
/// where a browser wraps it.
pub(super) fn wrapped_placeholder(
    text: SharedString,
    disabled: bool,
    t: &Tokens,
) -> crate::mirror::Div {
    let color = t.color.text_secondary.hsla();
    div()
        .absolute()
        .text_color(if disabled { color.opacity(0.5) } else { color })
        .child(wrapped_text(text).said_elsewhere())
}

impl RenderOnce for TextArea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let base = cx.tokens();
        let f = &self.field;
        let props = f.theme_props();
        let scoped = scoped_tokens(&base, Component::TextArea, &props, cx);
        let t = scoped.clone().unwrap_or_else(|| base.clone());
        let s = &t.space;
        let icons = cx.theme().astryx().icons;
        let themed = base.component(Component::TextArea, &props);
        let status = f.status_type();
        // A detached status shows its icon in its own box instead.
        let field_status = status.filter(|_| self.status_variant != FieldStatusVariant::Detached);
        let rem = f32::from(window.rem_size());
        let start_icon = self.start_icon.or_else(|| {
            self.start_glyph.map(|glyph| {
                icon(glyph.of(icons), rem, t.color.icon_secondary.hsla()).into_any_element()
            })
        });

        // The <textarea> carries its own padding, with room for the start
        // icon, the spinner and status icon at its end and the counter under
        // its text. A theme's inline padding replaces the textarea's
        // (Astryx's `derivedVarRegistry`: `--_textarea-inline-padding`),
        // which the overlays line up with.
        let pad_block = match f.size {
            ElementSize::Sm | ElementSize::Md => s.s1,
            ElementSize::Lg => s.s2,
        };
        let [inset_start, pad_inline] = themed.pair(Property::PaddingInline).unwrap_or([s.s2; 2]);
        let pad_start = inset_start + if start_icon.is_some() { s.s6 } else { 0.0 };
        let pad_end = pad_inline
            + match (self.loading, field_status.is_some()) {
                (true, true) => s.s12,
                (false, false) => 0.0,
                _ => s.s6,
            };
        let pad_bottom = if self.max_length.is_some() {
            s.s7
        } else {
            pad_block
        };
        let line_height = t.text.body.line_height();
        // Dragging the grip sets the height, down to a single row.
        let min_height = line_height + pad_block + pad_bottom;
        let grip_id = ElementId::NamedChild(Arc::new(f.id.clone()), "resize".into());
        let grip = window.use_keyed_state(grip_id.clone(), cx, |_, _| Grip::default());
        let text_height = grip
            .read(cx)
            .height
            .unwrap_or(self.rows as f32 * line_height + pad_block + pad_bottom);
        // The engine keeps a margin clear at the end of every wrapped line,
        // which a <textarea> does not: it comes out of the end padding, and
        // the engine's box reaches past a narrower padding.
        // Right to left that end is the left, where the engine starts its
        // lines of Latin text: they keep the whole padding.
        let rtl = is_rtl();
        let margin = if rtl { 0.0 } else { ENGINE_WRAP_MARGIN };
        let engine_pad_end = (pad_end - margin).max(0.0);
        let overhang = (margin - pad_end).max(0.0);

        let traits = f.traits;
        let slot = window.use_keyed_state(f.id.clone(), cx, move |window, cx| {
            EditorSlot::<TextareaState>::new(traits, window, cx)
        });
        // The engine places its text itself.
        let (pad_left, pad_right) = if rtl {
            (engine_pad_end, pad_start)
        } else {
            (pad_start, engine_pad_end)
        };
        let sync = Sync {
            config: f.engine_config(false, self.rows),
            style: editor_style(&t),
            paddings: Edges {
                top: px(pad_block),
                right: px(pad_right),
                bottom: px(pad_bottom),
                left: px(pad_left),
            },
            value: f.value.clone(),
            handlers: Handlers {
                change: f.on_change.clone(),
                enter: None,
                focus: self.on_focus.clone(),
                blur: self.on_blur.clone(),
            },
            traits,
            autofocus: f.autofocus,
        };
        slot.update(cx, |slot, cx| slot.sync(sync, window, cx));
        let editor = slot.read(cx).editor.clone();
        let placeholder = Some(f.placeholder.clone())
            .filter(|text| !text.is_empty() && editor.read(cx).value().is_empty());

        let focus = editor.read(cx).focus_handle(cx);
        let label_press = LabelPress::focus(focus.clone());
        let disabled = f.disabled;
        let frame = FieldFrame::new(
            &t,
            &themed,
            status,
            slot.read(cx).shows_focus(disabled, window, cx),
            disabled,
        );
        let border_width = frame.border_width;
        // Astryx zeroes the wrapper's own padding; a theme's other padding
        // on `text-area` still lands on it, around the <textarea>.
        let [wrap_top, wrap_end, wrap_bottom, wrap_start] =
            themed.edges(Property::Padding).unwrap_or_default();
        let [wrap_top, wrap_bottom] = themed
            .pair(Property::PaddingBlock)
            .unwrap_or([wrap_top, wrap_bottom]);
        let weight = t.font.weight.normal;
        let counter = self.max_length.map(|limit| {
            let count = f.value.graphemes(true).count();
            let label = translate(
                cx,
                "@astryx.textArea.counter",
                &[("count", count.into()), ("limit", limit.into())],
            );
            let width = line_width(
                &label,
                cx.theme().body_font(),
                &t.text.supporting,
                weight,
                window,
            );
            (label, width, count > limit)
        });
        let said = self.max_length.and_then(|limit| {
            let count = f.value.graphemes(true).count();
            let id = ElementId::NamedChild(Arc::new(f.id.clone()), "counter-said".into());
            let zone = CounterZone::of(count, limit);
            let state = window.use_keyed_state(id.clone(), cx, |_, _| (zone, None));
            state.update(cx, |(last, said), cx| {
                if std::mem::replace(last, zone) != zone {
                    *said = zone.message(count, limit, cx);
                }
                let text = said.clone()?;
                Some(announcement_as(id, text, zone == CounterZone::Over))
            })
        });
        let group = hover_group("text-area", &f.id);
        let named = |name: &'static str| ElementId::NamedChild(Arc::new(f.id.clone()), name.into());

        let control = div()
            .id(f.id.clone())
            .group(group.clone())
            .relative()
            .pt(px(border_width + wrap_top))
            .pb(px(border_width + wrap_bottom))
            .pl(px(border_width + wrap_start))
            .pr(px(border_width + wrap_end))
            .font_stack(cx.theme().body_font())
            .type_style(&t.text.body)
            .font_weight(FontWeight(t.font.weight.normal))
            .text_color(t.color.text_primary.hsla())
            .child(frame.render(&t, group))
            .child(
                div()
                    .relative()
                    .h(px(text_height))
                    .mr(px(-overhang))
                    .when_some(placeholder, |this, placeholder| {
                        // Behind the caret, and cut where the text would be.
                        this.child(
                            wrapped_placeholder(placeholder, disabled, &t)
                                .top(px(pad_block))
                                .bottom_0()
                                .left(px(pad_start))
                                .right(px(pad_end + overhang))
                                .overflow_hidden(),
                        )
                    })
                    .child(slot.read(cx).with_menu(Textarea::new(&editor))),
            )
            // Overlays sit in the wrapper's padding box, at the text's
            // inline inset; the status icon is size `md`, 1.25rem.
            .when_some(start_icon, |this, start_icon| {
                this.child(
                    div()
                        .absolute()
                        .top(px(border_width + s.s2))
                        .left(px(border_width + inset_start))
                        .flex()
                        .size(px(rem))
                        .text_size(px(rem))
                        .text_color(t.color.icon_secondary.hsla())
                        .when(disabled, |this| this.opacity(0.5))
                        .child(start_icon),
                )
            })
            .when(self.loading || field_status.is_some(), |this| {
                this.child(
                    div()
                        .absolute()
                        .top(px(border_width + s.s2))
                        .right(px(border_width + pad_inline))
                        .flex()
                        .items_center()
                        .gap(px(s.s2))
                        .when(self.loading, |this| {
                            this.child(
                                div()
                                    .flex_none()
                                    .when(disabled, |this| this.opacity(0.5))
                                    .child(
                                        Spinner::new(named("spinner"))
                                            .size(SpinnerSize::Sm)
                                            .announced(),
                                    ),
                            )
                        })
                        .children(f.trailing_status(
                            self.status_variant,
                            None,
                            disabled,
                            &t,
                            window,
                            cx,
                        )),
                )
            })
            .when_some(counter, |this, (label, width, over)| {
                let color = if over {
                    t.color.text_error
                } else {
                    t.color.text_secondary
                };
                this.child(
                    div()
                        .absolute()
                        .bottom(px(border_width + s.s1))
                        .right(px(border_width + pad_inline))
                        .flex()
                        .items_center()
                        .gap(px(s.s1))
                        .type_style(&t.text.supporting)
                        .font_weight(FontWeight(weight))
                        .text_color(color.hsla())
                        .when(disabled, |this| this.opacity(0.5))
                        // Icon size `sm`, 1rem, in the counter's color: a
                        // cue past the limit that is not color alone.
                        .when(over, |this| {
                            this.child(icon(Glyph::Warning.of(icons), 16.0, color.hsla()))
                        })
                        .child(
                            div()
                                .w(width)
                                .whitespace_nowrap()
                                .child(wrapped_text(label).read(window, cx)),
                        ),
                )
            })
            .children(said)
            // Chrome's resizer, last so it takes the press over the text.
            .child(
                div()
                    .id(grip_id.clone())
                    .block_mouse_except_scroll()
                    .absolute()
                    .right(px(border_width + wrap_end))
                    .bottom(px(border_width + wrap_bottom))
                    .size(px(GRIP_CORNER + 1.0))
                    .cursor(CursorStyle::ResizeUpDown)
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, _| {
                                let strength = if disabled { DISABLED_GRIP } else { 1.0 };
                                paint_grip(bounds, strength, rtl, window);
                            },
                        )
                        .size_full(),
                    )
                    .on_mouse_down(MouseButton::Left, {
                        let grip = grip.clone();
                        move |event, _, cx| {
                            cx.stop_propagation();
                            grip.update(cx, |grip, _| {
                                grip.press = Some((event.position.y, text_height))
                            });
                        }
                    })
                    .on_drag(GripDrag(grip_id.clone()), |_, _, _, cx| {
                        cx.new(|_| EmptyView)
                    })
                    .on_drag_move::<GripDrag>(move |event, _, cx| {
                        if event.drag(cx).0 != grip_id {
                            return;
                        }
                        grip.update(cx, |grip, cx| {
                            if let Some((y, height)) = grip.press {
                                let moved = f32::from(event.event.position.y - y);
                                grip.height = Some((height + moved).max(min_height));
                                cx.notify();
                            }
                        });
                    }),
            )
            // A <textarea> leaves Tab to focus navigation, where the engine
            // would indent; the capture phase reaches it first.
            .capture_action(|_: &IndentInline, window, cx| {
                cx.stop_propagation();
                tab_away(true, window, cx);
            })
            .capture_action(|_: &OutdentInline, window, cx| {
                cx.stop_propagation();
                tab_away(false, window, cx);
            })
            .when_some(
                self.on_paste.clone().filter(|_| !disabled),
                |this, handler| {
                    this.capture_action(move |_: &Paste, window, cx| {
                        let text = cx.read_from_clipboard().and_then(|item| item.text());
                        if let Some(text) = text {
                            handler(&text.into(), window, cx);
                        }
                    })
                },
            )
            // Astryx's `useInputContainer` takes busy as disabled here.
            .when(!disabled && !self.loading, |this| {
                // A press anywhere on the frame (padding, icons) focuses the
                // field, as Astryx's `useInputContainer`.
                this.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    focus.focus(window, cx);
                })
            });
        let control = scope(scoped, slot.read(cx).framed(control));
        let control = self.field.explain_editor(
            control,
            self.disabled_message,
            None,
            self.loading,
            window,
            cx,
        );
        self.field
            .wrap(control, label_press, self.status_variant, &t, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InputStatus;

    #[test]
    fn text_area_builder() {
        let area = TextArea::new("bio", "Bio")
            .value("Ada")
            .placeholder("About you")
            .description("Shown on your profile")
            .rows(5)
            .max_length(200)
            .size(ElementSize::Lg)
            .disabled(true)
            .read_only(true)
            .optional(true)
            .required(true)
            .status(InputStatus::error("Too long"))
            .label_hidden(true)
            .width(px(320.0))
            .on_change(|_, _, _| {})
            .on_focus(|_, _, _| {})
            .on_blur(|_, _, _| {})
            .on_paste(|_, _, _| {})
            .enter_key_hint(crate::EnterKeyHint::Send)
            .autofocus(true)
            .start_icon_named("search")
            .loading(true)
            .status_variant(FieldStatusVariant::Detached)
            .disabled_message("Locked");
        assert_eq!(area.start_glyph, Some(Glyph::Search));
        assert!(area.loading);
        assert_eq!(area.status_variant, FieldStatusVariant::Detached);
        assert_eq!(area.disabled_message.as_deref(), Some("Locked"));
        let f = &area.field;
        assert_eq!(f.value.as_ref(), "Ada");
        assert_eq!(f.placeholder.as_ref(), "About you");
        assert_eq!(f.description.as_deref(), Some("Shown on your profile"));
        assert_eq!((area.rows, area.max_length), (5, Some(200)));
        assert_eq!(f.size, ElementSize::Lg);
        assert!(f.disabled && f.read_only);
        assert!(f.optional && f.required && f.label_hidden);
        assert_eq!(f.status, Some(InputStatus::error("Too long")));
        assert_eq!(f.width, Some(px(320.0).into()));
        assert!(f.on_change.is_some());
        assert!(area.on_focus.is_some() && area.on_blur.is_some() && area.on_paste.is_some());
        assert_eq!(f.traits.enter_key_hint, Some(crate::EnterKeyHint::Send));
        assert!(f.autofocus);
        assert_eq!(TextArea::new("a", "A").rows(0).rows, 1);
    }
}
