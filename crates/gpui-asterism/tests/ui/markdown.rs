//! `Markdown`.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_asterism::{
    Button, IntoElement, Markdown, MarkdownSource, Styled as _, TestAppContext, VisualTestContext,
    div, point, px,
};

use crate::common::*;

/// Presses and lets go at `at` as many times as `clicks`, in a row.
fn multi_click(cx: &mut VisualTestContext, at: (f32, f32), clicks: usize) {
    let position = point(px(at.0), px(at.1));
    for click_count in 1..=clicks {
        cx.simulate_event(gpui::MouseDownEvent {
            position,
            click_count,
            ..Default::default()
        });
        cx.simulate_event(gpui::MouseUpEvent {
            position,
            click_count,
            ..Default::default()
        });
    }
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn mount_markdown<'a>(
    cx: &'a mut TestAppContext,
    source: &'static str,
    build: impl Fn(Markdown) -> Markdown + 'static,
) -> &'a mut VisualTestContext {
    mount_in_root(cx, move || {
        build(Markdown::new("doc", source)).into_any_element()
    })
}

/// Blocks of `mermaid`, math and images drawn by the app, among others.
#[gpui::test]
fn an_app_draws_some_of_markdown_itself(cx: &mut TestAppContext) {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_markdown(
        cx,
        "One $x+y$ two ![a cat](cat.png) three\n\n```mermaid\nA-->B\n```\n\n\
         ```mermaid\nB-->C\n```\n\n```rust\nlet a = 1;\n```\n\n$$\nz\n$$\n\n![a dog](dog.png)",
        {
            let seen = seen.clone();
            move |markdown| {
                let (codes, maths, images) = (seen.clone(), seen.clone(), seen.clone());
                let note = |seen: &Rc<RefCell<Vec<String>>>, text: String| {
                    if !seen.borrow().contains(&text) {
                        seen.borrow_mut().push(text);
                    }
                };
                markdown
                    .render_code(move |code, _, _| {
                        let language = code.language().cloned().unwrap_or_default();
                        note(&codes, format!("{language}: {}", code.code()));
                        // The same id in each: they are kept apart.
                        (language == "mermaid")
                            .then(|| Button::new("zoom", format!("Zoom {}", code.code())))
                    })
                    .render_math(move |math, _, _| {
                        note(&maths, format!("{} {}", math.value(), math.is_block()));
                        marker(if math.is_block() { 31.0 } else { 11.0 })
                    })
                    .render_image(move |image, _, _| {
                        note(&images, format!("{} {}", image.src(), image.alt()));
                        marker(17.0)
                    })
            }
        },
    );
    settle(cx);
    assert!(shows_block(cx, 11.0) && shows_block(cx, 31.0) && shows_block(cx, 17.0));
    let mut said = seen.take();
    said.sort();
    assert_eq!(
        said,
        [
            "cat.png a cat",
            "dog.png a dog",
            "mermaid: A-->B",
            "mermaid: B-->C",
            "rust: let a = 1;",
            "x+y false",
            "z true"
        ]
    );
    let zooms: Vec<_> = ["Zoom A-->B", "Zoom B-->C"]
        .map(|label| center_of_label(cx, label))
        .into();
    assert!(zooms[0].1 < zooms[1].1);
    let blocks = nodes_with_role(cx, "ScrollView").len() + nodes_with_role(cx, "Region").len();
    assert!(
        blocks <= 1,
        "a CodeBlock only for the one left to it: {blocks}"
    );
    activate(cx);
    cx.run_until_parked();
    drag(cx, (1.0, 10.0), (290.0, 10.0));
    assert_eq!(selected(cx), "One $x+y$ two a cat three");
}

#[gpui::test]
fn markdown_reads_no_math_without_a_renderer(cx: &mut TestAppContext) {
    let cx = mount_markdown(cx, "From $5 to $6, *or* $x$", |markdown| markdown);
    cx.run_until_parked();
    drag(cx, (1.0, 10.0), (290.0, 10.0));
    assert_eq!(selected(cx), "From $5 to $6, or $x$");
}

