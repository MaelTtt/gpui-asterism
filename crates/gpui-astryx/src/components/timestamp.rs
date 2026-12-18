//! Astryx's `Timestamp`: an instant as text, relative ("3 hours ago") or
//! absolute, with a hover card that reads it in full and copies it.

use std::{
    sync::Arc,
    time::{Duration, SystemTime},
};

use gpui::{
    App, ClipboardItem, ElementId, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Task, Window,
    div, prelude::FluentBuilder as _, px,
};
use jiff::tz::TimeZone;

use super::{
    ButtonVariant, ElementSize, HoverCard, HoverCardFocusTrigger, IconButton, Link,
    PopoverPlacement, Text, TextColor, TextRole, TextSize, TextWeight, astryx_values,
    focus::ControlFocus,
    icon::{Glyph, current_color_icon},
};
use crate::{
    datetime::{self, InstantFormat},
    i18n::{self, translate},
    theme::ActiveTheme as _,
};

/// Astryx's `DEFAULT_AUTO_THRESHOLD`: seven days.
const DEFAULT_AUTO_THRESHOLD: Duration = Duration::from_secs(7 * 86_400);
/// Astryx's `COPY_FEEDBACK_MS`: how long a copy button shows its check.
const COPY_FEEDBACK: Duration = Duration::from_millis(1500);
/// The spelling of the viewer's own zone (Astryx's `LOCAL_ZONE_ALIAS`).
const LOCAL_ZONE: &str = "local";

/// How a [`Timestamp`] writes its instant, as Astryx's `format`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TimestampFormat {
    /// "2 hours ago", "yesterday", "now".
    Relative,
    /// "2h ago": the locale's narrow relative phrase.
    RelativeShort,
    /// Relative within the [auto threshold](Timestamp::auto_threshold),
    /// else [`DateTime`](Self::DateTime).
    #[default]
    Auto,
    /// "Mar 21, 2025".
    Date,
    /// "March 21, 2025".
    DateLong,
    /// "Fri, Mar 21, 2025".
    DateWeekday,
    /// "Mar 21, 2025, 2:51 PM".
    DateTime,
    /// "2:51 PM".
    Time,
    /// "2025-03-21".
    SystemDate,
    /// "2025-03-21 14:51:53".
    SystemDateTime,
    /// "14:51:53".
    SystemTime,
    /// "1742565113": whole seconds since the epoch, in any zone.
    UnixSeconds,
}

astryx_values!(TimestampFormat {
    Relative => "relative",
    RelativeShort => "relative_short",
    Auto => "auto",
    Date => "date",
    DateLong => "date_long",
    DateWeekday => "date_weekday",
    DateTime => "date_time",
    Time => "time",
    SystemDate => "system_date",
    SystemDateTime => "system_date_time",
    SystemTime => "system_time",
    UnixSeconds => "unix_seconds",
});

impl TimestampFormat {
    fn is_relative(self) -> bool {
        matches!(self, Self::Relative | Self::RelativeShort)
    }

    /// The fixed-instant format this is, when it is one.
    fn instant(self) -> Option<InstantFormat> {
        Some(match self {
            Self::Relative | Self::RelativeShort | Self::Auto => return None,
            Self::Date => InstantFormat::Date,
            Self::DateLong => InstantFormat::DateLong,
            Self::DateWeekday => InstantFormat::DateWeekday,
            Self::DateTime => InstantFormat::DateTime,
            Self::Time => InstantFormat::Time,
            Self::SystemDate => InstantFormat::SystemDate,
            Self::SystemDateTime => InstantFormat::SystemDateTime,
            Self::SystemTime => InstantFormat::SystemTime,
            Self::UnixSeconds => InstantFormat::UnixSeconds,
        })
    }
}

/// How a hover-card line writes the instant (Astryx's
/// `TimestampTooltipFormat`): [`Full`](Self::Full) or one of the
/// [`TimestampFormat`]s that name a fixed instant.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TimestampTooltipFormat {
    /// "March 21, 2025 at 2:51:53 PM UTC", always with the zone.
    #[default]
    Full,
    Date,
    DateLong,
    DateWeekday,
    DateTime,
    Time,
    SystemDate,
    SystemDateTime,
    SystemTime,
    UnixSeconds,
}

