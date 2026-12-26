//! Astryx components. Each follows its Astryx web counterpart's variants,
//! sizes and token usage; behavior comes from GPUI Kit's `gpui-base`.

mod alert_dialog;
mod app_shell;
mod aspect_ratio;
mod avatar;
mod avatar_group;
mod badge;
mod banner;
mod blockquote;
mod bottom_sheet;
mod breadcrumbs;
mod button;
mod button_group;
mod calendar;
mod calendar_popup;
mod card;
mod carousel;
mod center;
mod chat;
mod checkbox;
mod checkbox_list;
mod chrome_line;
mod citation;
mod clickable_card;
mod code;
mod code_block;
mod code_language;
mod code_lines;
mod code_text;
mod code_tokens;
mod collapsible;
mod command_palette;
mod comment_pin;
mod complex_selector;
mod context_menu;
mod copied;
mod cut_text;
mod dashed;
mod date_entry;
mod date_grid;
mod date_input;
mod date_parse;
mod date_range_input;
mod date_time_input;
mod decoration;
mod dialog;
mod divider;
mod drawer;
mod dropdown_menu;
mod empty_state;
mod endless;
mod field;
mod field_status;
mod file_input;
mod file_types;
mod flow;
mod focus;
mod focus_within;
mod form_layout;
mod glide;
mod grid;
mod hover_card;
mod icon;
mod icon_element;
mod indicator;
mod info_tip;
mod input_group;
mod kbd;
mod keyboard_hint;
mod layout;
mod lightbox;
mod line_break;
mod link;
mod list;
mod list_reorder;
mod markdown;
mod media_theme;
mod menu_bar;
mod menu_hover;
mod metadata_list;
mod mobile_nav;
mod modal;
mod more_menu;
mod multi_selector;
mod nav_heading_menu;
mod nav_icon;
mod nested_press;
mod number_input;
mod number_parse;
mod one_stop;
mod option_layer;
mod outline;
mod overflow_list;
mod overlay;
mod pagination;
mod popover;
mod power_search;
mod progress_bar;
mod radio;
mod radio_keys;
mod resizable;
mod scroll_bar;
mod scroll_chain;
mod scrollable_area;
mod search_list;
mod search_source;
mod section;
mod segmented;
mod selectable_card;
mod selection;
mod selector;
mod selector_field;
mod sheet_drag;
mod side_nav;
mod skeleton;
pub(crate) mod skip_ink;
mod slider;
mod smooth_scroll;
mod spinner;
mod stack;
mod status_dot;
mod stepper;
mod switch;
mod table;
mod table_filter;
mod table_load_more;
mod table_pagination;
mod table_selection_toolbar;
mod table_sticky;
mod tabs;
mod text;
mod text_area;
mod text_field;
mod text_input;
mod text_menu;
mod thumbnail;
mod time_entry;
mod time_input;
mod time_options;
mod time_parse;
mod timer;
mod timestamp;
mod title_bar;
mod toast;
mod toggle_button;
mod token;
mod tokenizer;
mod toolbar;
mod tooltip;
mod top_nav;
mod top_nav_menu;
mod transfer_list;
mod transfer_list_selector;
mod tree_list;
mod truncate;
mod type_to_select;
mod typeahead;
mod unfold;
mod virtual_rows;
mod visually_hidden;
pub(crate) mod wrapped_text;
mod zoom_stage;

