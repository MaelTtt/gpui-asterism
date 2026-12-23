//! The check that every theme rule the token exporter exports is read: a
//! rule no component asks for restyles nothing, and parity cannot catch
//! that when the web side paints the rule nowhere visible either.

use std::{collections::BTreeMap, fs, path::PathBuf};

use gpui_asterism::{
    ActiveTheme as _, AnyElement, AppContext as _, AsterismStyled as _, Context, IntoElement,
    MouseButton, ParentElement as _, Render, TestAppContext, Theme, Window, div, point, px,
    test::TestEventExt as _,
    tokens::{Component, Mode, audit, themes},
};

use crate::{
    cases,
    format::{CaseFile, State},
};

/// Exported rules for ported components that no component reads, and why
/// that is right: (theme target, property, reason).
const IGNORED: &[(&str, &str, &str)] = &[
    (
        "field",
        "border-radius",
        "Astryx's Field root is a layout wrapper with no fill, border or clip, so its radius paints nothing",
    ),
    (
        "text-input",
        "padding-block",
        "a one-line field's height is fixed by its size and its line is centered (Astryx Field/inputStyles.stylex.ts), so block padding moves nothing",
    ),
    (
        "number-input",
        "padding-block",
        "a one-line field's height is fixed by its size, its line is centered and the stepper column cancels the block padding edge by edge (Astryx NumberInput.tsx), so block padding moves nothing",
    ),
    (
        "date-input",
        "padding-block",
        "a one-line field's height is fixed by its size and its line is centered (Astryx Field/inputStyles.stylex.ts), so block padding moves nothing",
    ),
    (
        "time-input",
        "padding-block",
        "a one-line field's height is fixed by its size and its line is centered (Astryx Field/inputStyles.stylex.ts), so block padding moves nothing",
    ),
];