#[gpui::test]
fn a_selection_crosses_the_styles_and_rows_of_markdown(cx: &mut TestAppContext) {
    let cx = mount_markdown(
        cx,
        "Plain **bold** and `code` here, then a [link](https://example.com) at last.\n\nNext one.",
        |markdown| markdown,
    );
    let first = "Plain bold and code here, then a link at last.";
    drag(cx, (1.0, 10.0), (290.0, 30.0));
    assert_eq!(selected(cx), first);
    press(cx, "secondary-c");
    let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(copied.as_deref(), Some(first));

    drag(cx, (290.0, 62.0), (1.0, 10.0));
    assert_eq!(
        selected(cx),
        format!("{first}\nNext one."),
        "backwards, over both paragraphs"
    );

    click(cx, 290.0, 200.0);
    assert_eq!(selected(cx), "", "a press elsewhere lets go");
}

#[gpui::test]
fn markdown_selects_a_word_then_its_line(cx: &mut TestAppContext) {
    let cx = mount_markdown(cx, "Plain **bold**er text  \nsecond line", |markdown| {
        markdown
    });
    // Characters are 8.4px wide here.
    multi_click(cx, (60.0, 10.0), 2);
    assert_eq!(selected(cx), "bolder", "across its styles");
    multi_click(cx, (10.0, 10.0), 2);
    assert_eq!(selected(cx), "Plain");
    multi_click(cx, (60.0, 10.0), 3);
    assert_eq!(selected(cx), "Plain bolder text");
    click(cx, 290.0, 200.0);
    assert_eq!(selected(cx), "");
}

#[gpui::test]
fn hebrew_markdown_starts_at_the_right_and_selects_from_there(cx: &mut TestAppContext) {
    let cx = mount_markdown(cx, "שלום Rust עולם\n\nEnglish", |markdown| markdown);
    multi_click(cx, (290.0, 10.0), 2);
    assert_eq!(selected(cx), "שלום");
    // Characters are 8.4px wide here, the mark that turns a line included:
    // past the first word, "Rust" still reads from its left.
    multi_click(cx, (300.0 - 8.0 * 8.4, 10.0), 2);
    assert_eq!(selected(cx), "Rust");
    drag(cx, (299.0, 10.0), (1.0, 10.0));
    assert_eq!(selected(cx), "שלום Rust עולם");
    // A block whose text reads the other way starts at the other side.
    multi_click(cx, (10.0, 42.0), 2);
    assert_eq!(selected(cx), "English");
}

#[gpui::test]
fn a_selected_citation_copies_as_its_title(cx: &mut TestAppContext) {
    let cx = mount_markdown(cx, "It grew [a] a lot.", |markdown| {
        markdown.sources([("a".to_owned(), MarkdownSource::new("Report"))])
    });
    drag(cx, (1.0, 10.0), (290.0, 10.0));
    assert_eq!(selected(cx), "It grew Report a lot.");
}

#[gpui::test]
fn text_with_tokens_reads_and_copies_as_what_it_shows(cx: &mut TestAppContext) {
    use gpui_asterism::{ChatComposerToken, ChatTokenizedText};
    let cx = mount_in_root(cx, || {
        ChatTokenizedText::new("text", "Ask @ada to /run it")
            .tokens([
                ChatComposerToken::new("@ada", "Ada Lovelace"),
                ChatComposerToken::custom("/run", |_, _| div().size(px(12.0))),
            ])
            .into_any_element()
    });
    let shown = "Ask Ada Lovelace to /run it";
    let nodes = accessibility_tree(cx);
    assert!(
        nodes
            .as_object()
            .unwrap()
            .values()
            .any(|node| node["aria"]["value"] == shown),
        "{nodes}"
    );
    drag(cx, (1.0, 10.0), (290.0, 10.0));
    assert_eq!(selected(cx), shown);
}

