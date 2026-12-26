//! Astryx's `Breadcrumbs` and `BreadcrumbItem`: the trail of pages leading
//! to the current one.

use std::{cell::RefCell, rc::Rc, sync::Arc};

use gpui::{
    AnyElement, App, ClickEvent, CursorStyle, ElementId, Hitbox, HitboxBehavior,
    InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, canvas, prelude::FluentBuilder as _, px,
};

use crate::{
    aria::Aria as _,
    mirror::{self, div},
};
use gpui::accesskit::{Action, AriaCurrent, HasPopup};

use super::{
    DropdownMenu, DropdownMenuEntry, ElementSize, PopoverAlignment, PopoverPlacement, Text,
    TextColor, TextRole, TextWeight, astryx_values,
    focus::ControlFocus,
    href::{MiddleClick as _, open_href},
    icon::{Glyph, current_color_icon},
    side_nav::close_drawer_after,
};
use crate::{
    i18n::translate,
    theme::{ActiveTheme as _, ColorExt as _},
};

/// The least width of an item's menu (`menuStyles.popover` in Astryx's
/// `BreadcrumbItem.tsx`).
const MENU_MIN_WIDTH: f32 = 160.0;

type OnClick = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// The type of a [`Breadcrumbs`] trail.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BreadcrumbsVariant {
    /// Body text.
    #[default]
    Default,
    /// Smaller supporting text, the current page in the secondary color.
    Supporting,
}

astryx_values!(BreadcrumbsVariant { Default => "default", Supporting => "supporting" });

/// One page in a [`Breadcrumbs`] trail: a link with a URL, a button with
/// only a click handler, or plain text for the current page.
pub struct BreadcrumbItem {
    id: ElementId,
    label: SharedString,
    href: Option<SharedString>,
    on_click: Option<OnClick>,
    current: Option<bool>,
    start_icon: Option<AnyElement>,
    menu: Option<Vec<DropdownMenuEntry>>,
    menu_size: Option<ElementSize>,
}

// For `when` and `when_some` in a builder chain.
impl gpui::prelude::FluentBuilder for BreadcrumbItem {}

impl BreadcrumbItem {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            href: None,
            on_click: None,
            current: None,
            start_icon: None,
            menu: None,
            menu_size: None,
        }
    }

    /// The page's address, opened with the platform on a click.
    #[must_use]
    pub fn href(mut self, href: impl Into<SharedString>) -> Self {
        self.href = Some(href.into());
        self
    }

    /// Runs on a click, with or without a URL.
    #[must_use]
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Marks the current page, drawn as plain text whatever its URL. Unset,
    /// the last item is the current page unless another is marked; `false`
    /// opts this one out.
    #[must_use]
    pub fn current(mut self, current: bool) -> Self {
        self.current = Some(current);
        self
    }

    /// A menu the item opens instead of navigating, with the same rows as a
    /// [`DropdownMenu`]; its URL and click handler are then ignored. The
    /// item shows a chevron after its label.
    #[must_use]
    pub fn menu<E: Into<DropdownMenuEntry>>(
        mut self,
        entries: impl IntoIterator<Item = E>,
    ) -> Self {
        self.menu = Some(entries.into_iter().map(Into::into).collect());
        self
    }

    /// The size of the menu's rows: small in a supporting trail, medium
    /// otherwise, unless set.
    #[must_use]
    pub fn menu_size(mut self, size: ElementSize) -> Self {
        self.menu_size = Some(size);
        self
    }

    /// An icon before the label.
    #[must_use]
    pub fn start_icon(mut self, icon: impl IntoElement) -> Self {
        self.start_icon = Some(icon.into_any_element());
        self
    }
}

