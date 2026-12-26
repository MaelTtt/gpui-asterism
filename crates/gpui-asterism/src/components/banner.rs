use std::{any::Any, rc::Rc};

use asterism_tokens::{Component, Property, TypeStyle};
use gpui::{
    AnyElement, App, ClickEvent, ElementId, FocusHandle, InteractiveElement as _, IntoElement,
    ParentElement, Refineable as _, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, WeakFocusHandle, Window,
    prelude::FluentBuilder as _, px, rems,
};

use crate::{aria::Aria as _, mirror::div};

use super::{
    Button, ButtonVariant, ElementSize, Elevation, Tooltip, drop_shadows,
    icon::{Glyph, current_color_icon, icon, turned},
    padding_box,
    wrapped_text::{exact_text, wrapped_text},
};
use crate::{
    AsterismStyled as _,
    components::{AstryxValue as _, astryx_values},
    container::{AlignsEdges, publish_scoped},
    i18n::translate,
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _, shadows},
};

/// The status icon, Astryx Icon's `md` size (1.25rem in `Icon.tsx`).
const STATUS_ICON_SIZE: f32 = 20.0;
/// The dismiss and expand icons, Astryx Icon's `sm` size (1rem).
const CONTROL_ICON_SIZE: f32 = 16.0;
/// The message's flex basis when the header has end content, so the end
/// area wraps to its own row before the title shrinks to a word per line
/// (8rem in Astryx's `Banner.tsx`).
const MESSAGE_BASIS_REM: f32 = 8.0;

/// The meaning of a [`Banner`], which sets its colors and icon.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BannerStatus {
    #[default]
    Info,
    Warning,
    Error,
    Success,
}

astryx_values!(BannerStatus { Info => "info", Warning => "warning", Error => "error", Success => "success" });

/// How a [`Banner`] sits on the page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BannerContainer {
    /// A standalone card with rounded corners.
    #[default]
    Card,
    /// A full-width section banner with square corners.
    Section,
}

