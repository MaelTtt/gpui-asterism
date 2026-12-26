//! `TransferListSelector`.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_asterism::{IntoElement, SharedString, TestAppContext, VisualTestContext};

use crate::common::*;

use gpui_asterism::{TransferListCommitBehavior, TransferListOption, TransferListSelector};

/// The values applied, and how many times some were reported.
#[derive(Clone)]
struct Applied {
    value: Rc<RefCell<Vec<SharedString>>>,
    reports: Rc<Cell<u32>>,
    loading: Rc<Cell<bool>>,
}

fn applied(names: &[&'static str]) -> Applied {
    Applied {
        value: Rc::new(RefCell::new(names.iter().map(|&n| n.into()).collect())),
        reports: Rc::default(),
        loading: Rc::default(),
    }
}

/// A selector of columns, open, that applies what it reports.
fn open<'a>(
    cx: &'a mut TestAppContext,
    applied: &Applied,
    behavior: TransferListCommitBehavior,
) -> &'a mut VisualTestContext {
    let applied = applied.clone();
    let cx = mount_in_root(cx, move || {
        let kept = applied.clone();
        TransferListSelector::new("columns", "Columns")
            .options([
                TransferListOption::new("name", "Name"),
                TransferListOption::new("status", "Status"),
                TransferListOption::new("owner", "Owner"),
            ])
            .value(applied.value.borrow().clone())
            .commit_behavior(behavior)
            .loading(applied.loading.get())
            .has_clear(true)
            .on_change(move |next, window, _| {
                *kept.value.borrow_mut() = next.to_vec();
                kept.reports.set(kept.reports.get() + 1);
                window.refresh();
            })
            .into_any_element()
    });
    activate(cx);
    press_settled(cx, "tab");
    reopen(cx);
    cx
}

fn settle_popup(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        settle(cx);
    }
}

fn reopen(cx: &mut VisualTestContext) {
    press_settled(cx, "enter");
    settle_popup(cx);
    assert!(is_open(cx));
}

/// Clicks, and lets focus follow the button a transfer takes away.
fn click_settled(cx: &mut VisualTestContext, label: &str) {
    click_label(cx, label);
    cx.update(|window, cx| window.simulate_next_frame(cx));
    settle_popup(cx);
}

fn shows(cx: &mut VisualTestContext, button: &str) -> bool {
    shown_buttons(cx).iter().any(|shown| shown == button)
}

fn is_open(cx: &mut VisualTestContext) -> bool {
    shows(cx, "Clear")
}

#[gpui::test]
fn changes_are_reported_as_they_are_made(cx: &mut TestAppContext) {
    let applied = applied(&["name"]);
    let cx = open(cx, &applied, TransferListCommitBehavior::Immediate);
    assert!(!shows(cx, "Apply") && !shows(cx, "Cancel"));
    click_settled(cx, "Add Owner");
    assert_eq!(*applied.value.borrow(), ["name", "owner"]);
    click_settled(cx, "Remove Name");
    assert_eq!(*applied.value.borrow(), ["owner"]);
    assert_eq!(applied.reports.get(), 2);
    assert!(is_open(cx));
}

#[gpui::test]
fn staged_changes_wait_for_apply(cx: &mut TestAppContext) {
    let applied = applied(&["name"]);
    let cx = open(cx, &applied, TransferListCommitBehavior::Staged);
    click_settled(cx, "Add Owner");
    click_settled(cx, "Remove Name");
    assert!(shows(cx, "Remove Owner") && shows(cx, "Add Name"));
    assert_eq!(
        (applied.reports.get(), applied.value.borrow().len()),
        (0, 1)
    );
    click_settled(cx, "Apply");
    assert_eq!(*applied.value.borrow(), ["owner"]);
    assert_eq!(applied.reports.get(), 1);
    assert!(!is_open(cx));
    // Nothing changed since: applying closes it and reports nothing.
    reopen(cx);
    click_settled(cx, "Apply");
    assert_eq!(applied.reports.get(), 1);
    assert!(!is_open(cx));
}

#[gpui::test]
fn cancel_and_escape_drop_staged_changes(cx: &mut TestAppContext) {
    let applied = applied(&["name"]);
    let cx = open(cx, &applied, TransferListCommitBehavior::Staged);
    for escape in [false, true] {
        click_settled(cx, "Add Owner");
        assert!(shows(cx, "Remove Owner"));
        if escape {
            press_settled(cx, "escape");
            settle_popup(cx);
        } else {
            click_settled(cx, "Cancel");
        }
        assert!(!is_open(cx), "escape: {escape}");
        reopen(cx);
        assert!(shows(cx, "Add Owner"), "escape: {escape}");
    }
    assert_eq!(applied.reports.get(), 0);
}

#[gpui::test]
fn values_applied_elsewhere_replace_staged_ones(cx: &mut TestAppContext) {
    let applied = applied(&["name"]);
    let cx = open(cx, &applied, TransferListCommitBehavior::Staged);
    click_settled(cx, "Add Owner");
    *applied.value.borrow_mut() = vec!["status".into()];
    cx.update(|window, _| window.refresh());
    settle_popup(cx);
    assert!(shows(cx, "Remove Status") && shows(cx, "Add Owner"));
}

#[gpui::test]
fn while_loading_its_buttons_keep_focus_and_do_nothing(cx: &mut TestAppContext) {
    let applied = applied(&["name"]);
    let cx = open(cx, &applied, TransferListCommitBehavior::Immediate);
    for _ in 0..10 {
        if focused_button(cx).as_deref() == Some("Add Owner") {
            break;
        }
        press_settled(cx, "tab");
    }
    applied.loading.set(true);
    cx.update(|window, _| window.refresh());
    settle_popup(cx);
    assert_eq!(focused_button(cx).as_deref(), Some("Add Owner"));
    let button = written_node(cx, "Add Owner");
    assert!(button.is_disabled() && button.is_busy());
    press_settled(cx, "enter");
    click_settled(cx, "Clear");
    assert_eq!(applied.reports.get(), 0);
    assert_eq!(*applied.value.borrow(), ["name"]);
}
