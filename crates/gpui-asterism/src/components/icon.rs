//! Icons drawn as GPUI paths from SVG path data. Each theme brings its own
//! icon set (Astryx's `getIcon`): core's solid icons, or Lucide's stroked
//! ones in the published themes. The shapes are exported with the tokens.

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use asterism_tokens::{Icon, IconPaint, Icons, StrokeCap, StrokeJoin};

use super::{AstryxValue as _, astryx_values};
use crate::theme::ActiveTheme as _;
use gpui::{
    AnyElement, App, Bounds, ElementId, FillOptions, FillRule, Hsla, IntoElement, LineCap,
    LineJoin, PathBuilder, PathStyle, Pixels, Point, StrokeOptions, Styled as _, Window,
    base::motion::{self, Transition},
    canvas, point, px,
};

/// An icon every theme draws, by its meaning (Astryx's `IconName`), for
/// [`Icon`](super::Icon).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Glyph {
    Success,
    Error,
    Warning,
    Info,
    Close,
    ChevronDown,
    ChevronLeft,
    ChevronRight,
    ChevronsLeft,
    ChevronsRight,
    StepperDown,
    Check,
    Search,
    ArrowUp,
    ArrowDown,
    ArrowsUpDown,
    Funnel,
    ExternalLink,
    MoreHorizontal,
    Menu,
    Drag,
    Copy,
    Calendar,
    Clock,
    CheckDouble,
    Wrench,
    Stop,
    Upload,
}

astryx_values!(Glyph {
    Success => "success",
    Error => "error",
    Warning => "warning",
    Info => "info",
    Close => "close",
    ChevronDown => "chevronDown",
    ChevronLeft => "chevronLeft",
    ChevronRight => "chevronRight",
    ChevronsLeft => "chevronsLeft",
    ChevronsRight => "chevronsRight",
    StepperDown => "numberInput:stepperDown",
    Check => "check",
    Search => "search",
    ArrowUp => "arrowUp",
    ArrowDown => "arrowDown",
    ArrowsUpDown => "arrowsUpDown",
    Funnel => "funnel",
    ExternalLink => "externalLink",
    MoreHorizontal => "moreHorizontal",
    Menu => "menu",
    Drag => "drag",
    Copy => "copy",
    Calendar => "calendar",
    Clock => "clock",
    CheckDouble => "checkDouble",
    Wrench => "wrench",
    Stop => "stop",
    Upload => "upload",
});

impl Glyph {
    /// Looks up a semantic Astryx icon name in the exported set.
    pub(crate) fn by_name(name: &str) -> Option<Self> {
        Self::from_astryx_name(name)
    }

    /// The chevron to draw for this one, which points along the reading
    /// direction: right to left it turns (Astryx's `rtlStyles.mirror`).
    pub(crate) fn directional(self) -> Self {
        if !crate::mirror::is_rtl() {
            return self;
        }
        match self {
            Self::ChevronLeft => Self::ChevronRight,
            Self::ChevronRight => Self::ChevronLeft,
            Self::ChevronsLeft => Self::ChevronsRight,
            Self::ChevronsRight => Self::ChevronsLeft,
            other => other,
        }
    }

    /// The shapes `icons` draws for this glyph.
    pub(crate) fn of(self, icons: &'static Icons) -> &'static Icon {
        match self {
            Self::Success => &icons.success,
            Self::Error => &icons.error,
            Self::Warning => &icons.warning,
            Self::Info => &icons.info,
            Self::Close => &icons.close,
            Self::ChevronDown => &icons.chevron_down,
            Self::ChevronLeft => &icons.chevron_left,
            Self::ChevronRight => &icons.chevron_right,
            Self::ChevronsLeft => &icons.chevrons_left,
            Self::ChevronsRight => &icons.chevrons_right,
            Self::StepperDown => &icons.stepper_down,
            Self::Check => &icons.check,
            Self::Search => &icons.search,
            Self::ArrowUp => &icons.arrow_up,
            Self::ArrowDown => &icons.arrow_down,
            Self::ArrowsUpDown => &icons.arrows_up_down,
            Self::Funnel => &icons.funnel,
            Self::ExternalLink => &icons.external_link,
            Self::MoreHorizontal => &icons.more_horizontal,
            Self::Menu => &icons.menu,
            Self::Drag => &icons.drag,
            Self::Copy => &icons.copy,
            Self::Calendar => &icons.calendar,
            Self::Clock => &icons.clock,
            Self::CheckDouble => &icons.check_double,
            Self::Wrench => &icons.wrench,
            Self::Stop => &icons.stop,
            Self::Upload => &icons.upload,
        }
    }
}

/// `icon` painted with `color` in a `size` pixel square, as an SVG at
/// `width`/`height` `size` scales its view box.
pub(crate) fn icon(icon: &'static Icon, size: f32, color: Hsla) -> impl IntoElement {
    painted(icon, size, Some(color), 0.0)
}

/// An icon a component draws in a slot: an element, or a named glyph drawn
/// in the slot's text color (Astryx's `renderIconSlot` with an icon name).
pub(crate) enum IconSlot {
    Element(AnyElement),
    Glyph(Glyph),
}

impl IconSlot {
    pub(crate) fn element(icon: impl IntoElement) -> Self {
        Self::Element(icon.into_any_element())
    }

