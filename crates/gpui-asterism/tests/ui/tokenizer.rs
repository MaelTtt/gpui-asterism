//! `Tokenizer`.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_asterism::{
    Button, InputGroup, IntoElement, ParentElement as _, SearchSource, SearchableItem, Styled as _,
    TestAppContext, Tokenizer, TokenizerOverflowBehavior, VisualTestContext, div, px,
};

use crate::common::*;

/// A tokenizer's items, and what it reported.
#[derive(Clone, Default)]
struct TokenizerLog {
    value: Rc<RefCell<Vec<SearchableItem>>>,
    /// Each change, query, opening and focus move, in order.
    events: Rc<RefCell<Vec<String>>>,
    /// Whether the app leaves out what it is told to add or remove.
    refuses: Rc<Cell<bool>>,
}

impl TokenizerLog {
    fn with(labels: &[&str]) -> Self {
        let log = Self::default();
        *log.value.borrow_mut() = labels
            .iter()
            .map(|label| SearchableItem::new(label.to_lowercase(), (*label).to_owned()))
            .collect();
        log
    }

    fn take(&self) -> Vec<String> {
        self.events.take()
    }

    /// The changes alone.
    fn changes(&self) -> Vec<String> {
        let kinds = ["Add ", "Create ", "Remove "];
        let mut events = self.take();
        events.retain(|event| kinds.iter().any(|kind| event.starts_with(kind)));
        events
    }

    fn labels(&self) -> Vec<String> {
        let value = self.value.borrow();
        value.iter().map(|item| item.label().to_string()).collect()
    }
}

/// The field at the window's top-left corner, its frame from y 24 to 56 when
/// its tokens fit on a line, over a button.
fn mount_tokenizer<'a>(
    cx: &'a mut TestAppContext,
    log: &TokenizerLog,
    source: impl Into<SearchSource> + Clone + 'static,
    configure: impl Fn(Tokenizer) -> Tokenizer + 'static,
) -> &'a mut VisualTestContext {
    let log = log.clone();
    let cx = mount_in_root(cx, move || {
        let (held, note) = (log.clone(), log.events.clone());
        let noted = move |event: String| note.borrow_mut().push(event);
        let (queries, opens) = (noted.clone(), noted.clone());
        let (focused, blurred) = (noted.clone(), noted.clone());
        let field = Tokenizer::new("reviewers", "Reviewers", source.clone())
            .width(px(260.0))
            .value(log.value.borrow().clone())
            .on_change(move |change, _, _| {
                noted(format!("{:?} {}", change.kind, change.item.label()));
                if !held.refuses.get() {
                    held.value.borrow_mut().clone_from(&change.items);
                }
            })
            .on_change_query(move |query, _, _| queries(format!("query: {query}")))
            .on_open_change(move |open, _, _| opens(format!("open: {open}")))
            .on_focus(move |_, _, _| focused("focus".to_owned()))
            .on_blur(move |_, _, _| blurred("blur".to_owned()));
        div()
            .child(configure(field))
            .child(Button::new("after", "After"))
            .into_any_element()
    });
    activate(cx);
    settle_palette(cx);
    cx
}

/// An empty field's text.
const TOKENIZER: (f32, f32) = (150.0, 40.0);

#[gpui::test]
fn a_tokenizer_adds_and_removes_by_keyboard(cx: &mut TestAppContext) {
    let log = TokenizerLog::default();
    let cx = mount_tokenizer(cx, &log, team(), |field| field);
    press(cx, "tab");
    search_for(cx, "a");
    assert_eq!(commands(cx), ["Ada", "Alan", "Grace", "Barbara"]);
    press(cx, "down");
    press(cx, "enter");
    settle_palette(cx);
    assert_eq!(
        log.take(),
        [
            "focus",
            "query: a",
            "open: true",
            "Add Alan",
            "query: ",
            "open: false"
        ]
    );
    assert!(announces(cx, "Added Alan"));
    assert!(commands(cx).is_empty());
    // Focus is still in the text, and what it holds is not listed.
    search_for(cx, "a");
    assert_eq!(commands(cx), ["Ada", "Grace", "Barbara"]);
    assert!(announces(cx, "3 results"));
    press(cx, "enter");
    settle_palette(cx);
    assert_eq!(log.labels(), ["Alan", "Ada"]);
    log.take();
    // Backspace deletes text first, then the last token.
    type_text(cx, "x");
    press(cx, "backspace");
    settle_palette(cx);
    assert_eq!(log.changes(), [""; 0]);
    press(cx, "backspace");
    settle_palette(cx);
    assert_eq!(log.changes(), ["Remove Ada"]);
    assert!(announces(cx, "Removed Ada"));
    press(cx, "backspace");
    press(cx, "backspace");
    settle_palette(cx);
    assert_eq!(log.take(), ["Remove Alan"], "then there is none left");
    press(cx, "tab");
    settle_palette(cx);
    assert_eq!(log.take(), ["blur"]);
}

