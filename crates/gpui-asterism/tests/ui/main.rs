//! Headless interaction tests: real GPUI windows, simulated input.

// GPUI's test macro expands to `gpui::` paths.
extern crate gpui_kit as gpui;

mod accessibility;
mod animated_layout;
mod app_shell;
mod avatars;
mod bottom_sheet;
mod buttons;
mod calendar;
mod cards;
mod carousel;
mod chat;
mod code_block;
mod collapsible;
mod command_palette;
mod common;
mod complex_selector;
mod context_menus;
mod date_input;
mod date_range_input;
mod date_time_input;
mod dialogs;
mod display;
mod drawers;
mod fields;
mod file_input;
mod layer_order;
mod layers;
mod layout;
mod lightbox;
mod links;
mod lists;
mod markdown;
// macOS shows the menus itself.
#[cfg(not(target_os = "macos"))]
mod menu_bar;
mod menus;
mod nested;
mod notices;
mod number_input;
mod opening_a_menu;
mod outline;
mod pagination;
mod popovers;
mod power_search;
mod resizing;
mod scrolling;
mod segmented_control;
mod selecting_text;
mod selectors;
mod side_nav;
mod slider;
mod stepper;
mod table_filters;
mod tables;
mod tabs;
mod text_fields;
mod themes;
mod time_input;
#[cfg(target_os = "linux")]
mod title_bar;
mod toggles;
mod tokenizer;
mod toolbars;
mod tooltips;
mod top_nav;
mod transfer_list;
mod transfer_list_selector;
mod trees;
mod typeahead;
