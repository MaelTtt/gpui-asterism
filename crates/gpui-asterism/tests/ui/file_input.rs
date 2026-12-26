//! `FileInput`.

use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    rc::Rc,
};

use gpui_asterism::{
    ActiveTheme as _, ColorExt as _, ExternalPaths, FileDropEvent, FileInput, FileInputMode,
    InputStatus, IntoElement, TestAppContext, VisualTestContext, point, px,
};

use crate::common::*;

/// A file field whose picks are its value, and every list it reported.
fn mount_file_input(
    cx: &mut TestAppContext,
    build: impl Fn(FileInput) -> FileInput + 'static,
) -> (&mut VisualTestContext, Rc<RefCell<Vec<Vec<PathBuf>>>>) {
    let reports = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let reports = reports.clone();
        move || {
            let value: Vec<PathBuf> = reports.borrow().last().cloned().unwrap_or_default();
            let reports = reports.clone();
            build(FileInput::new("photos", "Photos"))
                .value(value)
                .width(px(280.0))
                .on_change(move |files, _, _| reports.borrow_mut().push(files.to_vec()))
                .into_any_element()
        }
    });
    activate(cx);
    (cx, reports)
}

/// Picks `paths` in the open dialog, or cancels it.
fn answer_file_dialog(cx: &mut VisualTestContext, paths: Option<&[&str]>) {
    let paths = paths.map(|paths| paths.iter().map(PathBuf::from).collect());
    cx.simulate_path_prompt_response(|_| paths);
    cx.run_until_parked();
    settle(cx);
}

/// What the file field's button and its live region tell.
fn file_input_says(cx: &mut VisualTestContext) -> String {
    accessibility_tree(cx).to_string()
}

fn file_drag(cx: &mut VisualTestContext, event: FileDropEvent) {
    cx.simulate_event(event);
    cx.run_until_parked();
    settle(cx);
}

fn dragged(paths: &[&str]) -> ExternalPaths {
    ExternalPaths(paths.iter().map(PathBuf::from).collect())
}

#[gpui::test]
fn a_file_input_opens_the_dialog_by_pointer_and_keyboard(cx: &mut TestAppContext) {
    let (cx, reports) = mount_file_input(cx, |input| input);
    let (x, y) = center_of(cx, "Photos");
    click(cx, x, y);
    assert!(cx.did_prompt_for_paths());
    // One dialog at a time.
    click(cx, x, y);
    cx.simulate_path_prompt_response(|options| {
        assert!(options.files && !options.directories && !options.multiple);
        Some(vec!["/photos/cat.png".into()])
    });
    cx.run_until_parked();
    settle(cx);
    assert!(!cx.did_prompt_for_paths());
    assert_eq!(*reports.borrow(), [[PathBuf::from("/photos/cat.png")]]);
    let said = file_input_says(cx);
    assert!(said.contains("1 file selected: cat.png"), "{said}");

    for key in ["enter", "space"] {
        press_settled(cx, key);
        assert!(cx.did_prompt_for_paths(), "{key}");
        // A dialog closed without a pick changes nothing.
        answer_file_dialog(cx, None);
        assert_eq!(reports.borrow().len(), 1, "{key}");
    }
}

#[gpui::test]
fn a_file_input_clears_its_files_and_takes_focus_back(cx: &mut TestAppContext) {
    let (cx, reports) = mount_file_input(cx, |input| input.multiple(true));
    press_settled(cx, "tab");
    press_settled(cx, "enter");
    answer_file_dialog(cx, Some(&["/a/one.txt", "/b/two.txt"]));
    assert_eq!(reports.borrow()[0].len(), 2);
    let said = file_input_says(cx);
    assert!(said.contains("2 files selected"), "{said}");
    assert!(said.contains("one.txt, two.txt"), "{said}");

    let ringed = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            let accent = cx.tokens().color.accent.hsla();
            let quads = &window.rendered_scene().quads;
            quads.iter().any(|quad| quad.border_color == accent)
        })
    };
    assert!(ringed(cx));
    // The clear button is a stop of its own, in the same border.
    press_settled(cx, "tab");
    assert_eq!(focused_button(cx).as_deref(), Some("Clear Photos"));
    assert!(ringed(cx));
    cx.update(|window, cx| window.blur(cx));
    settle(cx);
    assert!(!ringed(cx));

    click_label(cx, "Clear Photos");
    assert_eq!(reports.borrow()[1], Vec::<PathBuf>::new());
    assert!(!cx.did_prompt_for_paths(), "the clear button only clears");
    assert_eq!(focused_button(cx).as_deref(), Some("Photos"));
    assert!(!file_input_says(cx).contains("selected"));
}

