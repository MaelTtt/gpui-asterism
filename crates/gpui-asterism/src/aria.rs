//! Accessibility states GPUI has no setter for.
//!
//! GPUI's `aria_*` methods cover names, values and a few states. The node it
//! hands to the platform holds more: whether a change is read out (`live`),
//! disabled, busy, current, required, invalid. `Aria::aria` writes them.

use std::cell::RefCell;

use gpui::{
    StatefulInteractiveElement,
    accesskit::{AriaCurrent, Invalid, Live, Node},
};

thread_local! {
    /// The nodes written since a test began to read them. See [`written`].
    static WRITTEN: RefCell<Option<Vec<Node>>> = const { RefCell::new(None) };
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

    /// Disabled, for an element that keeps its place in the tab order.
    fn aria_disabled(self) -> Self {
        self.aria(Node::set_disabled)
    }
}

impl<E: StatefulInteractiveElement> Aria for E {}

/// The states of a form control.
#[derive(Clone, Copy, Default)]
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

/// The accessibility nodes components write states on while `f` draws, for
/// tests: GPUI's own dump leaves these states out.
#[doc(hidden)]
pub fn written(f: impl FnOnce()) -> Vec<Node> {
    WRITTEN.set(Some(Vec::new()));
    f();
    WRITTEN.take().unwrap_or_default()
}
