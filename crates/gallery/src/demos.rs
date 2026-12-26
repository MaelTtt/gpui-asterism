//! The examples of each component, in the order the library lists them.

mod buttons;
mod cards;
mod chat;
mod choices;
mod dates;
mod display;
mod fields;
mod layout;
mod lists;
mod menus;
mod navigation;
mod notices;
mod overlays;
mod search;
mod selectors;
mod table;
mod text;

use gpui_asterism::{AnyElement, Context};

use crate::Gallery;

/// A component's example.
pub(crate) struct Example {
    pub(crate) title: &'static str,
    pub(crate) description: &'static str,
    pub(crate) draw: Draw,
}

type Draw = fn(&Gallery, &mut Context<'_, Gallery>) -> AnyElement;

const fn example(title: &'static str, description: &'static str, draw: Draw) -> Example {
    Example {
        title,
        description,
        draw,
    }
}

pub(crate) const EXAMPLES: &[Example] = &[
    example(
        "Button",
        "Variants, sizes, icons, loading and children.",
        Gallery::buttons,
    ),
    example(
        "ButtonGroup",
        "Related actions joined into one control; arrow keys move between them.",
        Gallery::button_groups,
    ),
    example(
        "ToggleButton",
        "Buttons that stay pressed, alone or as a single or multiple choice.",
        Gallery::toggle_buttons,
    ),
    example("Badge", "Status and decorative colors.", Gallery::badges),
    example(
        "Token",
        "Removable, clickable and link tokens in every color and size.",
        Gallery::tokens,
    ),
    example(
        "StatusDot",
        "Statuses, a pulse for activity, and a tooltip on hover.",
        Gallery::status_dots,
    ),
    example(
        "FieldStatus",
        "A field's message, attached under a control or detached with an icon.",
        Gallery::field_statuses,
    ),
    example(
        "Icon",
        "The theme's icons by their meaning, or an SVG of your own.",
        Gallery::icons,
    ),
    example(
        "NavIcon",
        "An accent circle for a navigation header's icon.",
        Gallery::nav_icons,
    ),
    example(
        "Breadcrumbs",
        "The trail to the current page; links underline on hover.",
        Gallery::breadcrumbs,
    ),
    example(
        "Stepper",
        "Progress through a flow; click a step to go there. Too narrow for its labels, it collapses to the current step with previous and next buttons.",
        Gallery::steppers,
    ),
    example(
        "Citation",
        "Sources as numbered badges or titled chips; linked ones open their URL.",
        Gallery::citations,
    ),
    example(
        "Link",
        "URLs, actions, underlines, external and disabled links.",
        Gallery::links,
    ),
    example(
        "Kbd",
        "Keyboard shortcuts; modifiers follow the platform.",
        Gallery::shortcuts,
    ),
    example(
        "Blockquote",
        "Quotations beside a rule, with an attribution.",
        Gallery::quotes,
    ),
    example(
        "Code",
        "Code in running text: primary, secondary, inherited size.",
        Gallery::codes,
    ),
    example(
        "CodeBlock",
        "Read-only JSON or Rust in syntax colors, to select or copy; a title, line numbers and marked lines.",
        Gallery::code_blocks,
    ),
    example(
        "Markdown",
        "A Markdown source in the theme's type and components: lists, tasks, tables, code and citations, whole or as it streams in.",
        Gallery::markdown,
    ),
    example(
        "EmptyState",
        "What a view shows with nothing in it; default and compact.",
        Gallery::empty_states,
    ),
    example(
        "Center",
        "Content centered on both axes or one, with spacing-step padding.",
        Gallery::centers,
    ),
    example(
        "AspectRatio",
        "Boxes as wide as their container and as tall as a ratio.",
        Gallery::ratios,
    ),
    example(
        "Carousel",
        "A row that scrolls sideways by its buttons, a swipe, Shift and the wheel, or the arrow keys; one snaps to its cards, one goes around.",
        Gallery::carousels,
    ),
    example(
        "OverflowList",
        "A row that folds what does not fit into a menu; drag the slider to change its room.",
        Gallery::overflow_lists,
    ),
    example(
        "Overlay",
        "Content over media on a scrim: always, on hover or focus, or as a strip; drawn for the scrim's surface.",
        Gallery::overlays,
    ),
    example(
        "Avatar",
        "Initials, icon, sizes, shapes, status and groups; hover for the name.",
        Gallery::avatars,
    ),
    example(
        "ChatMessageList",
        "A conversation: bubbles by sender, in groups, with names, times, delivery status and the tools called; press the calls to list them.",
        Gallery::chat,
    ),
    example(
        "ChatComposer",
        "Where a message is written: @ and / open menus, Enter sends, and the button then stops the answer; files in a drawer, and a flat one with a warning.",
        Gallery::composer,
    ),
    example(
        "ChatLayout",
        "A whole conversation over its composer: it follows new messages until you scroll up, and a button then leads back and tells of new ones.",
        Gallery::chat_layout,
    ),
    example(
        "CommentPin",
        "The avatar-first anchor of a comment thread or a group; click the first to highlight it.",
        Gallery::comment_pins,
    ),
    example(
        "Switch and Checkbox",
        "Controlled; click or use Tab and Space.",
        Gallery::controls,
    ),
    example(
        "Banner",
        "Statuses, actions, dismissal and collapsible details.",
        Gallery::banners,
    ),
    example(
        "Toast",
        "Notifications in the window's corner: info hides itself, errors stay; hover or focus holds the timer, F6 reaches the newest.",
        Gallery::toasts,
    ),
    example(
        "Popover",
        "Click a trigger or press Enter; Escape closes.",
        Gallery::popovers,
    ),
    example(
        "Selector",
        "Controlled dropdown field; arrows, typeahead, search and clear.",
        Gallery::selectors,
    ),
    example(
        "ComplexSelector",
        "A selector's field over a popup of your own; here a berth to pick on either quay.",
        Gallery::complex_selectors,
    ),
    example(
        "MultiSelector",
        "Pick any number of options; the list stays open, and the selected ones come first the next time it opens.",
        Gallery::multi_selectors,
    ),
    example(
        "DropdownMenu",
        "Click a trigger or press Down; arrows, Home, End and letters move. The three dots are a MoreMenu.",
        Gallery::menus,
    ),
    example(
        "ContextMenu",
        "Right-click the card for a menu at the pointer, or press Shift-F10 or the Menu key from the button inside.",
        Gallery::context_menus,
    ),
    example(
        "Tooltip",
        "Rest the pointer on a trigger, or Tab to it.",
        Gallery::tooltips,
    ),
    example(
        "HoverCard",
        "Richer content on hover or focus; the pointer can move onto the card.",
        Gallery::hover_cards,
    ),
    example(
        "Outline",
        "A table of contents that follows the article's scroll; click a heading to jump to it.",
        Gallery::outlines,
    ),
    example(
        "Dialog",
        "Modal; focus stays inside until it closes.",
        Gallery::dialogs,
    ),
    example(
        "AlertDialog",
        "A confirmation: Cancel takes focus, Escape cancels, the backdrop does not; and an inline preview.",
        Gallery::alerts,
    ),
    example(
        "CommandPalette",
        "Type to filter, arrows to move, Enter to run; and an inline preview with a chosen command and shortcuts.",
        Gallery::palettes,
    ),
    example(
        "Lightbox",
        "Click a picture to see it whole. Double-click to zoom in there, drag to move it, and use the arrow keys for the next one.",
        Gallery::lightboxes,
    ),
    example(
        "Drawer",
        "An inspector panel: pick a host to see its details. From either edge, with or without a scrim.",
        Gallery::drawers,
    ),
    example(
        "BottomSheet",
        "Panels that rise from the bottom of the window. Pull one down by the bar at its top to close it. The notices also rest at half the window, or with only their top showing, and picking a crossing opens a second sheet over the first.",
        Gallery::bottom_sheets,
    ),
    example(
        "AppShell",
        "Navigation above and beside content that scrolls. In a window under 1536 pixels wide, the second one's navigation folds into a drawer that a button in its bar opens.",
        Gallery::app_shells,
    ),
    example(
        "TopNav",
        "A bar across the top: a heading that links or opens a menu, items, and actions at the end. Rest the pointer on North harbor or press it to pick another; Traffic opens a list and Services a panel under the whole bar.",
        Gallery::top_navs,
    ),
    example(
        "SideNav",
        "Collapsible navigation sidebar with sections, nesting and icon rail.",
        Gallery::side_navs,
    ),
    example(
        "Table",
        "Sortable, selectable, expandable data table in a Card plus a children-mode summary.",
        Gallery::tables,
    ),
    example(
        "Thumbnail",
        "Image attachments: open on click, remove on hover or focus; uploading, loading, empty and disabled.",
        Gallery::thumbnails,
    ),
    example(
        "Typography",
        "Text roles, headings and color roles.",
        Gallery::typography,
    ),
    example(
        "RadioList",
        "Controlled; one option of several.",
        Gallery::radios,
    ),
    example(
        "CheckboxList",
        "Controlled; any number of options, a press anywhere on a row toggles it.",
        Gallery::checkbox_lists,
    ),
    example(
        "SegmentedControl",
        "Controlled; the selection slides between segments.",
        Gallery::segmented,
    ),
    example(
        "List",
        "Rows with content, selection, dividers and numbers.",
        Gallery::lists,
    ),
    example(
        "TreeList",
        "Nested rows with guide lines; arrows move between rows, expand and collapse them.",
        Gallery::trees,
    ),
    example(
        "TabList",
        "Controlled; arrows move between tabs, Enter picks; too many tabs scroll; in a card the labels can start on its content line.",
        Gallery::tabs,
    ),
    example(
        "TextInput",
        "Controlled; labels, statuses, sizes, masking, clear and start icon.",
        Gallery::inputs,
    ),
    example(
        "Typeahead",
        "Type to search, arrows to move, Enter to pick; the value shows as a token, which a press or Enter edits and Backspace clears.",
        Gallery::typeaheads,
    ),
    example(
        "PowerSearch",
        "Type a field (\"crew\") and Enter to give it a value, or a value (\"late\") to pick its filter from the list; press a token to edit it, Backspace to take the last one off.",
        Gallery::power_searches,
    ),
    example(
        "Tokenizer",
        "Type to search and Enter to add; each item is a token, on as many lines as they take, on one until the field has focus, or on one that scrolls in a group.",
        Gallery::tokenizers,
    ),
    example(
        "TransferList",
        "Move options across with their buttons, search both lists, and put the chosen ones in order by their handles.",
        Gallery::transfer_lists,
    ),
    example(
        "TransferListSelector",
        "A TransferList in a field's popup; changes wait for Apply, or are made as you go.",
        Gallery::transfer_list_selectors,
    ),
    example(
        "FileInput",
        "Press to open the system's file dialog, or drop files on the dashed area; files of the wrong type or size are left out and named under the field.",
        Gallery::file_inputs,
    ),
    example(
        "FormLayout",
        "Labels beside their fields in a shared column, or fields stacked and in rows; markers only where a field differs from the form's default.",
        Gallery::forms,
    ),
    example(
        "InputGroup",
        "An input joined with text and button addons; the group's size, status and disabled state carry to its members.",
        Gallery::input_groups,
    ),
    example(
        "ScrollableArea",
        "A viewport that scrolls its padded content; it takes keyboard focus, and arrow, Page, Home and End keys, only while its content overflows.",
        Gallery::scrollable_areas,
    ),
    example(
        "MetadataList",
        "Labeled values beside or above their labels, in one column, several or a wrapping row; past its limit a toggle shows the rest.",
        Gallery::metadata_lists,
    ),
    example(
        "NumberInput",
        "Controlled; commits on Enter or blur, steppers, units, clear and statuses.",
        Gallery::numbers,
    ),
    example(
        "Calendar",
        "Controlled; a weekday with week numbers, and a stay across two months within a shortest and longest range.",
        Gallery::calendars,
    ),
    example(
        "DateInput",
        "Controlled; reads typed dates the locale's way, with a calendar in a popover, bounds, constraints, formats and statuses.",
        Gallery::date_inputs,
    ),
    example(
        "DateRangeInput",
        "Controlled; a range picked from a calendar in a popover, with presets, shortest and longest ranges, and statuses.",
        Gallery::date_range_inputs,
    ),
    example(
        "TimeInput",
        "Controlled; reads typed times the locale's way, with arrow-key steps, bounds, 12 or 24 hours, seconds and statuses.",
        Gallery::time_inputs,
    ),
    example(
        "DateTimeInput",
        "Controlled; a typed date with a calendar beside a typed time with preset times, wrapping when narrow, with bounds and statuses.",
        Gallery::date_time_inputs,
    ),
    example(
        "Pagination",
        "Controlled; page numbers with a page-size selector, count, page box, dots and cursor pages.",
        Gallery::pagination,
    ),
    example(
        "TextArea",
        "Controlled; rows, counter, statuses and sizes.",
        Gallery::areas,
    ),
    example(
        "ProgressBar",
        "Determinate with marks, variants, indeterminate and disabled.",
        Gallery::progress,
    ),
    example(
        "Slider",
        "Single, range, marks, vertical and disabled sliders.",
        Gallery::sliders,
    ),
    example(
        "Timer",
        "Time since mount or since an operation began, as compact units or a stopwatch clock; it redraws only when its text changes.",
        Gallery::timers,
    ),
    example(
        "Timestamp",
        "Relative, absolute and machine formats in a zone; relative ones and configured lines show a card with copyable lines on hover or focus.",
        Gallery::timestamps,
    ),
    example(
        "Spinner",
        "Sizes, shades and a label; slower under reduced motion.",
        Gallery::spinners,
    ),
    example(
        "Resizable",
        "Panels sized by a handle: drag, arrows, Home/End, Enter or double-click to collapse, snap points.",
        Gallery::resizables,
    ),
    example("Card", "Variants and elevation.", Gallery::cards),
    example(
        "ClickableCard",
        "One target: click, Enter or Space; a nested button keeps its own click.",
        Gallery::clickable_cards,
    ),
    example(
        "SelectableCard",
        "Toggles on a click, Space or Enter; a selected card shows its ring.",
        Gallery::selectable_cards,
    ),
    example(
        "SelectableCardGroup",
        "One choice moved by the arrow keys, one that clears when chosen again, or several toggled on their own; a disabled card cannot be chosen.",
        Gallery::card_groups,
    ),
    example(
        "Section and Toolbar",
        "Sections bleed to their card's edges; toolbar lanes, arrow keys between controls.",
        Gallery::sections,
    ),
    example(
        "Layout",
        "Header, panels, content and footer, inset by their container.",
        Gallery::layouts,
    ),
    example(
        "Divider",
        "Subtle, strong, labelled and vertical.",
        Gallery::dividers,
    ),
    example(
        "Stack",
        "Gaps, alignment, and items that fill the rest.",
        Gallery::stacks,
    ),
    example(
        "Grid",
        "Responsive columns that reflow, and items spanning rows and columns.",
        Gallery::grids,
    ),
    example(
        "Skeleton",
        "Placeholders pulsing in turn while content loads.",
        Gallery::skeletons,
    ),
    example(
        "Collapsible",
        "A group keeping one item open, and a standalone item.",
        Gallery::collapsibles,
    ),
];