pub use alert_dialog::AlertDialog;
pub use app_shell::{AppShell, AppShellBreakpoint, AppShellVariant};
pub use aspect_ratio::{AspectRatio, AspectRatioFit};
pub use avatar::{Avatar, AvatarShape, AvatarSize, AvatarStatusDot, AvatarStatusDotVariant};
pub use avatar_group::{AvatarGroup, AvatarGroupOverflow};
pub use badge::{Badge, BadgeVariant};
pub use banner::{Banner, BannerContainer, BannerStatus};
pub use blockquote::Blockquote;
pub use bottom_sheet::{BottomSheet, BottomSheetHeight, BottomSheetSnapPoint};
pub use breadcrumbs::{BreadcrumbItem, Breadcrumbs, BreadcrumbsVariant};
pub use button::{Button, ButtonVariant, IconButton};
pub use button_group::ButtonGroup;
pub use calendar::{Calendar, CalendarHandle, CalendarValue};
pub use card::{Card, CardVariant};
pub use carousel::{Carousel, CarouselHandle};
pub use center::{Center, CenterAxis};
pub use chat::{
    ChatBubbleGroup, ChatComposer, ChatComposerDrawer, ChatComposerFile, ChatComposerInput,
    ChatComposerInputHandle, ChatComposerInsert, ChatComposerStatus, ChatComposerStatusPosition,
    ChatComposerToken, ChatComposerTrigger, ChatDensity, ChatLayout, ChatLayoutScrollButton,
    ChatMessage, ChatMessageBubble, ChatMessageBubbleVariant, ChatMessageList, ChatMessageMetadata,
    ChatMessageSender, ChatMessageStatus, ChatPastedTextToken, ChatSendButton, ChatSystemMessage,
    ChatSystemMessageVariant, ChatTokenizedText, ChatToolCall, ChatToolCallStatus, ChatToolCalls,
};
pub use checkbox::Checkbox;
pub use checkbox_list::{CheckboxList, CheckboxListItem};
pub use citation::{Citation, CitationVariant};
pub use clickable_card::ClickableCard;
pub use code::{Code, CodeColor, CodeSize};
pub use code_block::{CodeBlock, CodeBlockContainer, CodeBlockSize};
pub use code_language::CodeLanguage;
pub use code_tokens::TokenKind as CodeTokenKind;
pub use collapsible::{
    Collapsible, CollapsibleChevronPosition, CollapsibleDensity, CollapsibleGroup,
    CollapsibleGroupType,
};
pub use command_palette::{
    CommandPalette, CommandPaletteEmpty, CommandPaletteFooter, CommandPaletteGroup,
    CommandPaletteInput, CommandPaletteItem, CommandPaletteList,
};
pub use comment_pin::{CommentPin, CommentUser, CommentUserKind};
pub use complex_selector::ComplexSelector;
pub use context_menu::{
    ContextMenu, ContextMenuCheckboxItem, ContextMenuDivider, ContextMenuGroup, ContextMenuItem,
    ContextMenuRadioGroup, ContextMenuRadioItem, ContextMenuSubMenu, OpenContextMenu,
};
pub use date_grid::DateRange;
pub use date_input::{DateInput, DateInputFormat};
pub use date_parse::DateInputEntryError;
pub use date_range_input::{DateRangeInput, DateRangePreset};
pub use date_time_input::DateTimeInput;
pub use dialog::{
    Dialog, DialogHeader, DialogPosition, DialogPurpose, DialogVariant, EdgeCompensation,
};
pub use divider::{Divider, DividerVariant};
pub use drawer::{Drawer, DrawerHeader, DrawerSide};
pub use dropdown_menu::{
    DropdownMenu, DropdownMenuCheckboxItem, DropdownMenuDivider, DropdownMenuEntry,
    DropdownMenuGroup, DropdownMenuItem, DropdownMenuItemVariant, DropdownMenuRadioGroup,
    DropdownMenuRadioItem, DropdownMenuSubMenu, DropdownMenuSubMenuPresentation,
};
pub use empty_state::EmptyState;
#[doc(hidden)]
pub use endless::hold_timed_animations;
pub use field::FieldStatusVariant;
pub use field_status::{FieldStatus, FieldStatusPlacement};
pub use file_input::{FileInput, FileInputMode};
pub use form_layout::{FormLayout, FormLayoutDirection, FormOptionality};
pub use grid::{Grid, GridAlign, GridColumns, GridRepeat, GridSpan, GridSpanColumns};
pub use hover_card::{HoverCard, HoverCardFocusTrigger};
pub use icon::Glyph as IconName;
pub use icon_element::{Icon, IconColor, IconSize};
pub use info_tip::{InfoTip, InfoTipSize};
pub(crate) use input_group::{GROUP_DISABLED_OPACITY, GroupMember, RowLayer, RowLayers};
pub use input_group::{InputGroup, InputGroupText};
pub use kbd::{Kbd, shortcut};
pub use layout::{Layout, LayoutContent, LayoutFooter, LayoutHeader, LayoutHeight, LayoutPanel};
pub use lightbox::{Lightbox, LightboxMedia};
pub use link::Link;
pub use list::{ItemAlign, List, ListDensity, ListEdge, ListItem, ListStyle};
pub use list_reorder::{ReorderMove, Reorderable};
pub use markdown::{
    Markdown, MarkdownCode, MarkdownContentAlign, MarkdownDensity, MarkdownDisplay,
    MarkdownHeadings, MarkdownImage, MarkdownMath, MarkdownSource,
};
pub use media_theme::{MediaTheme, MediaThemeMode};
pub use menu_bar::{MenuBar, ToggleMenuBar};
pub use metadata_list::{
    MetadataLabelPosition, MetadataList, MetadataListColumns, MetadataListItem,
};
pub use mobile_nav::{MobileNav, MobileNavSide, MobileNavToggle};
pub use more_menu::MoreMenu;
pub use multi_selector::{MultiSelector, MultiSelectorItem, MultiSelectorTriggerDisplay};
pub use nav_heading_menu::{NavHeadingMenu, NavHeadingMenuItem};
pub use nav_icon::NavIcon;
pub use number_input::{EntryErrorBehavior, NumberInput};
pub use number_parse::NumberInputEntryError;
pub use outline::{Outline, OutlineDensity, OutlineItem};
pub use overflow_list::{OverflowCollapse, OverflowList};
pub use overlay::{Overlay, OverlayAlign, OverlayPosition, OverlayScrim, OverlayShowOn};
pub use pagination::{PageRangeItem, Pagination, PaginationSize, PaginationVariant, page_range};
pub use popover::{Popover, PopoverAlignment, PopoverPlacement};
pub use power_search::{
    PowerSearch, PowerSearchChange, PowerSearchChangeKind, PowerSearchConfig,
    PowerSearchCustomField, PowerSearchCustomInput, PowerSearchDateUnit, PowerSearchDay,
    PowerSearchEntity, PowerSearchField, PowerSearchFilter, PowerSearchHandle, PowerSearchInput,
    PowerSearchNumbers, PowerSearchOperator, PowerSearchOption, PowerSearchRelativeDate,
    PowerSearchRenderItem, PowerSearchResultCount, PowerSearchValue,
};
pub use progress_bar::{ProgressBar, ProgressBarVariant};
pub use radio::{RadioList, RadioListItem};
pub use resizable::{PillPlacement, Resizable, ResizableState, ResizeHandle, ResizeHandlePosition};
pub use scroll_bar::hide_scrollbars;
pub use scroll_chain::{ContainScroll, ScrollGlide};
pub use scrollable_area::{ScrollAxis, ScrollableArea, ScrollableAreaRole};
pub use search_source::{SearchSource, SearchableItem};
pub use section::{Section, SectionDivider, SectionVariant};
pub use segmented::{SegmentedControl, SegmentedControlItem, SegmentedControlLayout};
pub use selectable_card::{SelectableCard, SelectableCardGroup, SelectableCardGroupType};
pub use selector::{
    Selector, SelectorDivider, SelectorEntry, SelectorIndicatorPosition, SelectorOption,
    SelectorOptionLayout, SelectorSection, SelectorVariant,
};
pub use side_nav::{SideNav, SideNavCollapseButton, SideNavHeading, SideNavItem, SideNavSection};
pub use skeleton::{Skeleton, SkeletonRadius};
pub use slider::{Slider, SliderMark, SliderValue, SliderValueDisplay};
pub use spinner::{Spinner, SpinnerShade, SpinnerSize};
pub use stack::{
    HStack, SpacingStep, Stack, StackAlign, StackItem, StackItemSize, StackWrap, VStack,
};
pub use status_dot::{StatusDot, StatusDotVariant};
pub use stepper::{
    Step, StepIndicator, StepIndicatorPosition, StepStatus, Stepper, StepperCollapsedVariant,
    StepperDensity,
};
pub use switch::{Switch, SwitchLabelPosition, SwitchLabelSpacing};
pub use table::{
    ColumnWidth, Table, TableBody, TableCell, TableColumn, TableColumnAlign, TableColumnOption,
    TableColumnSettings, TableDensity, TableDividers, TableFooter, TableHeader, TableHeaderCell,
    TableRow, TableRowStatus, TableSortDirection, TableSortEntry, TableTextOverflow,
    TableTreeIndent, TableVerticalAlign,
};
pub use table_filter::{TableFilter, TableFilterValue, TableFilterVariant};
pub use table_load_more::TableLoadTrigger;
pub use table_pagination::{
    TablePagination, TablePaginationAlign, TablePaginationPosition, TablePaginationVariant,
    paginate,
};
pub use table_selection_toolbar::TableSelectionToolbar;
pub use tabs::{Tab, TabList, TabListEdge, TabListLayout, TabListOverflow, TabMenu, TabMenuOption};
pub use text::{
    Heading, HeadingType, Text, TextColor, TextJustify, TextRole, TextSize, TextWeight,
};
pub use text_area::{TextArea, is_grip_ink};
pub use text_field::{AutoCapitalize, EnterKeyHint, hide_carets};
pub use text_input::{InputStatus, InputStatusType, TextInput};
pub use thumbnail::{Thumbnail, ThumbnailShowRemoveOn};
pub use time_input::TimeInput;
pub use time_parse::{HourFormat, TimeInputEntryError};
pub use timer::{Timer, TimerFormat};
pub use timestamp::{Timestamp, TimestampFormat, TimestampTooltipEntry, TimestampTooltipFormat};
pub use title_bar::TitleBar;
pub use toast::{
    Toast, ToastCollisionBehavior, ToastContent, ToastDismissReason, ToastHandle, ToastInset,
    ToastOptions, ToastPosition, ToastType, ToastViewport, show_toast,
};
pub use toggle_button::{ToggleButton, ToggleButtonGroup, ToggleButtonGroupType};
pub use token::{Token, TokenColor};
pub use tokenizer::{Tokenizer, TokenizerChange, TokenizerChangeKind, TokenizerOverflowBehavior};
pub use toolbar::Toolbar;
pub use tooltip::{Tooltip, TooltipFocusTrigger};
pub use top_nav::{TopNav, TopNavHeading, TopNavItem};
pub use top_nav_menu::{
    TopNavMegaMenu, TopNavMegaMenuFeaturedCard, TopNavMegaMenuItem, TopNavMenu, TopNavMenuItem,
};
pub use transfer_list::{TransferList, TransferListOption};
pub use transfer_list_selector::{TransferListCommitBehavior, TransferListSelector};
pub use tree_list::{TreeList, TreeListDensity, TreeListItem, TreeListVariant};
pub use typeahead::{Typeahead, TypeaheadItem};
pub use visually_hidden::VisuallyHidden;

