use gpui::{
    Action, App, ElementId, InteractiveElement as _, IntoElement, KeyBinding, ParentElement as _,
    Refineable as _, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, prelude::FluentBuilder as _, px,
};

use crate::mirror::div;

use super::wrapped_text::exact_line;
use crate::{
    AsterismStyled as _,
    i18n::{MessageArg, translate},
    theme::{ActiveTheme as _, ColorExt as _},
};

/// The border under a key, from Astryx's `Kbd.tsx`.
pub(crate) const KEY_BORDER_BOTTOM: f32 = 2.0;

/// A keyboard shortcut as Astryx's `Kbd`: one key cap per key of `keys`.
///
/// `keys` joins keys with `+`, as in Astryx: `"mod+k"`, `"shift+plus"`.
/// `mod`, `ctrl`, `alt`, `shift` and `meta` show the platform's modifier (⌘ ⌃ ⌥ ⇧ on
/// macOS, short text such as "Ctrl" elsewhere), `enter`, `backspace`, `tab`
/// and the arrows show a symbol, `escape` (or `esc`) shows "Esc", and `plus`
/// is a literal "+". Any other key shows in upper case.
///
/// With an [`id`](Self::id), assistive technology reads it as one image
/// named with the spoken keys ("Control + K"), as on Astryx web.
#[derive(IntoElement)]
pub struct Kbd {
    keys: SharedString,
    id: Option<ElementId>,
    style: StyleRefinement,
}

impl Kbd {
    pub fn new(keys: impl Into<SharedString>) -> Self {
        Self {
            keys: keys.into(),
            id: None,
            style: StyleRefinement::default(),
        }
    }

    /// Exposes the shortcut to assistive technology, named with its spoken
    /// keys. GPUI only exposes elements with an id, and two siblings may
    /// not share one, so a list of shortcuts gives each its own.
    #[must_use]
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }
}

/// Binds `action` to `keys`, written as [`Kbd`] shows them: `"mod+n"` is
/// Command-N on macOS and Control-N elsewhere. A space separates the strokes
/// of a sequence, as in `"mod+k mod+s"`.
///
/// The binding holds in the whole app; `KeyBinding::new` takes a key
/// context, but has no name for the platform's own modifier.
///
/// ```no_run
/// # use gpui_asterism::*;
/// # actions!(app, [New, Save]);
/// # fn setup(cx: &mut App) {
/// cx.bind_keys([shortcut("mod+n", New, cx), shortcut("mod+s", Save, cx)]);
/// # }
/// ```
///
/// # Panics
///
/// If `keys` is not a shortcut.
#[must_use]
pub fn shortcut(keys: &str, action: impl Action, cx: &App) -> KeyBinding {
    let strokes = strokes(keys);
    KeyBinding::load(&strokes, Box::new(action), None, false, None, cx)
        .unwrap_or_else(|_| panic!("not a shortcut: {keys:?}"))
}

/// `keys` as GPUI writes keystrokes.
fn strokes(keys: &str) -> String {
    let stroke = |stroke: &str| {
        stroke
            .split('+')
            .map(|key| match normalize(key).as_str() {
                "mod" => "secondary".to_owned(),
                "meta" => "super".to_owned(),
                "plus" => "+".to_owned(),
                key => key.to_owned(),
            })
            .collect::<Vec<_>>()
            .join("-")
    };
    keys.split_whitespace()
        .map(stroke)
        .collect::<Vec<_>>()
        .join(" ")
}

/// One key of a shortcut string, trimmed and lower case, with Astryx's
/// aliases (`esc`, `return`) resolved.
fn normalize(key: &str) -> String {
    let key = key.trim().to_lowercase();
    match key.as_str() {
        "esc" => "escape".to_owned(),
        "return" => "enter".to_owned(),
        _ => key,
    }
}

