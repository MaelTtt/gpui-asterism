//! [Astryx](https://astryx.atmeta.com), Meta's open source design system, as
//! native [GPUI](https://gpui.rs) components.
//!
//! This crate is one dependency: GPUI is re-exported at the root (through
//! [GPUI Kit](https://gpui-kit.com), which pins a matching GPUI release), so
//! `use gpui_asterism::*;` gives you GPUI, the Astryx theme and the components.
//! Behavior (focus, keyboard, accessibility) comes from `gpui-base`, GPUI
//! Kit's unstyled layer; every visual comes from Astryx tokens.
//!
//! ```no_run
//! use gpui_asterism::*;
//!
//! struct Hello;
//!
//! impl Render for Hello {
//!     fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
//!         div()
//!             .size_full()
//!             .asterism_page(cx)
//!             .flex()
//!             .flex_col()
//!             .items_start()
//!             .p_4()
//!             .gap_2()
//!             .child(Heading::new(1, "Hello"))
//!             .child(Button::new("go", "Let's go").variant(ButtonVariant::Primary))
//!     }
//! }
//!
//! fn main() {
//!     gpui_asterism::application().run(|cx| {
//!         gpui_asterism::init(cx);
//!         gpui_asterism::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Hello))
//!             .detach_and_log_err(cx);
//!     });
//! }
//! ```
//!
//! Astryx is © Meta Platforms, Inc. and licensed under MIT. This project is an
//! unofficial port and is not affiliated with or endorsed by Meta.

// GPUI's derive macros expand to `gpui::...` paths; this alias resolves them
// through the GPUI Kit facade, whichever GPUI backend it is built on. Public
// (and hidden) like GPUI Kit's own `gpui` alias, which it would otherwise shadow.
#[doc(hidden)]
pub extern crate gpui_kit as gpui;

/// Compiles the README's example.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;

/// Compiles the guides' examples.
#[cfg(doctest)]
#[doc = include_str!("../../../docs/guides.md")]
struct Guides;

#[doc(hidden)]
pub mod aria;
pub mod clock;
pub mod components;
mod container;
mod datetime;
mod fade;
pub mod i18n;
mod mirror;
mod scope;
mod styled;
pub mod theme;
mod theme_file;

/// Rust's own `#[test]`. GPUI's macro of the same name would otherwise come
/// with `use gpui_asterism::*` and take its place, itself included: `#[test]`
/// is what it expands to. Write `#[gpui::test]` for GPUI's.
#[doc(hidden)]
pub use core::prelude::v1::test;
pub use gpui_kit::*;

/// The Astryx design tokens, independent of GPUI.
pub use asterism_tokens as tokens;