/// Registers what components need once per app: key bindings.
pub(crate) fn init(cx: &mut gpui::App) {
    calendar::init(cx);
    calendar_popup::init(cx);
    command_palette::init(cx);
    context_menu::init(cx);
    date_input::init(cx);
    date_time_input::init(cx);
    drawer::init(cx);
    dropdown_menu::init(cx);
    menu_bar::init(cx);
    one_stop::init(cx);
    power_search::init(cx);
    focus::init(cx);
    selection::init(cx);
    selector_field::init(cx);
    tabs::init(cx);
    top_nav_menu::init(cx);
    tree_list::init(cx);
}

use asterism_tokens::{Color, ComponentStyle, Property, ShadowLayer, Tokens};
use gpui::{
    Bounds, BoxShadow, ContentMask, Corners, IntoElement, Pixels, Styled, Window, canvas, point, px,
};

use crate::theme::ColorExt as _;

/// A component option Astryx names in props and theme keys, such as
/// [`ButtonVariant::Primary`] for `variant="primary"`. Useful to read
/// options from configuration with Astryx's own names.
pub trait AstryxValue: Copy + Sized + 'static {
    /// Every value, in Astryx's documented order.
    const ALL: &'static [Self];

    /// The name Astryx gives this value.
    fn astryx_name(self) -> &'static str;

    /// The value Astryx calls `name`.
    #[must_use]
    fn from_astryx_name(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|v| v.astryx_name() == name)
    }
}

