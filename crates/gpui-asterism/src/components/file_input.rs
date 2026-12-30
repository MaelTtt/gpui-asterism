//! Astryx's `FileInput`: a field that holds files picked from the system's
//! dialog or dropped on it.

use std::{
    path::{Path, PathBuf},
    rc::Rc,
};

use asterism_tokens::{Color, Component, Property, Tokens};
use gpui::{
    AnyElement, App, AppContext as _, BoxShadow, DispatchPhase, DragMoveEvent, ElementId, Entity,
    ExternalPaths, FocusHandle, HitboxBehavior, InteractiveElement as _, IntoElement, Length,
    MouseMoveEvent, MouseUpEvent, ParentElement as _, PathPromptOptions, RenderOnce, SharedString,
    StatefulInteractiveElement as _, Styled as _, Task, Window, canvas, point,
    prelude::FluentBuilder as _, px,
};

use crate::mirror::{self, Div, div};

use super::{
    AstryxValue as _, InputStatus, InputStatusType, Spinner, SpinnerSize, astryx_values,
    copied::announcement,
    dashed::dashed_border,
    field::{Field, FieldStatusVariant, LabelPress, Optionality, clear_button, described_by},
    file_types::Accept,
    focus::hover_group,
    icon::{Glyph, icon},
    padding_box,
    text_field::FieldProps,
    truncate::truncated_line,
    wrapped_text::wrapped_text,
};
use crate::{
    AsterismStyled as _,
    aria::{Aria as _, ControlStates, read_id},
    fade::{Fade, shown},
    i18n::{self, translate},
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _},
};

type FilesHandler = Rc<dyn Fn(&[PathBuf], &mut Window, &mut App)>;

/// How a [`FileInput`] looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FileInputMode {
    /// One line, as a text input.
    #[default]
    Input,
    /// A larger area with a dashed border, which also takes files dropped
    /// on it.
    Dropzone,
}

astryx_values!(FileInputMode { Input => "input", Dropzone => "dropzone" });

/// Astryx's `dropzoneHover` and `compact` ring: two pixels of a fifth of the
/// accent color (`FileInput.tsx`).
const HOVER_RING: f32 = 2.0;
const HOVER_RING_ALPHA: f32 = 0.2;
/// Astryx's disabled opacity.
const DISABLED_OPACITY: f32 = 0.5;

/// A field that holds files, as Astryx's `FileInput`. A press, Enter or Space
/// opens the system's file dialog; a [dropzone](FileInputMode::Dropzone) also
/// takes files dropped on it.
///
/// Controlled: `on_change` reports the files picked, none when they are
/// cleared or none was fit; store them and pass them back through
/// [`FileInput::value`] on the next render. The field holds one file unless
/// [`multiple`](Self::multiple).
///
/// Files that [`accept`](Self::accept), [`max_size`](Self::max_size) or
/// [`max_files`](Self::max_files) rule out are left out, and an error under
/// the field names them, unless you set a [`status`](Self::status). The
/// system's dialog does not filter by `accept`: the field checks what it
/// returns.
///
/// ```no_run
/// # use gpui_asterism::*;
/// # use std::path::PathBuf;
/// # let resume: Vec<PathBuf> = Vec::new();
/// FileInput::new("resume", "Resume")
///     .accept(".pdf,.docx")
///     .max_size(5 * 1024 * 1024)
///     .value(resume)
///     .on_change(|files, _, _| println!("{files:?}"));
/// ```
#[derive(IntoElement)]
pub struct FileInput {
    field: FieldProps,
    value: Vec<PathBuf>,
    mode: FileInputMode,
    multiple: bool,
    accept: Option<Accept>,
    max_size: Option<u64>,
    max_files: Option<usize>,
    loading: bool,
    status_variant: Option<FieldStatusVariant>,
    disabled_message: Option<SharedString>,
    on_change: Option<FilesHandler>,
}