astryx_values!(TimestampTooltipFormat {
    Full => "full",
    Date => "date",
    DateLong => "date_long",
    DateWeekday => "date_weekday",
    DateTime => "date_time",
    Time => "time",
    SystemDate => "system_date",
    SystemDateTime => "system_date_time",
    SystemTime => "system_time",
    UnixSeconds => "unix_seconds",
});

impl TimestampTooltipFormat {
    fn instant(self) -> InstantFormat {
        match self {
            Self::Full => InstantFormat::Full,
            Self::Date => InstantFormat::Date,
            Self::DateLong => InstantFormat::DateLong,
            Self::DateWeekday => InstantFormat::DateWeekday,
            Self::DateTime => InstantFormat::DateTime,
            Self::Time => InstantFormat::Time,
            Self::SystemDate => InstantFormat::SystemDate,
            Self::SystemDateTime => InstantFormat::SystemDateTime,
            Self::SystemTime => InstantFormat::SystemTime,
            Self::UnixSeconds => InstantFormat::UnixSeconds,
        }
    }
}

/// One line of a [`Timestamp`]'s hover card (Astryx's
/// `TimestampTooltipEntry`): the instant in a zone and a format, with an
/// optional label and copy button.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TimestampTooltipEntry {
    time_zone: Option<SharedString>,
    format: TimestampTooltipFormat,
    label: Option<SharedString>,
    copyable: bool,
}

impl TimestampTooltipEntry {
    /// A line with the full instant in the timestamp's zone.
    pub fn new() -> Self {
        Self::default()
    }

    /// The IANA zone the line reads in, such as `"UTC"`; `"local"` is the
    /// viewer's. Without one the line follows the timestamp's
    /// [`time_zone`](Timestamp::time_zone), else the viewer's. An unknown
    /// zone reads as the viewer's.
    #[must_use]
    pub fn time_zone(mut self, zone: impl Into<SharedString>) -> Self {
        self.time_zone = Some(zone.into());
        self
    }

    #[must_use]
    pub fn format(mut self, format: TimestampTooltipFormat) -> Self {
        self.format = format;
        self
    }

    /// Text beside the time, such as "UTC", already translated.
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Whether the line has a copy button (off by default).
    #[must_use]
    pub fn copyable(mut self, copyable: bool) -> Self {
        self.copyable = copyable;
        self
    }
}

/// An instant as text, as Astryx's `Timestamp`: supporting text in the
/// secondary color, relative ("2 hours ago") for a recent instant and the
/// date and time for an older one by default.
///
/// A relative timestamp names itself for assistive technology with the
/// phrase and the full date, and shows a hover card with the full date and
/// time in the viewer's zone, with a copy button; its text is that of when
/// it first showed unless it is [`live`](Self::live).
/// [`tooltip_entries`](Self::tooltip_entries) set the card's lines, and give
/// absolute formats a card too. With an [`href`](Self::href) it is a link.
///
/// ```no_run
/// # use std::time::{Duration, SystemTime};
/// # use gpui_astryx::{Timestamp, TimestampFormat};
/// Timestamp::new("saved", SystemTime::now() - Duration::from_secs(7200)).live(true);
/// Timestamp::new("created", SystemTime::UNIX_EPOCH).format(TimestampFormat::Date);
/// ```
#[derive(IntoElement)]
pub struct Timestamp {
    id: ElementId,
    value: SystemTime,
    format: TimestampFormat,
    time_zone: Option<SharedString>,
    auto_threshold: Duration,
    has_tooltip: bool,
    tooltip_entries: Vec<TimestampTooltipEntry>,
    timezone_shown: bool,
    live: bool,
    role: TextRole,
    size: Option<TextSize>,
    color: TextColor,
    weight: Option<TextWeight>,
    href: Option<SharedString>,
}

impl Timestamp {
    pub fn new(id: impl Into<ElementId>, value: SystemTime) -> Self {
        Self {
            id: id.into(),
            value,
            format: TimestampFormat::Auto,
            time_zone: None,
            auto_threshold: DEFAULT_AUTO_THRESHOLD,
            has_tooltip: true,
            tooltip_entries: Vec::new(),
            timezone_shown: false,
            live: false,
            role: TextRole::Supporting,
            size: None,
            color: TextColor::Secondary,
            weight: None,
            href: None,
        }
    }

