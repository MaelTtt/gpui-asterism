//! Astryx's `AvatarGroup`, a row of overlapping faces, and its
//! `AvatarGroupOverflow` "+N" indicator.

use std::rc::Rc;

use asterism_tokens::{Component, TypeStyle};
use gpui::{
    AnyElement, App, ClickEvent, ElementId, InteractiveElement as _, IntoElement, ParentElement,
    Refineable as _, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, px,
};

use crate::mirror::{self, div};

use super::{
    Avatar, AvatarShape, AvatarSize,
    avatar::{GROUP_RING_WIDTH, Side},
    focus::ControlFocus,
    one_stop::OneTabStop,
    wrapped_text::wrapped_content,
};
use crate::{
    AsterismStyled as _,
    components::AstryxValue as _,
    i18n::translate,
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _, FontStack},
};

/// How far each face overlaps the one before it, as a fraction of its side
/// (`OVERLAP_RATIO` in Astryx's AvatarGroup.tsx).
const OVERLAP_RATIO: f32 = 0.25;

/// The "+N" font size as a fraction of the side, above the supporting text
/// size (`OVERFLOW_FONT_RATIO` in Astryx's AvatarGroupOverflow.tsx).
const OVERFLOW_FONT_RATIO: f32 = 0.35;

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Overlapping [`Avatar`]s, as Astryx's `AvatarGroup`, optionally ended by
/// an [`AvatarGroupOverflow`] counting the faces left out.
///
/// The group's [size](Self::size) and [shape](Self::shape) win over each
/// avatar's own, and each face sits in a ring of the surface color. Pass
/// only the avatars to show:
///
/// ```
/// # use gpui_asterism::{Avatar, AvatarGroup, AvatarGroupOverflow, AvatarSize};
/// let people = ["Ada Lovelace", "Grace Hopper", "Alan Turing", "Linus Torvalds"];
/// AvatarGroup::new("team")
///     .size(AvatarSize::Lg)
///     .children(people[..3].iter().map(|name| Avatar::new(*name).name(*name)))
///     .overflow(AvatarGroupOverflow::new("team-more", people.len() - 3));
/// ```
///
/// With link or button avatars, or a clickable overflow, the arrow keys move
/// focus between them.
#[derive(IntoElement)]
pub struct AvatarGroup {
    id: ElementId,
    size: Side,
    shape: AvatarShape,
    label: Option<SharedString>,
    avatars: Vec<Avatar>,
    overflow: Option<AvatarGroupOverflow>,
    style: StyleRefinement,
}

impl AvatarGroup {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            size: Side::default(),
            shape: AvatarShape::default(),
            label: None,
            avatars: Vec::new(),
            overflow: None,
            style: StyleRefinement::default(),
        }
    }

    /// Every face's size, over each avatar's own.
    #[must_use]
    pub fn size(mut self, size: AvatarSize) -> Self {
        self.size = Side::Named(size);
        self
    }

    /// Every face's side in pixels, over each avatar's own.
    #[must_use]
    pub fn size_px(mut self, side: f32) -> Self {
        self.size = Side::Px(side);
        self
    }

    /// Every face's shape and the overflow's, over each avatar's own.
    #[must_use]
    pub fn shape(mut self, shape: AvatarShape) -> Self {
        self.shape = shape;
        self
    }

    /// The group's accessible name; "Avatars" by default.
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Adds a face.
    #[must_use]
    pub fn child(mut self, avatar: Avatar) -> Self {
        self.avatars.push(avatar);
        self
    }

    /// Adds faces.
    #[must_use]
    pub fn children(mut self, avatars: impl IntoIterator<Item = Avatar>) -> Self {
        self.avatars.extend(avatars);
        self
    }

    /// The "+N" indicator after the faces.
    #[must_use]
    pub fn overflow(mut self, overflow: AvatarGroupOverflow) -> Self {
        self.overflow = Some(overflow);
        self
    }
}

