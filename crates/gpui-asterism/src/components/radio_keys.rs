//! The keys of a row of radios that GPUI Kit's `RadioGroup` treats otherwise
//! than Astryx's `useListFocus` with a horizontal orientation.

use gpui::{App, FocusHandle, KeyDownEvent, Window};

/// Home and End go to the first and last radio and pick it; Up and Down do
/// nothing, so that they can scroll what is around. Add it to the group with
/// `capture_key_down`: the group moves on Up and Down otherwise.
///
/// `radios` has no handle for a disabled one; `pick` runs for one that is not
/// `checked` yet.
pub(super) fn horizontal_radio_keys(
    radios: Vec<Option<FocusHandle>>,
    checked: Option<usize>,
    pick: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static {
    move |event, window, cx| {
        if event.keystroke.modifiers.modified() {
            return;
        }
        let target = match event.keystroke.key.as_str() {
            "up" | "down" => {
                // `RadioGroup` leaves a prevented key alone, and it still
                // goes on to the parents.
                window.prevent_default();
                return;
            }
            "home" => radios.iter().position(Option::is_some),
            "end" => radios.iter().rposition(Option::is_some),
            _ => return,
        };
        cx.stop_propagation();
        window.prevent_default();
        let Some((index, handle)) =
            target.and_then(|index| radios[index].as_ref().map(|handle| (index, handle)))
        else {
            return;
        };
        window.focus(handle, cx);
        if checked != Some(index) {
            pick(index, window, cx);
        }
    }
}