    #[must_use]
    pub fn format(mut self, format: TimestampFormat) -> Self {
        self.format = format;
        self
    }

    /// The IANA zone absolute formats read in, such as `"UTC"`; the viewer's
    /// by default, or with `"local"`. An unknown zone reads as the viewer's.
    #[must_use]
    pub fn time_zone(mut self, zone: impl Into<SharedString>) -> Self {
        self.time_zone = Some(zone.into());
        self
    }

    /// How far from now [`TimestampFormat::Auto`] stays relative: seven
    /// days by default.
    #[must_use]
    pub fn auto_threshold(mut self, threshold: Duration) -> Self {
        self.auto_threshold = threshold;
        self
    }

    /// Whether hover and focus show the card (on by default).
    #[must_use]
    pub fn has_tooltip(mut self, has_tooltip: bool) -> Self {
        self.has_tooltip = has_tooltip;
        self
    }

    /// The card's lines, in order; none keeps the single default line.
    #[must_use]
    pub fn tooltip_entries(
        mut self,
        entries: impl IntoIterator<Item = TimestampTooltipEntry>,
    ) -> Self {
        self.tooltip_entries = entries.into_iter().collect();
        self
    }

    /// Appends the zone's short name to the date-time and time formats.
    #[must_use]
    pub fn timezone_shown(mut self, shown: bool) -> Self {
        self.timezone_shown = shown;
        self
    }

    /// Keeps a relative phrase current: each second under a minute, each
    /// 30 seconds under an hour, each minute under a day, then every five.
    #[must_use]
    pub fn live(mut self, live: bool) -> Self {
        self.live = live;
        self
    }

    /// The text role (Astryx's `type`); supporting by default.
    #[must_use]
    pub fn role(mut self, role: TextRole) -> Self {
        self.role = role;
        self
    }

    /// A font size over the role's.
    #[must_use]
    pub fn size(mut self, size: TextSize) -> Self {
        self.size = Some(size);
        self
    }

    /// The color role; secondary by default.
    #[must_use]
    pub fn color(mut self, color: TextColor) -> Self {
        self.color = color;
        self
    }

    /// Override the role's weight.
    #[must_use]
    pub fn weight(mut self, weight: TextWeight) -> Self {
        self.weight = Some(weight);
        self
    }

    /// Makes the timestamp a link to `href`, such as the comment the time
    /// belongs to. The link takes the tab stop and opens the card.
    #[must_use]
    pub fn href(mut self, href: impl Into<SharedString>) -> Self {
        self.href = Some(href.into());
        self
    }
}

/// The zone `id` names: `None` for the viewer's, which an unknown zone
/// falls back to (Astryx's `resolveTimezoneID`).
fn resolve_zone(id: Option<&str>) -> Option<(SharedString, TimeZone)> {
    let id = id.filter(|id| !id.eq_ignore_ascii_case(LOCAL_ZONE))?;
    TimeZone::get(id)
        .ok()
        .map(|zone| (SharedString::from(id.to_owned()), zone))
}

/// Astryx's `getLiveInterval`: how often a live phrase `diff` seconds from
/// now refreshes.
fn live_interval(diff: i64) -> Duration {
    let diff = diff.unsigned_abs();
    Duration::from_secs(match diff {
        0..60 => 1,
        60..3600 => 30,
        3600..86_400 => 60,
        _ => 300,
    })
}

/// A rendered card line (Astryx's `TimestampTooltipLine`).
#[derive(Clone, Debug, PartialEq, Eq)]
struct Line {
    label: Option<SharedString>,
    /// The long name of the line's zone; it names a line without a label.
    zone_name: SharedString,
    value: SharedString,
    copyable: bool,
}