    pub(crate) fn named(name: &str) -> Option<Self> {
        Glyph::by_name(name).map(Self::Glyph)
    }

    /// The element to draw, a glyph at the window's 1rem.
    pub(crate) fn resolve(self, window: &Window, cx: &App) -> AnyElement {
        match self {
            Self::Element(icon) => icon,
            Self::Glyph(glyph) => current_color_icon(
                glyph.of(cx.theme().astryx().icons),
                f32::from(window.rem_size()),
                0.0,
            )
            .into_any_element(),
        }
    }
}

/// [`icon`] in the inherited text color, as Astryx's `color="inherit"`
/// paints `currentColor`, turned clockwise about its center by `degrees`,
/// as CSS `rotate()` turns it.
pub(crate) fn current_color_icon(icon: &'static Icon, size: f32, degrees: f32) -> impl IntoElement {
    painted(icon, size, None, degrees)
}

/// The angle of a chevron on its way to `degrees`, on the timing Astryx's
/// chevrons turn with (`--duration-fast` and `--ease-standard`). Under
/// reduced motion it is there at once.
pub(crate) fn turned(
    id: impl Into<ElementId>,
    degrees: f32,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    let motion = cx.tokens().motion;
    motion::transition(
        id.into(),
        degrees,
        Transition::new(motion.duration.fast).ease(move |p| motion.ease.standard.ease(p)),
        window,
        cx,
    )
}

/// The chevron of what opens under its heading: it points along the reading
/// direction while closed, at 0 `degrees`, and down once open, at 90
/// (`scaleX(-1) rotate()` right to left).
pub(crate) fn disclosure_chevron(
    icons: &'static Icons,
    size: f32,
    degrees: f32,
) -> impl IntoElement {
    let degrees = if crate::mirror::is_rtl() {
        -degrees
    } else {
        degrees
    };
    let chevron = Glyph::ChevronRight.directional();
    current_color_icon(chevron.of(icons), size, degrees)
}

fn painted(icon: &'static Icon, size: f32, color: Option<Hsla>, degrees: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let color = color.unwrap_or_else(|| window.text_style().color);
            paint(icon, bounds, size, color, degrees, window);
        },
    )
    .flex_none()
    .size(px(size))
}