astryx_values!(BannerContainer { Card => "card", Section => "section" });

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type OpenHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// A persistent status message, as Astryx's `Banner`: a header in the
/// status color with an icon, a title, an optional description and end
/// content, and an optional content area below it.
///
/// Children go in the content area, which is collapsible by default: a
/// chevron button in the header shows and hides it, starting closed (see
/// [`default_open`](Self::default_open)), or as [`open`](Self::open) says
/// when set. [`on_open_change`](Self::on_open_change) reports the next state.
/// A dismissable banner hides itself when its dismiss button is clicked,
/// reports it through [`on_dismiss`](Self::on_dismiss), and returns focus
/// to where it was before it entered the banner.
///
/// ```no_run
/// # use gpui_asterism::*;
/// Banner::new("saved", BannerStatus::Success, "Changes saved")
///     .description("Your profile is up to date.")
///     .dismissable(true)
///     .on_dismiss(|_, _, _| println!("dismissed"));
/// ```
#[derive(IntoElement)]
pub struct Banner {
    id: ElementId,
    status: BannerStatus,
    title: SharedString,
    description: Option<SharedString>,
    icon: Option<AnyElement>,
    dismissable: bool,
    dismiss_label: Option<SharedString>,
    on_dismiss: Option<ClickHandler>,
    end_content: Option<AnyElement>,
    /// Whether the end content is a ghost [`Button`], which Astryx pulls
    /// into the header's padding at the end area's edges.
    end_content_ghost: bool,
    container: BannerContainer,
    elevation: Elevation,
    collapsible: bool,
    open: Option<bool>,
    default_open: bool,
    on_open_change: Option<OpenHandler>,
    role: Option<Role>,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

/// A banner's state across frames.
struct BannerState {
    dismissed: bool,
    /// Whether an uncontrolled banner shows its content.
    open: bool,
    /// Tracked on the frame, to tell focus inside the banner from focus
    /// outside it.
    frame: FocusHandle,
    /// What had focus before it entered the banner: dismissing removes the
    /// focused button, and Astryx hands focus back there.
    origin: Option<WeakFocusHandle>,
}

impl Banner {
    pub fn new(
        id: impl Into<ElementId>,
        status: BannerStatus,
        title: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            status,
            title: title.into(),
            description: None,
            icon: None,
            dismissable: false,
            dismiss_label: None,
            on_dismiss: None,
            end_content: None,
            end_content_ghost: false,
            container: BannerContainer::default(),
            elevation: Elevation::None,
            collapsible: true,
            open: None,
            default_open: false,
            on_open_change: None,
            role: None,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// Supporting text below the title.
    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Replaces the status icon.
    #[must_use]
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    /// Shows a dismiss button at the end of the header.
    #[must_use]
    pub fn dismissable(mut self, dismissable: bool) -> Self {
        self.dismissable = dismissable;
        self
    }

    /// The dismiss button's accessible name and tooltip, already
    /// translated. By default the tooltip says "Dismiss" and the name adds
    /// the title, so stacked banners are told apart (Astryx's
    /// `@astryx.banner.dismiss` and `.dismissTitled`, see [`crate::i18n`]).
    #[must_use]
    pub fn dismiss_label(mut self, label: impl Into<SharedString>) -> Self {
        self.dismiss_label = Some(label.into());
        self
    }

    /// Called when the dismiss button is clicked, as the banner hides.
    #[must_use]
    pub fn on_dismiss(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_dismiss = Some(Rc::new(handler));
        self
    }

    /// Actions at the end of the header, such as a [`Button`]. They wrap to
    /// a row of their own when the header is too narrow for them and the
    /// text.
    #[must_use]
    pub fn end_content(mut self, content: impl IntoElement + 'static) -> Self {
        self.end_content_ghost = (&content as &dyn Any)
            .downcast_ref::<Button>()
            .is_some_and(Button::is_ghost);
        self.end_content = Some(content.into_any_element());
        self
    }

    #[must_use]
    pub fn container(mut self, container: BannerContainer) -> Self {
        self.container = container;
        self
    }

    /// A resting shadow, for a banner floating over content.
    #[must_use]
    pub fn elevation(mut self, elevation: Elevation) -> Self {
        self.elevation = elevation;
        self
    }

    /// Whether the children sit behind an expand and collapse toggle (the
    /// default). When not, they always show.
    #[must_use]
    pub fn collapsible(mut self, collapsible: bool) -> Self {
        self.collapsible = collapsible;
        self
    }

    /// Whether a collapsible banner shows its children, whatever the toggle
    /// does: the toggle reports the next state through
    /// [`on_open_change`](Self::on_open_change).
    #[must_use]
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Whether a collapsible banner without [`open`](Self::open) starts
    /// with its children shown. Closed by default.
    #[must_use]
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    /// Called with the next open state when the toggle is clicked, by
    /// reference so `cx.listener` fits.
    #[must_use]
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    /// The banner's accessible role; it has none by default, as the status
    /// only sets its look. [`Role::Alert`], for an urgent message only, goes
    /// on the title and description alone, so assistive technology announces
    /// the message without the controls and the content area.
    #[must_use]
    pub fn role(mut self, role: Role) -> Self {
        self.role = Some(role);
        self
    }
}

impl Styled for Banner {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The content area's children.
impl ParentElement for Banner {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Banner {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let default_open = self.default_open;
        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| BannerState {
            dismissed: false,
            open: default_open,
            frame: cx.focus_handle(),
            origin: None,
        });
        if state.read(cx).dismissed {
            return div().hidden().into_any_element();
        }
        let frame_focus = state.read(cx).frame.clone();
        // Astryx remembers the element focus comes from as it enters; here
        // it is whatever last had focus outside the banner when it drew.
        if let Some(focused) = window.focused(cx)
            && !frame_focus.contains_focused(window, cx)
        {
            state.update(cx, |state, _| state.origin = Some(focused.downgrade()));
        }
        let uncontrolled = self.open.is_none();
        self.open = Some(self.open.unwrap_or(state.read(cx).open));
        let is_open = self.open == Some(true);

        // The chevron turns over to point up while open, on Astryx's
        // `--duration-fast` and `--ease-standard`; under reduced motion it
        // turns at once.
        let chevron = turned(
            ElementId::Name(format!("{}-chevron", self.id).into()),
            if is_open { 180.0 } else { 0.0 },
            window,
            cx,
        );
        let icons = cx.theme().astryx().icons;
        let t = cx.tokens();
        let status = self.status.astryx_name();
        let container = self.container.astryx_name();
        let frame_props = [
            ("container", container),
            ("elevation", self.elevation.astryx_name()),
        ];
        let header_props = [("container", container), ("status", status)];
        let status_props = [("status", status)];