impl Styled for AvatarGroup {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for AvatarGroup {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let size_name = self.size.astryx_name();
        let props = [
            ("size", size_name.as_ref()),
            ("shape", self.shape.astryx_name()),
        ];
        let scoped = scoped_tokens(&cx.tokens(), Component::AvatarGroup, &props, cx);
        let overlap = (self.size.pixels() * OVERLAP_RATIO).round();
        let interactive = self.avatars.iter().any(Avatar::is_interactive)
            || self
                .overflow
                .as_ref()
                .is_some_and(|overflow| overflow.on_click.is_some());
        let empty = self.avatars.is_empty() && self.overflow.is_none();
        let label = self
            .label
            .unwrap_or_else(|| translate(cx, "@astryx.avatarGroup.label", &[]));
        let (size, shape) = (self.size, self.shape);
        let faces: Vec<AnyElement> = self
            .avatars
            .into_iter()
            .map(|avatar| avatar.grouped(size, shape, overlap).into_any_element())
            .chain(
                self.overflow
                    .map(|overflow| overflow.grouped(size, shape, overlap).into_any_element()),
            )
            .collect();
        let style = self.style;
        // Every face takes the overlap as a negative start margin; the start
        // padding gives the first one its room back.
        let row = |mut this: StyleRefinement| {
            this = this.flex().flex_none().items_center();
            if !empty {
                this = this.pl(px(overlap));
            }
            this.refine(&style);
            this
        };
        let group = if interactive {
            // GPUI Kit's toolbar moves focus between the faces with the arrow
            // keys, as Astryx's roving focus does.
            let hint = translate(cx, "@astryx.avatarGroup.keyboardHint", &[]);
            let mut toolbar = mirror::Toolbar::new(self.id.clone())
                .aria_label(label)
                .aria_description(hint)
                .children(faces);
            *toolbar.style() = row(StyleRefinement::default());
            OneTabStop::new(self.id, toolbar).into_any_element()
        } else {
            let mut group = div()
                .id(self.id)
                .role(Role::Group)
                .aria_label(label)
                .children(faces);
            *group.style() = row(StyleRefinement::default());
            group.into_any_element()
        };
        scope(scoped, group)
    }
}

/// The "+N" count of faces an [`AvatarGroup`] leaves out, as Astryx's
/// `AvatarGroupOverflow`: a face-sized plate that grows into a pill for a
/// longer count. In a group it takes the group's size and shape; on its own,
/// a 36 pixel circle.
#[derive(IntoElement)]
pub struct AvatarGroupOverflow {
    id: ElementId,
    count: usize,
    label: Option<SharedString>,
    content: Option<AnyElement>,
    on_click: Option<ClickHandler>,
    size: Side,
    shape: AvatarShape,
    overlap: f32,
    style: StyleRefinement,
}

impl AvatarGroupOverflow {
    pub fn new(id: impl Into<ElementId>, count: usize) -> Self {
        Self {
            id: id.into(),
            count,
            label: None,
            content: None,
            on_click: None,
            size: Side::default(),
            shape: AvatarShape::default(),
            overlap: 0.0,
            style: StyleRefinement::default(),
        }
    }

    /// The accessible name; "{count} more" by default.
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Shown instead of "+N".
    #[must_use]
    pub fn content(mut self, content: impl IntoElement) -> Self {
        self.content = Some(content.into_any_element());
        self
    }

    /// Makes the indicator a button, to show everyone.
    #[must_use]
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    fn grouped(mut self, size: Side, shape: AvatarShape, overlap: f32) -> Self {
        self.size = size;
        self.shape = shape;
        self.overlap = overlap;
        self
    }
}