fn paint(
    icon: &Icon,
    bounds: Bounds<Pixels>,
    size: f32,
    color: Hsla,
    degrees: f32,
    window: &mut Window,
) {
    let scale = size / icon.view_box;
    // `PathStyle` is not `Clone`; each path builds its own.
    let style = || match icon.paint {
        IconPaint::Fill { even_odd } => PathStyle::Fill(FillOptions {
            fill_rule: if even_odd {
                FillRule::EvenOdd
            } else {
                FillRule::NonZero
            },
        }),
        IconPaint::Stroke { width, cap, join } => PathStyle::Stroke(StrokeOptions {
            line_width: width * scale,
            line_cap: match cap {
                StrokeCap::Butt => LineCap::Butt,
                StrokeCap::Round => LineCap::Round,
                StrokeCap::Square => LineCap::Square,
            },
            line_join: match join {
                StrokeJoin::Miter => LineJoin::Miter,
                StrokeJoin::Round => LineJoin::Round,
                StrokeJoin::Bevel => LineJoin::Bevel,
            },
            // SVG's default `stroke-miterlimit`.
            miter_limit: 4.0,
        }),
    };
    let origin = bounds.origin;
    // A turn keeps an arc's sweep direction: its points move, and its
    // ellipse turns with them.
    let at = |p: [f32; 2]| {
        let [x, y] = turn(p, icon.view_box / 2.0, degrees);
        point(origin.x + px(x * scale), origin.y + px(y * scale))
    };
    let trace = |path: &mut PathBuilder, data: &'static str| {
        for &command in parsed(data).iter() {
            match command {
                Command::Move(p) => path.move_to(at(p)),
                Command::Line(p) => path.line_to(at(p)),
                Command::Cubic(a, b, p) => path.cubic_bezier_to(at(p), at(a), at(b)),
                Command::Arc {
                    radii,
                    rotation,
                    large_arc,
                    sweep,
                    to,
                } => path.arc_to(
                    Point::new(px(radii[0] * scale), px(radii[1] * scale)),
                    px(rotation + degrees),
                    large_arc,
                    sweep,
                    at(to),
                ),
                Command::Close => path.close(),
            }
        }
    };
    let builder = || PathBuilder::fill().with_style(style());
    if matches!(icon.paint, IconPaint::Stroke { .. }) || disjoint(icon.paths) {
        // One stroked path, so strokes that cross cover a pixel once, as
        // with an opaque SVG stroke; fills that cannot overlap join it too,
        // so the icon paints as one shape as its SVG does.
        let mut path = builder();
        for data in icon.paths {
            trace(&mut path, data);
        }
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    } else {
        // Each SVG path fills with its own fill rule.
        for data in icon.paths {
            let mut path = builder();
            trace(&mut path, data);
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        }
    }
}

/// The parsed commands of an icon's path data, parsed once per thread:
/// icons repaint every frame, and their data never changes.
fn parsed(data: &'static str) -> Rc<[Command]> {
    thread_local! {
        static PARSED: RefCell<HashMap<(usize, usize), Rc<[Command]>>> = RefCell::default();
    }
    PARSED.with(|cache| {
        cache
            .borrow_mut()
            .entry((data.as_ptr() as usize, data.len()))
            .or_insert_with(|| parse(data).into())
            .clone()
    })
}

/// A bounding box of a path's commands in view-box units (`[left, top,
/// right, bottom]`), loose but never short: a curve's control points, a
/// circular arc's whole circle. `None` for an elliptical arc.
fn extent(commands: &[Command]) -> Option<[f32; 4]> {
    let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    let mut add = |[x, y]: [f32; 2]| {
        b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
    };
    let (mut current, mut start) = ([0.0f32; 2], [0.0f32; 2]);
    for &command in commands {
        match command {
            Command::Move(p) => {
                add(p);
                (current, start) = (p, p);
            }
            Command::Line(p) => {
                add(p);
                current = p;
            }
            Command::Cubic(a, c, p) => {
                add(a);
                add(c);
                add(p);
                current = p;
            }
            Command::Arc {
                radii,
                large_arc,
                sweep,
                to,
                ..
            } => {
                if radii[0] != radii[1] {
                    return None;
                }
                // SVG's endpoint-to-center conversion for a circle.
                let (dx, dy) = (to[0] - current[0], to[1] - current[1]);
                let half = (dx * dx + dy * dy).sqrt() / 2.0;
                if half > 0.0 {
                    let r = radii[0].abs().max(half);
                    let h = (r * r - half * half).max(0.0).sqrt();
                    let sign = if large_arc == sweep { -1.0 } else { 1.0 };
                    let center = [
                        (current[0] + to[0]) / 2.0 - sign * h * dy / (2.0 * half),
                        (current[1] + to[1]) / 2.0 + sign * h * dx / (2.0 * half),
                    ];
                    add([center[0] - r, center[1] - r]);
                    add([center[0] + r, center[1] + r]);
                }
                add(to);
                current = to;
            }
            Command::Close => current = start,
        }
    }
    (b[0] <= b[2]).then_some(b)
}