/// The card's lines, as Astryx's `formatTooltipLines`, or its single
/// default line without entries: the full instant in the viewer's zone,
/// copyable.
fn tooltip_lines(
    instant: jiff::Timestamp,
    entries: &[TimestampTooltipEntry],
    locale: &str,
    default_zone: Option<&(SharedString, TimeZone)>,
    viewer: &TimeZone,
) -> Vec<Line> {
    if entries.is_empty() {
        return vec![Line {
            label: None,
            zone_name: datetime::zone_name(instant, locale, viewer).into(),
            value: datetime::format_instant(
                instant,
                InstantFormat::Full,
                locale,
                viewer,
                true,
                false,
            )
            .into(),
            copyable: true,
        }];
    }
    let resolved: Vec<Option<(SharedString, TimeZone)>> = entries
        .iter()
        .map(|entry| match &entry.time_zone {
            None => default_zone.cloned(),
            Some(id) => resolve_zone(Some(id)),
        })
        .collect();
    // Keyed on the zone asked for, not its offset, so the card keeps its
    // shape wherever the viewer is.
    let key = |zone: Option<&(SharedString, TimeZone)>| {
        zone.map_or_else(|| LOCAL_ZONE.to_owned(), |(id, _)| id.to_lowercase())
    };
    let mut keys: Vec<String> = resolved.iter().map(|zone| key(zone.as_ref())).collect();
    keys.extend(default_zone.map(|zone| key(Some(zone))));
    keys.sort_unstable();
    keys.dedup();
    let multiple_zones = keys.len() > 1;
    entries
        .iter()
        .zip(&resolved)
        .map(|(entry, zone)| {
            let named = zone.is_some();
            let zone = zone.as_ref().map_or(viewer, |(_, zone)| zone);
            // Astryx's `shouldShowZoneName`.
            let zone_shown = match entry.format {
                TimestampTooltipFormat::Full => true,
                TimestampTooltipFormat::DateTime | TimestampTooltipFormat::Time => {
                    multiple_zones || named
                }
                _ => false,
            };
            Line {
                label: entry.label.clone().filter(|label| !label.is_empty()),
                zone_name: datetime::zone_name(instant, locale, zone).into(),
                value: datetime::format_instant(
                    instant,
                    entry.format.instant(),
                    locale,
                    zone,
                    zone_shown,
                    false,
                )
                .into(),
                copyable: entry.copyable,
            }
        })
        .collect()
}

/// The current time ([`crate::clock::now`]), within jiff's range.
fn current(cx: &App) -> jiff::Timestamp {
    jiff::Timestamp::try_from(crate::clock::now(cx)).unwrap_or_else(|_| jiff::Timestamp::now())
}

/// The time a relative timestamp reads from, kept from when it first showed,
/// and a live one's refresh, keyed by the phrase's distance in seconds.
#[derive(Default)]
struct Clock {
    now: Option<jiff::Timestamp>,
    tick: Option<(i64, Task<()>)>,
}

impl RenderOnce for Timestamp {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let text = Text::new("")
            .role(self.role)
            .color(self.color)
            .when_some(self.size, Text::size)
            .when_some(self.weight, Text::weight);
        let styled = text.styled_box(cx);
        // An instant past jiff's range is Astryx's invalid date: nothing.
        let Ok(instant) = jiff::Timestamp::try_from(self.value) else {
            return styled;
        };
        let locale = i18n::locale(cx).to_owned();
        let clock = window.use_keyed_state(
            ElementId::NamedChild(Arc::new(self.id.clone()), "clock".into()),
            cx,
            |_, _| Clock::default(),
        );
        let now = (self.format.instant().is_none()).then(|| {
            clock.update(cx, |clock, cx| {
                *clock.now.get_or_insert_with(|| current(cx))
            })
        });
        let diff = now.map_or(0, |now| datetime::seconds_since(instant, now));
        let format = match self.format {
            #[allow(clippy::cast_precision_loss)]
            TimestampFormat::Auto
                if diff.unsigned_abs() as f64 > self.auto_threshold.as_secs_f64() =>
            {
                TimestampFormat::DateTime
            }
            TimestampFormat::Auto => TimestampFormat::Relative,
            format => format,
        };
        let viewer = TimeZone::system();
        let zone = resolve_zone(self.time_zone.as_deref());
        let shown: SharedString = match (format.instant(), now) {
            (Some(instant_format), _) => datetime::format_instant(
                instant,
                instant_format,
                &locale,
                zone.as_ref().map_or(&viewer, |(_, zone)| zone),
                self.timezone_shown,
                false,
            ),
            (None, now) => datetime::format_relative(
                instant,
                now.unwrap_or(instant),
                &locale,
                format == TimestampFormat::RelativeShort,
            ),
        }
        .into();
        // The phrase, then the full date with its zone spelled out (WCAG
        // 3.1.4), so a control named by it keeps its visible words (2.5.3).
        let name = format.is_relative().then(|| {
            let date = datetime::format_instant(
                instant,
                InstantFormat::Full,
                &locale,
                &viewer,
                true,
                true,
            );
            translate(
                cx,
                "@astryx.timestamp.relativeLabel",
                &[("relative", shown.clone().into()), ("date", date.into())],
            )
        });

