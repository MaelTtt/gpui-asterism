//! Astryx's `CommentPin`, the avatar-first button that anchors a comment
//! thread or a group of threads, and `CommentUser`, the person record its
//! participants take.

use std::rc::Rc;

use asterism_tokens::{Component, Property, TypeStyle};
use gpui::{
    App, BoxShadow, ClickEvent, ElementId, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, SharedString, StatefulInteractiveElement as _, Styled as _,
    Window, canvas, point, prelude::FluentBuilder as _, px,
};

use crate::mirror::{self, div};

use super::{
    Avatar, AvatarGroup, AvatarGroupOverflow, ElementSize, StatusDot, StatusDotVariant, Tooltip,
    astryx_values,
    avatar::GROUP_RING_WIDTH,
    drop_shadows,
    focus::ControlFocus,
    icon::{Glyph, current_color_icon},
    padding_box, paint_outside_under,
    wrapped_text::wrapped_text,
};
use crate::{
    AsterismStyled as _,
    aria::Aria as _,
    components::AstryxValue as _,
    scope::{scope, scoped_tokens},
    styled::tabular_figures,
    theme::{ActiveTheme as _, ColorExt as _, shadows},
};

/// The participant circle per pin size, on Avatar's numeric scale
/// (`FACE_SM`, `FACE_MD`, `FACE_LG` in Astryx's CommentPin.tsx).
const FACE_SM: f32 = 20.0;
const FACE_MD: f32 = 24.0;
const FACE_LG: f32 = 28.0;

/// The speech bubble's fixed bottom-start corner. Astryx hard-codes it: no
/// radius token is 2px, and a theme's `--radius-inner` would soften the
/// anchor cue.
const ANCHOR_RADIUS: f32 = 2.0;

/// The width of the highlight ring outside the pin (`highlighted`).
const HIGHLIGHT_WIDTH: f32 = 2.0;

/// A grouped pin draws at most this many circles, its overflow included.
const MAX_GROUP_CIRCLES: usize = 3;

/// A disabled pin's opacity (`disabled`).
const DISABLED_OPACITY: f32 = 0.5;

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Whether a [`CommentUser`] is a person or an agent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CommentUserKind {
    #[default]
    Person,
    /// Shown by its logo, or square initials without one, beside an Agent
    /// badge in a comment. A [`CommentPin`] draws every participant alike.
    Agent,
}

astryx_values!(CommentUserKind { Person => "person", Agent => "agent" });

/// A person or agent who writes comments, reacts or acts on an item, as
/// Astryx's `CommentUser`. A [`CommentPin`]'s participants take these.
#[derive(Clone, Debug, PartialEq)]
pub struct CommentUser {
    id: SharedString,
    name: SharedString,
    kind: CommentUserKind,
    href: Option<SharedString>,
    src: Option<SharedString>,
}

impl CommentUser {
    /// A participant: `id` is stable and host-owned ("is this my comment?"),
    /// `name` their full display name, never a viewer-relative "You".
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kind: CommentUserKind::default(),
            href: None,
            src: None,
        }
    }

    #[must_use]
    pub fn kind(mut self, kind: CommentUserKind) -> Self {
        self.kind = kind;
        self
    }

    /// Where the author's name links in a comment, such as their profile.
    #[must_use]
    pub fn href(mut self, href: impl Into<SharedString>) -> Self {
        self.href = Some(href.into());
        self
    }

    /// Their picture, or an agent's square logo, as [`Avatar::src`].
    /// Initials without one.
    #[must_use]
    pub fn src(mut self, src: impl Into<SharedString>) -> Self {
        self.src = Some(src.into());
        self
    }

    pub fn id(&self) -> &SharedString {
        &self.id
    }

    pub fn name(&self) -> &SharedString {
        &self.name
    }

    pub fn user_kind(&self) -> CommentUserKind {
        self.kind
    }

    pub fn link(&self) -> Option<&SharedString> {
        self.href.as_ref()
    }

    pub fn picture(&self) -> Option<&SharedString> {
        self.src.as_ref()
    }
}