        // The header scopes the status colors a theme sets on it, and the
        // content area the text colors.
        let header_tokens = scoped_tokens(&t, Component::Banner, &header_props, cx);
        let content_tokens = scoped_tokens(&t, Component::BannerContent, &header_props, cx);
        let h = header_tokens.as_ref().unwrap_or(&t);
        let (fill, on_fill, glyph) = match self.status {
            BannerStatus::Info => (h.color.info_muted, h.color.on_info_muted, Glyph::Info),
            BannerStatus::Warning => (
                h.color.warning_muted,
                h.color.on_warning_muted,
                Glyph::Warning,
            ),
            BannerStatus::Error => (h.color.error_muted, h.color.on_error_muted, Glyph::Error),
            BannerStatus::Success => (
                h.color.success_muted,
                h.color.on_success_muted,
                Glyph::Success,
            ),
        };
        let themed = h.component(Component::Banner, &header_props);
        let fill = themed
            .color(Property::BackgroundColor, on_fill)
            .unwrap_or(fill);
        let on_fill = themed.color(Property::Color, on_fill).unwrap_or(on_fill);
        let icon_color = h
            .component(Component::BannerIcon, &status_props)
            .color(Property::Color, on_fill)
            .unwrap_or(on_fill);
        let title_color = h
            .component(Component::BannerTitle, &[])
            .color(Property::Color, on_fill)
            .unwrap_or(on_fill);
        let description_color = h
            .component(Component::BannerDescription, &[])
            .color(Property::Color, on_fill)
            .unwrap_or(on_fill);

        // Astryx rounds each part with `--_banner-radius`, falling back to
        // the container radius. A theme's `border-radius` on the banner
        // target lands on the header element alone, every corner, whatever
        // the container and content.
        let radius = t.radius.container;
        let themed_header_corners = themed.edges(Property::BorderRadius);
        let card = self.container == BannerContainer::Card;

        let has_children = !self.children.is_empty();
        let has_toggle = self.collapsible && has_children;
        let open = !self.collapsible || is_open;
        let show_content = has_children && open;
        let has_end_content = self.end_content.is_some();
        let has_end_area = has_end_content || self.dismissable || has_toggle;
        let single_line = self.description.is_none() && (has_end_content || self.dismissable);

        let (inset, outset): (Vec<_>, Vec<_>) = shadows(self.elevation.layers(&t))
            .into_iter()
            .partition(|shadow| shadow.inset);
        let frame_corners = if card && self.elevation != Elevation::None {
            [radius; 4]
        } else {
            [0.0; 4]
        };
        let header_corners = themed_header_corners.unwrap_or(match (card, show_content) {
            (false, _) => [0.0; 4],
            (true, false) => [radius; 4],
            (true, true) => [radius, radius, 0.0, 0.0],
        });

        let title_style = TypeStyle {
            weight: t.font.weight.semibold,
            ..t.text.label
        };
        let description_style = TypeStyle {
            weight: t.font.weight.normal,
            ..t.text.supporting
        };

        let status_icon = match self.icon {
            Some(custom) => div()
                .flex()
                .flex_none()
                .items_center()
                .text_color(icon_color.hsla())
                .child(custom)
                .into_any_element(),
            None => icon(glyph.of(icons), STATUS_ICON_SIZE, icon_color.hsla()).into_any_element(),
        };

        let alert = self.role == Some(Role::Alert);
        let said = alert.then(|| match &self.description {
            Some(description) => format!("{} {description}", self.title).into(),
            None => self.title.clone(),
        });
        let message = div()
            .id(ElementId::Name(format!("{}-message", self.id).into()))
            .when_some(said, |this, said: SharedString| {
                this.role(Role::Alert).aria_label(said).aria_live(true)
            })
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .when(has_end_content, |this| {
                this.flex_basis(rems(MESSAGE_BASIS_REM))
            })
            .child(
                div()
                    .text_color(title_color.hsla())
                    .type_style(&title_style)
                    // Whether the end area fits beside a title close to the
                    // message's basis turns on less than a pixel.
                    .child(if alert {
                        exact_text(self.title.clone())
                    } else {
                        exact_text(self.title.clone()).read(window, cx)
                    }),
            )
            .when_some(self.description, |this, description| {
                let description = wrapped_text(description);
                this.child(
                    div()
                        .text_color(description_color.hsla())
                        .type_style(&description_style)
                        .child(if alert {
                            description
                        } else {
                            description.read(window, cx)
                        }),
                )
            });