        let live = self.live && format.is_relative();
        let respawn = live
            && clock
                .read(cx)
                .tick
                .as_ref()
                .is_none_or(|(key, _)| *key != diff);
        if respawn {
            let interval = live_interval(diff);
            clock.update(cx, |clock, cx| {
                let task = cx.spawn(async move |clock, cx| {
                    loop {
                        cx.background_executor().timer(interval).await;
                        let refreshed = clock.update(cx, |clock, cx| {
                            clock.now = Some(current(cx));
                            cx.notify();
                        });
                        if refreshed.is_err() {
                            break;
                        }
                    }
                });
                clock.tick = Some((diff, task));
            });
        } else if !live && clock.read(cx).tick.is_some() {
            clock.update(cx, |clock, _| clock.tick = None);
        }

        let card = (self.has_tooltip && (format.is_relative() || !self.tooltip_entries.is_empty()))
            .then(|| TimestampCard {
                id: self.id.clone(),
                instant,
                entries: self.tooltip_entries,
                zone: zone.clone(),
            });
        let trigger = match self.href {
            Some(href) => Link::new(
                ElementId::NamedChild(Arc::new(self.id.clone()), "link".into()),
                shown,
            )
            .href(href)
            // The anchor takes the timestamp's text style and inherits its
            // color, without Link's tint.
            .role(self.role)
            .when_some(self.size, Link::size)
            .when_some(self.weight, Link::weight)
            .color(TextColor::Inherit)
            .inline(true)
            .when_some(name, Link::label)
            .into_any_element(),
            None => {
                let id = ElementId::NamedChild(Arc::new(self.id.clone()), "time".into());
                // A bare time takes the tab stop only while a card is
                // attached, so the keyboard can open it.
                let focus = card
                    .is_some()
                    .then(|| ControlFocus::new(&id, false, window, cx));
                let t = cx.tokens();
                div()
                    .id(id)
                    .relative()
                    .role(Role::Time)
                    .when_some(name, |this, name| this.aria_label(name))
                    .when_some(focus.as_ref(), |this, focus| {
                        this.track_focus(&focus.handle.clone().tab_index(0).tab_stop(true))
                    })
                    .child(shown)
                    .children(
                        focus.and_then(|focus| focus.ring(t, t.focus.outline_color, 0.0, 0.0)),
                    )
                    .into_any_element()
            }
        };
        styled.child(match card {
            Some(card) => HoverCard::new(
                ElementId::NamedChild(Arc::new(self.id), "card".into()),
                trigger,
            )
            .placement(PopoverPlacement::Above)
            .focus_trigger(HoverCardFocusTrigger::Always)
            .inline_trigger(true)
            .content(card)
            .into_any_element(),
            None => trigger,
        })
    }
}

/// The hover card's lines, formatted only while it shows (Astryx's
/// `TimestampHoverCard`): a grid with a label column when some line is
/// labelled and an action column of copy buttons when some line is
/// copyable.
#[derive(IntoElement)]
struct TimestampCard {
    id: ElementId,
    instant: jiff::Timestamp,
    entries: Vec<TimestampTooltipEntry>,
    zone: Option<(SharedString, TimeZone)>,
}