#[gpui::test]
fn a_tokenizers_buttons_remove_its_items(cx: &mut TestAppContext) {
    let log = TokenizerLog::with(&["Ada", "Alan", "Grace"]);
    let cx = mount_tokenizer(cx, &log, team(), |field| field.has_clear(true));
    let (x, y) = center_of_label(cx, "Remove Alan");
    click(cx, x, y);
    settle_palette(cx);
    assert_eq!(log.changes(), ["Remove Alan"]);
    assert_eq!(log.labels(), ["Ada", "Grace"]);
    search_for(cx, "al");
    assert_eq!(commands(cx), ["Alan", "Barbara"], "focus is in the text");
    let (x, y) = center_of_label(cx, "Clear all");
    click(cx, x, y);
    settle_palette(cx);
    assert_eq!(log.changes(), ["Remove Grace"], "with the last item");
    assert!(log.labels().is_empty());
    // The list answers "al" again, which is said after.
    assert!(announces(cx, "All items removed 2 results"));
    assert!(!is_shown(cx, "Clear all"));
}

#[gpui::test]
fn a_tokenizer_offers_to_create_what_it_does_not_find(cx: &mut TestAppContext) {
    let log = TokenizerLog::with(&["Grace"]);
    let cx = mount_tokenizer(cx, &log, team(), |field| {
        field.has_create(true).min_query_length(2)
    });
    press(cx, "tab");
    for (text, listed) in [
        // Too short to search, not to create.
        ("b", &["Create \"b\""][..]),
        ("al", &["Alan", "Barbara", "Create \"al\""]),
        // Found, whatever its case, and held.
        ("ALAN", &["Alan"]),
        ("grace", &[]),
        // Blank text is found in everything, and creates nothing.
        ("  ", &["Ada", "Alan", "Barbara"]),
        (" zoe ", &["Create \"zoe\""]),
    ] {
        search_for(cx, text);
        assert_eq!(commands(cx), listed, "{text:?}");
        if text == " zoe " {
            break;
        }
        press(cx, "secondary-a");
        press(cx, "backspace");
        settle_palette(cx);
    }
    log.take();
    press(cx, "enter");
    settle_palette(cx);
    assert_eq!(log.changes(), ["Create zoe"]);
    assert_eq!(*log.value.borrow()[1].id(), *"zoe");
    assert!(announces(cx, "Added zoe"));
}

#[gpui::test]
fn a_full_tokenizer_searches_nothing(cx: &mut TestAppContext) {
    let log = TokenizerLog::with(&["Ada"]);
    let cx = mount_tokenizer(cx, &log, team(), |field| {
        field
            .max_entries(2)
            .has_entries_on_focus(true)
            .has_create(true)
    });
    press(cx, "tab");
    settle_palette(cx);
    assert_eq!(commands(cx), ["Alan", "Grace", "Barbara"]);
    press(cx, "enter");
    settle_palette(cx);
    assert_eq!(log.labels(), ["Ada", "Alan"]);
    assert!(commands(cx).is_empty(), "it takes no more");
    press(cx, "down");
    settle_palette(cx);
    assert!(commands(cx).is_empty());
    press(cx, "backspace");
    settle_palette(cx);
    assert_eq!(log.labels(), ["Ada"]);
    press(cx, "down");
    settle_palette(cx);
    assert_eq!(commands(cx), ["Alan", "Grace", "Barbara"]);
}

#[gpui::test]
fn a_tokenizers_entries_stay_open_for_another_pick(cx: &mut TestAppContext) {
    let log = TokenizerLog::default();
    let cx = mount_tokenizer(cx, &log, team(), |field| field.has_entries_on_focus(true));
    press(cx, "tab");
    settle_palette(cx);
    press(cx, "down");
    press(cx, "enter");
    settle_palette(cx);
    assert_eq!(commands(cx), ["Ada", "Grace", "Barbara"]);
    // The highlight went on to the next one.
    press(cx, "enter");
    settle_palette(cx);
    assert_eq!(log.labels(), ["Alan", "Grace"]);
    assert_eq!(commands(cx), ["Ada", "Barbara"]);
    log.take();
    // An app that does not take the pick closes the list.
    log.refuses.set(true);
    press(cx, "enter");
    settle_palette(cx);
    assert_eq!(log.changes(), ["Add Barbara"]);
    assert_eq!(log.labels(), ["Alan", "Grace"]);
}