#[gpui::test]
fn a_markdown_link_opens_from_each_of_its_rows_and_by_key(cx: &mut TestAppContext) {
    let clicks = Rc::new(RefCell::new(Vec::new()));
    let opens = Rc::new(Cell::new(false));
    let cx = mount_markdown(
        cx,
        "Read [the documentation of every component there is](https://example.com/docs) now.",
        {
            let (clicks, opens) = (clicks.clone(), opens.clone());
            move |markdown| {
                let (clicks, opens) = (clicks.clone(), opens.clone());
                markdown.on_link_click(move |url, _, _| {
                    clicks.borrow_mut().push(url.to_owned());
                    opens.get()
                })
            }
        },
    );
    click(cx, 10.0, 10.0);
    assert!(clicks.borrow().is_empty(), "beside the link");
    click(cx, 80.0, 10.0);
    click(cx, 20.0, 30.0);
    assert_eq!(*clicks.borrow(), ["https://example.com/docs"; 2]);
    assert_eq!(cx.opened_url(), None, "the handler kept it");

    opens.set(true);
    activate(cx);
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(clicks.borrow().len(), 3);
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/docs"));
}

#[gpui::test]
fn dragging_from_a_markdown_link_does_not_open_it(cx: &mut TestAppContext) {
    let cx = mount_markdown(cx, "[A link](https://example.com) here", |markdown| {
        markdown
    });
    drag(cx, (2.0, 10.0), (200.0, 10.0));
    assert_eq!(cx.opened_url(), None);
    assert_eq!(selected(cx), "A link here");
}

#[gpui::test]
fn markdown_tasks_are_read_only_checkboxes_named_by_their_text(cx: &mut TestAppContext) {
    let checked = |cx: &mut VisualTestContext| {
        let mut boxes: Vec<_> = nodes_with_role(cx, "CheckBox")
            .iter()
            .map(|node| (node["label"].to_string(), node["toggled"].to_string()))
            .collect();
        boxes.sort();
        boxes
    };
    // All tasks, then tasks among other items.
    for source in [
        "- [x] Write **it**\n- [ ] Ship it",
        "- [x] Write **it**\n- [ ] Ship it\n- Rest",
    ] {
        let cx = mount_markdown(cx, source, |markdown| markdown);
        let before = checked(cx);
        assert_eq!(before.len(), 2, "{source}");
        assert!(before[0].0.contains("Ship it") && before[0].1.contains("False"));
        assert!(before[1].0.contains("Write it") && before[1].1.contains("True"));
        click(cx, 8.0, 12.0);
        click(cx, 60.0, 40.0);
        assert_eq!(checked(cx), before, "a click changes nothing");
    }
}

#[gpui::test]
fn a_markdown_table_is_told_by_rows_and_selects_across_cells(cx: &mut TestAppContext) {
    let cx = mount_markdown(
        cx,
        "| Name | Count |\n| --- | ---: |\n| Alice | 12 |\n| Bob |",
        |markdown| markdown,
    );
    assert_eq!(nodes_with_role(cx, "Table").len(), 1);
    assert_eq!(nodes_with_role(cx, "Row").len(), 3);
    assert_eq!(nodes_with_role(cx, "ColumnHeader").len(), 2);
    let cells = nodes_with_role(cx, "Cell").len();
    assert!(cells == 3 || cells == 4, "{cells}");
    drag(cx, (10.0, 18.0), (298.0, 130.0));
    assert_eq!(selected(cx), "Name\nCount\nAlice\n12\nBob");
}