impl FileInput {
    /// A file field; `label` is shown above it and names it.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            field: FieldProps::new(id.into(), label.into()),
            value: Vec::new(),
            mode: FileInputMode::default(),
            multiple: false,
            accept: None,
            max_size: None,
            max_files: None,
            loading: false,
            status_variant: None,
            disabled_message: None,
            on_change: None,
        }
    }

    /// The files the field holds.
    #[must_use]
    pub fn value(mut self, files: impl IntoIterator<Item = impl Into<PathBuf>>) -> Self {
        self.value = files.into_iter().map(Into::into).collect();
        self
    }

    /// Runs with the files picked or dropped that are fit, or with none when
    /// they are cleared or none was.
    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(&[PathBuf], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// One line, or a larger area to drop files on.
    #[must_use]
    pub fn mode(mut self, mode: FileInputMode) -> Self {
        self.mode = mode;
        self
    }

    /// Take several files at once (`isMultiple`).
    #[must_use]
    pub fn multiple(mut self, multiple: bool) -> Self {
        self.multiple = multiple;
        self
    }

    /// The files to take, as HTML's `accept` lists them: extensions, MIME
    /// types and families of them, such as `".pdf,image/*"`. A file's type
    /// comes from its extension.
    #[must_use]
    pub fn accept(mut self, accept: impl AsRef<str>) -> Self {
        self.accept = Accept::parse(accept.as_ref());
        self
    }

    /// The largest file to take, in bytes.
    #[must_use]
    pub fn max_size(mut self, bytes: u64) -> Self {
        self.max_size = Some(bytes);
        self
    }

    /// The most files to take, when [`multiple`](Self::multiple).
    #[must_use]
    pub fn max_files(mut self, files: usize) -> Self {
        self.max_files = Some(files);
        self
    }

    /// Show a spinner and take no files, as while the last ones upload.
    #[must_use]
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Text shown while the field is empty: "Choose file" or "Choose files"
    /// by default.
    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.field.placeholder = placeholder.into();
        self
    }

    /// Supporting text between the label and the field.
    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.field.description = Some(description.into());
        self
    }

    /// Help for an [`InfoTip`](crate::InfoTip) after the label, named "About
    /// {label}" (`labelTooltip`).
    #[must_use]
    pub fn label_tooltip(mut self, help: impl Into<SharedString>) -> Self {
        self.field.label_tooltip = Some(help.into());
        self
    }

    /// Keep the label as the accessible name without drawing it (or the
    /// description).
    #[must_use]
    pub fn label_hidden(mut self, hidden: bool) -> Self {
        self.field.label_hidden = hidden;
        self
    }

    /// Dim the field and take no files. It keeps its tab stop.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.field.disabled = disabled;
        self
    }

    /// Why the field is disabled, in a tooltip on hover and focus while it
    /// is.
    #[must_use]
    pub fn disabled_message(mut self, message: impl Into<SharedString>) -> Self {
        self.disabled_message = Some(message.into());
        self
    }

    /// Mark the label " ∙ Optional". Takes precedence over
    /// [`required`](Self::required).
    #[must_use]
    pub fn optional(mut self, optional: bool) -> Self {
        self.field.optional = optional;
        self
    }

    /// Mark the label " ∙ Required".
    #[must_use]
    pub fn required(mut self, required: bool) -> Self {
        self.field.required = required;
        self
    }

    /// A status of your own, in place of the error for files the field left
    /// out.
    #[must_use]
    pub fn status(mut self, status: InputStatus) -> Self {
        self.field.status = Some(status);
        self
    }

    /// How the status message is shown: attached under a one-line field and
    /// detached below a dropzone by default.
    #[must_use]
    pub fn status_variant(mut self, variant: FieldStatusVariant) -> Self {
        self.status_variant = Some(variant);
        self
    }

    /// The width of the whole field: label, control and status together.
    #[must_use]
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.field.width = Some(width.into());
        self
    }
}

/// The name a file shows and is checked by.
fn file_name(path: &Path) -> SharedString {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
        .into()
}

/// A file picked, with its size if it could be read.
struct Picked {
    path: PathBuf,
    size: Option<u64>,
}

/// Reads the sizes of `paths` and leaves folders out, off the main thread:
/// they may be on a slow disk.
fn read_files(paths: Vec<PathBuf>) -> Vec<Picked> {
    paths
        .into_iter()
        .filter_map(|path| {
            let metadata = std::fs::metadata(&path).ok();
            let folder = metadata.as_ref().is_some_and(std::fs::Metadata::is_dir);
            (!folder).then(|| Picked {
                size: metadata.map(|metadata| metadata.len()),
                path,
            })
        })
        .collect()
}