/// Whether no two of `paths` can share a pixel, so filling them as one
/// path paints what filling each does.
fn disjoint(paths: &[&'static str]) -> bool {
    let boxes: Option<Vec<[f32; 4]>> = paths.iter().map(|data| extent(&parsed(data))).collect();
    let Some(boxes) = boxes else {
        return false;
    };
    boxes.iter().enumerate().all(|(i, a)| {
        boxes[i + 1..]
            .iter()
            .all(|b| a[2] < b[0] || b[2] < a[0] || a[3] < b[1] || b[3] < a[1])
    })
}
/// `p` turned clockwise on screen (where y points down) by `degrees` about
/// (`center`, `center`), as CSS `rotate()` turns it.
fn turn([x, y]: [f32; 2], center: f32, degrees: f32) -> [f32; 2] {
    if degrees == 0.0 {
        return [x, y];
    }
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (dx, dy) = (x - center, y - center);
    [center + dx * cos - dy * sin, center + dx * sin + dy * cos]
}

/// An SVG path command in absolute view-box coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Command {
    Move([f32; 2]),
    Line([f32; 2]),
    Cubic([f32; 2], [f32; 2], [f32; 2]),
    Arc {
        radii: [f32; 2],
        rotation: f32,
        large_arc: bool,
        sweep: bool,
        to: [f32; 2],
    },
    Close,
}

/// The commands of SVG path data, made absolute. Supports what the themes'
/// icons use: `M L H V C A Z` and their relative forms, with the compact
/// number syntax (`.75.75`, `-1.5`, arc flags without separators).
fn parse(data: &str) -> Vec<Command> {
    let mut reader = Reader {
        data: data.as_bytes(),
        at: 0,
    };
    let mut commands = Vec::new();
    let (mut current, mut start) = ([0.0f32; 2], [0.0f32; 2]);
    let mut letter = b'M';
    while let Some(next) = reader.peek_command() {
        if let Some(c) = next {
            letter = c;
        }
        let relative = letter.is_ascii_lowercase();
        let offset = |p: [f32; 2], current: [f32; 2]| {
            if relative {
                [p[0] + current[0], p[1] + current[1]]
            } else {
                p
            }
        };
        match letter.to_ascii_uppercase() {
            b'M' => {
                current = offset(reader.pair(), current);
                start = current;
                commands.push(Command::Move(current));
                // Further pairs after a move are lines.
                letter = if relative { b'l' } else { b'L' };
            }
            b'L' => {
                current = offset(reader.pair(), current);
                commands.push(Command::Line(current));
            }
            b'H' => {
                let x = reader.number();
                current[0] = if relative { current[0] + x } else { x };
                commands.push(Command::Line(current));
            }
            b'V' => {
                let y = reader.number();
                current[1] = if relative { current[1] + y } else { y };
                commands.push(Command::Line(current));
            }
            b'C' => {
                let a = offset(reader.pair(), current);
                let b = offset(reader.pair(), current);
                current = offset(reader.pair(), current);
                commands.push(Command::Cubic(a, b, current));
            }
            b'A' => {
                let radii = reader.pair();
                let rotation = reader.number();
                let large_arc = reader.flag();
                let sweep = reader.flag();
                current = offset(reader.pair(), current);
                commands.push(Command::Arc {
                    radii,
                    rotation,
                    large_arc,
                    sweep,
                    to: current,
                });
            }
            b'Z' => {
                current = start;
                commands.push(Command::Close);
            }
            other => panic!("unsupported SVG path command `{}`", other as char),
        }
    }
    commands
}

