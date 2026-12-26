//! `Pagination`, alone and under a table.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_asterism::{
    AnyElement, Button, IntoElement, Pagination, PaginationVariant, ParentElement as _,
    Styled as _, Table, TableColumn, TablePagination, TablePaginationPosition, TableRow,
    TestAppContext, div, paginate, px,
};

use crate::common::*;

/// A pagination across the 300px harness whose page lives in `page`; each
/// page asked for is pushed to `reported`.
fn pagination(
    page: &Rc<Cell<usize>>,
    reported: &Rc<RefCell<Vec<usize>>>,
    configure: impl Fn(Pagination) -> Pagination + 'static,
) -> impl Fn() -> AnyElement + 'static {
    let (page, reported) = (page.clone(), reported.clone());
    move || {
        let (store, reported) = (page.clone(), reported.clone());
        configure(
            Pagination::new("pages", page.get()).on_change(move |next, _, _| {
                reported.borrow_mut().push(*next);
                store.set(*next);
            }),
        )
        .into_any_element()
    }
}

// With five pages of md buttons 32px tall and 4px apart: previous, the
// pages (each about 31px wide), then next.
const PAGE_Y: f32 = 16.0;

const PREVIOUS_X: f32 = 16.0;

fn page_x(n: usize) -> f32 {
    36.0 + (n - 1) as f32 * 35.0 + 15.0
}

const NEXT_X: f32 = 227.0;

#[gpui::test]
fn pagination_pages_go_to_the_page_clicked(cx: &mut TestAppContext) {
    let page = Rc::new(Cell::new(1));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(cx, pagination(&page, &reported, |p| p.total_pages(5)));

    // Previous is disabled on the first page.
    click(cx, PREVIOUS_X, PAGE_Y);
    assert!(reported.borrow().is_empty());
    click(cx, page_x(3), PAGE_Y);
    assert_eq!(*reported.borrow(), [3]);
    click(cx, NEXT_X, PAGE_Y);
    click(cx, NEXT_X, PAGE_Y);
    assert_eq!(*reported.borrow(), [3, 4, 5]);
    // Next is disabled on the last page; previous goes back.
    click(cx, NEXT_X, PAGE_Y);
    click(cx, PREVIOUS_X, PAGE_Y);
    assert_eq!(*reported.borrow(), [3, 4, 5, 4]);
}

#[gpui::test]
fn pagination_steps_stop_at_the_ends(cx: &mut TestAppContext) {
    let page = Rc::new(Cell::new(2));
    let reported = Rc::new(RefCell::new(Vec::new()));
    // Only previous and next, side by side.
    let cx = mount(
        cx,
        pagination(&page, &reported, |p| {
            p.total_pages(9).step(4).variant(PaginationVariant::None)
        }),
    );
    click(cx, 52.0, PAGE_Y);
    click(cx, 52.0, PAGE_Y);
    assert_eq!(*reported.borrow(), [6, 9], "the second step stops at 9");
    click(cx, PREVIOUS_X, PAGE_Y);
    click(cx, PREVIOUS_X, PAGE_Y);
    assert_eq!(*reported.borrow(), [6, 9, 5, 1], "and back at 1");
}

#[gpui::test]
fn a_disabled_pagination_reports_nothing(cx: &mut TestAppContext) {
    let page = Rc::new(Cell::new(2));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(
        cx,
        pagination(&page, &reported, |p| p.total_pages(5).disabled(true)),
    );
    click(cx, PREVIOUS_X, PAGE_Y);
    click(cx, page_x(4), PAGE_Y);
    click(cx, NEXT_X, PAGE_Y);
    assert!(reported.borrow().is_empty());
}

#[gpui::test]
fn pagination_dots_follow_the_arrow_keys(cx: &mut TestAppContext) {
    let page = Rc::new(Cell::new(2));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(
        cx,
        pagination(&page, &reported, |p| {
            p.total_pages(4).variant(PaginationVariant::Dots)
        }),
    );
    activate(cx);
    // Previous is the first stop on page 2; the dots are one stop after it,
    // entered on the current page.
    press(cx, "tab");
    press(cx, "tab");
    press(cx, "right");
    assert_eq!(*reported.borrow(), [3]);
    press(cx, "right");
    press(cx, "right");
    assert_eq!(*reported.borrow(), [3, 4, 1], "wraps past the last dot");
    press(cx, "left");
    assert_eq!(*reported.borrow(), [3, 4, 1, 4]);
    press(cx, "home");
    press(cx, "down");
    press(cx, "end");
    assert_eq!(*reported.borrow(), [3, 4, 1, 4, 1, 4]);
}

#[gpui::test]
fn pagination_comes_back_from_a_page_past_the_end(cx: &mut TestAppContext) {
    let page = Rc::new(Cell::new(10));
    let reported = Rc::new(RefCell::new(Vec::new()));
    // The page count wins over the items'.
    let cx = mount(
        cx,
        pagination(&page, &reported, |p| {
            p.total_pages(5)
                .total_items(1000)
                .variant(PaginationVariant::None)
        }),
    );
    click(cx, PREVIOUS_X, PAGE_Y);
    click(cx, 52.0, PAGE_Y);
    assert_eq!(*reported.borrow(), [5], "and there is no next page");
}