        let toggle = has_toggle.then(|| {
            let label = translate(
                cx,
                if is_open {
                    "@astryx.banner.collapse"
                } else {
                    "@astryx.banner.expand"
                },
                &[],
            );
            let next = !is_open;
            let state = state.clone();
            let on_open_change = self.on_open_change.clone();
            let button = Button::new(
                ElementId::Name(format!("{}-toggle", self.id).into()),
                label.clone(),
            )
            .variant(ButtonVariant::Ghost)
            .size(ElementSize::Sm)
            .icon_only(true)
            .expanded(is_open)
            .text_primary(on_fill)
            .child(current_color_icon(
                Glyph::ChevronDown.of(icons),
                CONTROL_ICON_SIZE,
                chevron,
            ))
            .on_click(move |_, window, cx| {
                if uncontrolled {
                    state.update(cx, |state, cx| {
                        state.open = next;
                        cx.notify();
                    });
                }
                if let Some(handler) = &on_open_change {
                    handler(&next, window, cx);
                }
            });
            Tooltip::new(
                ElementId::Name(format!("{}-toggle-tooltip", self.id).into()),
                button,
            )
            .content(label)
        });
        let dismiss = self.dismissable.then(|| {
            // The tooltip stays short; the name tells stacked banners apart.
            let dismiss = translate(cx, "@astryx.banner.dismiss", &[]);
            let tooltip = self.dismiss_label.clone().unwrap_or(dismiss.clone());
            let label = self.dismiss_label.unwrap_or_else(|| {
                translate(
                    cx,
                    "@astryx.banner.dismissTitled",
                    &[
                        ("dismiss", dismiss.into()),
                        ("title", self.title.clone().into()),
                    ],
                )
            });
            let button = Button::new(
                ElementId::Name(format!("{}-dismiss", self.id).into()),
                label,
            )
            .variant(ButtonVariant::Ghost)
            .size(ElementSize::Sm)
            .icon_only(true)
            .text_primary(on_fill)
            .child(current_color_icon(
                Glyph::Close.of(icons),
                CONTROL_ICON_SIZE,
                0.0,
            ))
            .on_click({
                let (state, on_dismiss) = (state.clone(), self.on_dismiss.clone());
                move |event, window, cx| {
                    let origin = state.update(cx, |state, cx| {
                        state.dismissed = true;
                        cx.notify();
                        state.origin.take()
                    });
                    if let Some(handler) = &on_dismiss {
                        handler(event, window, cx);
                    }
                    // Only to an element still on screen, as Astryx checks
                    // `isConnected`.
                    if let Some(origin) = origin.and_then(|origin| origin.upgrade())
                        && origin.is_rendered(window)
                    {
                        window.focus(&origin, cx);
                    }
                }
            });
            Tooltip::new(
                ElementId::Name(format!("{}-dismiss-tooltip", self.id).into()),
                button,
            )
            .content(tooltip)
        });
        // Astryx pulls the end area into the header's padding by a spacing
        // step on a side where a ghost button is the first or last element
        // (edge compensation). The built-in controls are ghost buttons, but
        // each is followed by its tooltip's element, so never last.
        let ghost_first = if has_end_content {
            self.end_content_ghost
        } else {
            has_toggle || self.dismissable
        };
        let ghost_last = self.end_content_ghost && !has_toggle && !self.dismissable;
        let end_area = has_end_area.then(|| {
            div()
                .flex()
                .flex_none()
                .flex_wrap()
                .items_center()
                .justify_end()
                .gap(px(t.space.s2))
                .max_w_full()
                .text_color(t.color.text_primary.hsla())
                // No `margin-inline-start: auto`: Astryx sets it, but the
                // edge compensation's null default, applied after it, unsets it.
                .when(ghost_first, |this| this.ml(px(-t.space.s2)))
                .when(ghost_last, |this| this.mr(px(-t.space.s2)))
                .my(px(t.space.s2 - t.space.s3))
                .children(
                    self.end_content
                        .map(|content| publish_scoped(AlignsEdges(true), content)),
                )
                .children(toggle)
                .children(dismiss)
        });