#[gpui::test]
fn streamed_markdown_shows_at_a_steady_pace_and_fades_in(cx: &mut TestAppContext) {
    let source = "~~One~~ ~~two~~ ~~three~~ ~~four~~ ~~five~~ ~~six~~ ~~seven~~";
    let state = Rc::new(RefCell::new((source.to_owned(), true)));
    let cx = mount_in_root(cx, {
        let state = state.clone();
        move || {
            let (source, streaming) = state.borrow().clone();
            Markdown::new("doc", source)
                .streaming(streaming)
                .into_any_element()
        }
    });
    let shown = |cx: &mut VisualTestContext| {
        nodes_with_role(cx, "Label")
            .iter()
            .filter_map(|aria| aria["value"].as_str())
            .collect::<String>()
    };
    // The least and greatest opacity of the lines through the words, as
    // these tests draw no glyphs.
    let opacities = |cx: &mut VisualTestContext| {
        cx.update(|window, _| {
            let lines = &window.rendered_scene().underlines;
            assert!(!lines.is_empty());
            let alphas = lines.iter().map(|line| line.color.a);
            alphas.fold((1.0_f32, 0.0_f32), |(low, high), a| {
                (low.min(a), high.max(a))
            })
        })
    };
    let whole = "One two three four five six seven";

    assert_eq!(shown(cx), "");
    let mut lengths = vec![0];
    for _ in 0..3 {
        wait(cx, 20);
        let text = shown(cx);
        assert!(whole.starts_with(text.trim_end()), "{text:?}");
        lengths.push(text.len());
    }
    assert!(
        lengths.is_sorted() && lengths[3] < whole.len(),
        "{lengths:?}"
    );
    let (low, high) = opacities(cx);
    assert!(low < high, "the newest text is the faintest: {low} {high}");

    for _ in 0..10 {
        wait(cx, 20);
        shown(cx);
    }
    assert_eq!(shown(cx), whole);
    wait(cx, 1000);
    shown(cx);
    assert_eq!(opacities(cx).0, 1.0, "all of it is there");

    // More text goes on from there, and the end of the stream shows the rest.
    state
        .borrow_mut()
        .0
        .push_str(" And then a second one, after it.");
    wait(cx, 20);
    let text = shown(cx);
    assert!(text.starts_with(whole) && !text.ends_with("after it."));
    state.borrow_mut().1 = false;
    assert!(shown(cx).ends_with("after it."));
    assert_eq!(opacities(cx).0, 1.0);

    // Reduced motion shows what has come at once.
    *state.borrow_mut() = (String::new(), true);
    shown(cx);
    state.borrow_mut().0 = source.to_owned();
    cx.update(|_, cx| cx.set_reduce_motion(true));
    assert_eq!(shown(cx), whole);
    assert_eq!(opacities(cx).0, 1.0);
}

#[gpui::test]
fn a_markdown_image_is_named_and_copied_by_its_alternative_text(cx: &mut TestAppContext) {
    let cx = mount_markdown(
        cx,
        "See ![a chart](missing.png) here.\n\n![A photo](missing.png)",
        |markdown| markdown,
    );
    let mut names: Vec<_> = nodes_with_role(cx, "Image")
        .iter()
        .map(|aria| aria["label"].as_str().unwrap_or_default().to_owned())
        .collect();
    names.sort();
    assert_eq!(names, ["A photo", "a chart"]);
    drag(cx, (1.0, 10.0), (299.0, 200.0));
    assert_eq!(selected(cx), "See a chart here.\nA photo");
}

#[gpui::test]
fn markdown_is_told_as_a_document(cx: &mut TestAppContext) {
    let cx = mount_markdown(
        cx,
        "## Title\n\nSome **bold** text and [a link](https://example.com).",
        |markdown| markdown,
    );
    let nodes = accessibility_tree(cx);
    let found: Vec<String> = nodes
        .as_object()
        .unwrap()
        .values()
        .map(|node| node.to_string())
        .collect();
    let has = |parts: &[&str]| {
        found
            .iter()
            .any(|node| parts.iter().all(|part| node.contains(part)))
    };
    assert!(has(&["Document"]), "{found:#?}");
    assert!(has(&["Heading", "Title"]), "{found:#?}");
    assert!(has(&["Some bold text and a link."]), "{found:#?}");
    assert!(has(&["Link", "a link"]), "{found:#?}");
}
