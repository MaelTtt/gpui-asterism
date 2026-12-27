use std::{rc::Rc, time::Duration};

use asterism_tokens::{Component, Property};
use gpui::{
    AnyElement, App, CursorStyle, ElementId, IntoElement, ParentElement, Refineable as _,
    RenderOnce, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Window,
    base::motion::{self, Transition},
    prelude::FluentBuilder as _,
    px,
};

use crate::mirror::{self, div};

use crate::{
    components::{
        Badge, ThemedBox, focus::ControlFocus, unfold::Unfold, wrapped_text::wrapped_text,
    },
    i18n::translate,
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _},
};

type CollapsedHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// What a message being written carries, above a composer's text: files,
/// context, previews. As Astryx's `ChatComposerDrawer`.
///
/// With a [`count`](Self::count), a handle at its top folds it to a line
/// that tells how many there are. Its lower edge tucks under what follows
/// it by one corner radius, as behind a composer.
///
/// ```
/// # use gpui_asterism::*;
/// ChatComposerDrawer::new("files")
///     .count(2)
///     .label("Files")
///     .child(Token::new("notes", "notes.md"))
///     .child(Token::new("plan", "plan.md"));
/// ```
#[derive(IntoElement)]
pub struct ChatComposerDrawer {
    id: ElementId,
    count: Option<usize>,
    label: Option<SharedString>,
    collapsed_summary: Option<AnyElement>,
    collapsed: Option<bool>,
    default_collapsed: bool,
    on_collapsed_change: Option<CollapsedHandler>,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl ChatComposerDrawer {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            count: None,
            label: None,
            collapsed_summary: None,
            collapsed: None,
            default_collapsed: false,
            on_collapsed_change: None,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// How many items it holds, shown while collapsed. Without a count the
    /// drawer does not collapse.
    #[must_use]
    pub fn count(mut self, count: usize) -> Self {
        self.count = Some(count);
        self
    }

    /// Names the items, beside the count and to assistive technology.
    /// "Items" by default, translated.
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Shown while collapsed in place of the count and label. It is only
    /// for show, inside the button that expands the drawer.
    #[must_use]
    pub fn collapsed_summary(mut self, summary: impl IntoElement) -> Self {
        self.collapsed_summary = Some(summary.into_any_element());
        self
    }

    /// Controls whether it is collapsed;
    /// [`on_collapsed_change`](Self::on_collapsed_change) then asks for the
    /// next state.
    #[must_use]
    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = Some(collapsed);
        self
    }

    /// Whether it starts collapsed, when it keeps its own state.
    #[must_use]
    pub fn default_collapsed(mut self, collapsed: bool) -> Self {
        self.default_collapsed = collapsed;
        self
    }

    #[must_use]
    pub fn on_collapsed_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_collapsed_change = Some(Rc::new(handler));
        self
    }
}

impl ParentElement for ChatComposerDrawer {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for ChatComposerDrawer {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ChatComposerDrawer {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let base = cx.tokens();
        let default_collapsed = self.default_collapsed;
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| default_collapsed);
        let is_collapsed = self.collapsed.unwrap_or(*state.read(cx));
        let props: &[_] = if is_collapsed {
            &[("collapsed", "collapsed")]
        } else {
            &[]
        };
        let scoped = scoped_tokens(&base, Component::ChatComposerDrawer, props, cx);
        let t = scoped.clone().unwrap_or(base);
        let c = &t.color;
        let radius = t.radius.chat;
        let themed = t.component(Component::ChatComposerDrawer, props);
        let mut frame = ThemedBox::new(&themed, radius, c.text_primary, window);
        if themed.edges(Property::BorderRadius).is_none() {
            frame.corners = [radius, radius, 0.0, 0.0];
        }
        let surface = themed
            .color(Property::BackgroundColor, c.text_primary)
            .unwrap_or(c.background_surface);