/// Implements [`AstryxValue`]; the `match` keeps the list exhaustive.
macro_rules! astryx_values {
    ($ty:ty { $($variant:ident => $name:literal),+ $(,)? }) => {
        impl $crate::components::AstryxValue for $ty {
            const ALL: &'static [Self] = &[$(Self::$variant),+];

            fn astryx_name(self) -> &'static str {
                match self {
                    $(Self::$variant => $name),+
                }
            }
        }
    };
}
use astryx_values;

astryx_values!(Elevation { None => "none", Low => "low", Med => "med", High => "high" });
astryx_values!(ElementSize { Sm => "sm", Md => "md", Lg => "lg" });
astryx_values!(ControlSize { Sm => "sm", Md => "md" });
astryx_values!(gpui::Axis { Vertical => "vertical", Horizontal => "horizontal" });

/// The size of a [`Button`], [`TextInput`] or [`TextArea`]: Astryx's `sm`,
/// `md` and `lg`, which follow the theme's element sizes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ElementSize {
    Sm,
    #[default]
    Md,
    Lg,
}

impl ElementSize {
    /// The theme's element size: a button's or a one-line field's height.
    pub(crate) fn element(self, t: &Tokens) -> f32 {
        match self {
            Self::Sm => t.size.element_sm,
            Self::Md => t.size.element_md,
            Self::Lg => t.size.element_lg,
        }
    }
}

