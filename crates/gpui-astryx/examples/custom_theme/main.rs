//! An app with its own Astryx theme: `acmeTheme.ts`, which calls Astryx's
//! `defineTheme`, generated as `acme_theme.rs` by `cargo xtask theme`.
//!
//! `cargo run -p gpui-astryx --example custom_theme`

use gpui_astryx::*;

mod acme_theme;

struct Demo {
    notify: bool,
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        div().size_full().astryx_page(cx).p(px(32.0)).child(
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
    gpui_astryx::application().run(|cx| {
        gpui_astryx::init(cx);
        Theme::set_theme(&acme_theme::ACME, cx);
        gpui_astryx::open_window(WindowOptions::default(), cx, |_, cx| {
            cx.new(|_| Demo { notify: true })
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
