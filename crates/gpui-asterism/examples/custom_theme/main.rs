//! An app with its own Astryx theme: `acmeTheme.ts`, which calls Astryx's
//! `defineTheme`, generated as `acme_theme.rs` by `cargo xtask theme`.
//!
//! `cargo run -p gpui-asterism --example custom_theme`

use gpui_asterism::*;

mod acme_theme;

struct Demo {
    notify: bool,
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        div().size_full().asterism_page(cx).p(px(32.0)).child(
            VStack::new()
                .gap(SpacingStep::S4)
                .child(Heading::new(2, "Acme"))
                .child(
                    HStack::new()
                        .gap(SpacingStep::S2)
                        .child(Button::new("save", "Save").variant(ButtonVariant::Primary))
                        .child(Button::new("cancel", "Cancel"))
                        .child(Badge::new("New")),
                )
                .child(
                    Card::new()
                        .variant(CardVariant::Muted)
                        .child(Text::new("Text in a muted card takes the accent.")),
                )
                .child(
                    Switch::new("notify", "Notifications")
                        .checked(self.notify)
                        .on_change(cx.listener(|this, checked, _, cx| {
                            this.notify = *checked;
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("mode", "Switch between light and dark")
                        .on_click(|_, _, cx| Theme::set_mode(cx.theme().mode().toggled(), cx)),
                ),
        )
    }
}

fn main() {
    gpui_asterism::application().run(|cx| {
        gpui_asterism::init(cx);
        Theme::set_theme(&acme_theme::ACME, cx);
        gpui_asterism::open_window(WindowOptions::default(), cx, |_, cx| {
            cx.new(|_| Demo { notify: true })
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