        let [tl, tr, br, bl] = header_corners;
        let header = div()
            .flex()
            .flex_wrap()
            .map(|this| {
                if single_line {
                    this.items_center()
                } else {
                    this.items_start()
                }
            })
            .gap_x(px(t.space.s2))
            .gap_y(px(t.space.s3))
            .py(px(t.space.s3))
            .px(px(t.space.s4))
            .rounded_tl(px(tl))
            .rounded_tr(px(tr))
            .rounded_br(px(br))
            .rounded_bl(px(bl))
            .bg(fill.hsla())
            .text_color(on_fill.hsla())
            .child(status_icon)
            .child(message)
            .children(end_area);

        let content = show_content.then(|| {
            let ct = content_tokens.as_ref().unwrap_or(&t);
            let content_radius = if card { radius } else { 0.0 };
            let area = div()
                .py(px(t.space.s3))
                .px(px(t.space.s4))
                .bg(ct.color.background_card.hsla())
                .border_l(px(t.size.border_width))
                .border_r(px(t.size.border_width))
                .border_b(px(t.size.border_width))
                .border_color(ct.color.border.hsla())
                .rounded_bl(px(content_radius))
                .rounded_br(px(content_radius))
                .children(self.children);
            scope(content_tokens, area)
        });

        let frame_themed = t.component(Component::BannerFrame, &frame_props);
        let frame_corners = frame_themed
            .edges(Property::BorderRadius)
            .unwrap_or(frame_corners);
        let style = self.style;
        div()
            .id(self.id)
            .when_some(self.role.filter(|_| !alert), |this, role| this.role(role))
            .track_focus(&frame_focus)
            .relative()
            .flex()
            .flex_col()
            // GPUI measures text's min-content width unwrapped, where CSS
            // takes its longest word, so the automatic minimum would keep a
            // banner in a row from shrinking and wrapping its text.
            .min_w_0()
            .font_stack(cx.theme().body_font())
            .rounded_tl(px(frame_corners[0]))
            .rounded_tr(px(frame_corners[1]))
            .rounded_br(px(frame_corners[2]))
            .rounded_bl(px(frame_corners[3]))
            .when(!outset.is_empty(), |this| {
                this.child(drop_shadows(outset, frame_corners, 0.0))
            })
            .child(scope(header_tokens, header))
            .children(content)
            .when(!inset.is_empty(), |this| {
                this.child(padding_box(0.0, frame_corners).shadow(inset))
            })
            .map(|mut this| {
                this.style().refine(&style);
                this
            })
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn banner_builder() {
        let banner = Banner::new("b", BannerStatus::Error, "Upload failed")
            .description("Too large")
            .icon(div())
            .dismissable(true)
            .dismiss_label("Close")
            .on_dismiss(|_, _, _| {})
            .end_content(div())
            .container(BannerContainer::Section)
            .elevation(Elevation::Med)
            .collapsible(false)
            .open(true)
            .default_open(true)
            .on_open_change(|_, _, _| {})
            .role(Role::Alert)
            .child("details");
        assert_eq!(banner.status, BannerStatus::Error);
        assert_eq!(banner.title.as_ref(), "Upload failed");
        assert_eq!(banner.description.as_deref(), Some("Too large"));
        assert!(banner.icon.is_some() && banner.end_content.is_some());
        assert!(banner.dismissable && banner.on_dismiss.is_some());
        assert_eq!(banner.dismiss_label.as_deref(), Some("Close"));
        assert_eq!(banner.container, BannerContainer::Section);
        assert_eq!(banner.elevation, Elevation::Med);
        assert!(!banner.collapsible && banner.open == Some(true) && banner.default_open);
        assert!(banner.on_open_change.is_some());
        assert_eq!(banner.role, Some(Role::Alert));
        assert_eq!(banner.children.len(), 1);
    }
}