/// The avatar-first button that anchors one comment thread or a group of
/// them, as Astryx's `CommentPin`: a speech bubble with a square
/// bottom-start corner, showing the lead participant, or for a group up to
/// three participant circles and the thread count. An accent dot marks
/// unread activity.
///
/// The caller owns grouping, placement (the pin's bottom-start corner is
/// its anchor), and what a press opens; [`highlighted`](Self::highlighted)
/// marks the pin while that is open. The [label](CommentPin::new) is the
/// accessible action name and the hover tooltip.
///
/// ```
/// # use gpui_asterism::{CommentPin, CommentUser};
/// CommentPin::new(
///     "pin",
///     "Open 3 comments from Ada and Lin, 1 unread",
///     [CommentUser::new("ada", "Ada Lovelace"), CommentUser::new("lin", "Lin Chen")],
/// )
/// .thread_count(3)
/// .unread_count(1)
/// .on_click(|_, _, _| {});
/// ```
#[derive(IntoElement)]
pub struct CommentPin {
    id: ElementId,
    label: SharedString,
    participants: Vec<CommentUser>,
    size: ElementSize,
    thread_count: usize,
    unread_count: usize,
    highlighted: bool,
    disabled: bool,
    on_click: Option<ClickHandler>,
}

impl CommentPin {
    /// A pin named `label` for its `participants`, lead first. A single
    /// pin shows the first; a group shows the distinct ones (by id), so
    /// pass them all.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        participants: impl IntoIterator<Item = CommentUser>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            participants: participants.into_iter().collect(),
            size: ElementSize::Sm,
            thread_count: 1,
            unread_count: 0,
            highlighted: false,
            disabled: false,
            on_click: None,
        }
    }

    /// The pin's height: `Sm` 28, `Md` 32, `Lg` 36 pixels, with 20, 24 and
    /// 28 pixel participant circles. `Sm` by default.
    #[must_use]
    pub fn size(mut self, size: ElementSize) -> Self {
        self.size = size;
        self
    }

    /// The threads the pin stands for; above one it shows them grouped,
    /// with the count. At least one.
    #[must_use]
    pub fn thread_count(mut self, count: usize) -> Self {
        self.thread_count = count.max(1);
        self
    }

    /// The threads with unread activity, capped at the thread count; above
    /// zero an accent dot ends the pin. Repeat it in the label.
    #[must_use]
    pub fn unread_count(mut self, count: usize) -> Self {
        self.unread_count = count;
        self
    }

    /// Draws the pin as the current target, a 2px accent ring outside it:
    /// pass whether what it opens is open.
    #[must_use]
    pub fn highlighted(mut self, highlighted: bool) -> Self {
        self.highlighted = highlighted;
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Opens what the pin annotates.
    #[must_use]
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

/// Drop shadows painted outside the box over this element's bounds, before
/// the box paints.
fn shadows_behind(layers: Vec<BoxShadow>, corners: [f32; 4]) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| paint_outside_under(bounds, corners, &layers, window),
    )
    .absolute()
    .inset_0()
}

/// The first `limit` participants with distinct ids, in order.
fn distinct(participants: &[CommentUser], limit: usize) -> Vec<&CommentUser> {
    let mut shown: Vec<&CommentUser> = Vec::new();
    for participant in participants {
        if shown.len() == limit {
            break;
        }
        if !shown.iter().any(|seen| seen.id == participant.id) {
            shown.push(participant);
        }
    }
    shown
}

impl RenderOnce for CommentPin {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let grouped = self.thread_count > 1;
        let unread = self.unread_count.min(self.thread_count) > 0;
        let mut props = vec![("size", self.size.astryx_name())];
        for (prop, on) in [
            ("grouped", grouped),
            ("unread", unread),
            ("highlighted", self.highlighted),
            ("disabled", self.disabled),
        ] {
            if on {
                props.push((prop, prop));
            }
        }
        let base = cx.tokens();
        let scoped = scoped_tokens(&base, Component::CommentPin, &props, cx);
        let t = scoped.clone().unwrap_or(base);
        let c = &t.color;
        let themed = t.component(Component::CommentPin, &props);
        // A disabled pin keeps its tab stop and its outline (Astryx sets
        // `aria-disabled` rather than the native attribute).
        let focus = ControlFocus::new(&self.id, false, window, cx);