#[gpui::test]
fn the_pagination_page_box_goes_to_the_page_typed(cx: &mut TestAppContext) {
    let page = Rc::new(Cell::new(1));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(
        cx,
        pagination(&page, &reported, |p| {
            p.total_pages(12).variant(PaginationVariant::Input)
        }),
    );
    activate(cx);
    // First and previous are disabled on page 1: Tab lands in the box.
    press(cx, "tab");
    press(cx, "end");
    press(cx, "backspace");
    cx.simulate_input("7");
    draw(cx);
    assert!(reported.borrow().is_empty(), "typing only drafts");
    press(cx, "enter");
    assert_eq!(*reported.borrow(), [7]);
    // Past the last page, the entry lands on it.
    press(cx, "end");
    press(cx, "backspace");
    cx.simulate_input("40");
    draw(cx);
    press(cx, "enter");
    assert_eq!(*reported.borrow(), [7, 12]);
}

#[gpui::test]
fn choosing_a_page_size_goes_back_to_page_one(cx: &mut TestAppContext) {
    let page = Rc::new(Cell::new(3));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let sizes = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let sizes = sizes.clone();
        pagination(&page, &reported, move |p| {
            let sizes = sizes.clone();
            p.total_items(240)
                .page_size(10)
                .page_size_options([10, 25, 50])
                .variant(PaginationVariant::None)
                .on_page_size_change(move |size, _, _| sizes.borrow_mut().push(*size))
        })
    });
    activate(cx);
    // The selector comes first; typeahead on its closed trigger picks.
    press(cx, "tab");
    press_settled(cx, "5");
    assert_eq!(*sizes.borrow(), [50]);
    assert_eq!(*reported.borrow(), [1]);
}

#[gpui::test]
fn pagination_with_no_items_draws_no_controls(cx: &mut TestAppContext) {
    let page = Rc::new(Cell::new(2));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(cx, pagination(&page, &reported, |p| p.total_items(0)));
    // Where previous would be.
    click(cx, PREVIOUS_X, PAGE_Y);
    assert!(reported.borrow().is_empty());
}

const PEOPLE: [&str; 5] = ["Ada", "Alan", "Grace", "Edsger", "Barbara"];

/// A table of [`PEOPLE`], `per_page` a page, with its pagination at
/// `position`, then a button that counts its presses in `after`.
fn paged_table(
    page: &Rc<Cell<usize>>,
    reported: &Rc<RefCell<Vec<usize>>>,
    after: &Rc<Cell<usize>>,
    per_page: usize,
    position: TablePaginationPosition,
) -> impl Fn() -> AnyElement + 'static {
    let (page, reported, after) = (page.clone(), reported.clone(), after.clone());
    move || {
        let (store, reported, after) = (page.clone(), reported.clone(), after.clone());
        div()
            .w(px(300.0))
            .child(
                Table::new("people")
                    .columns([TableColumn::new("name", "Name")])
                    .rows(
                        paginate(&PEOPLE, page.get(), per_page)
                            .iter()
                            .map(|name| TableRow::new(*name).cell(*name)),
                    )
                    .pagination(
                        TablePagination::new(page.get())
                            .total_items(PEOPLE.len())
                            .page_size(per_page)
                            .position(position)
                            .on_change(move |next, window, _| {
                                reported.borrow_mut().push(*next);
                                store.set(*next);
                                window.refresh();
                            }),
                    ),
            )
            .child(
                Button::new("after", "After").on_click(move |_, _, _| after.set(after.get() + 1)),
            )
            .into_any_element()
    }
}

#[gpui::test]
fn table_pagination_moves_through_the_pages(cx: &mut TestAppContext) {
    let page = Rc::new(Cell::new(1));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let after = Rc::new(Cell::new(0));
    let cx = mount_in_root(
        cx,
        paged_table(&page, &reported, &after, 2, TablePaginationPosition::Below),
    );
    // Previous is disabled on page 1: the pages 1 to 3, then next.
    press(cx, "tab");
    press(cx, "tab");
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(*reported.borrow(), [3]);
    assert_eq!(paginate(&PEOPLE, page.get(), 2), ["Barbara"]);
    // Next is disabled on the last page, so Tab leaves the controls.
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(after.get(), 1);
    assert_eq!(*reported.borrow(), [3]);
}

#[gpui::test]
fn table_pagination_draws_on_both_sides(cx: &mut TestAppContext) {
    let page = Rc::new(Cell::new(1));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let after = Rc::new(Cell::new(0));
    let cx = mount_in_root(
        cx,
        paged_table(&page, &reported, &after, 2, TablePaginationPosition::Both),
    );
    // Above: pages 1 to 3 and next; then the same below.
    for _ in 0..4 {
        press(cx, "tab");
    }
    press(cx, "enter");
    assert_eq!(*reported.borrow(), [2]);
    // Page 2 enables previous on both sides: 5 stops each. Focus stays on
    // the upper next; four more stops reach the lower page 3.
    for _ in 0..4 {
        press(cx, "tab");
    }
    press(cx, "enter");
    assert_eq!(*reported.borrow(), [2, 3]);
    assert_eq!(after.get(), 0);
}

#[gpui::test]
fn table_pagination_hides_on_a_single_page(cx: &mut TestAppContext) {
    let page = Rc::new(Cell::new(1));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let after = Rc::new(Cell::new(0));
    let cx = mount_in_root(
        cx,
        paged_table(&page, &reported, &after, 5, TablePaginationPosition::Below),
    );
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(after.get(), 1);
    assert!(reported.borrow().is_empty());
}