/// The setters a labeled on/off control ([`Checkbox`], [`Switch`]) has, on
/// its `checked`, `disabled`, `size`, `label_hidden` and `on_change` fields.
macro_rules! toggle_setters {
    ($ty:ident) => {
        impl $ty {
            #[must_use]
            pub fn checked(mut self, checked: bool) -> Self {
                self.checked = checked;
                self
            }

            #[must_use]
            pub fn disabled(mut self, disabled: bool) -> Self {
                self.disabled = disabled;
                self
            }

            #[must_use]
            pub fn size(mut self, size: $crate::components::ControlSize) -> Self {
                self.size = size;
                self
            }

            /// Keep the label as the accessible name without drawing it.
            #[must_use]
            pub fn label_hidden(mut self, hidden: bool) -> Self {
                self.label_hidden = hidden;
                self
            }

            /// Called with the next value, by reference so `cx.listener` fits.
            #[must_use]
            pub fn on_change(
                mut self,
                handler: impl Fn(&bool, &mut ::gpui::Window, &mut ::gpui::App) + 'static,
            ) -> Self {
                self.on_change = Some(::std::rc::Rc::new(handler));
                self
            }
        }
    };
}
use toggle_setters;
/// Resting shadow depth, from Astryx's shadow scale.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Elevation {
    #[default]
    None,
    Low,
    Med,
    High,
}

impl Elevation {
    pub(crate) fn layers(self, t: &Tokens) -> &'static [ShadowLayer] {
        match self {
            Self::None => &[],
            Self::Low => t.shadow.low,
            Self::Med => t.shadow.med,
            Self::High => t.shadow.high,
        }
    }
}