        let height = self.size.element(&t);
        let face = match self.size {
            ElementSize::Sm => FACE_SM,
            ElementSize::Md => FACE_MD,
            ElementSize::Lg => FACE_LG,
        };
        let border = t.size.border_width;
        // The inset that centers a circle in the height, on every side.
        let pad = (height - face) / 2.0 - border;
        // Three corners fully round, the bottom-start one the anchor.
        let round = height / 2.0;
        let corners = [round, round, round, ANCHOR_RADIUS];
        let background = themed
            .color(Property::BackgroundColor, c.text_secondary)
            .unwrap_or(c.background_popover);
        let color = themed
            .color(Property::Color, c.text_secondary)
            .unwrap_or(c.text_secondary);
        let hover = c.overlay_hover.over(background).hsla();
        let pressed = c.overlay_pressed.over(background).hsla();
        let (inset, mut outset): (Vec<_>, Vec<_>) =
            shadows(t.shadow.med).into_iter().partition(|s| s.inset);
        if self.highlighted {
            outset.insert(
                0,
                BoxShadow {
                    color: c.accent.hsla(),
                    offset: point(px(0.0), px(0.0)),
                    blur_radius: px(0.0),
                    spread_radius: px(HIGHLIGHT_WIDTH),
                    inset: false,
                },
            );
        }
        // CSS paints a box's shadows under its background, so the pin's
        // antialiased edge blends over the solid highlight ring. Shadows a
        // child paints land over the background instead, so a highlighted
        // pin has them painted before it. Outside the pin's opacity, they
        // take a disabled pin's fade in their colors.
        let behind = self.highlighted.then(|| {
            let mut layers = std::mem::take(&mut outset);
            if self.disabled {
                for layer in &mut layers {
                    layer.color = layer.color.opacity(DISABLED_OPACITY);
                }
            }
            layers
        });
        let type_style = TypeStyle {
            weight: t.font.weight.semibold,
            ..t.text.supporting
        };