impl RenderOnce for TimestampCard {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let lines = tooltip_lines(
            self.instant,
            &self.entries,
            i18n::locale(cx),
            self.zone.as_ref(),
            &TimeZone::system(),
        );
        let label_column = lines.iter().any(|line| line.label.is_some());
        let action_column = lines.iter().any(|line| line.copyable);
        let t = cx.tokens();
        let child = |name: String| ElementId::NamedChild(Arc::new(self.id.clone()), name.into());
        let details = translate(cx, "@astryx.timestamp.detailsLabel", &[]);
        let mut grid = div()
            .id(child("lines".into()))
            .role(Role::Group)
            .aria_label(details)
            .grid()
            .grid_cols_max_content(1 + u16::from(label_column) + u16::from(action_column))
            .gap_x(px(t.space.s4))
            .gap_y(px(t.space.s2))
            .items_center();
        for (index, line) in lines.into_iter().enumerate() {
            // A line without a label is named by its zone, out of sight.
            let term = div()
                .id(child(format!("term-{index}")))
                .role(Role::Term)
                .when(line.label.is_none(), |this| {
                    this.aria_label(line.zone_name.clone())
                });
            grid = grid
                .map(|grid| {
                    if label_column {
                        grid.child(
                            term.child(
                                Text::new(line.label.clone().unwrap_or_default())
                                    .role(TextRole::Supporting)
                                    .color(TextColor::Secondary)
                                    .whitespace_nowrap(),
                            ),
                        )
                    } else {
                        grid.child(term.absolute().size_0())
                    }
                })
                .child(
                    div()
                        .id(child(format!("value-{index}")))
                        .role(Role::Definition)
                        .child(
                            Text::new(line.value.clone())
                                .role(TextRole::Body)
                                .color(TextColor::Primary)
                                .whitespace_nowrap(),
                        ),
                )
                .when(action_column, |grid| {
                    grid.child(div().flex().justify_end().items_center().when(
                        line.copyable,
                        |this| {
                            this.child(CopyButton {
                                id: child(format!("copy-{index}")),
                                value: line.value,
                            })
                        },
                    ))
                });
        }
        grid
    }
}

/// Whether a copy button shows its check, and the wait to put it back.
#[derive(Default)]
struct Copied {
    copied: bool,
    reset: Option<Task<()>>,
}

/// A card line's copy button (Astryx's `CopyButton`): a small ghost icon
/// button that writes the line to the clipboard, shows a check for
/// [`COPY_FEEDBACK`] and announces the copy.
#[derive(IntoElement)]
struct CopyButton {
    id: ElementId,
    value: SharedString,
}

