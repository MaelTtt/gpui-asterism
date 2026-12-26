//! Fields that are typed in, sliders and file inputs.

use serde::Deserialize;
use serde_json::{Map, Value};

use gpui_asterism::{
    AnyElement, AutoCapitalize, Axis, ElementId, ElementSize, EnterKeyHint, EntryErrorBehavior,
    FieldStatus, FieldStatusPlacement, FieldStatusVariant, FileInput, FileInputMode, InputGroup,
    InputGroupText, InputStatusType, IntoElement, NumberInput, ParentElement as _, Slider,
    SliderMark, SliderValue, SliderValueDisplay, TextArea, TextInput, prelude::FluentBuilder as _,
    px,
};

use super::{
    Astryx, Children, parse,
    search::FilesProp,
    values::{StatusProps, WidthStyle, sized},
};

/// A TextInput's `type`: GPUI masks a password and has no other kinds.
#[derive(Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum InputType {
    #[default]
    Text,
    Password,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct FieldStatusProps {
    #[serde(rename = "type")]
    kind: Astryx<InputStatusType>,
    message: String,
    variant: Option<Astryx<FieldStatusPlacement>>,
    style: Option<WidthStyle>,
}

pub(super) fn field_status(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    _: ElementId,
) -> Result<AnyElement, String> {
    let p: FieldStatusProps = parse(props)?;
    let status = FieldStatus::new(p.kind.0, p.message)
        .when_some(p.variant, |this, variant| this.placement(variant.0));
    Ok(sized(status, p.style.map(|style| style.width)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct TextInputProps {
    label: String,
    value: String,
    #[serde(default, rename = "type")]
    kind: InputType,
    placeholder: Option<String>,
    description: Option<String>,
    label_tooltip: Option<String>,
    #[serde(default)]
    size: Astryx<ElementSize>,
    status: Option<StatusProps>,
    width: Option<f32>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    is_read_only: bool,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    #[serde(default)]
    is_label_hidden: bool,
    enter_key_hint: Option<Astryx<EnterKeyHint>>,
    auto_capitalize: Option<Astryx<AutoCapitalize>>,
    has_auto_correct: Option<bool>,
    #[serde(default)]
    has_auto_focus: bool,
    start_icon: Option<String>,
    #[serde(default)]
    is_loading: bool,
    #[serde(default)]
    has_clear: bool,
    status_variant: Option<Astryx<FieldStatusVariant>>,
    disabled_message: Option<String>,
}

pub(super) fn text_input(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TextInputProps = parse(props)?;
    Ok(TextInput::new(id, p.label)
        .when_some(p.label_tooltip, TextInput::label_tooltip)
        .value(p.value)
        .masked(p.kind == InputType::Password)
        .size(p.size.0)
        .disabled(p.is_disabled)
        .read_only(p.is_read_only)
        .optional(p.is_optional)
        .required(p.is_required)
        .label_hidden(p.is_label_hidden)
        .autofocus(p.has_auto_focus)
        .when_some(p.enter_key_hint, |input, hint| input.enter_key_hint(hint.0))
        .when_some(p.auto_capitalize, |input, capitalize| {
            input.auto_capitalize(capitalize.0)
        })
        .when_some(p.has_auto_correct, TextInput::auto_correct)
        .when_some(p.placeholder, TextInput::placeholder)
        .when_some(p.description, TextInput::description)
        .when_some(p.width, |input, width| input.width(px(width)))
        .when_some(p.status, |input, status| input.status(status.status()))
        .when_some(p.start_icon, |input, name| input.start_icon_named(&name))
        .loading(p.is_loading)
        .has_clear(p.has_clear)
        .when_some(p.status_variant, |input, v| input.status_variant(v.0))
        .when_some(p.disabled_message, TextInput::disabled_message)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct NumberInputProps {
    label: String,
    label_icon: Option<String>,
    value: Option<f64>,
    placeholder: Option<String>,
    description: Option<String>,
    label_tooltip: Option<String>,
    #[serde(default)]
    size: Astryx<ElementSize>,
    status: Option<StatusProps>,
    width: Option<f32>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    is_read_only: bool,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    #[serde(default)]
    is_label_hidden: bool,
    #[serde(default)]
    has_auto_focus: bool,
    start_icon: Option<String>,
    #[serde(default)]
    has_clear: bool,
    status_variant: Option<Astryx<FieldStatusVariant>>,
    disabled_message: Option<String>,
    min: Option<f64>,
    max: Option<f64>,
    step: Option<f64>,
    #[serde(default)]
    is_integer_only: bool,
    #[serde(default)]
    has_number_steppers: bool,
    units: Option<String>,
    is_wheel_enabled: Option<bool>,
    entry_error_behavior: Option<Astryx<EntryErrorBehavior>>,
    /// A handler, which the harness passes as a no-op for `true`: a held
    /// stepper commits through it when the pointer is released.
    #[serde(default)]
    on_change: bool,
}

pub(super) fn number_input(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: NumberInputProps = parse(props)?;
    Ok(NumberInput::new(id, p.label)
        .when_some(p.label_tooltip, NumberInput::label_tooltip)
        .when_some(p.label_icon, |input, name| input.label_icon_named(&name))
        .value(p.value)
        .size(p.size.0)
        .disabled(p.is_disabled)
        .read_only(p.is_read_only)
        .optional(p.is_optional)
        .required(p.is_required)
        .label_hidden(p.is_label_hidden)
        .autofocus(p.has_auto_focus)
        .when_some(p.placeholder, NumberInput::placeholder)
        .when_some(p.description, NumberInput::description)
        .when_some(p.width, |input, width| input.width(px(width)))
        .when_some(p.status, |input, status| input.status(status.status()))
        .when_some(p.start_icon, |input, name| input.start_icon_named(&name))
        .has_clear(p.has_clear)
        .when_some(p.status_variant, |input, v| input.status_variant(v.0))
        .when_some(p.disabled_message, NumberInput::disabled_message)
        .min(p.min)
        .max(p.max)
        .step(p.step)
        .integer_only(p.is_integer_only)
        .has_number_steppers(p.has_number_steppers)
        .when_some(p.units, NumberInput::units)
        .when_some(p.is_wheel_enabled, NumberInput::wheel_enabled)
        .when_some(p.entry_error_behavior, |input, b| {
            input.entry_error_behavior(b.0)
        })
        .when(p.on_change, |input| input.on_change(|_, _, _| {}))
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct TextAreaProps {
    label: String,
    value: String,
    rows: Option<usize>,
    max_length: Option<usize>,
    placeholder: Option<String>,
    description: Option<String>,
    label_tooltip: Option<String>,
    #[serde(default)]
    size: Astryx<ElementSize>,
    status: Option<StatusProps>,
    width: Option<f32>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    is_read_only: bool,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    #[serde(default)]
    is_label_hidden: bool,
    enter_key_hint: Option<Astryx<EnterKeyHint>>,
    auto_capitalize: Option<Astryx<AutoCapitalize>>,
    has_auto_correct: Option<bool>,
    #[serde(default)]
    has_auto_focus: bool,
    start_icon: Option<String>,
    #[serde(default)]
    is_loading: bool,
    status_variant: Option<Astryx<FieldStatusVariant>>,
    disabled_message: Option<String>,
}

pub(super) fn text_area(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TextAreaProps = parse(props)?;
    Ok(TextArea::new(id, p.label)
        .when_some(p.label_tooltip, TextArea::label_tooltip)
        .value(p.value)
        .size(p.size.0)
        .disabled(p.is_disabled)
        .read_only(p.is_read_only)
        .optional(p.is_optional)
        .required(p.is_required)
        .label_hidden(p.is_label_hidden)
        .autofocus(p.has_auto_focus)
        .when_some(p.enter_key_hint, |area, hint| area.enter_key_hint(hint.0))
        .when_some(p.auto_capitalize, |area, capitalize| {
            area.auto_capitalize(capitalize.0)
        })
        .when_some(p.has_auto_correct, TextArea::auto_correct)
        .when_some(p.rows, TextArea::rows)
        .when_some(p.max_length, TextArea::max_length)
        .when_some(p.placeholder, TextArea::placeholder)
        .when_some(p.description, TextArea::description)
        .when_some(p.width, |area, width| area.width(px(width)))
        .when_some(p.status, |area, status| area.status(status.status()))
        .when_some(p.start_icon, |area, name| area.start_icon_named(&name))
        .loading(p.is_loading)
        .when_some(p.status_variant, |area, v| area.status_variant(v.0))
        .when_some(p.disabled_message, TextArea::disabled_message)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct FileInputProps {
    label: String,
    value: Option<FilesProp>,
    mode: Option<Astryx<FileInputMode>>,
    #[serde(default)]
    is_multiple: bool,
    placeholder: Option<String>,
    description: Option<String>,
    label_tooltip: Option<String>,
    status: Option<StatusProps>,
    status_variant: Option<Astryx<FieldStatusVariant>>,
    width: Option<f32>,
    #[serde(default)]
    is_loading: bool,
    #[serde(default)]
    is_disabled: bool,
    disabled_message: Option<String>,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    #[serde(default)]
    is_label_hidden: bool,
}

pub(super) fn file_input(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: FileInputProps = parse(props)?;
    let files = match p.value {
        None => Vec::new(),
        Some(FilesProp::One(name)) => vec![name],
        Some(FilesProp::Several(names)) => names,
    };
    Ok(FileInput::new(id, p.label)
        .value(files)
        .multiple(p.is_multiple)
        .loading(p.is_loading)
        .disabled(p.is_disabled)
        .optional(p.is_optional)
        .required(p.is_required)
        .label_hidden(p.is_label_hidden)
        .when_some(p.mode, |field, mode| field.mode(mode.0))
        .when_some(p.placeholder, FileInput::placeholder)
        .when_some(p.description, FileInput::description)
        .when_some(p.label_tooltip, FileInput::label_tooltip)
        .when_some(p.width, |field, width| field.width(px(width)))
        .when_some(p.status, |field, status| field.status(status.status()))
        .when_some(p.status_variant, |field, v| field.status_variant(v.0))
        .when_some(p.disabled_message, FileInput::disabled_message)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct InputGroupProps {
    label: String,
    #[serde(default)]
    is_label_hidden: bool,
    description: Option<String>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    size: Option<Astryx<ElementSize>>,
    status: Option<StatusProps>,
    label_tooltip: Option<String>,
    style: Option<WidthStyle>,
}

pub(super) fn input_group(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: InputGroupProps = parse(props)?;
    let elements = children.elements(&id)?;
    let group = InputGroup::new(id, p.label)
        .label_hidden(p.is_label_hidden)
        .when_some(p.description, InputGroup::description)
        .disabled(p.is_disabled)
        .optional(p.is_optional)
        .required(p.is_required)
        .when_some(p.size, |group, size| group.size(size.0))
        .when_some(p.status, |group, status| group.status(status.status()))
        .when_some(p.label_tooltip, InputGroup::label_tooltip)
        .children(elements);
    Ok(sized(group, p.style.map(|style| style.width)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct InputGroupTextProps {}

pub(super) fn input_group_text(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    _: ElementId,
) -> Result<AnyElement, String> {
    let _: InputGroupTextProps = parse(props)?;
    Ok(InputGroupText::new(children.text()?).into_any_element())
}

#[derive(Deserialize)]
#[serde(untagged)]
enum SliderValueProp {
    Single(f32),
    Range([f32; 2]),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SliderMarkProp {
    value: f32,
    label: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct SliderProps {
    label: String,
    value: SliderValueProp,
    min: Option<f32>,
    max: Option<f32>,
    step: Option<f32>,
    orientation: Option<Astryx<Axis>>,
    #[serde(default)]
    value_display: Astryx<SliderValueDisplay>,
    marks: Option<Vec<SliderMarkProp>>,
    min_steps_between_thumbs: Option<u32>,
    #[serde(default)]
    is_disabled: bool,
    disabled_message: Option<String>,
    description: Option<String>,
    label_tooltip: Option<String>,
    #[serde(default)]
    is_label_hidden: bool,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    status: Option<StatusProps>,
    width: Option<f32>,
}

pub(super) fn slider(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: SliderProps = parse(props)?;
    let value = match p.value {
        SliderValueProp::Single(v) => SliderValue::Single(v),
        SliderValueProp::Range([start, end]) => SliderValue::Range(start, end),
    };
    let marks = p.marks.map(|list| {
        list.into_iter()
            .map(|m| {
                let mark = SliderMark::new(m.value);
                match m.label {
                    Some(label) => mark.label(label),
                    None => mark,
                }
            })
            .collect::<Vec<_>>()
    });
    Ok(Slider::new(id, p.label)
        .value(value)
        .when_some(p.label_tooltip, Slider::label_tooltip)
        .when_some(p.min, Slider::min)
        .when_some(p.max, Slider::max)
        .when_some(p.step, Slider::step)
        .when_some(p.orientation, |s, o| s.orientation(o.0))
        .value_display(p.value_display.0)
        .when_some(marks, Slider::marks)
        .when_some(p.min_steps_between_thumbs, Slider::min_steps_between_thumbs)
        .disabled(p.is_disabled)
        .when_some(p.disabled_message, Slider::disabled_message)
        .when_some(p.description, Slider::description)
        .label_hidden(p.is_label_hidden)
        .optional(p.is_optional)
        .required(p.is_required)
        .when_some(p.status, |s, st| s.status(st.status()))
        .when_some(p.width, |s, width| s.width(px(width)))
        .into_any_element())
}
