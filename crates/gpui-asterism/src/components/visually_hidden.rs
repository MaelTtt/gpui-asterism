use gpui::{App, IntoElement, RenderOnce, SharedString, Styled as _, Window, px};

use crate::{aria::read_as, mirror::div};

/// Text only a screen reader gets, as Astryx's `VisuallyHidden`: the title
/// of a page whose layout already says what it is, or a word that only
/// matters read aloud. It takes no room and draws nothing.
///
/// ```no_run
/// # use gpui_asterism::*;
/// LayoutContent::new().child(VisuallyHidden::new("Files").heading(1));
/// ```
#[derive(IntoElement)]
pub struct VisuallyHidden {
    text: SharedString,
    level: Option<u8>,
}

impl VisuallyHidden {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            level: None,
        }
    }

    /// Announced as a heading of this level, from 1 to 6 (`as="h1"` in
    /// Astryx).
    #[must_use]
    pub fn heading(mut self, level: u8) -> Self {
        self.level = Some(level.clamp(1, 6));
        self
    }
}

impl RenderOnce for VisuallyHidden {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // Out of its parent's flow, so that it adds no gap in a stack.
        let place = div().absolute().top_0().left_0().size(px(1.0));
        read_as(place, &self.text, self.level, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_sets_text_and_level() {
        let hidden = VisuallyHidden::new("Files");
        assert_eq!((hidden.text.as_ref(), hidden.level), ("Files", None));
        assert_eq!(hidden.heading(9).level, Some(6));
    }
}