#[gpui::test]
fn a_file_input_leaves_out_files_that_do_not_fit(cx: &mut TestAppContext) {
    let (cx, reports) = mount_file_input(cx, |input| {
        input
            .multiple(true)
            .accept("image/*, .md")
            .max_files(1)
            .max_size(10)
    });
    let readme = concat!(env!("CARGO_MANIFEST_DIR"), "/../../README.md");
    press_settled(cx, "tab");
    press_settled(cx, "enter");
    answer_file_dialog(cx, Some(&["/a/notes.txt", readme, "/a/b.PNG", "/a/c.md"]));
    // The files that fit are reported still, up to the most allowed.
    assert_eq!(*reports.borrow(), [[PathBuf::from("/a/b.PNG")]]);
    let said = file_input_says(cx);
    for part in ["notes.txt", "README.md", "10 B"] {
        assert!(said.contains(part), "{part}: {said}");
    }
    assert!(!said.contains("selected"), "{said}");

    // A pick with no fit file leaves the field empty.
    press_settled(cx, "enter");
    answer_file_dialog(cx, Some(&["/a/notes.txt"]));
    assert_eq!(reports.borrow()[1], Vec::<PathBuf>::new());
    // The next good one takes the error away.
    press_settled(cx, "enter");
    answer_file_dialog(cx, Some(&["/a/c.md"]));
    let said = file_input_says(cx);
    assert!(!said.contains("notes.txt"), "{said}");
    assert!(said.contains("1 file selected: c.md"), "{said}");
}

#[gpui::test]
fn a_dropzone_takes_files_dropped_on_it(cx: &mut TestAppContext) {
    let (cx, reports) = mount_file_input(cx, |input| input.mode(FileInputMode::Dropzone));
    // A key press before must not keep the field from seeing the files.
    press_settled(cx, "tab");
    let (x, y) = center_of(cx, "Photos");
    let (inside, outside) = (point(px(x), px(y)), point(px(x), px(290.0)));
    let entered = |position| FileDropEvent::Entered {
        position,
        paths: dragged(&["/a/one.png", "/a/two.png"]),
    };
    let invites = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            let fill = cx.tokens().color.accent_muted.hsla();
            let quads = &window.rendered_scene().quads;
            quads
                .iter()
                .any(|quad| quad.background.as_solid() == Some(fill))
        })
    };
    assert!(!invites(cx));
    file_drag(cx, entered(outside));
    assert!(!invites(cx), "not over the field yet");
    file_drag(cx, FileDropEvent::Pending { position: inside });
    assert!(invites(cx));
    file_drag(cx, FileDropEvent::Pending { position: outside });
    assert!(!invites(cx));
    file_drag(cx, FileDropEvent::Submit { position: outside });
    assert!(reports.borrow().is_empty());

    file_drag(cx, entered(inside));
    assert!(invites(cx));
    file_drag(cx, FileDropEvent::Exited);
    assert!(!invites(cx));

    file_drag(cx, entered(inside));
    file_drag(cx, FileDropEvent::Submit { position: inside });
    assert!(!cx.did_prompt_for_paths());
    // It holds one file.
    assert_eq!(*reports.borrow(), [[PathBuf::from("/a/one.png")]]);
}

#[gpui::test]
fn a_one_line_or_locked_file_input_takes_no_drops(cx: &mut TestAppContext) {
    let build: Rc<Cell<fn(FileInput) -> FileInput>> = Rc::new(Cell::new(|input| input));
    let (cx, reports) = mount_file_input(cx, {
        let build = build.clone();
        move |input| build.get()(input)
    });
    let variants: [fn(FileInput) -> FileInput; 3] = [
        |input| input,
        |input| input.mode(FileInputMode::Dropzone).disabled(true),
        |input| input.mode(FileInputMode::Dropzone).loading(true),
    ];
    for (n, variant) in variants.into_iter().enumerate() {
        build.set(variant);
        cx.update(|window, _| window.refresh());
        settle(cx);
        let (x, y) = center_of(cx, "Photos");
        let position = point(px(x), px(y));
        let paths = dragged(&["/a/one.png"]);
        file_drag(cx, FileDropEvent::Entered { position, paths });
        file_drag(cx, FileDropEvent::Submit { position });
        assert!(reports.borrow().is_empty(), "variant {n}");
    }
    // A busy field keeps its tab stop, but opens nothing.
    press_settled(cx, "tab");
    assert_eq!(focused_button(cx).as_deref(), Some("Photos"));
    press_settled(cx, "enter");
    assert!(!cx.did_prompt_for_paths());
}

#[gpui::test]
fn a_file_input_describes_itself(cx: &mut TestAppContext) {
    let (cx, _) = mount_file_input(cx, |input| {
        input
            .description("PNG only")
            .required(true)
            .status(InputStatus::error("Add a photo"))
    });
    let buttons = nodes_with_role(cx, "Button");
    let description = buttons[0]["description"].to_string();
    for part in ["PNG only", "Add a photo"] {
        assert!(description.contains(part), "{description}");
    }
    let nodes = written_nodes(cx);
    assert!(nodes.iter().any(|node| node.invalid().is_some()));
    assert!(!nodes.iter().any(|node| node.is_disabled()));
}

#[gpui::test]
fn a_loading_file_input_tells_it_is_busy_and_disabled(cx: &mut TestAppContext) {
    let (cx, _) = mount_file_input(cx, |input| input.loading(true));
    let nodes = written_nodes(cx);
    assert!(
        nodes
            .iter()
            .any(|node| node.is_disabled() && node.is_busy())
    );
}