pub use components::{
    AlertDialog, AppShell, AppShellBreakpoint, AppShellVariant, AspectRatio, AspectRatioFit,
    AstryxValue, AutoCapitalize, Avatar, AvatarGroup, AvatarGroupOverflow, AvatarShape, AvatarSize,
    AvatarStatusDot, AvatarStatusDotVariant, Badge, BadgeVariant, Banner, BannerContainer,
    BannerStatus, Blockquote, BottomSheet, BottomSheetHeight, BottomSheetSnapPoint, BreadcrumbItem,
    Breadcrumbs, BreadcrumbsVariant, Button, ButtonGroup, ButtonVariant, Calendar, CalendarHandle,
    CalendarValue, Card, CardVariant, Carousel, CarouselHandle, Center, CenterAxis,
    ChatBubbleGroup, ChatComposer, ChatComposerDrawer, ChatComposerFile, ChatComposerInput,
    ChatComposerInputHandle, ChatComposerInsert, ChatComposerStatus, ChatComposerStatusPosition,
    ChatComposerToken, ChatComposerTrigger, ChatDensity, ChatLayout, ChatLayoutScrollButton,
    ChatMessage, ChatMessageBubble, ChatMessageBubbleVariant, ChatMessageList, ChatMessageMetadata,
    ChatMessageSender, ChatMessageStatus, ChatPastedTextToken, ChatScrollHandle, ChatSendButton,
    ChatSystemMessage, ChatSystemMessageVariant, ChatTokenizedText, ChatToolCall,
    ChatToolCallStatus, ChatToolCalls, Checkbox, CheckboxList, CheckboxListItem, Citation,
    CitationVariant, ClickableCard, Code, CodeBlock, CodeBlockContainer, CodeBlockSize, CodeColor,
    CodeLanguage, CodeSize, CodeTokenKind, Collapsible, CollapsibleChevronPosition,
    CollapsibleDensity, CollapsibleGroup, CollapsibleGroupType, ColumnWidth, CommandPalette,
    CommandPaletteEmpty, CommandPaletteFooter, CommandPaletteGroup, CommandPaletteInput,
    CommandPaletteItem, CommandPaletteList, CommentPin, CommentUser, CommentUserKind,
    ComplexSelector, ContainScroll, ContextMenu, ContextMenuCheckboxItem, ContextMenuDivider,
    ContextMenuGroup, ContextMenuItem, ContextMenuRadioGroup, ContextMenuRadioItem,
    ContextMenuSubMenu, ControlSize, DateInput, DateInputEntryError, DateInputFormat, DateRange,
    DateRangeInput, DateRangePreset, DateTimeInput, Dialog, DialogHeader, DialogPosition,
    DialogPurpose, DialogVariant, Divider, DividerVariant, Drawer, DrawerHeader, DrawerSide,
    DropdownMenu, DropdownMenuCheckboxItem, DropdownMenuDivider, DropdownMenuEntry,
    DropdownMenuGroup, DropdownMenuItem, DropdownMenuItemVariant, DropdownMenuRadioGroup,
    DropdownMenuRadioItem, DropdownMenuSubMenu, DropdownMenuSubMenuPresentation, EdgeCompensation,
    ElementSize, Elevation, EmptyState, EnterKeyHint, EntryErrorBehavior, FieldStatus,
    FieldStatusPlacement, FieldStatusVariant, FileInput, FileInputMode, FormLayout,
    FormLayoutDirection, FormOptionality, Grid, GridAlign, GridColumns, GridRepeat, GridSpan,
    GridSpanColumns, HStack, Heading, HeadingType, HourFormat, HoverCard, HoverCardFocusTrigger,
    Icon, IconButton, IconColor, IconName, IconSize, InfoTip, InfoTipSize, InputGroup,
    InputGroupText, InputStatus, InputStatusType, ItemAlign, Kbd, Layout, LayoutContent,
    LayoutFooter, LayoutHeader, LayoutHeight, LayoutPanel, Lightbox, LightboxMedia, Link, List,
    ListDensity, ListEdge, ListItem, ListStyle, Markdown, MarkdownCode, MarkdownContentAlign,
    MarkdownDensity, MarkdownDisplay, MarkdownHeadings, MarkdownImage, MarkdownMath,
    MarkdownSource, MediaTheme, MediaThemeMode, MenuBar, MetadataLabelPosition, MetadataList,
    MetadataListColumns, MetadataListItem, MobileNav, MobileNavSide, MobileNavToggle, MoreMenu,
    MultiSelector, MultiSelectorItem, MultiSelectorTriggerDisplay, NavHeadingMenu,
    NavHeadingMenuItem, NavIcon, NumberInput, NumberInputEntryError, OpenContextMenu, Outline,
    OutlineDensity, OutlineItem, OverflowCollapse, OverflowList, Overlay, OverlayAlign,
    OverlayPosition, OverlayScrim, OverlayShowOn, PageRangeItem, Pagination, PaginationSize,
    PaginationVariant, PillPlacement, Popover, PopoverAlignment, PopoverPlacement, PowerSearch,
    PowerSearchChange, PowerSearchChangeKind, PowerSearchConfig, PowerSearchCustomField,
    PowerSearchCustomInput, PowerSearchDateUnit, PowerSearchDay, PowerSearchEntity,
    PowerSearchField, PowerSearchFilter, PowerSearchHandle, PowerSearchInput, PowerSearchNumbers,
    PowerSearchOperator, PowerSearchOption, PowerSearchRelativeDate, PowerSearchRenderItem,
    PowerSearchResultCount, PowerSearchValue, ProgressBar, ProgressBarVariant, RadioList,
    RadioListItem, ReorderMove, Reorderable, Resizable, ResizableState, ResizeHandle,
    ResizeHandlePosition, ScrollAxis, ScrollGlide, ScrollableArea, ScrollableAreaRole,
    SearchSource, SearchableItem, Section, SectionDivider, SectionVariant, SegmentedControl,
    SegmentedControlItem, SegmentedControlLayout, SelectableCard, SelectableCardGroup,
    SelectableCardGroupType, Selector, SelectorDivider, SelectorEntry, SelectorIndicatorPosition,
    SelectorOption, SelectorOptionLayout, SelectorSection, SelectorVariant, SideNav,
    SideNavCollapseButton, SideNavHeading, SideNavItem, SideNavSection, Skeleton, SkeletonRadius,
    Slider, SliderMark, SliderValue, SliderValueDisplay, SpacingStep, Spinner, SpinnerShade,
    SpinnerSize, Stack, StackAlign, StackItem, StackItemSize, StackWrap, StatusDot,
    StatusDotVariant, Step, StepIndicator, StepIndicatorPosition, StepStatus, Stepper,
    StepperCollapsedVariant, StepperDensity, Switch, SwitchLabelPosition, SwitchLabelSpacing, Tab,
    TabList, TabListEdge, TabListLayout, TabListOverflow, TabMenu, TabMenuOption, Table, TableBody,
    TableCell, TableColumn, TableColumnAlign, TableColumnOption, TableColumnSettings, TableDensity,
    TableDividers, TableFilter, TableFilterValue, TableFilterVariant, TableFooter, TableHeader,
    TableHeaderCell, TableLoadTrigger, TablePagination, TablePaginationAlign,
    TablePaginationPosition, TablePaginationVariant, TableRow, TableRowStatus,
    TableSelectionToolbar, TableSortDirection, TableSortEntry, TableTextOverflow, TableTreeIndent,
    TableVerticalAlign, Text, TextArea, TextColor, TextInput, TextJustify, TextRole, TextSize,
    TextWeight, Thumbnail, ThumbnailShowRemoveOn, TimeInput, TimeInputEntryError, Timer,
    TimerFormat, Timestamp, TimestampFormat, TimestampTooltipEntry, TimestampTooltipFormat,
    TitleBar, Toast, ToastCollisionBehavior, ToastContent, ToastDismissReason, ToastHandle,
    ToastInset, ToastOptions, ToastPosition, ToastType, ToastViewport, ToggleButton,
    ToggleButtonGroup, ToggleButtonGroupType, ToggleMenuBar, Token, TokenColor, Tokenizer,
    TokenizerChange, TokenizerChangeKind, TokenizerOverflowBehavior, Toolbar, Tooltip,
    TooltipFocusTrigger, TopNav, TopNavHeading, TopNavItem, TopNavMegaMenu,
    TopNavMegaMenuFeaturedCard, TopNavMegaMenuItem, TopNavMenu, TopNavMenuItem, TransferList,
    TransferListCommitBehavior, TransferListOption, TransferListSelector, TreeList,
    TreeListDensity, TreeListItem, TreeListVariant, Typeahead, TypeaheadItem, VStack,
    VisuallyHidden, page_range, paginate, shortcut, show_toast,
};
pub use fade::on_background;
/// The dates [`Calendar`], [`DateInput`] and [`DateRangeInput`] pick from,
/// the days their weeks start on, the times [`TimeInput`] takes, and the
/// dates with a time [`DateTimeInput`] takes.
pub use jiff::civil::{Date, DateTime, Time, Weekday};
pub use styled::AsterismStyled;
pub use theme::{ActiveTheme, ColorExt, Theme, ThemeSource, shadows};
pub use tokens::Mode;

/// Initialize GPUI Kit's foundation and the Astryx theme.
///
/// Call once, before opening windows. The theme starts on Astryx's default
/// theme, following the system light or dark appearance.
pub fn init(cx: &mut App) {
    gpui_kit::base::init(cx);
    scope::init(cx);
    theme::init(cx);
    components::init(cx);
}

/// Open a window whose content follows the Astryx theme.
///
/// Like [`gpui_kit::open_window`], the window gets GPUI Kit's `Root` (overlay
/// hosting, Tab navigation). The theme also tracks the window's light or dark
/// appearance while [`Theme::follows_system`] is on. The window opens
/// asynchronously, as GPUI's own windows do: the task resolves to the window
/// and the content entity. In an async context, call this inside `cx.update`.
pub fn open_window<V: Render>(
    options: WindowOptions,
    cx: &mut App,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static,
) -> Task<Result<(AnyWindowHandle, Entity<V>)>> {
    gpui_kit::open_window(options, cx, |window, cx| {
        Theme::sync_system_appearance(window.appearance(), cx);
        window
            .observe_window_appearance(|window, cx| {
                Theme::sync_system_appearance(window.appearance(), cx);
            })
            .detach();
        build(window, cx)
    })
}