/// `bytes` in the largest unit that fits, as Astryx's `formatFileSize`.
fn file_size(bytes: u64, cx: &App) -> SharedString {
    const UNIT: f64 = 1024.0;
    let bytes = bytes as f64;
    let (key, size) = if bytes < UNIT {
        ("@astryx.fileInput.fileSize.bytes", bytes)
    } else if bytes < UNIT * UNIT {
        ("@astryx.fileInput.fileSize.kilobytes", bytes / UNIT)
    } else {
        (
            "@astryx.fileInput.fileSize.megabytes",
            bytes / (UNIT * UNIT),
        )
    };
    translate(cx, key, &[("size", size.into())])
}

/// What the current render lets the field do, for picks and drops that end
/// after it.
#[derive(Clone)]
struct Rules {
    accept: Option<Accept>,
    max_size: Option<u64>,
    max_files: Option<usize>,
    multiple: bool,
    /// Whether it takes no files now.
    locked: bool,
    on_change: Option<FilesHandler>,
}

impl Rules {
    /// The files of `picked` that are fit, and why each other is not, as
    /// Astryx's `validateFiles`.
    fn check(&self, mut picked: Vec<Picked>, cx: &App) -> (Vec<PathBuf>, Vec<SharedString>) {
        let mut errors = Vec::new();
        if let Some(accept) = &self.accept {
            picked.retain(|file| {
                let name = file_name(&file.path);
                let taken = accept.takes(&name);
                if !taken {
                    let name = &[("fileName", name.into())];
                    errors.push(translate(cx, "@astryx.fileInput.errorInvalidType", name));
                }
                taken
            });
        }
        if let Some(max_size) = self.max_size {
            picked.retain(|file| {
                let fits = file.size.is_none_or(|size| size <= max_size);
                if !fits {
                    let args = &[
                        ("fileName", file_name(&file.path).into()),
                        ("maxSize", file_size(max_size, cx).into()),
                    ];
                    errors.push(translate(cx, "@astryx.fileInput.errorMaxSize", args));
                }
                fits
            });
        }
        if let Some(max_files) = self.max_files.filter(|_| self.multiple)
            && picked.len() > max_files
        {
            let args = &[("maxFiles", max_files.into())];
            errors.push(translate(cx, "@astryx.fileInput.errorMaxFiles", args));
            picked.truncate(max_files);
        }
        (picked.into_iter().map(|file| file.path).collect(), errors)
    }
}

/// What a file field keeps between frames.
struct FileInputState {
    focus: FocusHandle,
    /// Around the button that opens the dialog and the one that clears.
    within: FocusHandle,
    rules: Rules,
    /// Why files of the last pick were left out.
    error: Option<SharedString>,
    /// The last outcome, for assistive technology.
    said: Option<SharedString>,
    /// Whether `said` tells of the pick that made the field busy, which then
    /// says nothing more (Astryx's `isPickAnnounced`).
    pick_said: bool,
    /// The files dragged over the field.
    over: Option<Vec<PathBuf>>,
    /// The files that the move being handled drags, wherever it is.
    dragged: Option<Vec<PathBuf>>,
    /// The dialog open now, or the files being read.
    pick: Option<Task<()>>,
}

/// Opens the system's file dialog, unless it is open.
fn browse(state: &Entity<FileInputState>, window: &Window, cx: &mut App) {
    let (idle, multiple) = {
        let state = state.read(cx);
        (
            state.pick.is_none() && !state.rules.locked,
            state.rules.multiple,
        )
    };
    if !idle {
        return;
    }
    let answer = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple,
        prompt: None,
    });
    let paths = async move { answer.await.ok()?.ok()? };
    take(state, paths, window, cx);
}