struct Reader<'a> {
    data: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn skip_separators(&mut self) {
        while self
            .data
            .get(self.at)
            .is_some_and(|c| c.is_ascii_whitespace() || *c == b',')
        {
            self.at += 1;
        }
    }

    /// `None` at the end, `Some(None)` when more numbers follow the last
    /// command, `Some(Some(letter))` for a new command.
    fn peek_command(&mut self) -> Option<Option<u8>> {
        self.skip_separators();
        let c = *self.data.get(self.at)?;
        if c.is_ascii_alphabetic() {
            self.at += 1;
            Some(Some(c))
        } else {
            Some(None)
        }
    }

    fn number(&mut self) -> f32 {
        self.skip_separators();
        let start = self.at;
        let mut seen_dot = false;
        let mut seen_exp = false;
        while let Some(&c) = self.data.get(self.at) {
            let sign_ok = self.at == start || matches!(self.data[self.at - 1], b'e' | b'E');
            match c {
                b'-' | b'+' if sign_ok => {}
                b'.' if !seen_dot && !seen_exp => seen_dot = true,
                b'e' | b'E' if !seen_exp => seen_exp = true,
                b'0'..=b'9' => {}
                _ => break,
            }
            self.at += 1;
        }
        let text = std::str::from_utf8(&self.data[start..self.at]).unwrap_or_default();
        text.parse()
            .unwrap_or_else(|_| panic!("bad number `{text}` in SVG path data"))
    }

    fn pair(&mut self) -> [f32; 2] {
        [self.number(), self.number()]
    }

    /// Arc flags are single digits that may run into the next number.
    fn flag(&mut self) -> bool {
        self.skip_separators();
        let c = self.data.get(self.at).copied();
        self.at += 1;
        match c {
            Some(b'0') => false,
            Some(b'1') => true,
            _ => panic!("bad arc flag in SVG path data"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turns_clockwise_as_css_rotate() {
        let close =
            |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() < 1e-4 && (a[1] - b[1]).abs() < 1e-4;
        // A chevron's tip at the bottom of a 24 box turns to the left at a
        // quarter turn, and to the top at a half turn.
        assert!(close(turn([12.0, 20.0], 12.0, 90.0), [4.0, 12.0]));
        assert!(close(turn([12.0, 20.0], 12.0, 180.0), [12.0, 4.0]));
        assert_eq!(turn([3.0, 7.0], 12.0, 0.0), [3.0, 7.0]);
    }

    #[test]
    fn a_circle_arc_extends_to_its_circle() {
        // Astryx's default three dots: circles of radius 1.5 drawn as two
        // half arcs each.
        let dot = |x: f32| {
            let b = extent(&parse(&format!(
                "M{x} 12a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0 -3 0z"
            )))
            .unwrap();
            b.map(|v| (v * 100.0).round() / 100.0)
        };
        assert_eq!(dot(3.5), [3.5, 10.5, 6.5, 13.5]);
        assert!(disjoint(&[
            "M3.5 12a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0 -3 0z",
            "M10.5 12a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0 -3 0z",
        ]));
        assert!(!disjoint(&["M0 0L10 10z", "M5 5L12 12z"]));
    }
    #[test]
    fn parses_compact_path_data() {
        let commands = parse("M12 3a9 9 0 100 18 9 9 0 000-18zm4.5 6.5l-1.5.75H1V2z");
        assert_eq!(commands[0], Command::Move([12.0, 3.0]));
        assert_eq!(
            commands[1],
            Command::Arc {
                radii: [9.0, 9.0],
                rotation: 0.0,
                large_arc: true,
                sweep: false,
                to: [12.0, 21.0],
            }
        );
        assert_eq!(
            commands[2],
            Command::Arc {
                radii: [9.0, 9.0],
                rotation: 0.0,
                large_arc: false,
                sweep: false,
                to: [12.0, 3.0],
            }
        );
        assert_eq!(commands[3], Command::Close);
        // After `z` the current point is the subpath start, (12, 3).
        assert_eq!(commands[4], Command::Move([16.5, 9.5]));
        assert_eq!(commands[5], Command::Line([15.0, 10.25]));
        assert_eq!(commands[6], Command::Line([1.0, 10.25]));
        assert_eq!(commands[7], Command::Line([1.0, 2.0]));
    }

    #[test]
    fn every_theme_icon_parses() {
        for theme in asterism_tokens::themes::ALL {
            for glyph in [
                Glyph::Success,
                Glyph::Error,
                Glyph::Warning,
                Glyph::Info,
                Glyph::Close,
                Glyph::ChevronDown,
                Glyph::ChevronLeft,
                Glyph::ChevronRight,
                Glyph::ChevronsLeft,
                Glyph::ChevronsRight,
                Glyph::StepperDown,
                Glyph::Check,
                Glyph::Search,
                Glyph::ArrowUp,
                Glyph::ArrowDown,
                Glyph::ArrowsUpDown,
                Glyph::Funnel,
                Glyph::ExternalLink,
                Glyph::MoreHorizontal,
                Glyph::Drag,
                Glyph::Copy,
                Glyph::Calendar,
                Glyph::Clock,
                Glyph::CheckDouble,
                Glyph::Wrench,
                Glyph::Stop,
            ] {
                for data in glyph.of(theme.icons).paths {
                    let commands = parse(data);
                    assert!(matches!(commands.first(), Some(Command::Move(_))));
                }
            }
        }
    }
}
