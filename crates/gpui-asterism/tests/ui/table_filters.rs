//! Filters in a `Table`'s headers.

use std::{cell::RefCell, rc::Rc};

use gpui_asterism::{
    AnyElement, IntoElement, ParentElement as _, SharedString, Styled as _, Table, TableColumn,
    TableFilter, TableFilterValue, TableFilterVariant, TableRow, TestAppContext, div, px,
};

use crate::common::*;

type FilterReports = Rc<RefCell<Vec<(SharedString, Option<TableFilterValue>)>>>;

/// A table of orders whose one column filters with `filter`, placed by
/// `variant`, reporting each change into `reported` and keeping it.
fn filtered_table(
    filter: TableFilter,
    variant: TableFilterVariant,
    reported: &FilterReports,
) -> impl Fn() -> AnyElement + 'static {
    let values = Rc::new(RefCell::new(Vec::<(SharedString, TableFilterValue)>::new()));
    let reported = reported.clone();
    move || {
        let (values_out, reported) = (values.clone(), reported.clone());
        div()
            .w(px(300.0))
            .child(
                Table::new("orders")
                    .filter_variant(variant)
                    .filters(values.borrow().clone())
                    .on_filter_change(move |(key, next), window, _| {
                        reported.borrow_mut().push((key.clone(), next.clone()));
                        let mut values = values_out.borrow_mut();
                        values.retain(|(k, _)| k != key);
                        if let Some(next) = next {
                            values.push((key.clone(), next.clone()));
                        }
                        window.refresh();
                    })
                    .columns([TableColumn::new("name", "Customer").filter(filter.clone())])
                    .rows([TableRow::new("ada").cell("Ada Lovelace")]),
            )
            .into_any_element()
    }
}

#[gpui::test]
fn table_popover_filter_drafts_until_apply(cx: &mut TestAppContext) {
    let reported = FilterReports::default();
    let cx = mount_in_root(
        cx,
        filtered_table(TableFilter::text(), TableFilterVariant::Popover, &reported),
    );
    activate(cx);
    // The funnel opens the popover, and focus enters its field.
    press(cx, "tab");
    press(cx, "enter");
    cx.run_until_parked();
    draw(cx);
    cx.simulate_input("Ada");
    draw(cx);
    assert!(reported.borrow().is_empty(), "the popover only drafts");
    // Reset, then Apply.
    press(cx, "tab");
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(
        *reported.borrow(),
        [("name".into(), Some(TableFilterValue::from("Ada")))]
    );

    // Reopened, Reset clears the filter.
    press(cx, "tab");
    press(cx, "enter");
    cx.run_until_parked();
    draw(cx);
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(reported.borrow().last(), Some(&("name".into(), None)));
}

#[gpui::test]
fn table_inline_number_filter_applies_as_it_is_typed(cx: &mut TestAppContext) {
    let reported = FilterReports::default();
    let cx = mount_in_root(
        cx,
        filtered_table(
            TableFilter::integer().min(0.0),
            TableFilterVariant::Inline,
            &reported,
        ),
    );
    activate(cx);
    press(cx, "tab");
    cx.simulate_input("12");
    draw(cx);
    assert_eq!(
        reported.borrow().last(),
        Some(&("name".into(), Some(TableFilterValue::Number(12.0))))
    );
    // An empty draft is no number yet; it clears the filter on commit.
    press(cx, "backspace");
    press(cx, "backspace");
    assert_eq!(
        reported.borrow().last(),
        Some(&("name".into(), Some(TableFilterValue::Number(1.0))))
    );
    press(cx, "enter");
    assert_eq!(reported.borrow().last(), Some(&("name".into(), None)));
}

#[gpui::test]
fn table_multi_choice_filter_reports_every_choice(cx: &mut TestAppContext) {
    let reported = FilterReports::default();
    let choices = |values: &[&'static str]| {
        let values = values.iter().map(|v| SharedString::from(*v)).collect();
        Some(TableFilterValue::Choices(values))
    };
    let cx = mount_in_root(
        cx,
        filtered_table(
            TableFilter::choices([("paid", "Paid"), ("late", "Late")]),
            TableFilterVariant::Inline,
            &reported,
        ),
    );
    activate(cx);
    press(cx, "tab");
    // Select all is the first row, then Paid and Late.
    press_settled(cx, "down");
    press_settled(cx, "down");
    press_settled(cx, "enter");
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(
        *reported.borrow(),
        [
            ("name".into(), choices(&["paid"])),
            ("name".into(), choices(&["paid", "late"])),
        ]
    );
    // With nothing selected, the column is unfiltered.
    press_settled(cx, "home");
    press_settled(cx, "enter");
    assert_eq!(reported.borrow().last(), Some(&("name".into(), None)));
}
