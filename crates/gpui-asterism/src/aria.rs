//! Accessibility states GPUI has no setter for.
//!
//! GPUI's `aria_*` methods cover names, values and a few states. The node it
//! hands to the platform holds more: whether a change is read out (`live`),
//! disabled, busy, current, required, invalid. `Aria::aria` writes them.

use std::{
    cell::RefCell,
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher as _},
};

use gpui::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement, RenderOnce, Role,
    SharedString, StatefulInteractiveElement, Window,
    accesskit::{Action, AriaCurrent, Invalid, Live, Node},
};

use crate::mirror::Div;

thread_local! {
    /// The nodes written since a test began to read them. See [`written`].
    static WRITTEN: RefCell<Option<Vec<Node>>> = const { RefCell::new(None) };
    /// The texts painted since a test began to read them. See [`texts_drawn`].
    static DRAWN: RefCell<Option<Vec<SharedString>>> = const { RefCell::new(None) };
}

pub(crate) trait Aria: StatefulInteractiveElement {
    /// Runs `write` on the element's accessibility node, which it has with an
    /// id and a role. GPUI keeps one such function per element, so a second
    /// call replaces the first.
    fn aria(self, write: impl FnOnce(&mut Node) + 'static) -> Self {
        self.a11y_synthetic_children(move |builder| {
            let node = builder.parent_node();
            write(node);
            WRITTEN.with_borrow_mut(|written| {
                if let Some(written) = written {
                    written.push(node.clone());
                }
            });
        })
    }

    /// Reads the element's name out when it appears or changes: at once if
    /// `urgent`, else once the screen reader is done with what it says.
    fn aria_live(self, urgent: bool) -> Self {
        self.aria(move |node| {
            node.set_live(if urgent {
                Live::Assertive
            } else {
                Live::Polite
            });
            // The bridge GPUI has to macOS reads out a node's value there,
            // not its name.
            if cfg!(target_os = "macos")
                && let Some(name) = node.label().map(str::to_owned)
            {
                node.set_value(name);
            }
        })
    }

    /// The current page, step or date among its siblings.
    fn aria_current(self, current: AriaCurrent) -> Self {
        self.aria(move |node| node.set_aria_current(current))
    }

    /// Lets assistive technology click the element, whose clicks the popup
    /// around it takes: GPUI offers that only with a click listener.
    fn aria_clickable(self) -> Self {
        self.aria(|node| node.add_action(Action::Click))
    }

    /// Disabled, for an element that keeps its place in the tab order.
    fn aria_disabled(self) -> Self {
        self.aria(Node::set_disabled)
    }
}

impl<E: StatefulInteractiveElement> Aria for E {}

/// The states of a form control.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct ControlStates {
    /// For a control that keeps its place in the tab order.
    pub disabled: bool,
    pub busy: bool,
    pub required: bool,
    pub read_only: bool,
    pub invalid: bool,
}

impl ControlStates {
    pub(crate) fn write(self, node: &mut Node) {
        if self.disabled {
            node.set_disabled();
        }
        if self.busy {
            node.set_busy();
        }
        if self.required {
            node.set_required();
        }
        if self.read_only {
            node.set_read_only();
        }
        if self.invalid {
            node.set_invalid(Invalid::True);
        }
    }
}

thread_local! {
    /// How many texts that say the same are drawn so far under one parent.
    static TEXTS: RefCell<HashMap<u64, u32>> = RefCell::default();
}

/// `this` as an element screen readers read as `text`, a heading if it has a
/// level. Without a screen reader it stays as it is.
///
/// GPUI wants an id for that, unique under the element's parent, and a text
/// has none of its own: it takes one from what it says and how many before
/// it say the same, so it stays the same text when others come and go.
pub(crate) fn read_as(
    this: Div,
    text: &SharedString,
    level: Option<u8>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let Some(id) = read_id(text, level, window, cx) else {
        return this.into_any_element();
    };
    let this = this.id(id);
    match level {
        Some(level) => this
            .role(Role::Heading)
            .aria_label(text.clone())
            .aria_level(level.into()),
        None => this.role(Role::Label).aria_value(text.clone()),
    }
    .into_any_element()
}

/// [`read_as`] where the window is out of reach.
#[derive(IntoElement)]
pub(crate) struct ReadAs(pub(crate) Div, pub(crate) SharedString);

impl RenderOnce for ReadAs {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        read_as(self.0, &self.1, None, window, cx)
    }
}

/// The id of an element screen readers read as `text`, a heading if it has
/// a level. None without a screen reader.
pub(crate) fn read_id(
    text: &SharedString,
    level: Option<u8>,
    window: &mut Window,
    cx: &mut App,
) -> Option<ElementId> {
    if !window.is_a11y_active() || text.trim().is_empty() {
        return None;
    }
    let said = hash(&(text, level));
    let handle = window.window_handle().window_id();
    let place = window.with_global_id(ElementId::Integer(said), |id, _| hash(&(handle, id)));
    let before = TEXTS.with_borrow_mut(|texts| {
        if texts.is_empty() {
            cx.defer(|_| TEXTS.with_borrow_mut(HashMap::clear));
        }
        let count = texts.entry(place).or_default();
        *count += 1;
        *count - 1
    });
    Some(ElementId::NamedInteger(
        "read".into(),
        hash(&(said, before)),
    ))
}

fn hash(value: &impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// Notes that a text is painted, for [`texts_drawn`].
pub(crate) fn drew(text: &SharedString) {
    DRAWN.with_borrow_mut(|drawn| {
        if let Some(drawn) = drawn
            && !text.trim().is_empty()
        {
            drawn.push(text.clone());
        }
    });
}

/// The texts components paint while `f` draws, for tests: each should reach
/// screen readers.
#[doc(hidden)]
pub fn texts_drawn(f: impl FnOnce()) -> Vec<SharedString> {
    DRAWN.set(Some(Vec::new()));
    f();
    DRAWN.take().unwrap_or_default()
}

/// The accessibility nodes components write states on while `f` draws, for
/// tests: GPUI's own dump leaves these states out.
#[doc(hidden)]
pub fn written(f: impl FnOnce()) -> Vec<Node> {
    WRITTEN.set(Some(Vec::new()));
    f();
    WRITTEN.take().unwrap_or_default()
}
