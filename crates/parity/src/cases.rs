//! Astryx web props to gpui-asterism builders. Each component's props are a
//! struct that rejects unknown fields, so a case can never pass by silently
//! dropping what Astryx draws, and its fields are the props gpui-asterism
//! supports (`supported_props`, listed in `docs/coverage.md`).

use std::{collections::BTreeMap, rc::Rc};

use serde::{
    Deserialize, Deserializer,
    de::{DeserializeOwned, Error as _, Visitor},
};
use serde_json::{Map, Value};

use gpui_asterism::{
    AlertDialog, AnyElement, App, AppShell, AppShellBreakpoint, AppShellVariant, AspectRatio,
    AspectRatioFit, AstryxValue, AutoCapitalize, Avatar, AvatarGroup, AvatarGroupOverflow,
    AvatarShape, AvatarSize, AvatarStatusDot, AvatarStatusDotVariant, Axis, Badge, BadgeVariant,
    Banner, BannerContainer, BannerStatus, Blockquote, BottomSheet, BottomSheetHeight,
    BottomSheetSnapPoint, BreadcrumbItem, Breadcrumbs, BreadcrumbsVariant, Button, ButtonGroup,
    ButtonVariant, Calendar, CalendarValue, Card, CardVariant, Carousel, CarouselHandle, Center,
    CenterAxis, ChatBubbleGroup, ChatComposer, ChatComposerDrawer, ChatComposerInput,
    ChatComposerInsert, ChatComposerStatus, ChatComposerStatusPosition, ChatComposerToken,
    ChatComposerTrigger, ChatDensity, ChatLayout, ChatLayoutScrollButton, ChatMessage,
    ChatMessageBubble, ChatMessageBubbleVariant, ChatMessageList, ChatMessageMetadata,
    ChatMessageSender, ChatMessageStatus, ChatSendButton, ChatSystemMessage,
    ChatSystemMessageVariant, ChatTokenizedText, ChatToolCall, ChatToolCallStatus, ChatToolCalls,
    Checkbox, CheckboxList, CheckboxListItem, Citation, CitationVariant, ClickableCard, Code,
    CodeBlock, CodeBlockContainer, CodeBlockSize, CodeColor, CodeSize, Collapsible,
    CollapsibleChevronPosition, CollapsibleDensity, CollapsibleGroup, CollapsibleGroupType,
    ColumnWidth, CommandPalette, CommandPaletteEmpty, CommandPaletteFooter, CommandPaletteGroup,
    CommandPaletteInput, CommandPaletteItem, CommandPaletteList, CommentPin, CommentUser,
    CommentUserKind, ComplexSelector, ContextMenu, ControlSize, Date, DateInput, DateInputFormat,
    DateRange, DateRangeInput, DateRangePreset, DateTime, DateTimeInput, Dialog, DialogHeader,
    DialogPosition, DialogPurpose, DialogVariant, Divider, DividerVariant, Drawer, DrawerHeader,
    DrawerSide, DropdownMenu, DropdownMenuCheckboxItem, DropdownMenuDivider, DropdownMenuEntry,
    DropdownMenuGroup, DropdownMenuItem, DropdownMenuItemVariant, DropdownMenuRadioGroup,
    DropdownMenuRadioItem, DropdownMenuSubMenu, DropdownMenuSubMenuPresentation, EdgeCompensation,
    ElementId, ElementSize, Elevation, EmptyState, EnterKeyHint, EntryErrorBehavior, FieldStatus,
    FieldStatusPlacement, FieldStatusVariant, FileInput, FileInputMode, FormLayout,
    FormLayoutDirection, FormOptionality, Grid, GridAlign, GridColumns, GridRepeat, GridSpan,
    GridSpanColumns, HStack, Heading, HeadingType, HourFormat, HoverCard, Icon, IconButton,
    IconColor, IconName, IconSize, InfoTip, InfoTipSize, InputGroup, InputGroupText, InputStatus,
    InputStatusType, IntoElement, ItemAlign, Kbd, Layout, LayoutContent, LayoutFooter,
    LayoutHeader, LayoutHeight, LayoutPanel, Lightbox, LightboxMedia, Link, List, ListDensity,
    ListEdge, ListItem, ListStyle, Markdown, MarkdownContentAlign, MarkdownDensity,
    MarkdownDisplay, MarkdownSource, MediaTheme, MediaThemeMode, MetadataLabelPosition,
    MetadataList, MetadataListColumns, MetadataListItem, MobileNav, MobileNavSide, MoreMenu,
    MultiSelector, MultiSelectorTriggerDisplay, NavHeadingMenu, NavHeadingMenuItem, NavIcon,
    NumberInput, Outline, OutlineDensity, OutlineItem, OverflowCollapse, OverflowList, Overlay,
    OverlayAlign, OverlayPosition, OverlayScrim, OverlayShowOn, Pagination, PaginationSize,
    PaginationVariant, ParentElement as _, PillPlacement, Popover, PopoverAlignment,
    PopoverPlacement, PowerSearch, PowerSearchConfig, PowerSearchDateUnit, PowerSearchDay,
    PowerSearchEntity, PowerSearchField, PowerSearchFilter, PowerSearchInput, PowerSearchNumbers,
    PowerSearchOperator, PowerSearchOption, PowerSearchRelativeDate, PowerSearchResultCount,
    PowerSearchValue, ProgressBar, ProgressBarVariant, RadioList, RadioListItem, RenderOnce,
    Reorderable, Resizable, ResizableState, ResizeHandle, ResizeHandlePosition, ScrollAxis,
    ScrollableArea, ScrollableAreaRole, SearchSource, SearchableItem, Section, SectionDivider,
    SectionVariant, SegmentedControl, SegmentedControlItem, SegmentedControlLayout, SelectableCard,
    SelectableCardGroup, SelectableCardGroupType, Selector, SelectorEntry,
    SelectorIndicatorPosition, SelectorOption, SelectorOptionLayout, SelectorSection,
    SelectorVariant, SideNav, SideNavCollapseButton, SideNavHeading, SideNavItem, SideNavSection,
    Skeleton, SkeletonRadius, Slider, SliderMark, SliderValue, SliderValueDisplay, SpacingStep,
    Spinner, SpinnerShade, SpinnerSize, Stack, StackAlign, StackItem, StackItemSize, StackWrap,
    StatusDot, StatusDotVariant, StepIndicator, StepIndicatorPosition, StepStatus, Stepper,
    StepperCollapsedVariant, StepperDensity, Styled as _, Switch, SwitchLabelPosition,
    SwitchLabelSpacing, Tab, TabList, TabListEdge, TabListLayout, TabListOverflow, TabMenu,
    TabMenuOption, Table, TableBody, TableCell, TableColumn, TableColumnAlign, TableDensity,
    TableDividers, TableFilter, TableFilterValue, TableFilterVariant, TableFooter, TableHeader,
    TableHeaderCell, TablePagination, TablePaginationAlign, TablePaginationPosition,
    TablePaginationVariant, TableRow, TableRowStatus, TableSelectionToolbar, TableSortEntry,
    TableTextOverflow, TableTreeIndent, TableVerticalAlign, Text, TextArea, TextColor, TextInput,
    TextJustify, TextRole, TextSize, TextWeight, Thumbnail, ThumbnailShowRemoveOn, Time, TimeInput,
    Timer, TimerFormat, Timestamp, TimestampFormat, TimestampTooltipEntry, TimestampTooltipFormat,
    Toast, ToastType, ToggleButton, ToggleButtonGroup, ToggleButtonGroupType, Token, TokenColor,
    Tokenizer, TokenizerOverflowBehavior, Toolbar, Tooltip, TooltipFocusTrigger, TopNav,
    TopNavHeading, TopNavItem, TopNavMegaMenu, TopNavMegaMenuFeaturedCard, TopNavMegaMenuItem,
    TopNavMenu, TopNavMenuItem, TransferList, TransferListCommitBehavior, TransferListOption,
    TransferListSelector, TreeList, TreeListDensity, TreeListItem, TreeListVariant, Typeahead,
    TypeaheadItem, VStack, ViewElement, VisuallyHidden, Weekday, Window, div,
    prelude::FluentBuilder as _, px, tokens::Tokens,
};

use crate::format::Case;

/// How one Astryx component maps to GPUI.
struct Mapping {
    /// The Astryx export name, such as `Button`.
    component: &'static str,
    /// The web props the mapping reads: its props struct's fields.
    #[cfg_attr(not(test), expect(dead_code, reason = "read by the coverage test"))]
    props: fn() -> &'static [&'static str],
    /// Whether it draws a case's `children`.
    #[cfg_attr(not(test), expect(dead_code, reason = "read by the coverage test"))]
    children: bool,
    build: fn(&Map<String, Value>, &mut Children<'_>, ElementId) -> Result<AnyElement, String>,
}

/// Every mapped component.
const MAPPINGS: &[Mapping] = &[
    mapping::<ButtonProps>("Button", false, button),
    mapping::<IconButtonProps>("IconButton", false, icon_button),
    mapping::<ButtonGroupProps>("ButtonGroup", true, button_group),
    mapping::<ToggleButtonProps>("ToggleButton", false, toggle_button),
    mapping::<ToggleButtonGroupProps>("ToggleButtonGroup", true, toggle_button_group),
    mapping::<BadgeProps>("Badge", false, badge),
    mapping::<TokenProps>("Token", false, token),
    mapping::<KbdProps>("Kbd", false, kbd),
    mapping::<BlockquoteProps>("Blockquote", true, blockquote),
    mapping::<CodeProps>("Code", true, code),
    mapping::<CodeBlockProps>("CodeBlock", false, code_block),
    mapping::<AspectRatioProps>("AspectRatio", true, aspect_ratio),
    mapping::<CenterProps>("Center", true, center),
    mapping::<EmptyStateProps>("EmptyState", false, empty_state),
    mapping::<AvatarProps>("Avatar", false, avatar),
    mapping::<AvatarGroupProps>("AvatarGroup", true, avatar_group),
    mapping::<AvatarGroupOverflowProps>("AvatarGroupOverflow", true, avatar_group_overflow),
    mapping::<CommentPinProps>("CommentPin", false, comment_pin),
    mapping::<ChatComposerProps>("ChatComposer", false, chat_composer),
    mapping::<ChatComposerDrawerProps>("ChatComposerDrawer", true, chat_composer_drawer),
    mapping::<ChatComposerInputProps>("ChatComposerInput", false, chat_composer_input),
    mapping::<ChatSendButtonProps>("ChatSendButton", false, chat_send_button),
    mapping::<ChatLayoutProps>("ChatLayout", true, chat_layout),
    mapping::<ChatLayoutScrollButtonProps>(
        "ChatLayoutScrollButton",
        false,
        chat_layout_scroll_button,
    ),
    mapping::<ChatMessageProps>("ChatMessage", true, chat_message),
    mapping::<ChatMessageBubbleProps>("ChatMessageBubble", true, chat_message_bubble),
    mapping::<ChatMessageListProps>("ChatMessageList", true, chat_message_list),
    mapping::<ChatMessageMetadataProps>("ChatMessageMetadata", false, chat_message_metadata),
    mapping::<ChatSystemMessageProps>("ChatSystemMessage", true, chat_system_message),
    mapping::<ChatTokenizedTextProps>("ChatTokenizedText", true, chat_tokenized_text),
    mapping::<ChatToolCallsProps>("ChatToolCalls", false, chat_tool_calls),
    mapping::<BannerProps>("Banner", true, banner),
    mapping::<ToastProps>("Toast", false, toast),
    mapping::<CardProps>("Card", true, card),
    mapping::<SectionProps>("Section", true, section),
    mapping::<ToolbarProps>("Toolbar", false, toolbar),
    mapping::<TableSelectionToolbarProps>("TableSelectionToolbar", false, table_selection_toolbar),
    mapping::<TextProps>("Text", true, text),
    mapping::<TimeInputProps>("TimeInput", false, time_input),
    mapping::<TimerProps>("Timer", false, timer),
    mapping::<TimestampProps>("Timestamp", false, timestamp),
    mapping::<CalendarProps>("Calendar", false, calendar),
    mapping::<DateInputProps>("DateInput", false, date_input),
    mapping::<DateTimeInputProps>("DateTimeInput", false, date_time_input),
    mapping::<DateRangeInputProps>("DateRangeInput", false, date_range_input),
    mapping::<ClickableCardProps>("ClickableCard", true, clickable_card),
    mapping::<SelectableCardProps>("SelectableCard", true, selectable_card),
    mapping::<SelectableCardGroupProps>("SelectableCardGroup", true, selectable_card_group),
    mapping::<ThumbnailProps>("Thumbnail", false, thumbnail),
    mapping::<HeadingProps>("Heading", true, heading),
    mapping::<VisuallyHiddenProps>("VisuallyHidden", true, visually_hidden),
    mapping::<LinkProps>("Link", true, link),
    mapping::<SwitchProps>("Switch", false, switch),
    mapping::<CheckboxProps>("CheckboxInput", false, checkbox),
    mapping::<DividerProps>("Divider", false, divider),
    mapping::<RadioListProps>("RadioList", true, radio_list),
    mapping::<CheckboxListProps>("CheckboxList", true, checkbox_list),
    mapping::<ProgressBarProps>("ProgressBar", false, progress_bar),
    mapping::<SkeletonProps>("Skeleton", false, skeleton),
    mapping::<SpinnerProps>("Spinner", false, spinner),
    mapping::<StatusDotProps>("StatusDot", false, status_dot),
    mapping::<FieldStatusProps>("FieldStatus", false, field_status),
    mapping::<IconProps>("Icon", false, icon),
    mapping::<NavHeadingMenuProps>("NavHeadingMenu", true, nav_heading_menu),
    mapping::<NavIconProps>("NavIcon", false, nav_icon),
    mapping::<BreadcrumbsProps>("Breadcrumbs", true, breadcrumbs),
    mapping::<CitationProps>("Citation", false, citation),
    mapping::<MarkdownProps>("Markdown", true, markdown),
    mapping::<StackProps>("Stack", true, stack),
    mapping::<CollapsibleProps>("Collapsible", true, collapsible),
    mapping::<CollapsibleGroupProps>("CollapsibleGroup", true, collapsible_group),
    mapping::<DirectedStackProps>("HStack", true, h_stack),
    mapping::<DirectedStackProps>("VStack", true, v_stack),
    mapping::<StackItemProps>("StackItem", true, stack_item),
    mapping::<GridProps>("Grid", true, grid),
    mapping::<GridSpanProps>("GridSpan", true, grid_span),
    mapping::<SegmentedControlProps>("SegmentedControl", true, segmented_control),
    mapping::<TabListProps>("TabList", true, tab_list),
    mapping::<ListProps>("List", true, list),
    mapping::<TransferListProps>("TransferList", false, transfer_list),
    mapping::<TransferListSelectorProps>("TransferListSelector", false, transfer_list_selector),
    mapping::<TreeListProps>("TreeList", false, tree_list),
    mapping::<TextInputProps>("TextInput", false, text_input),
    mapping::<TextAreaProps>("TextArea", false, text_area),
    mapping::<NumberInputProps>("NumberInput", false, number_input),
    mapping::<PaginationProps>("Pagination", false, pagination),
    mapping::<PopoverProps>("Popover", true, popover),
    mapping::<TooltipProps>("Tooltip", true, tooltip),
    mapping::<HoverCardProps>("HoverCard", true, hover_card),
    mapping::<OutlineProps>("Outline", false, outline),
    mapping::<InfoTipProps>("InfoTip", false, info_tip),
    mapping::<DialogProps>("Dialog", true, dialog),
    mapping::<LightboxProps>("Lightbox", false, lightbox),
    mapping::<DialogHeaderProps>("DialogHeader", false, dialog_header),
    mapping::<AlertDialogProps>("AlertDialog", false, alert_dialog),
    mapping::<BottomSheetProps>("BottomSheet", true, bottom_sheet),
    mapping::<DrawerProps>("Drawer", true, drawer),
    mapping::<DialogHeaderProps>("DrawerHeader", false, drawer_header),
    mapping::<MobileNavProps>("MobileNav", true, mobile_nav),
    mapping::<DropdownMenuProps>("DropdownMenu", true, dropdown_menu),
    mapping::<MoreMenuProps>("MoreMenu", false, more_menu),
    mapping::<ContextMenuProps>("ContextMenu", true, context_menu),
    mapping::<CarouselProps>("Carousel", true, carousel),
    mapping::<OverflowListProps>("OverflowList", true, overflow_list),
    mapping::<OverlayProps>("Overlay", true, overlay),
    mapping::<MediaThemeProps>("MediaTheme", true, media_theme),
    mapping::<FormLayoutProps>("FormLayout", true, form_layout),
    mapping::<InputGroupProps>("InputGroup", true, input_group),
    mapping::<InputGroupTextProps>("InputGroupText", false, input_group_text),
    mapping::<ScrollableAreaProps>("ScrollableArea", true, scrollable_area),
    mapping::<MetadataListProps>("MetadataList", true, metadata_list),
    mapping::<SelectorProps>("Selector", false, selector),
    mapping::<MultiSelectorProps>("MultiSelector", false, multi_selector),
    mapping::<ComplexSelectorProps>("ComplexSelector", true, complex_selector),
    mapping::<TypeaheadProps>("Typeahead", false, typeahead),
    mapping::<TypeaheadItemProps>("TypeaheadItem", false, typeahead_item),
    mapping::<TokenizerProps>("Tokenizer", false, tokenizer),
    mapping::<PowerSearchProps>("PowerSearch", false, power_search),
    mapping::<FileInputProps>("FileInput", false, file_input),
    mapping::<CommandPaletteProps>("CommandPalette", false, command_palette),
    mapping::<CommandPaletteInputProps>("CommandPaletteInput", false, command_palette_input),
    mapping::<CommandPaletteListProps>("CommandPaletteList", true, command_palette_list),
    mapping::<CommandPaletteGroupProps>("CommandPaletteGroup", true, command_palette_group),
    mapping::<CommandPaletteItemProps>("CommandPaletteItem", true, command_palette_item),
    mapping::<NoProps>("CommandPaletteEmpty", true, command_palette_empty),
    mapping::<NoProps>("CommandPaletteFooter", true, command_palette_footer),
    mapping::<LayoutProps>("Layout", true, layout),
    mapping::<LayoutHeaderProps>("LayoutHeader", true, layout_header),
    mapping::<LayoutContentProps>("LayoutContent", true, layout_content),
    mapping::<LayoutFooterProps>("LayoutFooter", true, layout_footer),
    mapping::<LayoutPanelProps>("LayoutPanel", true, layout_panel),
    mapping::<AppShellProps>("AppShell", true, app_shell),
    mapping::<SideNavProps>("SideNav", true, side_nav),
    mapping::<SideNavHeadingProps>("SideNavHeading", false, side_nav_heading),
    mapping::<SideNavSectionProps>("SideNavSection", true, side_nav_section),
    mapping::<SideNavItemProps>("SideNavItem", true, side_nav_item),
    mapping::<SideNavCollapseButtonProps>("SideNavCollapseButton", true, side_nav_collapse_button),
    mapping::<TopNavProps>("TopNav", true, top_nav),
    mapping::<TopNavItemProps>("TopNavItem", true, top_nav_item),
    mapping::<TopNavHeadingProps>("TopNavHeading", false, top_nav_heading),
    mapping::<TopNavMenuProps>("TopNavMenu", false, top_nav_menu),
    mapping::<TopNavMegaMenuProps>("TopNavMegaMenu", false, top_nav_mega_menu),
    mapping::<TopNavMegaMenuItemProps>("TopNavMegaMenuItem", false, top_nav_mega_menu_item),
    mapping::<TopNavMegaMenuFeaturedCardProps>(
        "TopNavMegaMenuFeaturedCard",
        true,
        top_nav_mega_menu_featured_card,
    ),
    mapping::<SliderProps>("Slider", false, slider),
    mapping::<ResizeHandleProps>("ResizeHandle", false, resize_handle),
    mapping::<TableProps>("Table", true, table),
    mapping::<StepperProps>("Stepper", true, stepper),
];

const fn mapping<T: DeserializeOwned>(
    component: &'static str,
    children: bool,
    build: fn(&Map<String, Value>, &mut Children<'_>, ElementId) -> Result<AnyElement, String>,
) -> Mapping {
    Mapping {
        component,
        props: fields::<T>,
        children,
        build,
    }
}

/// Each mapped component with the web props it supports (`children`
/// included when it draws them), and the items of RadioList,
/// SegmentedControl, TabList, List and DropdownMenu, which they read as data.
#[cfg(test)]
pub(crate) fn supported_props() -> Vec<(&'static str, Vec<&'static str>)> {
    let mut supported: Vec<_> = MAPPINGS
        .iter()
        .map(|m| {
            let mut props = (m.props)().to_vec();
            if m.children {
                props.push("children");
            }
            (m.component, props)
        })
        .collect();
    supported.push(("RadioListItem", fields::<RadioListItemProps>().to_vec()));
    supported.push((
        "CheckboxListItem",
        fields::<CheckboxListItemProps>().to_vec(),
    ));
    let mut metadata_item = fields::<MetadataListItemProps>().to_vec();
    metadata_item.push("children");
    supported.push(("MetadataListItem", metadata_item));
    let mut breadcrumb_item = fields::<BreadcrumbItemProps>().to_vec();
    breadcrumb_item.push("children");
    supported.push(("BreadcrumbItem", breadcrumb_item));
    let mut step = fields::<StepProps>().to_vec();
    step.push("children");
    supported.push(("Step", step));
    supported.push(("AvatarStatusDot", fields::<AvatarStatusDotProps>().to_vec()));
    supported.push((
        "SegmentedControlItem",
        fields::<SegmentedControlItemProps>().to_vec(),
    ));
    supported.push(("Tab", fields::<TabProps>().to_vec()));
    supported.push(("TabMenu", fields::<TabMenuProps>().to_vec()));
    supported.push(("ListItem", fields::<ListItemProps>().to_vec()));
    supported.push((
        "NavHeadingMenuItem",
        fields::<NavHeadingMenuItemProps>().to_vec(),
    ));
    supported.push((
        "DropdownMenuItem",
        fields::<DropdownMenuItemProps>().to_vec(),
    ));
    supported.push((
        "ContextMenuItem",
        fields::<DropdownMenuItemProps>().to_vec(),
    ));
    supported.push((
        "DropdownMenuCheckboxItem",
        fields::<DropdownMenuCheckboxItemProps>().to_vec(),
    ));
    let mut radio_group = fields::<DropdownMenuRadioGroupProps>().to_vec();
    radio_group.push("children");
    supported.push(("DropdownMenuRadioGroup", radio_group));
    supported.push((
        "DropdownMenuRadioItem",
        fields::<DropdownMenuRadioItemProps>().to_vec(),
    ));
    let mut group = fields::<DropdownMenuGroupProps>().to_vec();
    group.push("children");
    supported.push(("DropdownMenuGroup", group));
    supported.push(("DropdownMenuDivider", Vec::new()));
    let mut submenu = fields::<DropdownMenuSubMenuProps>().to_vec();
    submenu.push("children");
    supported.push(("DropdownMenuSubMenu", submenu));
    supported.push(("TableHeader", vec!["children"]));
    supported.push(("TableBody", vec!["children"]));
    supported.push(("TableFooter", vec!["children"]));
    let mut table_row = fields::<TableRowProps>().to_vec();
    table_row.push("children");
    supported.push(("TableRow", table_row));
    let mut table_cell = fields::<TableCellProps>().to_vec();
    table_cell.push("children");
    supported.push(("TableCell", table_cell));
    let mut table_header_cell = fields::<TableHeaderCellProps>().to_vec();
    table_header_cell.push("children");
    supported.push(("TableHeaderCell", table_header_cell));
    supported.push((
        "SelectorOption",
        fields::<SelectorOptionComponentProps>().to_vec(),
    ));
    supported
}

/// Builds the GPUI element for one case, in the theme of `tokens` (none
/// when the element is only checked, not drawn).
pub(crate) fn build(
    component: &str,
    case: &Case,
    id: ElementId,
    tokens: Option<&Tokens>,
) -> Result<AnyElement, String> {
    let element = node(component, &case.props, case.children.as_ref(), id)?;
    Ok(match component {
        // The block the harness gives the parts of a conversation, and a
        // PowerSearch and a TransferList, which have no width of their own;
        // the others fill the case's row by themselves.
        "ChatComposer"
        | "ChatComposerInput"
        | "ChatLayoutScrollButton"
        | "ChatToolCalls"
        | "PowerSearch"
        | "TransferList" => div().w_full().child(element).into_any_element(),
        // With room for the edge it tucks under the composer.
        "ChatComposerDrawer" => div()
            .w_full()
            .pb(px(tokens.map_or(0.0, |t| t.radius.chat)))
            .child(element)
            .into_any_element(),
        _ => element,
    })
}

/// One component and its children, as in `React.createElement`.
fn node(
    component: &str,
    props: &Map<String, Value>,
    children: Option<&Value>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let mapping = MAPPINGS
        .iter()
        .find(|m| m.component == component)
        .ok_or_else(|| {
            format!("no GPUI mapping for component `{component}` in crates/parity/src/cases.rs")
        })?;
    let mut children = Children {
        value: children,
        used: false,
    };
    let element =
        (mapping.build)(props, &mut children, id).map_err(|e| format!("{component}: {e}"))?;
    if children.value.is_some() && !children.used {
        return Err(format!("{component} does not take children"));
    }
    Ok(element)
}

/// A component's props, by their web names.
fn parse<T: DeserializeOwned>(props: &Map<String, Value>) -> Result<T, String> {
    T::deserialize(Value::Object(props.clone()))
        .map_err(|e| format!("{e} (props are mapped in crates/parity/src/cases.rs)"))
}

/// An option prop, by its Astryx name.
#[derive(Clone, Copy, Debug, Default)]
struct Astryx<T>(T);

impl<'de, T: AstryxValue> Deserialize<'de> for Astryx<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        T::from_astryx_name(&name).map(Self).ok_or_else(|| {
            let known: Vec<_> = T::ALL.iter().map(|v| v.astryx_name()).collect();
            D::Error::custom(format!(
                "value `{name}` has no GPUI equivalent (GPUI has {})",
                known.join(", ")
            ))
        })
    }
}

/// The fields a props struct accepts, read from its `Deserialize`
/// implementation, which hands them to `deserialize_struct`.
fn fields<T: DeserializeOwned>() -> &'static [&'static str] {
    struct Introspect<'a>(&'a mut &'static [&'static str]);

    impl<'de> Deserializer<'de> for Introspect<'_> {
        type Error = serde::de::value::Error;

        fn deserialize_any<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Self::Error> {
            Err(Self::Error::custom("props are a struct"))
        }

        fn deserialize_struct<V: Visitor<'de>>(
            self,
            _: &'static str,
            fields: &'static [&'static str],
            _: V,
        ) -> Result<V::Value, Self::Error> {
            *self.0 = fields;
            Err(Self::Error::custom("only the fields were wanted"))
        }

        serde::forward_to_deserialize_any! {
            bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes
            byte_buf option unit unit_struct newtype_struct seq tuple tuple_struct map enum
            identifier ignored_any
        }
    }

    let mut fields: &'static [&'static str] = &[];
    let _ = T::deserialize(Introspect(&mut fields));
    fields
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ButtonProps {
    label: String,
    #[serde(default)]
    variant: Astryx<ButtonVariant>,
    size: Option<Astryx<ElementSize>>,
    #[serde(default)]
    elevation: Astryx<Elevation>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    is_loading: bool,
    #[serde(default)]
    is_interruptible: bool,
    icon: Option<String>,
    #[serde(default)]
    is_icon_only: bool,
    tooltip: Option<String>,
    href: Option<String>,
    width: Option<f32>,
    end_content: Option<ElementProp>,
}

fn button(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    Ok(typed_button(props, id)?.into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ButtonGroupProps {
    label: String,
    orientation: Option<Astryx<Axis>>,
    size: Option<Astryx<ElementSize>>,
    #[serde(default)]
    elevation: Astryx<Elevation>,
    #[serde(default)]
    is_disabled: bool,
}

fn button_group(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ButtonGroupProps = parse(props)?;
    Ok(ButtonGroup::new(id.clone(), p.label)
        .when_some(p.orientation, |g, o| g.orientation(o.0))
        .when_some(p.size, |g, s| g.size(s.0))
        .elevation(p.elevation.0)
        .disabled(p.is_disabled)
        .children(children.elements(&id)?)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ToggleButtonProps {
    label: String,
    #[serde(default)]
    is_pressed: bool,
    size: Option<Astryx<ElementSize>>,
    #[serde(default)]
    elevation: Astryx<Elevation>,
    #[serde(default)]
    is_disabled: bool,
    icon: Option<String>,
    #[serde(default)]
    is_icon_only: bool,
    pressed_icon: Option<String>,
    tooltip: Option<String>,
    value: Option<String>,
}

fn toggle_button(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ToggleButtonProps = parse(props)?;
    Ok(ToggleButton::new(id, p.label)
        .pressed(p.is_pressed)
        .when_some(p.size, |b, s| b.size(s.0))
        .elevation(p.elevation.0)
        .disabled(p.is_disabled)
        .icon_only(p.is_icon_only)
        .when_some(p.icon, ToggleButton::icon)
        .when_some(p.pressed_icon, ToggleButton::pressed_icon)
        .when_some(p.tooltip, ToggleButton::tooltip)
        .when_some(p.value, ToggleButton::value)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ToggleButtonGroupProps {
    label: String,
    #[serde(rename = "type", default)]
    kind: Astryx<ToggleButtonGroupType>,
    value: Option<OneOrMany>,
    orientation: Option<Astryx<Axis>>,
    size: Option<Astryx<ElementSize>>,
    #[serde(default)]
    is_disabled: bool,
}

fn toggle_button_group(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ToggleButtonGroupProps = parse(props)?;
    Ok(ToggleButtonGroup::new(id.clone(), p.label)
        .kind(p.kind.0)
        .when_some(p.value, |g, v| g.value(v.values()))
        .when_some(p.orientation, |g, o| g.orientation(o.0))
        .when_some(p.size, |g, s| g.size(s.0))
        .disabled(p.is_disabled)
        .children(children.elements(&id)?)
        .into_any_element())
}

/// A `Button` kept as one, for a slot that reads what it is given (Banner's
/// edge compensation of a ghost button).
fn typed_button(props: &Map<String, Value>, id: ElementId) -> Result<Button, String> {
    let p: ButtonProps = parse(props)?;
    let end = p.end_content.map(|el| el.build(&id, "end")).transpose()?;
    Ok(Button::new(id, p.label)
        .variant(p.variant.0)
        .when_some(p.size, |b, s| b.size(s.0))
        .elevation(p.elevation.0)
        .disabled(p.is_disabled)
        .loading(p.is_loading)
        .interruptible(p.is_interruptible)
        .icon_only(p.is_icon_only)
        .when_some(p.icon, Button::icon)
        .when_some(p.tooltip, Button::tooltip)
        .when_some(p.href, Button::href)
        .when_some(p.width, |b, width| b.w(px(width)))
        .when_some(end, |b, end| b.child(end)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct IconButtonProps {
    label: String,
    icon: String,
    #[serde(default)]
    variant: Astryx<ButtonVariant>,
    size: Option<Astryx<ElementSize>>,
    #[serde(default)]
    elevation: Astryx<Elevation>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    is_loading: bool,
    #[serde(default)]
    is_interruptible: bool,
    tooltip: Option<String>,
    href: Option<String>,
    width: Option<f32>,
}

fn icon_button(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: IconButtonProps = parse(props)?;
    Ok(IconButton::new(id, p.label, p.icon)
        .variant(p.variant.0)
        .when_some(p.size, |b, s| b.size(s.0))
        .elevation(p.elevation.0)
        .disabled(p.is_disabled)
        .loading(p.is_loading)
        .interruptible(p.is_interruptible)
        .when_some(p.tooltip, IconButton::tooltip)
        .when_some(p.href, IconButton::href)
        .when_some(p.width, |b, width| b.w(px(width)))
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct BadgeProps {
    label: String,
    #[serde(default)]
    variant: Astryx<BadgeVariant>,
    icon: Option<ElementProp>,
}

fn badge(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: BadgeProps = parse(props)?;
    let mut badge = Badge::new(p.label).variant(p.variant.0);
    if let Some(icon) = p.icon {
        badge = badge.icon(icon.build(&id, "icon")?);
    }
    Ok(badge.into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TokenProps {
    label: String,
    size: Option<Astryx<ElementSize>>,
    #[serde(default)]
    color: Astryx<TokenColor>,
    icon: Option<ElementProp>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    on_remove: bool,
    #[serde(default)]
    on_click: bool,
    href: Option<String>,
    description: Option<String>,
    end_content: Option<ElementProp>,
    #[serde(default)]
    is_label_hidden: bool,
}

fn token(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TokenProps = parse(props)?;
    let icon = p.icon.map(|el| el.build(&id, "icon")).transpose()?;
    let end = p.end_content.map(|el| el.build(&id, "end")).transpose()?;
    Ok(Token::new(id, p.label)
        .when_some(p.size, |token, size| token.size(size.0))
        .color(p.color.0)
        .when_some(icon, Token::icon)
        .disabled(p.is_disabled)
        .when(p.on_remove, |token| token.on_remove(|_, _, _| {}))
        .when(p.on_click, |token| token.on_click(|_, _, _| {}))
        .when_some(p.href, Token::href)
        .when_some(p.description, Token::description)
        .when_some(end, Token::end_content)
        .label_hidden(p.is_label_hidden)
        .into_any_element())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct AvatarProps {
    name: Option<String>,
    alt: Option<String>,
    size: Option<AvatarSizeProp>,
    #[serde(default)]
    shape: Astryx<AvatarShape>,
    status: Option<AvatarStatusElement>,
    tooltip: Option<AvatarTooltipProp>,
    href: Option<String>,
    #[serde(default)]
    on_click: bool,
}

/// An Avatar's `size`: a named size or pixels.
#[derive(Deserialize)]
#[serde(untagged)]
enum AvatarSizeProp {
    Named(Astryx<AvatarSize>),
    Pixels(f32),
}

/// An Avatar's `tooltip`: its text, or whether the name shows.
#[derive(Deserialize)]
#[serde(untagged)]
enum AvatarTooltipProp {
    Text(String),
    Shown(bool),
}

/// The `AvatarStatusDot` element an Avatar's `status` holds.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AvatarStatusElement {
    component: String,
    #[serde(default)]
    props: AvatarStatusDotProps,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct AvatarStatusDotProps {
    #[serde(default)]
    variant: Astryx<AvatarStatusDotVariant>,
    label: Option<String>,
    /// One component element, as a Popover's `content`.
    icon: Option<Value>,
}

fn avatar(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    Ok(typed_avatar(props, id)?.into_any_element())
}

fn typed_avatar(props: &Map<String, Value>, id: ElementId) -> Result<Avatar, String> {
    let p: AvatarProps = parse(props)?;
    let status = match p.status {
        Some(status) if status.component == "AvatarStatusDot" => {
            let dot = status.props;
            let icon = match &dot.icon {
                Some(icon) => {
                    let icon_id = ElementId::Name(format!("{id}-status-icon").into());
                    let mut icon = Children {
                        value: Some(icon),
                        used: false,
                    }
                    .elements(&icon_id)
                    .map_err(|e| format!("status icon: {e}"))?;
                    match (icon.pop(), icon.is_empty()) {
                        (Some(icon), true) => Some(icon),
                        _ => return Err("status icon must be one component".into()),
                    }
                }
                None => None,
            };
            Some(
                AvatarStatusDot::new()
                    .variant(dot.variant.0)
                    .when_some(dot.label, AvatarStatusDot::label)
                    .when_some(icon, AvatarStatusDot::icon),
            )
        }
        Some(status) => {
            return Err(format!(
                "status `{}` has no GPUI equivalent (GPUI takes an AvatarStatusDot)",
                status.component
            ));
        }
        None => None,
    };
    Ok(Avatar::new(id)
        .when_some(p.name, Avatar::name)
        .when_some(p.alt, Avatar::alt)
        .map(|avatar| match p.size {
            Some(AvatarSizeProp::Named(size)) => avatar.size(size.0),
            Some(AvatarSizeProp::Pixels(side)) => avatar.size_px(side),
            None => avatar,
        })
        .shape(p.shape.0)
        .when_some(status, Avatar::status)
        .map(|avatar| match p.tooltip {
            Some(AvatarTooltipProp::Text(text)) => avatar.tooltip(text),
            Some(AvatarTooltipProp::Shown(shown)) => avatar.has_tooltip(shown),
            None => avatar,
        })
        .when_some(p.href, Avatar::href)
        .when(p.on_click, |avatar| avatar.on_click(|_, _, _| {})))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct AvatarGroupProps {
    size: Option<AvatarSizeProp>,
    #[serde(default)]
    shape: Astryx<AvatarShape>,
}

fn avatar_group(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: AvatarGroupProps = parse(props)?;
    let mut group = AvatarGroup::new(id.clone())
        .map(|group| match p.size {
            Some(AvatarSizeProp::Named(size)) => group.size(size.0),
            Some(AvatarSizeProp::Pixels(side)) => group.size_px(side),
            None => group,
        })
        .shape(p.shape.0);
    let faces = children.components()?;
    let count = faces.len();
    for (i, child) in faces.into_iter().enumerate() {
        let child_id = ElementId::Name(format!("{id}-{i}").into());
        match child.component {
            "Avatar" if child.children.is_none() => {
                let avatar =
                    typed_avatar(child.props, child_id).map_err(|e| format!("Avatar: {e}"))?;
                group = group.child(avatar);
            }
            "AvatarGroupOverflow" if i + 1 == count => {
                let overflow = typed_avatar_group_overflow(child.props, child.children, child_id)
                    .map_err(|e| format!("AvatarGroupOverflow: {e}"))?;
                group = group.overflow(overflow);
            }
            other => {
                return Err(format!(
                    "a child must be an Avatar without children, or a last AvatarGroupOverflow, \
                     got {other}"
                ));
            }
        }
    }
    Ok(group.into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct AvatarGroupOverflowProps {
    count: usize,
    #[serde(default)]
    on_click: bool,
}

fn avatar_group_overflow(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    children.used = true;
    Ok(typed_avatar_group_overflow(props, children.value, id)?.into_any_element())
}

fn typed_avatar_group_overflow(
    props: &Map<String, Value>,
    children: Option<&Value>,
    id: ElementId,
) -> Result<AvatarGroupOverflow, String> {
    let p: AvatarGroupOverflowProps = parse(props)?;
    let content = match children {
        None => None,
        Some(Value::String(text)) => Some(text.clone()),
        Some(other) => return Err(format!("children must be text, got {other}")),
    };
    Ok(AvatarGroupOverflow::new(id, p.count)
        .when_some(content, AvatarGroupOverflow::content)
        .when(p.on_click, |overflow| overflow.on_click(|_, _, _| {})))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct CommentPinProps {
    label: String,
    participants: Vec<CommentUserProp>,
    size: Option<Astryx<ElementSize>>,
    thread_count: Option<usize>,
    unread_count: Option<usize>,
    #[serde(default)]
    is_highlighted: bool,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    on_click: bool,
}

/// Astryx's `CommentUser` record.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CommentUserProp {
    id: String,
    name: String,
    #[serde(default)]
    kind: Astryx<CommentUserKind>,
    href: Option<String>,
    src: Option<String>,
}

fn comment_pin(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: CommentPinProps = parse(props)?;
    let participants = p.participants.into_iter().map(|user| {
        let mut record = CommentUser::new(user.id, user.name).kind(user.kind.0);
        if let Some(href) = user.href {
            record = record.href(href);
        }
        if let Some(src) = user.src {
            record = record.src(src);
        }
        record
    });
    Ok(CommentPin::new(id, p.label, participants)
        .when_some(p.size, |pin, size| pin.size(size.0))
        .when_some(p.thread_count, CommentPin::thread_count)
        .when_some(p.unread_count, CommentPin::unread_count)
        .highlighted(p.is_highlighted)
        .disabled(p.is_disabled)
        .when(p.on_click, |pin| pin.on_click(|_, _, _| {}))
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ChatMessageProps {
    sender: Astryx<ChatMessageSender>,
    avatar: Option<ElementProp>,
    name: Option<String>,
    metadata: Option<ElementProp>,
    density: Option<Astryx<ChatDensity>>,
}

fn chat_message(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ChatMessageProps = parse(props)?;
    let avatar = p.avatar.map(|e| e.build(&id, "avatar")).transpose()?;
    let metadata = p.metadata.map(|e| e.build(&id, "metadata")).transpose()?;
    let content = children.text_or_elements(&id)?;
    Ok(ChatMessage::new(id, p.sender.0)
        .when_some(avatar, ChatMessage::avatar)
        .when_some(p.name, ChatMessage::name)
        .when_some(metadata, ChatMessage::metadata)
        .when_some(p.density, |message, density| message.density(density.0))
        .children(content)
        .into_any_element())
}

/// A bubble's `width`: pixels, or a percentage.
#[derive(Deserialize)]
#[serde(untagged)]
enum BubbleWidthProp {
    Pixels(f32),
    Percent(String),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ChatMessageBubbleProps {
    #[serde(default)]
    variant: Astryx<ChatMessageBubbleVariant>,
    name: Option<NodeProp>,
    metadata: Option<NodeProp>,
    group: Option<Astryx<ChatBubbleGroup>>,
    width: Option<BubbleWidthProp>,
}

fn chat_message_bubble(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ChatMessageBubbleProps = parse(props)?;
    let name = p.name.map(|n| n.build(&id, "name")).transpose()?;
    let metadata = p.metadata.map(|n| n.build(&id, "metadata")).transpose()?;
    let bubble = ChatMessageBubble::new()
        .variant(p.variant.0)
        .when_some(name, ChatMessageBubble::name)
        .when_some(metadata, ChatMessageBubble::metadata)
        .when_some(p.group, |bubble, group| bubble.group(group.0));
    let bubble = match p.width {
        None => bubble,
        Some(BubbleWidthProp::Pixels(width)) => bubble.width(px(width)),
        Some(BubbleWidthProp::Percent(width)) => {
            let percent = width
                .strip_suffix('%')
                .and_then(|n| n.parse::<f32>().ok())
                .ok_or_else(|| format!("width must be pixels or a percentage, got {width}"))?;
            bubble.width(gpui_asterism::relative(percent / 100.0))
        }
    };
    Ok(bubble
        .children(children.text_or_elements(&id)?)
        .into_any_element())
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum ChatAlignProp {
    Top,
    #[default]
    Bottom,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ChatMessageListProps {
    #[serde(default)]
    density: Astryx<ChatDensity>,
    gap: Option<Step>,
    #[serde(default)]
    align: ChatAlignProp,
    #[serde(default)]
    is_streaming: bool,
    empty_state: Option<ElementProp>,
}

fn chat_message_list(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ChatMessageListProps = parse(props)?;
    let empty = p.empty_state.map(|e| e.build(&id, "empty")).transpose()?;
    let messages = children.elements(&id)?;
    Ok(ChatMessageList::new(id)
        .density(p.density.0)
        .when_some(p.gap, |list, gap| list.gap(gap.0))
        .align_top(matches!(p.align, ChatAlignProp::Top))
        .streaming(p.is_streaming)
        .when_some(empty, ChatMessageList::empty_state)
        .children(messages)
        .into_any_element())
}

/// The height a page gives a layout that scrolls.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HeightStyle {
    height: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ChatLayoutProps {
    composer: NodeProp,
    empty_state: Option<ElementProp>,
    /// `null` hides the layout's own button, which shows without the prop.
    #[serde(default, deserialize_with = "given")]
    scroll_button: Option<Option<ElementProp>>,
    #[serde(default)]
    density: Astryx<ChatDensity>,
    style: HeightStyle,
}

/// Tells a prop given as `null` from one left out.
fn given<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Option<Option<T>>, D::Error> {
    Option::deserialize(deserializer).map(Some)
}

fn chat_layout(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ChatLayoutProps = parse(props)?;
    let composer = p.composer.build(&id, "composer")?;
    let empty = p.empty_state.map(|e| e.build(&id, "empty")).transpose()?;
    let button = p
        .scroll_button
        .map(|button| button.map(|b| b.build(&id, "scroll-button")).transpose())
        .transpose()?;
    let messages = children.elements(&id)?;
    Ok(ChatLayout::new(id, composer)
        .density(p.density.0)
        .when_some(empty, ChatLayout::empty_state)
        .when_some(button, ChatLayout::scroll_button)
        .h(px(p.style.height))
        .children(messages)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ChatLayoutScrollButtonProps {
    is_visible: bool,
    label: Option<String>,
}

fn chat_layout_scroll_button(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ChatLayoutScrollButtonProps = parse(props)?;
    Ok(ChatLayoutScrollButton::new(id)
        .visible(p.is_visible)
        .when_some(p.label, ChatLayoutScrollButton::label)
        .on_click(|_, _, _| {})
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ChatMessageMetadataProps {
    timestamp: Option<NodeProp>,
    footer: Option<NodeProp>,
    status: Option<Astryx<ChatMessageStatus>>,
}

fn chat_message_metadata(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ChatMessageMetadataProps = parse(props)?;
    let timestamp = p.timestamp.map(|n| n.build(&id, "timestamp")).transpose()?;
    let footer = p.footer.map(|n| n.build(&id, "footer")).transpose()?;
    Ok(ChatMessageMetadata::new(id)
        .when_some(timestamp, ChatMessageMetadata::timestamp)
        .when_some(footer, ChatMessageMetadata::footer)
        .when_some(p.status, |metadata, status| metadata.status(status.0))
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ChatSystemMessageProps {
    #[serde(default)]
    variant: Astryx<ChatSystemMessageVariant>,
    icon: Option<ElementProp>,
}

fn chat_system_message(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ChatSystemMessageProps = parse(props)?;
    let icon = p.icon.map(|e| e.build(&id, "icon")).transpose()?;
    Ok(ChatSystemMessage::new(children.text()?)
        .variant(p.variant.0)
        .when_some(icon, ChatSystemMessage::icon)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ChatComposerProps {
    value: Option<String>,
    placeholder: Option<String>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    is_stop_shown: bool,
    density: Option<Astryx<ChatDensity>>,
    elevation: Option<Astryx<Elevation>>,
    drawer: Option<NodeProp>,
    #[serde(default)]
    header_actions: NodesProp,
    #[serde(default)]
    header_context: NodesProp,
    input: Option<NodeProp>,
    #[serde(default)]
    footer_actions: NodesProp,
    #[serde(default)]
    send_actions: NodesProp,
    send_button: Option<NodeProp>,
    status: Option<ChatComposerStatusProp>,
    status_position: Option<Astryx<ChatComposerStatusPosition>>,
}

/// Astryx's `ChatComposerStatus`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChatComposerStatusProp {
    r#type: Astryx<ChatComposerStatus>,
    message: String,
}

fn chat_composer(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ChatComposerProps = parse(props)?;
    let one = |node: Option<NodeProp>, name| node.map(|n| n.build(&id, name)).transpose();
    let drawer = one(p.drawer, "drawer")?;
    let input = one(p.input, "input-slot")?;
    let send_button = one(p.send_button, "send-slot")?;
    let header_actions = p.header_actions.build(&id, "header-action")?;
    let header_context = p.header_context.build(&id, "header-context")?;
    let footer_actions = p.footer_actions.build(&id, "footer-action")?;
    let send_actions = p.send_actions.build(&id, "send-action")?;
    let mut composer = ChatComposer::new(id)
        .disabled(p.is_disabled)
        .stop_shown(p.is_stop_shown)
        .when_some(p.value, ChatComposer::value)
        .when_some(p.placeholder, ChatComposer::placeholder)
        .when_some(p.density, |composer, density| composer.density(density.0))
        .when_some(p.elevation, |composer, elevation| {
            composer.elevation(elevation.0)
        })
        .when_some(drawer, ChatComposer::drawer)
        .when_some(input, ChatComposer::input)
        .when_some(send_button, ChatComposer::send_button)
        .when_some(p.status, |composer, status| {
            composer.status(status.r#type.0, status.message)
        })
        .when_some(p.status_position, |composer, position| {
            composer.status_position(position.0)
        });
    for action in header_actions {
        composer = composer.header_action(action);
    }
    for context in header_context {
        composer = composer.header_context(context);
    }
    for action in footer_actions {
        composer = composer.footer_action(action);
    }
    for action in send_actions {
        composer = composer.send_action(action);
    }
    Ok(composer.into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ChatComposerDrawerProps {
    count: Option<usize>,
    label: Option<String>,
    collapsed_summary: Option<NodeProp>,
    is_collapsed: Option<bool>,
    #[serde(default)]
    default_is_collapsed: bool,
}

fn chat_composer_drawer(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ChatComposerDrawerProps = parse(props)?;
    let summary = p
        .collapsed_summary
        .map(|n| n.build(&id, "summary"))
        .transpose()?;
    let items = children.elements(&id)?;
    Ok(ChatComposerDrawer::new(id)
        .default_collapsed(p.default_is_collapsed)
        .when_some(p.count, ChatComposerDrawer::count)
        .when_some(p.label, ChatComposerDrawer::label)
        .when_some(summary, ChatComposerDrawer::collapsed_summary)
        .when_some(p.is_collapsed, ChatComposerDrawer::collapsed)
        .children(items)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ChatSendButtonProps {
    #[serde(default)]
    is_stop_shown: bool,
    is_disabled: Option<bool>,
    send_icon: Option<NodeProp>,
    stop_icon: Option<NodeProp>,
    size: Option<Astryx<ElementSize>>,
}

fn chat_send_button(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ChatSendButtonProps = parse(props)?;
    let send_icon = p.send_icon.map(|e| e.build(&id, "send")).transpose()?;
    let stop_icon = p.stop_icon.map(|e| e.build(&id, "stop")).transpose()?;
    Ok(ChatSendButton::new(id)
        .stop_shown(p.is_stop_shown)
        .when_some(p.is_disabled, ChatSendButton::disabled)
        .when_some(send_icon, ChatSendButton::send_icon)
        .when_some(stop_icon, ChatSendButton::stop_icon)
        .when_some(p.size, |button, size| button.size(size.0))
        .into_any_element())
}

/// Astryx's `ChatComposerToken` record, as a badge.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChatComposerTokenProp {
    value: String,
    label: String,
    #[serde(default)]
    variant: Astryx<BadgeVariant>,
    icon: Option<ElementProp>,
}

impl ChatComposerTokenProp {
    fn build(self, id: &ElementId) -> Result<ChatComposerToken, String> {
        let token = ChatComposerToken::new(self.value, self.label).variant(self.variant.0);
        let Some(icon) = self.icon else {
            return Ok(token);
        };
        // Checked here, as the token has nowhere to report an error later.
        icon.build(id, "icon")?;
        let id = id.clone();
        Ok(token.icon(move |_, _| {
            icon.build(&id, "icon")
                .unwrap_or_else(IntoElement::into_any_element)
        }))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ChatComposerInputProps {
    value: Option<String>,
    placeholder: Option<String>,
    max_rows: Option<usize>,
    #[serde(default)]
    triggers: Vec<ChatComposerTriggerProp>,
    label: Option<String>,
    is_disabled: Option<bool>,
    enter_key_hint: Option<Astryx<EnterKeyHint>>,
}

/// Astryx's `ChatComposerTrigger`. Choosing an item inserts the token of
/// `deserialize` whose value is the character and the item's id, or that
/// text.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ChatComposerTriggerProp {
    character: char,
    search_source: SearchSourceProp,
    render_item: Option<Map<String, Value>>,
    #[serde(default)]
    deserialize: Vec<ChatComposerTokenProp>,
    empty_search_text: Option<String>,
    loading_text: Option<String>,
    menu_label: Option<String>,
    #[serde(default)]
    has_multi_word_query: bool,
}

impl ChatComposerTriggerProp {
    fn build(self, id: &ElementId) -> Result<ChatComposerTrigger, String> {
        let tokens = self
            .deserialize
            .into_iter()
            .map(|token| token.build(id))
            .collect::<Result<Vec<_>, _>>()?;
        let token = Rc::new(move |value: &str| {
            let token = tokens.iter().find(|token| token.value().as_ref() == value);
            token.cloned()
        });
        let rows = self
            .render_item
            .map(|rows| search_rows(rows, id))
            .transpose()?;
        let (character, chosen, parent) = (self.character, token.clone(), id.clone());
        let source = self.search_source.build();
        let mut trigger = ChatComposerTrigger::new(character, source, move |item| {
            let value = format!("{character}{}", item.id());
            match chosen(&value) {
                Some(token) => ChatComposerInsert::from(token),
                None => format!("{value} ").into(),
            }
        })
        .deserialize(move |word| token(word))
        .multi_word_query(self.has_multi_word_query);
        if let Some(rows) = rows {
            trigger = trigger.render_item(move |item, _, _| search_row(&rows, item, &parent));
        }
        if let Some(text) = self.empty_search_text {
            trigger = trigger.empty_search_text(move |_, _| text.clone());
        }
        if let Some(text) = self.loading_text {
            trigger = trigger.loading_text(text);
        }
        if let Some(label) = self.menu_label {
            trigger = trigger.menu_label(label);
        }
        Ok(trigger)
    }
}

fn chat_composer_input(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ChatComposerInputProps = parse(props)?;
    let triggers = p
        .triggers
        .into_iter()
        .map(|trigger| trigger.build(&id))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(ChatComposerInput::new(id)
        .triggers(triggers)
        .when_some(p.value, ChatComposerInput::value)
        .when_some(p.placeholder, ChatComposerInput::placeholder)
        .when_some(p.max_rows, ChatComposerInput::max_rows)
        .when_some(p.label, ChatComposerInput::label)
        .when_some(p.is_disabled, ChatComposerInput::disabled)
        .when_some(p.enter_key_hint, |input, hint| input.enter_key_hint(hint.0))
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChatTokenizedTextProps {
    #[serde(default)]
    tokens: Vec<ChatComposerTokenProp>,
}

fn chat_tokenized_text(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ChatTokenizedTextProps = parse(props)?;
    let tokens = p
        .tokens
        .into_iter()
        .map(|token| token.build(&id))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(ChatTokenizedText::new(id, children.text()?)
        .tokens(tokens)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ChatToolCallProp {
    name: String,
    #[serde(default)]
    status: Astryx<ChatToolCallStatus>,
    target: Option<String>,
    duration: Option<String>,
    node: Option<String>,
    additions: Option<usize>,
    deletions: Option<usize>,
    stats: Option<String>,
    error_message: Option<String>,
    result_detail: Option<String>,
}

impl ChatToolCallProp {
    fn build(self) -> ChatToolCall {
        ChatToolCall::new(self.name)
            .status(self.status.0)
            .when_some(self.target, ChatToolCall::target)
            .when_some(self.duration, ChatToolCall::duration)
            .when_some(self.node, ChatToolCall::node)
            .when_some(self.additions, ChatToolCall::additions)
            .when_some(self.deletions, ChatToolCall::deletions)
            .when_some(self.stats, ChatToolCall::stats)
            .when_some(self.error_message, ChatToolCall::error_message)
            .when_some(self.result_detail, ChatToolCall::result_detail)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ChatToolCallsProps {
    calls: Vec<ChatToolCallProp>,
    label: Option<String>,
    is_expanded: Option<bool>,
    #[serde(default)]
    default_is_expanded: bool,
}

fn chat_tool_calls(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ChatToolCallsProps = parse(props)?;
    let calls = p.calls.into_iter().map(ChatToolCallProp::build);
    Ok(ChatToolCalls::new(id, calls)
        .default_open(p.default_is_expanded)
        .when_some(p.label, ChatToolCalls::label)
        .when_some(p.is_expanded, ChatToolCalls::open)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct OutlineProps {
    items: Vec<OutlineItemProp>,
    active_id: Option<String>,
    label: Option<String>,
    #[serde(default)]
    density: Astryx<OutlineDensity>,
}

/// Astryx's `OutlineItem` record.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OutlineItemProp {
    id: String,
    label: String,
    level: u8,
}

fn outline(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: OutlineProps = parse(props)?;
    let items = p
        .items
        .into_iter()
        .map(|item| OutlineItem::new(item.id, item.label, item.level));
    Ok(Outline::new(id, items)
        .when_some(p.active_id, Outline::active_id)
        .when_some(p.label, Outline::label)
        .density(p.density.0)
        .into_any_element())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct CodeProps {
    #[serde(default)]
    color: Astryx<CodeColor>,
    size: Option<Astryx<CodeSize>>,
}

fn code(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    _: ElementId,
) -> Result<AnyElement, String> {
    let p: CodeProps = parse(props)?;
    let code = Code::new(children.text()?).color(p.color.0);
    Ok(match p.size {
        Some(size) => code.size(size.0),
        None => code,
    }
    .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct CodeBlockProps {
    code: String,
    language: Option<String>,
    #[serde(default)]
    is_diff: bool,
    title: Option<String>,
    has_language_label: Option<bool>,
    #[serde(default)]
    has_line_numbers: bool,
    start_line_number: Option<usize>,
    #[serde(default)]
    highlight_lines: Vec<usize>,
    has_copy_button: Option<bool>,
    end_content: Option<ElementProp>,
    #[serde(default)]
    is_wrapped: bool,
    max_height: Option<CssLength>,
    #[serde(default)]
    is_collapsible: bool,
    collapsible_threshold: Option<usize>,
    #[serde(default)]
    size: Astryx<CodeBlockSize>,
    width: Option<CssLength>,
    #[serde(default)]
    container: Astryx<CodeBlockContainer>,
}

fn code_block(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: CodeBlockProps = parse(props)?;
    let rem = 16.0;
    let max_height = p.max_height.map(|l| l.length(rem)).transpose()?;
    let width = p.width.map(|l| l.length(rem)).transpose()?;
    let end = p.end_content.map(|e| e.build(&id, "end")).transpose()?;
    Ok(CodeBlock::new(id, p.code)
        .when_some(p.language, CodeBlock::language)
        .diff(p.is_diff)
        .when_some(p.title, CodeBlock::title)
        .when_some(p.has_language_label, CodeBlock::language_label)
        .line_numbers(p.has_line_numbers)
        .when_some(p.start_line_number, CodeBlock::start_line_number)
        .highlight_lines(p.highlight_lines)
        .when_some(p.has_copy_button, CodeBlock::copy_button)
        .when_some(end, |block, end| block.end_content(end))
        .wrapped(p.is_wrapped)
        .when_some(max_height, |block, height| block.max_height(height))
        .collapsible(p.is_collapsible)
        .when_some(p.collapsible_threshold, CodeBlock::collapsible_threshold)
        .size(p.size.0)
        .when_some(width, |block, width| block.width(width))
        .container(p.container.0)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct EmptyStateProps {
    title: String,
    heading_level: Option<u8>,
    description: Option<String>,
    icon: Option<ElementProp>,
    actions: Option<ElementProps>,
    #[serde(default)]
    is_compact: bool,
    style: Option<WidthStyle>,
}

fn empty_state(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: EmptyStateProps = parse(props)?;
    let mut empty = EmptyState::new(p.title).compact(p.is_compact);
    if let Some(level) = p.heading_level {
        empty = empty.heading_level(level);
    }
    if let Some(description) = p.description {
        empty = empty.description(description);
    }
    if let Some(icon) = p.icon {
        empty = empty.icon(icon.build(&id, "icon")?);
    }
    let actions = p.actions.map(ElementProps::into_vec).unwrap_or_default();
    for (i, action) in actions.into_iter().enumerate() {
        empty = empty.action(action.build(&id, &format!("action-{i}"))?);
    }
    Ok(empty
        .when_some(p.style, |empty, style| empty.w(px(style.width)))
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct CenterProps {
    #[serde(default)]
    axis: Astryx<CenterAxis>,
    width: Option<CssLength>,
    height: Option<CssLength>,
    max_width: Option<CssLength>,
    min_height: Option<CssLength>,
    padding: Option<Step>,
    padding_inline: Option<Step>,
    padding_inline_start: Option<Step>,
    padding_inline_end: Option<Step>,
    padding_block: Option<Step>,
    padding_block_start: Option<Step>,
    padding_block_end: Option<Step>,
}

fn center(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: CenterProps = parse(props)?;
    let rem = 16.0;
    let length = |l: Option<CssLength>| l.map(|l| l.length(rem)).transpose();
    let (width, height) = (length(p.width)?, length(p.height)?);
    let (max_width, min_height) = (length(p.max_width)?, length(p.min_height)?);
    let mut center = Center::new().axis(p.axis.0);
    for (step, set) in [
        (
            p.padding,
            Center::padding as fn(Center, SpacingStep) -> Center,
        ),
        (p.padding_inline, Center::padding_inline),
        (p.padding_inline_start, Center::padding_inline_start),
        (p.padding_inline_end, Center::padding_inline_end),
        (p.padding_block, Center::padding_block),
        (p.padding_block_start, Center::padding_block_start),
        (p.padding_block_end, Center::padding_block_end),
    ] {
        if let Some(step) = step {
            center = set(center, step.0);
        }
    }
    Ok(center
        .when_some(width, |c, w| c.w(w))
        .when_some(height, |c, h| c.h(h))
        .when_some(max_width, |c, w| c.max_w(w))
        .when_some(min_height, |c, h| c.min_h(h))
        .children(children.elements(&id)?)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct AspectRatioProps {
    ratio: f32,
    fit: Option<Astryx<AspectRatioFit>>,
}

fn aspect_ratio(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: AspectRatioProps = parse(props)?;
    let ratio = AspectRatio::new(p.ratio).children(children.elements(&id)?);
    Ok(match p.fit {
        Some(fit) => ratio.fit(fit.0),
        None => ratio,
    }
    .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct OverflowListProps {
    gap: Option<Step>,
    min_visible_items: Option<usize>,
    max_visible_items: Option<usize>,
    max_rows: Option<usize>,
    collapse_from: Option<Astryx<OverflowCollapse>>,
    /// Astryx's `overflowRenderer`, written as the element it returns, with
    /// `{count}` for the number of folded items (the web harness does the
    /// same).
    overflow_renderer: Option<Value>,
    style: Option<WidthStyle>,
}

fn overflow_list(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    typed_overflow_list(props, children, id).map(IntoElement::into_any_element)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct CarouselProps {
    label: Option<String>,
    gap: Option<Step>,
    padding: Option<Step>,
    has_buttons: Option<bool>,
    has_edge_fade: Option<bool>,
    #[serde(default)]
    has_loop: bool,
    #[serde(default)]
    has_snap: bool,
    handle_ref: Option<CarouselHandleRef>,
}

/// Astryx's `handleRef` as a case writes it: the item it scrolls to once the
/// carousel has mounted.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct CarouselHandleRef {
    scroll_to: usize,
}

fn carousel(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: CarouselProps = parse(props)?;
    let handle = CarouselHandle::new();
    let once = ElementId::Name(format!("{id}-scrolled").into());
    let carousel = Carousel::new(id.clone())
        .when_some(p.label, Carousel::label)
        .when_some(p.gap, |carousel, gap| carousel.gap(gap.0))
        .when_some(p.padding, |carousel, padding| carousel.padding(padding.0))
        .when_some(p.has_buttons, Carousel::has_buttons)
        .when_some(p.has_edge_fade, Carousel::has_edge_fade)
        .has_loop(p.has_loop)
        .has_snap(p.has_snap)
        .handle(&handle)
        .children(children.elements(&id)?);
    let Some(CarouselHandleRef { scroll_to }) = p.handle_ref else {
        return Ok(carousel.into_any_element());
    };
    // Its items have places once it is laid out.
    let scroll = gpui::canvas(
        move |_, window, cx| {
            let scrolled = window.use_keyed_state(once, cx, |_, _| false);
            if !scrolled.update(cx, |scrolled, _| std::mem::replace(scrolled, true)) {
                handle.scroll_to(scroll_to, window, cx);
                window.request_animation_frame();
            }
        },
        |_, (), _, _| {},
    );
    Ok(div()
        .w_full()
        .child(carousel)
        .child(scroll.absolute().size_0())
        .into_any_element())
}

fn typed_overflow_list(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<OverflowList, String> {
    let p: OverflowListProps = parse(props)?;
    let count = children.components()?.len();
    let indicator = |template: &Value, count: usize| -> Result<ElementProp, String> {
        let written = template.to_string().replace("{count}", &count.to_string());
        serde_json::from_str(&written).map_err(|e| format!("overflowRenderer: {e}"))
    };
    if let Some(template) = &p.overflow_renderer {
        indicator(template, count)?.build(&id, "more")?;
    }
    let mut list = OverflowList::new(id.clone())
        .children(children.elements(&id)?)
        .when_some(p.gap, |list, gap| list.gap(gap.0))
        .when_some(p.min_visible_items, OverflowList::min_visible_items)
        .when_some(p.max_visible_items, OverflowList::max_visible_items)
        .when_some(p.max_rows, OverflowList::max_rows)
        .when_some(p.collapse_from, |list, from| list.collapse_from(from.0))
        .when_some(p.style, |list, style| list.w(px(style.width)));
    if let Some(template) = p.overflow_renderer {
        list = list.overflow_renderer(move |folded, _, _| {
            indicator(&template, folded.len())
                .and_then(|element| element.build(&id, "more"))
                .expect("the renderer built when the case was read")
        });
    }
    Ok(list)
}

/// A `ReactNode` prop: text, or one element.
#[derive(Deserialize)]
#[serde(untagged)]
enum NodeProp {
    Text(String),
    Element(ElementProp),
}

impl NodeProp {
    fn build(self, parent: &ElementId, name: &str) -> Result<AnyElement, String> {
        match self {
            Self::Text(text) => Ok(text.into_any_element()),
            Self::Element(element) => element.build(parent, name),
        }
    }
}

/// A slot of several elements, or of one.
#[derive(Deserialize)]
#[serde(untagged)]
enum NodesProp {
    Many(Vec<NodeProp>),
    One(NodeProp),
}

impl Default for NodesProp {
    fn default() -> Self {
        Self::Many(Vec::new())
    }
}

impl NodesProp {
    fn build(self, parent: &ElementId, name: &str) -> Result<Vec<AnyElement>, String> {
        let nodes = match self {
            Self::Many(nodes) => nodes,
            Self::One(node) => vec![node],
        };
        nodes
            .into_iter()
            .enumerate()
            .map(|(ix, node)| node.build(parent, &format!("{name}-{ix}")))
            .collect()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct BlockquoteProps {
    cite: Option<NodeProp>,
    style: Option<WidthStyle>,
}

fn blockquote(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: BlockquoteProps = parse(props)?;
    let cite = p.cite.map(|cite| cite.build(&id, "cite")).transpose()?;
    let quote = match children.value {
        Some(Value::String(_)) => Blockquote::new().child(children.text()?),
        _ => Blockquote::new().children(children.elements(&id)?),
    };
    Ok(quote
        .when_some(cite, Blockquote::cite)
        .when_some(p.style, |quote, style| quote.w(px(style.width)))
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct KbdProps {
    keys: String,
}

fn kbd(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    _: ElementId,
) -> Result<AnyElement, String> {
    let p: KbdProps = parse(props)?;
    Ok(Kbd::new(p.keys).into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct CardProps {
    #[serde(default)]
    variant: Astryx<CardVariant>,
    #[serde(default)]
    elevation: Astryx<Elevation>,
    width: Option<f32>,
    height: Option<f32>,
    max_width: Option<f32>,
    min_height: Option<f32>,
    padding: Option<Step>,
}

fn card(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: CardProps = parse(props)?;
    Ok(Card::new()
        .variant(p.variant.0)
        .elevation(p.elevation.0)
        .children(children.elements(&id)?)
        .when_some(p.width, |card, width| card.w(px(width)))
        .when_some(p.height, |card, height| card.h(px(height)))
        .when_some(p.max_width, |card, width| card.max_w(px(width)))
        .when_some(p.min_height, |card, height| card.min_h(px(height)))
        .when_some(p.padding.map(|s| s.0), Card::padding)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ClickableCardProps {
    label: String,
    href: Option<String>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    variant: Astryx<CardVariant>,
    #[serde(default)]
    elevation: Astryx<Elevation>,
    width: Option<f32>,
    height: Option<f32>,
    max_width: Option<f32>,
    padding: Option<Step>,
}

fn clickable_card(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ClickableCardProps = parse(props)?;
    Ok(ClickableCard::new(id.clone(), p.label)
        .when_some(p.href, ClickableCard::href)
        .disabled(p.is_disabled)
        .variant(p.variant.0)
        .elevation(p.elevation.0)
        .children(children.elements(&id)?)
        .when_some(p.width, |card, width| card.w(px(width)))
        .when_some(p.height, |card, height| card.h(px(height)))
        .when_some(p.max_width, |card, width| card.max_w(px(width)))
        .when_some(p.padding.map(|s| s.0), ClickableCard::padding)
        .into_any_element())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ThumbnailProps {
    src: Option<String>,
    alt: Option<String>,
    label: Option<String>,
    /// The harness passes no-op handlers for `true`.
    on_remove: Option<bool>,
    on_click: Option<bool>,
    #[serde(default)]
    is_loading: bool,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    show_remove_on: Astryx<ThumbnailShowRemoveOn>,
}

fn thumbnail(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ThumbnailProps = parse(props)?;
    Ok(Thumbnail::new(id)
        .when_some(p.src, Thumbnail::src)
        .when_some(p.alt, Thumbnail::alt)
        .when_some(p.label, Thumbnail::label)
        .when(p.on_remove == Some(true), |t| t.on_remove(|_, _, _| {}))
        .when(p.on_click == Some(true), |t| t.on_click(|_, _, _| {}))
        .loading(p.is_loading)
        .disabled(p.is_disabled)
        .show_remove_on(p.show_remove_on.0)
        .into_any_element())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct SelectableCardProps {
    label: String,
    is_selected: Option<bool>,
    value: Option<String>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    variant: Astryx<CardVariant>,
    #[serde(default)]
    elevation: Astryx<Elevation>,
    width: Option<f32>,
    height: Option<f32>,
    max_width: Option<f32>,
    padding: Option<Step>,
}

fn selectable_card(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: SelectableCardProps = parse(props)?;
    // A value without a selection makes the card a member of its group,
    // which needs no handler of its own (Astryx's `memberValue`).
    let member = p.value.is_some() && p.is_selected.is_none();
    Ok(SelectableCard::new(id.clone(), p.label)
        .selected(p.is_selected.unwrap_or(false))
        .when(!member, |card| card.on_change(|_, _, _| {}))
        .when_some(p.value, SelectableCard::value)
        .disabled(p.is_disabled)
        .variant(p.variant.0)
        .elevation(p.elevation.0)
        .children(children.elements(&id)?)
        .when_some(p.width, |card, width| card.w(px(width)))
        .when_some(p.height, |card, height| card.h(px(height)))
        .when_some(p.max_width, |card, width| card.max_w(px(width)))
        .when_some(p.padding.map(|s| s.0), SelectableCard::padding)
        .into_any_element())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct SelectableCardGroupProps {
    label: String,
    #[serde(rename = "type", default)]
    kind: Astryx<SelectableCardGroupType>,
    value: Option<OneOrMany>,
    #[serde(default)]
    is_label_hidden: bool,
    description: Option<String>,
    #[serde(default)]
    is_disabled: bool,
    orientation: Option<Astryx<Axis>>,
}

fn selectable_card_group(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: SelectableCardGroupProps = parse(props)?;
    Ok(SelectableCardGroup::new(id.clone(), p.label)
        .kind(p.kind.0)
        .when_some(p.value, |g, v| g.value(v.values()))
        .label_hidden(p.is_label_hidden)
        .when_some(p.description, SelectableCardGroup::description)
        .disabled(p.is_disabled)
        .when_some(p.orientation, |g, o| g.orientation(o.0))
        .children(children.elements(&id)?)
        .into_any_element())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct SectionProps {
    #[serde(default)]
    variant: Astryx<SectionVariant>,
    width: Option<f32>,
    height: Option<f32>,
    max_width: Option<f32>,
    min_height: Option<f32>,
    #[serde(default)]
    dividers: Vec<Astryx<SectionDivider>>,
    padding: Option<Step>,
    padding_inline: Option<Step>,
    padding_inline_start: Option<Step>,
    padding_inline_end: Option<Step>,
    padding_block: Option<Step>,
    padding_block_start: Option<Step>,
    padding_block_end: Option<Step>,
}

fn section(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: SectionProps = parse(props)?;
    Ok(Section::new()
        .variant(p.variant.0)
        .dividers(p.dividers.into_iter().map(|d| d.0))
        .when_some(p.padding.map(|s| s.0), Section::padding)
        .when_some(p.padding_inline.map(|s| s.0), Section::padding_inline)
        .when_some(
            p.padding_inline_start.map(|s| s.0),
            Section::padding_inline_start,
        )
        .when_some(
            p.padding_inline_end.map(|s| s.0),
            Section::padding_inline_end,
        )
        .when_some(p.padding_block.map(|s| s.0), Section::padding_block)
        .when_some(
            p.padding_block_start.map(|s| s.0),
            Section::padding_block_start,
        )
        .when_some(p.padding_block_end.map(|s| s.0), Section::padding_block_end)
        .when_some(p.width, |s, width| s.w(px(width)))
        .when_some(p.height, |s, height| s.h(px(height)))
        .when_some(p.max_width, |s, width| s.max_w(px(width)))
        .when_some(p.min_height, |s, height| s.min_h(px(height)))
        .children(children.elements(&id)?)
        .into_any_element())
}

/// One element or a list of them, as a slot prop takes (a Toolbar's
/// `startContent`).
#[derive(Deserialize)]
#[serde(untagged)]
enum ElementProps {
    One(ElementProp),
    Many(Vec<ElementProp>),
}

impl ElementProps {
    fn into_vec(self) -> Vec<ElementProp> {
        match self {
            Self::One(element) => vec![element],
            Self::Many(elements) => elements,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ToolbarProps {
    label: String,
    start_content: Option<ElementProps>,
    center_content: Option<ElementProps>,
    end_content: Option<ElementProps>,
    #[serde(default)]
    size: Astryx<ElementSize>,
    gap: Option<Step>,
    orientation: Option<Astryx<Axis>>,
    variant: Option<Astryx<SectionVariant>>,
    #[serde(default)]
    dividers: Vec<Astryx<SectionDivider>>,
    style: Option<WidthStyle>,
}

#[derive(Clone, Copy)]
enum Lane {
    Start,
    Center,
    End,
}

/// A toolbar whose lanes a case fills.
trait Lanes: Sized {
    fn add(self, lane: Lane, child: impl IntoElement + 'static) -> Self;
}

impl Lanes for Toolbar {
    fn add(self, lane: Lane, child: impl IntoElement + 'static) -> Self {
        match lane {
            Lane::Start => self.start(child),
            Lane::Center => self.center(child),
            Lane::End => self.end(child),
        }
    }
}

impl Lanes for TableSelectionToolbar {
    fn add(self, lane: Lane, child: impl IntoElement + 'static) -> Self {
        match lane {
            Lane::Start => self.start(child),
            Lane::Center => self.center(child),
            Lane::End => unreachable!("the selection toolbar fills its end lane"),
        }
    }
}

/// Adds a slot's elements to a toolbar lane, a Button or a TabList kept
/// typed so the toolbar sees whether to compensate its edge.
fn toolbar_lane<T: Lanes>(
    mut toolbar: T,
    lane: Lane,
    elements: Option<ElementProps>,
    parent: &ElementId,
) -> Result<T, String> {
    let name = match lane {
        Lane::Start => "start",
        Lane::Center => "center",
        Lane::End => "end",
    };
    for (i, element) in elements
        .map(ElementProps::into_vec)
        .unwrap_or_default()
        .into_iter()
        .enumerate()
    {
        let id = ElementId::Name(format!("{parent}-{name}-{i}").into());
        toolbar = if element.component == "Button" && element.children.is_none() {
            toolbar.add(lane, typed_button(&element.props, id)?)
        } else if element.component == "TabList" {
            let mut children = Children {
                value: element.children.as_ref(),
                used: false,
            };
            toolbar.add(lane, typed_tab_list(&element.props, &mut children, id)?)
        } else if element.component == "OverflowList" {
            let mut children = Children {
                value: element.children.as_ref(),
                used: false,
            };
            toolbar.add(
                lane,
                typed_overflow_list(&element.props, &mut children, id)?,
            )
        } else {
            let built = node(
                &element.component,
                &element.props,
                element.children.as_ref(),
                id,
            )?;
            toolbar.add(lane, built)
        };
    }
    Ok(toolbar)
}

fn toolbar(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ToolbarProps = parse(props)?;
    let mut toolbar = Toolbar::new(id.clone(), p.label)
        .size(p.size.0)
        .when_some(p.orientation, |t, orientation| t.orientation(orientation.0))
        .dividers(p.dividers.into_iter().map(|d| d.0))
        .when_some(p.variant, |t, variant| t.variant(variant.0))
        .when_some(p.gap.map(|s| s.0), Toolbar::gap)
        .when_some(p.style, |t, style| t.w(px(style.width)));
    toolbar = toolbar_lane(toolbar, Lane::Start, p.start_content, &id)?;
    toolbar = toolbar_lane(toolbar, Lane::Center, p.center_content, &id)?;
    toolbar = toolbar_lane(toolbar, Lane::End, p.end_content, &id)?;
    Ok(toolbar.into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TableSelection {
    selected_count: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TableSelectionToolbarProps {
    selection: TableSelection,
    label: Option<String>,
    clear_label: Option<String>,
    /// Astryx's `renderSelectionLabel`, written as a template whose
    /// `{count}` takes the count (the web harness does the same).
    render_selection_label: Option<String>,
    start_content: Option<ElementProps>,
    center_content: Option<ElementProps>,
    size: Option<Astryx<ElementSize>>,
    variant: Option<Astryx<SectionVariant>>,
    #[serde(default)]
    dividers: Vec<Astryx<SectionDivider>>,
    style: Option<WidthStyle>,
}

fn table_selection_toolbar(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TableSelectionToolbarProps = parse(props)?;
    let mut toolbar = TableSelectionToolbar::new(id.clone(), p.selection.selected_count)
        .when_some(p.label, TableSelectionToolbar::label)
        .when_some(p.clear_label, TableSelectionToolbar::clear_label)
        .when_some(p.render_selection_label, |t, template| {
            t.selection_label(move |count| template.replace("{count}", &count.to_string()))
        })
        .when_some(p.size, |t, size| t.size(size.0))
        .when_some(p.variant, |t, variant| t.variant(variant.0))
        .dividers(p.dividers.into_iter().map(|d| d.0))
        .when_some(p.style, |t, style| t.w(px(style.width)));
    toolbar = toolbar_lane(toolbar, Lane::Start, p.start_content, &id)?;
    toolbar = toolbar_lane(toolbar, Lane::Center, p.center_content, &id)?;
    Ok(toolbar.into_any_element())
}

/// GPUI text is always its own box; Astryx draws the same with `block`.
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Display {
    Block,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TextProps {
    #[expect(dead_code, reason = "only `block`, which GPUI text always is")]
    display: Option<Display>,
    #[serde(default, rename = "type")]
    role: Astryx<TextRole>,
    r#as: Option<String>,
    color: Option<Astryx<TextColor>>,
    size: Option<Astryx<TextSize>>,
    weight: Option<Astryx<TextWeight>>,
    justify: Option<Astryx<TextJustify>>,
    max_lines: Option<usize>,
    has_truncate_tooltip: Option<TruncateTooltipProp>,
    #[serde(default)]
    has_strikethrough: bool,
    #[serde(default)]
    has_tabular_numbers: bool,
    style: Option<WidthStyle>,
}

/// `hasTruncateTooltip`: whether a cut text has a tooltip, or its side.
#[derive(Clone, Copy, Deserialize)]
#[serde(untagged)]
enum TruncateTooltipProp {
    Shown(bool),
    On(Astryx<PopoverPlacement>),
}

impl TruncateTooltipProp {
    fn side(self) -> Option<PopoverPlacement> {
        match self {
            Self::Shown(shown) => shown.then_some(PopoverPlacement::Above),
            Self::On(side) => Some(side.0),
        }
    }
}

/// Words and links, as a list of children holds them.
fn sentence(parts: &[Value], parent: &ElementId) -> Result<Text, String> {
    parts
        .iter()
        .enumerate()
        .try_fold(Text::new(""), |text, (i, part)| {
            if let Value::String(words) = part {
                return Ok(text.text(words.clone()));
            }
            let mut link = Children {
                value: Some(part),
                used: false,
            };
            let [link] = &link.components()?[..] else {
                return Err(format!("a sentence holds words and links, got {part}"));
            };
            if link.component != "Link" {
                return Err(format!("a sentence cannot hold a {}", link.component));
            }
            let mut words = Children {
                value: link.children,
                used: false,
            };
            let id = ElementId::Name(format!("{parent}-{i}").into());
            Ok(text.link(link_of(link.props, &mut words, id)?))
        })
}

fn text(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TextProps = parse(props)?;
    let text = match children.value {
        Some(Value::Array(parts)) => {
            children.used = true;
            sentence(parts, &id)?
        }
        _ => Text::new(children.text()?),
    };
    Ok(text
        .role(p.role.0)
        .when_some(heading_level(p.r#as.as_deref())?, Text::heading)
        .when_some(p.color, |text, color| text.color(color.0))
        .when_some(p.size, |text, size| text.size(size.0))
        .when_some(p.weight, |text, weight| text.weight(weight.0))
        .when_some(p.justify, |text, justify| text.justify(justify.0))
        .when_some(p.max_lines, Text::max_lines)
        .when_some(p.has_truncate_tooltip, |text, shown| {
            text.truncate_tooltip(shown.side())
        })
        .strikethrough(p.has_strikethrough)
        .tabular_numbers(p.has_tabular_numbers)
        .when_some(p.style, |text, style| text.w(px(style.width)))
        .into_any_element())
}

/// The time the web harness's clock reads while it draws Calendar, Timer and
/// Timestamp cases (`PARITY_NOW` in `tools/parity-web/harness.jsx`), which
/// the GPUI side pins with `gpui_asterism::clock::set_now`.
pub(crate) const PARITY_NOW: i64 = 1_767_225_600_000;

/// The instant `ms` milliseconds from the epoch.
pub(crate) fn epoch_millis(ms: i64) -> std::time::SystemTime {
    let offset = std::time::Duration::from_millis(ms.unsigned_abs());
    if ms >= 0 {
        std::time::UNIX_EPOCH + offset
    } else {
        std::time::UNIX_EPOCH - offset
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TimerProps {
    start_time: Option<i64>,
    format: Option<Astryx<TimerFormat>>,
    #[serde(rename = "type")]
    role: Option<Astryx<TextRole>>,
    size: Option<Astryx<TextSize>>,
    color: Option<Astryx<TextColor>>,
    weight: Option<Astryx<TextWeight>>,
}

fn timer(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TimerProps = parse(props)?;
    let start = p.start_time.map(epoch_millis);
    Ok(Timer::new(id)
        .when_some(start, Timer::start_time)
        .when_some(p.format, |timer, format| timer.format(format.0))
        .when_some(p.role, |timer, role| timer.role(role.0))
        .when_some(p.size, |timer, size| timer.size(size.0))
        .when_some(p.color, |timer, color| timer.color(color.0))
        .when_some(p.weight, |timer, weight| timer.weight(weight.0))
        .into_any_element())
}

/// Astryx's Timestamp `value`: Unix seconds (milliseconds from 1e12) or an
/// ISO 8601 string.
#[derive(Deserialize)]
#[serde(untagged)]
enum TimestampValue {
    Number(f64),
    Text(String),
}

impl TimestampValue {
    /// Milliseconds since the epoch, as Astryx's `parseValue`; a date
    /// alone is UTC midnight, as `new Date` reads it.
    fn millis(&self) -> Result<i64, String> {
        match self {
            Self::Number(n) if *n < 1e12 => Ok((n * 1000.0).round() as i64),
            Self::Number(n) => Ok(n.round() as i64),
            Self::Text(text) => text
                .parse::<jiff::Timestamp>()
                .or_else(|_| {
                    text.parse::<jiff::civil::Date>()
                        .and_then(|date| date.to_zoned_datetime(jiff::tz::TimeZone::UTC))
                        .map(|zoned| zoned.timestamp())
                })
                .map(jiff::Timestamp::as_millisecond)
                .map_err(|err| format!("Timestamp value {text:?}: {err}")),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TimestampTooltipEntryProps {
    #[serde(rename = "timezoneID")]
    timezone_id: Option<String>,
    format: Option<Astryx<TimestampTooltipFormat>>,
    label: Option<String>,
    #[serde(default)]
    is_copyable: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TimestampProps {
    value: TimestampValue,
    format: Option<Astryx<TimestampFormat>>,
    #[serde(rename = "timezoneID")]
    timezone_id: Option<String>,
    auto_threshold: Option<f64>,
    has_tooltip: Option<bool>,
    #[serde(default)]
    tooltip_entries: Vec<TimestampTooltipEntryProps>,
    #[serde(default)]
    is_timezone_shown: bool,
    #[serde(default)]
    is_live: bool,
    #[serde(rename = "type")]
    role: Option<Astryx<TextRole>>,
    size: Option<Astryx<TextSize>>,
    color: Option<Astryx<TextColor>>,
    weight: Option<Astryx<TextWeight>>,
    href: Option<String>,
}

fn timestamp(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TimestampProps = parse(props)?;
    let value = epoch_millis(p.value.millis()?);
    let entries = p.tooltip_entries.into_iter().map(|props| {
        let mut entry = TimestampTooltipEntry::new().copyable(props.is_copyable);
        if let Some(zone) = props.timezone_id {
            entry = entry.time_zone(zone);
        }
        if let Some(format) = props.format {
            entry = entry.format(format.0);
        }
        if let Some(label) = props.label {
            entry = entry.label(label);
        }
        entry
    });
    Ok(Timestamp::new(id, value)
        .when_some(p.format, |timestamp, format| timestamp.format(format.0))
        .tooltip_entries(entries)
        .timezone_shown(p.is_timezone_shown)
        .live(p.is_live)
        .when_some(p.timezone_id, Timestamp::time_zone)
        .when_some(p.auto_threshold, |timestamp, seconds| {
            timestamp.auto_threshold(std::time::Duration::from_secs_f64(seconds))
        })
        .when_some(p.has_tooltip, Timestamp::has_tooltip)
        .when_some(p.role, |timestamp, role| timestamp.role(role.0))
        .when_some(p.size, |timestamp, size| timestamp.size(size.0))
        .when_some(p.color, |timestamp, color| timestamp.color(color.0))
        .when_some(p.weight, |timestamp, weight| timestamp.weight(weight.0))
        .when_some(p.href, Timestamp::href)
        .into_any_element())
}

/// An Astryx `ISODateString`.
struct IsoDate(Date);

impl<'de> Deserialize<'de> for IsoDate {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map(Self).map_err(D::Error::custom)
    }
}

/// An Astryx `DateRange`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DateRangeProps {
    start: IsoDate,
    end: IsoDate,
}

impl DateRangeProps {
    fn range(&self) -> DateRange {
        DateRange::new(self.start.0, self.end.0)
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum CalendarSelection {
    Date(IsoDate),
    Range(DateRangeProps),
}

/// Astryx's `weekStartsOn`: days after Sunday, or a day's name.
#[derive(Deserialize)]
#[serde(untagged)]
enum WeekStart {
    Number(i8),
    Name(String),
}

impl WeekStart {
    fn weekday(&self) -> Result<Weekday, String> {
        let days = match self {
            Self::Number(days) => *days,
            Self::Name(name) => ["sun", "mon", "tue", "wed", "thu", "fri", "sat"]
                .iter()
                .position(|day| day.eq_ignore_ascii_case(name))
                .map_or(-1, |days| days as i8),
        };
        Weekday::from_sunday_zero_offset(days).map_err(|e| format!("weekStartsOn: {e}"))
    }
}

/// The rules a case names in `dateConstraints`, as `DATE_CONSTRAINTS` in
/// `tools/parity-web/harness.jsx`.
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum DateConstraint {
    Weekdays,
}

impl DateConstraint {
    fn accepts(&self, date: Date) -> bool {
        match self {
            Self::Weekdays => !matches!(date.weekday(), Weekday::Saturday | Weekday::Sunday),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum CalendarMode {
    Single,
    Range,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct CalendarProps {
    mode: Option<CalendarMode>,
    value: Option<CalendarSelection>,
    number_of_months: Option<u8>,
    min: Option<IsoDate>,
    max: Option<IsoDate>,
    #[serde(default)]
    date_constraints: Vec<DateConstraint>,
    max_range_span: Option<u32>,
    min_range_span: Option<u32>,
    focus_date: Option<IsoDate>,
    has_outside_days: Option<bool>,
    #[serde(default)]
    has_week_numbers: bool,
    #[serde(default)]
    has_variable_row_count: bool,
    week_starts_on: Option<WeekStart>,
    style: Option<WidthStyle>,
}

fn calendar(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: CalendarProps = parse(props)?;
    let value = match (p.mode, p.value) {
        (None | Some(CalendarMode::Single), None) => CalendarValue::Single(None),
        (None | Some(CalendarMode::Single), Some(CalendarSelection::Date(date))) => date.0.into(),
        (Some(CalendarMode::Range), None) => CalendarValue::Range(None),
        (Some(CalendarMode::Range), Some(CalendarSelection::Range(range))) => range.range().into(),
        _ => return Err("value: a date in single mode, a range in range mode".into()),
    };
    let week_start = p.week_starts_on.map(|start| start.weekday()).transpose()?;
    let calendar = p
        .date_constraints
        .into_iter()
        .fold(Calendar::new(id).value(value), |calendar, constraint| {
            calendar.date_constraint(move |date| constraint.accepts(*date))
        });
    Ok(calendar
        .week_numbers(p.has_week_numbers)
        .variable_rows(p.has_variable_row_count)
        .when_some(p.number_of_months, Calendar::months)
        .when_some(p.min, |calendar, min| calendar.min(min.0))
        .when_some(p.max, |calendar, max| calendar.max(max.0))
        .when_some(p.max_range_span, Calendar::max_range_span)
        .when_some(p.min_range_span, Calendar::min_range_span)
        .when_some(p.focus_date, |calendar, date| calendar.focus_date(date.0))
        .when_some(p.has_outside_days, Calendar::outside_days)
        .when_some(week_start, Calendar::week_starts_on)
        .when_some(p.style, |calendar, style| calendar.w(px(style.width)))
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct DateInputProps {
    label: String,
    value: Option<IsoDate>,
    min: Option<IsoDate>,
    max: Option<IsoDate>,
    #[serde(default)]
    date_constraints: Vec<DateConstraint>,
    number_of_months: Option<u8>,
    week_starts_on: Option<WeekStart>,
    #[serde(default)]
    format: Astryx<DateInputFormat>,
    placeholder: Option<String>,
    description: Option<String>,
    label_tooltip: Option<String>,
    #[serde(default)]
    size: Astryx<ElementSize>,
    status: Option<StatusProps>,
    status_variant: Option<Astryx<FieldStatusVariant>>,
    entry_error_behavior: Option<Astryx<EntryErrorBehavior>>,
    width: Option<f32>,
    #[serde(default)]
    is_disabled: bool,
    disabled_message: Option<String>,
    #[serde(default)]
    is_loading: bool,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    #[serde(default)]
    is_label_hidden: bool,
    #[serde(default)]
    has_clear: bool,
}

fn date_input(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: DateInputProps = parse(props)?;
    let week_start = p.week_starts_on.map(|start| start.weekday()).transpose()?;
    let input = p
        .date_constraints
        .into_iter()
        .fold(DateInput::new(id, p.label), |input, constraint| {
            input.date_constraint(move |date| constraint.accepts(*date))
        });
    Ok(input
        .value(p.value.map(|date| date.0))
        .min(p.min.map(|date| date.0))
        .max(p.max.map(|date| date.0))
        .format(p.format.0)
        .size(p.size.0)
        .disabled(p.is_disabled)
        .loading(p.is_loading)
        .optional(p.is_optional)
        .required(p.is_required)
        .label_hidden(p.is_label_hidden)
        .has_clear(p.has_clear)
        .when_some(p.number_of_months, DateInput::months)
        .when_some(week_start, DateInput::week_starts_on)
        .when_some(p.placeholder, DateInput::placeholder)
        .when_some(p.description, DateInput::description)
        .when_some(p.label_tooltip, DateInput::label_tooltip)
        .when_some(p.width, |input, width| input.width(px(width)))
        .when_some(p.status, |input, status| input.status(status.status()))
        .when_some(p.status_variant, |input, v| input.status_variant(v.0))
        .when_some(p.entry_error_behavior, |input, b| {
            input.entry_error_behavior(b.0)
        })
        .when_some(p.disabled_message, DateInput::disabled_message)
        .into_any_element())
}

/// A preset, whose `range` the web side's `getRange` returns.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PresetProps {
    label: String,
    range: DateRangeProps,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct DateRangeInputProps {
    label: String,
    value: Option<DateRangeProps>,
    min: Option<IsoDate>,
    max: Option<IsoDate>,
    #[serde(default)]
    date_constraints: Vec<DateConstraint>,
    max_range_span: Option<u32>,
    min_range_span: Option<u32>,
    #[serde(default)]
    presets: Vec<PresetProps>,
    number_of_months: Option<u8>,
    week_starts_on: Option<WeekStart>,
    placeholder: Option<String>,
    description: Option<String>,
    label_tooltip: Option<String>,
    #[serde(default)]
    size: Astryx<ElementSize>,
    status: Option<StatusProps>,
    status_variant: Option<Astryx<FieldStatusVariant>>,
    width: Option<f32>,
    #[serde(default)]
    is_disabled: bool,
    disabled_message: Option<String>,
    #[serde(default)]
    is_loading: bool,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    #[serde(default)]
    is_label_hidden: bool,
    has_clear: Option<bool>,
}

fn date_range_input(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: DateRangeInputProps = parse(props)?;
    let week_start = p.week_starts_on.map(|start| start.weekday()).transpose()?;
    let input = p
        .date_constraints
        .into_iter()
        .fold(DateRangeInput::new(id, p.label), |input, constraint| {
            input.date_constraint(move |date| constraint.accepts(*date))
        });
    Ok(input
        .value(p.value.map(|range| range.range()))
        .min(p.min.map(|date| date.0))
        .max(p.max.map(|date| date.0))
        .presets(
            p.presets
                .into_iter()
                .map(|preset| DateRangePreset::new(preset.label, preset.range.range())),
        )
        .size(p.size.0)
        .disabled(p.is_disabled)
        .loading(p.is_loading)
        .optional(p.is_optional)
        .required(p.is_required)
        .label_hidden(p.is_label_hidden)
        .when_some(p.has_clear, DateRangeInput::has_clear)
        .when_some(p.max_range_span, DateRangeInput::max_range_span)
        .when_some(p.min_range_span, DateRangeInput::min_range_span)
        .when_some(p.number_of_months, DateRangeInput::months)
        .when_some(week_start, DateRangeInput::week_starts_on)
        .when_some(p.placeholder, DateRangeInput::placeholder)
        .when_some(p.description, DateRangeInput::description)
        .when_some(p.label_tooltip, DateRangeInput::label_tooltip)
        .when_some(p.width, |input, width| input.width(px(width)))
        .when_some(p.status, |input, status| input.status(status.status()))
        .when_some(p.status_variant, |input, v| input.status_variant(v.0))
        .when_some(p.disabled_message, DateRangeInput::disabled_message)
        .into_any_element())
}

/// An Astryx `ISOTimeString` ("14:30", "14:30:15").
#[derive(Clone, Copy)]
struct IsoTime(Time);

impl<'de> Deserialize<'de> for IsoTime {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map(Self).map_err(D::Error::custom)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TimeInputProps {
    label: String,
    value: Option<IsoTime>,
    min: Option<IsoTime>,
    max: Option<IsoTime>,
    hour_format: Option<Astryx<HourFormat>>,
    #[serde(default)]
    has_seconds: bool,
    increment: Option<u32>,
    placeholder: Option<String>,
    description: Option<String>,
    label_tooltip: Option<String>,
    #[serde(default)]
    size: Astryx<ElementSize>,
    status: Option<StatusProps>,
    status_variant: Option<Astryx<FieldStatusVariant>>,
    entry_error_behavior: Option<Astryx<EntryErrorBehavior>>,
    width: Option<f32>,
    #[serde(default)]
    is_disabled: bool,
    disabled_message: Option<String>,
    #[serde(default)]
    is_loading: bool,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    #[serde(default)]
    is_label_hidden: bool,
    #[serde(default)]
    has_clear: bool,
}

fn time_input(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TimeInputProps = parse(props)?;
    Ok(TimeInput::new(id, p.label)
        .value(p.value.map(|time| time.0))
        .min(p.min.map(|time| time.0))
        .max(p.max.map(|time| time.0))
        .has_seconds(p.has_seconds)
        .size(p.size.0)
        .disabled(p.is_disabled)
        .loading(p.is_loading)
        .optional(p.is_optional)
        .required(p.is_required)
        .label_hidden(p.is_label_hidden)
        .has_clear(p.has_clear)
        .when_some(p.hour_format, |input, format| input.hour_format(format.0))
        .when_some(p.increment, TimeInput::increment)
        .when_some(p.placeholder, TimeInput::placeholder)
        .when_some(p.description, TimeInput::description)
        .when_some(p.label_tooltip, TimeInput::label_tooltip)
        .when_some(p.width, |input, width| input.width(px(width)))
        .when_some(p.status, |input, status| input.status(status.status()))
        .when_some(p.status_variant, |input, v| input.status_variant(v.0))
        .when_some(p.entry_error_behavior, |input, b| {
            input.entry_error_behavior(b.0)
        })
        .when_some(p.disabled_message, TimeInput::disabled_message)
        .into_any_element())
}

/// An Astryx `ISODateTimeString` ("2026-03-21T14:30").
#[derive(Clone, Copy)]
struct IsoDateTime(DateTime);

impl<'de> Deserialize<'de> for IsoDateTime {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map(Self).map_err(D::Error::custom)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct DateTimeInputProps {
    label: String,
    value: Option<IsoDateTime>,
    min: Option<IsoDateTime>,
    max: Option<IsoDateTime>,
    #[serde(default)]
    date_constraints: Vec<DateConstraint>,
    number_of_months: Option<u8>,
    week_starts_on: Option<WeekStart>,
    hour_format: Option<Astryx<HourFormat>>,
    #[serde(default)]
    has_seconds: bool,
    time_increment: Option<u32>,
    time_option_interval: Option<u32>,
    placeholder: Option<String>,
    time_placeholder: Option<String>,
    time_label: Option<String>,
    description: Option<String>,
    label_tooltip: Option<String>,
    #[serde(default)]
    size: Astryx<ElementSize>,
    status: Option<StatusProps>,
    entry_error_behavior: Option<Astryx<EntryErrorBehavior>>,
    width: Option<f32>,
    #[serde(default)]
    is_disabled: bool,
    disabled_message: Option<String>,
    #[serde(default)]
    is_loading: bool,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    #[serde(default)]
    is_label_hidden: bool,
    #[serde(default)]
    has_clear: bool,
}

fn date_time_input(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: DateTimeInputProps = parse(props)?;
    let week_start = p.week_starts_on.map(|start| start.weekday()).transpose()?;
    let input = p
        .date_constraints
        .into_iter()
        .fold(DateTimeInput::new(id, p.label), |input, constraint| {
            input.date_constraint(move |date| constraint.accepts(*date))
        });
    Ok(input
        .value(p.value.map(|at| at.0))
        .min(p.min.map(|at| at.0))
        .max(p.max.map(|at| at.0))
        .has_seconds(p.has_seconds)
        .size(p.size.0)
        .disabled(p.is_disabled)
        .loading(p.is_loading)
        .optional(p.is_optional)
        .required(p.is_required)
        .label_hidden(p.is_label_hidden)
        .has_clear(p.has_clear)
        .when_some(p.number_of_months, DateTimeInput::months)
        .when_some(week_start, DateTimeInput::week_starts_on)
        .when_some(p.hour_format, |input, format| input.hour_format(format.0))
        .when_some(p.time_increment, DateTimeInput::time_increment)
        .when_some(p.time_option_interval, DateTimeInput::time_option_interval)
        .when_some(p.placeholder, DateTimeInput::placeholder)
        .when_some(p.time_placeholder, DateTimeInput::time_placeholder)
        .when_some(p.time_label, DateTimeInput::time_label)
        .when_some(p.description, DateTimeInput::description)
        .when_some(p.label_tooltip, DateTimeInput::label_tooltip)
        .when_some(p.width, |input, width| input.width(px(width)))
        .when_some(p.status, |input, status| input.status(status.status()))
        .when_some(p.entry_error_behavior, |input, b| {
            input.entry_error_behavior(b.0)
        })
        .when_some(p.disabled_message, DateTimeInput::disabled_message)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct LinkProps {
    label: Option<String>,
    href: Option<String>,
    #[serde(default)]
    has_underline: bool,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    is_external_link: bool,
    new_tab_label: Option<String>,
    /// Whether the case passes a click handler.
    #[serde(default)]
    on_click: bool,
    tooltip: Option<String>,
    #[serde(default)]
    is_standalone: bool,
    #[serde(default, rename = "type")]
    role: Astryx<TextRole>,
    weight: Option<Astryx<TextWeight>>,
    color: Option<Astryx<TextColor>>,
    size: Option<Astryx<TextSize>>,
    max_lines: Option<usize>,
    style: Option<WidthStyle>,
}

fn link(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let width = parse::<LinkProps>(props)?.style.map(|style| style.width);
    // Astryx sizes the link's root; this one fills the box it is given up
    // to its text's width.
    Ok(sized(link_of(props, children, id)?, width))
}

fn link_of(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<Link, String> {
    let p: LinkProps = parse(props)?;
    Ok(Link::new(id, children.text()?)
        .when_some(p.label, Link::label)
        .when_some(p.href, Link::href)
        .underline(p.has_underline)
        .disabled(p.is_disabled)
        .external(p.is_external_link)
        .when_some(p.new_tab_label, Link::new_tab_label)
        .when(p.on_click, |link| link.on_click(|_, _, _| {}))
        .when_some(p.tooltip, Link::tooltip)
        .standalone(p.is_standalone)
        .role(p.role.0)
        .when_some(p.weight, |link, weight| link.weight(weight.0))
        .when_some(p.color, |link, color| link.color(color.0))
        .when_some(p.size, |link, size| link.size(size.0))
        .when_some(p.max_lines, Link::max_lines))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct HeadingProps {
    level: u8,
    accessibility_level: Option<u8>,
    #[serde(rename = "type")]
    kind: Option<Astryx<HeadingType>>,
    color: Option<Astryx<TextColor>>,
    weight: Option<Astryx<TextWeight>>,
    justify: Option<Astryx<TextJustify>>,
    max_lines: Option<usize>,
    has_truncate_tooltip: Option<TruncateTooltipProp>,
    #[serde(default)]
    has_strikethrough: bool,
    style: Option<WidthStyle>,
}

fn heading(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    _: ElementId,
) -> Result<AnyElement, String> {
    let p: HeadingProps = parse(props)?;
    if !(1..=6).contains(&p.level) {
        return Err(format!("level {} is not 1 to 6", p.level));
    }
    Ok(Heading::new(p.level, children.text()?)
        .when_some(p.accessibility_level, Heading::accessibility_level)
        .when_some(p.kind, |heading, kind| heading.kind(kind.0))
        .when_some(p.color, |heading, color| heading.color(color.0))
        .when_some(p.weight, |heading, weight| heading.weight(weight.0))
        .when_some(p.justify, |heading, justify| heading.justify(justify.0))
        .when_some(p.max_lines, Heading::max_lines)
        .when_some(p.has_truncate_tooltip, |heading, shown| {
            heading.truncate_tooltip(shown.side())
        })
        .strikethrough(p.has_strikethrough)
        .when_some(p.style, |heading, style| heading.w(px(style.width)))
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VisuallyHiddenProps {
    r#as: Option<String>,
}

fn visually_hidden(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    _: ElementId,
) -> Result<AnyElement, String> {
    let p: VisuallyHiddenProps = parse(props)?;
    Ok(VisuallyHidden::new(children.text()?)
        .when_some(heading_level(p.r#as.as_deref())?, VisuallyHidden::heading)
        .into_any_element())
}

/// The heading an `as` prop makes of a text, if it does.
fn heading_level(tag: Option<&str>) -> Result<Option<u8>, String> {
    match tag {
        None | Some("span" | "div" | "p") => Ok(None),
        Some(tag) => match tag.strip_prefix('h').and_then(|level| level.parse().ok()) {
            Some(level) => Ok(Some(level)),
            None => Err(format!(
                "`as` is a heading, a span, a div or a p, got {tag}"
            )),
        },
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct SwitchProps {
    label: String,
    value: bool,
    #[serde(default)]
    size: Astryx<ControlSize>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    is_label_hidden: bool,
    description: Option<String>,
    label_tooltip: Option<String>,
    label_icon: Option<String>,
    #[serde(default)]
    label_position: Astryx<SwitchLabelPosition>,
    #[serde(default)]
    label_spacing: Astryx<SwitchLabelSpacing>,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    status: Option<StatusProps>,
    disabled_message: Option<String>,
    #[serde(default)]
    is_loading: bool,
    width: Option<f32>,
}

fn switch(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: SwitchProps = parse(props)?;
    Ok(Switch::new(id, p.label)
        .checked(p.value)
        .size(p.size.0)
        .disabled(p.is_disabled)
        .label_hidden(p.is_label_hidden)
        .when_some(p.description, Switch::description)
        .when_some(p.label_tooltip, Switch::label_tooltip)
        .when_some(p.label_icon, |switch, name| switch.label_icon_named(&name))
        .label_position(p.label_position.0)
        .label_spacing(p.label_spacing.0)
        .optional(p.is_optional)
        .required(p.is_required)
        .when_some(p.status, |switch, status| switch.status(status.status()))
        .when_some(p.disabled_message, Switch::disabled_message)
        .loading(p.is_loading)
        .when_some(p.width, |switch, width| switch.width(px(width)))
        .into_any_element())
}

/// A checkbox's `value`: checked or not, or `"indeterminate"`.
#[derive(Deserialize)]
#[serde(untagged)]
enum CheckboxValue {
    Checked(bool),
    Mixed(Indeterminate),
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Indeterminate {
    Indeterminate,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct CheckboxProps {
    label: String,
    value: CheckboxValue,
    #[serde(default)]
    size: Astryx<ControlSize>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    is_label_hidden: bool,
    description: Option<String>,
    label_icon: Option<String>,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    status: Option<StatusProps>,
    disabled_message: Option<String>,
    #[serde(default)]
    is_loading: bool,
    #[serde(default)]
    is_read_only: bool,
    width: Option<f32>,
}

fn checkbox(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: CheckboxProps = parse(props)?;
    let (checked, indeterminate) = match p.value {
        CheckboxValue::Checked(checked) => (checked, false),
        CheckboxValue::Mixed(Indeterminate::Indeterminate) => (false, true),
    };
    Ok(Checkbox::new(id, p.label)
        .checked(checked)
        .indeterminate(indeterminate)
        .size(p.size.0)
        .disabled(p.is_disabled)
        .label_hidden(p.is_label_hidden)
        .when_some(p.description, Checkbox::description)
        .when_some(p.label_icon, |checkbox, name| {
            checkbox.label_icon_named(&name)
        })
        .optional(p.is_optional)
        .required(p.is_required)
        .when_some(p.status, |checkbox, status| {
            checkbox.status(status.status())
        })
        .when_some(p.disabled_message, Checkbox::disabled_message)
        .loading(p.is_loading)
        .read_only(p.is_read_only)
        .when_some(p.width, |checkbox, width| checkbox.width(px(width)))
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ProgressBarProps {
    label: String,
    value: Option<f32>,
    max: Option<f32>,
    #[serde(default)]
    variant: Astryx<ProgressBarVariant>,
    #[serde(default)]
    has_value_label: bool,
    #[serde(default)]
    is_indeterminate: bool,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    is_label_hidden: bool,
    #[serde(default)]
    marks: Vec<ProgressBarMarkProps>,
}

/// An Astryx `ProgressBarMark`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProgressBarMarkProps {
    value: f32,
    label: String,
}

fn progress_bar(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ProgressBarProps = parse(props)?;
    let bar = p
        .marks
        .into_iter()
        .fold(ProgressBar::new(id, p.label), |bar, mark| {
            bar.mark(mark.value, mark.label)
        });
    Ok(bar
        .variant(p.variant.0)
        .value_label(p.has_value_label)
        .indeterminate(p.is_indeterminate)
        .disabled(p.is_disabled)
        .label_hidden(p.is_label_hidden)
        .when_some(p.value, ProgressBar::value)
        .when_some(p.max, ProgressBar::max)
        .into_any_element())
}

/// A TextInput's `type`: GPUI masks a password and has no other kinds.
#[derive(Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum InputType {
    #[default]
    Text,
    Password,
}

/// An Astryx `status` object.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StatusProps {
    #[serde(rename = "type")]
    kind: Astryx<InputStatusType>,
    message: Option<String>,
}

impl StatusProps {
    fn status(self) -> InputStatus {
        let status = InputStatus::new(self.kind.0);
        match self.message {
            Some(message) => status.message(message),
            None => status,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FieldStatusProps {
    #[serde(rename = "type")]
    kind: Astryx<InputStatusType>,
    message: String,
    variant: Option<Astryx<FieldStatusPlacement>>,
    style: Option<WidthStyle>,
}

fn field_status(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    _: ElementId,
) -> Result<AnyElement, String> {
    let p: FieldStatusProps = parse(props)?;
    let status = FieldStatus::new(p.kind.0, p.message)
        .when_some(p.variant, |this, variant| this.placement(variant.0));
    Ok(sized(status, p.style.map(|style| style.width)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CitationSourceProps {
    title: Option<String>,
    url: Option<String>,
    icon: Option<ElementProp>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CitationProps {
    number: u32,
    source: CitationSourceProps,
    variant: Option<Astryx<CitationVariant>>,
}

fn citation(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: CitationProps = parse(props)?;
    let icon = p
        .source
        .icon
        .map(|icon| icon.build(&id, "icon"))
        .transpose()?;
    Ok(Citation::new(id, p.number)
        .when_some(p.source.title, Citation::title)
        .when_some(p.source.url, Citation::url)
        .when_some(icon, Citation::icon)
        .when_some(p.variant, |this, variant| this.variant(variant.0))
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MarkdownSourceProps {
    title: String,
    url: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct MarkdownProps {
    #[serde(default)]
    display: Astryx<MarkdownDisplay>,
    #[serde(default)]
    density: Astryx<MarkdownDensity>,
    heading_level_start: Option<u8>,
    #[serde(default)]
    is_streaming: bool,
    sources: Option<BTreeMap<String, MarkdownSourceProps>>,
    #[serde(default)]
    citation_style: Astryx<CitationVariant>,
    content_width: Option<CssLength>,
    #[serde(default)]
    content_align: Astryx<MarkdownContentAlign>,
    /// `"gfm"`, the one value Astryx has.
    autolink: Option<String>,
}

fn markdown(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: MarkdownProps = parse(props)?;
    let width = p.content_width.map(|l| l.length(16.0)).transpose()?;
    let sources = p.sources.map(|sources| {
        sources.into_iter().map(|(id, source)| {
            let cited = MarkdownSource::new(source.title);
            let cited = match source.url {
                Some(url) => cited.url(url),
                None => cited,
            };
            (id, cited)
        })
    });
    Ok(Markdown::new(id, children.text()?)
        .display(p.display.0)
        .density(p.density.0)
        .when_some(p.heading_level_start, Markdown::heading_level_start)
        .streaming(p.is_streaming)
        .when_some(sources, |this, sources| this.sources(sources))
        .citation_style(p.citation_style.0)
        .when_some(width, |this, width| this.content_width(width))
        .content_align(p.content_align.0)
        .autolink(p.autolink.as_deref() == Some("gfm"))
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BreadcrumbsProps {
    separator: Option<String>,
    variant: Option<Astryx<BreadcrumbsVariant>>,
    label: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct BreadcrumbItemProps {
    href: Option<String>,
    /// Whether the case passes a click handler.
    #[serde(default)]
    on_click: bool,
    is_current: Option<bool>,
    start_icon: Option<ElementProp>,
    /// Astryx's `DropdownMenuOption` data rows.
    menu: Option<Vec<Value>>,
    menu_size: Option<Astryx<ElementSize>>,
}

fn breadcrumbs(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: BreadcrumbsProps = parse(props)?;
    let mut trail = Breadcrumbs::new(id.clone())
        .when_some(p.separator, Breadcrumbs::separator)
        .when_some(p.variant, |this, variant| this.variant(variant.0))
        .when_some(p.label, Breadcrumbs::label);
    for (i, child) in children.components()?.into_iter().enumerate() {
        if child.component != "BreadcrumbItem" {
            return Err(format!(
                "a child must be a BreadcrumbItem, got {}",
                child.component
            ));
        }
        let Some(Value::String(label)) = child.children else {
            return Err("a BreadcrumbItem's children must be text".into());
        };
        let item: BreadcrumbItemProps =
            parse(child.props).map_err(|e| format!("BreadcrumbItem: {e}"))?;
        let item_id = ElementId::Name(format!("{id}-item-{i}").into());
        let icon = item
            .start_icon
            .map(|icon| icon.build(&item_id, "icon"))
            .transpose()?;
        let menu = item
            .menu
            .as_ref()
            .map(|options| {
                let rows = menu_data(options)?;
                let rows = Children {
                    value: Some(&rows),
                    used: false,
                }
                .components()?;
                menu_entries(rows, &item_id)
            })
            .transpose()?;
        trail = trail.child(
            BreadcrumbItem::new(item_id, label.clone())
                .when_some(item.href, BreadcrumbItem::href)
                .when(item.on_click, |this| this.on_click(|_, _, _| {}))
                .when_some(item.is_current, BreadcrumbItem::current)
                .when_some(icon, BreadcrumbItem::start_icon)
                .when_some(menu, BreadcrumbItem::menu)
                .when_some(item.menu_size, |this, size| this.menu_size(size.0)),
        );
    }
    Ok(trail.into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct StepperProps {
    active_step: usize,
    orientation: Option<Astryx<Axis>>,
    /// Whether the case passes a click handler.
    #[serde(default)]
    on_step_click: bool,
    label: Option<String>,
    density: Option<Astryx<StepperDensity>>,
    indicator_position: Option<Astryx<StepIndicatorPosition>>,
    horizontal_options: Option<StepperHorizontalOptions>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct StepperHorizontalOptions {
    minimum_step_width: Option<f32>,
    collapsed_variant: Option<Astryx<StepperCollapsedVariant>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct StepProps {
    /// The step's index, which the Rust API takes from its position.
    step: usize,
    label: String,
    description: Option<String>,
    status: Option<Astryx<StepStatus>>,
    indicator: Option<StepIndicatorProp>,
    is_disabled: Option<bool>,
    is_optional: Option<bool>,
    end_content: Option<ElementProp>,
    density: Option<Astryx<StepperDensity>>,
}

/// A Step's `indicator`: a named kind or an element.
#[derive(Deserialize)]
#[serde(untagged)]
enum StepIndicatorProp {
    Named(Astryx<StepIndicator>),
    Element(ElementProp),
}

fn stepper(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: StepperProps = parse(props)?;
    let options = p.horizontal_options;
    let mut stepper = Stepper::new(id.clone(), p.active_step)
        .when_some(p.orientation, |this, axis| this.orientation(axis.0))
        .when(p.on_step_click, |this| this.on_step_click(|_, _, _| {}))
        .when_some(p.label, Stepper::label)
        .when_some(p.density, |this, density| this.density(density.0))
        .when_some(p.indicator_position, |this, position| {
            this.indicator_position(position.0)
        })
        .when_some(
            options.as_ref().and_then(|o| o.minimum_step_width),
            Stepper::minimum_step_width,
        )
        .when_some(
            options.and_then(|o| o.collapsed_variant),
            |this, variant| this.collapsed_variant(variant.0),
        );
    for (i, child) in children.components()?.into_iter().enumerate() {
        if child.component != "Step" {
            return Err(format!("a child must be a Step, got {}", child.component));
        }
        let s: StepProps = parse(child.props).map_err(|e| format!("Step: {e}"))?;
        if s.step != i {
            return Err(format!("Step {i} has `step` {}: steps go in order", s.step));
        }
        let step_id = ElementId::Name(format!("{id}-step-{i}").into());
        let end = s
            .end_content
            .map(|end| end.build(&step_id, "end"))
            .transpose()?;
        let content = Children {
            value: child.children,
            used: false,
        }
        .elements(&step_id)?;
        let mut step = gpui_asterism::Step::new(s.label)
            .when_some(s.description, gpui_asterism::Step::description)
            .when_some(s.status, |this, status| this.status(status.0))
            .when_some(s.is_disabled, gpui_asterism::Step::disabled)
            .when_some(s.is_optional, gpui_asterism::Step::optional)
            .when_some(end, gpui_asterism::Step::end_content)
            .when_some(s.density, |this, density| this.density(density.0))
            .children(content);
        match s.indicator {
            None => {}
            Some(StepIndicatorProp::Named(kind)) => step = step.indicator(kind.0),
            Some(StepIndicatorProp::Element(element)) => {
                step = step.indicator_element(element.build(&step_id, "indicator")?);
            }
        }
        stepper = stepper.step(step);
    }
    Ok(stepper.into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IconProps {
    icon: Astryx<IconName>,
    size: Option<Astryx<IconSize>>,
    color: Option<Astryx<IconColor>>,
    label: Option<String>,
}

fn icon(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    Ok(typed_icon(props, id)?.into_any_element())
}

fn typed_icon(props: &Map<String, Value>, id: ElementId) -> Result<Icon, String> {
    let p: IconProps = parse(props)?;
    Ok(Icon::new(p.icon.0)
        .when_some(p.size, |this, size| this.size(size.0))
        .when_some(p.color, |this, color| this.color(color.0))
        .when_some(p.label, |this, label| this.label(id, label)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct NavHeadingMenuProps {
    #[serde(default)]
    size: Astryx<ElementSize>,
    min_width: Option<f32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct NavHeadingMenuItemProps {
    label: String,
    description: Option<String>,
    icon: Option<IconProp>,
    href: Option<String>,
    #[serde(default)]
    is_disabled: bool,
}

/// Its rows are data to it, and what else it holds is drawn as it is.
fn nav_heading_menu(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: NavHeadingMenuProps = parse(props)?;
    let mut menu = NavHeadingMenu::new(id.clone())
        .size(p.size.0)
        .when_some(p.min_width, |menu, width| menu.min_width(px(width)));
    for (i, child) in children.components()?.into_iter().enumerate() {
        let child_id = ElementId::Name(format!("{id}-{i}").into());
        if child.component != "NavHeadingMenuItem" {
            menu = menu.child(node(
                child.component,
                child.props,
                child.children,
                child_id,
            )?);
            continue;
        }
        if child.children.is_some() {
            return Err("NavHeadingMenuItem does not take children".into());
        }
        let item: NavHeadingMenuItemProps =
            parse(child.props).map_err(|e| format!("NavHeadingMenuItem: {e}"))?;
        let mut row = NavHeadingMenuItem::new(item.label)
            .disabled(item.is_disabled)
            .when_some(item.description, NavHeadingMenuItem::description)
            .when_some(item.href, NavHeadingMenuItem::href);
        row = match item.icon {
            Some(IconProp::Name(name)) => row.icon_named(&name),
            Some(IconProp::Element(icon)) => row.icon(icon.build(&child_id, "icon")?),
            None => row,
        };
        menu = menu.item(row);
    }
    Ok(menu.into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NavIconProps {
    icon: ElementProp,
}

fn nav_icon(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    Ok(typed_nav_icon(props, id)?.into_any_element())
}

fn typed_nav_icon(props: &Map<String, Value>, id: ElementId) -> Result<NavIcon, String> {
    let p: NavIconProps = parse(props)?;
    Ok(NavIcon::new(p.icon.build(&id, "icon")?))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct StatusDotProps {
    variant: Astryx<StatusDotVariant>,
    label: String,
    #[serde(default)]
    is_pulsing: bool,
    tooltip: Option<String>,
    /// One component element, as a Popover's `content`.
    icon: Option<Value>,
}

fn status_dot(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: StatusDotProps = parse(props)?;
    let icon = match &p.icon {
        Some(icon) => {
            let icon_id = ElementId::Name(format!("{id}-icon").into());
            let mut icon = Children {
                value: Some(icon),
                used: false,
            }
            .elements(&icon_id)
            .map_err(|e| format!("icon: {e}"))?;
            match (icon.pop(), icon.is_empty()) {
                (Some(icon), true) => Some(icon),
                _ => return Err("icon must be one component".into()),
            }
        }
        None => None,
    };
    Ok(StatusDot::new(id, p.variant.0, p.label)
        .pulsing(p.is_pulsing)
        .when_some(p.tooltip, StatusDot::tooltip)
        .when_some(icon, StatusDot::icon)
        .into_any_element())
}

/// A CSS length as Astryx takes one: a number of pixels or a CSS string.
#[derive(Deserialize)]
#[serde(untagged)]
enum CssLength {
    Pixels(f32),
    Css(String),
}

impl CssLength {
    fn length(self, rem: f32) -> Result<gpui_asterism::Length, String> {
        let css = match self {
            Self::Pixels(pixels) => return Ok(px(pixels).into()),
            Self::Css(css) => css,
        };
        let number = |unit: &str| css.strip_suffix(unit)?.trim().parse::<f32>().ok();
        if let Some(percent) = number("%") {
            Ok(gpui_asterism::relative(percent / 100.0).into())
        } else if let Some(pixels) = number("px") {
            Ok(px(pixels).into())
        } else if let Some(rems) = number("rem") {
            Ok(px(rems * rem).into())
        } else {
            Err(format!("length `{css}` has no GPUI equivalent"))
        }
    }
}

/// Astryx's radius scale takes numbers as well as names.
#[derive(Deserialize)]
#[serde(untagged)]
enum SkeletonRadiusProp {
    Step(u8),
    Name(Astryx<SkeletonRadius>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct SkeletonProps {
    width: Option<CssLength>,
    height: Option<CssLength>,
    radius: Option<SkeletonRadiusProp>,
    #[serde(default)]
    index: u32,
}

fn skeleton(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: SkeletonProps = parse(props)?;
    let radius = skeleton_radius(p.radius)?;
    // A rem is the root font size, which Astryx leaves at the browser's.
    let rem = 16.0;
    let width = p.width.map(|w| w.length(rem)).transpose()?;
    let height = p.height.map(|h| h.length(rem)).transpose()?;
    Ok(Skeleton::new(id)
        .when_some(width, Skeleton::width)
        .when_some(height, Skeleton::height)
        .radius(radius)
        .index(p.index)
        .into_any_element())
}

fn skeleton_radius(radius: Option<SkeletonRadiusProp>) -> Result<SkeletonRadius, String> {
    Ok(match radius {
        Some(SkeletonRadiusProp::Step(step)) => {
            let name = step.to_string();
            SkeletonRadius::from_astryx_name(&name)
                .ok_or_else(|| format!("radius `{step}` has no GPUI equivalent"))?
        }
        Some(SkeletonRadiusProp::Name(name)) => name.0,
        None => SkeletonRadius::default(),
    })
}

/// A step of the spacing scale, which Astryx's props take as a number.
struct Step(SpacingStep);

impl<'de> Deserialize<'de> for Step {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let step = f32::deserialize(deserializer)?;
        SpacingStep::from_astryx_name(&step.to_string())
            .map(Self)
            .ok_or_else(|| D::Error::custom(format!("{step}: not a step of the spacing scale")))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct StackProps {
    direction: Option<Astryx<Axis>>,
    gap: Option<Step>,
    padding: Option<Step>,
    padding_inline: Option<Step>,
    padding_inline_start: Option<Step>,
    padding_inline_end: Option<Step>,
    padding_block: Option<Step>,
    padding_block_start: Option<Step>,
    padding_block_end: Option<Step>,
    #[serde(default)]
    is_scrollable: bool,
    width: Option<CssLength>,
    height: Option<CssLength>,
    max_width: Option<CssLength>,
    min_height: Option<CssLength>,
    h_align: Option<Astryx<StackAlign>>,
    v_align: Option<Astryx<StackAlign>>,
    justify: Option<Astryx<StackAlign>>,
    align: Option<Astryx<StackAlign>>,
    wrap: Option<Astryx<StackWrap>>,
}

fn stack(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: StackProps = parse(props)?;
    let stack = Stack::new().direction(p.direction.map_or(Axis::Vertical, |d| d.0));
    stack_with(stack, p, children, &id)
}

/// `stack` with `p`'s props but its direction.
fn stack_with(
    stack: Stack,
    p: StackProps,
    children: &mut Children<'_>,
    id: &ElementId,
) -> Result<AnyElement, String> {
    // A rem is the root font size, which Astryx leaves at the browser's.
    let rem = 16.0;
    let length = |l: Option<CssLength>| l.map(|l| l.length(rem)).transpose();
    let (width, height) = (length(p.width)?, length(p.height)?);
    let (max_width, min_height) = (length(p.max_width)?, length(p.min_height)?);
    Ok(stack
        .when_some(p.gap, |s, g| s.gap(g.0))
        .when_some(p.padding, |s, g| s.padding(g.0))
        .when_some(p.padding_inline, |s, g| s.padding_inline(g.0))
        .when_some(p.padding_inline_start, |s, g| s.padding_inline_start(g.0))
        .when_some(p.padding_inline_end, |s, g| s.padding_inline_end(g.0))
        .when_some(p.padding_block, |s, g| s.padding_block(g.0))
        .when_some(p.padding_block_start, |s, g| s.padding_block_start(g.0))
        .when_some(p.padding_block_end, |s, g| s.padding_block_end(g.0))
        .when(p.is_scrollable, |s| s.scrollable(id.clone()))
        .when_some(width, |s, w| s.w(w))
        .when_some(height, |s, h| s.h(h))
        .when_some(max_width, |s, w| s.max_w(w))
        .when_some(min_height, |s, h| s.min_h(h))
        .when_some(p.h_align, |s, a| s.h_align(a.0))
        .when_some(p.v_align, |s, a| s.v_align(a.0))
        .when_some(p.justify, |s, a| s.justify(a.0))
        .when_some(p.align, |s, a| s.align(a.0))
        .when_some(p.wrap, |s, w| s.wrap(w.0))
        .children(children.elements(id)?)
        .into_any_element())
}

/// `HStack` and `VStack`: a [`Stack`] with its direction fixed; their other
/// props reach the same `Stack` setters.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct DirectedStackProps {
    gap: Option<Step>,
    padding: Option<Step>,
    padding_inline: Option<Step>,
    padding_inline_start: Option<Step>,
    padding_inline_end: Option<Step>,
    padding_block: Option<Step>,
    padding_block_start: Option<Step>,
    padding_block_end: Option<Step>,
    #[serde(default)]
    is_scrollable: bool,
    width: Option<CssLength>,
    height: Option<CssLength>,
    max_width: Option<CssLength>,
    min_height: Option<CssLength>,
    h_align: Option<Astryx<StackAlign>>,
    v_align: Option<Astryx<StackAlign>>,
    justify: Option<Astryx<StackAlign>>,
    align: Option<Astryx<StackAlign>>,
    wrap: Option<Astryx<StackWrap>>,
}

impl From<DirectedStackProps> for StackProps {
    fn from(p: DirectedStackProps) -> Self {
        Self {
            direction: None,
            gap: p.gap,
            padding: p.padding,
            padding_inline: p.padding_inline,
            padding_inline_start: p.padding_inline_start,
            padding_inline_end: p.padding_inline_end,
            padding_block: p.padding_block,
            padding_block_start: p.padding_block_start,
            padding_block_end: p.padding_block_end,
            is_scrollable: p.is_scrollable,
            width: p.width,
            height: p.height,
            max_width: p.max_width,
            min_height: p.min_height,
            h_align: p.h_align,
            v_align: p.v_align,
            justify: p.justify,
            align: p.align,
            wrap: p.wrap,
        }
    }
}

fn directed_stack(
    stack: Stack,
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: &ElementId,
) -> Result<AnyElement, String> {
    let p: DirectedStackProps = parse(props)?;
    stack_with(stack, p.into(), children, id)
}

fn h_stack(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    directed_stack(HStack::new(), props, children, &id)
}

fn v_stack(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    directed_stack(VStack::new(), props, children, &id)
}

/// Astryx's `columns`: a count or responsive columns.
#[derive(Deserialize)]
#[serde(untagged)]
enum GridColumnsProp {
    Count(u16),
    Responsive(ResponsiveColumnsProp),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ResponsiveColumnsProp {
    min_width: f32,
    max: Option<u16>,
    repeat: Option<Astryx<GridRepeat>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct GridProps {
    columns: Option<GridColumnsProp>,
    width: Option<CssLength>,
    height: Option<CssLength>,
    max_width: Option<CssLength>,
    min_height: Option<CssLength>,
    gap: Option<Step>,
    row_gap: Option<Step>,
    column_gap: Option<Step>,
    row_height: Option<f32>,
    align: Option<Astryx<GridAlign>>,
    justify: Option<Astryx<GridAlign>>,
}

fn grid(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: GridProps = parse(props)?;
    // A rem is the root font size, which Astryx leaves at the browser's.
    let rem = 16.0;
    let length = |l: Option<CssLength>| l.map(|l| l.length(rem)).transpose();
    let (width, height) = (length(p.width)?, length(p.height)?);
    let (max_width, min_height) = (length(p.max_width)?, length(p.min_height)?);
    let columns = p.columns.map(|c| match c {
        GridColumnsProp::Count(n) => GridColumns::Count(n),
        GridColumnsProp::Responsive(r) => {
            let columns = GridColumns::min_width(r.min_width)
                .repeat(r.repeat.map_or(GridRepeat::Fill, |r| r.0));
            match r.max {
                Some(max) => columns.max(max),
                None => columns,
            }
        }
    });
    let mut grid = Grid::new(id.clone())
        .when_some(columns, Grid::columns)
        .when_some(p.gap, |g, s| g.gap(s.0))
        .when_some(p.row_gap, |g, s| g.row_gap(s.0))
        .when_some(p.column_gap, |g, s| g.column_gap(s.0))
        .when_some(p.row_height, Grid::row_height)
        .when_some(p.align, |g, a| g.align(a.0))
        .when_some(p.justify, |g, a| g.justify(a.0))
        .when_some(width, |g, w| g.w(w))
        .when_some(height, |g, h| g.h(h))
        .when_some(max_width, |g, w| g.max_w(w))
        .when_some(min_height, |g, h| g.min_h(h));
    for (i, child) in children.components()?.into_iter().enumerate() {
        let child_id = ElementId::Name(format!("{id}-{i}").into());
        if child.component == "GridSpan" {
            let p: GridSpanProps = parse(child.props)?;
            let mut nested = Children {
                value: child.children,
                used: false,
            };
            let span = GridSpan::new()
                .map(|s| match p.columns {
                    Some(GridSpanColumnsProp::Count(n)) => s.columns(n),
                    Some(GridSpanColumnsProp::Full(_)) => s.columns(GridSpanColumns::Full),
                    None => s,
                })
                .when_some(p.rows, GridSpan::rows)
                .children(nested.elements(&child_id)?);
            grid = grid.span(span);
        } else {
            grid = grid.child(node(
                child.component,
                child.props,
                child.children,
                child_id,
            )?);
        }
    }
    Ok(grid.into_any_element())
}

/// `GridSpan`'s `columns`: a count or `'full'`.
#[derive(Deserialize)]
#[serde(untagged)]
enum GridSpanColumnsProp {
    Count(u16),
    Full(FullSpan),
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum FullSpan {
    Full,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct GridSpanProps {
    columns: Option<GridSpanColumnsProp>,
    rows: Option<u16>,
}

/// A `GridSpan` is only drawn by the `Grid` it is a child of.
fn grid_span(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    _: ElementId,
) -> Result<AnyElement, String> {
    parse::<GridSpanProps>(props)?;
    Err("a GridSpan is only drawn as a child of a Grid".into())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct StackItemProps {
    #[serde(default)]
    size: Astryx<StackItemSize>,
    #[serde(default)]
    is_scrollable: bool,
    cross_align_self: Option<Astryx<StackAlign>>,
}

fn stack_item(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: StackItemProps = parse(props)?;
    Ok(StackItem::new()
        .size(p.size.0)
        .when(p.is_scrollable, |s| s.scrollable(id.clone()))
        .when_some(p.cross_align_self, |s, a| s.cross_align_self(a.0))
        .children(children.elements(&id)?)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct CollapsibleProps {
    trigger: String,
    default_is_open: Option<bool>,
    is_open: Option<bool>,
    #[serde(default)]
    is_disabled: bool,
    chevron_position: Option<Astryx<CollapsibleChevronPosition>>,
    value: Option<String>,
    style: Option<WidthStyle>,
}

fn typed_collapsible(
    props: &Map<String, Value>,
    children: Option<&Value>,
    id: ElementId,
) -> Result<(Collapsible, Option<f32>), String> {
    let p: CollapsibleProps = parse(props)?;
    let content = Children {
        value: children,
        used: false,
    }
    .elements(&id)?;
    let item = Collapsible::new(id, p.trigger)
        .when_some(p.default_is_open, Collapsible::default_open)
        .when_some(p.is_open, Collapsible::open)
        .disabled(p.is_disabled)
        .when_some(p.chevron_position, |c, position| {
            c.chevron_position(position.0)
        })
        .when_some(p.value, Collapsible::value)
        .children(content);
    Ok((item, p.style.map(|s| s.width)))
}

/// A width a case gives a full-width component, as a page's column would.
fn sized(element: impl IntoElement, width: Option<f32>) -> AnyElement {
    match width {
        Some(width) => div().w(px(width)).child(element).into_any_element(),
        None => element.into_any_element(),
    }
}

fn collapsible(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    children.used = true;
    let (item, width) = typed_collapsible(props, children.value, id)?;
    Ok(sized(item, width))
}

/// Astryx takes one value or a list.
#[derive(Deserialize)]
#[serde(untagged)]
enum OneOrMany {
    One(String),
    Many(Vec<String>),
}

impl OneOrMany {
    fn values(self) -> Vec<String> {
        match self {
            Self::One(value) if value.is_empty() => Vec::new(),
            Self::One(value) => vec![value],
            Self::Many(values) => values,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct CollapsibleGroupProps {
    #[serde(rename = "type", default)]
    kind: Astryx<CollapsibleGroupType>,
    default_value: Option<OneOrMany>,
    value: Option<OneOrMany>,
    #[serde(default)]
    has_dividers: bool,
    density: Option<Astryx<CollapsibleDensity>>,
    chevron_position: Option<Astryx<CollapsibleChevronPosition>>,
    style: Option<WidthStyle>,
}

fn collapsible_group(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: CollapsibleGroupProps = parse(props)?;
    if p.style.is_some() && !p.has_dividers {
        return Err("a group without dividers renders no element to style; size the case".into());
    }
    let mut group = CollapsibleGroup::new(id.clone())
        .kind(p.kind.0)
        .when_some(p.default_value, |g, v| g.default_value(v.values()))
        .when_some(p.value, |g, v| g.value(v.values()))
        .dividers(p.has_dividers)
        .when_some(p.density, |g, d| g.density(d.0))
        .when_some(p.chevron_position, |g, c| g.chevron_position(c.0));
    for (i, child) in children.components()?.into_iter().enumerate() {
        if child.component != "Collapsible" {
            return Err(format!(
                "a child must be a Collapsible, got {}",
                child.component
            ));
        }
        let child_id = ElementId::Name(format!("{id}-{i}").into());
        let (item, width) = typed_collapsible(child.props, child.children, child_id)
            .map_err(|e| format!("Collapsible: {e}"))?;
        if width.is_some() {
            return Err("size the group, not its items".into());
        }
        group = group.child(item);
    }
    Ok(sized(group, p.style.map(|s| s.width)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct SpinnerProps {
    #[serde(default)]
    size: Astryx<SpinnerSize>,
    #[serde(default)]
    shade: Astryx<SpinnerShade>,
    label: Option<String>,
    #[serde(rename = "aria-label")]
    aria_label: Option<String>,
}

fn spinner(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: SpinnerProps = parse(props)?;
    Ok(Spinner::new(id)
        .size(p.size.0)
        .shade(p.shade.0)
        .when_some(p.label, Spinner::label)
        .when_some(p.aria_label, Spinner::aria_label)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TextInputProps {
    label: String,
    value: String,
    #[serde(default, rename = "type")]
    kind: InputType,
    placeholder: Option<String>,
    description: Option<String>,
    label_tooltip: Option<String>,
    #[serde(default)]
    size: Astryx<ElementSize>,
    status: Option<StatusProps>,
    width: Option<f32>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    is_read_only: bool,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    #[serde(default)]
    is_label_hidden: bool,
    enter_key_hint: Option<Astryx<EnterKeyHint>>,
    auto_capitalize: Option<Astryx<AutoCapitalize>>,
    has_auto_correct: Option<bool>,
    #[serde(default)]
    has_auto_focus: bool,
    start_icon: Option<String>,
    #[serde(default)]
    is_loading: bool,
    #[serde(default)]
    has_clear: bool,
    status_variant: Option<Astryx<FieldStatusVariant>>,
    disabled_message: Option<String>,
}

fn text_input(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TextInputProps = parse(props)?;
    Ok(TextInput::new(id, p.label)
        .when_some(p.label_tooltip, TextInput::label_tooltip)
        .value(p.value)
        .masked(p.kind == InputType::Password)
        .size(p.size.0)
        .disabled(p.is_disabled)
        .read_only(p.is_read_only)
        .optional(p.is_optional)
        .required(p.is_required)
        .label_hidden(p.is_label_hidden)
        .autofocus(p.has_auto_focus)
        .when_some(p.enter_key_hint, |input, hint| input.enter_key_hint(hint.0))
        .when_some(p.auto_capitalize, |input, capitalize| {
            input.auto_capitalize(capitalize.0)
        })
        .when_some(p.has_auto_correct, TextInput::auto_correct)
        .when_some(p.placeholder, TextInput::placeholder)
        .when_some(p.description, TextInput::description)
        .when_some(p.width, |input, width| input.width(px(width)))
        .when_some(p.status, |input, status| input.status(status.status()))
        .when_some(p.start_icon, |input, name| input.start_icon_named(&name))
        .loading(p.is_loading)
        .has_clear(p.has_clear)
        .when_some(p.status_variant, |input, v| input.status_variant(v.0))
        .when_some(p.disabled_message, TextInput::disabled_message)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct NumberInputProps {
    label: String,
    label_icon: Option<String>,
    value: Option<f64>,
    placeholder: Option<String>,
    description: Option<String>,
    label_tooltip: Option<String>,
    #[serde(default)]
    size: Astryx<ElementSize>,
    status: Option<StatusProps>,
    width: Option<f32>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    is_read_only: bool,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    #[serde(default)]
    is_label_hidden: bool,
    #[serde(default)]
    has_auto_focus: bool,
    start_icon: Option<String>,
    #[serde(default)]
    has_clear: bool,
    status_variant: Option<Astryx<FieldStatusVariant>>,
    disabled_message: Option<String>,
    min: Option<f64>,
    max: Option<f64>,
    step: Option<f64>,
    #[serde(default)]
    is_integer_only: bool,
    #[serde(default)]
    has_number_steppers: bool,
    units: Option<String>,
    is_wheel_enabled: Option<bool>,
    entry_error_behavior: Option<Astryx<EntryErrorBehavior>>,
    /// A handler, which the harness passes as a no-op for `true`: a held
    /// stepper commits through it when the pointer is released.
    #[serde(default)]
    on_change: bool,
}

fn number_input(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: NumberInputProps = parse(props)?;
    Ok(NumberInput::new(id, p.label)
        .when_some(p.label_tooltip, NumberInput::label_tooltip)
        .when_some(p.label_icon, |input, name| input.label_icon_named(&name))
        .value(p.value)
        .size(p.size.0)
        .disabled(p.is_disabled)
        .read_only(p.is_read_only)
        .optional(p.is_optional)
        .required(p.is_required)
        .label_hidden(p.is_label_hidden)
        .autofocus(p.has_auto_focus)
        .when_some(p.placeholder, NumberInput::placeholder)
        .when_some(p.description, NumberInput::description)
        .when_some(p.width, |input, width| input.width(px(width)))
        .when_some(p.status, |input, status| input.status(status.status()))
        .when_some(p.start_icon, |input, name| input.start_icon_named(&name))
        .has_clear(p.has_clear)
        .when_some(p.status_variant, |input, v| input.status_variant(v.0))
        .when_some(p.disabled_message, NumberInput::disabled_message)
        .min(p.min)
        .max(p.max)
        .step(p.step)
        .integer_only(p.is_integer_only)
        .has_number_steppers(p.has_number_steppers)
        .when_some(p.units, NumberInput::units)
        .when_some(p.is_wheel_enabled, NumberInput::wheel_enabled)
        .when_some(p.entry_error_behavior, |input, b| {
            input.entry_error_behavior(b.0)
        })
        .when(p.on_change, |input| input.on_change(|_, _, _| {}))
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct PaginationProps {
    page: usize,
    /// A handler, which the harness passes as a no-op for `true`.
    #[serde(default)]
    on_change: bool,
    total_items: Option<usize>,
    total_pages: Option<usize>,
    #[serde(default)]
    has_more: bool,
    page_size: Option<usize>,
    #[serde(default)]
    page_size_options: Vec<usize>,
    #[serde(default)]
    variant: Astryx<PaginationVariant>,
    page_label: Option<String>,
    has_first_last: Option<bool>,
    step: Option<usize>,
    sibling_count: Option<usize>,
    #[serde(default)]
    size: Astryx<PaginationSize>,
    #[serde(default)]
    is_disabled: bool,
    label: Option<String>,
}

fn pagination(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: PaginationProps = parse(props)?;
    Ok(Pagination::new(id, p.page)
        .when(p.on_change, |this| this.on_change(|_, _, _| {}))
        .when_some(p.total_items, Pagination::total_items)
        .when_some(p.total_pages, Pagination::total_pages)
        .has_more(p.has_more)
        .when_some(p.page_size, Pagination::page_size)
        .page_size_options(p.page_size_options)
        .variant(p.variant.0)
        .when_some(p.page_label, Pagination::page_label)
        .when_some(p.has_first_last, Pagination::has_first_last)
        .when_some(p.step, Pagination::step)
        .when_some(p.sibling_count, Pagination::sibling_count)
        .size(p.size.0)
        .disabled(p.is_disabled)
        .when_some(p.label, Pagination::label)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TextAreaProps {
    label: String,
    value: String,
    rows: Option<usize>,
    max_length: Option<usize>,
    placeholder: Option<String>,
    description: Option<String>,
    label_tooltip: Option<String>,
    #[serde(default)]
    size: Astryx<ElementSize>,
    status: Option<StatusProps>,
    width: Option<f32>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    is_read_only: bool,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    #[serde(default)]
    is_label_hidden: bool,
    enter_key_hint: Option<Astryx<EnterKeyHint>>,
    auto_capitalize: Option<Astryx<AutoCapitalize>>,
    has_auto_correct: Option<bool>,
    #[serde(default)]
    has_auto_focus: bool,
    start_icon: Option<String>,
    #[serde(default)]
    is_loading: bool,
    status_variant: Option<Astryx<FieldStatusVariant>>,
    disabled_message: Option<String>,
}

fn text_area(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TextAreaProps = parse(props)?;
    Ok(TextArea::new(id, p.label)
        .when_some(p.label_tooltip, TextArea::label_tooltip)
        .value(p.value)
        .size(p.size.0)
        .disabled(p.is_disabled)
        .read_only(p.is_read_only)
        .optional(p.is_optional)
        .required(p.is_required)
        .label_hidden(p.is_label_hidden)
        .autofocus(p.has_auto_focus)
        .when_some(p.enter_key_hint, |area, hint| area.enter_key_hint(hint.0))
        .when_some(p.auto_capitalize, |area, capitalize| {
            area.auto_capitalize(capitalize.0)
        })
        .when_some(p.has_auto_correct, TextArea::auto_correct)
        .when_some(p.rows, TextArea::rows)
        .when_some(p.max_length, TextArea::max_length)
        .when_some(p.placeholder, TextArea::placeholder)
        .when_some(p.description, TextArea::description)
        .when_some(p.width, |area, width| area.width(px(width)))
        .when_some(p.status, |area, status| area.status(status.status()))
        .when_some(p.start_icon, |area, name| area.start_icon_named(&name))
        .loading(p.is_loading)
        .when_some(p.status_variant, |area, v| area.status_variant(v.0))
        .when_some(p.disabled_message, TextArea::disabled_message)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct CheckboxListProps {
    label: String,
    value: Option<Vec<String>>,
    #[serde(default)]
    on_change: bool,
    description: Option<String>,
    #[serde(default)]
    is_label_hidden: bool,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    #[serde(default)]
    density: Astryx<ListDensity>,
    #[serde(default)]
    has_dividers: bool,
    #[serde(default)]
    is_disabled: bool,
    disabled_message: Option<String>,
    #[serde(default)]
    is_read_only: bool,
    status: Option<StatusProps>,
    width: Option<f32>,
}

/// A `CheckboxListItem`'s `isChecked`: a state or `"indeterminate"`.
#[derive(Deserialize)]
#[serde(untagged)]
enum CheckedProp {
    State(bool),
    Mixed(String),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct CheckboxListItemProps {
    label: String,
    value: Option<String>,
    description: Option<String>,
    end_content: Option<ElementProp>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    is_loading: bool,
    is_checked: Option<CheckedProp>,
    #[serde(default)]
    on_check: bool,
    align: Option<Astryx<ItemAlign>>,
}

fn checkbox_list(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: CheckboxListProps = parse(props)?;
    let mut list = CheckboxList::new(id.clone(), p.label)
        .when_some(p.value, CheckboxList::value)
        .when(p.on_change, |list| list.on_change(|_, _, _| {}))
        .when_some(p.description, CheckboxList::description)
        .label_hidden(p.is_label_hidden)
        .optional(p.is_optional)
        .required(p.is_required)
        .density(p.density.0)
        .dividers(p.has_dividers)
        .disabled(p.is_disabled)
        .when_some(p.disabled_message, CheckboxList::disabled_message)
        .read_only(p.is_read_only)
        .when_some(p.status, |list, status| list.status(status.status()))
        .when_some(p.width, |list, width| list.width(px(width)));
    for (n, child) in children.components()?.into_iter().enumerate() {
        if child.component != "CheckboxListItem" {
            return Err(format!(
                "a child must be a CheckboxListItem, got {}",
                child.component
            ));
        }
        if child.children.is_some() {
            return Err("CheckboxListItem does not take children".into());
        }
        let item: CheckboxListItemProps =
            parse(child.props).map_err(|e| format!("CheckboxListItem: {e}"))?;
        let value = item.value.unwrap_or_else(|| format!("item-{n}"));
        let end = item
            .end_content
            .map(|el| el.build(&id, &format!("{value}-end")))
            .transpose()?;
        let (checked, mixed) = match item.is_checked {
            None => (false, false),
            Some(CheckedProp::State(checked)) => (checked, false),
            Some(CheckedProp::Mixed(word)) if word == "indeterminate" => (false, true),
            Some(CheckedProp::Mixed(word)) => {
                return Err(format!("CheckboxListItem: isChecked {word:?}"));
            }
        };
        let mut row = CheckboxListItem::new(value, item.label)
            .disabled(item.is_disabled)
            .loading(item.is_loading)
            .checked(checked)
            .indeterminate(mixed);
        if item.on_check {
            row = row.on_check(|_, _, _| {});
        }
        if let Some(description) = item.description {
            row = row.description(description);
        }
        if let Some(end) = end {
            row = row.end_content(end);
        }
        if let Some(align) = item.align {
            row = row.align(align.0);
        }
        list = list.item(row);
    }
    Ok(list.into_any_element())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct RadioListProps {
    label: String,
    value: String,
    description: Option<String>,
    label_tooltip: Option<String>,
    orientation: Option<Astryx<Axis>>,
    #[serde(default)]
    size: Astryx<ControlSize>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    is_label_hidden: bool,
    disabled_message: Option<String>,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    status: Option<StatusProps>,
    width: Option<f32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct RadioListItemProps {
    value: String,
    label: String,
    description: Option<String>,
    #[serde(default)]
    is_disabled: bool,
    start_content: Option<ElementProp>,
    end_content: Option<ElementProp>,
    align: Option<Astryx<ItemAlign>>,
}

fn radio_list(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: RadioListProps = parse(props)?;
    let mut list = RadioList::new(id.clone(), p.label)
        .when_some(p.label_tooltip, RadioList::label_tooltip)
        .value(p.value)
        .orientation(p.orientation.map_or(Axis::Vertical, |o| o.0))
        .size(p.size.0)
        .disabled(p.is_disabled)
        .label_hidden(p.is_label_hidden)
        .when_some(p.description, RadioList::description)
        .when_some(p.disabled_message, RadioList::disabled_message)
        .optional(p.is_optional)
        .required(p.is_required)
        .when_some(p.status, |list, status| list.status(status.status()))
        .when_some(p.width, |list, width| list.width(px(width)));
    for child in children.components()? {
        if child.component != "RadioListItem" {
            return Err(format!(
                "a child must be a RadioListItem, got {}",
                child.component
            ));
        }
        if child.children.is_some() {
            return Err("RadioListItem does not take children".into());
        }
        let item: RadioListItemProps =
            parse(child.props).map_err(|e| format!("RadioListItem: {e}"))?;
        let start = item
            .start_content
            .map(|el| el.build(&id, &format!("{}-start", item.value)))
            .transpose()?;
        let end = item
            .end_content
            .map(|el| el.build(&id, &format!("{}-end", item.value)))
            .transpose()?;
        let mut row = RadioListItem::new(item.value, item.label).disabled(item.is_disabled);
        if let Some(start) = start {
            row = row.start_content(start);
        }
        if let Some(end) = end {
            row = row.end_content(end);
        }
        if let Some(align) = item.align {
            row = row.align(align.0);
        }
        if let Some(description) = item.description {
            row = row.description(description);
        }
        list = list.item(row);
    }
    Ok(list.into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct SegmentedControlProps {
    label: String,
    value: String,
    size: Option<Astryx<ElementSize>>,
    #[serde(default)]
    layout: Astryx<SegmentedControlLayout>,
    #[serde(default)]
    is_disabled: bool,
    disabled_message: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct SegmentedControlItemProps {
    value: String,
    label: String,
    icon: Option<String>,
    #[serde(default)]
    is_label_hidden: bool,
    #[serde(default)]
    is_disabled: bool,
}

fn segmented_control(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: SegmentedControlProps = parse(props)?;
    let mut control = SegmentedControl::new(id, p.label)
        .value(p.value)
        .when_some(p.size, |control, size| control.size(size.0))
        .layout(p.layout.0)
        .disabled(p.is_disabled)
        .when_some(p.disabled_message, SegmentedControl::disabled_message);
    for child in children.components()? {
        if child.component != "SegmentedControlItem" {
            return Err(format!(
                "a child must be a SegmentedControlItem, got {}",
                child.component
            ));
        }
        if child.children.is_some() {
            return Err("SegmentedControlItem does not take children".into());
        }
        let item: SegmentedControlItemProps =
            parse(child.props).map_err(|e| format!("SegmentedControlItem: {e}"))?;
        let mut segment = SegmentedControlItem::new(item.value, item.label)
            .label_hidden(item.is_label_hidden)
            .disabled(item.is_disabled);
        if let Some(icon) = item.icon {
            segment = segment.icon(icon);
        }
        control = control.item(segment);
    }
    Ok(control.into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TabListProps {
    value: String,
    size: Option<Astryx<ElementSize>>,
    #[serde(default)]
    layout: Astryx<TabListLayout>,
    #[serde(default)]
    has_divider: bool,
    #[serde(default)]
    overflow: Astryx<TabListOverflow>,
    edge: Option<Astryx<TabListEdge>>,
    /// Astryx's deprecated spelling of `edge: "bleed"`; `edge` wins.
    #[serde(default)]
    is_full_bleed: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TabProps {
    value: String,
    label: String,
    /// Astryx's Tab has no `isDisabled`: it reads `aria-disabled` from the
    /// props it passes on.
    #[serde(default, rename = "aria-disabled")]
    aria_disabled: bool,
    #[serde(default)]
    is_label_hidden: bool,
    icon: Option<ElementProp>,
    selected_icon: Option<ElementProp>,
    end_content: Option<ElementProp>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TabMenuProps {
    label: String,
    options: Vec<TabMenuOptionProps>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TabMenuOptionProps {
    value: String,
    label: String,
    icon: Option<IconProp>,
}

fn tab_list(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    typed_tab_list(props, children, id).map(IntoElement::into_any_element)
}

fn typed_tab_list(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<TabList, String> {
    let p: TabListProps = parse(props)?;
    let mut list = TabList::new(id.clone())
        .value(p.value)
        .when_some(p.size, |list, size| list.size(size.0))
        .layout(p.layout.0)
        .divider(p.has_divider)
        .overflow(p.overflow.0)
        .edge(match p.edge {
            Some(edge) => edge.0,
            None if p.is_full_bleed => TabListEdge::Bleed,
            None => TabListEdge::Padded,
        });
    for (n, child) in children.components()?.into_iter().enumerate() {
        if child.children.is_some() {
            return Err(format!("{} does not take children", child.component));
        }
        match child.component {
            "Tab" => {
                let tab: TabProps = parse(child.props).map_err(|e| format!("Tab: {e}"))?;
                let mut entry = Tab::new(tab.value, tab.label)
                    .disabled(tab.aria_disabled)
                    .label_hidden(tab.is_label_hidden);
                if let Some(el) = tab.icon {
                    entry = entry.icon(el.build(&id, &format!("tab-{n}-icon"))?);
                }
                if let Some(el) = tab.selected_icon {
                    entry = entry.selected_icon(el.build(&id, &format!("tab-{n}-selected-icon"))?);
                }
                if let Some(el) = tab.end_content {
                    entry = entry.end_content(el.build(&id, &format!("tab-{n}-end"))?);
                }
                list = list.tab(entry);
            }
            "TabMenu" => {
                let menu: TabMenuProps = parse(child.props).map_err(|e| format!("TabMenu: {e}"))?;
                let mut options = Vec::new();
                for (k, option) in menu.options.into_iter().enumerate() {
                    let entry = TabMenuOption::new(option.value, option.label);
                    options.push(match option.icon {
                        Some(IconProp::Name(name)) => entry.icon_named(&name),
                        Some(IconProp::Element(el)) => {
                            entry.icon(el.build(&id, &format!("menu-{n}-icon-{k}"))?)
                        }
                        None => entry,
                    });
                }
                list = list.menu(TabMenu::new(menu.label).options(options));
            }
            other => return Err(format!("a child must be a Tab or a TabMenu, got {other}")),
        }
    }
    Ok(list)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ListProps {
    #[serde(default)]
    density: Astryx<ListDensity>,
    #[serde(default)]
    has_dividers: bool,
    edge: Option<Astryx<ListEdge>>,
    /// Astryx's deprecated spelling of `edge: "outset"`; `edge` wins.
    edge_compensation: Option<ListEdgeCompensation>,
    header: Option<ElementProp>,
    #[serde(default)]
    list_style: Astryx<ListStyle>,
    start: Option<i64>,
    reorderable: Option<ReorderableProp>,
    style: Option<WidthStyle>,
}

/// Astryx's `createReorderable` object, written as the keys of the rows it
/// keeps in place (`isReorderable`); it reports nothing.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ReorderableProp {
    #[serde(default)]
    fixed_keys: Vec<String>,
}

impl ReorderableProp {
    fn build(self) -> Reorderable {
        let fixed = self.fixed_keys;
        Reorderable::new(|_, _, _| {}).is_reorderable(move |key| !fixed.iter().any(|f| f == key))
    }
}

/// A component that fills its parent (a List, a Banner), which a case
/// shrinks to fit; `style` gives it a width, as a page would.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WidthStyle {
    width: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ListItemProps {
    label: String,
    description: Option<String>,
    start_content: Option<ElementProp>,
    end_content: Option<ElementProp>,
    href: Option<String>,
    #[serde(default)]
    align: Astryx<ItemAlign>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    is_selected: bool,
    item_key: Option<String>,
}

fn list(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ListProps = parse(props)?;
    let header = p.header.map(|e| e.build(&id, "header")).transpose()?;
    let mut list = List::new(id.clone())
        .density(p.density.0)
        .dividers(p.has_dividers)
        .edge(match (p.edge, p.edge_compensation) {
            (Some(edge), _) => edge.0,
            (None, Some(ListEdgeCompensation::Inline)) => ListEdge::Outset,
            (None, None) => ListEdge::Padded,
        })
        .list_style(p.list_style.0)
        .when_some(p.start, List::start)
        .when_some(header, List::header)
        .when_some(p.reorderable, |list, reorderable| {
            list.reorderable(reorderable.build())
        })
        .when_some(p.style, |list, style| list.w(px(style.width)));
    for (i, child) in children.components()?.into_iter().enumerate() {
        if child.component != "ListItem" {
            return Err(format!(
                "a child must be a ListItem, got {}",
                child.component
            ));
        }
        if child.children.is_some() {
            return Err("ListItem does not take children".into());
        }
        let item: ListItemProps = parse(child.props).map_err(|e| format!("ListItem: {e}"))?;
        let row_id = ElementId::Name(format!("{id}-{i}").into());
        let start = item
            .start_content
            .map(|e| e.build(&row_id, "start"))
            .transpose()?;
        let end = item
            .end_content
            .map(|e| e.build(&row_id, "end"))
            .transpose()?;
        list = list.item(
            ListItem::new(row_id, item.label)
                .align(item.align.0)
                .disabled(item.is_disabled)
                .selected(item.is_selected)
                .when_some(item.description, ListItem::description)
                .when_some(item.href, ListItem::href)
                .when_some(item.item_key, ListItem::item_key)
                .when_some(start, ListItem::start_content)
                .when_some(end, ListItem::end_content),
        );
    }
    Ok(list.into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TransferListProps {
    label: String,
    #[serde(default)]
    is_label_hidden: bool,
    description: Option<String>,
    options: Vec<TransferListOptionProps>,
    value: Vec<String>,
    selected_label: Option<String>,
    available_label: Option<String>,
    #[serde(default)]
    has_search: bool,
    #[serde(default)]
    is_disabled: bool,
    search_label: Option<String>,
    search_placeholder: Option<String>,
    reorderable: Option<ReorderableProp>,
    #[serde(default)]
    has_select_all: bool,
    #[serde(default)]
    has_clear: bool,
    /// Astryx's `renderOption`, written as the element it returns, with
    /// `{label}` for the option's label (the web harness does the same).
    render_option: Option<Value>,
    selected_empty_text: Option<String>,
    available_empty_text: Option<String>,
    empty_search_text: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TransferListOptionProps {
    value: String,
    label: String,
    description: Option<String>,
    group: Option<String>,
    #[serde(default)]
    is_transfer_disabled: bool,
    disabled_message: Option<String>,
}

impl TransferListOptionProps {
    fn option(self) -> TransferListOption {
        let mut option = TransferListOption::new(self.value, self.label)
            .transfer_disabled(self.is_transfer_disabled);
        if let Some(description) = self.description {
            option = option.description(description);
        }
        if let Some(group) = self.group {
            option = option.group(group);
        }
        if let Some(message) = self.disabled_message {
            option = option.disabled_message(message);
        }
        option
    }
}

fn transfer_list(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TransferListProps = parse(props)?;
    let render = render_option(p.render_option, &id, TransferListOption::label)?;
    Ok(TransferList::new(id, p.label)
        .label_hidden(p.is_label_hidden)
        .options(p.options.into_iter().map(TransferListOptionProps::option))
        .value(p.value)
        .has_search(p.has_search)
        .disabled(p.is_disabled)
        .has_select_all(p.has_select_all)
        .has_clear(p.has_clear)
        .when_some(p.description, TransferList::description)
        .when_some(p.selected_label, TransferList::selected_label)
        .when_some(p.available_label, TransferList::available_label)
        .when_some(p.search_label, TransferList::search_label)
        .when_some(p.search_placeholder, TransferList::search_placeholder)
        .when_some(p.selected_empty_text, TransferList::selected_empty_text)
        .when_some(p.available_empty_text, TransferList::available_empty_text)
        .when_some(p.empty_search_text, TransferList::empty_search_text)
        .when_some(p.reorderable, |list, reorderable| {
            list.reorderable(reorderable.build())
        })
        .when_some(render, TransferList::render_option)
        .into_any_element())
}

/// Astryx's `renderOption`, written as the element it returns, with
/// `{label}` for the option's `label` (the web harness does the same).
fn render_option<O: 'static>(
    template: Option<Value>,
    id: &ElementId,
    label: fn(&O) -> &gpui::SharedString,
) -> Result<Option<impl Fn(&O, &mut Window, &mut App) -> AnyElement + use<O>>, String> {
    let Some(template) = template else {
        return Ok(None);
    };
    let id = id.clone();
    let render = move |label: &str| -> Result<AnyElement, String> {
        let written = template.to_string().replace("{label}", label);
        serde_json::from_str::<ElementProp>(&written)
            .map_err(|e| format!("renderOption: {e}"))?
            .build(&id, label)
    };
    render("label")?;
    Ok(Some(move |option: &O, _: &mut Window, _: &mut App| {
        render(label(option)).expect("the renderer built when the case was read")
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TransferListSelectorProps {
    label: String,
    #[serde(default)]
    is_label_hidden: bool,
    description: Option<String>,
    label_tooltip: Option<String>,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    is_loading: bool,
    status: Option<StatusProps>,
    status_variant: Option<Astryx<FieldStatusVariant>>,
    #[serde(default)]
    size: Astryx<ElementSize>,
    width: Option<f32>,
    #[serde(default)]
    placement: Astryx<PopoverPlacement>,
    trigger_label: Option<String>,
    options: Vec<TransferListOptionProps>,
    value: Vec<String>,
    #[serde(default)]
    commit_behavior: Astryx<TransferListCommitBehavior>,
    apply_label: Option<String>,
    cancel_label: Option<String>,
    selected_label: Option<String>,
    available_label: Option<String>,
    #[serde(default)]
    has_search: bool,
    search_label: Option<String>,
    search_placeholder: Option<String>,
    reorderable: Option<ReorderableProp>,
    #[serde(default)]
    has_select_all: bool,
    #[serde(default)]
    has_clear: bool,
    render_option: Option<Value>,
    selected_empty_text: Option<String>,
    available_empty_text: Option<String>,
    empty_search_text: Option<String>,
    /// Astryx's `ref` to the trigger, written as what a case asks of it.
    r#ref: Option<SelectorHandleRef>,
}

fn transfer_list_selector(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TransferListSelectorProps = parse(props)?;
    let render = render_option(p.render_option, &id, TransferListOption::label)?;
    Ok(TransferListSelector::new(id, p.label)
        .label_hidden(p.is_label_hidden)
        .when_some(p.description, TransferListSelector::description)
        .when_some(p.label_tooltip, TransferListSelector::label_tooltip)
        .optional(p.is_optional)
        .required(p.is_required)
        .disabled(p.is_disabled)
        .loading(p.is_loading)
        .when_some(p.status, |sel, status| sel.status(status.status()))
        .when_some(p.status_variant, |sel, v| sel.status_variant(v.0))
        .size(p.size.0)
        .when_some(p.width, |sel, w| sel.width(px(w)))
        .placement(p.placement.0)
        .when_some(p.trigger_label, TransferListSelector::trigger_label)
        .options(p.options.into_iter().map(TransferListOptionProps::option))
        .value(p.value)
        .commit_behavior(p.commit_behavior.0)
        .when_some(p.apply_label, TransferListSelector::apply_label)
        .when_some(p.cancel_label, TransferListSelector::cancel_label)
        .when_some(p.selected_label, TransferListSelector::selected_label)
        .when_some(p.available_label, TransferListSelector::available_label)
        .has_search(p.has_search)
        .when_some(p.search_label, TransferListSelector::search_label)
        .when_some(
            p.search_placeholder,
            TransferListSelector::search_placeholder,
        )
        .when_some(p.reorderable, |sel, reorderable| {
            sel.reorderable(reorderable.build())
        })
        .has_select_all(p.has_select_all)
        .has_clear(p.has_clear)
        .when_some(render, TransferListSelector::render_option)
        .when_some(
            p.selected_empty_text,
            TransferListSelector::selected_empty_text,
        )
        .when_some(
            p.available_empty_text,
            TransferListSelector::available_empty_text,
        )
        .when_some(p.empty_search_text, TransferListSelector::empty_search_text)
        .default_open(matches!(p.r#ref, Some(SelectorHandleRef::Open)))
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TreeListProps {
    items: Vec<TreeListItemProps>,
    #[serde(default)]
    density: Astryx<TreeListDensity>,
    #[serde(default)]
    variant: Astryx<TreeListVariant>,
    header: Option<ElementProp>,
    style: Option<WidthStyle>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TreeListItemProps {
    id: String,
    label: String,
    description: Option<String>,
    start_content: Option<ElementProp>,
    end_content: Option<ElementProp>,
    #[serde(default)]
    children: Vec<TreeListItemProps>,
    #[serde(default)]
    on_click: bool,
    href: Option<String>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    is_selected: bool,
    #[serde(default)]
    is_expanded: bool,
}

impl TreeListItemProps {
    fn build(self, tree: &ElementId) -> Result<TreeListItem, String> {
        let row = ElementId::Name(format!("{tree}-{}", self.id).into());
        let start = self
            .start_content
            .map(|e| e.build(&row, "start"))
            .transpose()?;
        let end = self.end_content.map(|e| e.build(&row, "end")).transpose()?;
        let children = self
            .children
            .into_iter()
            .map(|child| child.build(tree))
            .collect::<Result<Vec<_>, _>>()?;
        let mut item = TreeListItem::new(self.id, self.label)
            .disabled(self.is_disabled)
            .selected(self.is_selected)
            .expanded(self.is_expanded)
            .items(children);
        if self.on_click {
            item = item.on_click(|_, _, _| {});
        }
        if let Some(description) = self.description {
            item = item.description(description);
        }
        if let Some(href) = self.href {
            item = item.href(href);
        }
        if let Some(start) = start {
            item = item.start_content(start);
        }
        if let Some(end) = end {
            item = item.end_content(end);
        }
        Ok(item)
    }
}

fn tree_list(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TreeListProps = parse(props)?;
    let header = p.header.map(|e| e.build(&id, "header")).transpose()?;
    let items = p
        .items
        .into_iter()
        .map(|item| item.build(&id))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(TreeList::new(id)
        .density(p.density.0)
        .variant(p.variant.0)
        .items(items)
        .when_some(header, TreeList::header)
        .when_some(p.style, |tree, style| tree.w(px(style.width)))
        .into_any_element())
}

/// Astryx's `collapsible`: on or off, or a `CollapsibleConfig`.
#[derive(Deserialize)]
#[serde(untagged)]
enum BannerCollapsible {
    Enabled(bool),
    Config(CollapsibleConfig),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct CollapsibleConfig {
    default_is_open: Option<bool>,
    is_open: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct BannerProps {
    status: Astryx<BannerStatus>,
    title: String,
    description: Option<String>,
    icon: Option<ElementProp>,
    #[serde(default)]
    is_dismissable: bool,
    dismiss_label: Option<String>,
    end_content: Option<ElementProp>,
    #[serde(default)]
    container: Astryx<BannerContainer>,
    #[serde(default)]
    elevation: Astryx<Elevation>,
    collapsible: Option<BannerCollapsible>,
    style: Option<WidthStyle>,
}

fn banner(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: BannerProps = parse(props)?;
    let (collapsible, open, default_open) = match p.collapsible {
        None | Some(BannerCollapsible::Enabled(true)) => (true, None, false),
        Some(BannerCollapsible::Enabled(false)) => (false, None, false),
        Some(BannerCollapsible::Config(config)) => (
            true,
            config.is_open,
            config.default_is_open.unwrap_or(false),
        ),
    };
    let icon = p.icon.map(|e| e.build(&id, "icon")).transpose()?;
    let end_id = ElementId::Name(format!("{id}-end").into());
    let end_button = match &p.end_content {
        Some(e) if e.component == "Button" && e.children.is_none() => {
            Some(typed_button(&e.props, end_id)?)
        }
        _ => None,
    };
    let end_content = match (&end_button, p.end_content) {
        (None, Some(e)) => Some(e.build(&id, "end")?),
        _ => None,
    };
    Ok(Banner::new(id.clone(), p.status.0, p.title)
        .dismissable(p.is_dismissable)
        .container(p.container.0)
        .elevation(p.elevation.0)
        .collapsible(collapsible)
        .default_open(default_open)
        .when_some(open, Banner::open)
        .when_some(p.description, Banner::description)
        .when_some(p.dismiss_label, Banner::dismiss_label)
        .when_some(icon, Banner::icon)
        .when_some(end_button, Banner::end_content)
        .when_some(end_content, Banner::end_content)
        .when_some(p.style, |b, style| b.w(px(style.width)))
        .children(children.elements(&id)?)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ToastProps {
    body: String,
    #[serde(default, rename = "type")]
    kind: Astryx<ToastType>,
    is_auto_hide: Option<bool>,
    /// Milliseconds.
    auto_hide_duration: Option<u64>,
    end_content: Option<ElementProp>,
    #[serde(default)]
    on_dismiss: bool,
}

fn toast(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ToastProps = parse(props)?;
    let end = p.end_content.map(|el| el.build(&id, "end")).transpose()?;
    Ok(Toast::new(id, p.body)
        .kind(p.kind.0)
        .when_some(p.is_auto_hide, Toast::auto_hide)
        .when_some(p.auto_hide_duration, |toast, ms| {
            toast.auto_hide_duration(std::time::Duration::from_millis(ms))
        })
        .when_some(end, Toast::end_content)
        .when(p.on_dismiss, |toast| toast.on_dismiss(|_, _, _| {}))
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct PopoverProps {
    content: Value,
    #[serde(default)]
    placement: Astryx<PopoverPlacement>,
    #[serde(default)]
    alignment: Astryx<PopoverAlignment>,
    is_open: Option<bool>,
    width: Option<f32>,
    has_close_button: Option<bool>,
    close_button_label: Option<String>,
    padding: Option<Step>,
}

fn popover(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: PopoverProps = parse(props)?;
    let mut trigger = children.elements(&id)?;
    let trigger = match (trigger.pop(), trigger.is_empty()) {
        (Some(trigger), true) => trigger,
        _ => return Err("children must be one trigger component".into()),
    };
    let content_id = ElementId::Name(format!("{id}-content").into());
    let mut content = Children {
        value: Some(&p.content),
        used: false,
    }
    .elements(&content_id)
    .map_err(|e| format!("content: {e}"))?;
    let content = match (content.pop(), content.is_empty()) {
        (Some(content), true) => content,
        _ => return Err("content must be one component".into()),
    };
    Ok(Popover::new(id, trigger)
        .content(content)
        .placement(p.placement.0)
        .alignment(p.alignment.0)
        .when_some(p.is_open, Popover::open)
        .when_some(p.width, |popover, width| popover.width(px(width)))
        .when_some(p.has_close_button, Popover::has_close_button)
        .when_some(p.close_button_label, Popover::close_button_label)
        .when_some(p.padding.map(|s| s.0), Popover::padding)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct DialogProps {
    is_open: Option<bool>,
    /// Astryx requires a handler; the harness passes a no-op for `true`.
    on_open_change: Option<bool>,
    width: Option<f32>,
    max_height: Option<f32>,
    #[serde(default)]
    variant: Astryx<DialogVariant>,
    #[serde(default)]
    purpose: Astryx<DialogPurpose>,
    padding: Option<Step>,
    position: Option<DialogPositionProp>,
    #[serde(default)]
    is_inline: bool,
}

/// Astryx's `DialogPosition`, in pixels.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DialogPositionProp {
    top: Option<f32>,
    bottom: Option<f32>,
    start: Option<f32>,
    end: Option<f32>,
}

fn dialog(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: DialogProps = parse(props)?;
    Ok(Dialog::new(id.clone())
        .open(p.is_open.unwrap_or(false))
        .when(p.on_open_change == Some(true), |dialog| {
            dialog.on_open_change(|_, _, _| {})
        })
        .variant(p.variant.0)
        .purpose(p.purpose.0)
        .when_some(p.width, |dialog, width| dialog.width(px(width)))
        .when_some(p.max_height, |dialog, height| dialog.max_height(px(height)))
        .when_some(p.padding.map(|s| s.0), Dialog::padding)
        .when_some(p.position, |dialog, p| {
            dialog.position(DialogPosition {
                top: p.top.map(px),
                bottom: p.bottom.map(px),
                start: p.start.map(px),
                end: p.end.map(px),
            })
        })
        .inline(p.is_inline)
        .children(children.elements(&id)?)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct LightboxProps {
    is_open: bool,
    /// Astryx requires a handler; the harness passes a no-op for `true`.
    #[expect(dead_code, reason = "nothing it changes shows")]
    on_open_change: bool,
    media: LightboxMediaProps,
    index: Option<usize>,
    default_index: Option<usize>,
    #[serde(default)]
    has_zoom: bool,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum LightboxMediaProps {
    One(LightboxMediaProp),
    Several(Vec<LightboxMediaProp>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LightboxMediaProp {
    /// An SVG in a `data:` URL, which needs no server on either side.
    src: String,
    alt: String,
    caption: Option<String>,
}

impl LightboxMediaProp {
    fn build(self) -> Result<LightboxMedia, String> {
        let media = LightboxMedia::new(svg_image(&self.src)?, self.alt);
        Ok(match self.caption {
            Some(caption) => media.caption(caption),
            None => media,
        })
    }
}

/// The SVG in a `data:` URL.
fn svg_image(url: &str) -> Result<std::sync::Arc<gpui::Image>, String> {
    let svg = url
        .strip_prefix("data:image/svg+xml,")
        .ok_or("image: expected a data:image/svg+xml, URL")?;
    Ok(std::sync::Arc::new(gpui::Image::from_bytes(
        gpui::ImageFormat::Svg,
        svg.as_bytes().to_vec(),
    )))
}

fn lightbox(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: LightboxProps = parse(props)?;
    let media = match p.media {
        LightboxMediaProps::One(item) => vec![item],
        LightboxMediaProps::Several(items) => items,
    };
    let media: Vec<_> = media
        .into_iter()
        .map(LightboxMediaProp::build)
        .collect::<Result<_, _>>()?;
    Ok(Lightbox::new(id)
        .open(p.is_open)
        .media(media)
        .when_some(p.index, Lightbox::index)
        .when_some(p.default_index, Lightbox::default_index)
        .has_zoom(p.has_zoom)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct CommandPaletteProps {
    is_open: bool,
    /// Astryx requires a handler; the harness passes a no-op for `true`.
    on_open_change: Option<bool>,
    search_source: SearchSourceProp,
    input: Option<ElementProp>,
    footer: Option<ElementProp>,
    /// What `renderItem` draws, by item id.
    render_item: Option<Map<String, Value>>,
    empty_search_text: Option<String>,
    empty_bootstrap_text: Option<String>,
    value: Option<String>,
    label: Option<String>,
    width: Option<f32>,
    max_height: Option<f32>,
    #[serde(default)]
    is_inline: bool,
}

/// Astryx's `SearchSource`, written as the items it finds, or as one that
/// never answers.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct SearchSourceProp {
    items: Vec<SearchItemProp>,
    #[serde(default)]
    is_pending: bool,
}

impl SearchSourceProp {
    fn build(self) -> SearchSource {
        if self.is_pending {
            return SearchSource::search(|_, _, cx| {
                gpui_asterism::AppContext::background_spawn(cx, std::future::pending())
            });
        }
        SearchSource::new(self.items.into_iter().map(SearchItemProp::build))
    }
}

impl SearchItemProp {
    fn build(self) -> SearchableItem {
        let found = SearchableItem::new(self.id, self.label).keywords(self.keywords);
        match self.group {
            Some(group) => found.group(group),
            None => found,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TypeaheadProps {
    label: String,
    search_source: SearchSourceProp,
    value: Option<SearchItemProp>,
    placeholder: Option<String>,
    description: Option<String>,
    label_tooltip: Option<String>,
    size: Option<Astryx<ElementSize>>,
    status: Option<StatusProps>,
    status_variant: Option<Astryx<FieldStatusVariant>>,
    width: Option<f32>,
    #[serde(default)]
    is_disabled: bool,
    disabled_message: Option<String>,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    #[serde(default)]
    is_label_hidden: bool,
    #[serde(default)]
    has_auto_focus: bool,
    start_icon: Option<String>,
    has_clear: Option<bool>,
    #[serde(default)]
    has_entries_on_focus: bool,
    max_menu_items: Option<usize>,
    min_query_length: Option<usize>,
    debounce_ms: Option<u64>,
    empty_search_text: Option<String>,
    /// What `renderItem` draws, by item id.
    render_item: Option<Map<String, Value>>,
}

fn typeahead(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TypeaheadProps = parse(props)?;
    let rows = p
        .render_item
        .map(|rows| search_rows(rows, &id))
        .transpose()?;
    let parent = id.clone();
    Ok(Typeahead::new(id, p.label, p.search_source.build())
        .value(p.value.map(SearchItemProp::build))
        .when_some(p.size, |field, size| field.size(size.0))
        .disabled(p.is_disabled)
        .optional(p.is_optional)
        .required(p.is_required)
        .label_hidden(p.is_label_hidden)
        .autofocus(p.has_auto_focus)
        .has_entries_on_focus(p.has_entries_on_focus)
        .when_some(p.placeholder, Typeahead::placeholder)
        .when_some(p.description, Typeahead::description)
        .when_some(p.label_tooltip, Typeahead::label_tooltip)
        .when_some(p.width, |field, width| field.width(px(width)))
        .when_some(p.status, |field, status| field.status(status.status()))
        .when_some(p.status_variant, |field, v| field.status_variant(v.0))
        .when_some(p.disabled_message, Typeahead::disabled_message)
        .when_some(p.start_icon, |field, name| field.start_icon_named(&name))
        .when_some(p.has_clear, Typeahead::has_clear)
        .when_some(p.max_menu_items, Typeahead::max_menu_items)
        .when_some(p.min_query_length, Typeahead::min_query_length)
        .when_some(p.debounce_ms, |field, ms| {
            field.debounce(std::time::Duration::from_millis(ms))
        })
        .when_some(p.empty_search_text, Typeahead::empty_search_text)
        .when_some(rows, |field, rows| {
            field.render_item(move |item, _, _| search_row(&rows, item, &parent))
        })
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TypeaheadItemProps {
    item: SearchItemProp,
    icon: Option<ElementProp>,
    description: Option<String>,
    #[serde(default)]
    is_disabled: bool,
}

fn typeahead_item(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TypeaheadItemProps = parse(props)?;
    let icon = p.icon.map(|icon| icon.build(&id, "icon")).transpose()?;
    Ok(TypeaheadItem::new(&p.item.build())
        .disabled(p.is_disabled)
        .when_some(p.description, TypeaheadItem::description)
        .when_some(icon, TypeaheadItem::icon)
        .into_any_element())
}

/// A FileInput's `value`: its file's name, or a list of them.
#[derive(Deserialize)]
#[serde(untagged)]
enum FilesProp {
    One(String),
    Several(Vec<String>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct FileInputProps {
    label: String,
    value: Option<FilesProp>,
    mode: Option<Astryx<FileInputMode>>,
    #[serde(default)]
    is_multiple: bool,
    placeholder: Option<String>,
    description: Option<String>,
    label_tooltip: Option<String>,
    status: Option<StatusProps>,
    status_variant: Option<Astryx<FieldStatusVariant>>,
    width: Option<f32>,
    #[serde(default)]
    is_loading: bool,
    #[serde(default)]
    is_disabled: bool,
    disabled_message: Option<String>,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    #[serde(default)]
    is_label_hidden: bool,
}

fn file_input(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: FileInputProps = parse(props)?;
    let files = match p.value {
        None => Vec::new(),
        Some(FilesProp::One(name)) => vec![name],
        Some(FilesProp::Several(names)) => names,
    };
    Ok(FileInput::new(id, p.label)
        .value(files)
        .multiple(p.is_multiple)
        .loading(p.is_loading)
        .disabled(p.is_disabled)
        .optional(p.is_optional)
        .required(p.is_required)
        .label_hidden(p.is_label_hidden)
        .when_some(p.mode, |field, mode| field.mode(mode.0))
        .when_some(p.placeholder, FileInput::placeholder)
        .when_some(p.description, FileInput::description)
        .when_some(p.label_tooltip, FileInput::label_tooltip)
        .when_some(p.width, |field, width| field.width(px(width)))
        .when_some(p.status, |field, status| field.status(status.status()))
        .when_some(p.status_variant, |field, v| field.status_variant(v.0))
        .when_some(p.disabled_message, FileInput::disabled_message)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TokenizerProps {
    label: String,
    search_source: SearchSourceProp,
    value: Vec<SearchItemProp>,
    placeholder: Option<String>,
    description: Option<String>,
    label_tooltip: Option<String>,
    size: Option<Astryx<ElementSize>>,
    status: Option<StatusProps>,
    status_variant: Option<Astryx<FieldStatusVariant>>,
    width: Option<f32>,
    #[serde(default)]
    is_disabled: bool,
    disabled_message: Option<String>,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    #[serde(default)]
    is_label_hidden: bool,
    #[serde(default)]
    has_auto_focus: bool,
    start_icon: Option<String>,
    end_content: Option<ElementProp>,
    #[serde(default)]
    has_clear: bool,
    #[serde(default)]
    has_create: bool,
    #[serde(default)]
    has_entries_on_focus: bool,
    max_entries: Option<usize>,
    max_menu_items: Option<usize>,
    menu_width: Option<f32>,
    min_query_length: Option<usize>,
    debounce_ms: Option<u64>,
    empty_search_text: Option<String>,
    token_overflow_behavior: Option<Astryx<TokenizerOverflowBehavior>>,
    /// What `renderItem` draws, by item id.
    render_item: Option<Map<String, Value>>,
    /// What `renderToken` draws, by item id.
    render_token: Option<Map<String, Value>>,
}

fn tokenizer(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TokenizerProps = parse(props)?;
    let drawn = |rows: Option<Map<String, Value>>| {
        rows.map(|rows| search_rows(rows, &id))
            .transpose()
            .map(|rows| rows.map(|rows| (rows, id.clone())))
    };
    let (rows, tokens) = (drawn(p.render_item)?, drawn(p.render_token)?);
    let end = p.end_content.map(|end| end.build(&id, "end")).transpose()?;
    Ok(Tokenizer::new(id, p.label, p.search_source.build())
        .value(p.value.into_iter().map(SearchItemProp::build))
        .when_some(p.size, |field, size| field.size(size.0))
        .disabled(p.is_disabled)
        .optional(p.is_optional)
        .required(p.is_required)
        .label_hidden(p.is_label_hidden)
        .autofocus(p.has_auto_focus)
        .has_clear(p.has_clear)
        .has_create(p.has_create)
        .has_entries_on_focus(p.has_entries_on_focus)
        .when_some(p.placeholder, Tokenizer::placeholder)
        .when_some(p.description, Tokenizer::description)
        .when_some(p.label_tooltip, Tokenizer::label_tooltip)
        .when_some(p.width, |field, width| field.width(px(width)))
        .when_some(p.status, |field, status| field.status(status.status()))
        .when_some(p.status_variant, |field, v| field.status_variant(v.0))
        .when_some(p.disabled_message, Tokenizer::disabled_message)
        .when_some(p.start_icon, |field, name| field.start_icon_named(&name))
        .when_some(end, Tokenizer::end_content)
        .when_some(p.max_entries, Tokenizer::max_entries)
        .when_some(p.max_menu_items, Tokenizer::max_menu_items)
        .when_some(p.menu_width, |field, width| field.menu_width(px(width)))
        .when_some(p.min_query_length, Tokenizer::min_query_length)
        .when_some(p.debounce_ms, |field, ms| {
            field.debounce(std::time::Duration::from_millis(ms))
        })
        .when_some(p.empty_search_text, Tokenizer::empty_search_text)
        .when_some(p.token_overflow_behavior, |field, v| {
            field.token_overflow_behavior(v.0)
        })
        .when_some(rows, |field, (rows, id)| {
            field.render_item(move |item, _, _| search_row(&rows, item, &id))
        })
        .when_some(tokens, |field, (tokens, id)| {
            field.render_token(move |item, _, _, _| search_row(&tokens, item, &id))
        })
        .into_any_element())
}

/// What a `renderItem` draws for each item, by its id.
type SearchRows = std::collections::HashMap<String, ElementProp>;

fn search_rows(rows: Map<String, Value>, id: &ElementId) -> Result<SearchRows, String> {
    rows.into_iter()
        .map(|(item, row)| {
            let row = ElementProp::deserialize(row).map_err(|e| e.to_string())?;
            // Built once here to report a mistake in the case.
            row.build(id, &item)?;
            Ok((item, row))
        })
        .collect()
}

fn search_row(rows: &SearchRows, item: &SearchableItem, id: &ElementId) -> AnyElement {
    rows.get(item.id().as_ref())
        .and_then(|row| row.build(id, item.id()).ok())
        .unwrap_or_else(|| item.label().clone().into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct PowerSearchProps {
    config: PowerSearchConfigProp,
    filters: Vec<PowerSearchFilterProp>,
    label: Option<String>,
    is_label_hidden: Option<bool>,
    placeholder: Option<String>,
    #[serde(default)]
    has_auto_focus: bool,
    has_clear: Option<bool>,
    #[serde(default)]
    is_read_only: bool,
    #[serde(default)]
    is_disabled: bool,
    disabled_message: Option<String>,
    status: Option<StatusProps>,
    status_variant: Option<Astryx<FieldStatusVariant>>,
    start_icon: Option<String>,
    max_token_length: Option<usize>,
    max_operator_menu_items: Option<usize>,
    max_search_results: Option<usize>,
    menu_width: Option<f32>,
    popover_save_button_label: Option<String>,
    #[serde(rename = "timezoneID")]
    timezone_id: Option<String>,
    end_content: Option<ElementProp>,
    result_count: Option<ResultCountProp>,
    size: Option<Astryx<ElementSize>>,
    token_overflow_behavior: Option<Astryx<TokenizerOverflowBehavior>>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ResultCountProp {
    Count(usize),
    Text(String),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct PowerSearchConfigProp {
    /// Not shown anywhere.
    #[serde(rename = "name")]
    _name: String,
    fields: Vec<PowerSearchFieldProp>,
    content_search_field_key: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct PowerSearchFieldProp {
    key: String,
    label: String,
    operators: Vec<PowerSearchOperatorProp>,
    icon: Option<ElementProp>,
    default_operator: Option<String>,
    group: Option<String>,
    description: Option<String>,
    #[serde(default)]
    typeahead_aliases: Vec<String>,
    typeahead_min_query_length: Option<usize>,
    is_value_match_allowed: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct PowerSearchOperatorProp {
    key: String,
    label: Option<String>,
    i18n_key: Option<String>,
    value: PowerSearchInputProp,
    #[serde(default)]
    is_value_only_match_allowed: bool,
}

/// Astryx's `OperatorValue`.
#[derive(Deserialize)]
#[serde(
    tag = "type",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
enum PowerSearchInputProp {
    Empty,
    String {
        search_source: Option<SearchSourceProp>,
    },
    StringList {
        search_source: Option<SearchSourceProp>,
        is_arbitrary_string_allowed: Option<bool>,
    },
    Integer {
        min_value: Option<f64>,
        max_value: Option<f64>,
        units: Option<String>,
    },
    Float {
        min_value: Option<f64>,
        max_value: Option<f64>,
        units: Option<String>,
    },
    Time {
        min_value: Option<IsoTime>,
        max_value: Option<IsoTime>,
    },
    DateAbsolute {
        is_date_only: Option<bool>,
    },
    DateRelative {
        is_past_allowed: Option<bool>,
        is_future_allowed: Option<bool>,
    },
    DateRange,
    Enum {
        values: Vec<PowerSearchOptionProp>,
    },
    EnumList {
        values: Vec<PowerSearchOptionProp>,
    },
    EntityList {
        search_source: SearchSourceProp,
    },
    Nested,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PowerSearchOptionProp {
    value: String,
    label: String,
}

impl PowerSearchInputProp {
    fn build(self) -> PowerSearchInput {
        let numbers = |min, max, units: Option<String>| PowerSearchNumbers {
            min,
            max,
            units: units.map(Into::into),
        };
        let options = |values: Vec<PowerSearchOptionProp>| {
            values
                .into_iter()
                .map(|option| PowerSearchOption::new(option.value, option.label))
        };
        match self {
            Self::Empty => PowerSearchInput::Empty,
            Self::String { search_source } => PowerSearchInput::String {
                source: search_source.map(SearchSourceProp::build),
            },
            Self::StringList {
                search_source,
                is_arbitrary_string_allowed,
            } => PowerSearchInput::StringList {
                has_create: search_source.is_none() || is_arbitrary_string_allowed == Some(true),
                source: search_source.map(SearchSourceProp::build),
            },
            Self::Integer {
                min_value,
                max_value,
                units,
            } => PowerSearchInput::Integer(numbers(min_value, max_value, units)),
            Self::Float {
                min_value,
                max_value,
                units,
            } => PowerSearchInput::Float(numbers(min_value, max_value, units)),
            Self::Time {
                min_value,
                max_value,
            } => PowerSearchInput::Time {
                min: min_value.map(|time| time.0),
                max: max_value.map(|time| time.0),
            },
            Self::DateAbsolute {
                is_date_only: Some(false),
            } => PowerSearchInput::DateTime,
            Self::DateAbsolute { .. } => PowerSearchInput::Date,
            Self::DateRelative {
                is_past_allowed,
                is_future_allowed,
            } => PowerSearchInput::RelativeDate {
                has_past: is_past_allowed.unwrap_or(true),
                has_future: is_future_allowed.unwrap_or(true),
            },
            Self::DateRange => PowerSearchInput::DateRange,
            Self::Enum { values } => PowerSearchInput::one_of(options(values)),
            Self::EnumList { values } => PowerSearchInput::any_of(options(values)),
            Self::EntityList { search_source } => PowerSearchInput::entities(search_source.build()),
            Self::Nested => PowerSearchInput::Nested,
        }
    }
}

impl PowerSearchFieldProp {
    fn build(self, id: &ElementId) -> Result<PowerSearchField, String> {
        let operators = self
            .operators
            .into_iter()
            .map(|operator| {
                let input = operator.value.build();
                let built = match (operator.label, operator.i18n_key) {
                    (Some(label), None) => PowerSearchOperator::new(operator.key, label, input),
                    (None, Some(message)) => {
                        PowerSearchOperator::translated(operator.key, message, input)
                    }
                    _ => return Err(format!("{}: one of label and i18nKey", operator.key)),
                };
                Ok(built.value_only_match(operator.is_value_only_match_allowed))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let icon_id = ElementId::Name(format!("{id}-{}", self.key).into());
        let mut field = PowerSearchField::new(self.key, self.label, operators)
            .aliases(self.typeahead_aliases)
            .value_match(self.is_value_match_allowed.unwrap_or(true));
        if let Some(icon) = self.icon {
            // Built once here to report a mistake in the case.
            icon.build(&icon_id, "icon")?;
            field = field.icon(move || {
                let drawn = icon.build(&icon_id, "icon");
                drawn.unwrap_or_else(|_| gpui_asterism::Empty.into_any_element())
            });
        }
        if let Some(operator) = self.default_operator {
            field = field.default_operator(operator);
        }
        if let Some(group) = self.group {
            field = field.group(group);
        }
        if let Some(description) = self.description {
            field = field.description(description);
        }
        if let Some(length) = self.typeahead_min_query_length {
            field = field.min_query_length(length);
        }
        Ok(field)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct PowerSearchFilterProp {
    field: String,
    operator: String,
    value: PowerSearchValueProp,
    #[serde(default)]
    is_read_only: bool,
}

/// Astryx's `FilterValue`.
#[derive(Deserialize)]
#[serde(
    tag = "type",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
enum PowerSearchValueProp {
    Empty,
    String { value: String },
    StringList { value: Vec<String> },
    Integer { value: i64 },
    Float { value: f64 },
    Time { value: IsoTime },
    DateAbsolute { unix_seconds: i64 },
    DateRelative { value: String },
    DateRange { value: PowerSearchRangeProp },
    Enum { value: String },
    EnumList { value: Vec<String> },
    EntityList { value: Vec<PowerSearchEntityProp> },
    Nested { value: Vec<PowerSearchFilterProp> },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PowerSearchEntityProp {
    id: String,
    label: String,
    photo: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PowerSearchRangeProp {
    start: PowerSearchDayProp,
    end: PowerSearchDayProp,
}

/// Astryx's `DateTimeRangePart`.
#[derive(Deserialize)]
#[serde(
    tag = "type",
    rename_all = "UPPERCASE",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
enum PowerSearchDayProp {
    Now,
    Absolute { unix_seconds: i64 },
    Relative { back_value: u64, unit: String },
}

/// How the dates of a case's filters are read: Astryx writes them all as
/// instants, and its config says which stand for a day.
struct PowerSearchDates {
    zone: jiff::tz::TimeZone,
    /// The operators, by field, whose dates have a time.
    timed: Vec<(String, String)>,
}

impl PowerSearchDates {
    fn day(&self, unix_seconds: i64) -> Result<Date, String> {
        jiff::Timestamp::from_second(unix_seconds)
            .map(|at| self.zone.to_datetime(at).date())
            .map_err(|e| e.to_string())
    }

    fn range_day(&self, day: &PowerSearchDayProp) -> Result<PowerSearchDay, String> {
        Ok(match day {
            PowerSearchDayProp::Now => PowerSearchDay::Now,
            PowerSearchDayProp::Absolute { unix_seconds } => {
                PowerSearchDay::Date(self.day(*unix_seconds)?)
            }
            PowerSearchDayProp::Relative { back_value, unit } => {
                let seconds = match unit.as_str() {
                    "hour" => 3600,
                    "day" => 86_400,
                    "week" => 7 * 86_400,
                    _ => return Err(format!("unit {unit:?} is not mapped")),
                };
                PowerSearchDay::Ago(std::time::Duration::from_secs(back_value * seconds))
            }
        })
    }
}

/// Astryx's relative dates: `3d_ago`, `1w_from_now`.
fn relative_date(text: &str) -> Option<PowerSearchRelativeDate> {
    let (span, direction) = text.split_once('_')?;
    let (amount, unit) = span.split_at(span.len().checked_sub(1)?);
    let unit = match unit {
        "d" => PowerSearchDateUnit::Day,
        "w" => PowerSearchDateUnit::Week,
        "m" => PowerSearchDateUnit::Month,
        _ => return None,
    };
    let amount = amount.parse().ok()?;
    match direction {
        "ago" => Some(PowerSearchRelativeDate::ago(amount, unit)),
        "from_now" => Some(PowerSearchRelativeDate::from_now(amount, unit)),
        _ => None,
    }
}

impl PowerSearchFilterProp {
    fn build(self, dates: &PowerSearchDates) -> Result<PowerSearchFilter, String> {
        use PowerSearchValueProp as Prop;
        let texts = |texts: Vec<String>| texts.into_iter().map(Into::into).collect();
        let value = match self.value {
            Prop::Empty => PowerSearchValue::Empty,
            Prop::String { value } => PowerSearchValue::String(value.into()),
            Prop::StringList { value } => PowerSearchValue::StringList(texts(value)),
            Prop::Integer { value } => PowerSearchValue::Integer(value),
            Prop::Float { value } => PowerSearchValue::Float(value),
            Prop::Time { value } => PowerSearchValue::Time(value.0),
            Prop::DateAbsolute { unix_seconds } => {
                let is_timed = dates
                    .timed
                    .iter()
                    .any(|(field, operator)| *field == self.field && *operator == self.operator);
                if is_timed {
                    PowerSearchValue::DateTime(epoch_millis(unix_seconds * 1000))
                } else {
                    PowerSearchValue::Date(dates.day(unix_seconds)?)
                }
            }
            Prop::DateRelative { value } => PowerSearchValue::RelativeDate(
                relative_date(&value).ok_or_else(|| format!("relative date {value:?}"))?,
            ),
            Prop::DateRange { value } => PowerSearchValue::DateRange {
                start: dates.range_day(&value.start)?,
                end: dates.range_day(&value.end)?,
            },
            Prop::Enum { value } => PowerSearchValue::Enum(value.into()),
            Prop::EnumList { value } => PowerSearchValue::EnumList(texts(value)),
            Prop::EntityList { value } => PowerSearchValue::EntityList(
                value
                    .into_iter()
                    .map(|entity| {
                        let named = PowerSearchEntity::new(entity.id, entity.label);
                        match entity.photo {
                            Some(photo) => named.photo(photo),
                            None => named,
                        }
                    })
                    .collect(),
            ),
            Prop::Nested { value } => PowerSearchValue::Nested(
                value
                    .into_iter()
                    .map(|filter| filter.build(dates))
                    .collect::<Result<_, _>>()?,
            ),
        };
        Ok(PowerSearchFilter::new(self.field, self.operator, value).read_only(self.is_read_only))
    }
}

fn power_search(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: PowerSearchProps = parse(props)?;
    let mut timed = Vec::new();
    for field in &p.config.fields {
        for operator in &field.operators {
            if let PowerSearchInputProp::DateAbsolute {
                is_date_only: Some(false),
            } = operator.value
            {
                timed.push((field.key.clone(), operator.key.clone()));
            }
        }
    }
    let zone = match &p.timezone_id {
        Some(zone) => jiff::tz::TimeZone::get(zone).map_err(|e| e.to_string())?,
        None => jiff::tz::TimeZone::UTC,
    };
    let dates = PowerSearchDates { zone, timed };
    let filters = p
        .filters
        .into_iter()
        .map(|filter| filter.build(&dates))
        .collect::<Result<Vec<_>, _>>()?;
    let fields = p
        .config
        .fields
        .into_iter()
        .map(|field| field.build(&id))
        .collect::<Result<Vec<_>, _>>()?;
    let config = match p.config.content_search_field_key {
        Some(key) => PowerSearchConfig::new(fields).content_search_field(key),
        None => PowerSearchConfig::new(fields),
    };
    let end = p.end_content.map(|end| end.build(&id, "end")).transpose()?;
    Ok(PowerSearch::new(id, config)
        .filters(filters)
        .autofocus(p.has_auto_focus)
        .read_only(p.is_read_only)
        .disabled(p.is_disabled)
        .when_some(p.label, PowerSearch::label)
        .when_some(p.is_label_hidden, PowerSearch::label_hidden)
        .when_some(p.placeholder, PowerSearch::placeholder)
        .when_some(p.has_clear, PowerSearch::has_clear)
        .when_some(p.disabled_message, PowerSearch::disabled_message)
        .when_some(p.status, |field, status| field.status(status.status()))
        .when_some(p.status_variant, |field, v| field.status_variant(v.0))
        .when_some(p.start_icon, |field, name| field.start_icon_named(&name))
        .when_some(p.max_token_length, PowerSearch::max_token_length)
        .when_some(
            p.max_operator_menu_items,
            PowerSearch::max_operator_menu_items,
        )
        .when_some(p.max_search_results, PowerSearch::max_search_results)
        .when_some(p.menu_width, |field, width| field.menu_width(px(width)))
        .when_some(p.popover_save_button_label, PowerSearch::save_button_label)
        .when_some(p.timezone_id, PowerSearch::timezone)
        .when_some(end, PowerSearch::end_content)
        .when_some(p.result_count, |field, count| match count {
            ResultCountProp::Count(count) => field.result_count(count),
            ResultCountProp::Text(text) => {
                field.result_count(PowerSearchResultCount::Text(text.into()))
            }
        })
        .when_some(p.size, |field, size| field.size(size.0))
        .when_some(p.token_overflow_behavior, |field, v| {
            field.token_overflow_behavior(v.0)
        })
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SearchItemProp {
    id: String,
    label: String,
    group: Option<String>,
    #[serde(default)]
    keywords: Vec<String>,
}

fn command_palette(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: CommandPaletteProps = parse(props)?;
    let source = p.search_source.build();
    let input = p
        .input
        .map(|input| match input.component.as_str() {
            "CommandPaletteInput" => typed_command_palette_input(
                &input.props,
                ElementId::Name(format!("{id}-input").into()),
            ),
            other => Err(format!("input: {other} is no CommandPaletteInput")),
        })
        .transpose()?;
    let footer = p
        .footer
        .map(|footer| match footer.component.as_str() {
            "CommandPaletteFooter" => typed_command_palette_footer(
                &mut Children {
                    value: footer.children.as_ref(),
                    used: false,
                },
                &id,
            ),
            other => Err(format!("footer: {other} is no CommandPaletteFooter")),
        })
        .transpose()?;
    let rows = p
        .render_item
        .map(|rows| search_rows(rows, &id))
        .transpose()?;
    let parent = id.clone();
    Ok(CommandPalette::new(id, source)
        .open(p.is_open)
        .inline(p.is_inline)
        .when(p.on_open_change == Some(true), |palette| {
            palette.on_open_change(|_, _, _| {})
        })
        .when_some(input, CommandPalette::input)
        .when_some(footer, CommandPalette::footer)
        .when_some(rows, |palette, rows| {
            palette.render_item(move |item, _, _, _| search_row(&rows, item, &parent))
        })
        .when_some(p.empty_search_text, CommandPalette::empty_search_text)
        .when_some(p.empty_bootstrap_text, CommandPalette::empty_bootstrap_text)
        .when_some(p.value, CommandPalette::value)
        .when_some(p.label, CommandPalette::label)
        .when_some(p.width, |palette, width| palette.width(px(width)))
        .when_some(p.max_height, |palette, height| {
            palette.max_height(px(height))
        })
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct CommandPaletteInputProps {
    value: Option<String>,
    placeholder: Option<String>,
    label: Option<String>,
    has_auto_focus: Option<bool>,
    end_content: Option<ElementProp>,
    style: Option<WidthStyle>,
}

fn typed_command_palette_input(
    props: &Map<String, Value>,
    id: ElementId,
) -> Result<CommandPaletteInput, String> {
    let p: CommandPaletteInputProps = parse(props)?;
    let end = p.end_content.map(|e| e.build(&id, "end")).transpose()?;
    Ok(CommandPaletteInput::new(id)
        .when_some(p.value, CommandPaletteInput::value)
        .when_some(p.placeholder, CommandPaletteInput::placeholder)
        .when_some(p.label, CommandPaletteInput::label)
        .when_some(p.has_auto_focus, CommandPaletteInput::autofocus)
        .when_some(end, CommandPaletteInput::end_content)
        .when_some(p.style, |input, style| input.w(px(style.width))))
}

fn command_palette_input(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    typed_command_palette_input(props, id).map(IntoElement::into_any_element)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CommandPaletteListProps {
    label: Option<String>,
}

fn command_palette_list(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: CommandPaletteListProps = parse(props)?;
    Ok(CommandPaletteList::new(id.clone())
        .when_some(p.label, CommandPaletteList::label)
        .children(children.elements(&id)?)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CommandPaletteGroupProps {
    heading: String,
}

fn command_palette_group(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: CommandPaletteGroupProps = parse(props)?;
    Ok(CommandPaletteGroup::new(p.heading)
        .children(children.elements(&id)?)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct CommandPaletteItemProps {
    value: String,
    on_select: Option<bool>,
    #[serde(default)]
    is_highlighted: bool,
    #[serde(default)]
    is_selected: bool,
    #[serde(default)]
    is_disabled: bool,
}

fn command_palette_item(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: CommandPaletteItemProps = parse(props)?;
    Ok(CommandPaletteItem::new(p.value)
        .highlighted(p.is_highlighted)
        .selected(p.is_selected)
        .disabled(p.is_disabled)
        .when(p.on_select == Some(true), |item| {
            item.on_select(|_, _, _| {})
        })
        .children(children.text_or_elements(&id)?)
        .into_any_element())
}

/// The props of a component whose mapping reads its children alone.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NoProps {}

fn command_palette_empty(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let NoProps {} = parse(props)?;
    Ok(CommandPaletteEmpty::new()
        .children(children.text_or_elements(&id)?)
        .into_any_element())
}

fn typed_command_palette_footer(
    children: &mut Children<'_>,
    id: &ElementId,
) -> Result<CommandPaletteFooter, String> {
    Ok(CommandPaletteFooter::new().children(children.text_or_elements(id)?))
}

fn command_palette_footer(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let NoProps {} = parse(props)?;
    typed_command_palette_footer(children, &id).map(IntoElement::into_any_element)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct AlertDialogProps {
    is_open: bool,
    /// Astryx requires both handlers; the harness passes no-ops for `true`.
    on_open_change: Option<bool>,
    on_action: Option<bool>,
    title: String,
    description: String,
    action_label: String,
    cancel_label: Option<String>,
    #[serde(default = "destructive")]
    action_variant: Astryx<ButtonVariant>,
    #[serde(default)]
    is_action_loading: bool,
    width: Option<f32>,
    #[serde(default)]
    is_inline: bool,
}

fn destructive() -> Astryx<ButtonVariant> {
    Astryx(ButtonVariant::Destructive)
}

fn alert_dialog(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: AlertDialogProps = parse(props)?;
    Ok(AlertDialog::new(id, p.title, p.description, p.action_label)
        .open(p.is_open)
        .when(p.on_open_change == Some(true), |dialog| {
            dialog.on_open_change(|_, _, _| {})
        })
        .when(p.on_action == Some(true), |dialog| {
            dialog.on_action(|_, _, _| {})
        })
        .when_some(p.cancel_label, AlertDialog::cancel_label)
        .action_variant(p.action_variant.0)
        .action_loading(p.is_action_loading)
        .when_some(p.width, |dialog, width| dialog.width(px(width)))
        .inline(p.is_inline)
        .into_any_element())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct DialogHeaderProps {
    title: String,
    subtitle: Option<String>,
    /// The harness passes a no-op handler for `true`: the close button
    /// shows.
    on_open_change: Option<bool>,
    has_divider: Option<bool>,
    start_content: Option<ElementProp>,
    end_content: Option<ElementProp>,
    end_content_edge_compensation: Option<Astryx<EdgeCompensation>>,
}

#[derive(Deserialize)]
enum ListEdgeCompensation {
    #[serde(rename = "inline")]
    Inline,
}

fn dialog_header(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    Ok(typed_dialog_header(props, id)?.into_any_element())
}

fn typed_dialog_header(props: &Map<String, Value>, id: ElementId) -> Result<DialogHeader, String> {
    let p: DialogHeaderProps = parse(props)?;
    let start = p
        .start_content
        .map(|el| el.build(&id, "start"))
        .transpose()?;
    let end = p.end_content.map(|el| el.build(&id, "end")).transpose()?;
    Ok(DialogHeader::new(id, p.title)
        .when_some(p.subtitle, DialogHeader::subtitle)
        .when_some(start, DialogHeader::start_content)
        .when_some(end, DialogHeader::end_content)
        .when_some(p.end_content_edge_compensation, |header, edges| {
            header.end_content_edge_compensation(edges.0)
        })
        .when(p.on_open_change == Some(true), |header| {
            header.on_open_change(|_, _, _| {})
        })
        .when_some(p.has_divider, DialogHeader::has_divider))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct BottomSheetProps {
    is_open: bool,
    /// Astryx requires a handler; the harness passes a no-op for `true`.
    on_open_change: Option<bool>,
    label: String,
    #[serde(default)]
    purpose: Astryx<DialogPurpose>,
    padding: Option<Step>,
    height: Option<SheetHeight>,
    #[serde(default)]
    snap_points: Vec<SheetSnapPoint>,
    has_scrim: Option<bool>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum SheetHeight {
    Named(Astryx<BottomSheetHeight>),
    Pixels(f32),
}

/// A share of the window, or a string in `%` or `px`.
#[derive(Deserialize)]
#[serde(untagged)]
enum SheetSnapPoint {
    Share(f32),
    Text(String),
}

impl SheetSnapPoint {
    fn point(self) -> Result<BottomSheetSnapPoint, String> {
        let number = |text: &str| text.parse::<f32>().map_err(|e| format!("{text}: {e}"));
        match self {
            Self::Share(share) => Ok(share.into()),
            Self::Text(text) => match (text.strip_suffix('%'), text.strip_suffix("px")) {
                (Some(percent), _) => Ok((number(percent)? / 100.0).into()),
                (_, Some(pixels)) => Ok(px(number(pixels)?).into()),
                _ => Err(format!("snap point {text:?} is neither a % nor a px")),
            },
        }
    }
}

fn bottom_sheet(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: BottomSheetProps = parse(props)?;
    let snaps = p
        .snap_points
        .into_iter()
        .map(SheetSnapPoint::point)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(BottomSheet::new(id.clone(), p.label)
        .open(p.is_open)
        .when(p.on_open_change == Some(true), |sheet| {
            sheet.on_open_change(|_, _, _| {})
        })
        .purpose(p.purpose.0)
        .map(|sheet| match p.height {
            Some(SheetHeight::Named(height)) => sheet.height(height.0),
            Some(SheetHeight::Pixels(height)) => sheet.fixed_height(px(height)),
            None => sheet,
        })
        .snap_points(snaps)
        .when_some(p.has_scrim, BottomSheet::has_scrim)
        .when_some(p.padding.map(|s| s.0), BottomSheet::padding)
        .children(children.elements(&id)?)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct DrawerProps {
    is_open: bool,
    /// Astryx requires a handler; the harness passes a no-op for `true`.
    on_open_change: Option<bool>,
    label: String,
    #[serde(default)]
    side: Astryx<DrawerSide>,
    width: Option<f32>,
    experimental: Option<DrawerExperimental>,
    has_scrim: Option<bool>,
    #[serde(default)]
    purpose: Astryx<DialogPurpose>,
    padding: Option<Step>,
}

/// Astryx's `experimental` drawer options.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct DrawerExperimental {
    #[serde(default)]
    is_full_width_on_mobile: bool,
}

fn drawer(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: DrawerProps = parse(props)?;
    Ok(Drawer::new(id.clone(), p.label)
        .open(p.is_open)
        .when(p.on_open_change == Some(true), |drawer| {
            drawer.on_open_change(|_, _, _| {})
        })
        .side(p.side.0)
        .purpose(p.purpose.0)
        .when_some(p.width, |drawer, width| drawer.width(px(width)))
        .when_some(p.experimental, |drawer, e| {
            drawer.full_width_on_mobile(e.is_full_width_on_mobile)
        })
        .when_some(p.has_scrim, Drawer::has_scrim)
        .when_some(p.padding.map(|s| s.0), Drawer::padding)
        .children(children.elements(&id)?)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct MobileNavProps {
    is_open: bool,
    header: Option<NodeProp>,
    width: Option<f32>,
    #[serde(default)]
    side: Astryx<MobileNavSide>,
    label: Option<String>,
}

fn mobile_nav(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: MobileNavProps = parse(props)?;
    let nav = MobileNav::new(id.clone())
        .open(p.is_open)
        .side(p.side.0)
        .when_some(p.width, |nav, width| nav.width(px(width)))
        .when_some(p.label, MobileNav::label)
        .children(children.elements(&id)?);
    Ok(match p.header {
        Some(NodeProp::Text(title)) => nav.title(title),
        Some(header) => nav.header(header.build(&id, "header")?),
        None => nav,
    }
    .into_any_element())
}

fn drawer_header(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    Ok(typed_drawer_header(props, id)?.into_any_element())
}

fn typed_drawer_header(props: &Map<String, Value>, id: ElementId) -> Result<DrawerHeader, String> {
    let p: DialogHeaderProps = parse(props)?;
    let start = p
        .start_content
        .map(|el| el.build(&id, "start"))
        .transpose()?;
    let end = p.end_content.map(|el| el.build(&id, "end")).transpose()?;
    Ok(DrawerHeader::new(id, p.title)
        .when_some(p.subtitle, DrawerHeader::subtitle)
        .when_some(start, DrawerHeader::start_content)
        .when_some(end, DrawerHeader::end_content)
        .when_some(p.end_content_edge_compensation, |header, edges| {
            header.end_content_edge_compensation(edges.0)
        })
        .when(p.on_open_change == Some(true), |header| {
            header.on_open_change(|_, _, _| {})
        })
        .when_some(p.has_divider, DrawerHeader::has_divider))
}

/// A Layout header or footer slot, kept typed so the Layout sees the
/// divider it asks for.
fn layout_edge(prop: &ElementProp, parent: &ElementId, name: &str) -> Result<LayoutEdge, String> {
    let id = ElementId::Name(format!("{parent}-{name}").into());
    let mut children = Children {
        value: prop.children.as_ref(),
        used: false,
    };
    let edge = match prop.component.as_str() {
        "LayoutHeader" => LayoutEdge::Header(typed_layout_header(&prop.props, &mut children, &id)?),
        "LayoutFooter" => LayoutEdge::Footer(typed_layout_footer(&prop.props, &mut children, &id)?),
        "DialogHeader" => LayoutEdge::Dialog(typed_dialog_header(&prop.props, id)?),
        "DrawerHeader" => LayoutEdge::Drawer(typed_drawer_header(&prop.props, id)?),
        _ => return prop.build(parent, name).map(LayoutEdge::Other),
    };
    if children.value.is_some() && !children.used {
        return Err(format!("{} does not take children", prop.component));
    }
    Ok(edge)
}

enum LayoutEdge {
    Header(LayoutHeader),
    Footer(LayoutFooter),
    Dialog(DialogHeader),
    Drawer(DrawerHeader),
    Other(AnyElement),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct LayoutProps {
    header: Option<ElementProp>,
    start: Option<ElementProp>,
    content: Option<ElementProp>,
    end: Option<ElementProp>,
    footer: Option<ElementProp>,
    height: Option<Astryx<LayoutHeight>>,
    content_width: Option<f32>,
    default_has_dividers: Option<bool>,
    padding: Option<Step>,
    /// A Layout fills its container's height, not its width: a case gives
    /// it a width as a page would.
    style: Option<DividerStyle>,
}

fn layout(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: LayoutProps = parse(props)?;
    let mut layout = Layout::new()
        .when_some(p.height, |layout, height| layout.height(height.0))
        .when_some(p.content_width, |layout, width| {
            layout.content_width(px(width))
        })
        .when_some(p.default_has_dividers, Layout::default_has_dividers)
        .when_some(p.padding.map(|s| s.0), Layout::padding)
        .when_some(p.style.as_ref().and_then(|s| s.width), |layout, width| {
            layout.w(px(width))
        })
        .when_some(p.style.as_ref().and_then(|s| s.height), |layout, height| {
            layout.h(px(height))
        })
        .children(children.elements(&id)?);
    for (slot, name, header) in [(&p.header, "header", true), (&p.footer, "footer", false)] {
        let Some(prop) = slot else { continue };
        let edge = layout_edge(prop, &id, name)?;
        layout = match (header, edge) {
            (true, LayoutEdge::Header(e)) => layout.header(e),
            (true, LayoutEdge::Footer(e)) => layout.header(e),
            (true, LayoutEdge::Dialog(e)) => layout.header(e),
            (true, LayoutEdge::Drawer(e)) => layout.header(e),
            (true, LayoutEdge::Other(e)) => layout.header(e),
            (false, LayoutEdge::Header(e)) => layout.footer(e),
            (false, LayoutEdge::Footer(e)) => layout.footer(e),
            (false, LayoutEdge::Dialog(e)) => layout.footer(e),
            (false, LayoutEdge::Drawer(e)) => layout.footer(e),
            (false, LayoutEdge::Other(e)) => layout.footer(e),
        };
    }
    if let Some(start) = &p.start {
        layout = layout.start(start.build(&id, "start")?);
    }
    if let Some(content) = &p.content {
        layout = layout.content(content.build(&id, "content")?);
    }
    if let Some(end) = &p.end {
        layout = layout.end(end.build(&id, "end")?);
    }
    Ok(layout.into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct LayoutHeaderProps {
    has_divider: Option<bool>,
    height: Option<f32>,
    padding: Option<Step>,
    padding_block_end: Option<Step>,
    label: Option<String>,
    role: Option<String>,
}

/// An ARIA role a Layout region takes, by its web name.
fn aria_role(role: Option<String>) -> Result<Option<gpui_asterism::Role>, String> {
    use gpui_asterism::Role;
    let Some(role) = role else {
        return Ok(None);
    };
    Ok(Some(match role.as_str() {
        "main" => Role::Main,
        "navigation" => Role::Navigation,
        "banner" => Role::Banner,
        "contentinfo" => Role::ContentInfo,
        "complementary" => Role::Complementary,
        "region" => Role::Region,
        "group" => Role::Group,
        "toolbar" => Role::Toolbar,
        other => return Err(format!("role: no mapping for {other:?}")),
    }))
}

fn typed_layout_header(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: &ElementId,
) -> Result<LayoutHeader, String> {
    let p: LayoutHeaderProps = parse(props)?;
    Ok(LayoutHeader::new()
        .id(id.clone())
        .when_some(p.label, LayoutHeader::label)
        .when_some(aria_role(p.role)?, LayoutHeader::role)
        .when_some(p.has_divider, LayoutHeader::has_divider)
        .when_some(p.height, |header, height| header.height(px(height)))
        .when_some(p.padding.map(|s| s.0), LayoutHeader::padding)
        .when_some(
            p.padding_block_end.map(|s| s.0),
            LayoutHeader::padding_block_end,
        )
        .children(children.elements(id)?))
}

fn layout_header(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    Ok(typed_layout_header(props, children, &id)?.into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct LayoutFooterProps {
    has_divider: Option<bool>,
    height: Option<f32>,
    padding: Option<Step>,
    label: Option<String>,
    role: Option<String>,
}

fn typed_layout_footer(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: &ElementId,
) -> Result<LayoutFooter, String> {
    let p: LayoutFooterProps = parse(props)?;
    Ok(LayoutFooter::new()
        .id(id.clone())
        .when_some(p.label, LayoutFooter::label)
        .when_some(aria_role(p.role)?, LayoutFooter::role)
        .when_some(p.has_divider, LayoutFooter::has_divider)
        .when_some(p.height, |footer, height| footer.height(px(height)))
        .when_some(p.padding.map(|s| s.0), LayoutFooter::padding)
        .children(children.elements(id)?))
}

fn layout_footer(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    Ok(typed_layout_footer(props, children, &id)?.into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct LayoutContentProps {
    padding: Option<Step>,
    is_scrollable: Option<bool>,
    label: Option<String>,
    role: Option<String>,
}

fn layout_content(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: LayoutContentProps = parse(props)?;
    Ok(LayoutContent::new()
        .id(id.clone())
        .when_some(p.label, LayoutContent::label)
        .when_some(aria_role(p.role)?, LayoutContent::role)
        .when_some(p.padding.map(|s| s.0), LayoutContent::padding)
        .when_some(p.is_scrollable, LayoutContent::scrollable)
        .children(children.elements(&id)?)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct LayoutPanelProps {
    has_divider: Option<bool>,
    padding: Option<Step>,
    is_scrollable: Option<bool>,
    width: Option<f32>,
    label: Option<String>,
    role: Option<String>,
}

fn layout_panel(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: LayoutPanelProps = parse(props)?;
    Ok(LayoutPanel::new()
        .id(id.clone())
        .when_some(p.label, LayoutPanel::label)
        .when_some(aria_role(p.role)?, LayoutPanel::role)
        .when_some(p.has_divider, LayoutPanel::has_divider)
        .when_some(p.padding.map(|s| s.0), LayoutPanel::padding)
        .when_some(p.is_scrollable, LayoutPanel::scrollable)
        .when_some(p.width, |panel, width| panel.width(px(width)))
        .children(children.elements(&id)?)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct DropdownMenuProps {
    /// Button props, as `Button`'s case props.
    button: Option<Map<String, Value>>,
    is_menu_open: Option<bool>,
    has_chevron: Option<bool>,
    menu_width: Option<f32>,
    menu_max_height: Option<f32>,
    #[serde(default)]
    placement: Astryx<PopoverPlacement>,
    #[serde(default)]
    alignment: Astryx<PopoverAlignment>,
    header: Option<ElementProp>,
    footer: Option<ElementProp>,
    /// A handler, which the harness passes as a no-op for `true`.
    on_click: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct DropdownMenuItemProps {
    label: String,
    description: Option<String>,
    icon: Option<String>,
    end_content: Option<ElementProp>,
    href: Option<String>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    variant: Astryx<DropdownMenuItemVariant>,
    has_close_on_select: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct DropdownMenuCheckboxItemProps {
    label: String,
    description: Option<String>,
    icon: Option<String>,
    end_content: Option<ElementProp>,
    #[serde(default)]
    value: bool,
    #[serde(default)]
    is_disabled: bool,
    has_close_on_select: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct DropdownMenuRadioGroupProps {
    label: String,
    value: Option<String>,
    /// Astryx requires a handler; the harness passes a no-op for `true`.
    on_change: Option<bool>,
    has_close_on_select: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct DropdownMenuRadioItemProps {
    value: String,
    label: String,
    description: Option<String>,
    icon: Option<String>,
    end_content: Option<ElementProp>,
    #[serde(default)]
    is_disabled: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct DropdownMenuGroupProps {
    title: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DropdownMenuDividerProps {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct DropdownMenuSubMenuProps {
    label: String,
    description: Option<String>,
    icon: Option<String>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    has_spinner: bool,
    menu_width: Option<f32>,
    /// A handler, which the harness passes as a no-op for `true`.
    on_open_change: Option<bool>,
    #[serde(default)]
    presentation: Astryx<DropdownMenuSubMenuPresentation>,
    /// In milliseconds.
    delay: Option<u64>,
    /// In milliseconds.
    hide_delay: Option<u64>,
    header: Option<ElementProp>,
    footer: Option<ElementProp>,
}

fn dropdown_menu(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: DropdownMenuProps = parse(props)?;
    let button_id = ElementId::Name(format!("{id}-button").into());
    let button = p
        .button
        .map(|button| typed_button(&button, button_id).map_err(|e| format!("button: {e}")))
        .transpose()?;
    let entries = menu_entries(children.components()?, &id)?;
    let header = p.header.map(|e| e.build(&id, "header")).transpose()?;
    let footer = p.footer.map(|e| e.build(&id, "footer")).transpose()?;
    Ok(DropdownMenu::new(id)
        .when_some(button, DropdownMenu::button)
        .when_some(p.is_menu_open, DropdownMenu::open)
        .when_some(p.has_chevron, DropdownMenu::has_chevron)
        .when_some(p.menu_width, |menu, width| menu.menu_width(px(width)))
        .when_some(p.menu_max_height, |menu, height| {
            menu.menu_max_height(px(height))
        })
        .placement(p.placement.0)
        .alignment(p.alignment.0)
        .when_some(header, DropdownMenu::header)
        .when_some(footer, DropdownMenu::footer)
        .when(p.on_click == Some(true), |menu| menu.on_click(|_, _, _| {}))
        .children(entries)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ContextMenuProps {
    /// Astryx's `ContextMenuOption` data rows.
    items: Option<Vec<Value>>,
    /// The rows as components (`ContextMenuItem` and the rest).
    menu_content: Option<Value>,
    menu_width: Option<f32>,
    size: Option<Astryx<ElementSize>>,
    label: Option<String>,
    #[serde(default)]
    is_disabled: bool,
    /// A handler, which the harness passes as a no-op for `true`.
    on_open_change: Option<bool>,
}

fn context_menu(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ContextMenuProps = parse(props)?;
    let rows = match (p.items, p.menu_content) {
        (Some(items), None) => menu_data(&items)?,
        (None, Some(content)) => content,
        (None, None) => Value::Array(Vec::new()),
        (Some(_), Some(_)) => {
            return Err("ContextMenu takes `items` or `menuContent`, not both".into());
        }
    };
    let rows = Children {
        value: Some(&rows),
        used: false,
    }
    .components()?;
    let entries = menu_entries(rows, &id)?;
    Ok(ContextMenu::new(id.clone())
        .when_some(p.menu_width, |menu, width| menu.menu_width(px(width)))
        .when_some(p.size, |menu, size| menu.size(size.0))
        .when_some(p.label, ContextMenu::label)
        .disabled(p.is_disabled)
        .when(p.on_open_change == Some(true), |menu| {
            menu.on_open_change(|_, _, _| {})
        })
        .items(entries)
        .children(children.elements(&id)?)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct MoreMenuProps {
    /// Astryx's `DropdownMenuOption` data rows.
    items: Vec<Value>,
    label: Option<String>,
    #[serde(default)]
    variant: Option<Astryx<ButtonVariant>>,
    size: Option<Astryx<ElementSize>>,
    icon: Option<ElementProp>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    placement: Astryx<PopoverPlacement>,
    #[serde(default)]
    alignment: Astryx<PopoverAlignment>,
    is_menu_open: Option<bool>,
    /// A handler, which the harness passes as a no-op for `true`.
    on_open_change: Option<bool>,
}

fn more_menu(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: MoreMenuProps = parse(props)?;
    let rows = menu_data(&p.items)?;
    let rows = Children {
        value: Some(&rows),
        used: false,
    }
    .components()?;
    let entries = menu_entries(rows, &id)?;
    let icon = p.icon.map(|icon| icon.build(&id, "icon")).transpose()?;
    Ok(MoreMenu::new(id)
        .when_some(p.label, MoreMenu::label)
        .when_some(p.variant, |menu, variant| menu.variant(variant.0))
        .when_some(p.size, |menu, size| menu.size(size.0))
        .when_some(icon, MoreMenu::icon)
        .disabled(p.is_disabled)
        .placement(p.placement.0)
        .alignment(p.alignment.0)
        .when_some(p.is_menu_open, MoreMenu::open)
        .when(p.on_open_change == Some(true), |menu| {
            menu.on_open_change(|_, _, _| {})
        })
        .children(entries)
        .into_any_element())
}
#[derive(Deserialize)]
#[serde(untagged)]
enum ScrimProp {
    /// `scrim={false}`.
    Off(bool),
    Mode(Astryx<OverlayScrim>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct OverlayProps {
    content: NodeProp,
    #[serde(default)]
    show_on: Astryx<OverlayShowOn>,
    is_open: Option<bool>,
    scrim: Option<ScrimProp>,
    #[serde(default)]
    position: Astryx<OverlayPosition>,
    #[serde(default)]
    align: Astryx<OverlayAlign>,
}

fn overlay(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: OverlayProps = parse(props)?;
    let scrim = match p.scrim {
        None => OverlayScrim::default(),
        Some(ScrimProp::Off(false)) => OverlayScrim::None,
        Some(ScrimProp::Off(true)) => return Err("`scrim` takes false, not true".into()),
        Some(ScrimProp::Mode(mode)) => mode.0,
    };
    // Astryx copies the first child's corner radius onto the overlay; the
    // cases' media are skeletons, whose radius the case reads here.
    let radius = match children.components()?.first() {
        Some(first) if first.component == "Skeleton" => {
            let skeleton: SkeletonProps = parse(first.props)?;
            Some(skeleton_radius(skeleton.radius)?)
        }
        _ => None,
    };
    let content = match p.content {
        NodeProp::Text(text) => text.into_any_element(),
        NodeProp::Element(el) => el.build(&id, "content")?,
    };
    let overlay = Overlay::new(id.clone(), content)
        .show_on(p.show_on.0)
        .when_some(p.is_open, Overlay::open)
        .scrim(scrim)
        .position(p.position.0)
        .align(p.align.0)
        .children(children.elements(&id)?);
    Ok(OverlayCase { overlay, radius }.into_any_element())
}

/// An overlay whose radius is its skeleton media's, which takes the theme.
struct OverlayCase {
    overlay: Overlay,
    radius: Option<SkeletonRadius>,
}

impl IntoElement for OverlayCase {
    type Element = ViewElement<Self>;

    fn into_element(self) -> Self::Element {
        ViewElement::new(self)
    }
}

impl RenderOnce for OverlayCase {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let radius = self
            .radius
            .map(|r| r.pixels(&gpui_asterism::ActiveTheme::tokens(cx)));
        self.overlay
            .when_some(radius.filter(|r| *r > px(0.0)), Overlay::radius)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct MediaThemeProps {
    mode: Astryx<MediaThemeMode>,
}

fn media_theme(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: MediaThemeProps = parse(props)?;
    let mut elements = children.elements(&id)?;
    // Astryx's wrapper is `display: contents`: its children sit in the
    // case's row.
    let child = if elements.len() == 1 {
        elements.remove(0)
    } else {
        HStack::new()
            .align(StackAlign::Start)
            .children(elements)
            .into_any_element()
    };
    Ok(MediaTheme::new(p.mode.0, child).into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct FormLayoutProps {
    direction: Option<Astryx<FormLayoutDirection>>,
    default_optionality: Option<Astryx<FormOptionality>>,
    default_entry_error_behavior: Option<Astryx<EntryErrorBehavior>>,
    style: Option<WidthStyle>,
}

fn form_layout(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: FormLayoutProps = parse(props)?;
    let elements = children.elements(&id)?;
    let layout = FormLayout::new(id)
        .when_some(p.direction, |layout, d| layout.direction(d.0))
        .when_some(p.default_optionality, |layout, o| {
            layout.default_optionality(o.0)
        })
        .when_some(p.default_entry_error_behavior, |layout, b| {
            layout.default_entry_error_behavior(b.0)
        })
        .children(elements);
    Ok(sized(layout, p.style.map(|style| style.width)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ScrollableAreaProps {
    label: String,
    axis: Option<Astryx<ScrollAxis>>,
    role: Option<Astryx<ScrollableAreaRole>>,
    width: Option<CssLength>,
    height: Option<CssLength>,
    max_width: Option<CssLength>,
    min_height: Option<CssLength>,
    padding: Option<Step>,
    padding_inline: Option<Step>,
    padding_inline_start: Option<Step>,
    padding_inline_end: Option<Step>,
    padding_block: Option<Step>,
    padding_block_start: Option<Step>,
    padding_block_end: Option<Step>,
    #[serde(default)]
    is_full_bleed: bool,
}

fn scrollable_area(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ScrollableAreaProps = parse(props)?;
    // A rem is the root font size, which Astryx leaves at the browser's.
    let rem = 16.0;
    let length = |l: Option<CssLength>| l.map(|l| l.length(rem)).transpose();
    let (width, height) = (length(p.width)?, length(p.height)?);
    let (max_width, min_height) = (length(p.max_width)?, length(p.min_height)?);
    let elements = children.elements(&id)?;
    Ok(ScrollableArea::new(id, p.label)
        .when_some(p.axis, |a, axis| a.axis(axis.0))
        .when_some(p.role, |a, role| a.role(role.0))
        .when_some(width, |a, w| a.width(w))
        .when_some(height, |a, h| a.height(h))
        .when_some(max_width, |a, w| a.max_width(w))
        .when_some(min_height, |a, h| a.min_height(h))
        .when_some(p.padding, |a, s| a.padding(s.0))
        .when_some(p.padding_inline, |a, s| a.padding_inline(s.0))
        .when_some(p.padding_inline_start, |a, s| a.padding_inline_start(s.0))
        .when_some(p.padding_inline_end, |a, s| a.padding_inline_end(s.0))
        .when_some(p.padding_block, |a, s| a.padding_block(s.0))
        .when_some(p.padding_block_start, |a, s| a.padding_block_start(s.0))
        .when_some(p.padding_block_end, |a, s| a.padding_block_end(s.0))
        .full_bleed(p.is_full_bleed)
        .children(elements)
        .into_any_element())
}

/// MetadataList's `columns`: a layout name or a column count.
#[derive(Deserialize)]
#[serde(untagged)]
enum MetadataColumnsProp {
    Count(u16),
    Named(String),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct MetadataLabelProp {
    position: Option<Astryx<MetadataLabelPosition>>,
    width: Option<f32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct MetadataListProps {
    columns: Option<MetadataColumnsProp>,
    label: Option<MetadataLabelProp>,
    max_num_of_items: Option<usize>,
    orientation: Option<Astryx<Axis>>,
    title: Option<NodeProp>,
    style: Option<WidthStyle>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct MetadataListItemProps {
    label: String,
    icon: Option<ElementProp>,
}

fn metadata_list(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: MetadataListProps = parse(props)?;
    let columns = match p.columns {
        None => None,
        Some(MetadataColumnsProp::Count(n)) => Some(MetadataListColumns::Count(n)),
        Some(MetadataColumnsProp::Named(name)) => Some(match name.as_str() {
            "single" => MetadataListColumns::Single,
            "multi" => MetadataListColumns::Multi,
            other => return Err(format!("columns `{other}` has no GPUI equivalent")),
        }),
    };
    let title = match p.title {
        Some(NodeProp::Text(text)) => Some(text.into_any_element()),
        Some(NodeProp::Element(el)) => Some(el.build(&id, "title")?),
        None => None,
    };
    let mut list = MetadataList::new(id.clone())
        .when_some(columns, MetadataList::columns)
        .when_some(p.max_num_of_items, MetadataList::max_items)
        .when_some(p.orientation, |list, o| list.orientation(o.0))
        .when_some(title, MetadataList::title);
    if let Some(label) = p.label {
        list = list
            .when_some(label.position, |list, position| {
                list.label_position(position.0)
            })
            .when_some(label.width, |list, width| list.label_width(px(width)));
    }
    for (i, child) in children.components()?.into_iter().enumerate() {
        if child.component != "MetadataListItem" {
            return Err(format!(
                "a child must be a MetadataListItem, got {}",
                child.component
            ));
        }
        let item: MetadataListItemProps =
            parse(child.props).map_err(|e| format!("MetadataListItem: {e}"))?;
        let item_id = ElementId::Name(format!("{id}-item-{i}").into());
        let mut entry = MetadataListItem::new(item.label);
        if let Some(icon) = item.icon {
            entry = entry.icon(icon.build(&item_id, "icon")?);
        }
        let mut value = Children {
            value: child.children,
            used: false,
        };
        entry = match child.children {
            Some(Value::String(text)) => entry.child(text.clone()),
            _ => entry.children(value.elements(&item_id)?),
        };
        list = list.item(entry);
    }
    Ok(sized(list, p.style.map(|style| style.width)))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct InputGroupProps {
    label: String,
    #[serde(default)]
    is_label_hidden: bool,
    description: Option<String>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    size: Option<Astryx<ElementSize>>,
    status: Option<StatusProps>,
    label_tooltip: Option<String>,
    style: Option<WidthStyle>,
}

fn input_group(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: InputGroupProps = parse(props)?;
    let elements = children.elements(&id)?;
    let group = InputGroup::new(id, p.label)
        .label_hidden(p.is_label_hidden)
        .when_some(p.description, InputGroup::description)
        .disabled(p.is_disabled)
        .optional(p.is_optional)
        .required(p.is_required)
        .when_some(p.size, |group, size| group.size(size.0))
        .when_some(p.status, |group, status| group.status(status.status()))
        .when_some(p.label_tooltip, InputGroup::label_tooltip)
        .children(elements);
    Ok(sized(group, p.style.map(|style| style.width)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InputGroupTextProps {}

fn input_group_text(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    _: ElementId,
) -> Result<AnyElement, String> {
    let _: InputGroupTextProps = parse(props)?;
    Ok(InputGroupText::new(children.text()?).into_any_element())
}
/// Astryx's `DropdownMenuOption[]` data rows, as the compound children
/// `menu_entries` reads: an item (a submenu when it has `items`), a
/// `{type: "divider"}` or a `{type: "section", title, items}`.
fn menu_data(options: &[Value]) -> Result<Value, String> {
    options
        .iter()
        .map(|option| {
            let Value::Object(option) = option else {
                return Err(format!("a menu option must be an object, got {option}"));
            };
            let mut props = option.clone();
            let items = props.remove("items");
            let node = |component: &str, props: Map<String, Value>, children: Option<Value>| {
                let mut node = Map::new();
                node.insert("component".into(), component.into());
                node.insert("props".into(), Value::Object(props));
                if let Some(children) = children {
                    node.insert("children".into(), children);
                }
                Value::Object(node)
            };
            let rows = |items: Option<Value>| match items {
                Some(Value::Array(items)) => menu_data(&items).map(Some),
                Some(other) => Err(format!("menu option items must be an array, got {other}")),
                None => Ok(None),
            };
            props.remove("id");
            Ok(
                match props.remove("type").as_ref().and_then(Value::as_str) {
                    Some("divider") => node("DropdownMenuDivider", props, None),
                    Some("section") => node("DropdownMenuGroup", props, rows(items)?),
                    Some(other) => return Err(format!("unknown menu option type `{other}`")),
                    None if items.is_some() => node("DropdownMenuSubMenu", props, rows(items)?),
                    None => node("DropdownMenuItem", props, None),
                },
            )
        })
        .collect::<Result<Vec<_>, _>>()
        .map(Value::Array)
}

/// A row component's `DropdownMenu` name: Astryx also exports the rows
/// under `ContextMenu` names.
fn menu_row(component: &str) -> String {
    component.strip_prefix("ContextMenu").map_or_else(
        || component.to_owned(),
        |rest| format!("DropdownMenu{rest}"),
    )
}

/// A menu's compound children, read as rows.
fn menu_entries(
    children: Vec<Child<'_>>,
    parent: &ElementId,
) -> Result<Vec<DropdownMenuEntry>, String> {
    let no_children = |child: &Child<'_>| match child.children {
        Some(_) => Err(format!("{} does not take children", child.component)),
        None => Ok(()),
    };
    children
        .into_iter()
        .enumerate()
        .map(|(i, child)| {
            let id = ElementId::Name(format!("{parent}-{i}").into());
            let name = menu_row(child.component);
            let at = |e: String| format!("{name}: {e}");
            Ok(match name.as_str() {
                "DropdownMenuItem" => {
                    no_children(&child)?;
                    let p: DropdownMenuItemProps = parse(child.props).map_err(at)?;
                    let end = p.end_content.map(|e| e.build(&id, "end")).transpose()?;
                    DropdownMenuItem::new(p.label)
                        .variant(p.variant.0)
                        .disabled(p.is_disabled)
                        .when_some(p.description, DropdownMenuItem::description)
                        .when_some(p.icon, |item, name| item.icon_named(&name))
                        .when_some(p.href, DropdownMenuItem::href)
                        .when_some(end, DropdownMenuItem::end_content)
                        .when_some(p.has_close_on_select, DropdownMenuItem::close_on_select)
                        .into()
                }
                "DropdownMenuCheckboxItem" => {
                    no_children(&child)?;
                    let p: DropdownMenuCheckboxItemProps = parse(child.props).map_err(at)?;
                    let end = p.end_content.map(|e| e.build(&id, "end")).transpose()?;
                    DropdownMenuCheckboxItem::new(p.label)
                        .checked(p.value)
                        .disabled(p.is_disabled)
                        .when_some(p.description, DropdownMenuCheckboxItem::description)
                        .when_some(p.icon, |item, name| item.icon_named(&name))
                        .when_some(end, DropdownMenuCheckboxItem::end_content)
                        .when_some(
                            p.has_close_on_select,
                            DropdownMenuCheckboxItem::close_on_select,
                        )
                        .into()
                }
                "DropdownMenuRadioGroup" => {
                    let p: DropdownMenuRadioGroupProps = parse(child.props).map_err(at)?;
                    let mut group = DropdownMenuRadioGroup::new(p.label)
                        .when_some(p.value, DropdownMenuRadioGroup::value)
                        .when(p.on_change == Some(true), |group| {
                            group.on_change(|_, _, _| {})
                        })
                        .when_some(
                            p.has_close_on_select,
                            DropdownMenuRadioGroup::close_on_select,
                        );
                    let items = Children {
                        value: child.children,
                        used: false,
                    }
                    .components()?;
                    for (j, item) in items.into_iter().enumerate() {
                        if menu_row(item.component) != "DropdownMenuRadioItem" {
                            return Err(format!(
                                "a DropdownMenuRadioGroup child must be a DropdownMenuRadioItem, got {}",
                                item.component
                            ));
                        }
                        no_children(&item)?;
                        let p: DropdownMenuRadioItemProps = parse(item.props)
                            .map_err(|e| format!("DropdownMenuRadioItem: {e}"))?;
                        let item_id = ElementId::Name(format!("{id}-{j}").into());
                        let end = p.end_content.map(|e| e.build(&item_id, "end")).transpose()?;
                        group = group.child(
                            DropdownMenuRadioItem::new(p.value, p.label)
                                .disabled(p.is_disabled)
                                .when_some(p.description, DropdownMenuRadioItem::description)
                                .when_some(p.icon, |item, name| item.icon_named(&name))
                                .when_some(end, DropdownMenuRadioItem::end_content),
                        );
                    }
                    group.into()
                }
                "DropdownMenuGroup" => {
                    let p: DropdownMenuGroupProps = parse(child.props).map_err(at)?;
                    let rows = Children {
                        value: child.children,
                        used: false,
                    }
                    .components()?;
                    DropdownMenuGroup::new()
                        .when_some(p.title, DropdownMenuGroup::title)
                        .children(menu_entries(rows, &id)?)
                        .into()
                }
                "DropdownMenuSubMenu" => {
                    let p: DropdownMenuSubMenuProps = parse(child.props).map_err(at)?;
                    let rows = Children {
                        value: child.children,
                        used: false,
                    }
                    .components()?;
                    let header = p.header.map(|e| e.build(&id, "header")).transpose()?;
                    let footer = p.footer.map(|e| e.build(&id, "footer")).transpose()?;
                    let ms = std::time::Duration::from_millis;
                    DropdownMenuSubMenu::new(p.label)
                        .disabled(p.is_disabled)
                        .has_spinner(p.has_spinner)
                        .presentation(p.presentation.0)
                        .when_some(p.description, DropdownMenuSubMenu::description)
                        .when_some(p.icon, |item, name| item.icon_named(&name))
                        .when_some(p.menu_width, |sub, width| sub.menu_width(px(width)))
                        .when(p.on_open_change == Some(true), |sub| {
                            sub.on_open_change(|_, _, _| {})
                        })
                        .when_some(p.delay, |sub, delay| sub.delay(ms(delay)))
                        .when_some(p.hide_delay, |sub, delay| sub.hide_delay(ms(delay)))
                        .when_some(header, DropdownMenuSubMenu::header)
                        .when_some(footer, DropdownMenuSubMenu::footer)
                        .children(menu_entries(rows, &id)?)
                        .into()
                }
                "DropdownMenuDivider" => {
                    no_children(&child)?;
                    let _: DropdownMenuDividerProps = parse(child.props).map_err(at)?;
                    DropdownMenuDivider::new().into()
                }
                other => return Err(format!("a DropdownMenu child cannot be a {other}")),
            })
        })
        .collect()
}
/// Option fields matching Astryx's `SelectorOption` component, for
/// `docs/coverage.md`.
#[cfg(test)]
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[expect(dead_code, reason = "read by the coverage test")]
struct SelectorOptionComponentProps {
    label: String,
    description: Option<String>,
    icon: Option<String>,
    #[serde(default)]
    layout: Astryx<SelectorOptionLayout>,
    end_content: Option<ElementProp>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct SelectorOptionObjectProps {
    value: String,
    label: String,
    description: Option<String>,
    #[serde(default)]
    disabled: bool,
    icon: Option<String>,
    layout: Option<Astryx<SelectorOptionLayout>>,
    end_content: Option<ElementProp>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct SelectorSectionProps {
    #[serde(rename = "type")]
    kind: String,
    title: Option<String>,
    options: Vec<SelectorOptionItem>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SelectorDividerProps {
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum SelectorOptionItem {
    String(String),
    Divider(SelectorDividerProps),
    Section(SelectorSectionProps),
    Object(SelectorOptionObjectProps),
}

fn selector_option_from_object(
    o: SelectorOptionObjectProps,
    parent: &ElementId,
    index: usize,
) -> Result<SelectorOption, String> {
    let mut opt = SelectorOption::new(o.value, o.label)
        .disabled(o.disabled)
        .when_some(o.description, SelectorOption::description)
        .when_some(o.layout, |opt, l| opt.layout(l.0));
    if let Some(name) = o.icon {
        opt = opt.icon_named(&name);
    }
    if let Some(end) = o.end_content {
        opt = opt.end_content(end.build(parent, &format!("end-{index}"))?);
    }
    Ok(opt)
}

fn selector_entries(
    items: Vec<SelectorOptionItem>,
    parent: &ElementId,
) -> Result<Vec<SelectorEntry>, String> {
    let mut out = Vec::with_capacity(items.len());
    for (i, item) in items.into_iter().enumerate() {
        match item {
            SelectorOptionItem::String(s) => {
                out.push(SelectorEntry::Option(SelectorOption::from(s)))
            }
            SelectorOptionItem::Divider(d) => {
                if d.kind != "divider" {
                    return Err(format!("unknown selector entry type `{}`", d.kind));
                }
                out.push(SelectorEntry::Divider);
            }
            SelectorOptionItem::Section(sec) => {
                if sec.kind != "section" {
                    return Err(format!("unknown selector entry type `{}`", sec.kind));
                }
                let mut opts = Vec::with_capacity(sec.options.len());
                for (j, sub) in sec.options.into_iter().enumerate() {
                    match sub {
                        SelectorOptionItem::String(s) => opts.push(SelectorOption::from(s)),
                        SelectorOptionItem::Object(o) => {
                            opts.push(selector_option_from_object(o, parent, i * 100 + j)?);
                        }
                        _ => return Err("nested section or divider in selector section".into()),
                    }
                }
                let section = SelectorSection::new()
                    .when_some(sec.title, SelectorSection::title)
                    .options(opts);
                out.push(SelectorEntry::Section(section));
            }
            SelectorOptionItem::Object(o) => {
                out.push(SelectorEntry::Option(selector_option_from_object(
                    o, parent, i,
                )?));
            }
        }
    }
    Ok(out)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct SelectorProps {
    label: String,
    options: Vec<SelectorOptionItem>,
    value: Option<String>,
    /// Astryx accepts a handler; the harness passes a no-op for `true`.
    on_change: Option<bool>,
    #[serde(default)]
    has_clear: bool,
    #[serde(default)]
    has_search: bool,
    search_placeholder: Option<String>,
    empty_text: Option<String>,
    empty_search_text: Option<String>,
    placeholder: Option<String>,
    size: Option<Astryx<ElementSize>>,
    #[serde(default)]
    variant: Astryx<SelectorVariant>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    is_read_only: bool,
    #[serde(default)]
    is_label_hidden: bool,
    description: Option<String>,
    label_tooltip: Option<String>,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    status: Option<StatusProps>,
    status_variant: Option<Astryx<FieldStatusVariant>>,
    start_icon: Option<String>,
    disabled_message: Option<String>,
    #[serde(default)]
    indicator_position: Astryx<SelectorIndicatorPosition>,
    /// Written as the element it returns, as `TransferList`'s.
    render_option: Option<Value>,
    render_value: Option<Value>,
    placement: Option<Astryx<PopoverPlacement>>,
    #[serde(default)]
    is_default_open: bool,
    width: Option<f32>,
    #[serde(default)]
    is_loading: bool,
}

fn selector(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: SelectorProps = parse(props)?;
    let _ = p.on_change;
    let entries = selector_entries(p.options, &id)?;
    let drawn_option = render_option(p.render_option, &id, SelectorOption::label)?;
    let drawn_value = render_option(p.render_value, &id, SelectorOption::label)?;
    Ok(Selector::new(id, p.label)
        .when_some(drawn_option, Selector::render_option)
        .when_some(drawn_value, Selector::render_value)
        .when_some(p.label_tooltip, Selector::label_tooltip)
        .options(entries)
        .when_some(p.value, Selector::value)
        .has_clear(p.has_clear)
        .has_search(p.has_search)
        .when_some(p.search_placeholder, Selector::search_placeholder)
        .when_some(p.empty_text, Selector::empty_text)
        .when_some(p.empty_search_text, Selector::empty_search_text)
        .when_some(p.placeholder, Selector::placeholder)
        .when_some(p.size, |sel, size| sel.size(size.0))
        .variant(p.variant.0)
        .disabled(p.is_disabled)
        .read_only(p.is_read_only)
        .label_hidden(p.is_label_hidden)
        .when_some(p.description, Selector::description)
        .optional(p.is_optional)
        .required(p.is_required)
        .when_some(p.status, |sel, status| sel.status(status.status()))
        .when_some(p.status_variant, |sel, v| sel.status_variant(v.0))
        .when_some(p.start_icon, |sel, name| sel.start_icon_named(&name))
        .when_some(p.disabled_message, Selector::disabled_message)
        .indicator_position(p.indicator_position.0)
        .when_some(p.placement, |sel, pl| sel.placement(pl.0))
        .default_open(p.is_default_open)
        .when_some(p.width, |sel, w| sel.width(px(w)))
        .loading(p.is_loading)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct MultiSelectorProps {
    label: String,
    options: Vec<SelectorOptionItem>,
    value: Vec<String>,
    /// Astryx requires a handler; the harness always passes a no-op.
    on_change: Option<bool>,
    #[serde(default)]
    has_clear: bool,
    #[serde(default)]
    trigger_display: Astryx<MultiSelectorTriggerDisplay>,
    /// Written as a template: `{count}` takes the number of items.
    format_value: Option<String>,
    max_badges: Option<usize>,
    #[serde(default)]
    has_select_all: bool,
    select_all_label: Option<String>,
    #[serde(default)]
    has_search: bool,
    search_placeholder: Option<String>,
    empty_text: Option<String>,
    empty_search_text: Option<String>,
    #[serde(default)]
    has_create: bool,
    placeholder: Option<String>,
    size: Option<Astryx<ElementSize>>,
    #[serde(default)]
    variant: Astryx<SelectorVariant>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    is_read_only: bool,
    #[serde(default)]
    is_label_hidden: bool,
    description: Option<String>,
    label_tooltip: Option<String>,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    status: Option<StatusProps>,
    status_variant: Option<Astryx<FieldStatusVariant>>,
    start_icon: Option<String>,
    disabled_message: Option<String>,
    indicator_position: Option<Astryx<SelectorIndicatorPosition>>,
    /// Written as the element it returns, as `TransferList`'s.
    render_option: Option<Value>,
    /// Written as the element it returns.
    render_trigger: Option<ElementProp>,
    #[serde(default)]
    is_default_open: bool,
    width: Option<f32>,
    #[serde(default)]
    is_loading: bool,
}

fn multi_selector(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: MultiSelectorProps = parse(props)?;
    let _ = p.on_change;
    let entries = selector_entries(p.options, &id)?;
    let drawn_option = render_option(p.render_option, &id, SelectorOption::label)?;
    let trigger = p
        .render_trigger
        .map(|trigger| trigger.build(&id, "opener"))
        .transpose()?;
    Ok(MultiSelector::new(id, p.label)
        .when_some(drawn_option, MultiSelector::render_option)
        .when_some(trigger, |sel, trigger| {
            sel.render_trigger(move |_, _, _| trigger)
        })
        .options(entries)
        .value(p.value)
        .has_clear(p.has_clear)
        .trigger_display(p.trigger_display.0)
        .when_some(p.format_value, |sel, template| {
            sel.format_value(move |items| {
                template.replace("{count}", &items.len().to_string()).into()
            })
        })
        .when_some(p.max_badges, MultiSelector::max_badges)
        .has_select_all(p.has_select_all)
        .when_some(p.select_all_label, MultiSelector::select_all_label)
        .has_search(p.has_search)
        .when_some(p.search_placeholder, MultiSelector::search_placeholder)
        .when_some(p.empty_text, MultiSelector::empty_text)
        .when_some(p.empty_search_text, MultiSelector::empty_search_text)
        .has_create(p.has_create)
        .when_some(p.placeholder, MultiSelector::placeholder)
        .when_some(p.size, |sel, size| sel.size(size.0))
        .variant(p.variant.0)
        .disabled(p.is_disabled)
        .read_only(p.is_read_only)
        .label_hidden(p.is_label_hidden)
        .when_some(p.description, MultiSelector::description)
        .when_some(p.label_tooltip, MultiSelector::label_tooltip)
        .optional(p.is_optional)
        .required(p.is_required)
        .when_some(p.status, |sel, status| sel.status(status.status()))
        .when_some(p.status_variant, |sel, v| sel.status_variant(v.0))
        .when_some(p.start_icon, |sel, name| sel.start_icon_named(&name))
        .when_some(p.disabled_message, MultiSelector::disabled_message)
        .when_some(p.indicator_position, |sel, v| sel.indicator_position(v.0))
        .default_open(p.is_default_open)
        .when_some(p.width, |sel, w| sel.width(px(w)))
        .loading(p.is_loading)
        .into_any_element())
}

/// Astryx's `handleRef` as a case writes it: what it asks of the selector
/// once it has mounted.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum SelectorHandleRef {
    Open,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ComplexSelectorProps {
    label: String,
    /// Handed to the content, which a case writes without it.
    value: Option<String>,
    trigger_label: Option<String>,
    placeholder: Option<String>,
    #[serde(default)]
    is_label_hidden: bool,
    description: Option<String>,
    label_tooltip: Option<String>,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    #[serde(default)]
    is_disabled: bool,
    disabled_message: Option<String>,
    #[serde(default)]
    is_loading: bool,
    status: Option<StatusProps>,
    status_variant: Option<Astryx<FieldStatusVariant>>,
    #[serde(default)]
    size: Astryx<ElementSize>,
    #[serde(default)]
    variant: Astryx<SelectorVariant>,
    start_icon: Option<String>,
    width: Option<f32>,
    #[serde(default)]
    placement: Astryx<PopoverPlacement>,
    #[serde(default)]
    alignment: Astryx<PopoverAlignment>,
    handle_ref: Option<SelectorHandleRef>,
}

fn complex_selector(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ComplexSelectorProps = parse(props)?;
    let _ = p.value;
    let content = children.elements(&ElementId::Name(format!("{id}-content").into()))?;
    Ok(ComplexSelector::new(id, p.label)
        .when_some(p.trigger_label, ComplexSelector::trigger_label)
        .when_some(p.placeholder, ComplexSelector::placeholder)
        .label_hidden(p.is_label_hidden)
        .when_some(p.description, ComplexSelector::description)
        .when_some(p.label_tooltip, ComplexSelector::label_tooltip)
        .optional(p.is_optional)
        .required(p.is_required)
        .disabled(p.is_disabled)
        .when_some(p.disabled_message, ComplexSelector::disabled_message)
        .loading(p.is_loading)
        .when_some(p.status, |sel, status| sel.status(status.status()))
        .when_some(p.status_variant, |sel, v| sel.status_variant(v.0))
        .size(p.size.0)
        .variant(p.variant.0)
        .when_some(p.start_icon, |sel, name| sel.start_icon_named(&name))
        .when_some(p.width, |sel, w| sel.width(px(w)))
        .placement(p.placement.0)
        .alignment(p.alignment.0)
        .default_open(matches!(p.handle_ref, Some(SelectorHandleRef::Open)))
        // A control keeps its own width, as in a browser's block.
        .content(move |_, _, _| HStack::new().children(content))
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct InfoTipProps {
    content: String,
    label: Option<String>,
    size: Option<Astryx<InfoTipSize>>,
}

fn info_tip(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: InfoTipProps = parse(props)?;
    Ok(InfoTip::new(id, p.content)
        .when_some(p.label, InfoTip::label)
        .when_some(p.size, |tip, size| tip.size(size.0))
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TooltipProps {
    content: Value,
    placement: Option<Astryx<PopoverPlacement>>,
    alignment: Option<Astryx<PopoverAlignment>>,
    is_open: Option<bool>,
    has_hover_indication: Option<bool>,
    focus_trigger: Option<Astryx<TooltipFocusTrigger>>,
}

fn tooltip(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TooltipProps = parse(props)?;
    let tooltip = if let Some(Value::String(text)) = children.value {
        children.used = true;
        Tooltip::text(id.clone(), text.clone())
    } else {
        let mut trigger = children.elements(&id)?;
        match (trigger.pop(), trigger.is_empty()) {
            (Some(trigger), true) => Tooltip::new(id.clone(), trigger),
            _ => return Err("children must be text or one trigger component".into()),
        }
    };
    let tooltip = match &p.content {
        Value::String(text) => tooltip.content(text.clone()),
        content => {
            let content_id = ElementId::Name(format!("{id}-content").into());
            let mut content = Children {
                value: Some(content),
                used: false,
            }
            .elements(&content_id)
            .map_err(|e| format!("content: {e}"))?;
            match (content.pop(), content.is_empty()) {
                (Some(content), true) => tooltip.content(content),
                _ => return Err("content must be text or one component".into()),
            }
        }
    };
    Ok(tooltip
        .when_some(p.placement, |tooltip, placement| {
            tooltip.placement(placement.0)
        })
        .when_some(p.alignment, |tooltip, alignment| {
            tooltip.alignment(alignment.0)
        })
        .when_some(p.is_open, Tooltip::open)
        .when_some(p.has_hover_indication, Tooltip::hover_indication)
        .when_some(p.focus_trigger, |tooltip, focus_trigger| {
            tooltip.focus_trigger(focus_trigger.0)
        })
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct HoverCardProps {
    content: Value,
    placement: Option<Astryx<PopoverPlacement>>,
    alignment: Option<Astryx<PopoverAlignment>>,
    is_open: Option<bool>,
    has_hover_indication: Option<bool>,
    focus_trigger: Option<Astryx<TooltipFocusTrigger>>,
}

fn hover_card(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: HoverCardProps = parse(props)?;
    let card = if let Some(Value::String(text)) = children.value {
        children.used = true;
        HoverCard::text(id.clone(), text.clone())
    } else {
        let mut trigger = children.elements(&id)?;
        match (trigger.pop(), trigger.is_empty()) {
            (Some(trigger), true) => HoverCard::new(id.clone(), trigger),
            _ => return Err("children must be text or one trigger component".into()),
        }
    };
    let card = match &p.content {
        Value::String(text) => card.content(text.clone()),
        content => {
            let content_id = ElementId::Name(format!("{id}-content").into());
            let mut content = Children {
                value: Some(content),
                used: false,
            }
            .elements(&content_id)
            .map_err(|e| format!("content: {e}"))?;
            match (content.pop(), content.is_empty()) {
                (Some(content), true) => card.content(content),
                _ => return Err("content must be text or one component".into()),
            }
        }
    };
    Ok(card
        .when_some(p.placement, |card, placement| card.placement(placement.0))
        .when_some(p.alignment, |card, alignment| card.alignment(alignment.0))
        .when_some(p.is_open, HoverCard::open)
        .when_some(p.has_hover_indication, HoverCard::hover_indication)
        .when_some(p.focus_trigger, |card, focus_trigger| {
            card.focus_trigger(focus_trigger.0)
        })
        .into_any_element())
}
/// A divider fills its parent, which a case shrinks to fit; `style` gives
/// it a size, as a page would. A Layout takes the same.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DividerStyle {
    width: Option<f32>,
    height: Option<f32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct DividerProps {
    orientation: Option<Astryx<Axis>>,
    #[serde(default)]
    variant: Astryx<DividerVariant>,
    label: Option<String>,
    #[serde(default)]
    is_full_bleed: bool,
    style: Option<DividerStyle>,
}

fn divider(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    _: ElementId,
) -> Result<AnyElement, String> {
    let p: DividerProps = parse(props)?;
    let divider = match p.orientation.map_or(Axis::Horizontal, |o| o.0) {
        Axis::Horizontal => Divider::horizontal(),
        Axis::Vertical => Divider::vertical(),
    };
    let style = p.style.unwrap_or(DividerStyle {
        width: None,
        height: None,
    });
    Ok(divider
        .variant(p.variant.0)
        .when_some(p.label, Divider::label)
        .full_bleed(p.is_full_bleed)
        .when_some(style.width, |d, width| d.w(px(width)))
        .when_some(style.height, |d, height| d.h(px(height)))
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ElementOrListProp {
    One(ElementProp),
    Many(Vec<ElementProp>),
}

impl ElementOrListProp {
    fn build(&self, parent: &ElementId, name: &str) -> Result<Vec<AnyElement>, String> {
        match self {
            Self::One(one) => Ok(vec![one.build(parent, name)?]),
            Self::Many(many) => many
                .iter()
                .enumerate()
                .map(|(i, el)| el.build(parent, &format!("{name}-{i}")))
                .collect(),
        }
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum IconProp {
    Name(String),
    Element(ElementProp),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct SideNavCollapsibleConfig {
    default_is_collapsed: Option<bool>,
    is_collapsed: Option<bool>,
    has_button: Option<bool>,
    button_label: Option<String>,
    on_collapsed_change: Option<bool>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum SideNavCollapsibleProp {
    Bool(bool),
    Config(SideNavCollapsibleConfig),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct SideNavResizableConfig {
    default_width: Option<f32>,
    min_width: Option<f32>,
    max_width: Option<f32>,
    default_is_collapsed: Option<bool>,
    is_collapsed: Option<bool>,
    on_width_change: Option<bool>,
    on_collapse_change: Option<bool>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum SideNavResizableProp {
    Bool(bool),
    Config(SideNavResizableConfig),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct AppShellProps {
    #[serde(default)]
    variant: Astryx<AppShellVariant>,
    banner: Option<ElementProp>,
    top_nav: Option<ElementProp>,
    side_nav: Option<ElementProp>,
    content_padding: Option<Step>,
    mobile_nav: Option<ShellMobileNav>,
    style: ShellStyle,
}

/// A shell fills the window: a case gives it a size.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ShellStyle {
    width: Option<f32>,
    height: Option<f32>,
    /// Places what Astryx fixes to the window, the skip link, in the shell
    /// instead, where GPUI draws it.
    #[serde(rename = "contain")]
    _contain: Option<Containment>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Containment {
    Layout,
}

/// Astryx's `mobileNav`: `false`, or how the shell's own behaves.
#[derive(Deserialize)]
#[serde(untagged)]
enum ShellMobileNav {
    Enabled(bool),
    Config(ShellMobileNavConfig),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ShellMobileNavConfig {
    #[serde(default)]
    breakpoint: Astryx<AppShellBreakpoint>,
    is_open: Option<bool>,
    has_toggle: Option<bool>,
}

fn app_shell(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: AppShellProps = parse(props)?;
    let banner = p.banner.map(|b| b.build(&id, "banner")).transpose()?;
    // The shell builds them while it renders, past where an error can go.
    let nav = |nav: Option<ElementProp>, name: &'static str| {
        nav.map(|nav| {
            nav.build(&id, name)?;
            let id = id.clone();
            Ok::<_, String>(move |_: &mut Window, _: &mut App| {
                nav.build(&id, name).expect("it was built once already")
            })
        })
        .transpose()
    };
    let top_nav = nav(p.top_nav, "top-nav")?;
    let side_nav = nav(p.side_nav, "side-nav")?;
    let shell = match p.mobile_nav {
        None => AppShell::new(id.clone()),
        Some(ShellMobileNav::Enabled(enabled)) => AppShell::new(id.clone()).has_mobile_nav(enabled),
        Some(ShellMobileNav::Config(config)) => AppShell::new(id.clone())
            .breakpoint(config.breakpoint.0)
            .when_some(config.is_open, AppShell::mobile_nav_open)
            .when_some(config.has_toggle, AppShell::has_mobile_nav_toggle),
    };
    Ok(shell
        .variant(p.variant.0)
        .when_some(banner, AppShell::banner)
        .when_some(top_nav, AppShell::top_nav)
        .when_some(side_nav, AppShell::side_nav)
        .when_some(p.content_padding.map(|s| s.0), AppShell::content_padding)
        .when_some(p.style.width, |shell, width| shell.w(px(width)))
        .when_some(p.style.height, |shell, height| shell.h(px(height)))
        .children(children.elements(&id)?)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct SideNavProps {
    header: Option<ElementProp>,
    top_content: Option<ElementProp>,
    footer: Option<ElementProp>,
    footer_icons: Option<ElementOrListProp>,
    collapsible: Option<SideNavCollapsibleProp>,
    resizable: Option<SideNavResizableProp>,
    style: Option<DividerStyle>,
}

fn side_nav(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: SideNavProps = parse(props)?;
    let mut nav = SideNav::new(id.clone());
    if let Some(header) = p.header {
        nav = nav.header(header.build(&id, "header")?);
    }
    if let Some(top) = p.top_content {
        nav = nav.top_content(top.build(&id, "top")?);
    }
    if let Some(footer) = p.footer {
        nav = nav.footer(footer.build(&id, "footer")?);
    }
    if let Some(icons) = p.footer_icons {
        nav = nav.footer_icons(icons.build(&id, "footer-icon")?);
    }
    if let Some(collapsible) = p.collapsible {
        match collapsible {
            SideNavCollapsibleProp::Bool(enabled) => nav = nav.collapsible(enabled),
            SideNavCollapsibleProp::Config(cfg) => {
                let _ = cfg.on_collapsed_change;
                nav = nav
                    .collapsible(true)
                    .when_some(cfg.default_is_collapsed, SideNav::default_collapsed)
                    .when_some(cfg.is_collapsed, SideNav::collapsed)
                    .when_some(cfg.has_button, SideNav::has_collapse_button)
                    .when_some(cfg.button_label, SideNav::collapse_button_label);
            }
        }
    }
    if let Some(resizable) = p.resizable {
        match resizable {
            SideNavResizableProp::Bool(enabled) => nav = nav.resizable(enabled),
            SideNavResizableProp::Config(cfg) => {
                let _ = (cfg.on_width_change, cfg.on_collapse_change);
                nav = nav
                    .resizable(true)
                    .when_some(cfg.default_width, |n, w| n.default_width(px(w)))
                    .when_some(cfg.min_width, |n, w| n.min_width(px(w)))
                    .when_some(cfg.max_width, |n, w| n.max_width(px(w)))
                    .when_some(cfg.default_is_collapsed, SideNav::default_collapsed)
                    .when_some(cfg.is_collapsed, SideNav::collapsed);
            }
        }
    }
    if let Some(style) = p.style {
        nav = nav
            .when_some(style.width, |n, w| n.w(px(w)))
            .when_some(style.height, |n, h| n.h(px(h)));
    }
    Ok(nav.children(children.elements(&id)?).into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct SideNavHeadingProps {
    heading: String,
    icon: Option<ElementProp>,
    heading_href: Option<String>,
    superheading: Option<String>,
    superheading_href: Option<String>,
    subheading: Option<String>,
    subheading_href: Option<String>,
    menu: Option<ElementProp>,
    header_end_content: Option<ElementProp>,
}

fn side_nav_heading(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: SideNavHeadingProps = parse(props)?;
    let mut heading = SideNavHeading::new(id.clone(), p.heading)
        .when_some(p.heading_href, SideNavHeading::heading_href)
        .when_some(p.superheading, SideNavHeading::superheading)
        .when_some(p.superheading_href, SideNavHeading::superheading_href)
        .when_some(p.subheading, SideNavHeading::subheading)
        .when_some(p.subheading_href, SideNavHeading::subheading_href);
    if let Some(icon) = p.icon {
        // Both stay typed: the heading sets a NavIcon flush with its edge,
        // and a collapsed one draws an Icon in its menu too.
        let icon_id = ElementId::from(format!("{id}-icon"));
        heading = match icon.component.as_str() {
            "NavIcon" => heading.icon(typed_nav_icon(&icon.props, icon_id)?),
            "Icon" => heading.icon(typed_icon(&icon.props, icon_id)?),
            _ => heading.icon(icon.build(&id, "icon")?),
        };
    }
    if let Some(menu) = p.menu {
        heading = heading.menu(menu.build(&id, "menu")?);
    }
    if let Some(end) = p.header_end_content {
        heading = heading.header_end_content(end.build(&id, "end")?);
    }
    Ok(heading.into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct SideNavSectionProps {
    title: String,
    subtitle: Option<String>,
    end_content: Option<ElementProp>,
    #[serde(default)]
    is_header_hidden: bool,
}

fn side_nav_section(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: SideNavSectionProps = parse(props)?;
    let mut section = SideNavSection::new(p.title)
        .when_some(p.subtitle, SideNavSection::subtitle)
        .header_hidden(p.is_header_hidden);
    if let Some(end) = p.end_content {
        section = section.end_content(end.build(&id, "end")?);
    }
    Ok(section.children(children.elements(&id)?).into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct SideNavItemCollapsibleConfig {
    default_is_collapsed: Option<bool>,
    is_collapsed: Option<bool>,
    on_collapsed_change: Option<bool>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum SideNavItemCollapsibleProp {
    Bool(bool),
    Config(SideNavItemCollapsibleConfig),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct SideNavItemProps {
    label: String,
    icon: Option<IconProp>,
    selected_icon: Option<IconProp>,
    #[serde(default)]
    is_selected: bool,
    #[serde(default)]
    is_disabled: bool,
    href: Option<String>,
    on_click: Option<bool>,
    end_content: Option<ElementProp>,
    actions: Option<ElementOrListProp>,
    collapsible: Option<SideNavItemCollapsibleProp>,
    #[serde(default)]
    size: Astryx<ElementSize>,
}

fn side_nav_item(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: SideNavItemProps = parse(props)?;
    let mut item = SideNavItem::new(id.clone(), p.label)
        .selected(p.is_selected)
        .disabled(p.is_disabled)
        .size(p.size.0)
        .when_some(p.href, SideNavItem::href);
    if p.on_click == Some(true) {
        item = item.on_click(|_, _, _| {});
    }
    if let Some(icon) = p.icon {
        item = match icon {
            IconProp::Name(name) => item.icon_named(&name),
            IconProp::Element(el) => item.icon(el.build(&id, "icon")?),
        };
    }
    if let Some(icon) = p.selected_icon {
        item = match icon {
            IconProp::Name(name) => item.selected_icon_named(&name),
            IconProp::Element(el) => item.selected_icon(el.build(&id, "selected-icon")?),
        };
    }
    if let Some(end) = p.end_content {
        item = item.end_content(end.build(&id, "end")?);
    }
    if let Some(actions) = p.actions {
        let built = actions.build(&id, "action")?;
        if built.len() == 1 {
            item = item.actions(built.into_iter().next().unwrap());
        } else if !built.is_empty() {
            item = item.actions(gpui_asterism::div().flex().items_center().children(built));
        }
    }
    if let Some(collapsible) = p.collapsible {
        match collapsible {
            SideNavItemCollapsibleProp::Bool(enabled) => item = item.collapsible(enabled),
            SideNavItemCollapsibleProp::Config(cfg) => {
                let _ = cfg.on_collapsed_change;
                item = item
                    .collapsible(true)
                    .when_some(cfg.default_is_collapsed, SideNavItem::default_collapsed)
                    .when_some(cfg.is_collapsed, SideNavItem::collapsed);
            }
        }
    }
    Ok(item.children(children.elements(&id)?).into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct SideNavCollapseButtonProps {
    label: Option<String>,
    size: Option<Astryx<ElementSize>>,
    collapsible: Option<SideNavCollapsibleConfig>,
}

fn side_nav_collapse_button(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: SideNavCollapseButtonProps = parse(props)?;
    let mut btn = SideNavCollapseButton::new(id.clone())
        .when_some(p.label, SideNavCollapseButton::label)
        .when_some(p.size, |b, s| b.size(s.0));
    if let Some(cfg) = p.collapsible {
        let _ = (
            cfg.default_is_collapsed,
            cfg.has_button,
            cfg.button_label,
            cfg.on_collapsed_change,
        );
        btn = btn.when_some(cfg.is_collapsed, SideNavCollapseButton::collapsed);
    }
    let mut kids = children.elements(&id)?;
    if let Some(icon) = kids.pop() {
        btn = btn.icon(icon);
    }
    Ok(btn.into_any_element())
}

#[derive(Deserialize)]
#[serde(untagged)]
enum HeadingProp {
    Title(String),
    Element(ElementProp),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TopNavProps {
    heading: Option<HeadingProp>,
    start_content: Option<ElementOrListProp>,
    center_content: Option<ElementOrListProp>,
    end_content: Option<ElementOrListProp>,
    label: Option<String>,
}

fn top_nav(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TopNavProps = parse(props)?;
    let build = |content: Option<ElementOrListProp>, name| {
        content.map_or(Ok(Vec::new()), |content| content.build(&id, name))
    };
    let mut nav = TopNav::new(id.clone())
        .when_some(p.label, TopNav::label)
        .children(build(p.start_content, "start")?)
        .children(children.elements(&id)?);
    nav = match p.heading {
        None => nav,
        Some(HeadingProp::Title(title)) => nav.title(title),
        Some(HeadingProp::Element(heading)) => nav.heading(heading.build(&id, "heading")?),
    };
    for content in build(p.center_content, "center")? {
        nav = nav.center_content(content);
    }
    for content in build(p.end_content, "end")? {
        nav = nav.end_content(content);
    }
    Ok(nav.into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TopNavItemProps {
    label: String,
    icon: Option<ElementProp>,
    #[serde(default)]
    is_icon_only: bool,
    #[serde(default)]
    is_selected: bool,
    #[serde(default)]
    is_disabled: bool,
    href: Option<String>,
    on_click: Option<bool>,
    #[serde(default)]
    size: Astryx<ElementSize>,
}

fn top_nav_item(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TopNavItemProps = parse(props)?;
    let mut item = TopNavItem::new(id.clone(), p.label)
        .icon_only(p.is_icon_only)
        .selected(p.is_selected)
        .disabled(p.is_disabled)
        .size(p.size.0)
        .when_some(p.href, TopNavItem::href);
    if p.on_click == Some(true) {
        item = item.on_click(|_, _, _| {});
    }
    if let Some(icon) = p.icon {
        item = match theme_icon(&icon) {
            Some(name) => item.icon_named(name),
            None => item.icon(icon.build(&id, "icon")?),
        };
    }
    Ok(item
        .children(children.text_or_elements(&id)?)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TopNavHeadingProps {
    logo: Option<ElementProp>,
    logo_label: Option<String>,
    heading: Option<String>,
    heading_href: Option<String>,
    superheading: Option<String>,
    superheading_href: Option<String>,
    subheading: Option<String>,
    subheading_href: Option<String>,
    header_end_content: Option<ElementProp>,
    menu: Option<ElementProp>,
}

fn top_nav_heading(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TopNavHeadingProps = parse(props)?;
    let mut heading = TopNavHeading::new(id.clone())
        .when_some(p.logo_label, TopNavHeading::logo_label)
        .when_some(p.heading, TopNavHeading::heading)
        .when_some(p.heading_href, TopNavHeading::heading_href)
        .when_some(p.superheading, TopNavHeading::superheading)
        .when_some(p.superheading_href, TopNavHeading::superheading_href)
        .when_some(p.subheading, TopNavHeading::subheading)
        .when_some(p.subheading_href, TopNavHeading::subheading_href);
    if let Some(logo) = p.logo {
        // A NavIcon stays typed: the heading sets it flush with its edge.
        heading = if logo.component == "NavIcon" {
            heading.logo(typed_nav_icon(&logo.props, format!("{id}-logo").into())?)
        } else {
            heading.logo(logo.build(&id, "logo")?)
        };
    }
    if let Some(end) = p.header_end_content {
        heading = heading.header_end_content(end.build(&id, "end")?);
    }
    if let Some(menu) = p.menu {
        heading = heading.menu(menu.build(&id, "menu")?);
    }
    Ok(heading.into_any_element())
}

/// The name of one of the theme's own icons, where `icon` is Astryx's `Icon`
/// showing one.
fn theme_icon(icon: &ElementProp) -> Option<&str> {
    match (icon.component.as_str(), icon.props.get("icon")) {
        ("Icon", Some(Value::String(name))) => Some(name),
        _ => None,
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TopNavMenuItemProp {
    title: String,
    description: Option<String>,
    icon: Option<ElementProp>,
    href: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TopNavMenuProps {
    label: String,
    items: Vec<TopNavMenuItemProp>,
    delay: Option<u64>,
    hide_delay: Option<u64>,
}

fn top_nav_menu(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TopNavMenuProps = parse(props)?;
    let ms = std::time::Duration::from_millis;
    let mut menu = TopNavMenu::new(id.clone(), p.label)
        .when_some(p.delay, |menu, delay| menu.delay(ms(delay)))
        .when_some(p.hide_delay, |menu, delay| menu.hide_delay(ms(delay)));
    for (i, item) in p.items.into_iter().enumerate() {
        let mut row = TopNavMenuItem::new(item.title)
            .when_some(item.description, TopNavMenuItem::description)
            .when_some(item.href, TopNavMenuItem::href);
        if let Some(icon) = item.icon {
            row = match theme_icon(&icon) {
                Some(name) => row.icon_named(name),
                None => row.icon(icon.build(&id, &format!("icon-{i}"))?),
            };
        }
        menu = menu.item(row);
    }
    Ok(menu.into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TopNavMegaMenuProps {
    label: String,
    items: Option<ElementOrListProp>,
    featured: Option<ElementProp>,
    delay: Option<u64>,
    hide_delay: Option<u64>,
    on_open_change: Option<bool>,
}

fn top_nav_mega_menu(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TopNavMegaMenuProps = parse(props)?;
    let ms = std::time::Duration::from_millis;
    let items = p
        .items
        .map_or(Ok(Vec::new()), |items| items.build(&id, "item"))?;
    let featured = p.featured.map(|f| f.build(&id, "featured")).transpose()?;
    Ok(TopNavMegaMenu::new(id, p.label)
        .children(items)
        .when_some(featured, TopNavMegaMenu::featured)
        .when_some(p.delay, |menu, delay| menu.delay(ms(delay)))
        .when_some(p.hide_delay, |menu, delay| menu.hide_delay(ms(delay)))
        .when(p.on_open_change == Some(true), |menu| {
            menu.on_open_change(|_, _, _| {})
        })
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TopNavMegaMenuItemProps {
    title: String,
    description: Option<String>,
    icon: Option<ElementProp>,
    href: Option<String>,
    on_click: Option<bool>,
    has_close_on_select: Option<bool>,
}

fn top_nav_mega_menu_item(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TopNavMegaMenuItemProps = parse(props)?;
    let mut item = TopNavMegaMenuItem::new(id.clone(), p.title)
        .when_some(p.description, TopNavMegaMenuItem::description)
        .when_some(p.href, TopNavMegaMenuItem::href)
        .when_some(p.has_close_on_select, TopNavMegaMenuItem::close_on_select)
        .when(p.on_click == Some(true), |item| item.on_click(|_, _, _| {}));
    if let Some(icon) = p.icon {
        item = match theme_icon(&icon) {
            Some(name) => item.icon_named(name),
            None => item.icon(icon.build(&id, "icon")?),
        };
    }
    Ok(item.into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TopNavMegaMenuFeaturedCardProps {
    title: String,
    description: Option<String>,
    /// An SVG in a `data:` URL, which needs no server on either side.
    image: Option<String>,
    image_alt: Option<String>,
    link_label: Option<String>,
    link_href: Option<String>,
}

fn top_nav_mega_menu_featured_card(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TopNavMegaMenuFeaturedCardProps = parse(props)?;
    let mut card = TopNavMegaMenuFeaturedCard::new(id.clone(), p.title)
        .when_some(p.description, TopNavMegaMenuFeaturedCard::description)
        .when_some(p.image_alt, TopNavMegaMenuFeaturedCard::image_alt);
    if let Some(image) = p.image {
        card = card.image(svg_image(&image)?);
    }
    if let (Some(label), Some(href)) = (p.link_label, p.link_href) {
        card = card.link(label, href);
    }
    Ok(card.children(children.elements(&id)?).into_any_element())
}

#[derive(Deserialize)]
#[serde(untagged)]
enum SliderValueProp {
    Single(f32),
    Range([f32; 2]),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SliderMarkProp {
    value: f32,
    label: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct SliderProps {
    label: String,
    value: SliderValueProp,
    min: Option<f32>,
    max: Option<f32>,
    step: Option<f32>,
    orientation: Option<Astryx<Axis>>,
    #[serde(default)]
    value_display: Astryx<SliderValueDisplay>,
    marks: Option<Vec<SliderMarkProp>>,
    min_steps_between_thumbs: Option<u32>,
    #[serde(default)]
    is_disabled: bool,
    disabled_message: Option<String>,
    description: Option<String>,
    label_tooltip: Option<String>,
    #[serde(default)]
    is_label_hidden: bool,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    status: Option<StatusProps>,
    width: Option<f32>,
}

fn slider(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: SliderProps = parse(props)?;
    let value = match p.value {
        SliderValueProp::Single(v) => SliderValue::Single(v),
        SliderValueProp::Range([start, end]) => SliderValue::Range(start, end),
    };
    let marks = p.marks.map(|list| {
        list.into_iter()
            .map(|m| {
                let mark = SliderMark::new(m.value);
                match m.label {
                    Some(label) => mark.label(label),
                    None => mark,
                }
            })
            .collect::<Vec<_>>()
    });
    Ok(Slider::new(id, p.label)
        .value(value)
        .when_some(p.label_tooltip, Slider::label_tooltip)
        .when_some(p.min, Slider::min)
        .when_some(p.max, Slider::max)
        .when_some(p.step, Slider::step)
        .when_some(p.orientation, |s, o| s.orientation(o.0))
        .value_display(p.value_display.0)
        .when_some(marks, Slider::marks)
        .when_some(p.min_steps_between_thumbs, Slider::min_steps_between_thumbs)
        .disabled(p.is_disabled)
        .when_some(p.disabled_message, Slider::disabled_message)
        .when_some(p.description, Slider::description)
        .label_hidden(p.is_label_hidden)
        .optional(p.is_optional)
        .required(p.is_required)
        .when_some(p.status, |s, st| s.status(st.status()))
        .when_some(p.width, |s, width| s.width(px(width)))
        .into_any_element())
}

/// The frame a ResizeHandle case lays its pane, handle and the rest out
/// in, as `ResizeHandleCase` in tools/parity-web/harness.jsx does.
const RESIZE_FRAME: [f32; 2] = [240.0, 120.0];

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ResizeHandleProps {
    direction: Option<Astryx<Axis>>,
    position: Option<Astryx<ResizeHandlePosition>>,
    #[serde(default)]
    is_reversed: bool,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    has_divider: bool,
    is_always_visible: Option<bool>,
    pill_placement: Option<Astryx<PillPlacement>>,
    label: Option<String>,
    resizable: ResizableProp,
}

/// `useResizable`'s options, which the harness passes to the hook.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ResizableProp {
    default_size: Option<f32>,
    min_size: Option<f32>,
    max_size: Option<f32>,
    #[serde(default)]
    collapsible: bool,
    collapsed_size: Option<f32>,
    snaps: Option<Vec<f32>>,
    #[serde(default)]
    default_is_collapsed: bool,
}

fn resize_handle(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let props: ResizeHandleProps = parse(props)?;
    Ok(ResizeHandleCase { id, props }.into_any_element())
}

/// A pane, its handle and the rest of the frame, keeping the region's state
/// as `useResizable` does, so keys and drags move the handle.
struct ResizeHandleCase {
    id: ElementId,
    props: ResizeHandleProps,
}

impl IntoElement for ResizeHandleCase {
    type Element = ViewElement<Self>;

    fn into_element(self) -> Self::Element {
        ViewElement::new(self)
    }
}

impl RenderOnce for ResizeHandleCase {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.props;
        let r = &p.resizable;
        let initial =
            ResizableState::new(r.default_size.unwrap_or(250.0)).collapsed(r.default_is_collapsed);
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| initial);
        let kept = state.clone();
        let mut region = Resizable::new(self.id, *state.read(cx))
            .collapsible(r.collapsible)
            .snaps(r.snaps.clone().unwrap_or_default())
            .on_change(move |next, _, cx| {
                kept.update(cx, |s, cx| {
                    *s = *next;
                    cx.notify();
                });
            });
        if let Some(min) = r.min_size {
            region = region.min_size(min);
        }
        if let Some(max) = r.max_size {
            region = region.max_size(max);
        }
        if let Some(collapsed) = r.collapsed_size {
            region = region.collapsed_size(collapsed);
        }
        let direction = p.direction.map_or(Axis::Horizontal, |d| d.0);
        let horizontal = direction == Axis::Horizontal;
        let overlay = p
            .position
            .is_some_and(|position| position.0 == ResizeHandlePosition::Overlay);
        let handle = ResizeHandle::new(&region)
            .direction(direction)
            .when_some(p.position, |h, position| h.position(position.0))
            .reversed(p.is_reversed)
            .disabled(p.is_disabled)
            .has_divider(p.has_divider)
            .when_some(p.is_always_visible, ResizeHandle::always_visible)
            .when_some(p.pill_placement, |h, side| h.pill_placement(side.0))
            .when_some(p.label, ResizeHandle::label);
        let size = px(region.size());
        let handle = Some(handle.into_any_element());
        let (inside, beside) = if overlay {
            (handle, None)
        } else {
            (None, handle)
        };
        // The frame and the pane are stacks, which turn right to left as the
        // web's boxes do; a plain `div` stays as it is.
        let pane = Stack::new()
            .relative()
            .flex_none()
            .map(|pane| {
                if horizontal {
                    pane.w(size).h_full()
                } else {
                    pane.h(size).w_full()
                }
            })
            .children(inside)
            .into_any_element();
        let rest = div().flex_1().min_w_0().min_h_0().into_any_element();
        let parts: Vec<AnyElement> = if p.is_reversed {
            [Some(rest), beside, Some(pane)]
                .into_iter()
                .flatten()
                .collect()
        } else {
            [Some(pane), beside, Some(rest)]
                .into_iter()
                .flatten()
                .collect()
        };
        let [width, height] = RESIZE_FRAME;
        Stack::new()
            .direction(direction)
            .w(px(width))
            .h(px(height))
            .children(parts)
    }
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum TableColumnWidthProp {
    Pixel {
        value: f32,
    },
    #[serde(rename_all = "camelCase")]
    Proportional {
        value: f32,
        min_width: Option<f32>,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TableColumnProp {
    key: String,
    header: Option<String>,
    width: Option<TableColumnWidthProp>,
    #[serde(default)]
    align: Astryx<TableColumnAlign>,
    #[serde(default)]
    sortable: bool,
    resizable: Option<bool>,
    /// The `useTableFiltering` field this column filters on.
    filter: Option<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum TableEmptyStateProp {
    Bool(bool),
    Element(ElementProp),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TableSortEntryProp {
    sort_key: String,
    direction: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TableSortablePluginProp {
    #[serde(default)]
    sort: Vec<TableSortEntryProp>,
    #[serde(default)]
    multi_sort: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TableSelectionPluginProp {
    #[serde(default)]
    selected_keys: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TableExpansionPluginProp {
    #[serde(default)]
    expanded_keys: Vec<String>,
    detail_key: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TableRowStatusPluginProp {
    status_key: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TablePluginsProp {
    sortable: Option<TableSortablePluginProp>,
    selection: Option<TableSelectionPluginProp>,
    row_expansion: Option<TableExpansionPluginProp>,
    row_status: Option<TableRowStatusPluginProp>,
    column_settings: Option<TableColumnSettingsPluginProp>,
    grouped_rows: Option<TableGroupedRowsPluginProp>,
    tree: Option<TableTreePluginProp>,
    infinite_scroll: Option<TableInfiniteScrollPluginProp>,
    column_resize: Option<TableColumnResizePluginProp>,
    sticky_columns: Option<TableStickyColumnsPluginProp>,
    pagination: Option<TablePaginationPluginProp>,
    filtering: Option<TableFilteringPluginProp>,
}

/// `useTableFiltering`'s config: `filters` by column key, and `fields`
/// for its `searchConfig`, each field's one operator value by field key;
/// `onFilterChange` is implied.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TableFilteringPluginProp {
    #[serde(default)]
    filters: std::collections::BTreeMap<String, Value>,
    #[serde(default)]
    variant: Astryx<TableFilterVariant>,
    #[serde(default)]
    fields: std::collections::BTreeMap<String, TableFilterFieldProp>,
}

/// A PowerSearch operator value: the kinds of filter Table ports.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum TableFilterFieldProp {
    String,
    #[serde(rename_all = "camelCase")]
    Integer {
        min_value: Option<f64>,
        max_value: Option<f64>,
    },
    #[serde(rename_all = "camelCase")]
    Float {
        min_value: Option<f64>,
        max_value: Option<f64>,
    },
    Enum {
        values: Vec<TableFilterEnumItemProp>,
    },
    EnumList {
        values: Vec<TableFilterEnumItemProp>,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TableFilterEnumItemProp {
    value: String,
    label: String,
}

impl TableFilterFieldProp {
    fn filter(&self) -> TableFilter {
        let range = |filter: TableFilter, min: Option<f64>, max: Option<f64>| {
            let filter = match min {
                Some(min) => filter.min(min),
                None => filter,
            };
            match max {
                Some(max) => filter.max(max),
                None => filter,
            }
        };
        let pairs = |values: &[TableFilterEnumItemProp]| {
            values
                .iter()
                .map(|item| (item.value.clone(), item.label.clone()))
                .collect::<Vec<_>>()
        };
        match self {
            Self::String => TableFilter::text(),
            Self::Integer {
                min_value,
                max_value,
            } => range(TableFilter::integer(), *min_value, *max_value),
            Self::Float {
                min_value,
                max_value,
            } => range(TableFilter::float(), *min_value, *max_value),
            Self::Enum { values } => TableFilter::choice(pairs(values)),
            Self::EnumList { values } => TableFilter::choices(pairs(values)),
        }
    }
}

/// `useTablePagination`'s config; `onPageChange` and `onPageSizeChange`
/// are implied.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TablePaginationPluginProp {
    page: usize,
    total_items: Option<usize>,
    total_pages: Option<usize>,
    #[serde(default)]
    has_more: bool,
    page_size: Option<usize>,
    #[serde(default)]
    page_size_options: Vec<usize>,
    #[serde(default)]
    variant: Astryx<TablePaginationVariant>,
    #[serde(default)]
    size: Astryx<PaginationSize>,
    #[serde(default)]
    position: Astryx<TablePaginationPosition>,
    #[serde(default)]
    align: Astryx<TablePaginationAlign>,
    label: Option<String>,
}

/// `useTableStickyColumns`' config.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TableStickyColumnsPluginProp {
    #[serde(default)]
    start_keys: Vec<String>,
    #[serde(default)]
    end_keys: Vec<String>,
}

/// `useTableColumnResize`'s config; `columns` are the table's own and
/// `onColumnResizeEnd` is implied.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TableColumnResizePluginProp {
    #[serde(default)]
    column_widths: std::collections::BTreeMap<String, f32>,
    min_width: Option<f32>,
    max_width: Option<f32>,
}

/// `useTableInfiniteScroll`'s controlled state; `onLoadMore` is implied.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TableInfiniteScrollPluginProp {
    has_more: bool,
    #[serde(default)]
    is_loading: bool,
}

/// `useTableTreeState` and `useTableTreeData`'s config: rows carry their
/// children under `childrenKey`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TableTreePluginProp {
    #[serde(default)]
    expanded_ids: Vec<String>,
    children_key: Option<String>,
    #[serde(default)]
    indent: Astryx<TableTreeIndent>,
    tree_column_key: Option<String>,
    #[serde(default)]
    has_expand_all_control: bool,
    #[serde(default)]
    has_row_click_expansion: bool,
}

/// `useTableColumnSettings`'s config, the columns shown in order.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TableColumnSettingsPluginProp {
    active_column_keys: Vec<String>,
}

/// `useTableGroupedRows`'s config: `groupBy` names the field a row's
/// group is read from.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TableGroupedRowsPluginProp {
    group_by: String,
    #[serde(default)]
    collapsed_groups: Vec<String>,
    #[serde(default)]
    group_order: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TableProps {
    data: Option<Vec<Map<String, Value>>>,
    columns: Option<Vec<TableColumnProp>>,
    id_key: Option<String>,
    plugins: Option<TablePluginsProp>,
    #[serde(default)]
    density: Astryx<TableDensity>,
    #[serde(default)]
    dividers: Astryx<TableDividers>,
    #[serde(default)]
    is_striped: bool,
    #[serde(default)]
    has_hover: bool,
    #[serde(default)]
    vertical_align: Astryx<TableVerticalAlign>,
    #[serde(default)]
    text_overflow: Astryx<TableTextOverflow>,
    row_index_start: Option<usize>,
    row_count: Option<usize>,
    empty_state: Option<TableEmptyStateProp>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TableSectionProps {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TableRowProps {
    #[serde(default)]
    is_header_row: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TableCellProps {
    col_span: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TableHeaderCellProps {
    col_span: Option<usize>,
}

fn value_to_cell_text(val: Option<&Value>) -> String {
    match val {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(_) => String::new(),
    }
}

fn build_table_cell(child: Child<'_>, parent: &ElementId, idx: usize) -> Result<TableCell, String> {
    let cell_id = ElementId::Name(format!("{parent}-c{idx}").into());
    match child.component {
        "TableCell" => {
            let p: TableCellProps = parse(child.props).map_err(|e| format!("TableCell: {e}"))?;
            let mut kids = Children {
                value: child.children,
                used: false,
            };
            let cell = match kids.value {
                None => TableCell::text(""),
                Some(Value::String(s)) => TableCell::text(s.clone()),
                Some(_) => {
                    let mut els = kids.elements(&cell_id)?;
                    if els.len() == 1 {
                        TableCell::new(els.pop().unwrap())
                    } else {
                        TableCell::new(gpui_asterism::div().flex().items_center().children(els))
                    }
                }
            };
            Ok(match p.col_span {
                Some(span) => cell.col_span(span),
                None => cell,
            })
        }
        "TableHeaderCell" => {
            let p: TableHeaderCellProps =
                parse(child.props).map_err(|e| format!("TableHeaderCell: {e}"))?;
            let mut kids = Children {
                value: child.children,
                used: false,
            };
            let cell = match kids.value {
                None => TableHeaderCell::text(""),
                Some(Value::String(s)) => TableHeaderCell::text(s.clone()),
                Some(_) => {
                    let mut els = kids.elements(&cell_id)?;
                    if els.len() == 1 {
                        TableHeaderCell::new(els.pop().unwrap())
                    } else {
                        TableHeaderCell::new(
                            gpui_asterism::div().flex().items_center().children(els),
                        )
                    }
                }
            };
            Ok(TableCell::from(match p.col_span {
                Some(span) => cell.col_span(span),
                None => cell,
            }))
        }
        other => Err(format!(
            "expected TableCell or TableHeaderCell, got {other}"
        )),
    }
}

fn build_table_rows(children: Option<&Value>, parent: &ElementId) -> Result<Vec<TableRow>, String> {
    let mut kids = Children {
        value: children,
        used: false,
    };
    let rows = kids.components()?;
    let mut out = Vec::with_capacity(rows.len());
    for (i, row_child) in rows.into_iter().enumerate() {
        if row_child.component != "TableRow" {
            return Err(format!("expected TableRow, got {}", row_child.component));
        }
        let p: TableRowProps = parse(row_child.props).map_err(|e| format!("TableRow: {e}"))?;
        let row_id = ElementId::Name(format!("{parent}-r{i}").into());
        let mut cell_kids = Children {
            value: row_child.children,
            used: false,
        };
        let mut row = TableRow::new(format!("{i}")).header_row(p.is_header_row);
        for (j, cell_child) in cell_kids.components()?.into_iter().enumerate() {
            row = row.cell(build_table_cell(cell_child, &row_id, j)?);
        }
        out.push(row);
    }
    Ok(out)
}

/// Data rows, each with the rows under its `children_key` as sub-rows.
fn table_tree_rows(
    items: &[Map<String, Value>],
    build: &dyn Fn(usize, &Map<String, Value>) -> TableRow,
    children_key: Option<&str>,
) -> Vec<TableRow> {
    items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let row = build(i, item);
            let kids: Vec<Map<String, Value>> = children_key
                .and_then(|key| item.get(key))
                .and_then(Value::as_array)
                .map(|kids| {
                    kids.iter()
                        .filter_map(|kid| kid.as_object().cloned())
                        .collect()
                })
                .unwrap_or_default();
            if kids.is_empty() {
                row
            } else {
                row.sub_rows(table_tree_rows(&kids, build, children_key))
            }
        })
        .collect()
}

fn table(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TableProps = parse(props)?;
    let mut table = Table::new(id.clone())
        .density(p.density.0)
        .dividers(p.dividers.0)
        .striped(p.is_striped)
        .hover(p.has_hover)
        .vertical_align(p.vertical_align.0)
        .text_overflow(p.text_overflow.0)
        .when_some(p.row_index_start, Table::row_index_start)
        .when_some(p.row_count, Table::row_count);

    if let Some(empty_state) = p.empty_state {
        match empty_state {
            TableEmptyStateProp::Bool(false) => table = table.no_empty_state(),
            TableEmptyStateProp::Bool(true) => {}
            TableEmptyStateProp::Element(el) => {
                table = table.empty_state(el.build(&id, "empty")?);
            }
        }
    }

    let child_sections = children.components()?;
    if !child_sections.is_empty() {
        for (i, section) in child_sections.into_iter().enumerate() {
            let sec_id = ElementId::Name(format!("{id}-s{i}").into());
            let _: TableSectionProps =
                parse(section.props).map_err(|e| format!("{}: {e}", section.component))?;
            let rows = build_table_rows(section.children, &sec_id)?;
            match section.component {
                "TableHeader" => table = table.header(TableHeader::new().rows(rows)),
                "TableBody" => table = table.body(TableBody::new().rows(rows)),
                "TableFooter" => table = table.footer(TableFooter::new().rows(rows)),
                other => {
                    return Err(format!(
                        "Table child must be TableHeader, TableBody, or TableFooter, got {other}"
                    ));
                }
            }
        }
    } else {
        let plugins = p.plugins;
        let id_key = p.id_key.as_deref().unwrap_or("id");
        if let Some(ref pl) = plugins {
            if let Some(ref s) = pl.sortable {
                let entries: Vec<TableSortEntry> = s
                    .sort
                    .iter()
                    .map(|e| match e.direction.as_str() {
                        "descending" => TableSortEntry::descending(e.sort_key.clone()),
                        _ => TableSortEntry::ascending(e.sort_key.clone()),
                    })
                    .collect();
                table = table.sort(entries).multi_sort(s.multi_sort);
            }
            if pl.selection.is_some() {
                table = table.selectable(true);
            }
            if pl.row_expansion.is_some() {
                table = table.expandable(true);
            }
            if let Some(ref c) = pl.column_settings {
                table = table.active_columns(c.active_column_keys.clone());
            }
            if let Some(ref g) = pl.grouped_rows {
                table = table
                    .collapsed_groups(g.collapsed_groups.clone())
                    .group_order(g.group_order.clone());
            }
            if let Some(ref tr) = pl.tree {
                table = table
                    .expanded_tree_rows(tr.expanded_ids.clone())
                    .tree_indent(tr.indent.0)
                    .tree_row_click(tr.has_row_click_expansion)
                    .on_toggle_tree_row(|_, _, _| {})
                    .when_some(tr.tree_column_key.clone(), Table::tree_column)
                    .when(tr.has_expand_all_control, |this| {
                        this.on_expand_all_tree_rows(|_, _, _| {})
                    });
            }
            if let Some(ref r) = pl.column_resize {
                table = table
                    .column_widths(r.column_widths.clone())
                    .on_column_resize_end(|_, _, _| {})
                    .when_some(r.min_width, Table::resize_min_width)
                    .when_some(r.max_width, Table::resize_max_width);
            }
            if let Some(ref s) = pl.sticky_columns {
                table = table
                    .sticky_start_columns(s.start_keys.clone())
                    .sticky_end_columns(s.end_keys.clone());
            }
            if let Some(ref s) = pl.infinite_scroll {
                table = table
                    .has_more(s.has_more)
                    .loading_more(s.is_loading)
                    .on_load_more(|_, _, _| {});
            }
            if let Some(ref p) = pl.pagination {
                let mut pagination = TablePagination::new(p.page)
                    .has_more(p.has_more)
                    .page_size_options(p.page_size_options.iter().copied())
                    .variant(p.variant.0)
                    .size(p.size.0)
                    .position(p.position.0)
                    .align(p.align.0)
                    .on_change(|_, _, _| {})
                    .on_page_size_change(|_, _, _| {});
                if let Some(n) = p.total_items {
                    pagination = pagination.total_items(n);
                }
                if let Some(n) = p.total_pages {
                    pagination = pagination.total_pages(n);
                }
                if let Some(n) = p.page_size {
                    pagination = pagination.page_size(n);
                }
                if let Some(ref label) = p.label {
                    pagination = pagination.label(label.clone());
                }
                table = table.pagination(pagination);
            }
            if let Some(ref f) = pl.filtering {
                let filters = f
                    .filters
                    .iter()
                    .map(|(key, value)| {
                        let value = match value {
                            Value::Number(n) => TableFilterValue::Number(
                                n.as_f64().ok_or("filters: a number out of range")?,
                            ),
                            Value::String(s) => TableFilterValue::Text(s.clone().into()),
                            Value::Array(values) => TableFilterValue::Choices(
                                values
                                    .iter()
                                    .map(|v| v.as_str().map(|v| v.to_owned().into()))
                                    .collect::<Option<_>>()
                                    .ok_or_else(|| format!("filters: {key} lists a non-string"))?,
                            ),
                            other => return Err(format!("filters: {key} is {other}")),
                        };
                        Ok((key.clone(), value))
                    })
                    .collect::<Result<Vec<_>, String>>()?;
                table = table
                    .filters(filters)
                    .filter_variant(f.variant.0)
                    .on_filter_change(|_, _, _| {});
            }
        }
        let filter_fields = plugins.as_ref().and_then(|pl| pl.filtering.as_ref());
        let cols_spec = p.columns.unwrap_or_default();
        let keys: Vec<String> = cols_spec.iter().map(|c| c.key.clone()).collect();
        let columns = cols_spec
            .into_iter()
            .map(|c| -> Result<TableColumn, String> {
                let header = c.header.unwrap_or_else(|| c.key.clone());
                let mut col = TableColumn::new(c.key, header)
                    .align(c.align.0)
                    .sortable(c.sortable)
                    .resizable(c.resizable.unwrap_or(true));
                if let Some(field) = c.filter {
                    let field = filter_fields
                        .and_then(|f| f.fields.get(&field))
                        .ok_or_else(|| format!("filter: no field {field}"))?;
                    col = col.filter(field.filter());
                }
                if let Some(w) = c.width {
                    col = col.width(match w {
                        TableColumnWidthProp::Pixel { value } => ColumnWidth::pixel(value),
                        TableColumnWidthProp::Proportional { value, min_width } => {
                            match min_width {
                                Some(min) => ColumnWidth::proportional_min(value, min),
                                None => ColumnWidth::proportional(value),
                            }
                        }
                    });
                }
                Ok(col)
            })
            .collect::<Result<Vec<_>, _>>()?;
        table = table.columns(columns);
        if let Some(data) = p.data {
            let selected_keys: &[String] = plugins
                .as_ref()
                .and_then(|pl| pl.selection.as_ref())
                .map_or(&[], |s| s.selected_keys.as_slice());
            let expanded_keys: &[String] = plugins
                .as_ref()
                .and_then(|pl| pl.row_expansion.as_ref())
                .map_or(&[], |e| e.expanded_keys.as_slice());
            let detail_key = plugins
                .as_ref()
                .and_then(|pl| pl.row_expansion.as_ref())
                .and_then(|e| e.detail_key.as_deref())
                .unwrap_or("detail");
            let status_key = plugins
                .as_ref()
                .and_then(|pl| pl.row_status.as_ref())
                .map(|s| s.status_key.as_deref().unwrap_or("status"));
            let has_expansion = plugins
                .as_ref()
                .is_some_and(|pl| pl.row_expansion.is_some());
            let group_by = plugins
                .as_ref()
                .and_then(|pl| pl.grouped_rows.as_ref())
                .map(|g| g.group_by.as_str());

            let children_key = plugins
                .as_ref()
                .and_then(|pl| pl.tree.as_ref())
                .map(|tr| tr.children_key.as_deref().unwrap_or("children"));
            let build = |i: usize, item: &Map<String, Value>| {
                let row_key = item
                    .get(id_key)
                    .map(|v| value_to_cell_text(Some(v)))
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| format!("{i}"));
                let mut row = TableRow::new(row_key.clone());
                if selected_keys.iter().any(|k| k == &row_key) {
                    row = row.selected(true);
                }
                if has_expansion {
                    if expanded_keys.iter().any(|k| k == &row_key) {
                        row = row.expanded(true);
                    }
                    if let Some(detail) = item.get(detail_key).and_then(Value::as_str) {
                        row = row.detail(detail.to_owned());
                    }
                }
                if let Some(sk) = status_key
                    && let Some(st) = item.get(sk).and_then(Value::as_str)
                {
                    let parsed = match st {
                        "success" => Some(TableRowStatus::Success),
                        "warning" => Some(TableRowStatus::Warning),
                        "error" => Some(TableRowStatus::Error),
                        "info" => Some(TableRowStatus::Info),
                        "accent" => Some(TableRowStatus::Accent),
                        "neutral" => Some(TableRowStatus::Neutral),
                        _ => None,
                    };
                    if let Some(s) = parsed {
                        row = row.status(s).status_label(st.to_owned());
                    }
                }
                if let Some(field) = group_by {
                    row = row.group(value_to_cell_text(item.get(field)));
                }
                for key in &keys {
                    row = row.cell(value_to_cell_text(item.get(key)));
                }
                row
            };
            table = table.rows(table_tree_rows(&data, &build, children_key));
        }
    }

    Ok(table.into_any_element())
}

/// A case's `children`: text, one child component, or a list of them.
struct Children<'a> {
    value: Option<&'a Value>,
    used: bool,
}

impl<'a> Children<'a> {
    fn text(&mut self) -> Result<String, String> {
        self.used = true;
        match self.value {
            Some(Value::String(s)) => Ok(s.clone()),
            Some(other) => Err(format!("children must be text, got {other}")),
            None => Err("children are required".into()),
        }
    }

    fn elements(&mut self, parent: &ElementId) -> Result<Vec<AnyElement>, String> {
        self.components()?
            .into_iter()
            .enumerate()
            .map(|(i, child)| {
                let id = ElementId::Name(format!("{parent}-{i}").into());
                node(child.component, child.props, child.children, id)
            })
            .collect()
    }

    /// Children that are either text or components.
    fn text_or_elements(&mut self, parent: &ElementId) -> Result<Vec<AnyElement>, String> {
        match self.value {
            Some(Value::String(_)) => Ok(vec![self.text()?.into_any_element()]),
            _ => self.elements(parent),
        }
    }

    /// Child components, for a parent that reads them as data rather than
    /// drawing them as they are.
    fn components(&mut self) -> Result<Vec<Child<'a>>, String> {
        static EMPTY: std::sync::LazyLock<Map<String, Value>> = std::sync::LazyLock::new(Map::new);
        self.used = true;
        let list = match self.value {
            None => return Ok(Vec::new()),
            Some(Value::Array(list)) => list.iter().collect(),
            Some(one) => vec![one],
        };
        list.into_iter()
            .map(|child| {
                let Value::Object(child) = child else {
                    return Err(format!(
                        "a child must be {{\"component\", \"props\", \"children\"}}, got {child}"
                    ));
                };
                let component = child
                    .get("component")
                    .and_then(Value::as_str)
                    .ok_or("a child needs a `component`")?;
                let props = match child.get("props") {
                    None => &*EMPTY,
                    Some(Value::Object(props)) => props,
                    Some(other) => {
                        return Err(format!("child props must be an object, got {other}"));
                    }
                };
                if let Some(key) = child
                    .keys()
                    .find(|k| !["component", "props", "children"].contains(&k.as_str()))
                {
                    return Err(format!("unknown child field `{key}`"));
                }
                Ok(Child {
                    component,
                    props,
                    children: child.get("children"),
                })
            })
            .collect()
    }
}

/// A prop whose value is an element (a ReactNode prop such as
/// `endContent`), written as a child component is.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ElementProp {
    component: String,
    #[serde(default)]
    props: Map<String, Value>,
    children: Option<Value>,
}

impl ElementProp {
    fn build(&self, parent: &ElementId, name: &str) -> Result<AnyElement, String> {
        let id = ElementId::Name(format!("{parent}-{name}").into());
        node(&self.component, &self.props, self.children.as_ref(), id)
    }
}

/// A child component as a case writes it.
struct Child<'a> {
    component: &'a str,
    props: &'a Map<String, Value>,
    children: Option<&'a Value>,
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use gpui_asterism::{
        AppShellVariant, AspectRatioFit, AstryxValue, AutoCapitalize, AvatarShape, AvatarSize,
        AvatarStatusDotVariant, Axis, BadgeVariant, BannerContainer, BannerStatus,
        BreadcrumbsVariant, ButtonVariant, CardVariant, CenterAxis, ChatBubbleGroup,
        ChatComposerStatusPosition, ChatDensity, ChatMessageBubbleVariant, ChatMessageSender,
        ChatMessageStatus, ChatSystemMessageVariant, CitationVariant, CodeBlockContainer,
        CodeBlockSize, CodeColor, CodeSize, CollapsibleChevronPosition, CollapsibleDensity,
        CollapsibleGroupType, ControlSize, DateInputFormat, DialogPurpose, DialogVariant,
        DividerVariant, DrawerSide, DropdownMenuItemVariant, DropdownMenuSubMenuPresentation,
        EdgeCompensation, ElementSize, Elevation, EnterKeyHint, EntryErrorBehavior,
        FieldStatusPlacement, FieldStatusVariant, FileInputMode, FormLayoutDirection,
        FormOptionality, GridAlign, HeadingType, HourFormat, IconColor, IconSize, InfoTipSize,
        InputStatusType, ItemAlign, LayoutHeight, ListDensity, ListEdge, ListStyle,
        MarkdownContentAlign, MarkdownDensity, MarkdownDisplay, MediaThemeMode,
        MetadataLabelPosition, MetadataListColumns, MobileNavSide, MultiSelectorTriggerDisplay,
        OutlineDensity, OverflowCollapse, OverlayAlign, OverlayPosition, OverlayScrim,
        OverlayShowOn, PaginationSize, PaginationVariant, PillPlacement, PopoverAlignment,
        PopoverPlacement, ProgressBarVariant, ScrollAxis, ScrollableAreaRole, SectionVariant,
        SegmentedControlLayout, SelectableCardGroupType, SelectorIndicatorPosition,
        SelectorOptionLayout, SelectorVariant, SkeletonRadius, SliderValueDisplay, SpacingStep,
        SpinnerShade, SpinnerSize, StackAlign, StackItemSize, StackWrap, StatusDotVariant,
        StepIndicator, StepIndicatorPosition, StepStatus, StepperCollapsedVariant, StepperDensity,
        SwitchLabelPosition, SwitchLabelSpacing, TabListEdge, TabListLayout, TabListOverflow,
        TableDensity, TableDividers, TableFilterVariant, TablePaginationAlign,
        TablePaginationPosition, TablePaginationVariant, TableTextOverflow, TableVerticalAlign,
        TextColor, TextJustify, TextRole, TextSize, TextWeight, ThumbnailShowRemoveOn, TimerFormat,
        TimestampFormat, ToastType, ToggleButtonGroupType, TokenColor, TokenizerOverflowBehavior,
        TooltipFocusTrigger, TransferListCommitBehavior, TreeListDensity, TreeListVariant,
    };
    use serde_json::{Map, Value, json};

    use super::{ButtonProps, TextInputProps, fields, parse};

    fn props(value: Value) -> Map<String, Value> {
        match value {
            Value::Object(map) => map,
            _ => unreachable!(),
        }
    }

    #[test]
    fn props_reject_what_gpui_does_not_map() {
        let unknown = parse::<ButtonProps>(&props(json!({"label": "Go", "form": "x"})));
        let error = unknown.err().expect("an unmapped prop fails");
        assert!(error.contains("unknown field `form`"), "{error}");

        let value = parse::<ButtonProps>(&props(json!({"label": "Go", "size": "xl"})));
        let error = value.err().expect("an unmapped option value fails");
        assert!(
            error.contains("`xl` has no GPUI equivalent (GPUI has sm, md, lg)"),
            "{error}"
        );

        let missing = parse::<ButtonProps>(&props(json!({"variant": "primary"})));
        assert!(
            missing
                .err()
                .expect("label is required")
                .contains("missing field `label`")
        );

        let status = json!({"label": "L", "value": "", "status": {"type": "error", "tone": 1}});
        let nested = parse::<TextInputProps>(&props(status));
        assert!(
            nested
                .err()
                .expect("status fields are checked")
                .contains("`tone`")
        );
    }

    #[test]
    fn supported_props_are_the_struct_fields() {
        assert_eq!(
            fields::<ButtonProps>(),
            [
                "label",
                "variant",
                "size",
                "elevation",
                "isDisabled",
                "isLoading",
                "isInterruptible",
                "icon",
                "isIconOnly",
                "tooltip",
                "href",
                "width",
                "endContent"
            ]
        );
    }
    fn names<T: AstryxValue>() -> Vec<&'static str> {
        T::ALL.iter().map(|v| v.astryx_name()).collect()
    }

    /// The string literals of a TypeScript union such as `'sm' | 'md'`.
    fn literals(ty: &str) -> Vec<&str> {
        ty.split('|')
            .filter_map(|part| part.trim().strip_prefix('\'')?.strip_suffix('\''))
            .collect()
    }

    /// Every literal of a TypeScript union, numbers too (`'none' | 0 | 1`).
    fn literals_and_numbers(ty: &str) -> BTreeSet<&str> {
        let numbers = ty.split('|').map(str::trim).filter(|part| {
            !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        });
        literals(ty).into_iter().chain(numbers).collect()
    }

    /// The type Astryx documents for `component`'s `prop`.
    fn contract_type<'a>(contracts: &'a Value, component: &str, prop: &str) -> &'a str {
        contracts["components"][component]["props"]
            .as_array()
            .and_then(|props| props.iter().find(|p| p["name"] == prop))
            .and_then(|p| p["type"].as_str())
            .unwrap_or_else(|| panic!("Astryx documents {component} `{prop}`"))
    }

    /// A scale Astryx names with numbers as well as words matches its enum
    /// whole; Avatar's pixel sizes, by contrast, map to a separate setter.
    #[test]
    fn numbered_scales_match_astryx_contracts() {
        let contracts: Value =
            serde_json::from_str(include_str!("../../../parity/contracts.json")).expect("json");
        let mut checks = vec![("Skeleton", "radius", names::<SkeletonRadius>())];
        for prop in [
            "padding",
            "paddingInline",
            "paddingInlineStart",
            "paddingInlineEnd",
            "paddingBlock",
            "paddingBlockStart",
            "paddingBlockEnd",
        ] {
            for component in ["ScrollableArea", "Section"] {
                checks.push((component, prop, names::<SpacingStep>()));
            }
        }
        for (component, prop) in [
            ("AppShell", "contentPadding"),
            ("BottomSheet", "padding"),
            ("Card", "padding"),
            ("ClickableCard", "padding"),
            ("Dialog", "padding"),
            ("Drawer", "padding"),
            ("Layout", "padding"),
            ("LayoutContent", "padding"),
            ("LayoutFooter", "padding"),
            ("LayoutHeader", "padding"),
            ("LayoutHeader", "paddingBlockEnd"),
            ("LayoutPanel", "padding"),
            ("Popover", "padding"),
            ("SelectableCard", "padding"),
            ("Toolbar", "gap"),
        ] {
            checks.push((component, prop, names::<SpacingStep>()));
        }
        for component in ["Stack", "HStack", "VStack"] {
            for prop in [
                "gap",
                "padding",
                "paddingInline",
                "paddingInlineStart",
                "paddingInlineEnd",
                "paddingBlock",
                "paddingBlockStart",
                "paddingBlockEnd",
            ] {
                checks.push((component, prop, names::<SpacingStep>()));
            }
        }
        for (component, prop, ours) in checks {
            let ours: BTreeSet<&str> = ours.into_iter().collect();
            assert_eq!(
                literals_and_numbers(contract_type(&contracts, component, prop)),
                ours,
                "{component} `{prop}`"
            );
        }
    }

    /// Astryx narrows its alignment props per axis; one enum carries their
    /// union, so each documented value must be in it.
    #[test]
    fn stack_alignments_are_within_astryx_contracts() {
        let contracts: Value =
            serde_json::from_str(include_str!("../../../parity/contracts.json")).expect("json");
        let ours: BTreeSet<&str> = names::<StackAlign>().into_iter().collect();
        let mut union = BTreeSet::new();
        for (component, prop) in [
            ("Stack", "hAlign"),
            ("Stack", "vAlign"),
            ("Stack", "justify"),
            ("Stack", "align"),
            ("HStack", "hAlign"),
            ("HStack", "vAlign"),
            ("VStack", "hAlign"),
            ("VStack", "vAlign"),
            ("StackItem", "crossAlignSelf"),
        ] {
            let theirs: BTreeSet<&str> = literals(contract_type(&contracts, component, prop))
                .into_iter()
                .collect();
            assert!(theirs.is_subset(&ours), "{component} `{prop}`: {theirs:?}");
            union.extend(theirs);
        }
        assert_eq!(union, ours);
    }
    /// Every option enum offers exactly the values Astryx documents for its
    /// prop, so an Astryx release that adds one fails here.
    #[test]
    fn metadata_list_options_match_astryx_contracts() {
        let contracts: Value =
            serde_json::from_str(include_str!("../../../parity/contracts.json")).expect("json");
        let columns = contract_type(&contracts, "MetadataList", "columns");
        let mut ours: Vec<String> = [MetadataListColumns::Single, MetadataListColumns::Multi]
            .map(|c| c.astryx_name().to_string())
            .into();
        ours.sort();
        let mut theirs: Vec<String> = literals(columns).into_iter().map(String::from).collect();
        theirs.sort();
        assert_eq!(ours, theirs);
        assert!(columns.contains("number"), "a column count: {columns}");
        // `{ position?: 'start' | 'top', width?: number | string }`
        let label = contract_type(&contracts, "MetadataList", "label");
        let positions: Vec<&str> = label.split('\'').skip(1).step_by(2).collect();
        assert_eq!(positions, names::<MetadataLabelPosition>());
    }

    /// `{ minimumStepWidth: number; collapsedVariant: 'withLabelAndControls' | ... }`
    #[test]
    fn stepper_collapsed_variants_match_astryx_contracts() {
        let contracts: Value =
            serde_json::from_str(include_str!("../../../parity/contracts.json")).expect("json");
        let options = contract_type(&contracts, "Stepper", "horizontalOptions");
        let variants: Vec<&str> = options.split('\'').skip(1).step_by(2).collect();
        assert_eq!(variants, names::<StepperCollapsedVariant>());
    }

    #[test]
    fn options_match_astryx_contracts() {
        let contracts: Value =
            serde_json::from_str(include_str!("../../../parity/contracts.json")).expect("json");
        let checks = [
            ("Button", "variant", names::<ButtonVariant>()),
            ("Button", "size", names::<ElementSize>()),
            ("Button", "elevation", names::<Elevation>()),
            ("IconButton", "variant", names::<ButtonVariant>()),
            ("IconButton", "size", names::<ElementSize>()),
            ("IconButton", "elevation", names::<Elevation>()),
            ("ToggleButton", "size", names::<ElementSize>()),
            ("ToggleButton", "elevation", names::<Elevation>()),
            (
                "ToggleButtonGroup",
                "type",
                names::<ToggleButtonGroupType>(),
            ),
            ("ToggleButtonGroup", "size", names::<ElementSize>()),
            ("ToggleButtonGroup", "orientation", names::<Axis>()),
            (
                "SelectableCardGroup",
                "type",
                names::<SelectableCardGroupType>(),
            ),
            ("SelectableCardGroup", "orientation", names::<Axis>()),
            ("Badge", "variant", names::<BadgeVariant>()),
            ("Token", "size", names::<ElementSize>()),
            ("Token", "color", names::<TokenColor>()),
            ("Avatar", "size", names::<AvatarSize>()),
            ("Avatar", "shape", names::<AvatarShape>()),
            ("AvatarGroup", "size", names::<AvatarSize>()),
            ("AvatarGroup", "shape", names::<AvatarShape>()),
            ("ChatMessage", "sender", names::<ChatMessageSender>()),
            ("ChatComposer", "density", names::<ChatDensity>()),
            (
                "ChatComposer",
                "statusPosition",
                names::<ChatComposerStatusPosition>(),
            ),
            ("ChatMessage", "density", names::<ChatDensity>()),
            ("AppShell", "variant", names::<AppShellVariant>()),
            ("TopNavItem", "size", names::<ElementSize>()),
            ("ChatLayout", "density", names::<ChatDensity>()),
            ("ChatMessageList", "density", names::<ChatDensity>()),
            (
                "ChatMessageBubble",
                "variant",
                names::<ChatMessageBubbleVariant>(),
            ),
            ("ChatMessageBubble", "group", names::<ChatBubbleGroup>()),
            (
                "ChatMessageMetadata",
                "status",
                names::<ChatMessageStatus>(),
            ),
            (
                "ChatSystemMessage",
                "variant",
                names::<ChatSystemMessageVariant>(),
            ),
            (
                "AvatarStatusDot",
                "variant",
                names::<AvatarStatusDotVariant>(),
            ),
            ("StatusDot", "variant", names::<StatusDotVariant>()),
            ("Icon", "size", names::<IconSize>()),
            ("Icon", "color", names::<IconColor>()),
            ("InfoTip", "size", names::<InfoTipSize>()),
            ("Stack", "direction", names::<Axis>()),
            (
                "Collapsible",
                "chevronPosition",
                names::<CollapsibleChevronPosition>(),
            ),
            (
                "CollapsibleGroup",
                "chevronPosition",
                names::<CollapsibleChevronPosition>(),
            ),
            ("CollapsibleGroup", "density", names::<CollapsibleDensity>()),
            ("CollapsibleGroup", "type", names::<CollapsibleGroupType>()),
            ("Stack", "wrap", names::<StackWrap>()),
            ("HStack", "wrap", names::<StackWrap>()),
            ("VStack", "wrap", names::<StackWrap>()),
            ("StackItem", "size", names::<StackItemSize>()),
            ("Grid", "align", names::<GridAlign>()),
            ("Outline", "density", names::<OutlineDensity>()),
            ("Grid", "justify", names::<GridAlign>()),
            ("Banner", "status", names::<BannerStatus>()),
            ("Toast", "type", names::<ToastType>()),
            ("Banner", "container", names::<BannerContainer>()),
            ("Banner", "elevation", names::<Elevation>()),
            ("Card", "variant", names::<CardVariant>()),
            ("Card", "elevation", names::<Elevation>()),
            ("Section", "variant", names::<SectionVariant>()),
            ("Toolbar", "size", names::<ElementSize>()),
            ("Toolbar", "orientation", names::<Axis>()),
            ("TableSelectionToolbar", "size", names::<ElementSize>()),
            ("Text", "type", names::<TextRole>()),
            ("Text", "color", names::<TextColor>()),
            ("Text", "size", names::<TextSize>()),
            ("Text", "weight", names::<TextWeight>()),
            ("Text", "justify", names::<TextJustify>()),
            ("Timer", "format", names::<TimerFormat>()),
            ("Timer", "type", names::<TextRole>()),
            ("Timer", "color", names::<TextColor>()),
            ("Timer", "size", names::<TextSize>()),
            ("Timer", "weight", names::<TextWeight>()),
            ("Timestamp", "format", names::<TimestampFormat>()),
            ("Timestamp", "type", names::<TextRole>()),
            ("Timestamp", "color", names::<TextColor>()),
            ("Timestamp", "size", names::<TextSize>()),
            ("Timestamp", "weight", names::<TextWeight>()),
            ("Heading", "type", names::<HeadingType>()),
            ("Heading", "color", names::<TextColor>()),
            ("Heading", "weight", names::<TextWeight>()),
            ("Heading", "justify", names::<TextJustify>()),
            ("Link", "type", names::<TextRole>()),
            ("Link", "color", names::<TextColor>()),
            ("Link", "weight", names::<TextWeight>()),
            ("Link", "size", names::<TextSize>()),
            ("Divider", "variant", names::<DividerVariant>()),
            ("Divider", "orientation", names::<Axis>()),
            ("Switch", "size", names::<ControlSize>()),
            ("Switch", "labelPosition", names::<SwitchLabelPosition>()),
            ("Switch", "labelSpacing", names::<SwitchLabelSpacing>()),
            ("CheckboxInput", "size", names::<ControlSize>()),
            ("RadioList", "size", names::<ControlSize>()),
            ("RadioList", "orientation", names::<Axis>()),
            ("ProgressBar", "variant", names::<ProgressBarVariant>()),
            ("Spinner", "size", names::<SpinnerSize>()),
            ("Spinner", "shade", names::<SpinnerShade>()),
            ("SegmentedControl", "size", names::<ElementSize>()),
            ("Tooltip", "focusTrigger", names::<TooltipFocusTrigger>()),
            (
                "SegmentedControl",
                "layout",
                names::<SegmentedControlLayout>(),
            ),
            ("TabList", "size", names::<ElementSize>()),
            ("TabList", "layout", names::<TabListLayout>()),
            ("TabList", "edge", names::<TabListEdge>()),
            ("TabList", "overflow", names::<TabListOverflow>()),
            ("List", "density", names::<ListDensity>()),
            ("List", "edge", names::<ListEdge>()),
            ("TreeList", "density", names::<TreeListDensity>()),
            ("TreeList", "variant", names::<TreeListVariant>()),
            ("Code", "color", names::<CodeColor>()),
            ("Citation", "variant", names::<CitationVariant>()),
            ("Markdown", "display", names::<MarkdownDisplay>()),
            ("Markdown", "density", names::<MarkdownDensity>()),
            ("Markdown", "citationStyle", names::<CitationVariant>()),
            ("Markdown", "contentAlign", names::<MarkdownContentAlign>()),
            ("Breadcrumbs", "variant", names::<BreadcrumbsVariant>()),
            ("BreadcrumbItem", "menuSize", names::<ElementSize>()),
            ("Center", "axis", names::<CenterAxis>()),
            ("AspectRatio", "fit", names::<AspectRatioFit>()),
            ("Code", "size", names::<CodeSize>()),
            ("CodeBlock", "size", names::<CodeBlockSize>()),
            ("CodeBlock", "container", names::<CodeBlockContainer>()),
            (
                "DialogHeader",
                "endContentEdgeCompensation",
                names::<EdgeCompensation>(),
            ),
            ("List", "listStyle", names::<ListStyle>()),
            ("ListItem", "align", names::<ItemAlign>()),
            ("RadioListItem", "align", names::<ItemAlign>()),
            ("CheckboxList", "density", names::<ListDensity>()),
            ("CheckboxListItem", "align", names::<ItemAlign>()),
            ("FieldStatus", "variant", names::<FieldStatusPlacement>()),
            ("TextInput", "size", names::<ElementSize>()),
            ("FileInput", "mode", names::<FileInputMode>()),
            ("FileInput", "statusVariant", names::<FieldStatusVariant>()),
            ("PowerSearch", "size", names::<ElementSize>()),
            (
                "PowerSearch",
                "statusVariant",
                names::<FieldStatusVariant>(),
            ),
            (
                "PowerSearch",
                "tokenOverflowBehavior",
                names::<TokenizerOverflowBehavior>(),
            ),
            ("Tokenizer", "size", names::<ElementSize>()),
            ("Tokenizer", "statusVariant", names::<FieldStatusVariant>()),
            (
                "Tokenizer",
                "tokenOverflowBehavior",
                names::<TokenizerOverflowBehavior>(),
            ),
            ("Typeahead", "size", names::<ElementSize>()),
            ("Typeahead", "statusVariant", names::<FieldStatusVariant>()),
            ("TextArea", "size", names::<ElementSize>()),
            ("NumberInput", "size", names::<ElementSize>()),
            (
                "NumberInput",
                "statusVariant",
                names::<FieldStatusVariant>(),
            ),
            (
                "NumberInput",
                "entryErrorBehavior",
                names::<EntryErrorBehavior>(),
            ),
            ("DateInput", "size", names::<ElementSize>()),
            ("DateInput", "format", names::<DateInputFormat>()),
            ("DateInput", "statusVariant", names::<FieldStatusVariant>()),
            (
                "DateInput",
                "entryErrorBehavior",
                names::<EntryErrorBehavior>(),
            ),
            ("DateTimeInput", "size", names::<ElementSize>()),
            ("DateTimeInput", "hourFormat", names::<HourFormat>()),
            (
                "DateTimeInput",
                "entryErrorBehavior",
                names::<EntryErrorBehavior>(),
            ),
            ("TimeInput", "size", names::<ElementSize>()),
            ("TimeInput", "hourFormat", names::<HourFormat>()),
            ("TimeInput", "statusVariant", names::<FieldStatusVariant>()),
            (
                "TimeInput",
                "entryErrorBehavior",
                names::<EntryErrorBehavior>(),
            ),
            ("DateRangeInput", "size", names::<ElementSize>()),
            (
                "DateRangeInput",
                "statusVariant",
                names::<FieldStatusVariant>(),
            ),
            ("Pagination", "variant", names::<PaginationVariant>()),
            ("Pagination", "size", names::<PaginationSize>()),
            ("TextInput", "enterKeyHint", names::<EnterKeyHint>()),
            ("TextInput", "autoCapitalize", names::<AutoCapitalize>()),
            ("TextArea", "enterKeyHint", names::<EnterKeyHint>()),
            ("ChatComposerInput", "enterKeyHint", names::<EnterKeyHint>()),
            ("TextArea", "autoCapitalize", names::<AutoCapitalize>()),
            ("Popover", "placement", names::<PopoverPlacement>()),
            ("Dialog", "variant", names::<DialogVariant>()),
            ("Dialog", "purpose", names::<DialogPurpose>()),
            ("Drawer", "side", names::<DrawerSide>()),
            ("MobileNav", "side", names::<MobileNavSide>()),
            ("Drawer", "purpose", names::<DialogPurpose>()),
            ("BottomSheet", "purpose", names::<DialogPurpose>()),
            (
                "DrawerHeader",
                "endContentEdgeCompensation",
                names::<EdgeCompensation>(),
            ),
            ("Layout", "height", names::<LayoutHeight>()),
            ("Popover", "alignment", names::<PopoverAlignment>()),
            ("Tooltip", "placement", names::<PopoverPlacement>()),
            ("Tooltip", "alignment", names::<PopoverAlignment>()),
            ("HoverCard", "placement", names::<PopoverPlacement>()),
            ("HoverCard", "alignment", names::<PopoverAlignment>()),
            ("HoverCard", "focusTrigger", names::<TooltipFocusTrigger>()),
            ("DropdownMenu", "placement", names::<PopoverPlacement>()),
            ("DropdownMenu", "alignment", names::<PopoverAlignment>()),
            ("MoreMenu", "placement", names::<PopoverPlacement>()),
            ("MoreMenu", "alignment", names::<PopoverAlignment>()),
            ("OverflowList", "collapseFrom", names::<OverflowCollapse>()),
            ("Overlay", "showOn", names::<OverlayShowOn>()),
            (
                "Thumbnail",
                "showRemoveOn",
                names::<ThumbnailShowRemoveOn>(),
            ),
            // `false` is no string literal.
            (
                "Overlay",
                "scrim",
                names::<OverlayScrim>()
                    .into_iter()
                    .filter(|name| *name != "false")
                    .collect(),
            ),
            ("Overlay", "position", names::<OverlayPosition>()),
            ("Overlay", "align", names::<OverlayAlign>()),
            ("MediaTheme", "mode", names::<MediaThemeMode>()),
            ("FormLayout", "direction", names::<FormLayoutDirection>()),
            ("InputGroup", "size", names::<ElementSize>()),
            ("ScrollableArea", "axis", names::<ScrollAxis>()),
            ("MetadataList", "orientation", names::<Axis>()),
            ("ScrollableArea", "role", names::<ScrollableAreaRole>()),
            (
                "FormLayout",
                "defaultOptionality",
                names::<FormOptionality>(),
            ),
            (
                "FormLayout",
                "defaultEntryErrorBehavior",
                names::<EntryErrorBehavior>(),
            ),
            (
                "DropdownMenuItem",
                "variant",
                names::<DropdownMenuItemVariant>(),
            ),
            (
                "DropdownMenuSubMenu",
                "presentation",
                names::<DropdownMenuSubMenuPresentation>(),
            ),
            ("Selector", "size", names::<ElementSize>()),
            ("Selector", "variant", names::<SelectorVariant>()),
            ("Selector", "statusVariant", names::<FieldStatusVariant>()),
            (
                "Selector",
                "indicatorPosition",
                names::<SelectorIndicatorPosition>(),
            ),
            ("Selector", "placement", names::<PopoverPlacement>()),
            ("SelectorOption", "layout", names::<SelectorOptionLayout>()),
            (
                "TransferListSelector",
                "commitBehavior",
                names::<TransferListCommitBehavior>(),
            ),
            ("TransferListSelector", "size", names::<ElementSize>()),
            (
                "TransferListSelector",
                "statusVariant",
                names::<FieldStatusVariant>(),
            ),
            (
                "TransferListSelector",
                "placement",
                names::<PopoverPlacement>(),
            ),
            ("ComplexSelector", "size", names::<ElementSize>()),
            ("ComplexSelector", "variant", names::<SelectorVariant>()),
            (
                "ComplexSelector",
                "statusVariant",
                names::<FieldStatusVariant>(),
            ),
            ("ComplexSelector", "placement", names::<PopoverPlacement>()),
            ("ComplexSelector", "alignment", names::<PopoverAlignment>()),
            ("MultiSelector", "size", names::<ElementSize>()),
            ("MultiSelector", "variant", names::<SelectorVariant>()),
            (
                "MultiSelector",
                "statusVariant",
                names::<FieldStatusVariant>(),
            ),
            (
                "MultiSelector",
                "triggerDisplay",
                names::<MultiSelectorTriggerDisplay>(),
            ),
            (
                "MultiSelector",
                "indicatorPosition",
                names::<SelectorIndicatorPosition>(),
            ),
            ("Slider", "orientation", names::<Axis>()),
            ("ResizeHandle", "direction", names::<Axis>()),
            ("ResizeHandle", "pillPlacement", names::<PillPlacement>()),
            ("Slider", "valueDisplay", names::<SliderValueDisplay>()),
            ("Table", "density", names::<TableDensity>()),
            ("Stepper", "orientation", names::<Axis>()),
            ("Stepper", "density", names::<StepperDensity>()),
            (
                "Stepper",
                "indicatorPosition",
                names::<StepIndicatorPosition>(),
            ),
            ("Step", "status", names::<StepStatus>()),
            ("Step", "indicator", names::<StepIndicator>()),
            ("Step", "density", names::<StepperDensity>()),
            ("Table", "dividers", names::<TableDividers>()),
            (
                "useTableFiltering",
                "variant",
                names::<TableFilterVariant>(),
            ),
            ("Table", "verticalAlign", names::<TableVerticalAlign>()),
            ("Table", "textOverflow", names::<TableTextOverflow>()),
            (
                "useTablePagination",
                "variant",
                names::<TablePaginationVariant>(),
            ),
            (
                "useTablePagination",
                "position",
                names::<TablePaginationPosition>(),
            ),
            (
                "useTablePagination",
                "align",
                names::<TablePaginationAlign>(),
            ),
        ];
        let mut problems = Vec::new();
        for (component, prop, ours) in checks {
            let ty = contracts["components"][component]["props"]
                .as_array()
                .and_then(|props| props.iter().find(|p| p["name"] == prop))
                .and_then(|p| p["type"].as_str())
                .unwrap_or_else(|| panic!("Astryx documents no {component} `{prop}`"));
            let astryx: BTreeSet<&str> = literals(ty).into_iter().collect();
            let ours: BTreeSet<&str> = ours.into_iter().collect();
            if astryx != ours {
                problems.push(format!(
                    "{component} `{prop}`: Astryx has {astryx:?}, gpui-asterism {ours:?}"
                ));
            }
        }
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }

    /// Astryx documents a status as an object type; its `type` literals are
    /// the status types.
    #[test]
    fn input_status_types_match_astryx() {
        let contracts: Value =
            serde_json::from_str(include_str!("../../../parity/contracts.json")).expect("json");
        let ty = contracts["components"]["TextInput"]["props"]
            .as_array()
            .and_then(|props| props.iter().find(|p| p["name"] == "status"))
            .and_then(|p| p["type"].as_str())
            .expect("Astryx documents TextInput `status`");
        let inner = ty
            .split("type:")
            .nth(1)
            .and_then(|rest| rest.split(',').next())
            .expect("status has a `type` field");
        let astryx: BTreeSet<&str> = literals(inner).into_iter().collect();
        let ours: BTreeSet<&str> = names::<InputStatusType>().into_iter().collect();
        assert_eq!(astryx, ours);
    }
}