        // A group shows every distinct participant up to three circles,
        // else two and an ellipsis.
        let shown = distinct(&self.participants, if grouped { usize::MAX } else { 1 });
        let overflow = grouped && shown.len() > MAX_GROUP_CIRCLES;
        let faces = if overflow {
            &shown[..MAX_GROUP_CIRCLES - 1]
        } else {
            &shown[..]
        };
        let hidden = shown.len() - faces.len();
        let anonymous = CommentUser::new("", "");
        let faces: Vec<&CommentUser> = if faces.is_empty() {
            vec![&anonymous]
        } else {
            faces.to_vec()
        };
        let avatar = |i: usize, user: &CommentUser| {
            Avatar::new((self.id.clone(), SharedString::from(format!("face-{i}"))))
                .name(user.name.clone())
                .when_some(user.src.clone(), Avatar::src)
                .size_px(face)
                .has_tooltip(false)
        };
        let rail = if grouped {
            let icons = &cx.theme().astryx().icons;
            // Icon `xsm` (0.75rem) up to `md`, `sm` (1rem) for `lg`.
            let ellipsis = f32::from(window.rem_size())
                * match self.size {
                    ElementSize::Lg => 1.0,
                    _ => 0.75,
                };
            div()
                .flex()
                .flex_none()
                .items_center()
                // The first face's ring sits in the start padding, so the
                // faces keep the inset from every edge.
                .ml(px(-GROUP_RING_WIDTH))
                .child(
                    AvatarGroup::new((self.id.clone(), "faces"))
                        .size_px(face)
                        .children(faces.iter().enumerate().map(|(i, user)| avatar(i, user)))
                        .when(hidden > 0, |group| {
                            group.overflow(
                                AvatarGroupOverflow::new((self.id.clone(), "more"), hidden)
                                    .content(current_color_icon(
                                        Glyph::MoreHorizontal.of(icons),
                                        ellipsis,
                                        0.0,
                                    ))
                                    .px_0(),
                            )
                        }),
                )
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_none()
                .items_center()
                .child(avatar(0, faces[0]))
                .into_any_element()
        };
        let trailing = (grouped || unread).then(|| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(t.space.s1))
                .pr(px(t.space.s1))
                .when(grouped, |this| {
                    this.child(
                        div()
                            .font_features(tabular_figures())
                            .child(wrapped_text(self.thread_count.to_string())),
                    )
                })
                .when(unread, |this| {
                    this.child(StatusDot::new(
                        (self.id.clone(), "unread"),
                        StatusDotVariant::Accent,
                        "",
                    ))
                })
        });

        let enabled = !self.disabled;
        let pin = mirror::Button::new(self.id.clone())
            .track_focus(&focus.handle)
            .accessibility_label(self.label.clone())
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .map(|this| {
                if grouped || unread {
                    this.justify_start().gap(px(t.space.s1))
                } else {
                    this.justify_center()
                }
            })
            .min_w(px(height))
            .h(px(height))
            .p(px(pad))
            .border(px(border))
            .border_color(gpui::transparent_black())
            .rounded_tl(px(corners[0]))
            .rounded_tr(px(corners[1]))
            .rounded_br(px(corners[2]))
            .rounded_bl(px(corners[3]))
            .bg(background.hsla())
            .text_color(color.hsla())
            .font_stack(cx.theme().body_font())
            .type_style(&type_style)
            .whitespace_nowrap()
            .when(enabled, |this| {
                this.cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .active(move |s| s.bg(pressed))
            })
            .when(self.disabled, |this| {
                this.opacity(DISABLED_OPACITY).aria_disabled()
            })
            .when_some(self.on_click.filter(|_| enabled), |this, on_click| {
                this.on_click(move |event, window, cx| on_click(event, window, cx))
            })
            .child(drop_shadows(outset, corners, border))
            .when(!inset.is_empty(), |this| {
                this.child(padding_box(border, corners).shadow(inset))
            })
            .child(rail)
            .children(trailing)
            .children(focus.ring_edges(&t, t.focus.outline_color, corners, [border; 4]))
            .children(focus.locator(window));
        let pin = match behind {
            Some(layers) => div()
                .relative()
                .flex()
                .flex_none()
                .child(shadows_behind(layers, corners))
                .child(pin)
                .into_any_element(),
            None => pin.into_any_element(),
        };
        let pin = if enabled && !self.label.trim().is_empty() {
            Tooltip::new((self.id, "tooltip"), pin)
                .content(self.label)
                .into_any_element()
        } else {
            pin.into_any_element()
        };
        scope(scoped, pin)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comment_pin_builder() {
        let pin = CommentPin::new(
            "pin",
            "Open comments",
            [
                CommentUser::new("ada", "Ada Lovelace").src("ada.png"),
                CommentUser::new("lin", "Lin Chen").kind(CommentUserKind::Agent),
            ],
        )
        .size(ElementSize::Lg)
        .thread_count(0)
        .unread_count(2)
        .highlighted(true)
        .disabled(true)
        .on_click(|_, _, _| {});
        assert_eq!(pin.size, ElementSize::Lg);
        assert_eq!(pin.thread_count, 1, "at least one thread");
        assert_eq!(pin.unread_count, 2);
        assert!(pin.highlighted && pin.disabled && pin.on_click.is_some());
        assert_eq!(pin.participants.len(), 2);
        assert_eq!(
            pin.participants[0].picture().map(AsRef::as_ref),
            Some("ada.png")
        );
        assert_eq!(pin.participants[1].user_kind(), CommentUserKind::Agent);
        assert_eq!(
            CommentPin::new("p", "x", [CommentUser::new("a", "A")]).size,
            ElementSize::Sm
        );
    }

    #[test]
    fn distinct_participants_keep_their_order() {
        let people = [
            CommentUser::new("a", "A"),
            CommentUser::new("b", "B"),
            CommentUser::new("a", "A again"),
            CommentUser::new("c", "C"),
        ];
        let ids =
            |shown: Vec<&CommentUser>| shown.iter().map(|u| u.id.to_string()).collect::<Vec<_>>();
        assert_eq!(ids(distinct(&people, usize::MAX)), ["a", "b", "c"]);
        assert_eq!(ids(distinct(&people, 1)), ["a"]);
    }
}