/// A breadcrumb trail, as Astryx's `Breadcrumbs`: its items in a wrapping
/// row, each after a separator (`/` by default). Items with a URL or click
/// handler are secondary-colored links, underlined on hover; the current
/// page is semibold. The trail is a navigation landmark named "Breadcrumb".
///
/// ```no_run
/// # use gpui_asterism::*;
/// Breadcrumbs::new("path")
///     .child(BreadcrumbItem::new("home", "Home").href("https://example.com"))
///     .child(BreadcrumbItem::new("projects", "Projects").href("https://example.com/projects"))
///     .child(BreadcrumbItem::new("project", "My project"));
/// ```
#[derive(IntoElement)]
pub struct Breadcrumbs {
    id: ElementId,
    items: Vec<BreadcrumbItem>,
    separator: Option<SharedString>,
    variant: BreadcrumbsVariant,
    label: Option<SharedString>,
}

impl Breadcrumbs {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            items: Vec::new(),
            separator: None,
            variant: BreadcrumbsVariant::default(),
            label: None,
        }
    }

    #[must_use]
    pub fn child(mut self, item: BreadcrumbItem) -> Self {
        self.items.push(item);
        self
    }

    #[must_use]
    pub fn children(mut self, items: impl IntoIterator<Item = BreadcrumbItem>) -> Self {
        self.items.extend(items);
        self
    }

    /// The text between items (`/` by default).
    #[must_use]
    pub fn separator(mut self, separator: impl Into<SharedString>) -> Self {
        self.separator = Some(separator.into());
        self
    }

    #[must_use]
    pub fn variant(mut self, variant: BreadcrumbsVariant) -> Self {
        self.variant = variant;
        self
    }

    /// The landmark's accessible name (Astryx's `@astryx.breadcrumbs.label`,
    /// "Breadcrumb", by default).
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

