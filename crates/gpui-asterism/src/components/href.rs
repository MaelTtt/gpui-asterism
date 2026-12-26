//! Opening a component's `href`.

use gpui::{App, ClickEvent, SharedString, StatefulInteractiveElement, Window};

/// Astryx's `isSafeUrl`: every URL but a blocked scheme, compared without
/// control characters, in lowercase and without spaces after the colon.
pub(super) fn is_safe_url(url: &str) -> bool {
    let normalized: String = url.chars().filter(|c| !c.is_ascii_control()).collect();
    let lower = normalized.trim().to_lowercase();
    let lower = match lower.split_once(':') {
        Some((scheme, rest))
            if !scheme.is_empty()
                && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
                && scheme
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c)) =>
        {
            format!("{scheme}:{}", rest.trim_start_matches(' '))
        }
        _ => lower,
    };
    !(lower.starts_with("javascript:")
        || lower.starts_with("vbscript:")
        || lower.starts_with("data:text/html"))
}

/// Opens a component's `href`, unless its scheme is blocked, as Astryx's
/// `useLinkComponent` drops such a destination.
pub(super) fn open_href(href: &str, cx: &App) {
    if is_safe_url(href) {
        cx.open_url(href);
    }
}

/// What a browser gives every link: a middle click opens it, without a click
/// for the component's own handler.
pub(super) trait MiddleClick: StatefulInteractiveElement + Sized {
    fn on_middle_click(
        self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_aux_click(move |event, window, cx| {
            if event.is_middle_click() {
                handler(event, window, cx);
            }
        })
    }

    fn middle_click_opens(self, href: impl Into<Option<SharedString>>) -> Self {
        match href.into() {
            Some(href) => self.on_middle_click(move |_, _, cx| open_href(&href, cx)),
            None => self,
        }
    }
}

impl<E: StatefulInteractiveElement> MiddleClick for E {}

#[cfg(test)]
mod tests {
    use super::is_safe_url;

    #[test]
    fn blocked_schemes_are_not_safe() {
        assert!(is_safe_url("https://example.com"));
        assert!(is_safe_url("/relative/path"));
        assert!(is_safe_url("mailto:someone@example.com"));
        assert!(!is_safe_url("javascript:alert(1)"));
        assert!(!is_safe_url(" JavaScript:alert(1)"));
        assert!(!is_safe_url("java\tscript:alert(1)"));
        assert!(!is_safe_url("data: text/html,<p>"));
        assert!(!is_safe_url("vbscript:msgbox"));
    }
}