/// Hands the field the files `paths` resolves to, if any.
fn take(
    state: &Entity<FileInputState>,
    paths: impl Future<Output = Option<Vec<PathBuf>>> + 'static,
    window: &Window,
    cx: &mut App,
) {
    let field = state.downgrade();
    let task = window.spawn(cx, async move |cx| {
        let picked = match paths.await {
            Some(paths) => cx.background_spawn(async move { read_files(paths) }).await,
            None => Vec::new(),
        };
        let _ = cx.update(|window, cx| {
            let Some(state) = field.upgrade() else {
                return;
            };
            state.update(cx, |state, _| state.pick = None);
            if !picked.is_empty() {
                settle(&state, picked, window, cx);
            }
        });
    });
    state.update(cx, |state, _| state.pick = Some(task));
}

/// Reports the fit files of `picked` and says what became of them, as
/// Astryx's `handleFiles`.
fn settle(state: &Entity<FileInputState>, picked: Vec<Picked>, window: &mut Window, cx: &mut App) {
    let rules = state.read(cx).rules.clone();
    if rules.locked {
        return;
    }
    let (mut files, errors) = rules.check(picked, cx);
    if !rules.multiple {
        files.truncate(1);
    }
    let said = match (files.as_slice(), errors.is_empty()) {
        ([], _) | (_, false) => None,
        ([file], true) => Some(translate(
            cx,
            "@astryx.fileInput.fileSelected",
            &[("fileName", file_name(file).into())],
        )),
        (files, true) => Some(translate(
            cx,
            "@astryx.fileInput.filesSelected",
            &[("count", files.len().into())],
        )),
    };
    let error = (!errors.is_empty()).then(|| i18n::join_list(i18n::locale(cx), &errors).into());
    state.update(cx, |state, cx| {
        state.error = error;
        state.pick_said = said.is_some();
        state.said = said;
        cx.notify();
    });
    if let Some(on_change) = &rules.on_change {
        on_change(&files, window, cx);
    }
}

/// The box around the field's content: its border, fill and hover ring.
struct Frame {
    border: Color,
    fill: Color,
    dashed: bool,
    disabled: bool,
    /// Whether the pointer rings it.
    hovers: bool,
}

impl Frame {
    fn render(self, group: SharedString, t: &Tokens) -> Div {
        let width = t.size.border_width;
        let radius = t.radius.element;
        let ring = BoxShadow {
            color: t.color.accent.with_alpha_factor(HOVER_RING_ALPHA).hsla(),
            offset: point(px(0.0), px(0.0)),
            blur_radius: px(0.0),
            spread_radius: px(HOVER_RING),
            inset: true,
        };
        div()
            .absolute()
            .inset_0()
            .rounded(px(radius))
            .bg(self.fill.hsla())
            .when(self.disabled, |this| this.opacity(DISABLED_OPACITY))
            .map(|this| {
                if self.dashed {
                    this.child(dashed_border(width, radius, self.border))
                } else {
                    this.border(px(width)).border_color(self.border.hsla())
                }
            })
            .when(self.hovers, |this| {
                this.child(
                    padding_box(width, [radius; 4])
                        // The dashed border takes no room of its own.
                        .when(self.dashed, |this| this.inset(px(width)))
                        .group_hover(group, move |s| s.shadow(vec![ring])),
                )
            })
    }
}

impl RenderOnce for FileInput {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let dropzone = self.mode == FileInputMode::Dropzone;
        let disabled = self.field.disabled;
        let locked = disabled || self.loading;
        let status_variant = self.status_variant.unwrap_or(if dropzone {
            FieldStatusVariant::Detached
        } else {
            FieldStatusVariant::Attached
        });
        if self.field.placeholder.is_empty() {
            let key = if self.multiple {
                "@astryx.fileInput.placeholderMultiple"
            } else {
                "@astryx.fileInput.placeholder"
            };
            self.field.placeholder = translate(cx, key, &[]);
        }

        let rules = Rules {
            accept: self.accept,
            max_size: self.max_size,
            max_files: self.max_files,
            multiple: self.multiple,
            locked,
            on_change: self.on_change,
        };
        let state = window.use_keyed_state(self.field.named("state"), cx, |_, cx| FileInputState {
            focus: cx.focus_handle(),
            within: cx.focus_handle(),
            rules: rules.clone(),
            error: None,
            said: None,
            pick_said: false,
            over: None,
            dragged: None,
            pick: None,
        });
        let dragging = cx.has_active_drag();
        let loading = self.loading;
        let within = state.read(cx).within.clone();
        let has_focus = within.contains_focused(window, cx);
        let (focus, error, said, drag_over) = state.update(cx, |state, _| {
            state.rules = rules;
            if !dragging || locked || !dropzone {
                state.over = None;
            }
            if !loading {
                state.pick_said = false;
            } else if !state.pick_said {
                state.said = None;
            }
            (
                state.focus.clone(),
                state.error.clone(),
                state.said.clone(),
                state.over.is_some(),
            )
        });
        let said = said.or_else(|| loading.then(|| translate(cx, "@astryx.spinner.loading", &[])));
        if self.field.status.is_none() {
            self.field.status = error.map(InputStatus::error);
        }