        let fold = self.count.map(|count| {
            let label = self
                .label
                .unwrap_or_else(|| translate(cx, "@astryx.chat.composerDrawer.label", &[]));
            let motion = t.motion;
            let fast = motion.duration.fast;
            let fade = move |delay: Duration, duration: Duration| {
                Transition::new(duration)
                    .delay(delay)
                    .ease(move |p| motion.ease.standard.ease(p))
            };
            // The summary and the handle share the row, one fading into the
            // other.
            let summary = motion::transition(
                ElementId::from((self.id.clone(), "summary")),
                if is_collapsed { 1.0 } else { 0.0 },
                fade(Duration::ZERO, fast),
                window,
                cx,
            );
            // The items leave at once and come back once there is room.
            let items = motion::transition(
                ElementId::from((self.id.clone(), "items")),
                if is_collapsed { 0.0 } else { 1.0 },
                if is_collapsed {
                    fade(Duration::ZERO, fast)
                } else {
                    fade(fast, motion.duration.medium)
                },
                window,
                cx,
            );
            let key = if is_collapsed {
                "@astryx.chatComposerDrawer.expand"
            } else {
                "@astryx.chatComposerDrawer.collapse"
            };
            let name = translate(cx, key, &[("label", label.clone().into())]);
            let button_id = ElementId::from((self.id.clone(), "toggle"));
            let focus = ControlFocus::new(&button_id, false, window, cx);
            // Text keeps the color it is laid out with, which a hover style
            // comes too late to change.
            let hovered = window.use_keyed_state(
                ElementId::from((self.id.clone(), "hovered")),
                cx,
                |_, _| false,
            );
            let (text, handle) = if *hovered.read(cx) {
                (c.text_primary, c.icon_primary)
            } else {
                (c.text_secondary, c.icon_secondary)
            };
            let uncontrolled = self.collapsed.is_none();
            let on_collapsed_change = self.on_collapsed_change;
            let toggle = mirror::Button::new(button_id)
                .track_focus(&focus.handle)
                .on_hover(move |&over, _, cx| {
                    hovered.update(cx, |state, cx| {
                        if *state != over {
                            *state = over;
                            cx.notify();
                        }
                    });
                })
                .relative()
                .flex_none()
                .h(px(t.space.s5))
                .mx(px(-t.space.s4))
                .cursor(CursorStyle::PointingHand)
                .aria_expanded(!is_collapsed)
                .accessibility_label(name)
                .on_click(move |_, window, cx| {
                    let next = !is_collapsed;
                    if uncontrolled {
                        state.update(cx, |collapsed, cx| {
                            *collapsed = next;
                            cx.notify();
                        });
                    }
                    if let Some(handler) = &on_collapsed_change {
                        handler(&next, window, cx);
                    }
                })
                .when(summary > 0.0, |this| {
                    this.child(
                        div()
                            .absolute()
                            .left(px(t.space.s4))
                            .right(px(t.space.s4))
                            .top_0()
                            .flex()
                            .items_center()
                            .h(px(t.space.s5))
                            .gap(px(t.space.s2))
                            .opacity(summary)
                            .map(|this| match self.collapsed_summary {
                                Some(summary) => this.child(summary),
                                None => this.child(Badge::new(count.to_string())).child(
                                    div()
                                        .text_size(px(t.text.body.size))
                                        .line_height(px(t.space.s5))
                                        .text_color(text.hsla())
                                        .child(wrapped_text(label)),
                                ),
                            }),
                    )
                })
                .when(summary < 1.0, |this| {
                    this.child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .justify_center()
                            .opacity(1.0 - summary)
                            .child(
                                div()
                                    .w(px(t.space.s5))
                                    .h(px(t.space.s0_5))
                                    .rounded(px(t.radius.full))
                                    .bg(handle.hsla()),
                            ),
                    )
                })
                .children(focus.ring(&t, t.focus.outline_color, 0.0, 0.0));
            (toggle, items)
        });

        let content = div()
            .flex()
            .flex_none()
            .flex_wrap()
            .items_start()
            .gap(px(t.space.s1))
            .children(self.children);
        let (toggle, content) = match fold {
            Some((toggle, items)) => {
                let content = content.when(items < 1.0, |this| this.opacity(items));
                let content = Unfold::new(&self.id, !is_collapsed, content, window, cx);
                (Some(toggle), content.into_any_element())
            }
            None => (None, content.into_any_element()),
        };
        let style = self.style;
        let root = div()
            .relative()
            .flex()
            .flex_col()
            .overflow_hidden()
            .px(px(t.space.s4))
            .pt(px(t.space.s3))
            .pb(px(t.space.s3 + radius))
            .mb(px(-radius))
            .map(|this| frame.apply(this))
            .bg(c.background_muted.over(surface).hsla())
            .children(toggle)
            .child(content)
            .map(|mut this| {
                this.style().refine(&style);
                this
            });
        scope(scoped, root)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_sets_each_option() {
        let drawer = ChatComposerDrawer::new("drawer")
            .count(3)
            .label("Files")
            .collapsed_summary("3 files")
            .collapsed(true)
            .default_collapsed(true)
            .on_collapsed_change(|_, _, _| {})
            .child("a")
            .child("b");
        assert_eq!(drawer.count, Some(3));
        assert_eq!(drawer.label.as_deref(), Some("Files"));
        assert!(drawer.collapsed_summary.is_some());
        assert_eq!(drawer.collapsed, Some(true));
        assert!(drawer.default_collapsed);
        assert!(drawer.on_collapsed_change.is_some());
        assert_eq!(drawer.children.len(), 2);
    }
}