impl RenderOnce for Breadcrumbs {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let c = &t.color;
        let supporting = self.variant == BreadcrumbsVariant::Supporting;
        let role = if supporting {
            TextRole::Supporting
        } else {
            TextRole::Body
        };
        let label = self
            .label
            .unwrap_or_else(|| translate(cx, "@astryx.breadcrumbs.label", &[]));
        let separator = self.separator.unwrap_or_else(|| "/".into());
        let rem = f32::from(window.rem_size());
        let link_color = c.text_secondary.hsla();
        let current_color = if supporting {
            c.text_secondary
        } else {
            c.text_primary
        }
        .hsla();
        let marked = self.items.iter().any(|item| item.current == Some(true));
        let last = self.items.len().saturating_sub(1);
        let items = self.items.into_iter().enumerate().map(|(i, item)| {
            let current = item.current == Some(true);
            // The look of the current page is only for a marked one.
            let is_page = current || (item.current.is_none() && !marked && i == last);
            let action = !current && (item.href.is_some() || item.on_click.is_some());
            let opens_menu = item.menu.is_some();
            let content = |label_text: AnyElement, icon: Option<AnyElement>| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(t.space.s1))
                    .when_some(icon, |this, icon| {
                        this.child(div().flex().flex_none().items_center().child(icon))
                    })
                    .child(label_text)
            };
            // A link-styled button: secondary, underlined on hover.
            let link_button = |id: ElementId,
                               label: SharedString,
                               icon: Option<AnyElement>,
                               window: &mut Window,
                               cx: &mut App| {
                let focus = ControlFocus::new(&id, false, window, cx);
                let hitbox: Rc<RefCell<Option<Hitbox>>> = Rc::default();
                let label_hitbox = hitbox.clone();
                let text = Text::new(label.clone())
                    .silent()
                    .role(role)
                    .color(TextColor::Inherit)
                    .underline_when(move |window| {
                        let hitbox = label_hitbox.borrow();
                        hitbox.as_ref().is_some_and(|it| it.is_hovered(window))
                    })
                    .into_any_element();
                mirror::Button::new(id)
                    .track_focus(&focus.handle)
                    .relative()
                    .flex()
                    .items_center()
                    .gap(px(t.space.s1))
                    .py(px(t.space.s1))
                    .text_color(link_color)
                    .cursor(CursorStyle::PointingHand)
                    .accessibility_label(label)
                    .aria(move |node| {
                        if is_page {
                            node.set_aria_current(AriaCurrent::Page);
                        }
                        if opens_menu {
                            node.set_has_popup(HasPopup::Menu);
                            node.add_action(Action::Click);
                        }
                    })
                    .child(content(text, icon))
                    .child(
                        canvas(
                            move |bounds, window, _| {
                                *hitbox.borrow_mut() =
                                    Some(window.insert_hitbox(bounds, HitboxBehavior::Normal));
                            },
                            |_, (), _, _| {},
                        )
                        .absolute()
                        .inset_0(),
                    )
                    .children(focus.ring(&t, t.focus.outline_color, 0.0, 0.0))
            };
            let body: AnyElement = if let Some(entries) = item.menu {
                // Astryx's menu trigger: the link with a chevron, opening a
                // menu below its start, at least 160px wide.
                let icons = &cx.theme().astryx().icons;
                let chevron_box = t.text.supporting.size;
                let chevron = div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(chevron_box))
                    .child(current_color_icon(
                        Glyph::ChevronDown.of(icons),
                        0.75 * rem,
                        0.0,
                    ));
                let trigger_id = ElementId::NamedChild(Arc::new(item.id.clone()), "trigger".into());
                let trigger =
                    link_button(trigger_id, item.label.clone(), item.start_icon, window, cx)
                        .child(chevron);
                let size = item.menu_size.unwrap_or(if supporting {
                    ElementSize::Sm
                } else {
                    ElementSize::Md
                });
                DropdownMenu::new(item.id)
                    .trigger(trigger)
                    .has_chevron(false)
                    .placement(PopoverPlacement::Below)
                    .alignment(PopoverAlignment::Start)
                    .menu_width(px(MENU_MIN_WIDTH))
                    .row_size(size)
                    .menu_label(item.label)
                    .children(entries)
                    .into_any_element()
            } else if action {
                let href = item.href.clone();
                let on_click = close_drawer_after(item.on_click, href.is_some(), cx);
                link_button(item.id, item.label, item.start_icon, window, cx)
                    .when(href.is_some(), |this| this.role(Role::Link))
                    .middle_click_opens(href.clone())
                    .on_click(move |event, window, cx| {
                        if let Some(on_click) = &on_click {
                            on_click(event, window, cx);
                        }
                        if let Some(href) = &href {
                            open_href(href, cx);
                        }
                    })
                    .into_any_element()
            } else {
                let text = Text::new(item.label.clone())
                    .silent()
                    .role(role)
                    .weight(TextWeight::Semibold)
                    .color(TextColor::Inherit)
                    .into_any_element();
                content(text, item.start_icon)
                    .id(item.id)
                    .role(Role::Label)
                    .aria_label(item.label)
                    .when(is_page, |this| this.aria_current(AriaCurrent::Page))
                    .text_color(current_color)
                    .into_any_element()
            };
            div()
                .flex()
                .items_center()
                .gap(px(t.space.s1))
                .when(i > 0, |this| {
                    this.child(
                        div()
                            .flex()
                            .items_center()
                            .py(px(t.space.s1))
                            .text_color(link_color)
                            .child(
                                Text::new(separator.clone())
                                    .silent()
                                    .role(role)
                                    .color(TextColor::Inherit),
                            ),
                    )
                })
                .child(body)
        });
        div()
            .id(self.id)
            .role(Role::Navigation)
            .aria_label(label)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(t.space.s1))
                    .children(items),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_sets_items_and_options() {
        let trail = Breadcrumbs::new("path")
            .separator(">")
            .variant(BreadcrumbsVariant::Supporting)
            .label("Path")
            .child(BreadcrumbItem::new("home", "Home").href("/"))
            .children([BreadcrumbItem::new("here", "Here").current(true)]);
        assert_eq!(trail.items.len(), 2);
        assert_eq!(trail.separator.as_deref(), Some(">"));
        assert_eq!(trail.variant, BreadcrumbsVariant::Supporting);
        assert_eq!(trail.items[1].current, Some(true));
        assert_eq!(trail.items[0].href.as_deref(), Some("/"));
    }
}