/// The box a theme gives a component (Astryx `theme.components`), on top of
/// the component's own defaults.
pub(crate) struct ThemedBox {
    /// Corner radii: top-left, top-right, bottom-right, bottom-left.
    pub corners: [f32; 4],
    /// Border width and color; zero width when the theme draws none.
    pub border: (f32, Color),
}

impl ThemedBox {
    /// `radius` is the component's own corner radius. `current` is its text
    /// color, the CSS default for a border color.
    pub(crate) fn new(
        style: &ComponentStyle<'_>,
        radius: f32,
        current: Color,
        window: &Window,
    ) -> Self {
        // As in CSS, a border needs a style; Astryx components set the width
        // to zero and the style to none.
        let drawn = !matches!(
            style.keyword(Property::BorderStyle),
            None | Some("none" | "hidden")
        );
        let width = if drawn {
            let width = style.length(Property::BorderWidth).unwrap_or(0.0);
            snap_border_width(width, window.scale_factor())
        } else {
            0.0
        };
        Self {
            corners: style.edges(Property::BorderRadius).unwrap_or([radius; 4]),
            border: (
                width,
                style
                    .color(Property::BorderColor, current)
                    .unwrap_or(current),
            ),
        }
    }

    pub(crate) fn apply<E: Styled>(&self, element: E) -> E {
        let [tl, tr, br, bl] = self.corners;
        let (width, color) = self.border;
        let element = element
            .rounded_tl(px(tl))
            .rounded_tr(px(tr))
            .rounded_br(px(br))
            .rounded_bl(px(bl));
        if width > 0.0 {
            element.border(px(width)).border_color(color.hsla())
        } else {
            element
        }
    }
}

/// A border's width as CSS draws it on a screen of this scale: whole device
/// pixels, rounded down but at least one. A theme's `1.5px` is 1px on a 1x
/// screen and 1.5px on a 2x one. GPUI rounds to the nearest instead.
pub(crate) fn snap_border_width(width: f32, scale_factor: f32) -> f32 {
    if width > 0.0 {
        (width * scale_factor).floor().max(1.0) / scale_factor
    } else {
        0.0
    }
}

/// A box filling the padding box of the element it is a child of: that
/// element's `corners` (top-left, top-right, bottom-right, bottom-left) less
/// its `border_width`, as CSS rounds the padding box. CSS casts inset shadows
/// inside the border; GPUI casts them from the border box, under the border,
/// so they go on this box instead.
pub(crate) fn padding_box(border_width: f32, corners: [f32; 4]) -> crate::mirror::Div {
    let [tl, tr, br, bl] = corners.map(|r| px((r - border_width).max(0.0)));
    crate::mirror::div()
        .absolute()
        .inset_0()
        .rounded_tl(tl)
        .rounded_tr(tr)
        .rounded_br(br)
        .rounded_bl(bl)
}

/// The drop shadows of the box this is a child of (with corners top-left,
/// top-right, bottom-right, bottom-left and a `border` wide border), painted
/// only outside that box, as CSS paints them. GPUI paints the whole blurred
/// shape, under the box too, where a translucent background lets it show.
/// GPUI clips only to rectangles, so the shadows paint once per rectangle
/// outside the box: four bands around it and, along each rounded corner, rows
/// of one device pixel out to the curve. Add it as the box's first child.
pub(crate) fn drop_shadows(
    shadows: Vec<BoxShadow>,
    corners: [f32; 4],
    border: f32,
) -> impl IntoElement {
    let outset = px(-border);
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| paint_outside(bounds, corners, &shadows, window),
    )
    .absolute()
    .top(outset)
    .right(outset)
    .bottom(outset)
    .left(outset)
}

pub(crate) fn paint_outside(
    bounds: Bounds<Pixels>,
    corners: [f32; 4],
    shadows: &[BoxShadow],
    window: &mut Window,
) {
    paint_outside_box(bounds, corners, shadows, false, window);
}