impl Styled for AvatarGroupOverflow {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for AvatarGroupOverflow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let base = cx.tokens();
        let side = self.size.pixels();
        let size_name = self.size.astryx_name();
        let props = [
            ("size", size_name.as_ref()),
            ("shape", self.shape.astryx_name()),
        ];
        let scoped = scoped_tokens(&base, Component::AvatarGroupOverflow, &props, cx);
        let t = scoped.clone().unwrap_or(base);
        let c = &t.color;
        // The ring is part of the declared size, as on the faces beside it.
        let outer = side + 2.0 * GROUP_RING_WIDTH;
        let radius = self.shape.radius(&t, outer);
        // A neutral tint over an opaque surface, so faces do not show through.
        let rest = c.neutral.over(c.background_surface);
        let label = self
            .label
            .filter(|label| !label.trim().is_empty())
            .unwrap_or_else(|| {
                translate(
                    cx,
                    "@astryx.avatarGroup.overflow",
                    &[("count", self.count.into())],
                )
            });
        let content = self
            .content
            .unwrap_or_else(|| format!("+{}", self.count).into_any_element());
        let type_style = TypeStyle {
            // Never below the supporting text size, the legibility floor.
            size: t.text.supporting.size.max(side * OVERFLOW_FONT_RATIO),
            weight: t.font.weight.medium,
            leading: t.text.supporting.leading,
        };
        let font = cx.theme().body_font().clone();
        let paint = OverflowPaint {
            outer,
            padding: t.space.s2,
            radius,
            ring: c.background_surface.hsla(),
            background: rest.hsla(),
            color: c.text_secondary.hsla(),
            font,
            type_style,
            overlap: self.overlap,
        };
        let content = wrapped_content(content);
        let style = self.style;
        let overflow = match self.on_click {
            Some(on_click) => {
                let focus = ControlFocus::new(&self.id, false, window, cx);
                let hover = c.overlay_hover.over(rest).hsla();
                let pressed = c.overlay_pressed.over(rest).hsla();
                let ring = focus.ring(&t, t.focus.outline_color, radius, GROUP_RING_WIDTH);
                let locator = focus.locator(window);
                let mut button = paint
                    .apply(mirror::Button::new(self.id.clone()))
                    .track_focus(&focus.handle)
                    .accessibility_label(label)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .active(move |s| s.bg(pressed))
                    .on_click(move |event, window, cx| on_click(event, window, cx))
                    .child(content)
                    .children(ring)
                    .children(locator);
                button.style().refine(&style);
                button.into_any_element()
            }
            None => {
                let mut plate = paint
                    .apply(div().id(self.id))
                    .role(Role::Image)
                    .aria_label(label)
                    .child(content);
                plate.style().refine(&style);
                plate.into_any_element()
            }
        };
        scope(scoped, overflow)
    }
}

/// How an [`AvatarGroupOverflow`] paints, static or a button.
struct OverflowPaint {
    outer: f32,
    padding: f32,
    radius: f32,
    ring: gpui::Hsla,
    background: gpui::Hsla,
    color: gpui::Hsla,
    font: FontStack,
    type_style: TypeStyle,
    overlap: f32,
}

impl OverflowPaint {
    fn apply<E: Styled>(&self, this: E) -> E {
        this.relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .h(px(self.outer))
            .min_w(px(self.outer))
            .px(px(self.padding))
            .rounded(px(self.radius))
            .border(px(GROUP_RING_WIDTH))
            .border_color(self.ring)
            .bg(self.background)
            .text_color(self.color)
            .font_stack(&self.font)
            .type_style(&self.type_style)
            .whitespace_nowrap()
            .ml(px(-self.overlap))
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn avatar_group_builder() {
        let group = AvatarGroup::new("team")
            .size(AvatarSize::Lg)
            .shape(AvatarShape::Rounded)
            .label("Reviewers")
            .child(Avatar::new("a").name("Ada Lovelace"))
            .children([Avatar::new("g").name("Grace Hopper")])
            .overflow(
                AvatarGroupOverflow::new("more", 3)
                    .label("3 more reviewers")
                    .content("…")
                    .on_click(|_, _, _| {}),
            );
        assert_eq!(group.size, Side::Named(AvatarSize::Lg));
        assert_eq!(group.shape, AvatarShape::Rounded);
        assert_eq!(group.label.as_deref(), Some("Reviewers"));
        assert_eq!(group.avatars.len(), 2);
        let overflow = group.overflow.expect("an overflow");
        assert_eq!(overflow.count, 3);
        assert_eq!(overflow.label.as_deref(), Some("3 more reviewers"));
        assert!(overflow.content.is_some() && overflow.on_click.is_some());

        let group = AvatarGroup::new("px").size_px(64.0);
        assert_eq!(group.size.pixels(), 64.0);
    }
}