/// The spoken word for `key` (normalized), as Astryx's `getKeyLabel`.
fn key_label(key: &str, apple: bool, message: impl Fn(&str) -> SharedString) -> SharedString {
    let label = match key {
        "mod" if apple => "@astryx.kbd.key.command",
        "mod" | "ctrl" => "@astryx.kbd.key.control",
        "alt" => "@astryx.kbd.key.alt",
        "shift" => "@astryx.kbd.key.shift",
        "enter" => "@astryx.kbd.key.enter",
        "backspace" => "@astryx.kbd.key.backspace",
        "escape" => "@astryx.kbd.key.escape",
        "tab" => "@astryx.kbd.key.tab",
        "up" => "@astryx.kbd.key.up",
        "down" => "@astryx.kbd.key.down",
        "left" => "@astryx.kbd.key.left",
        "right" => "@astryx.kbd.key.right",
        "plus" => "@astryx.kbd.key.plus",
        other => return other.to_uppercase().into(),
    };
    message(label)
}

/// The shortcut's accessible name: its keys' spoken words joined by
/// `@astryx.kbd.shortcut` ("{shortcut} + {key}").
fn spoken_name(
    keys: &str,
    apple: bool,
    message: impl Fn(&str, &[(&str, MessageArg)]) -> SharedString,
) -> SharedString {
    keys.split('+')
        .map(|key| key_label(&normalize(key), apple, |k| message(k, &[])))
        .reduce(|shortcut, key| {
            message(
                "@astryx.kbd.shortcut",
                &[("shortcut", shortcut.into()), ("key", key.into())],
            )
        })
        .unwrap_or_default()
}

