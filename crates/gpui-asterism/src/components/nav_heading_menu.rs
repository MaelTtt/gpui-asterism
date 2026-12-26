//! The rows a navigation heading's menu holds: Astryx's `NavHeadingMenu`.

use std::{cell::Cell, rc::Rc};

use asterism_tokens::Component;
use gpui::{
    AnyElement, App, ClickEvent, CursorStyle, ElementId, InteractiveElement as _, IntoElement,
    ParentElement, Pixels, Refineable as _, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, prelude::FluentBuilder as _,
    px,
};

use crate::mirror::{self, div};

use super::{
    AstryxValue as _, ElementSize, Text, TextRole,
    dropdown_menu::RowStop,
    focus::ControlFocus,
    href::{MiddleClick as _, open_href},
    icon::IconSlot,
    top_nav_menu::{self, Look, item_name, kept_focus, walked_by_keys},
    type_to_select::TypeToSelect,
};
use crate::{
    AsterismStyled as _,
    container::current_scoped,
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _},
};

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Closes the heading's menu around the rows rendering now, as Astryx's
/// `NavHeadingCloseContext`.
#[derive(Clone)]
pub(super) struct CloseHeadingMenu(pub(super) Rc<dyn Fn(&mut Window, &mut App)>);

/// A destination or action in a [`NavHeadingMenu`]: a label beside an icon,
/// over an optional description.
pub struct NavHeadingMenuItem {
    label: SharedString,
    description: Option<SharedString>,
    icon: Option<IconSlot>,
    href: Option<SharedString>,
    on_click: Option<ClickHandler>,
    disabled: bool,
    close_on_select: bool,
}

impl NavHeadingMenuItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            description: None,
            icon: None,
            href: None,
            on_click: None,
            disabled: false,
            close_on_select: true,
        }
    }

    /// Smaller text below the label.
    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// An icon, or an avatar, before the text.
    #[must_use]
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(IconSlot::element(icon));
        self
    }

    #[doc(hidden)]
    #[must_use]
    pub fn icon_named(mut self, name: &str) -> Self {
        self.icon = IconSlot::named(name);
        self
    }

    /// The URL it opens when picked.
    #[must_use]
    pub fn href(mut self, href: impl Into<SharedString>) -> Self {
        self.href = Some(href.into());
        self
    }

    /// Runs when it is picked, before an [`href`](Self::href) opens.
    #[must_use]
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Draw it dimmed and pick nothing. The arrow keys still reach it, so
    /// that a screen reader can read it.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether picking it closes the menu (on by default).
    #[must_use]
    pub fn close_on_select(mut self, close: bool) -> Self {
        self.close_on_select = close;
        self
    }
}

// For `when` and `when_some` in a builder chain.
impl gpui::prelude::FluentBuilder for NavHeadingMenuItem {}

enum Entry {
    Item(NavHeadingMenuItem),
    Element(AnyElement),
}

/// The menu of a [`TopNavHeading`](super::TopNavHeading) or a
/// [`SideNavHeading`](super::SideNavHeading), such as a workspace switcher,
/// as Astryx's `NavHeadingMenu`.
///
/// The arrow keys, Home, End and typing move through its items, and a pick
/// closes the menu. Other elements, such as a
/// [`Divider`](super::Divider), go between the items with `child`.
///
/// ```no_run
/// # use gpui_asterism::*;
/// SideNavHeading::new("workspace", "Harbor").menu(
///     NavHeadingMenu::new("workspaces")
///         .item(NavHeadingMenuItem::new("Harbor").on_click(|_, _, _| println!("harbor")))
///         .item(NavHeadingMenuItem::new("Lighthouse").description("Signals"))
///         .child(Divider::horizontal())
///         .item(NavHeadingMenuItem::new("New workspace").icon(Icon::new(IconName::Info))),
/// );
/// ```
#[derive(IntoElement)]
pub struct NavHeadingMenu {
    id: ElementId,
    size: ElementSize,
    min_width: Option<Pixels>,
    entries: Vec<Entry>,
    style: StyleRefinement,
}

impl NavHeadingMenu {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            size: ElementSize::default(),
            min_width: None,
            entries: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    #[must_use]
    pub fn item(mut self, item: NavHeadingMenuItem) -> Self {
        self.entries.push(Entry::Item(item));
        self
    }

    #[must_use]
    pub fn items(mut self, items: impl IntoIterator<Item = NavHeadingMenuItem>) -> Self {
        self.entries.extend(items.into_iter().map(Entry::Item));
        self
    }

    /// The padding of the items and the width the menu does not go below:
    /// 160, 200 or 240 pixels.
    #[must_use]
    pub fn size(mut self, size: ElementSize) -> Self {
        self.size = size;
        self
    }

    /// The width it does not go below, in place of its size's.
    #[must_use]
    pub fn min_width(mut self, width: impl Into<Pixels>) -> Self {
        self.min_width = Some(width.into());
        self
    }
}

/// Elements between the items, after those added before them.
impl ParentElement for NavHeadingMenu {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.entries
            .extend(elements.into_iter().map(Entry::Element));
    }
}