        let f = &self.field;
        let status = f.status_type();
        let mut props = vec![("mode", self.mode.astryx_name())];
        if let Some(status) = status {
            props.push(("status", status.astryx_name()));
        }
        let base = cx.tokens();
        let scoped = scoped_tokens(&base, Component::FileInput, &props, cx);
        let t = scoped.clone().unwrap_or_else(|| base.clone());
        let c = &t.color;
        let icons = cx.theme().astryx().icons;
        let rem = f32::from(window.rem_size());

        let names = (!self.value.is_empty()).then(|| {
            let names: Vec<_> = self.value.iter().map(|path| file_name(path)).collect();
            SharedString::from(names.join(", "))
        });

        let fade = disabled.then(|| Fade::new(DISABLED_OPACITY, cx));
        let fill = if drag_over {
            c.accent_muted
        } else {
            c.background_surface
        };
        let ink = |color| shown(fade, color, fill).hsla();
        let border = match status {
            Some(InputStatusType::Warning) => c.border_warning,
            Some(InputStatusType::Error) => c.border_error,
            Some(InputStatusType::Success) => c.border_success,
            None if drag_over || has_focus => c.accent,
            None => c.border_control,
        };
        let group = hover_group("file-input", &f.id);
        let frame = Frame {
            border,
            fill,
            dashed: dropzone,
            disabled,
            hovers: !locked && !drag_over && (dropzone || !has_focus),
        }
        .render(group.clone(), &t);

        let upload = (!loading && (names.is_none() || !dropzone)).then(|| {
            // Icon's `md` is 1.25rem and its `sm` 1rem.
            let side = if dropzone { 1.25 * rem } else { rem };
            let mode = [("mode", self.mode.astryx_name())];
            let themed = t.component(Component::FileInputIcon, &mode);
            let color = themed
                .color(Property::Color, c.icon_secondary)
                .unwrap_or(c.icon_secondary);
            let side = themed.length(Property::FontSize).unwrap_or(side);
            icon(Glyph::Upload.of(icons), side, ink(color))
        });
        let spinner = loading.then(|| {
            let size = if dropzone {
                SpinnerSize::Md
            } else {
                SpinnerSize::Sm
            };
            div()
                .flex_none()
                .when(disabled, |this| this.opacity(DISABLED_OPACITY))
                .child(Spinner::new(f.named("spinner")).size(size).decorative())
        });
        let prompt = if drag_over {
            translate(cx, "@astryx.fileInput.dropHint", &[])
        } else {
            f.placeholder.clone()
        };
        // The files' names are in the button's own.
        let read = names
            .is_none()
            .then(|| read_id(&prompt, None, window, cx))
            .flatten();
        let text = match (&names, dropzone) {
            (_, true) if loading => None,
            (Some(names), true) => Some(
                div()
                    .max_w_full()
                    .overflow_hidden()
                    .text_center()
                    .text_color(ink(c.text_primary))
                    .child(wrapped_text(names.clone()))
                    .into_any_element(),
            ),
            (None, true) => Some(
                div()
                    .max_w_full()
                    .text_center()
                    .text_color(ink(c.text_secondary))
                    .child(wrapped_text(prompt).read_with(read))
                    .into_any_element(),
            ),
            (None, false) if !loading => Some(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_color(ink(c.text_secondary))
                    .child(wrapped_text(prompt).read_with(read))
                    .into_any_element(),
            ),
            (names, false) => Some(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_color(ink(c.text_primary))
                    .child(truncated_line(names.clone().unwrap_or(prompt)))
                    .into_any_element(),
            ),
        };
        // Only a tooltip's status has a place in a dropzone or a busy field.
        let status_icon = f
            .trailing_status(status_variant, None, f.disabled, &t, window, cx)
            .filter(|_| status_variant == FieldStatusVariant::Tooltip || !(dropzone || loading))
            .map(|icon| div().flex().flex_none().child(icon));
        let clear = (names.is_some() && !locked).then(|| {
            let label = &[("label", f.label.clone().into())];
            let label = translate(cx, "@astryx.fileInput.clearLabel", label);
            let state = state.clone();
            clear_button(
                f.named("clear"),
                label,
                move |window, cx| {
                    let (focus, on_change) = state.update(cx, |state, cx| {
                        state.error = None;
                        state.said = None;
                        cx.notify();
                        (state.focus.clone(), state.rules.on_change.clone())
                    });
                    focus.focus(window, cx);
                    if let Some(on_change) = on_change {
                        on_change(&[], window, cx);
                    }
                },
                &t,
                window,
                cx,
            )
        });