/// [`paint_outside`] for shadows painted before the box rather than by a
/// child over it: along each curve they reach into the device pixel the
/// curve crosses, so the box's antialiased edge blends over them there as
/// over a CSS shadow, where stopping short would leave a light seam.
pub(crate) fn paint_outside_under(
    bounds: Bounds<Pixels>,
    corners: [f32; 4],
    shadows: &[BoxShadow],
    window: &mut Window,
) {
    paint_outside_box(bounds, corners, shadows, true, window);
}

fn paint_outside_box(
    bounds: Bounds<Pixels>,
    corners: [f32; 4],
    shadows: &[BoxShadow],
    under: bool,
    window: &mut Window,
) {
    let shadows: Vec<BoxShadow> = shadows.iter().filter(|s| !s.inset).cloned().collect();
    if shadows.is_empty() {
        return;
    }
    let corners = if crate::mirror::is_rtl() {
        let [start, end, bottom_end, bottom_start] = corners;
        [end, start, bottom_start, bottom_end]
    } else {
        corners
    };
    let scale = window.scale_factor();
    // The box as GPUI paints it, in device pixels: snapped outward.
    let left = (f32::from(bounds.left()) * scale).floor();
    let top = (f32::from(bounds.top()) * scale).floor();
    let right = (f32::from(bounds.right()) * scale).ceil();
    let bottom = (f32::from(bounds.bottom()) * scale).ceil();
    let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    // CSS shrinks all radii together when they would overlap.
    let [tl, tr, br, bl] = corners;
    let fit = [
        width / (tl + tr),
        width / (bl + br),
        height / (tl + bl),
        height / (tr + br),
    ]
    .into_iter()
    .filter(|f| f.is_finite())
    .fold(1.0, f32::min);
    let radii = corners.map(|r| r * fit);
    let reach = shadows
        .iter()
        .map(|s| {
            f32::from(s.offset.x.abs().max(s.offset.y.abs()))
                + f32::from(s.spread_radius).max(0.0)
                + 3.0 * f32::from(s.blur_radius)
        })
        .fold(0.0, f32::max);
    let reach = (reach * scale).ceil() + 1.0;

    // GPUI casts a spread shadow with the box's radii; CSS grows each by the
    // spread. Each shadow casts its spread shape itself, with CSS's radii.
    let casts: Vec<(Bounds<Pixels>, Corners<Pixels>, BoxShadow)> = shadows
        .iter()
        .map(|shadow| {
            let spread = f32::from(shadow.spread_radius);
            let [tl, tr, br, bl] = radii.map(|r| px(spread_radius(r, spread)));
            let shape = Corners {
                top_left: tl,
                top_right: tr,
                bottom_right: br,
                bottom_left: bl,
            };
            let cast = BoxShadow {
                spread_radius: px(0.0),
                ..shadow.clone()
            };
            (bounds.dilate(px(spread)), shape, cast)
        })
        .collect();
    let mut paint = |l: f32, t: f32, r: f32, b: f32| {
        if r <= l || b <= t {
            return;
        }
        let mask = Bounds::from_corners(
            point(px(l / scale), px(t / scale)),
            point(px(r / scale), px(b / scale)),
        );
        window.with_content_mask(Some(ContentMask { bounds: mask }), |window| {
            // CSS paints the first shadow on top; GPUI the last it is given.
            for (shape, shape_radii, cast) in casts.iter().rev() {
                window.paint_drop_shadows(*shape, *shape_radii, std::slice::from_ref(cast));
            }
        });
    };
    paint(left - reach, top - reach, right + reach, top);
    paint(left - reach, bottom, right + reach, bottom + reach);
    paint(left - reach, top, left, bottom);
    paint(right, top, right + reach, bottom);

    // Each corner outside its curve, in rows of one device pixel counted from
    // the corner's horizontal edge; rows of equal width paint together.
    for (k, radius) in radii.into_iter().enumerate() {
        let r = radius * scale;
        if r <= 0.0 {
            continue;
        }
        let rows = r.ceil() as u32;
        let width_at = |row: u32| {
            let y = (row as f32 + 0.5).min(r);
            let dy = r - y;
            let outside = r - (r * r - dy * dy).max(0.0).sqrt();
            if under {
                outside.ceil()
            } else {
                outside.round()
            }
        };
        let mut row = 0;
        while row < rows {
            let w = width_at(row);
            let mut end = row + 1;
            while end < rows && width_at(end) == w {
                end += 1;
            }
            if w > 0.0 {
                let (near, far) = (row as f32, end as f32);
                let (y0, y1) = if k < 2 {
                    (top + near, top + far)
                } else {
                    (bottom - far, bottom - near)
                };
                let (x0, x1) = if k == 0 || k == 3 {
                    (left, left + w)
                } else {
                    (right - w, right)
                };
                paint(x0, y0, x1, y1);
            }
            row = end;
        }
    }
}