impl RenderOnce for CopyButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(
            ElementId::NamedChild(Arc::new(self.id.clone()), "copied".into()),
            cx,
            |_, _| Copied::default(),
        );
        let copied = state.read(cx).copied;
        let copied_label = translate(cx, "@astryx.timestamp.copied", &[]);
        let (label, tooltip) = if copied {
            (copied_label.clone(), copied_label.clone())
        } else {
            (
                translate(
                    cx,
                    "@astryx.timestamp.copyValue",
                    &[("value", self.value.clone().into())],
                ),
                translate(cx, "@astryx.timestamp.copy", &[]),
            )
        };
        let glyph = if copied { Glyph::Check } else { Glyph::Copy };
        // A small button's icon is "sm", 1rem (`iconSizeByButtonSize`).
        let rem = f32::from(window.rem_size());
        let icon = current_color_icon(glyph.of(&cx.theme().astryx().icons), rem, 0.0);
        let value = self.value;
        div()
            .relative()
            .child(
                IconButton::new(self.id.clone(), label, icon)
                    .variant(ButtonVariant::Ghost)
                    .size(ElementSize::Sm)
                    .tooltip(tooltip)
                    .on_click(move |_, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(value.to_string()));
                        state.update(cx, |state, cx| {
                            state.copied = true;
                            state.reset = Some(cx.spawn(async move |state, cx| {
                                cx.background_executor().timer(COPY_FEEDBACK).await;
                                let _ = state.update(cx, |state, cx| {
                                    state.copied = false;
                                    cx.notify();
                                });
                            }));
                            cx.notify();
                        });
                    }),
            )
            // A swapped name alone is not reliably announced.
            .when(copied, |this| {
                this.child(
                    div()
                        .id(ElementId::NamedChild(Arc::new(self.id), "announce".into()))
                        .role(Role::Status)
                        .aria_label(copied_label)
                        .absolute()
                        .size_0(),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamp_builder() {
        let entry = TimestampTooltipEntry::new()
            .time_zone("UTC")
            .format(TimestampTooltipFormat::SystemDateTime)
            .label("ISO")
            .copyable(true);
        let timestamp = Timestamp::new("t", SystemTime::UNIX_EPOCH)
            .format(TimestampFormat::DateTime)
            .time_zone("America/New_York")
            .auto_threshold(Duration::from_secs(60))
            .has_tooltip(false)
            .tooltip_entries([entry.clone()])
            .timezone_shown(true)
            .live(true)
            .role(TextRole::Body)
            .size(TextSize::Lg)
            .color(TextColor::Primary)
            .weight(TextWeight::Bold)
            .href("https://example.com");
        assert_eq!(timestamp.format, TimestampFormat::DateTime);
        assert_eq!(timestamp.time_zone.as_deref(), Some("America/New_York"));
        assert_eq!(timestamp.auto_threshold, Duration::from_secs(60));
        assert!(!timestamp.has_tooltip && timestamp.timezone_shown && timestamp.live);
        assert_eq!(timestamp.tooltip_entries, [entry]);
        assert_eq!(timestamp.role, TextRole::Body);
        assert_eq!(timestamp.size, Some(TextSize::Lg));
        assert_eq!(timestamp.color, TextColor::Primary);
        assert_eq!(timestamp.weight, Some(TextWeight::Bold));
        assert_eq!(timestamp.href.as_deref(), Some("https://example.com"));
        let plain = Timestamp::new("p", SystemTime::UNIX_EPOCH);
        assert_eq!(plain.format, TimestampFormat::Auto);
        assert_eq!(plain.auto_threshold, DEFAULT_AUTO_THRESHOLD);
        assert!(plain.has_tooltip && !plain.live);
        assert_eq!(
            (plain.role, plain.color),
            (TextRole::Supporting, TextColor::Secondary)
        );
    }

    #[test]
    fn live_intervals_follow_astryx() {
        let s = Duration::from_secs;
        assert_eq!(live_interval(59), s(1));
        assert_eq!(live_interval(-60), s(30));
        assert_eq!(live_interval(3599), s(30));
        assert_eq!(live_interval(3600), s(60));
        assert_eq!(live_interval(86_400), s(300));
    }

    #[test]
    fn zones_resolve_as_astryx() {
        assert!(resolve_zone(None).is_none());
        assert!(resolve_zone(Some("Local")).is_none());
        assert!(resolve_zone(Some("Not/AZone")).is_none());
        assert_eq!(
            resolve_zone(Some("UTC")).map(|(id, _)| id).as_deref(),
            Some("UTC")
        );
    }

    #[test]
    fn tooltip_lines_mark_zones_as_astryx() {
        // 2025-03-21T13:51:53Z.
        let instant = jiff::Timestamp::from_second(1_742_565_113).unwrap();
        let viewer = TimeZone::get("America/Los_Angeles").unwrap();
        let default = tooltip_lines(instant, &[], "en", None, &viewer);
        assert_eq!(
            default,
            [Line {
                label: None,
                zone_name: "Pacific Daylight Time".into(),
                value: "March 21, 2025 at 6:51:53 AM PDT".into(),
                copyable: true,
            }]
        );
        let entries = [
            TimestampTooltipEntry::new()
                .format(TimestampTooltipFormat::DateTime)
                .label("Your time"),
            TimestampTooltipEntry::new()
                .time_zone("UTC")
                .format(TimestampTooltipFormat::DateTime)
                .label("UTC"),
            TimestampTooltipEntry::new()
                .time_zone("UTC")
                .format(TimestampTooltipFormat::SystemDateTime)
                .copyable(true),
        ];
        let lines = tooltip_lines(instant, &entries, "en", None, &viewer);
        let values: Vec<_> = lines.iter().map(|line| line.value.as_ref()).collect();
        assert_eq!(
            values,
            [
                "Mar 21, 2025, 6:51 AM PDT",
                "Mar 21, 2025, 1:51 PM UTC",
                "2025-03-21 13:51:53"
            ]
        );
        assert_eq!(lines[2].zone_name, "Coordinated Universal Time");
        assert!(lines[2].copyable && !lines[0].copyable);
        // One zone, the viewer's: unmarked.
        let lone = [TimestampTooltipEntry::new().format(TimestampTooltipFormat::Time)];
        assert_eq!(
            tooltip_lines(instant, &lone, "en", None, &viewer)[0].value,
            "6:51 AM"
        );
        // A pinned default zone marks the line that follows it.
        let utc = resolve_zone(Some("UTC"));
        assert_eq!(
            tooltip_lines(instant, &lone, "en", utc.as_ref(), &viewer)[0].value,
            "1:51 PM UTC"
        );
    }
}
