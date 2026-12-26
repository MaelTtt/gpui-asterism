//! `TitleBar`.

use std::{cell::Cell, rc::Rc};

use gpui_asterism::{
    IntoElement, Role, TestAppContext, VisualTestContext, test::TestQueryExt as _,
};

use crate::common::*;

use gpui_asterism::{Decorations, TitleBar};

#[gpui::test]
fn a_title_bar_draws_buttons_only_where_the_system_draws_none(cx: &mut TestAppContext) {
    let closed = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let closed = closed.clone();
        move || {
            let closed = closed.clone();
            TitleBar::new("bar")
                .title("Notes")
                .on_close(move |_, _, _| closed.set(closed.get() + 1))
                .into_any_element()
        }
    });
    let buttons = |cx: &mut VisualTestContext| -> Vec<String> {
        cx.update(|window, _| {
            window
                .find_all_by_role(Role::Button)
                .iter()
                .map(|button| button.label().unwrap().to_string())
                .collect()
        })
    };
    assert!(buttons(cx).is_empty());
    let decorate = |cx: &mut VisualTestContext, decorations| {
        let window = cx.update(|window, _| window.window_handle());
        cx.simulate_window_decorations_change(window, decorations);
        cx.run_until_parked();
        settle(cx);
    };
    let tiling = gpui_asterism::Tiling::default();
    decorate(cx, Decorations::Client { tiling });
    assert_eq!(buttons(cx), ["Minimize", "Maximize", "Close"]);
    click_label(cx, "Close");
    assert_eq!(closed.get(), 1);
    decorate(cx, Decorations::Server);
    assert!(buttons(cx).is_empty());
}