/// The radius of a drop shadow's spread shape at a corner the box rounds by
/// `radius`, as CSS Backgrounds 3 grows it: by the spread, scaled down by
/// `1 + (ratio - 1)^3` where the radius is under the spread, so a sharp
/// corner stays sharp; a negative spread shrinks it, floored at zero.
fn spread_radius(radius: f32, spread: f32) -> f32 {
    if radius <= 0.0 {
        return 0.0;
    }
    if spread <= 0.0 {
        return (radius + spread).max(0.0);
    }
    let scale = if radius < spread {
        1.0 + (radius / spread - 1.0).powi(3)
    } else {
        1.0
    };
    radius + spread * scale
}

/// A theme's inline padding (start, end), from `padding-inline` or the
/// `padding` shorthand.
pub(crate) fn themed_padding_inline(style: &ComponentStyle<'_>) -> Option<[f32; 2]> {
    style.pair(Property::PaddingInline).or_else(|| {
        style
            .edges(Property::Padding)
            .map(|[_, right, _, left]| [left, right])
    })
}

/// A theme's block padding (top, bottom), from `padding-block` or the
/// `padding` shorthand.
pub(crate) fn themed_padding_block(style: &ComponentStyle<'_>) -> Option<[f32; 2]> {
    style.pair(Property::PaddingBlock).or_else(|| {
        style
            .edges(Property::Padding)
            .map(|[top, _, bottom, _]| [top, bottom])
    })
}

/// The size of a compact control such as [`Switch`] or [`Checkbox`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ControlSize {
    Sm,
    #[default]
    Md,
}

#[cfg(test)]
mod tests {
    use super::{snap_border_width, spread_radius};

    #[test]
    fn borders_round_down_to_device_pixels() {
        assert_eq!(snap_border_width(1.5, 1.0), 1.0);
        assert_eq!(snap_border_width(1.5, 2.0), 1.5);
        // 1.875 device pixels: one, where rounding would draw two.
        assert_eq!(snap_border_width(1.5, 1.25), 0.8);
        // Never nothing for a border with a width.
        assert_eq!(snap_border_width(0.25, 2.0), 0.5);
        assert_eq!(snap_border_width(0.0, 2.0), 0.0);
    }

    #[test]
    fn spread_shapes_round_as_css_does() {
        // A radius past the spread grows by it.
        assert_eq!(spread_radius(14.0, 2.0), 16.0);
        // At the spread, the cubic term is zero.
        assert_eq!(spread_radius(2.0, 2.0), 4.0);
        // Under it, the growth shrinks toward nothing for a sharp corner.
        assert!((spread_radius(1.0, 4.0) - (1.0 + 4.0 * (1.0 - 0.421_875))).abs() < 1e-4);
        assert_eq!(spread_radius(0.0, 4.0), 0.0);
        // A negative spread shrinks the radius, floored at zero.
        assert_eq!(spread_radius(8.0, -2.0), 6.0);
        assert_eq!(spread_radius(1.0, -2.0), 0.0);
    }
}