/// Every parity case, side by side.
struct Page {
    cases: Vec<(String, crate::format::Case)>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .asterism_page(cx)
            .children(
                self.cases
                    .iter()
                    .enumerate()
                    .map(|(i, (component, case))| -> AnyElement {
                        cases::build(
                            component,
                            case,
                            format!("case-{i}").into(),
                            Some(&cx.tokens()),
                        )
                        .unwrap_or_else(|e| panic!("{component} {}: {e}", case.name))
                    }),
            )
    }
}

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn all_cases() -> Vec<(String, crate::format::Case)> {
    let mut paths: Vec<PathBuf> = fs::read_dir(repo().join("parity/cases"))
        .expect("parity/cases")
        .map(|entry| entry.expect("entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .collect();
    paths.sort();
    paths
        .iter()
        .flat_map(|path| {
            let file: CaseFile =
                serde_json::from_str(&fs::read_to_string(path).expect("case file")).expect("json");
            let component = file.component;
            file.cases
                .into_iter()
                .map(move |case| (component.clone(), case))
        })
        .collect()
}

#[gpui::test]
fn every_theme_rule_is_read(cx: &mut TestAppContext) {
    cx.update(gpui_asterism::init);
    let cases = all_cases();
    // A context menu has no open prop: each of its cases gets a window of
    // its own, at the top-left corner, to right-click.
    let menus: Vec<_> = cases
        .iter()
        .filter(|(_, case)| case.state == Some(State::ContextMenu))
        .map(|(component, case)| {
            let pointer = case.pointer.unwrap_or([1.0, 1.0]);
            let cases = vec![(component.clone(), case.clone())];
            (cx.add_window(|_, _| Page { cases }), pointer)
        })
        .collect();
    let (_, cx) = cx.add_window_view(|_, _| Page { cases });
    // Reads from setting up the windows are not part of the audit.
    let _ = audit::take();
    for theme in themes::ALL {
        for mode in [Mode::Light, Mode::Dark] {
            cx.update(|window, cx| {
                Theme::set_theme(theme, cx);
                Theme::set_mode(mode, cx);
                window.refresh();
                window.draw(cx).clear(cx);
                for (menu, [x, y]) in &menus {
                    cx.update_window((*menu).into(), |_, window, cx| {
                        let at = point(px(*x), px(*y));
                        window.draw(cx).clear(cx);
                        window.pointer_move(at, None, cx);
                        window.pointer_down(at, MouseButton::Right, cx);
                        window.pointer_up(at, MouseButton::Right, cx);
                        // A popup shows its content from the frame after
                        // it opens.
                        window.draw(cx).clear(cx);
                        window.draw(cx).clear(cx);
                    })
                    .expect("context menu window");
                }
            });
        }
    }
    let reads = audit::take();
    let read = |component: &str, property: &str| {
        let property = if property.starts_with("--") {
            audit::SCOPED_TOKENS
        } else {
            property
        };
        reads.contains(&(component, property))
    };

    // Unread rule properties, with the themes that set them. The generated
    // rules cover exactly the ported theme targets (`Component`).
    let mut unread = BTreeMap::<(&str, &str), Vec<&str>>::new();
    for theme in themes::ALL {
        for mode in Mode::ALL {
            for component in Component::ALL {
                for rule in theme.tokens(mode).components[component as usize] {
                    for declaration in rule.declarations {
                        let key = (component.name(), declaration.property.name());
                        if !read(key.0, key.1) {
                            let themes = unread.entry(key).or_default();
                            if !themes.contains(&&*theme.name) {
                                themes.push(&theme.name);
                            }
                        }
                    }
                }
            }
        }
    }
    let ignored = |key: &(&str, &str)| IGNORED.iter().any(|(c, p, _)| (*c, *p) == *key);
    let missed: Vec<String> = unread
        .iter()
        .filter(|(key, _)| !ignored(key))
        .map(|((component, property), themes)| {
            format!("{component} {property} (set by {})", themes.join(", "))
        })
        .collect();
    assert!(
        missed.is_empty(),
        "theme rules for ported components that nothing reads; read them, or list them in IGNORED with the reason:\n  {}",
        missed.join("\n  ")
    );
    let stale: Vec<_> = IGNORED
        .iter()
        .filter(|(c, p, _)| !unread.contains_key(&(*c, *p)))
        .collect();
    assert!(
        stale.is_empty(),
        "IGNORED lists rules that are read or no longer exported: {stale:?}"
    );

    // Per ported theme target, what is read and what is deliberately not,
    // for `cargo xtask astryx`.
    let mut report = serde_json::Map::new();
    for target in Component::ALL.map(Component::name) {
        let read: Vec<&str> = reads
            .iter()
            .filter(|(component, _)| *component == target)
            .map(|(_, property)| *property)
            .collect();
        let unread: serde_json::Map<String, serde_json::Value> = IGNORED
            .iter()
            .filter(|(component, _, _)| *component == target)
            .map(|(_, property, reason)| ((*property).to_owned(), (*reason).into()))
            .collect();
        let mut entry = serde_json::Map::new();
        entry.insert("reads".into(), read.into());
        if !unread.is_empty() {
            entry.insert("unread".into(), unread.into());
        }
        report.insert(target.to_owned(), entry.into());
    }
    let json = serde_json::to_string_pretty(&serde_json::json!({
        "about": "For each ported Astryx theme target: the theme rule properties gpui-asterism reads (`--*` is every scoped token), and exported ones it deliberately leaves unread. Written by the every_theme_rule_is_read test in crates/parity.",
        "targets": report,
    }))
    .expect("json")
        + "\n";
    let path = repo().join("parity/theme-reads.json");
    // A Windows checkout may turn the file's line endings into CRLF.
    let current = fs::read_to_string(&path).map(|s| s.replace("\r\n", "\n"));
    if current.ok().as_deref() != Some(&json) {
        if std::env::var_os("UPDATE_THEME_READS").is_some() {
            fs::write(&path, json).expect("write parity/theme-reads.json");
        } else {
            panic!(
                "parity/theme-reads.json is out of date; run `UPDATE_THEME_READS=1 cargo test -p asterism-parity every_theme_rule_is_read`"
            );
        }
    }
}
