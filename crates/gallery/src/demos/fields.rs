//! Fields that are typed in, forms and sliders.

use std::path::PathBuf;

use gpui_asterism::*;

use crate::{Gallery, row};

impl Gallery {
    pub(super) fn inputs(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap_5()
            .w(px(320.0))
            .child(
                TextInput::new("name", "Name")
                    .description("As it appears on your card.")
                    .required(true)
                    .has_clear(true)
                    .value(self.name.clone())
                    .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                        this.name = value.clone();
                        cx.notify();
                    })),
            )
            .child(
                TextInput::new("email", "Email")
                    .optional(true)
                    .label_tooltip("Receipts and sign-in links go here.")
                    .start_icon("@")
                    .placeholder("you@example.com")
                    .status(InputStatus::error("Add the domain, like example.com."))
                    .value(self.email.clone())
                    .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                        this.email = value.clone();
                        cx.notify();
                    })),
            )
            .child(
                TextInput::new("password", "Password (masked, small)")
                    .size(ElementSize::Sm)
                    .masked(true)
                    .status(InputStatus::new(InputStatusType::Success))
                    .value(self.password.clone())
                    .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                        this.password = value.clone();
                        cx.notify();
                    })),
            )
            .child(
                TextInput::new("search", "Search")
                    .label_hidden(true)
                    .size(ElementSize::Lg)
                    .placeholder("Search (large, label hidden)"),
            )
            .child(
                TextInput::new("locked-input", "Disabled")
                    .disabled(true)
                    .disabled_message("Only an admin can change this.")
                    .value("Can't touch this"),
            )
            .into_any_element()
    }

    pub(super) fn forms(&self, _cx: &mut Context<'_, Self>) -> AnyElement {
        row()
            .items_start()
            .child(
                div().w(px(400.0)).child(
                    FormLayout::new("form-labels")
                        .direction(FormLayoutDirection::HorizontalLabels)
                        .default_optionality(FormOptionality::Required)
                        .child(TextInput::new("form-name", "Name").value("Ada Lovelace"))
                        .child(
                            TextInput::new("form-handle", "Display name")
                                .description("Shown on your profile")
                                .optional(true),
                        )
                        .child(TextArea::new("form-bio", "Bio").value("Mathematician.")),
                ),
            )
            .child(
                div().w(px(360.0)).child(
                    FormLayout::new("form-stack")
                        .child(
                            FormLayout::new("form-row")
                                .direction(FormLayoutDirection::Horizontal)
                                .child(TextInput::new("form-city", "City").value("London"))
                                .child(TextInput::new("form-postcode", "Postcode")),
                        )
                        .child(TextInput::new("form-street", "Street").required(true)),
                ),
            )
            .into_any_element()
    }

    pub(super) fn file_inputs(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap_5()
            .w(px(320.0))
            .child(
                FileInput::new("license", "Captain's license")
                    .description("A PDF or a picture, up to 5 MB.")
                    .accept(".pdf,image/*")
                    .max_size(5 * 1024 * 1024)
                    .value(self.license.clone())
                    .on_change(cx.listener(|this, files: &[PathBuf], _, cx| {
                        this.license = files.to_vec();
                        cx.notify();
                    })),
            )
            .child(
                FileInput::new("logs", "Ship's logs")
                    .description("Up to three text files.")
                    .mode(FileInputMode::Dropzone)
                    .placeholder("Drop files here, or press to choose")
                    .multiple(true)
                    .accept("text/*,.log")
                    .max_files(3)
                    .value(self.logs.clone())
                    .on_change(cx.listener(|this, files: &[PathBuf], _, cx| {
                        this.logs = files.to_vec();
                        cx.notify();
                    })),
            )
            .child(
                FileInput::new("manifest", "Cargo manifest")
                    .value(["manifest-q3.csv"])
                    .loading(true),
            )
            .child(
                FileInput::new("permit", "Harbor permit")
                    .required(true)
                    .status(InputStatus::error("Add the permit to dock")),
            )
            .into_any_element()
    }

    pub(super) fn input_groups(&self, _cx: &mut Context<'_, Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap_5()
            .w(px(320.0))
            .child(
                InputGroup::new("price-group", "Price")
                    .description("Before tax")
                    .child(InputGroupText::new("$"))
                    .child(TextInput::new("price", "Amount").value("42"))
                    .child(InputGroupText::new("USD")),
            )
            .child(
                InputGroup::new("search-group", "Search")
                    .label_hidden(true)
                    .size(ElementSize::Sm)
                    .child(
                        TextInput::new("search-docs", "Query").placeholder("Search docs (small)"),
                    )
                    .child(Button::new("search-go", "Go")),
            )
            .child(
                InputGroup::new("seats-group", "Seats")
                    .status(InputStatus::warning("More seats than your plan has"))
                    .child(NumberInput::new("seats-count", "Seats").value(12.0))
                    .child(InputGroupText::new("seats")),
            )
            .child(
                InputGroup::new("invite-group", "Invite link")
                    .disabled(true)
                    .child(Button::new("invite-copy", "Copy"))
                    .child(TextInput::new("invite-link", "Link").value("example.com/i/42")),
            )
            .into_any_element()
    }

    pub(super) fn numbers(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap_5()
            .w(px(320.0))
            .child(
                NumberInput::new("seats", "Seats")
                    .description("Whole seats, 1 to 12; Up and Down step.")
                    .min(1.0)
                    .max(12.0)
                    .integer_only(true)
                    .has_number_steppers(true)
                    .value(self.seats)
                    .on_change(cx.listener(|this, value: &Option<f64>, _, cx| {
                        this.seats = *value;
                        cx.notify();
                    })),
            )
            .child(
                NumberInput::new("budget", "Budget")
                    .optional(true)
                    .has_clear(true)
                    .step(50.0)
                    .units("USD")
                    .placeholder("0")
                    .format_value(|v| format!("{v:.2}").into())
                    .value(self.budget)
                    .on_change(cx.listener(|this, value: &Option<f64>, _, cx| {
                        this.budget = *value;
                        cx.notify();
                    })),
            )
            .child(
                NumberInput::new("opacity", "Opacity (small, warning)")
                    .size(ElementSize::Sm)
                    .min(0.0)
                    .max(100.0)
                    .units("%")
                    .status(InputStatus::warning("Below 20% is hard to see."))
                    .value(Some(15.0)),
            )
            .child(
                NumberInput::new("locked-number", "Disabled")
                    .disabled(true)
                    .has_number_steppers(true)
                    .disabled_message("Set by the plan.")
                    .value(Some(40.0)),
            )
            .into_any_element()
    }

    pub(super) fn areas(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap_5()
            .w(px(320.0))
            .child(
                TextArea::new("bio", "Bio")
                    .description("A few lines about you.")
                    .max_length(120)
                    .value(self.bio.clone())
                    .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                        this.bio = value.clone();
                        cx.notify();
                    })),
            )
            .child(
                TextArea::new("note", "Note (small, over its limit)")
                    .size(ElementSize::Sm)
                    .rows(2)
                    .max_length(40)
                    .status(InputStatus::warning("Keep it under 40 characters."))
                    .value(self.note.clone())
                    .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                        this.note = value.clone();
                        cx.notify();
                    })),
            )
            .child(
                TextArea::new("feedback", "Feedback")
                    .optional(true)
                    .loading(true)
                    .size(ElementSize::Lg)
                    .placeholder("Tell us anything (large)"),
            )
            .child(
                TextArea::new("locked-area", "Disabled")
                    .disabled(true)
                    .rows(1)
                    .value("Read me, don't edit me"),
            )
            .into_any_element()
    }

    pub(super) fn field_statuses(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let t = cx.tokens();
        div()
            .flex()
            .flex_col()
            .gap(px(t.space.s3))
            .max_w(px(360.0))
            .child(
                div()
                    .flex()
                    // The status comes first so the control paints over the
                    // part of it that reaches behind; the reversed column
                    // still shows it below.
                    .flex_col_reverse()
                    .child(FieldStatus::new(
                        InputStatusType::Error,
                        "Use an address with a domain, such as name@example.com",
                    ))
                    .child(
                        div()
                            .h(px(t.size.element_md))
                            .px(px(t.space.s3))
                            .flex()
                            .items_center()
                            .rounded(px(t.radius.element))
                            .border_1()
                            .border_color(t.color.error.hsla())
                            .bg(t.color.background_surface.hsla())
                            .child(Text::new("name@example")),
                    ),
            )
            .children(
                [
                    (InputStatusType::Warning, "This will be visible to others"),
                    (InputStatusType::Success, "Username is available"),
                ]
                .map(|(status, message)| {
                    FieldStatus::new(status, message).placement(FieldStatusPlacement::Detached)
                }),
            )
            .into_any_element()
    }

    pub(super) fn sliders(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let t = cx.tokens();
        let volume = self.slider_volume;
        let price_range = self.slider_range;
        let gain = self.slider_gain;
        div()
            .flex()
            .flex_col()
            .gap(px(t.space.s4))
            .child(
                Slider::new("gallery-volume", "Volume")
                    .description("Tooltip on hover, focus, or drag")
                    .value(volume)
                    .width(px(300.0))
                    .format_value(|v| SharedString::from(format!("{v:.0}%")))
                    .on_change(cx.listener(|this, next: &SliderValue, _, cx| {
                        this.slider_volume = next.end();
                        cx.notify();
                    })),
            )
            .child(
                Slider::new("gallery-range", "Price range")
                    .value(price_range)
                    .min(0.0)
                    .max(100.0)
                    .step(5.0)
                    .min_steps_between_thumbs(2)
                    .value_display(SliderValueDisplay::Text)
                    .format_value(|v| SharedString::from(format!("${v:.0}")))
                    .marks([
                        SliderMark::new(0.0).label("$0"),
                        SliderMark::new(50.0).label("$50"),
                        SliderMark::new(100.0).label("$100"),
                    ])
                    .width(px(300.0))
                    .on_change(cx.listener(|this, next: &SliderValue, _, cx| {
                        this.slider_range = (next.start(), next.end());
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(t.space.s6))
                    .child(
                        Slider::new("gallery-gain", "Gain")
                            .vertical()
                            .value(gain)
                            .value_display(SliderValueDisplay::Text)
                            .marks([
                                SliderMark::new(0.0).label("0"),
                                SliderMark::new(50.0).label("50"),
                                SliderMark::new(100.0).label("100"),
                            ])
                            .width(px(90.0))
                            .on_change(cx.listener(|this, next: &SliderValue, _, cx| {
                                this.slider_gain = next.end();
                                cx.notify();
                            })),
                    )
                    .child(
                        Slider::new("gallery-locked", "Output limit")
                            .value(75.0)
                            .disabled(true)
                            .disabled_message("Locked while sharing audio")
                            .value_display(SliderValueDisplay::Text)
                            .width(px(180.0)),
                    ),
            )
            .into_any_element()
    }
}