        let label = match &names {
            Some(names) => translate(
                cx,
                "@astryx.fileInput.triggerWithFiles",
                &[
                    ("label", f.label.clone().into()),
                    ("fileNames", names.clone().into()),
                ],
            ),
            None => f.label.clone(),
        };
        let description = described_by([
            f.description.as_ref(),
            f.status.as_ref().and_then(InputStatus::message_text),
            Optionality::new(f.optional, f.required)
                .required_text(cx)
                .map(|_| translate(cx, "@astryx.fileInput.required", &[]))
                .as_ref(),
            self.disabled_message.as_ref().filter(|_| disabled),
        ]);
        // Under the content, so that a press anywhere on the field is its.
        let trigger = mirror::Button::new(f.id.clone())
            .track_focus(&focus)
            .accessibility_label(label)
            .when_some(description, |this, description| {
                this.aria_description(description)
            })
            .aria({
                let states = ControlStates {
                    disabled: locked,
                    busy: loading,
                    invalid: f.status.as_ref().is_some_and(InputStatus::is_error),
                    ..ControlStates::default()
                };
                move |node| states.write(node)
            })
            .absolute()
            .inset_0()
            .when(!locked, |this| {
                let state = state.clone();
                this.cursor_pointer()
                    .on_click(move |_, window, cx| browse(&state, window, cx))
            });

        let label_press = LabelPress::focus(focus).opens(false, {
            let state = state.clone();
            move |window, cx| browse(&state, window, cx)
        });

        let element = t.size.element_md;
        let border_width = t.size.border_width;
        let line = t.text.body.line_height();
        let control = div()
            .id(f.named("control"))
            .track_focus(&within)
            .group(group)
            .relative()
            .flex()
            .items_center()
            .gap(px(t.space.s2))
            .map(|this| {
                if dropzone {
                    this.flex_col()
                        .justify_center()
                        .py(px(border_width + t.space.s6))
                        .px(px(border_width + t.space.s4))
                } else {
                    let pad = ((element - line - 2.0 * border_width) / 2.0).max(0.0);
                    this.min_h(px(element))
                        .py(px(border_width + pad))
                        .px(px(border_width + t.space.s2))
                }
            })
            .font_stack(cx.theme().body_font())
            .type_style(&t.text.body)
            .child(frame)
            .child(trigger)
            .children(upload)
            .children(text)
            .children(spinner)
            .children(status_icon)
            .children(clear)
            .children(said.map(|text| announcement(f.named("said"), text)))
            .when(dropzone && !locked, |this| this.child(drop_target(&state)));
        let control = scope(scoped, control);
        let control = f.explain_disabled(control, self.disabled_message, None);
        wrap(
            self.field,
            control,
            label_press,
            status_variant,
            element / 2.0,
            window,
            cx,
        )
    }
}