impl Styled for Kbd {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// What a key cap shows for `key`, one key of a shortcut string, with
/// `message` giving the text of an Astryx message key. Mirrors Astryx's
/// `getKeyDisplay`.
fn key_text(key: &str, apple: bool, message: impl Fn(&str) -> SharedString) -> SharedString {
    let key = normalize(key);
    let text = match (key.as_str(), apple) {
        ("mod" | "meta", true) => "\u{2318}",
        ("ctrl", true) => "\u{2303}",
        ("alt", true) => "\u{2325}",
        ("shift", true) => "\u{21E7}",
        ("mod" | "ctrl", false) => return message("@astryx.kbd.key.controlShort"),
        ("alt", false) => return message("@astryx.kbd.key.altShort"),
        ("shift", false) => return message("@astryx.kbd.key.shiftShort"),
        ("meta", false) => return message("@astryx.kbd.key.windowsShort"),
        ("escape", _) => return message("@astryx.kbd.key.escapeShort"),
        ("enter", _) => "\u{21B5}",
        ("backspace", _) => "\u{232B}",
        ("tab", _) => "\u{21E5}",
        ("up", _) => "\u{2191}",
        ("down", _) => "\u{2193}",
        ("left", _) => "\u{2190}",
        ("right", _) => "\u{2192}",
        ("plus", _) => "+",
        (other, _) => return other.to_uppercase().into(),
    };
    text.into()
}

impl RenderOnce for Kbd {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let t = cx.tokens();
        let c = &t.color;
        let supporting = t.text.supporting;
        let weight = t.font.weight.medium;
        let apple = cfg!(target_os = "macos");
        let style = self.style;
        let name = self
            .id
            .is_some()
            .then(|| spoken_name(&self.keys, apple, |key, args| translate(cx, key, args)));
        let kbd = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(t.space.s1))
            .children(self.keys.split('+').map(|key| {
                let text = key_text(key, apple, |key| translate(cx, key, &[]));
                let weight = theme.body_font().weight_for(&text, weight, cx);
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .min_w(px(t.space.s5))
                    .h(px(t.space.s5))
                    // The theme height holds while one line fits; a taller
                    // line grows the key.
                    .min_h(px(supporting.line_height()))
                    .px(px(t.space.s1))
                    .rounded(px(t.radius.inner))
                    .bg(c.neutral.hsla())
                    .border_b(px(KEY_BORDER_BOTTOM))
                    .border_color(c.border_emphasized.hsla())
                    .text_color(c.text_primary.hsla())
                    .font_stack(theme.body_font())
                    .type_style(&asterism_tokens::TypeStyle {
                        weight,
                        ..supporting
                    })
                    .child(exact_line(text).said_elsewhere())
            }))
            .map(|mut this| {
                this.style().refine(&style);
                this
            });
        // Astryx's `role="img"` with the spoken name; the glyphs inside
        // are hidden from assistive technology, as GPUI leaves text without
        // an id out of its tree.
        match (self.id, name) {
            (Some(id), Some(name)) => kbd
                .id(id)
                .role(Role::Image)
                .aria_label(name)
                .into_any_element(),
            _ => kbd.into_any_element(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Message;

    /// A key cap in Astryx's English.
    fn english_key(key: &str, apple: bool) -> SharedString {
        key_text(key, apple, |key| {
            Message {
                key,
                args: &[],
                locale: "en",
            }
            .english()
        })
    }

    #[test]
    fn shortcuts_become_keystrokes() {
        assert_eq!(strokes("mod+n"), "secondary-n");
        assert_eq!(strokes("Mod+Shift+Plus"), "secondary-shift-+");
        assert_eq!(strokes("mod+k  meta+esc"), "secondary-k super-escape");
        assert_eq!(strokes("ctrl+-"), "ctrl--");
        for keys in ["mod+n", "mod+shift+plus", "ctrl+-", "alt+return"] {
            for stroke in strokes(keys).split(' ') {
                let os = gpui::OperatingSystem::Linux;
                gpui::Keystroke::parse_with_os(stroke, os).expect(keys);
            }
        }
    }

    #[test]
    fn kbd_builder() {
        let kbd = Kbd::new("mod+k").id("search");
        assert_eq!(kbd.keys.as_ref(), "mod+k");
        assert_eq!(kbd.id, Some("search".into()));
    }

    #[test]
    fn the_name_spells_the_keys_out() {
        let name = |keys: &str, apple: bool| {
            spoken_name(keys, apple, |key, args| {
                Message {
                    key,
                    args,
                    locale: "en",
                }
                .english()
            })
        };
        assert_eq!(name("mod+k", true), "Command + K");
        assert_eq!(name("mod+shift+p", false), "Control + Shift + P");
        assert_eq!(name("Esc", false), "Escape");
        assert_eq!(name("shift+plus", false), "Shift + Plus");
        assert_eq!(name("alt+return", true), "Alt + Enter");
        // Astryx has no spoken word for `meta`.
        assert_eq!(name("meta+up", false), "META + Up arrow");
    }

    #[test]
    fn modifiers_follow_the_platform() {
        assert_eq!(english_key("mod", true), "\u{2318}");
        assert_eq!(english_key("mod", false), "Ctrl");
        assert_eq!(english_key("meta", true), "\u{2318}");
        assert_eq!(english_key("meta", false), "Win");
        assert_eq!(english_key("shift", true), "\u{21E7}");
        assert_eq!(english_key("Shift", false), "Shift");
        assert_eq!(english_key("alt", false), "Alt");
    }

    #[test]
    fn named_keys_show_symbols_and_aliases() {
        assert_eq!(english_key("esc", false), "Esc");
        assert_eq!(english_key("escape", true), "Esc");
        assert_eq!(english_key("return", false), "\u{21B5}");
        assert_eq!(english_key("enter", false), "\u{21B5}");
        assert_eq!(english_key("up", false), "\u{2191}");
        assert_eq!(english_key("plus", false), "+");
    }

    #[test]
    fn other_keys_are_upper_case_and_trimmed() {
        assert_eq!(english_key(" k ", false), "K");
        assert_eq!(english_key("f12", true), "F12");
    }
}