#[gpui::test]
fn a_press_on_a_tokenizer_focuses_its_text(cx: &mut TestAppContext) {
    let log = TokenizerLog::with(&["Ada"]);
    let cx = mount_tokenizer(cx, &log, team(), |field| field);
    click(cx, TOKENIZER.0, TOKENIZER.1);
    settle_palette(cx);
    assert_eq!(log.take(), ["focus"]);
    search_for(cx, "gr");
    let (x, y) = center_of_label(cx, "Grace");
    click(cx, x, y);
    settle_palette(cx);
    assert_eq!(log.labels(), ["Ada", "Grace"]);
    assert_eq!(
        log.take(),
        [
            "query: g",
            "query: gr",
            "open: true",
            "Add Grace",
            "query: ",
            "open: false"
        ]
    );
    search_for(cx, "a");
    assert!(!commands(cx).is_empty());
    click(cx, 290.0, 290.0);
    settle_palette(cx);
    assert!(commands(cx).is_empty());
}

#[gpui::test]
fn a_disabled_tokenizer_keeps_its_items(cx: &mut TestAppContext) {
    let log = TokenizerLog::with(&["Ada", "Alan"]);
    let cx = mount_tokenizer(cx, &log, team(), |field| {
        field.disabled(true).has_clear(true).has_create(true)
    });
    assert!(!is_shown(cx, "Remove Ada") && !is_shown(cx, "Clear all"));
    click(cx, TOKENIZER.0, TOKENIZER.1);
    press(cx, "tab");
    press(cx, "backspace");
    type_text(cx, "a");
    assert_eq!(log.changes(), [""; 0]);
    assert_eq!(log.labels(), ["Ada", "Alan"]);
}

#[gpui::test]
fn a_tokenizer_shows_all_its_items_only_while_focused(cx: &mut TestAppContext) {
    for overflow in [
        TokenizerOverflowBehavior::UnfocusedInline,
        TokenizerOverflowBehavior::UnfocusedLayer,
    ] {
        let log = TokenizerLog::with(&["Ada Lovelace", "Alan Turing", "Grace Hopper"]);
        let cx = mount_tokenizer(cx, &log, team(), move |field| {
            field.token_overflow_behavior(overflow)
        });
        let below = |cx: &mut VisualTestContext| center_of_label(cx, "After").1;
        let closed = below(cx);
        assert!(is_shown(cx, "Remove Ada Lovelace"));
        assert!(!is_shown(cx, "Remove Grace Hopper"), "{overflow:?}");
        click(cx, 250.0, TOKENIZER.1);
        settle_palette(cx);
        assert!(is_shown(cx, "Remove Grace Hopper"), "{overflow:?}");
        let moves = below(cx) > closed;
        assert_eq!(
            moves,
            overflow == TokenizerOverflowBehavior::UnfocusedInline,
            "{overflow:?}"
        );
        press(cx, "backspace");
        settle_palette(cx);
        assert_eq!(log.changes(), ["Remove Grace Hopper"], "{overflow:?}");
        assert_eq!(log.labels().len(), 2);
        press(cx, "tab");
        settle_palette(cx);
        assert_eq!(below(cx), closed, "{overflow:?}");
    }
}

#[gpui::test]
fn a_tokenizers_own_tokens_remove_themselves(cx: &mut TestAppContext) {
    let log = TokenizerLog::with(&["Ada", "Alan"]);
    let cx = mount_tokenizer(cx, &log, team(), |field| {
        field.render_token(|item, remove, _, _| {
            Button::new(item.id().clone(), format!("Drop {}", item.label()))
                .on_click(move |_, window, cx| remove(window, cx))
        })
    });
    let (x, y) = center_of_label(cx, "Drop Ada");
    click(cx, x, y);
    settle_palette(cx);
    assert_eq!(log.changes(), ["Remove Ada"]);
    search_for(cx, "gr");
    assert_eq!(commands(cx), ["Grace"], "focus is in the text");
}

#[gpui::test]
fn a_tokenizer_in_a_group_scrolls_to_its_text(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, move || {
        let held = ["Ada Lovelace", "Alan Turing", "Grace Hopper"]
            .map(|name| SearchableItem::new(name, name));
        let field = Tokenizer::new("reviewers", "People", team()).value(held);
        div()
            .w(px(280.0))
            .child(
                InputGroup::new("group", "Reviewers")
                    .child(field)
                    .child(Button::new("invite", "Invite")),
            )
            .into_any_element()
    });
    activate(cx);
    settle_palette(cx);
    let (first, row) = center_of_label(cx, "Remove Ada Lovelace");
    assert!(
        center_of_label(cx, "Invite").0 < 280.0,
        "it keeps its width"
    );
    press(cx, "tab");
    settle_palette(cx);
    let (scrolled, still) = center_of_label(cx, "Remove Ada Lovelace");
    assert!(scrolled < first, "{scrolled} < {first}");
    assert_eq!(still, row, "on one line");
}