impl Styled for NavHeadingMenu {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for NavHeadingMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id,
            size,
            min_width,
            entries,
            style,
        } = self;
        let close = current_scoped::<CloseHeadingMenu>(cx);
        let typed = window
            .use_keyed_state((id.clone(), "typeahead"), cx, |_, _| {
                Rc::new(TypeToSelect::default())
            })
            .read(cx)
            .clone();
        // Tab reaches one item, the last to have had focus.
        let current = window
            .use_keyed_state((id.clone(), "current"), cx, |_, _| {
                Rc::new(Cell::new(None::<usize>))
            })
            .read(cx)
            .clone();
        let items: Vec<&NavHeadingMenuItem> = entries
            .iter()
            .filter_map(|entry| match entry {
                Entry::Item(item) => Some(item),
                Entry::Element(_) => None,
            })
            .collect();
        let stops: Vec<RowStop> = items
            .iter()
            .enumerate()
            .map(|(i, item)| {
                RowStop::new(
                    kept_focus(
                        ElementId::Name(format!("{id}-item-{i}-focus").into()),
                        window,
                        cx,
                    ),
                    item_name(&item.label, item.description.as_ref()),
                )
            })
            .collect();
        if let Some(focused) = stops.iter().position(|stop| stop.focus.is_focused(window)) {
            current.set(Some(focused));
        }
        let tab_stop = current
            .get()
            .filter(|&i| items.get(i).is_some_and(|item| !item.disabled))
            .or_else(|| items.iter().position(|item| !item.disabled));

        let mut i = 0;
        let mut rows = Vec::with_capacity(entries.len());
        for entry in entries {
            rows.push(match entry {
                Entry::Element(element) => element,
                Entry::Item(item) => {
                    let row = Row {
                        id: ElementId::Name(format!("{id}-item-{i}").into()),
                        name: stops[i].label.clone(),
                        focus: ControlFocus::with_handle(stops[i].focus.clone(), false, window),
                        tab_stop: tab_stop == Some(i),
                        size,
                        close: close.clone().filter(|_| item.close_on_select),
                        item,
                    };
                    i += 1;
                    row.into_any_element()
                }
            });
        }

        let base = cx.tokens();
        let scoped = scoped_tokens(
            &base,
            Component::NavHeadingMenu,
            &[("size", size.astryx_name())],
            cx,
        );
        let t = scoped.clone().unwrap_or(base);
        // Astryx hard-codes these in NavHeadingMenu.tsx.
        let least = min_width.unwrap_or(px(match size {
            ElementSize::Sm => 160.0,
            ElementSize::Md => 200.0,
            ElementSize::Lg => 240.0,
        }));
        let list = div()
            .id(id)
            .key_context(top_nav_menu::CONTEXT)
            // A heading's menu is already one, around it.
            .when(close.is_none(), |this| this.role(Role::Menu))
            .flex()
            .flex_col()
            .gap(px(t.space.s0_5))
            .min_w(least)
            .children(rows);
        let mut list = walked_by_keys(list, stops, typed);
        list.style().refine(&style);
        scope(scoped, list)
    }
}

#[derive(IntoElement)]
struct Row {
    id: ElementId,
    name: SharedString,
    focus: ControlFocus,
    tab_stop: bool,
    size: ElementSize,
    close: Option<CloseHeadingMenu>,
    item: NavHeadingMenuItem,
}

impl RenderOnce for Row {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id,
            name,
            focus,
            tab_stop,
            size,
            close,
            item,
        } = self;
        let look = Look::of(
            Some((
                Component::NavHeadingMenuItem,
                &[("size", size.astryx_name())],
            )),
            |t| t.color.text_primary,
            window,
            cx,
        );
        let t = look.t.clone();
        let disabled = item.disabled;
        let (block, inline) = match size {
            ElementSize::Sm => (t.space.s1, t.space.s2),
            ElementSize::Md => (t.space.s2, t.space.s2),
            ElementSize::Lg => (t.space.s3, t.space.s3),
        };
        let over = look.hover.hsla();
        let fill = if focus.handle.is_focused(window) {
            Some(over)
        } else {
            look.fill.map(|fill| fill.hsla())
        };
        let (on_click, href) = (item.on_click, item.href);
        let row = look
            .frame
            .apply(mirror::Button::new(id))
            .role(Role::MenuItem)
            .accessibility_label(name)
            .track_focus(&focus.handle)
            .tab_stop(tab_stop)
            .disabled(disabled)
            .relative()
            .w_full()
            .flex_row()
            .items_center()
            .justify_start()
            .gap(px(t.space.s2))
            .py(px(block))
            .px(px(inline))
            .font_stack(cx.theme().body_font())
            .type_style(&t.text.label)
            .text_color(look.ink.hsla())
            .when_some(fill, |this, fill| this.bg(fill))
            .map(|this| {
                if disabled {
                    return this.cursor(CursorStyle::Arrow).opacity(0.5);
                }
                this.cursor(CursorStyle::PointingHand)
                    .hover(move |s| s.bg(over))
                    .middle_click_opens(href.clone())
                    .on_click(move |event, window, cx| {
                        if let Some(on_click) = &on_click {
                            on_click(event, window, cx);
                        }
                        if let Some(href) = &href {
                            open_href(href, cx);
                        }
                        if let Some(CloseHeadingMenu(close)) = &close {
                            close(window, cx);
                        }
                    })
            })
            .children(item.icon.map(|icon| {
                div()
                    .flex()
                    .flex_none()
                    .text_color(t.color.icon_secondary.hsla())
                    .child(icon.resolve(window, cx))
            }))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(Text::new(item.label).max_lines(1).silent())
                    .children(item.description.map(|description| {
                        Text::new(description)
                            .role(TextRole::Supporting)
                            .max_lines(1)
                            .silent()
                    })),
            )
            .children(focus.inset_ring(&t, t.focus.outline_color, t.radius.element));
        scope(look.scoped, row)
    }
}