/// Covers the field it is a child of and takes the files dropped there,
/// noting which are over it. GPUI's `on_drop` misses files dropped after a
/// key press: an element counts as hovered only while the pointer is the last
/// input, and dragging files into the window does not make it so.
fn drop_target(state: &Entity<FileInputState>) -> impl IntoElement {
    let (moved, state) = (state.clone(), state.clone());
    div()
        .absolute()
        .inset_0()
        .on_drag_move::<ExternalPaths>(move |event: &DragMoveEvent<ExternalPaths>, _, cx| {
            let paths = event.drag(cx).paths().to_vec();
            moved.update(cx, |state, _| state.dragged = Some(paths));
        })
        .child(
            canvas(
                |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
                move |_, hitbox, window, _| {
                    let (hovered, dropped) = (hitbox.clone(), state.clone());
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                        if phase != DispatchPhase::Bubble {
                            return;
                        }
                        let inside = hovered.is_hovered_at(event.position, window);
                        state.update(cx, |state, cx| {
                            let over = state.dragged.take().filter(|_| inside);
                            if state.over != over {
                                state.over = over;
                                cx.notify();
                            }
                        });
                    });
                    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                        if phase != DispatchPhase::Bubble
                            || !hitbox.is_hovered_at(event.position, window)
                        {
                            return;
                        }
                        let over = dropped.update(cx, |state, _| state.over.take());
                        if let Some(paths) = over.filter(|_| cx.has_active_drag()) {
                            cx.stop_propagation();
                            take(&dropped, std::future::ready(Some(paths)), window, cx);
                        }
                    });
                },
            )
            .size_full(),
        )
}

/// The label and description above `control` and the status under it. Unlike
/// `FieldProps::wrap`'s, the control is as narrow as its text wraps, where a
/// text input keeps a browser's default width.
fn wrap(
    field: FieldProps,
    control: AnyElement,
    label_press: LabelPress,
    variant: FieldStatusVariant,
    overlap: f32,
    window: &mut Window,
    cx: &mut App,
) -> Div {
    let label_tooltip = field
        .label_tooltip
        .map(|help| ((field.id.clone(), "label-tooltip").into(), help));
    Field {
        description: field.description,
        label_tooltip,
        label_hidden: field.label_hidden,
        disabled: field.disabled,
        optionality: Optionality::new(field.optional, field.required),
        said: field
            .status
            .as_ref()
            .and_then(|status| status.said(&field.id)),
        status: field.status.and_then(|status| match variant {
            FieldStatusVariant::Attached => status.attached(overlap),
            FieldStatusVariant::Detached => status.detached(),
            FieldStatusVariant::Tooltip => None,
        }),
        width: field.width,
        label_press: Some(label_press),
        ..Field::new(field.label)
    }
    .render(&field.id, control, window, cx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_input_builder() {
        let input = FileInput::new("resume", "Resume")
            .value(["/home/ada/resume.pdf"])
            .mode(FileInputMode::Dropzone)
            .multiple(true)
            .accept(".pdf")
            .max_size(1024)
            .max_files(2)
            .loading(true)
            .placeholder("Drop it here")
            .description("PDF only")
            .label_tooltip("Kept for a year")
            .label_hidden(true)
            .disabled(true)
            .disabled_message("Closed")
            .optional(true)
            .required(true)
            .status(InputStatus::error("Too old"))
            .status_variant(FieldStatusVariant::Tooltip)
            .width(px(320.0))
            .on_change(|_, _, _| {});
        assert_eq!(input.value, [PathBuf::from("/home/ada/resume.pdf")]);
        assert_eq!(input.mode, FileInputMode::Dropzone);
        assert!(input.multiple && input.loading && input.field.disabled);
        assert_eq!(input.accept, Accept::parse(".pdf"));
        assert_eq!((input.max_size, input.max_files), (Some(1024), Some(2)));
        assert_eq!(input.field.placeholder.as_ref(), "Drop it here");
        assert_eq!(input.status_variant, Some(FieldStatusVariant::Tooltip));
        assert_eq!(input.disabled_message.as_deref(), Some("Closed"));
        assert_eq!(input.field.width, Some(px(320.0).into()));
        assert!(input.on_change.is_some());
    }

    #[gpui::test]
    fn sizes_read_as_astryx_writes_them(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            crate::init(cx);
            assert_eq!(file_size(1023, cx), "1023 B");
            assert_eq!(file_size(1024, cx), "1.0 KB");
            assert_eq!(file_size(1536, cx), "1.5 KB");
            assert_eq!(file_size(5 * 1024 * 1024, cx), "5.0 MB");
        });
    }
}
