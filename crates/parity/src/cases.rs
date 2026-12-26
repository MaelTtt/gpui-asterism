//! Astryx web props to gpui-asterism builders. Each component's props are a
//! struct that rejects unknown fields, so a case can never pass by silently
//! dropping what Astryx draws, and its fields are the props gpui-asterism
//! supports (`supported_props`, listed in `docs/coverage.md`).

mod avatars;
mod buttons;
mod cards;
mod chat;
mod content;
mod dates;
mod display;
mod fields;
mod layout;
mod lists;
mod menus;
mod navigation;
mod overlays;
mod search;
mod selectors;
mod table;
mod text;
mod toggles;
mod toolbars;
mod values;

pub(crate) use values::{PARITY_NOW, epoch_millis};

use serde::{Deserialize, Deserializer, de::DeserializeOwned, de::Error as _, de::Visitor};
use serde_json::{Map, Value};

use gpui_asterism::{
    AnyElement, AstryxValue, ElementId, IntoElement, ParentElement as _, Styled as _, div, px,
    tokens::Tokens,
};

use self::{
    avatars::{
        AvatarGroupOverflowProps, AvatarGroupProps, AvatarProps, avatar, avatar_group,
        avatar_group_overflow,
    },
    buttons::{
        ButtonGroupProps, ButtonProps, IconButtonProps, ToggleButtonGroupProps, ToggleButtonProps,
        button, button_group, icon_button, toggle_button, toggle_button_group,
    },
    cards::{
        CardProps, ClickableCardProps, SectionProps, SelectableCardGroupProps, SelectableCardProps,
        ThumbnailProps, card, clickable_card, section, selectable_card, selectable_card_group,
        thumbnail,
    },
    chat::{
        ChatComposerDrawerProps, ChatComposerInputProps, ChatComposerProps, ChatLayoutProps,
        ChatLayoutScrollButtonProps, ChatMessageBubbleProps, ChatMessageListProps,
        ChatMessageMetadataProps, ChatMessageProps, ChatSendButtonProps, ChatSystemMessageProps,
        ChatTokenizedTextProps, ChatToolCallsProps, CommentPinProps, chat_composer,
        chat_composer_drawer, chat_composer_input, chat_layout, chat_layout_scroll_button,
        chat_message, chat_message_bubble, chat_message_list, chat_message_metadata,
        chat_send_button, chat_system_message, chat_tokenized_text, chat_tool_calls, comment_pin,
    },
    content::{
        BlockquoteProps, CarouselProps, CodeBlockProps, CodeProps, EmptyStateProps, KbdProps,
        OutlineProps, blockquote, carousel, code, code_block, empty_state, kbd, outline,
    },
    dates::{
        CalendarProps, DateInputProps, DateRangeInputProps, DateTimeInputProps, TimeInputProps,
        calendar, date_input, date_range_input, date_time_input, time_input,
    },
    display::{
        BadgeProps, BannerProps, IconProps, MetadataListProps, ProgressBarProps, SkeletonProps,
        SpinnerProps, StatusDotProps, TimerProps, TimestampProps, ToastProps, TokenProps, badge,
        banner, icon, metadata_list, progress_bar, skeleton, spinner, status_dot, timer, timestamp,
        toast, token,
    },
    fields::{
        FieldStatusProps, FileInputProps, InputGroupProps, InputGroupTextProps, NumberInputProps,
        SliderProps, TextAreaProps, TextInputProps, field_status, file_input, input_group,
        input_group_text, number_input, slider, text_area, text_input,
    },
    layout::{
        AspectRatioProps, CenterProps, CollapsibleGroupProps, CollapsibleProps, DirectedStackProps,
        DividerProps, FormLayoutProps, GridProps, GridSpanProps, LayoutContentProps,
        LayoutFooterProps, LayoutHeaderProps, LayoutPanelProps, LayoutProps, MediaThemeProps,
        OverflowListProps, ResizeHandleProps, ScrollableAreaProps, StackItemProps, StackProps,
        aspect_ratio, center, collapsible, collapsible_group, divider, form_layout, grid,
        grid_span, h_stack, layout, layout_content, layout_footer, layout_header, layout_panel,
        media_theme, overflow_list, resize_handle, scrollable_area, stack, stack_item, v_stack,
    },
    lists::{
        ListProps, TransferListProps, TransferListSelectorProps, TreeListProps, list,
        transfer_list, transfer_list_selector, tree_list,
    },
    menus::{
        ContextMenuProps, DropdownMenuProps, MoreMenuProps, context_menu, dropdown_menu, more_menu,
    },
    navigation::{
        AppShellProps, BreadcrumbsProps, NavHeadingMenuProps, NavIconProps, PaginationProps,
        SideNavCollapseButtonProps, SideNavHeadingProps, SideNavItemProps, SideNavProps,
        SideNavSectionProps, StepperProps, TabListProps, TopNavHeadingProps, TopNavItemProps,
        TopNavMegaMenuFeaturedCardProps, TopNavMegaMenuItemProps, TopNavMegaMenuProps,
        TopNavMenuProps, TopNavProps, app_shell, breadcrumbs, nav_heading_menu, nav_icon,
        pagination, side_nav, side_nav_collapse_button, side_nav_heading, side_nav_item,
        side_nav_section, stepper, tab_list, top_nav, top_nav_heading, top_nav_item,
        top_nav_mega_menu, top_nav_mega_menu_featured_card, top_nav_mega_menu_item, top_nav_menu,
    },
    overlays::{
        AlertDialogProps, BottomSheetProps, DialogHeaderProps, DialogProps, DrawerProps,
        HoverCardProps, InfoTipProps, LightboxProps, MobileNavProps, OverlayProps, PopoverProps,
        TooltipProps, alert_dialog, bottom_sheet, dialog, dialog_header, drawer, drawer_header,
        hover_card, info_tip, lightbox, mobile_nav, overlay, popover, tooltip,
    },
    search::{
        CommandPaletteGroupProps, CommandPaletteInputProps, CommandPaletteItemProps,
        CommandPaletteListProps, CommandPaletteProps, NoProps, PowerSearchProps, TokenizerProps,
        TypeaheadItemProps, TypeaheadProps, command_palette, command_palette_empty,
        command_palette_footer, command_palette_group, command_palette_input, command_palette_item,
        command_palette_list, power_search, tokenizer, typeahead, typeahead_item,
    },
    selectors::{
        ComplexSelectorProps, MultiSelectorProps, SelectorProps, complex_selector, multi_selector,
        selector,
    },
    table::{TableProps, table},
    text::{
        CitationProps, HeadingProps, LinkProps, MarkdownProps, TextProps, VisuallyHiddenProps,
        citation, heading, link, markdown, text, visually_hidden,
    },
    toggles::{
        CheckboxListProps, CheckboxProps, RadioListProps, SegmentedControlProps, SwitchProps,
        checkbox, checkbox_list, radio_list, segmented_control, switch,
    },
    toolbars::{TableSelectionToolbarProps, ToolbarProps, table_selection_toolbar, toolbar},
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
    use self::{
        avatars::AvatarStatusDotProps,
        display::MetadataListItemProps,
        lists::ListItemProps,
        menus::{
            DropdownMenuCheckboxItemProps, DropdownMenuGroupProps, DropdownMenuItemProps,
            DropdownMenuRadioGroupProps, DropdownMenuRadioItemProps, DropdownMenuSubMenuProps,
        },
        navigation::{
            BreadcrumbItemProps, NavHeadingMenuItemProps, StepProps, TabMenuProps, TabProps,
        },
        table::{TableCellProps, TableHeaderCellProps, TableRowProps},
        toggles::{CheckboxListItemProps, RadioListItemProps, SegmentedControlItemProps},
    };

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
        fields::<selectors::SelectorOptionComponentProps>().to_vec(),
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
        .map_err(|e| format!("{e} (props are mapped in crates/parity/src/cases/)"))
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
