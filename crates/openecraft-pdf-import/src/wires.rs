//! Recognises the conductors on a page: which upright lines are drawn as conductors, where they are joined and which
//! numbers they have.
//!
//! Conductors touching with an end are joined, also those that touch only as wide as they are printed. Those crossing
//! without a dot are not, and neither are the cores of a cable that run into one line. Lines closed to boxes and tables
//! are no conductors unless dots join them. What the drawing leaves open is reported and not joined: a wrong connection
//! is worse than a missing one.

use crate::kinds::form::{area, Area};
use crate::layers::Role;
use crate::page::{dist, round_to, within, Page, Path, Point, Rect, Rgb, Segment, Text};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Ends and dots this close are the same.
pub const TOUCH: f64 = 0.15;
/// Upright lines may be this much askew.
pub const SKEW: f64 = 0.05;
/// So many lines from one line to another as long as it make a row of cells.
const CELLS: usize = 3;
/// The small box of a contact in a device, how exactly its line ends on it, and how far that is from a conductor that only
/// passes there.
const CONTACT_BOX: f64 = 1.5;
const EXACT: f64 = 0.005;
const ASIDE: f64 = 0.02;
const MIN_LENGTH: f64 = 0.4;
/// Most lines shorter than that one after the other in a stroke that goes on over them.
const SHORT_ONES: usize = 3;
/// Room for the rounding of places.
const ROUNDING: f64 = 0.005;
/// The dots that join conductors. Printed ones of 2 mm are a trace larger; filled terminals begin at 2.2 mm.
const DOT: std::ops::RangeInclusive<f64> = 0.3..=2.1;
/// Farthest the text of a wire number stands from its wire, and its longest text.
const NUMBER_DISTANCE: f64 = 2.5;
const NUMBER_LENGTH: usize = 12;
/// Longest bevel at the corner of a conductor, and the shortest straight part next to it.
const BEVEL: f64 = 2.0;
/// Conductors drawn as single dashes: how many at least, the widest gap and how much their lengths differ.
const DASHES: usize = 3;
const DASH_GAP: f64 = 1.5;
const DASH: f64 = 4.0;
const DASH_EQUAL: f64 = 0.3;
const DASH_SPREAD: f64 = 0.4;
/// How far from its middle a dot covers a joint and the ends of conductors, as a part of its width.
const DOT_BESIDE: f64 = 0.3;
/// Lines of dashes and dots: the longest dot, the dashes, and how far beside such a line the name of a conductor stands.
const DOT_LONG: f64 = 1.5;
const DOT_DASH: std::ops::RangeInclusive<f64> = 1.5..=15.0;
const EARTH_NAME: f64 = 3.0;
/// The shortest dot of such a line: shorter than any other piece of a conductor.
const DOT_SHORT: f64 = 0.2;
/// The longest piece that is a dot at the end of a row.
const DOT_END: f64 = 0.5;
/// How far the sign of a joint reaches from its corner.
const SIGN: f64 = 3.05;
/// How much the gap before a solid end and the dots of other sections may differ from those of their line.
const DOT_EQUAL: f64 = 0.06;
/// The gaps between dashes: how much they differ, and their least part of a dash.
const GAP_EQUAL: f64 = 0.3;
const GAP_LEAST: f64 = 0.15;
/// The gap of a conductor where another one passes through it: the widest one, how much the room beside the other may differ,
/// how far that one goes on at least, and how many gaps show that the sheet is drawn so or that the one line is.
const PASS_GAP: f64 = 2.5;
const PASS_EQUAL: f64 = 0.1;
const PASS_ON: f64 = 1.0;
const PASSES: usize = 3;
const PASSES_IN_ROW: usize = 2;
/// Longest solid part a dashed line begins with.
const SOLID: f64 = 6.0;
/// The longest side of a device whose sides are drawn in pieces.
const BOXED: f64 = 40.0;
/// Shortest leg of a symbol a conductor is seen to go on as behind a crossing.
const LEG: f64 = 1.0;
/// The same where the conductor has another color than the one across.
const LEG_OF_OTHER: f64 = 0.5;
/// Where on it a conductor behind a crossing ends, as a part of it: clearly nearer to the crossing than to the symbol.
const ON_LEG: f64 = 0.4;
/// How far such a leg may turn aside, as a part of its length: less than the blade of a switch does.
const ASLANT: f64 = 0.2;
/// How wide and how long the place is where the cores of a twisted pair cross.
const TWIST: std::ops::RangeInclusive<f64> = 1.0..=10.0;
/// How near its name is to the connection of a switch that is drawn as a cross, and how long it is.
const SWITCH_NAME: f64 = 1.5;
const SWITCH_LONG: usize = 4;
const TURNS_BESIDE: &str = "A wire turns close beside another one; they are not connected";
const ON_TOP: &str = "Wires lie on top of each other; they are not connected here";
const UNCLEAR: &str = "Ends of wires meet at a crossing without a dot; they are not connected";
/// The stroke across a core in the line of its cable: its extent both ways and how much they differ. How many cores such a
/// line marks at least, and how far it goes on beyond the last stroke: 4 mm, or as much on a page enlarged by one size.
const STROKE: std::ops::RangeInclusive<f64> = 0.4..=3.0;
const STROKE_SLOPE: std::ops::RangeInclusive<f64> = 0.5..=2.0;
const CORES: usize = 2;
const BEYOND: f64 = 6.0;
/// Names of the colours of cores, as IEC 60757, German and American plans write them.
const COLOURS: [&str; 51] = [
    "BK", "BN", "RD", "OG", "YE", "GN", "BU", "VT", "GY", "WH", "WT", "PK", "TQ", "GNYE", "YEGN", "SW", "BR", "RT", "OR", "GE", "BL", "VI", "GR", "WS", "RS", "GNGE", "GEGN", "BLK", "BRN", "RED", "ORG", "ORN", "YEL", "GRN", "BLU", "VIO", "GRY", "WHT", "PNK", "PUR", "TAN", "BLACK", "BROWN", "ORANGE", "YELLOW", "GREEN",
    "BLUE", "VIOLET", "GREY", "GRAY", "WHITE",
];
/// How many times as wide as its cores a line is at least that stands for all of them, and the longest line with the tag
/// of a cable across it.
const WIDER: f64 = 1.25;
const CABLE_LINE: f64 = 25.0;
/// How many different cores in one line are a cable without another sign of it, when some have colours no lamp has: the
/// lamps on one potential have their colours beside them too.
const MANY: usize = 4;
const NO_LAMP: [&str; 9] = ["BK", "BN", "GY", "VT", "PK", "SW", "BLK", "BRN", "GRY"];
/// How many cores run into the line of a cable with its type at least, how far beside this line the type stands at most,
/// and how far beyond its end.
const FAN: usize = 3;
const TYPE_BESIDE: f64 = 5.0;
const TYPE_BEYOND: f64 = 20.0;
/// The letters French plans write at the cores of a cable, the one that names no phase, neutral, earth or lamp, those of
/// which one more is to be there, and how far beyond the line their text ends at most.
const CORE_LETTERS: &str = "BMJVRNGO";
const BROWN: char = 'M';
const NO_POTENTIAL: &str = "BJVGO";
const LETTER_BEYOND: f64 = 14.0;
/// How far from the line its cores run into the line of a cable with its type may begin.
const CABLE_GAP: f64 = 1.0;
/// How far from the line of a cable the numbers of its cores stand at most.
const CORE_NUMBER: f64 = 20.0;
/// The heater of a relay or an oven drawn as one line: how far it goes along its row and beside it, and how many lines it
/// has at most.
const HEATER: std::ops::RangeInclusive<f64> = 1.0..=8.0;
const HEATER_BESIDE: f64 = 3.5;
const HEATER_LINES: usize = 13;
/// How long the line on both sides of a heater is at least that is a device of its own.
const HEATER_LEG: f64 = 2.5;
/// How far before a side the curve of a rounded corner may end that goes on to it, and how many lines and curves an
/// outline has at most.
const ROUND_GAP: f64 = 0.3;
/// How long a half circle of the winding of a current transformer is along its conductor.
const HALF_TURN: std::ops::RangeInclusive<f64> = 0.8..=10.0;
/// The length of each half of the mark of a conductor broken off, and how much they may differ and lie aslant.
const BREAK_HALF: std::ops::RangeInclusive<f64> = 0.2..=3.0;
const BREAK_ASLANT: f64 = 0.1;
const OUTLINE: usize = 12;
const CELL: f64 = 10.0;
/// Widest gap that the caps of two lines close.
const CAPS: f64 = 1.0;
/// How far a conductor runs on in the leg of a symbol at most.
const OVERLAP: f64 = 5.0;
/// The same for the core of a cable, which has a stroke across it where one of its lines ends.
const CORE_OVERLAP: f64 = 15.0;
/// The longest bar across the end of such a leg, as at the fixed side of a contact.
const LEG_BAR: f64 = 2.5;
/// How far before a corner that another conductor has too a slanted line cuts it off.
const CUT_OFF: f64 = 1.0;
/// How many joints with a dot there are at least for each without one, where conductors enclose areas.
const DOTTED: usize = 4;
/// Lines drawn twice are conductors and not small drawings when the longest of them is as long as this.
const TWICE: f64 = 2.5;
/// How many lines beside each other are one thick line.
const THICK: usize = 3;
/// How far apart they are at most, in widths.
const BESIDE: f64 = 1.1;
/// Conductors thinner than the symbols they lead to. Only lines of this length count: how many of them there are at
/// least and how many shorter ones are among them, the share of ends at lines of another width (the rows of a table all
/// end there) and the largest of free ends, and the least share of free ends among the lines of symbols.
const LONG: f64 = 6.0;
const LONG_LEAST: usize = 20;
const SHORT_SHARE: f64 = 0.25;
const LEADING: std::ops::RangeInclusive<f64> = 0.2..=0.5;
const FREE: f64 = 0.05;
const SYMBOL_FREE: f64 = 0.3;
/// A line of the form: on how many sheets it stands at one place, and on what share of them.
const FORM_LEAST: usize = 5;
const FORM_SHARE: f64 = 0.25;
/// So many dots on a line make it a conductor, though it is at one place on many sheets.
const MET: usize = 2;

pub fn r3(v: f64) -> f64 {
    round_to(v, 3)
}

/// Line widths as thousandths of a millimetre.
pub type Width = i64;

pub fn width_of(p: &Path) -> Option<Width> {
    p.stroke.as_ref().map(|s| (s.width * 1000.0).round() as Width)
}

pub type Paths<'a> = [(usize, &'a Path)];

/// Which way a conductor leaves its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Dir {
    Right,
    Left,
    Down,
    Up,
}

impl Dir {
    pub fn vector(self) -> Point {
        match self {
            Dir::Right => [1.0, 0.0],
            Dir::Left => [-1.0, 0.0],
            Dir::Down => [0.0, 1.0],
            Dir::Up => [0.0, -1.0],
        }
    }

    pub fn back(self) -> Dir {
        match self {
            Dir::Right => Dir::Left,
            Dir::Left => Dir::Right,
            Dir::Down => Dir::Up,
            Dir::Up => Dir::Down,
        }
    }
}

/// An upright piece of a line.
#[derive(Clone, Debug)]
struct Piece {
    level: bool,
    /// Its place across, and from where to where it runs.
    at: f64,
    from: f64,
    to: f64,
    width: Width,
    /// How far it reaches beyond its ends in print.
    cap: f64,
    color: Rgb,
    dash: Vec<f64>,
    paths: Vec<usize>,
}

impl Piece {
    fn new(a: Point, b: Point, level: bool, path: &Path, id: usize) -> Piece {
        let (k, q) = if level { (0, 1) } else { (1, 0) };
        let stroke = path.stroke.as_ref();
        Piece { level, at: (a[q] + b[q]) / 2.0, from: a[k].min(b[k]), to: a[k].max(b[k]), width: width_of(path).unwrap_or(0), cap: path.cap, color: stroke.map_or([0; 3], |s| s.color), dash: stroke.map_or(Vec::new(), |s| s.dash.clone()), paths: vec![id] }
    }

    fn a(&self) -> Point {
        self.point(self.from)
    }

    fn b(&self) -> Point {
        self.point(self.to)
    }

    fn point(&self, along: f64) -> Point {
        if self.level {
            [along, self.at]
        } else {
            [self.at, along]
        }
    }

    fn length(&self) -> f64 {
        self.to - self.from
    }

    fn along(&self, p: Point) -> (f64, f64) {
        if self.level {
            (p[0], p[1])
        } else {
            (p[1], p[0])
        }
    }

    fn holds(&self, p: Point) -> bool {
        let (q, l) = self.along(p);
        (l - self.at).abs() <= TOUCH && self.from - TOUCH <= q && q <= self.to + TOUCH
    }

    /// On it, but not at an end.
    fn inside(&self, p: Point) -> bool {
        let q = self.along(p).0;
        self.holds(p) && self.from + TOUCH < q && q < self.to - TOUCH
    }

    fn row(&self) -> i64 {
        (self.at / SKEW).round() as i64
    }
}

pub fn cell(p: Point) -> (i64, i64) {
    ((p[0] / TOUCH).round() as i64, (p[1] / TOUCH).round() as i64)
}

pub fn around((x, y): (i64, i64)) -> impl Iterator<Item = (i64, i64)> {
    (-1..=1).flat_map(move |dx| (-1..=1).map(move |dy| (x + dx, y + dy)))
}

/// The points of a segment; the corners of its extent for a circle, the centre first for an arc.
pub fn points(s: &Segment) -> Vec<Point> {
    match s {
        Segment::Line(a, b) | Segment::Rect(a, b) => vec![*a, *b],
        Segment::Circle { c, r } => vec![[c[0] - r, c[1] - r], [c[0] + r, c[1] + r]],
        Segment::Arc { c, a, b, .. } => vec![*c, *a, *b],
        Segment::Bezier(p) => p.to_vec(),
    }
}

/// Where the lines of other paths end.
pub struct Ends(HashMap<(i64, i64), HashSet<usize>>);

impl Ends {
    pub fn of(paths: &Paths) -> Ends {
        let mut out: HashMap<_, HashSet<usize>> = HashMap::new();
        for (id, p) in paths.iter().filter(|(_, p)| p.fill.is_none() && p.stroke.is_some()) {
            for q in p.segments.iter().map(points) {
                for r in [q[0], q[q.len() - 1]] {
                    out.entry(cell(r)).or_default().insert(*id);
                }
            }
        }
        Ends(out)
    }

    /// A path other than `own` ends at `p`.
    fn other(&self, p: Point, own: usize) -> bool {
        around(cell(p)).any(|c| self.0.get(&c).is_some_and(|ids| ids.iter().any(|i| *i != own)))
    }
}

/// The dots joining conductors.
fn dot(p: &Path) -> Option<Point> {
    ink(p).map(|i| i.0)
}

/// The middle and the width of such a dot as it is printed: the points that lead a curve lie beside it.
fn ink(p: &Path) -> Option<(Point, f64)> {
    p.fill?;
    let on = |s: &Segment| match s {
        Segment::Bezier(q) => (0..=8).map(|k| {
            let t = f64::from(k) / 8.0;
            let u = 1.0 - t;
            [0, 1].map(|i| u * u * u * q[0][i] + 3.0 * u * u * t * q[1][i] + 3.0 * u * t * t * q[2][i] + t * t * t * q[3][i])
        }).collect::<Vec<Point>>(),
        _ => {
            let b = s.bounds();
            vec![[b[0], b[1]], [b[2], b[3]]]
        }
    };
    let b = crate::page::bounds(p.segments.iter().flat_map(on))?;
    let (w, h) = (b[2] - b[0], b[3] - b[1]);
    let round = p.segments.iter().any(|s| matches!(s, Segment::Circle { .. } | Segment::Bezier(_) | Segment::Arc { .. }));
    (round && DOT.contains(&w) && (w - h).abs() <= 0.2 * w.max(h)).then(|| ([(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0], w))
}

/// Some programs draw a dot a little beside the joint it covers, and the conductors up to its ink only. It goes to the one
/// joint it covers, and the conductors that end in it go on to there. Where it covers two lines side by side it stays.
fn settle(dots: &mut [(Point, usize)], width: &HashMap<usize, f64>, pieces: &mut [Piece], used: impl Fn(&Piece) -> bool) {
    let mut rows: [Vec<(f64, usize)>; 2] = Default::default();
    for (k, p) in pieces.iter().enumerate().filter(|p| used(p.1)) {
        rows[usize::from(p.level)].push((p.at, k));
    }
    rows.iter_mut().for_each(|r| r.sort_by(|a, b| a.0.total_cmp(&b.0)));
    for (at, id) in dots {
        let middle = *at;
        let reach = width.get(id).map_or(0.0, |w| w * DOT_BESIDE);
        let row = |level: bool| {
            let (along, across) = if level { (middle[0], middle[1]) } else { (middle[1], middle[0]) };
            let lines = &rows[usize::from(level)];
            let from = lines.partition_point(|l| l.0 < across - reach);
            let on: Vec<usize> = lines[from..].iter().take_while(|l| l.0 <= across + reach).map(|l| l.1).filter(|k| pieces[*k].from - reach <= along && along <= pieces[*k].to + reach).collect();
            let place = pieces[*on.first()?].at;
            on.iter().all(|k| (pieces[*k].at - place).abs() <= SKEW).then_some((place, on))
        };
        let (Some((y, level)), Some((x, upright))) = (row(true), row(false)) else { continue };
        let short = |on: &[usize], to: f64| on.iter().any(|k| pieces[*k].from - to > TOUCH || to - pieces[*k].to > TOUCH);
        if dist(middle, [x, y]) <= TOUCH && !short(&level, x) && !short(&upright, y) {
            continue;
        }
        *at = [x, y];
        for (on, to) in [(level, x), (upright, y)] {
            for k in on {
                pieces[k].from = pieces[k].from.min(to);
                pieces[k].to = pieces[k].to.max(to);
            }
        }
    }
}

pub fn is_dot(p: &Path) -> bool {
    dot(p).is_some()
}

/// The upright lines of all paths, and the dots.
fn candidates(paths: &Paths) -> (Vec<Piece>, Vec<(Point, usize)>) {
    candidates_from(paths, MIN_LENGTH - ROUNDING)
}

/// The same with single lines from this length on.
fn candidates_from(paths: &Paths, single: f64) -> (Vec<Piece>, Vec<(Point, usize)>) {
    let ends = Ends::of(paths);
    let (mut pieces, mut dots) = (Vec::new(), Vec::new());
    for (k, (id, p)) in paths.iter().enumerate().filter(|p| p.1 .1.role != Role::Apart) {
        if p.fill.is_some() {
            dots.extend(dot(p).map(|d| (d, *id)));
            continue;
        }
        if p.stroke.is_none() {
            continue;
        }
        let segments = without_bevels(&p.segments, Some((&ends, *id)));
        // A path with a slant or a curve is part of a symbol, its straight parts too.
        if !upright(&segments) {
            continue;
        }
        for run in runs(&segments) {
            let least = if run.len() == 2 && p.role != Role::Conductor && !amid(paths, k) { single } else { TOUCH };
            for w in run.windows(2) {
                let (a, b) = (w[0], w[1]);
                let (dx, dy) = ((a[0] - b[0]).abs(), (a[1] - b[1]).abs());
                if dy <= SKEW && dx >= least {
                    pieces.push(Piece::new(a, b, true, p, *id));
                } else if dx <= SKEW && dy >= least {
                    pieces.push(Piece::new(a, b, false, p, *id));
                }
            }
        }
    }
    (pieces, dots)
}

/// A short line amid one stroke that was taken apart where it goes straight on: without it the rest would end there. The
/// stroke goes on to a line long enough for a conductor on both sides, over no more than a few short ones: a dash in many
/// short pieces is none.
fn amid(paths: &Paths, k: usize) -> bool {
    let line = |k: usize| paths.get(k).map(|q| q.1).filter(|p| p.fill.is_none()).and_then(|p| Some((p, if let [Segment::Line(a, b)] = p.segments[..] { (a, b) } else { return None })));
    let way = |(a, b): (Point, Point)| {
        let l = dist(a, b).max(f64::EPSILON);
        [(b[0] - a[0]) / l, (b[1] - a[1]) / l]
    };
    let Some((p, own)) = line(k) else { return false };
    let on = |q: &Path, l: (Point, Point)| q.z == p.z && q.stroke == p.stroke && q.group == p.group && dist(way(l), way(own)) <= SKEW;
    // How many short ones follow until a long one, onwards or back.
    let short = |onwards: bool| -> Option<usize> {
        let (mut at, mut end) = (k, if onwards { own.1 } else { own.0 });
        for n in 0..SHORT_ONES {
            at = if onwards { at + 1 } else { at.checked_sub(1)? };
            let (_, l) = line(at).filter(|(q, l)| on(q, *l))?;
            let (from, to) = if onwards { l } else { (l.1, l.0) };
            if dist(from, end) > SKEW {
                return None;
            }
            if dist(l.0, l.1) >= MIN_LENGTH - ROUNDING {
                return Some(n);
            }
            end = to;
        }
        None
    };
    matches!((short(false), short(true)), (Some(a), Some(b)) if a + b < SHORT_ONES)
}

/// Bevelled corners of a conductor made square. A short slant of 45° next to a straight line of the
/// same path becomes two upright lines over the corner; other slants stay as they are.
pub fn without_bevels(segments: &[Segment], ends: Option<(&Ends, usize)>) -> Vec<Segment> {
    let straight = |s: &Segment| matches!(s, Segment::Line(a, b) if ((a[0] - b[0]).abs() <= SKEW) != ((a[1] - b[1]).abs() <= SKEW));
    let lines: Vec<(usize, Point, Point)> = segments.iter().enumerate().filter_map(|(k, s)| if let (true, Segment::Line(a, b)) = (straight(s), s) { Some((k, *a, *b)) } else { None }).collect();
    let same = || segments.to_vec();
    if lines.is_empty() || lines.len() == segments.len() || segments.len() - lines.len() > 2 {
        return same();
    }
    let other = |p: Point| ends.is_some_and(|(e, own)| e.other(p, own));
    if lines.iter().map(|(_, a, b)| dist(*a, *b)).fold(0.0, f64::max) < BEVEL {
        // A small mark between pieces of conductors, where others end.
        let corners: BTreeSet<(i64, i64)> = segments.iter().flat_map(|s| { let q = points(s); [q[0], q[q.len() - 1]] }).map(|p| ((p[0] * 100.0).round() as i64, (p[1] * 100.0).round() as i64)).collect();
        if corners.iter().filter(|c| other([c.0 as f64 / 100.0, c.1 as f64 / 100.0])).count() < 2 {
            return same();
        }
    }
    let key = |p: Point| ((p[0] / SKEW).round() as i64, (p[1] / SKEW).round() as i64);
    let mut corners: Vec<_> = segments.iter().filter_map(|s| points(s).last().map(|p| key(*p))).collect();
    corners.extend(segments.first().map(|s| key(points(s)[0])));
    if corners.iter().collect::<HashSet<_>>().len() < corners.len() {
        return same(); // Comes back to itself: an outline.
    }
    let mut out: Vec<(Option<usize>, Segment)> = Vec::new();
    let mut cut: HashMap<usize, Segment> = HashMap::new();
    for (k, s) in segments.iter().enumerate() {
        let keep = (Some(k), s.clone());
        let Segment::Line(a, b) = s else {
            out.push(keep);
            continue;
        };
        let (dx, dy) = ((b[0] - a[0]).abs(), (b[1] - a[1]).abs());
        if straight(s) || dx.hypot(dy) > BEVEL || dx == 0.0 || dy == 0.0 || !(0.82..=1.22).contains(&(dx / dy)) {
            out.push(keep);
            continue;
        }
        let next = [(*a, *b), (*b, *a)].into_iter().find_map(|(e, o)| lines.iter().find(|(_, p, q)| dist(e, *p) <= SKEW || dist(e, *q) <= SKEW).map(|l| (e, o, *l)));
        let Some((e, o, (line, p, q))) = next else {
            out.push(keep);
            continue;
        };
        let upright = (p[0] - q[0]).abs() <= SKEW;
        let corner = if upright { [e[0], o[1]] } else { [o[0], e[1]] };
        let axis = usize::from(upright);
        if (p[axis].min(q[axis]) - SKEW..=p[axis].max(q[axis]) + SKEW).contains(&corner[axis]) {
            // The corner lies on the straight line: a branch from there.
            out.push((None, Segment::Line(corner, o)));
            if ends.is_some() && !other(e) {
                let to = |r: Point| if dist(r, e) <= SKEW { corner } else { r };
                cut.insert(line, Segment::Line(to(p), to(q)));
            }
        } else {
            out.push((None, Segment::Line(e, corner)));
            out.push((None, Segment::Line(corner, o)));
        }
    }
    out.into_iter().map(|(k, s)| k.and_then(|k| cut.remove(&k)).unwrap_or(s)).collect()
}

pub fn upright(segments: &[Segment]) -> bool {
    segments.iter().all(|s| matches!(s, Segment::Line(a, b) if (a[0] - b[0]).abs() <= SKEW || (a[1] - b[1]).abs() <= SKEW))
}

/// The lines of a path as runs of points. Some programs draw a conductor beyond its end and back;
/// it ends at the last point.
fn runs(segments: &[Segment]) -> Vec<Vec<Point>> {
    let mut out: Vec<Vec<Point>> = Vec::new();
    for s in segments {
        let Segment::Line(a, b) = s else { continue };
        match out.last_mut() {
            Some(run) if run.last().is_some_and(|l| dist(*l, *a) <= SKEW) => run.push(*b),
            _ => out.push(vec![*a, *b]),
        }
    }
    let back = |p: Point, q: Point, r: Point| {
        let (u, v) = ([q[0] - p[0], q[1] - p[1]], [r[0] - q[0], r[1] - q[1]]);
        (u[0] * v[1] - u[1] * v[0]).abs() <= SKEW * u[0].hypot(u[1]).max(v[0].hypot(v[1])).max(1.0) && u[0] * v[0] + u[1] * v[1] < 0.0
    };
    for run in &mut out {
        run.dedup_by(|b, a| dist(*a, *b) <= 1e-9);
        while run.len() >= 3 && back(run[run.len() - 3], run[run.len() - 2], run[run.len() - 1]) {
            run.remove(run.len() - 2);
        }
        while run.len() >= 3 && back(run[2], run[1], run[0]) {
            run.remove(1);
        }
    }
    out
}

/// Overlapping pieces of one path as one. Pieces meeting end to end stay apart: often there is a
/// connection point where they meet.
fn merged(pieces: Vec<Piece>) -> Vec<Piece> {
    merged_but(pieces, &|_, _| false)
}

/// The same, without those that are `apart`.
fn merged_but(pieces: Vec<Piece>, apart: &dyn Fn(&Piece, &Piece) -> bool) -> Vec<Piece> {
    let mut groups: BTreeMap<_, Vec<Piece>> = BTreeMap::new();
    for p in pieces {
        let dash: Vec<i64> = p.dash.iter().map(|v| (v * 1e4).round() as i64).collect();
        groups.entry((p.level, p.row(), p.paths[0], p.width, p.color, dash)).or_default().push(p);
    }
    let mut out: Vec<Piece> = Vec::new();
    for mut g in groups.into_values() {
        g.sort_by(|a, b| a.from.total_cmp(&b.from));
        let start = out.len();
        for p in g {
            match out[start..].last_mut() {
                Some(l) if p.from < l.to - TOUCH && !apart(l, &p) => l.to = l.to.max(p.to),
                _ => out.push(p),
            }
        }
    }
    out
}

/// The pieces by the squares of the sheet they pass, for looking up neighbours.
struct Grid(HashMap<(i64, i64), Vec<usize>>);

impl Grid {
    fn new(pieces: &[Piece]) -> Grid {
        let mut out: HashMap<_, Vec<usize>> = HashMap::new();
        for (k, p) in pieces.iter().enumerate() {
            for c in Grid::cells(p) {
                out.entry(c).or_default().push(k);
            }
        }
        Grid(out)
    }

    fn cells(p: &Piece) -> impl Iterator<Item = (i64, i64)> {
        let f = |v: f64| (v / CELL).floor() as i64;
        let (a, b) = (p.a(), p.b());
        let (y0, y1) = (f(a[1] - TOUCH), f(b[1] + TOUCH));
        (f(a[0] - TOUCH)..=f(b[0] + TOUCH)).flat_map(move |x| (y0..=y1).map(move |y| (x, y)))
    }

    fn at(&self, p: Point) -> &[usize] {
        self.0.get(&((p[0] / CELL).floor() as i64, (p[1] / CELL).floor() as i64)).map_or(&[], Vec::as_slice)
    }

    fn near(&self, p: &Piece) -> BTreeSet<usize> {
        Grid::cells(p).filter_map(|c| self.0.get(&c)).flatten().copied().collect()
    }
}

/// Wider lines that never meet each other are conductors when they lead from terminal to terminal: how many of their ends
/// stand at circles at least, and what share of all.
const AT_CIRCLES: usize = 4;
const AT_CIRCLES_SHARE: f64 = 1.0 / 3.0;
/// Largest circle of a terminal, and how exactly a conductor ends at it.
const CIRCLE: f64 = 1.25;
const RIM: f64 = 0.1;
/// So many boxes in line with lines of another width make these conductors.
const IN_LINE: usize = 3;

/// The widths above `most` whose long lines end at small open circles, on the way to their middle.
fn widths_at_circles(paths: &Paths, pieces: &[Piece], most: Width) -> BTreeSet<Width> {
    let circles: Vec<(Point, f64)> = paths.iter().filter(|p| p.1.fill.is_none()).filter_map(|p| match p.1.segments[..] {
        [Segment::Circle { c, r }] if r <= CIRCLE => Some((c, r)),
        _ => None,
    }).collect();
    let mut count: BTreeMap<Width, (usize, usize)> = BTreeMap::new();
    for p in pieces.iter().filter(|p| p.width > most && p.length() >= LONG) {
        let k = usize::from(!p.level);
        let at_rim = |end: f64, out: f64| circles.iter().any(|(c, r)| (c[1 - k] - p.at).abs() <= RIM && ((end - c[k]) * out - r).abs() <= RIM);
        let n = count.entry(p.width).or_default();
        n.0 += 2;
        n.1 += usize::from(at_rim(p.from, 1.0)) + usize::from(at_rim(p.to, -1.0));
    }
    count.into_iter().filter(|(_, n)| n.1 >= AT_CIRCLES && n.1 as f64 >= AT_CIRCLES_SHARE * n.0 as f64).map(|c| c.0).collect()
}

/// The line widths conductors are drawn with: the one whose lines meet most often, and wider ones
/// that meet as well. The corners of the paths `closed` do not count.
fn conductor_widths(pieces: &[Piece], closed: &HashSet<usize>) -> BTreeSet<Width> {
    let mut by: BTreeMap<Width, Vec<Piece>> = BTreeMap::new();
    for p in pieces {
        by.entry(p.width).or_default().push(p.clone());
    }
    let mut score: Vec<(usize, f64, Width)> = Vec::new();
    for (w, list) in by {
        let grid = Grid::new(&list);
        let meet = list.iter().enumerate().filter(|(_, p)| !p.paths.iter().any(|i| closed.contains(i))).flat_map(|(k, p)| [(k, p.a()), (k, p.b())]).filter(|(k, e)| grid.at(*e).iter().any(|j| j != k && list[*j].holds(*e))).count();
        score.push((meet, list.iter().map(Piece::length).sum(), w));
    }
    let Some(best) = score.iter().filter(|s| s.0 > 0).max_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))) else { return BTreeSet::new() };
    score.iter().filter(|s| s.2 >= best.2 - 1 && s.0 >= 2).map(|s| s.2).collect()
}

pub fn widths(paths: &Paths, symbols: &[Width]) -> BTreeSet<Width> {
    let mut pieces = merged(candidates(paths).0);
    pieces.retain(|p| !symbols.contains(&p.width));
    let mut out = conductor_widths(&pieces, &HashSet::new());
    if let Some(most) = out.last().copied() {
        out.extend(widths_at_circles(paths, &pieces, most));
    }
    out
}

/// The widths whose lines meet most often where the corners of boxes do not count. Boxes drawn thicker than the
/// conductors have more of them than these have joints.
pub fn widths_beside_boxes(paths: &Paths, symbols: &[Width]) -> BTreeSet<Width> {
    let closed: HashSet<usize> = paths.iter().filter(|p| rectangle(p.1).is_some()).map(|p| p.0).collect();
    if closed.is_empty() {
        return BTreeSet::new();
    }
    let mut pieces = merged(candidates(paths).0);
    pieces.retain(|p| !symbols.contains(&p.width));
    conductor_widths(&pieces, &closed)
}

/// The widths thinner than all of `known` whose lines lead to boxes drawn in one of these and on behind them, as conductors
/// do with devices. However such a box is written, as one path or as four lines, it has more corners than they have joints.
pub fn widths_in_line(paths: &Paths, symbols: &[Width], known: &BTreeSet<Width>) -> BTreeSet<Width> {
    let Some(least) = known.first().copied() else { return BTreeSet::new() };
    let mut pieces = merged(candidates(paths).0);
    pieces.retain(|p| !symbols.contains(&p.width));
    let (thick, thin): (Vec<Piece>, Vec<Piece>) = pieces.into_iter().partition(|p| p.width >= least);
    let place = |v: f64| v.floor() as i64;
    // The ends of the thin lines: whether they come from above or from the left or begin there, and where.
    let mut ends: HashMap<(bool, bool, i64), Vec<&Piece>> = HashMap::new();
    let end = |p: &Piece, behind: bool| if behind { p.from } else { p.to };
    for p in &thin {
        for behind in [false, true] {
            ends.entry((p.level, behind, place(end(p, behind)))).or_default().push(p);
        }
    }
    let mut boxes: BTreeMap<Width, usize> = BTreeMap::new();
    for ring in rings(&thick).into_iter().filter(|r| r.iter().all(|k| thick[*k].width == thick[r[0]].width)) {
        let [a, b, l, r] = ring.map(|k| &thick[k]);
        let (top, bottom) = if a.at < b.at { (a, b) } else { (b, a) };
        let reach = TOUCH + a.width as f64 / 2000.0;
        let at = |side: &Piece, behind: bool| -> BTreeSet<Width> {
            let near = (-1..=1).filter_map(|d| ends.get(&(!side.level, behind, place(side.at) + d))).flatten();
            near.filter(|p| (end(p, behind) - side.at).abs() <= reach && side.from + TOUCH < p.at && p.at < side.to - TOUCH).map(|p| p.width).collect()
        };
        for w in &(&at(top, false) & &at(bottom, true)) | &(&at(l, false) & &at(r, true)) {
            *boxes.entry(w).or_default() += 1;
        }
    }
    boxes.into_iter().filter(|b| b.1 >= IN_LINE).map(|b| b.0).collect()
}

/// Where the long lines of a width end.
#[derive(Default)]
struct Use {
    lines: usize,
    long: usize,
    other: usize,
    free: usize,
}

impl Use {
    fn of_ends(&self, n: usize) -> f64 {
        n as f64 / (2 * self.long).max(1) as f64
    }

    fn conductors(&self) -> bool {
        self.long >= LONG_LEAST && (self.lines - self.long) as f64 <= SHORT_SHARE * self.lines as f64 && LEADING.contains(&self.of_ends(self.other)) && self.of_ends(self.free) <= FREE
    }
}

/// Symbols drawn thicker than the conductors meet more often than these do. All sheets together tell them apart: the ends
/// of conductors lead to others or to lines of the other width and are hardly ever free. The lines of the form do not count:
/// they are at the same place on many sheets. Where that leaves no conductors the sheets are drawn alike, and only what is
/// in the frame or the title block is the form.
pub fn mark_symbol_widths(pages: &mut [Page]) {
    let (sheets, dots): (Vec<Vec<Piece>>, Vec<Vec<Point>>) = pages.iter().filter(|p| !p.scan && !p.crowded).map(|page| {
        let (pieces, dots) = candidates(&page.paths.iter().enumerate().collect::<Vec<_>>());
        (merged(pieces), dots.into_iter().map(|d| d.0).collect())
    }).unzip();
    let place = |p: &Piece| (p.level, p.width, [p.at, p.from, p.to].map(|v| v.round_ties_even() as i64));
    let mut same: HashMap<_, usize> = HashMap::new();
    for p in sheets.iter().flat_map(|s| s.iter().filter(|p| p.length() >= LONG).map(place).collect::<HashSet<_>>()) {
        *same.entry(p).or_default() += 1;
    }
    let form = |p: &Piece| same.get(&place(p)).is_some_and(|n| *n >= FORM_LEAST && *n as f64 >= FORM_SHARE * sheets.len() as f64);
    for (page, (pieces, dots)) in pages.iter_mut().filter(|p| !p.scan && !p.crowded).zip(sheets.iter().zip(&dots)) {
        let (ours, others): (Vec<&Piece>, Vec<&Piece>) = pieces.iter().filter(|p| p.length() >= LONG).partition(|p| form(p));
        // Conductors meet in dots, whatever other pages have there.
        let met = |p: &&Piece| dots.iter().filter(|d| p.holds(**d)).count() >= MET;
        let used: BTreeSet<Width> = others.into_iter().chain(ours.iter().copied().filter(met)).map(|p| p.width).collect();
        page.form_widths = ours.into_iter().map(|p| p.width).collect::<BTreeSet<Width>>().difference(&used).copied().collect();
    }
    let symbols = symbol_widths(&sheets, |_, p| form(p)).or_else(|| {
        let long = || sheets.iter().flatten().filter(|p| p.length() >= LONG);
        if 2 * long().filter(|p| form(p)).count() <= long().count() {
            return None;
        }
        let areas: Vec<Area> = pages.iter().filter(|p| !p.scan && !p.crowded).zip(&dots).map(|(page, dots)| area(page, dots, &[])).collect();
        symbol_widths(&sheets, |sheet, p| form(p) && areas[sheet].holds([p.a()[0], p.a()[1], p.b()[0], p.b()[1]]))
    });
    for page in pages {
        page.symbol_widths = symbols.clone().unwrap_or_default();
    }
}

/// The widths of the symbols; none where no width is that of conductors. `form`: a line of the form on one of the sheets.
fn symbol_widths(sheets: &[Vec<Piece>], form: impl Fn(usize, &Piece) -> bool) -> Option<Vec<Width>> {
    let mut all: BTreeMap<Width, Use> = BTreeMap::new();
    for (sheet, pieces) in sheets.iter().enumerate() {
        let sides = boxes(pieces);
        let grid = Grid::new(pieces);
        for (k, p) in pieces.iter().enumerate() {
            let u = all.entry(p.width).or_default();
            if p.length() >= LONG && (sides.contains(&k) || form(sheet, p)) {
                continue;
            }
            u.lines += 1;
            if p.length() < LONG {
                continue;
            }
            u.long += 1;
            for e in [p.a(), p.b()] {
                let at: Vec<Width> = grid.at(e).iter().filter(|j| **j != k && pieces[**j].holds(e)).map(|j| pieces[*j].width).collect();
                u.free += usize::from(at.is_empty());
                u.other += usize::from(!at.is_empty() && !at.contains(&p.width));
            }
        }
    }
    let symbol = |u: &Use| u.long >= LONG_LEAST && u.of_ends(u.free) >= SYMBOL_FREE;
    // The conductors have more long lines than anything else but the symbols, and the symbols are thicker.
    let (&width, _) = all.iter().filter(|(_, u)| !symbol(u)).max_by_key(|(_, u)| u.long).filter(|(_, u)| u.conductors())?;
    let thicker: Vec<Width> = all.iter().filter(|(w, u)| **w > width + 1 && symbol(u)).map(|(w, _)| *w).collect();
    if thicker.is_empty() {
        return Some(Vec::new());
    }
    Some(all.keys().copied().filter(|w| *w < width - 1).chain(thicker).collect())
}

/// What may stand between two pieces in a row, by its cells.
struct Marks {
    /// The edges of curves.
    round: HashSet<(i64, i64)>,
    /// The ends of slanted lines.
    slanted: HashSet<(i64, i64)>,
    /// The upright lines, those of symbols and the sides of boxes too.
    sides: Vec<Piece>,
    /// The names of protective conductors: their middles and half their widths.
    earth: Vec<(Point, f64)>,
    /// Where the document draws joints on purpose.
    joints: Vec<Point>,
}

impl Marks {
    fn of(paths: &Paths, texts: &[Text]) -> Marks {
        let earth = texts.iter().filter(|t| t.sure && names_earth(&t.text)).map(|t| {
            let r = t.bounds();
            ([(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0], t.width / 2.0)
        });
        let mut out = Marks { round: HashSet::new(), slanted: HashSet::new(), sides: Vec::new(), earth: earth.collect(), joints: Vec::new() };
        for (id, p, s) in paths.iter().flat_map(|(id, p)| p.segments.iter().map(move |s| (*id, *p, s))) {
            match s {
                Segment::Circle { .. } | Segment::Arc { .. } | Segment::Bezier(_) => {
                    let b = s.bounds();
                    let m = [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0];
                    out.round.extend([[b[0], m[1]], [b[2], m[1]], [m[0], b[1]], [m[0], b[3]]].map(cell));
                }
                Segment::Line(a, b) if (a[0] - b[0]).abs() > SKEW && (a[1] - b[1]).abs() > SKEW => out.slanted.extend([cell(*a), cell(*b)]),
                _ if p.role == Role::Apart => {}
                Segment::Line(a, b) => out.sides.push(Piece::new(*a, *b, (a[1] - b[1]).abs() <= SKEW, p, id)),
                Segment::Rect(a, b) => {
                    out.sides.extend([a[0], b[0]].map(|x| Piece::new([x, a[1]], [x, b[1]], false, p, id)));
                    out.sides.extend([a[1], b[1]].map(|y| Piece::new([a[0], y], [b[0], y], true, p, id)));
                }
            }
        }
        out.sides.retain(|s| s.length() >= MIN_LENGTH);
        out
    }
}

/// `PE`, or the colour of its core.
fn names_earth(s: &str) -> bool {
    let letters: String = s.chars().filter(char::is_ascii_alphabetic).map(|c| c.to_ascii_uppercase()).collect();
    s.trim().len() <= 6 && matches!(letters.as_str(), "PE" | "PEN" | "GN" | "GNYE" | "YEGN" | "GNGE" | "GEGN")
}

/// The part of a row of pieces that is a protective conductor drawn with dashes and dots. Outlines of devices and places,
/// screens and axes are drawn so as well: only with its name beside it is it a conductor, or where it goes on round the
/// corner from one that is `known`.
fn dash_dots(chain: &[Piece], marks: &Marks, known: &[Piece]) -> Option<std::ops::Range<usize>> {
    let longest = |part: &[Piece]| part.iter().map(Piece::length).fold(0.0, f64::max);
    // A solid piece at an end belongs to it behind a gap like all others: the sign of a joint, or the leg of a symbol.
    // Any other one is a line of its own when it is longer.
    let leads_on = |p: &std::ops::Range<usize>, end: usize, next: usize| {
        let gaps: Vec<f64> = chain[p.clone()].windows(2).map(|w| w[1].from - w[0].to).collect();
        let gap = (chain[end].from - chain[next].to).max(chain[next].from - chain[end].to);
        let dash = chain[next].length() >= longest(&chain[p.clone()]) - DASH_EQUAL;
        p.len() > DASHES && chain[end].length() <= SOLID && median(gaps).is_some_and(|g| (gap - g).abs() <= DOT_EQUAL) && (dash || chain[end].length() > longest(&chain[p.clone()]) + DASH_EQUAL)
    };
    let parts = (0..2).flat_map(|from| (0..2).map(move |to| from..chain.len().saturating_sub(to))).filter(|p| p.len() >= DASHES);
    parts.filter(|p| has_dots(&chain[p.clone()], marks) && is_earth(&chain[p.clone()], marks, known)).find_map(|p| {
        let (before, after) = (p.start > 0 && leads_on(&p, 0, 1), p.end < chain.len() && leads_on(&p, p.end, p.end - 1));
        let own = |s: &Piece| s.length() > longest(&chain[p.clone()]) + DASH_EQUAL;
        let clear = (p.start == 0 || before || own(&chain[0])) && (p.end == chain.len() || after || own(&chain[p.end]));
        clear.then(|| p.start - usize::from(before)..p.end + usize::from(after))
    })
}

fn median(mut v: Vec<f64>) -> Option<f64> {
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied()
}

/// Whether the name of a protective conductor is beside a line, or a `known` one goes on as it round a corner or at a joint.
fn is_earth(part: &[Piece], marks: &Marks, known: &[Piece]) -> bool {
    let (first, a, b) = (&part[0], part[0].a(), part[part.len() - 1].b());
    let at_end = |p: Point| dist(p, a).min(dist(p, b)) <= TOUCH;
    let goes_on = |o: &Piece| o.level != first.level && o.width == first.width && o.color == first.color && ([o.a(), o.b()].into_iter().any(at_end) || marks.joints.iter().any(|j| at_end(*j) && o.holds(*j)));
    marks.earth.iter().any(|(at, half)| crate::labels::from_line(*at, a, b) <= EARTH_NAME + half) || known.iter().any(goes_on)
}

/// A solid piece of a line of dashes that the sign of a joint is in, with a dash on each side of it at most.
fn holds_joint(p: &Piece, dash: f64, marks: &Marks) -> bool {
    p.length() <= 2.0 * (dash + SIGN) && marks.joints.iter().any(|j| p.holds(*j))
}

/// The pen, the dashes, dots and gaps of a protective conductor, to know its short sections between symbols by.
struct Pattern {
    of: Piece,
    dash: f64,
    dot: f64,
    gap: f64,
}

impl Pattern {
    fn new(part: &[Piece]) -> Option<Pattern> {
        let lengths: Vec<f64> = part.iter().map(Piece::length).collect();
        let dot = lengths.iter().copied().fold(f64::MAX, f64::min);
        let dash = median(lengths.iter().copied().filter(|l| *l >= 3.0 * dot).collect())?;
        let gap = median(part.windows(2).map(|w| w[1].from - w[0].to).collect())?;
        (part.len() >= 5).then(|| Pattern { of: part[0].clone(), dash, dot, gap })
    }

    /// One dot between any two dashes, like those of the pattern; the ends may be longer with the legs of symbols.
    fn fits(&self, chain: &[Piece], marks: &Marks) -> bool {
        let piece = |(k, p): (usize, &Piece)| {
            let l = p.length();
            if k % 2 == 1 {
                (l - self.dot).abs() <= DOT_EQUAL
            } else if k == 0 || k + 1 == chain.len() {
                l > self.dot + TOUCH && l <= SOLID.max(self.dash + DASH_EQUAL)
            } else {
                (l - self.dash).abs() <= DASH_EQUAL || holds_joint(p, self.dash, marks)
            }
        };
        let same = |p: &Piece| p.width == self.of.width && p.color == self.of.color;
        let even = |w: &[Piece]| (TOUCH..=self.gap + GAP_EQUAL).contains(&(w[1].from - w[0].to));
        chain.len() >= DASHES && chain.len() % 2 == 1 && same(&chain[0]) && chain.iter().enumerate().all(piece) && chain.windows(2).all(even)
    }
}

/// Dashes as long as each other with one or two dots between any two of them, all gaps equal. The ends may be cut off, and a
/// piece with the sign of a joint may be longer.
fn has_dots(part: &[Piece], marks: &Marks) -> bool {
    let lengths: Vec<f64> = part.iter().map(Piece::length).collect();
    let dot = lengths.iter().copied().fold(f64::MAX, f64::min);
    let last = lengths.len() - 1;
    let gaps: Vec<f64> = part.windows(2).map(|w| w[1].from - w[0].to).collect();
    // A short section: two dashes that are not cut off and the dot in the middle between them.
    if let ([a, between, b], [c, d]) = (&lengths[..], &gaps[..]) {
        return *between <= DOT_LONG && *a >= 3.0 * between && DOT_DASH.contains(a) && (a - b).abs() <= DASH_EQUAL && c.min(*d) > TOUCH && (c - d).abs() <= GAP_EQUAL / 2.0;
    }
    let (Some(dash), Some(gap)) = (median(lengths[1..last].iter().copied().filter(|l| *l >= 3.0 * dot).collect()), median(gaps.clone())) else { return false };
    let is_dot = |l: f64| l <= dot + TOUCH;
    let fits = |(k, l): (usize, &f64)| is_dot(*l) || holds_joint(&part[k], dash, marks) || if k == 0 || k == last { *l <= dash + DASH_EQUAL } else { (l - dash).abs() <= DASH_EQUAL };
    let even = |(k, g): (usize, &f64)| (if k == 0 || k + 1 == gaps.len() { g - gap } else { (g - gap).abs() }) <= GAP_EQUAL;
    // How many dots there are before the first dash, between the dashes and after the last one.
    let runs: Vec<usize> = lengths.split(|l| !is_dot(*l)).map(<[f64]>::len).collect();
    let [first, between @ .., end] = &runs[..] else { return false };
    let Some(dots) = between.first() else { return false };
    dot <= DOT_LONG && DOT_DASH.contains(&dash) && gap > TOUCH && lengths.iter().filter(|l| is_dot(**l)).count() >= 2 && lengths.iter().enumerate().all(fits) && gaps.iter().enumerate().all(even) && (1..=2).contains(dots) && between.iter().all(|n| n == dots) && first.max(end) <= dots
}

/// The part of a row of pieces that is a dashed line for sure: short pieces as long as each other with equal gaps.
/// One end may be a short solid part; other longer pieces at the ends are lines of their own.
fn sure_dashes(chain: &[Piece], least: usize) -> Option<std::ops::Range<usize>> {
    let median = |mut v: Vec<f64>| {
        v.sort_by(f64::total_cmp);
        v[v.len() / 2]
    };
    let inner = if chain.len() > 2 { &chain[1..chain.len() - 1] } else { chain };
    let length = median(inner.iter().map(Piece::length).collect());
    let longer = |p: &Piece| p.length() > (1.0 + DASH_SPREAD) * length + TOUCH;
    let (first, last) = (&chain[0], &chain[chain.len() - 1]);
    let one = longer(first) != longer(last);
    let own = |p: &Piece| usize::from(longer(p) && !(one && p.length() <= SOLID));
    let part = own(first)..chain.len() - own(last);
    if length > DASH || part.len() < least || inner.iter().any(|p| (p.length() - length).abs() > DASH_SPREAD * length) {
        return None;
    }
    let gaps: Vec<f64> = chain[part.clone()].windows(2).map(|w| w[1].from - w[0].to).collect();
    let gap = median(gaps.clone());
    // The pattern may begin or end with a shorter gap.
    let equal = |(k, g): (usize, &f64)| (if k == 0 || k == gaps.len() - 1 { g - gap } else { (g - gap).abs() }) <= GAP_EQUAL.max(DASH_SPREAD * gap);
    (gap >= GAP_LEAST * length && gaps.iter().enumerate().all(equal)).then_some(part)
}

/// Protective conductors whose dots are too short to be pieces of conductors, as one piece each. All other lines stay as
/// they are, and the dots that belong to none are left out.
fn with_short_dots(lines: Vec<Piece>, short: Vec<Piece>, marks: &Marks) -> Vec<Piece> {
    let is_short = |p: &Piece| p.length() < MIN_LENGTH - ROUNDING;
    if marks.earth.is_empty() || short.is_empty() && !lines.iter().any(is_short) {
        return lines;
    }
    let key = |p: &Piece| (p.level, p.row(), p.width);
    let rows_with: HashSet<_> = lines.iter().chain(&short).filter(|p| is_short(p)).map(key).collect();
    let mut rows: BTreeMap<_, Vec<(usize, Piece)>> = BTreeMap::new();
    let first_short = lines.len();
    for (k, p) in lines.iter().chain(&short).enumerate().filter(|(_, p)| rows_with.contains(&key(p))) {
        rows.entry(key(p)).or_default().push((k, p.clone()));
    }
    let round = |p: Point| around(cell(p)).any(|c| marks.round.contains(&c));
    // What stands for the first piece of each conductor, and the pieces that are in one.
    let (mut whole, mut taken, mut chains) = (HashMap::new(), HashSet::new(), Vec::new());
    for mut row in rows.into_values() {
        row.sort_by(|a, b| a.1.from.total_cmp(&b.1.from));
        let goes_on = |a: &(usize, Piece), b: &(usize, Piece)| {
            let gap = b.1.from - a.1.to;
            gap > 0.0 && gap <= DASH_GAP + ROUNDING && a.1.color == b.1.color && !round(a.1.b()) && !round(b.1.a())
        };
        // The sign of a joint is a line of its own that the dashes may touch.
        let at_sign = |a: &(usize, Piece), b: &(usize, Piece)| {
            (b.1.from - a.1.to).abs() <= ROUNDING && a.1.color == b.1.color && marks.joints.iter().any(|j| dist(*j, b.1.a()) <= SIGN + TOUCH && (a.1.holds(*j) || b.1.holds(*j)))
        };
        let solid: Vec<Vec<(usize, Piece)>> = row.chunk_by(at_sign).map(<[(usize, Piece)]>::to_vec).collect();
        let together = |a: &Vec<(usize, Piece)>, b: &Vec<(usize, Piece)>| goes_on(&a[a.len() - 1], &b[0]);
        for c in solid.chunk_by(together).filter(|c| c.iter().flatten().any(|p| is_short(&p.1))) {
            chains.push(c.iter().map(|s| (s.iter().map(|p| p.0).collect::<Vec<_>>(), whole_of(s))).collect::<Vec<_>>());
        }
    }
    // One may be known only after the one that it goes on from.
    let mut known: Vec<Piece> = Vec::new();
    let (mut patterns, mut sections): (Vec<Pattern>, bool) = (Vec::new(), false);
    loop {
        let before = known.len();
        chains.retain(|chain| {
            let mut pieces: Vec<Piece> = chain.iter().map(|c| c.1.clone()).collect();
            // The legs of symbols at both ends tell the pattern on, the conductor ends at them.
            let legs = [leg_at(&pieces[0], false, marks), leg_at(&pieces[pieces.len() - 1], true, marks)];
            if let Some((leg, _)) = &legs[1] {
                lead_on(&mut pieces, leg, true);
            }
            let before = legs[0].as_ref().is_some_and(|(leg, _)| lead_on(&mut pieces, leg, false));
            let section = || (sections && patterns.iter().any(|p| p.fits(&pieces, marks)) && is_earth(&pieces, marks, &known)).then_some(0..pieces.len());
            let Some(part) = dash_dots(&pieces, marks, &known).or_else(section) else { return true };
            // It stands where its first dash was.
            let own = part.start.saturating_sub(usize::from(before))..(part.end - usize::from(before)).min(chain.len());
            if let Some(at) = chain[own.clone()].iter().flat_map(|c| c.0.iter().copied()).filter(|k| *k < first_short).min() {
                taken.extend(chain[own].iter().flat_map(|c| c.0.iter().copied()));
                patterns.extend(Pattern::new(&pieces[part.clone()]).filter(|_| !sections));
                let mut one = one_of(&pieces[part.clone()]);
                if let Some((_, at)) = legs[0].as_ref().filter(|_| part.start == 0) {
                    one.from = *at;
                }
                if let Some((_, at)) = legs[1].as_ref().filter(|_| part.end == pieces.len()) {
                    one.to = *at;
                }
                known.push(one);
                whole.insert(at, known[known.len() - 1].clone());
            }
            false
        });
        // The short sections come last, when the pattern is known.
        if known.len() == before {
            if sections {
                break;
            }
            sections = true;
        }
    }
    lines.into_iter().enumerate().filter_map(|(k, p)| whole.remove(&k).or_else(|| (!taken.contains(&k)).then_some(p))).collect()
}

/// The leg of a symbol that a conductor of dashes and dots leads to behind its last dot, or whose end stands for the rest of
/// a dash, and where the conductor ends at it. `up`: at the far end of the piece.
fn leg_at(end: &Piece, up: bool, marks: &Marks) -> Option<(Piece, f64)> {
    let at = if up { end.to } else { end.from };
    if end.length() > DOT_END {
        return None;
    }
    let gap = |s: &Piece| if up { s.from - at } else { at - s.to };
    let fits = |s: &&Piece| s.level == end.level && s.width == end.width && s.color == end.color && (s.at - end.at).abs() <= SKEW && s.dash.is_empty() && s.length() <= SOLID && s.paths != end.paths && (-SKEW..=DASH_GAP + ROUNDING).contains(&gap(s));
    let leg = marks.sides.iter().filter(fits).min_by(|a, b| gap(a).total_cmp(&gap(b)))?;
    let on = if up { leg.from } else { leg.to };
    let round = |v: f64| around(cell(end.point(v))).any(|c| marks.round.contains(&c));
    (!round(at) && !round(on)).then(|| (Piece { paths: Vec::new(), ..leg.clone() }, if gap(leg) <= TOUCH { at } else { on }))
}

/// Puts the leg of a symbol at the end of a row of pieces, as one with the last of them when it touches that. Whether it
/// became a piece of its own.
fn lead_on(pieces: &mut Vec<Piece>, leg: &Piece, up: bool) -> bool {
    let k = if up { pieces.len() - 1 } else { 0 };
    let end = &mut pieces[k];
    if up && leg.from - end.to <= TOUCH {
        end.to = leg.to;
        return false;
    }
    if !up && end.from - leg.to <= TOUCH {
        end.from = leg.from;
        return false;
    }
    pieces.insert(if up { k + 1 } else { 0 }, leg.clone());
    true
}

/// Protective conductors of dashes and dots are conductors before symbols are looked for: their dashes would belong to the
/// symbol drawn next to them otherwise.
pub fn mark_dash_dots(page: &mut Page) {
    let all: Vec<(usize, &Path)> = page.paths.iter().enumerate().collect();
    let widths = if page.counted_widths.is_empty() { widths(&all, &page.symbol_widths) } else { page.counted_widths.iter().copied().collect() };
    let marks = Marks { joints: page.joints.clone(), ..Marks::of(&all, &page.texts) };
    let raw: Vec<Piece> = candidates(&all).0.into_iter().filter(|p| widths.contains(&p.width) && p.dash.is_empty()).collect();
    let short = short_dots(&all, &raw, &HashSet::new(), &marks);
    let found: Vec<usize> = with_short_dots(merged(raw), short, &marks).into_iter().filter(|p| !p.dash.is_empty()).flat_map(|p| p.paths).collect();
    for k in found {
        page.paths[k].role = Role::Conductor;
    }
}

/// The lines that may be dots of protective conductors, shorter than any other piece of a conductor.
fn short_dots(all: &Paths, raw: &[Piece], without: &HashSet<usize>, marks: &Marks) -> Vec<Piece> {
    if marks.earth.is_empty() {
        return Vec::new();
    }
    let alone: HashSet<usize> = all.iter().filter(|p| p.1.segments.len() == 1 && !without.contains(&p.0)).map(|p| p.0).collect();
    candidates_from(all, DOT_SHORT).0.into_iter().filter(|p| p.length() < MIN_LENGTH - ROUNDING && p.dash.is_empty() && alone.contains(&p.paths[0]) && !raw.iter().any(|q| q.paths == p.paths)).collect()
}

/// Solid pieces that touch each other, as one.
fn whole_of(pieces: &[(usize, Piece)]) -> Piece {
    let mut whole = pieces[0].1.clone();
    whole.to = pieces[pieces.len() - 1].1.to;
    whole.paths = pieces.iter().flat_map(|p| p.1.paths.iter().copied()).collect::<BTreeSet<_>>().into_iter().collect();
    whole
}

/// The dashes of a line as one piece.
fn one_of(dashes: &[Piece]) -> Piece {
    let mut whole = dashes[0].clone();
    whole.to = dashes[dashes.len() - 1].to;
    if whole.dash.is_empty() {
        whole.dash = vec![round_to(dashes[dashes.len() / 2].length(), 2), round_to(dashes[1].from - dashes[0].to, 2)];
    }
    whole.paths = dashes.iter().flat_map(|p| p.paths.iter().copied()).collect::<BTreeSet<_>>().into_iter().collect();
    whole
}

/// Two dashes alone between two corners are one line where a dashed line goes on from both, or where they are a side of
/// an outline that nothing leads to: `pairs` says where the first of two stands in `lines`, `wholes` where the dashed
/// lines do. Their gap is no wider than those of the dashed line, and no blade of a contact ends at it.
fn round_corners(lines: Vec<Piece>, pairs: &[usize], wholes: &HashSet<usize>, marks: &Marks, open: &mut Vec<(Point, Width)>) -> Vec<Piece> {
    if pairs.is_empty() {
        return lines;
    }
    let grid = Grid::new(&lines);
    let turns = |from: &Piece, p: Point| -> Vec<usize> {
        let fits = |q: &Piece| q.level != from.level && q.width == from.width && q.color == from.color && dist(q.a(), p).min(dist(q.b(), p)) <= TOUCH;
        grid.at(p).iter().copied().filter(|k| fits(&lines[*k])).collect()
    };
    let goes_on = |dash: &Piece, p: Point, gap: f64| {
        let like = |k: &usize| wholes.contains(k) && lines[*k].dash.get(1).is_some_and(|g| gap <= g + GAP_EQUAL);
        // A single dash may reach from this corner to the next one.
        let next = |k: &usize| {
            let q = &lines[*k];
            let far = if dist(q.a(), p) <= TOUCH { q.b() } else { q.a() };
            q.length() <= DASH && turns(q, far).iter().any(like)
        };
        turns(dash, p).iter().any(|k| like(k) || next(k))
    };
    // Two sides in one piece each lead to the corners of another two dashes, and no other line meets any of them.
    let outline = |k: usize| {
        let meets = |i: usize| grid.near(&lines[i]).into_iter().filter(|j| *j != i && meeting(&lines[i], &lines[*j]).is_some()).count();
        let side = |dash: &Piece, p: Point| match turns(dash, p)[..] {
            [q] if meets(q) == 2 => Some(if dist(lines[q].a(), p) <= TOUCH { lines[q].b() } else { lines[q].a() }),
            _ => None,
        };
        let (Some(e), Some(f)) = (side(&lines[k], lines[k].a()), side(&lines[k + 1], lines[k + 1].b())) else { return false };
        let other = pairs.iter().copied().find(|m| *m != k && lines[*m].level == lines[k].level && dist(lines[*m].a(), e) <= TOUCH && dist(lines[m + 1].b(), f) <= TOUCH);
        other.is_some_and(|m| [k, k + 1, m, m + 1].into_iter().all(|i| meets(i) == 1))
    };
    let blade = |p: Point| around(cell(p)).any(|c| marks.slanted.contains(&c));
    let one = |k: &usize| {
        let (a, b) = (&lines[*k], &lines[k + 1]);
        let gap = b.from - a.to;
        !blade(a.b()) && !blade(b.a()) && (goes_on(a, a.a(), gap) && goes_on(b, b.b(), gap) || outline(*k))
    };
    let joined: HashSet<usize> = pairs.iter().copied().filter(one).collect();
    let mut out = Vec::new();
    for (k, p) in lines.iter().enumerate() {
        if joined.contains(&k) {
            let middle = p.point((p.to + lines[k + 1].from) / 2.0);
            open.retain(|o| o.0 != middle);
            out.push(one_of(&lines[k..k + 2]));
        } else if k == 0 || !joined.contains(&(k - 1)) {
            out.push(p.clone());
        }
    }
    out
}

/// Conductors drawn with a gap where another one passes through them become whole there, so that the two cross without a dot.
/// The room on both sides of the other one is the same all over such a sheet. In a line with several of these gaps one may be
/// drawn up to the other conductor from one side: it goes on beyond it, or its other part would lead to nothing.
fn over_gaps(pieces: Vec<Piece>, marks: &Marks, dots: &[(Point, usize)], widths: &BTreeSet<Width>) -> Vec<Piece> {
    let mut rows: BTreeMap<_, Vec<usize>> = BTreeMap::new();
    for (k, p) in pieces.iter().enumerate().filter(|(_, p)| p.dash.is_empty() && widths.contains(&p.width)) {
        rows.entry((p.level, p.row(), p.width, p.color)).or_default().push(k);
    }
    let grid = Grid::new(&pieces);
    let sides = Grid::new(&marks.sides);
    let bare = |p: Point| !around(cell(p)).any(|c| marks.round.contains(&c) || marks.slanted.contains(&c));
    // A single line with both ends free, as a bar, the line of a strip or the cut of a cable, shows no conductor.
    let led = |q: &Piece| [q.a(), q.b()].iter().any(|p| {
        let ends_at = |o: &Piece| !(o.level == q.level && (o.at - q.at).abs() <= TOUCH) && crate::labels::from_line(*p, o.a(), o.b()) <= TOUCH;
        !bare(*p) || grid.at(*p).iter().any(|k| ends_at(&pieces[*k])) || sides.at(*p).iter().any(|k| ends_at(&marks.sides[*k]))
    });
    // The room before and behind the one conductor that passes through the gap, where nothing else is.
    let passed = |a: &Piece, b: &Piece| {
        let middle = (a.to + b.from) / 2.0;
        let through = |q: &Piece| q.level != a.level && q.dash.is_empty() && widths.contains(&q.width) && q.from < a.at - PASS_ON && q.to > a.at + PASS_ON;
        let near = |q: &Piece| q.level != a.level && a.to - TOUCH <= q.at && q.at <= b.from + TOUCH && q.from - TOUCH <= a.at && a.at <= q.to + TOUCH;
        let steps = ((b.from - a.to) / TOUCH).ceil().max(1.0) as usize;
        let places: Vec<Point> = (0..=steps).map(|n| a.point(a.to + (b.from - a.to) * n as f64 / steps as f64)).collect();
        let there: BTreeSet<usize> = places.iter().flat_map(|p| grid.at(*p)).copied().filter(|k| near(&pieces[*k])).collect();
        let mut lines = there.iter().map(|k| &pieces[*k]);
        let first = lines.next().filter(|q| through(q))?;
        let at = first.at;
        let alone = lines.all(|q| through(q) && (q.at - at).abs() <= TOUCH);
        // Nor the side of a symbol at an end of them.
        let other = places.iter().flat_map(|p| sides.at(*p)).any(|k| near(&marks.sides[*k]) && (marks.sides[*k].at - at).abs() > TOUCH);
        let free = places.iter().all(|p| bare(*p)) && !dots.iter().any(|d| dist(d.0, a.point(middle)) <= PASS_GAP);
        (alone && !other && free).then_some(([at - a.to, b.from - at], led(first)))
    };
    // Lines in a row with gaps no wider than these, and what passes through each gap.
    type Chain = (Vec<usize>, Vec<Option<([f64; 2], bool)>>);
    let mut chains: Vec<Chain> = Vec::new();
    for mut row in rows.into_values() {
        row.sort_by(|a, b| pieces[*a].from.total_cmp(&pieces[*b].from));
        let mut chain = (vec![row[0]], Vec::new());
        for k in row.into_iter().skip(1) {
            let (a, b) = (&pieces[chain.0[chain.0.len() - 1]], &pieces[k]);
            if (TOUCH..=PASS_GAP).contains(&(b.from - a.to)) {
                chain.1.push(passed(a, b));
                chain.0.push(k);
            } else {
                chains.push(std::mem::replace(&mut chain, (vec![k], Vec::new())));
            }
        }
        chains.push(chain);
    }
    // A dashed line has gaps elsewhere too.
    chains.retain(|c| !c.1.is_empty() && c.1.iter().all(Option::is_some) && (c.1.len() > 1 || c.1.iter().flatten().all(|g| g.1)));
    let even = |g: &[f64; 2]| g[0] > TOUCH && (g[0] - g[1]).abs() <= PASS_EQUAL;
    let all: Vec<[f64; 2]> = chains.iter().flat_map(|c| &c.1).flatten().map(|g| g.0).filter(|g| even(g)).collect();
    let Some(room) = median(all.iter().map(|g| (g[0] + g[1]) / 2.0).collect()) else { return pieces };
    let usual = |g: &[f64; 2]| g.iter().all(|r| (r - room).abs() <= PASS_EQUAL);
    if all.iter().filter(|g| usual(g)).count() < PASSES {
        return pieces;
    }
    let mut gone = HashSet::new();
    let mut whole: HashMap<usize, Piece> = HashMap::new();
    for (chain, gaps) in &chains {
        let several = gaps.iter().flatten().filter(|g| usual(&g.0)).count() >= PASSES_IN_ROW;
        let mut first = chain[0];
        for (k, (gap, _)) in chain[1..].iter().zip(gaps.iter().flatten()) {
            if usual(gap) || several && gap.iter().any(|r| (r - room).abs() <= 1.5 * PASS_EQUAL) {
                let long = whole.entry(first).or_insert_with(|| pieces[first].clone());
                long.to = pieces[*k].to;
                long.paths.extend(&pieces[*k].paths);
                gone.insert(*k);
            } else {
                first = *k;
            }
        }
    }
    pieces.into_iter().enumerate().filter(|(k, _)| !gone.contains(k)).map(|(k, p)| whole.remove(&k).unwrap_or(p)).collect()
}

/// Conductors drawn as single dashes, each a path of its own, as one piece. Where something stands in a gap it is
/// none. Pieces that are no dashes for sure stay apart, with their gaps in `open`.
fn dashed(pieces: Vec<Piece>, marks: &Marks, open: &mut Vec<(Point, Width)>) -> Vec<Piece> {
    let grid = Grid::new(&pieces);
    let all = pieces.clone();
    // Those of symbols are no longer among the pieces.
    let sides = Grid::new(&marks.sides);
    let filled = |a: &Piece, b: &Piece| {
        let ends = [a.b(), b.a()];
        // The two sides of a box, as of a terminal, or of another symbol.
        let holds = |q: &Piece, p: Point| q.level != a.level && q.holds(p);
        let side = |p: Point| around(cell(p)).any(|c| marks.slanted.contains(&c)) || grid.at(p).iter().any(|k| holds(&all[*k], p)) || sides.at(p).iter().any(|k| holds(&marks.sides[*k], p));
        ends.into_iter().any(|p| around(cell(p)).any(|c| marks.round.contains(&c))) || b.from - a.to > 2.0 * TOUCH && ends.into_iter().all(side)
    };
    let mut order = Vec::new();
    let mut rows: HashMap<_, Vec<Piece>> = HashMap::new();
    for p in pieces {
        let key = (p.level, p.row(), p.width);
        rows.entry(key).or_insert_with(|| {
            order.push(key);
            Vec::new()
        })
        .push(p);
    }
    let mut out = Vec::new();
    let (mut pairs, mut wholes) = (Vec::new(), HashSet::new());
    for key in order {
        let mut row = rows.remove(&key).unwrap_or_default();
        row.sort_by(|a, b| a.from.total_cmp(&b.from));
        // Between the parts of a symbol that a dashed line joins there may be two at a time.
        let equal = row.len() > DASHES && row.iter().all(|p| p.length() <= DASH && (p.length() - row[0].length()).abs() <= DASH_EQUAL);
        let least = if equal { 2 } else { DASHES };
        // Another line begins where this dash ends: round a corner or straight on.
        let goes_on = |dash: &Piece, p: Point| {
            let other = |q: &Piece| q.level != dash.level || q.from != dash.from || q.to != dash.to;
            grid.at(p).iter().map(|k| &all[*k]).any(|q| other(q) && [q.a(), q.b()].iter().any(|e| dist(*e, p) <= TOUCH))
        };
        let mut chain: Vec<Piece> = Vec::new();
        let mut finish = |chain: Vec<Piece>| {
            let mut part = if chain.len() < least { 0..0 } else { sure_dashes(&chain, least).or_else(|| dash_dots(&chain, marks, &[])).unwrap_or(0..0) };
            // Two alone with a line at both outer ends are as well the ends of two conductors at an open contact or a capacitor.
            // Only all lines together show whether a dashed one goes on round the corners.
            if part.len() == 2 && goes_on(&chain[part.start], chain[part.start].a()) && goes_on(&chain[part.end - 1], chain[part.end - 1].b()) {
                pairs.push(out.len() + part.start);
                part = 0..0;
            }
            if chain.len() >= least {
                let gaps = chain.windows(2).enumerate().filter(|(k, _)| !(part.contains(k) && part.contains(&(k + 1))));
                open.extend(gaps.map(|(_, w)| (w[0].point((w[0].to + w[1].from) / 2.0), w[0].width)));
            }
            if !part.is_empty() {
                if part.len() >= DASHES {
                    wholes.insert(out.len());
                }
                out.push(one_of(&chain[part.clone()]));
            }
            out.extend(chain.into_iter().enumerate().filter(|(k, _)| !part.contains(k)).map(|p| p.1));
        };
        for p in row {
            if chain.last().is_some_and(|l| !(p.from - l.to > 0.0 && p.from - l.to <= DASH_GAP + 0.005) || p.color != l.color || filled(l, &p)) {
                finish(std::mem::take(&mut chain));
            }
            chain.push(p);
        }
        finish(chain);
    }
    round_corners(out, &pairs, &wholes, marks, open)
}

/// Where two pieces touch or cross.
fn meeting(s: &Piece, t: &Piece) -> Option<Point> {
    if s.level == t.level {
        if (s.at - t.at).abs() > TOUCH {
            return None;
        }
        return [s.a(), s.b()].into_iter().find(|p| dist(*p, t.a()) <= TOUCH || dist(*p, t.b()) <= TOUCH);
    }
    let (h, v) = if s.level { (s, t) } else { (t, s) };
    (h.from - TOUCH <= v.at && v.at <= h.to + TOUCH && v.from - TOUCH <= h.at && h.at <= v.to + TOUCH).then_some([v.at, h.at])
}

/// Groups of the things `0..n` joined with each other. The first of a group stands for it.
pub struct Union(openecraft_import::union::Union<usize>);

impl Union {
    pub fn new(n: usize) -> Union {
        let mut out = openecraft_import::union::Union::default();
        // Entered in this order, the set of each thing has its own number.
        (0..n).for_each(|k| assert_eq!(out.root(k), k));
        Union(out)
    }

    pub fn find(&mut self, k: usize) -> usize {
        self.0.root(k)
    }

    /// The later group goes into the earlier one, so that its first thing stays.
    pub fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.find(a), self.find(b));
        self.0.join(a.max(b), a.min(b));
    }
}

type Meetings = Vec<Vec<(usize, Point)>>;

/// Takes away pieces of `ids` with a loose end until none is left; `held` says which ends something
/// else holds, `counts` which others do.
fn trimmed(ids: &[usize], pieces: &[Piece], meet: &Meetings, held: &[[bool; 2]], fixed: impl Fn(usize) -> bool, counts: impl Fn(usize, usize) -> bool) -> BTreeSet<usize> {
    let mut live: BTreeSet<usize> = ids.iter().copied().collect();
    // Only what met the pieces taken away can have a loose end after them.
    let mut beside = live.clone();
    loop {
        let loose: Vec<usize> = beside
            .iter()
            .copied()
            .filter(|&i| !fixed(i))
            .filter(|&i| [pieces[i].a(), pieces[i].b()].into_iter().enumerate().any(|(m, end)| !held[i][m] && !meet[i].iter().any(|(j, p)| live.contains(j) && counts(i, *j) && dist(end, *p) <= TOUCH)))
            .collect();
        if loose.is_empty() {
            return live;
        }
        for i in &loose {
            live.remove(i);
        }
        beside = loose.iter().flat_map(|i| &meet[*i]).map(|m| m.0).filter(|j| live.contains(j)).collect();
    }
}

/// A connected part of `live` only looks like meshes as its lines are drawn twice, on top of each other: with each way
/// from corner to corner counted once there is no closed one.
fn encloses_nothing(ids: &[usize], live: &BTreeSet<usize>, pieces: &[Piece], meet: &Meetings) -> bool {
    if ids.iter().all(|i| pieces[*i].length() < TWICE) {
        return false;
    }
    let place = |p: Point| ((p[0] / CELL).floor() as i64, (p[1] / CELL).floor() as i64);
    let mut corners: Vec<Point> = Vec::new();
    let mut near: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    let mut by_cell: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for &i in ids {
        for p in [pieces[i].a(), pieces[i].b()].into_iter().chain(meet[i].iter().filter(|(j, _)| live.contains(j)).map(|m| m.1)) {
            if !around(cell(p)).filter_map(|c| near.get(&c)).flatten().any(|k| dist(corners[*k], p) <= TOUCH) {
                near.entry(cell(p)).or_default().push(corners.len());
                by_cell.entry(place(p)).or_default().push(corners.len());
                corners.push(p);
            }
        }
    }
    let mut ways: HashSet<(usize, usize)> = HashSet::new();
    for piece in ids.iter().map(|i| &pieces[*i]) {
        let mut on: Vec<usize> = Grid::cells(piece).filter_map(|c| by_cell.get(&c)).flatten().copied().filter(|k| piece.holds(corners[*k])).collect();
        on.sort_by(|a, b| piece.along(corners[*a]).0.total_cmp(&piece.along(corners[*b]).0));
        ways.extend(on.windows(2).map(|w| (w[0].min(w[1]), w[0].max(w[1]))));
    }
    ways.len() < corners.len()
}

/// The connected parts of `live` that enclose at least two meshes: tables, title blocks, frames.
fn meshes(live: &BTreeSet<usize>, pieces: &[Piece], meet: &Meetings) -> Vec<Vec<usize>> {
    let mut union = Union::new(pieces.len());
    for &i in live {
        for (j, _) in meet[i].iter().filter(|(j, _)| live.contains(j)) {
            union.join(i, *j);
        }
    }
    let mut parts: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for &i in live {
        parts.entry(union.find(i)).or_default().push(i);
    }
    parts.into_values().filter(|ids| {
        if ids.len() < 4 {
            return false;
        }
        let on = |i: usize| -> HashSet<(i64, i64)> { [pieces[i].a(), pieces[i].b()].into_iter().chain(meet[i].iter().filter(|(j, _)| live.contains(j)).map(|m| m.1)).map(cell).collect() };
        let points: Vec<_> = ids.iter().map(|i| on(*i)).collect();
        let corners: HashSet<_> = points.iter().flatten().collect();
        let edges: usize = points.iter().map(|p| p.len() - 1).sum();
        edges + 1 >= corners.len() + 2 && !encloses_nothing(ids, live, pieces, meet)
    }).collect()
}

/// Which ways the pieces go on from a place: left, right, up and down.
fn ways(at: Point, pieces: &[Piece], grid: &Grid, counts: impl Fn(usize) -> bool) -> [bool; 4] {
    let mut out = [false; 4];
    for p in grid.at(at).iter().filter(|k| pieces[**k].holds(at) && counts(**k)).map(|k| &pieces[*k]) {
        let (q, k) = (p.along(at).0, if p.level { 0 } else { 2 });
        out[k] |= q - p.from > TOUCH;
        out[k + 1] |= p.to - q > TOUCH;
    }
    out
}

/// Lines go on from a place to all sides and no dot joins them there.
fn crossing(at: Point, pieces: &[Piece], grid: &Grid, dots: &[(Point, usize)]) -> bool {
    ways(at, pieces, grid, |_| true) == [true; 4] && !dots.iter().any(|d| dist(d.0, at) <= TOUCH)
}

/// Conductors drawn in pieces from one crossing to the next enclose areas too. The lines of a table end at its corners;
/// where lines go on to all sides and only a corner is left in `live`, conductors cross: none holds the other there, and
/// what has a loose end then goes.
fn without_crossings(mut live: BTreeSet<usize>, pieces: &[Piece], meet: &mut Meetings, held: &[[bool; 2]], dots: &[(Point, usize)]) -> BTreeSet<usize> {
    let grid = Grid::new(pieces);
    let mut known: HashSet<(i64, i64)> = HashSet::new();
    // Where lines went, only the ends on them can be new corners.
    let mut changed: BTreeSet<usize> = live.clone();
    loop {
        let corner = |at: Point| {
            let [left, right, up, down] = ways(at, pieces, &grid, |k| live.contains(&k));
            left != right && up != down
        };
        let here: HashSet<(i64, i64)> = changed.intersection(&live).flat_map(|i| [pieces[*i].a(), pieces[*i].b()]).filter(|p| !known.contains(&cell(*p)) && corner(*p) && crossing(*p, pieces, &grid, dots)).map(cell).collect();
        if here.is_empty() {
            return live;
        }
        for &i in &live {
            meet[i].retain(|(j, p)| pieces[i].level == pieces[*j].level || !around(cell(*p)).any(|c| here.contains(&c)));
        }
        known.extend(here);
        let left = trimmed(&live.iter().copied().collect::<Vec<_>>(), pieces, meet, held, |_| false, |_, _| true);
        changed = live.difference(&left).map(|i| &pieces[*i]).flat_map(|p| grid.near(p).into_iter().filter(|j| p.holds(pieces[*j].a()) || p.holds(pieces[*j].b()))).collect();
        live = left;
    }
}

/// The paths of tables, title blocks and frames drawn as wide as conductors: lines without a loose
/// end. Where they have several colours, thin lines held only by those of another colour are
/// conductors ending on a box.
fn tables(pieces: &[Piece], all: &[Piece], dots: &[(Point, usize)]) -> Vec<Vec<usize>> {
    let grid = Grid::new(pieces);
    let mut meet: Meetings = vec![Vec::new(); pieces.len()];
    for (i, p) in pieces.iter().enumerate() {
        for j in grid.near(p).into_iter().filter(|j| *j > i) {
            if let Some(at) = meeting(p, &pieces[j]) {
                meet[i].push((j, at));
                meet[j].push((i, at));
            }
        }
    }
    let own: HashSet<Width> = pieces.iter().map(|p| p.width).collect();
    let others: Vec<Piece> = all.iter().filter(|p| !own.contains(&p.width)).cloned().collect();
    let grid = Grid::new(&others);
    let held: Vec<[bool; 2]> = pieces.iter().map(|p| [p.a(), p.b()].map(|e| grid.at(e).iter().any(|k| others[*k].holds(e)))).collect();
    let every: Vec<usize> = (0..pieces.len()).collect();
    let live = trimmed(&every, pieces, &meet, &held, |_| false, |_, _| true);
    let live = without_crossings(live, pieces, &mut meet, &held, dots);
    // All connected parts, those with a single mesh too: one in several colours may fall apart.
    let mut union = Union::new(pieces.len());
    for &i in &live {
        for (j, _) in meet[i].iter().filter(|(j, _)| live.contains(j)) {
            union.join(i, *j);
        }
    }
    let mut parts: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    for &i in &live {
        parts.entry(union.find(i)).or_default().insert(i);
    }
    let mut out = Vec::new();
    for ids in parts.into_values() {
        let first = pieces[ids.first().copied().unwrap_or_default()].color;
        if ids.iter().all(|i| pieces[*i].color == first) {
            out.extend(meshes(&ids, pieces, &meet));
            continue;
        }
        let thin = ids.iter().map(|i| pieces[*i].width).min().unwrap_or(0);
        let thick = ids.iter().map(|i| pieces[*i].width).max().unwrap_or(0);
        let rest = if thin >= thick - 1 { ids } else { trimmed(&ids.into_iter().collect::<Vec<_>>(), pieces, &meet, &held, |i| pieces[i].width > thin + 1, |i, j| pieces[i].color == pieces[j].color) };
        out.extend(meshes(&rest, pieces, &meet));
    }
    out.into_iter().map(|ids| ids.into_iter().flat_map(|i| pieces[i].paths.iter().copied()).collect()).collect()
}

/// Conductors that enclose areas, as a bus between terminals does, have dots where they join; the lines of a table end at
/// each other without. A few joints without a dot are left to conductors.
fn joined_by_dots(part: &[Piece], dots: &[(Point, usize)]) -> bool {
    let dots: Vec<Point> = dots.iter().map(|d| d.0).filter(|d| part.iter().any(|p| p.holds(*d))).collect();
    if dots.is_empty() {
        return false;
    }
    let grid = Grid::new(part);
    // The joints with and without a dot.
    let mut joints: [Vec<Point>; 2] = Default::default();
    for end in part.iter().flat_map(|p| [p.a(), p.b()]) {
        let mut ways = HashSet::new();
        for p in grid.at(end).iter().map(|k| &part[*k]).filter(|p| p.holds(end)) {
            let at = p.along(end).0;
            ways.extend([(at > p.from + TOUCH).then_some((p.level, false)), (at < p.to - TOUCH).then_some((p.level, true))].into_iter().flatten());
        }
        let list = &mut joints[usize::from(!dots.iter().any(|d| dist(*d, end) <= TOUCH))];
        if ways.len() >= 3 && list.iter().all(|p| dist(*p, end) > TOUCH) {
            list.push(end);
        }
    }
    let [with, without] = joints.map(|l| l.len());
    with > 0 && without * DOTTED <= with
}

/// The closed rectangle a path draws with four lines.
pub fn rectangle(p: &Path) -> Option<Rect> {
    let r = p.bounds()?;
    let [Segment::Line(a, _), Segment::Line(..), Segment::Line(..), Segment::Line(_, b)] = p.segments[..] else { return None };
    let corner = |p: Point| (0..2).all(|k| (p[k] - r[k]).abs().min((p[k] - r[k + 2]).abs()) <= SKEW);
    let sides = p.segments.iter().filter_map(Segment::ends);
    (upright(&p.segments) && dist(a, b) <= TOUCH && sides.clone().all(|(a, b)| corner(a) && corner(b) && dist(a, b) > TOUCH)).then_some(r)
}

/// How many boxes in a row make a list, alone and with others beside each.
const LIST_LONG: usize = 6;
const LIST: usize = 4;
/// How many lines from side to side of a rectangle make it a table, two at least in each direction.
const RULED: usize = 6;

/// The line goes from one side of the rectangle to the other and ends there.
fn divides(p: &Piece, r: Rect) -> bool {
    let k = usize::from(!p.level);
    (p.from - r[k]).abs() <= TOUCH && (p.to - r[k + 2]).abs() <= TOUCH && r[1 - k] + TOUCH < p.at && p.at < r[3 - k] - TOUCH
}

/// The paths of the lines that make a table of a rectangle drawn at once: they go from side to side of it and only cross each
/// other, so nothing but the rectangle closes the cells. No dot is on any of them.
fn ruled(pieces: &[Piece], all: &Paths, dots: &[(Point, usize)]) -> Vec<Vec<usize>> {
    let mut spans: HashMap<(bool, (i64, i64)), Vec<&Piece>> = HashMap::new();
    for p in pieces.iter().filter(|p| p.dash.is_empty()) {
        spans.entry((p.level, cell([p.from, p.to]))).or_default().push(p);
    }
    let boxes = all.iter().filter(|(_, p)| !p.form).filter_map(|(_, p)| if let [Segment::Rect(..)] = p.segments[..] { p.bounds() } else { rectangle(p) });
    boxes.filter_map(|r| {
        let of = |level: bool| -> Vec<&Piece> {
            let k = usize::from(!level);
            around(cell([r[k], r[k + 2]])).filter_map(|c| spans.get(&(level, c))).flatten().copied().filter(|p| divides(p, r)).collect()
        };
        let (rows, columns) = (of(true), of(false));
        let on = || rows.iter().chain(&columns);
        let table = rows.len().min(columns.len()) > 1 && rows.len() + columns.len() >= RULED && !on().any(|p| dots.iter().any(|d| p.holds(d.0)));
        table.then(|| on().flat_map(|p| p.paths.iter().copied()).collect())
    }).collect()
}

/// The paths of each row of cells, as the terminals of a strip or of a device: `CELLS` lines or more lead from one line to
/// another one as long, and both are closed at their ends. Some programs draw each of them a pen width short of the next,
/// where conductors that lead on from a cell meet its side as well. `other`: lines that no symbol has.
/// The `form` alone makes no row: conductors may lead from one side of it to the other.
/// A side may be drawn in pieces one after the other; a line between the sides may not, for a conductor through a symbol is.
fn rows_of_cells(pieces: &[Piece], other: impl Fn(&Piece) -> bool, form: impl Fn(&Piece) -> bool) -> Vec<Vec<usize>> {
    let drawn = pieces.len();
    let (whole, parts) = end_to_end(pieces);
    let pieces = &[pieces, &whole[..]].concat()[..];
    let reach = |p: &Piece| TOUCH + p.width as f64 / 1000.0;
    let mut at: BTreeMap<(bool, i64), Vec<usize>> = BTreeMap::new();
    for (k, p) in pieces.iter().enumerate().filter(|p| p.1.dash.is_empty()) {
        at.entry((p.level, p.at.floor() as i64)).or_default().push(k);
    }
    let beside = |level: bool, v: f64, r: f64| -> Vec<usize> { (-1..=1).filter_map(|d| at.get(&(level, v.floor() as i64 + d))).flatten().copied().filter(|k| (pieces[*k].at - v).abs() <= r).collect() };
    let alike = |a: &Piece, b: &Piece, r: f64| (a.from - b.from).abs() <= r && (a.to - b.to).abs() <= r;
    let mut begun: HashMap<(bool, i64), Vec<usize>> = HashMap::new();
    for (k, p) in pieces.iter().enumerate() {
        begun.entry((p.level, p.from.floor() as i64)).or_default().push(k);
    }
    let mut between: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
    for (k, p) in pieces.iter().enumerate().take(drawn).filter(|p| p.1.dash.is_empty() && other(p.1)) {
        let [first, last] = [p.from, p.to].map(|end| beside(!p.level, end, reach(p)).into_iter().filter(|s| pieces[*s].from + TOUCH < p.at && p.at < pieces[*s].to - TOUCH).collect::<Vec<_>>());
        for a in first {
            for b in last.iter().filter(|b| **b != a && alike(&pieces[a], &pieces[**b], reach(p))) {
                between.entry((a.min(*b), a.max(*b))).or_default().push(k);
            }
        }
    }
    // Where the lines begin and end, with their other end and their place: a heap of short lines has thousands of rows.
    let mut tips: BTreeMap<(bool, i64), Vec<[f64; 3]>> = BTreeMap::new();
    for p in pieces.iter().filter(|p| p.dash.is_empty()) {
        tips.entry((p.level, p.from.floor() as i64)).or_default().push([p.from, p.to, p.at]);
        tips.entry((p.level, p.to.floor() as i64)).or_default().push([p.to, p.from, p.at]);
    }
    let mut out = Vec::new();
    for ((a, b), cells) in between.into_iter().filter(|n| n.1.len() >= CELLS && !(form(&pieces[n.0 .0]) && form(&pieces[n.0 .1]))) {
        let (p, r) = (&pieces[a], reach(&pieces[a]));
        let (from, to) = (p.at.min(pieces[b].at), p.at.max(pieces[b].at));
        let ends = [p.from, p.to].map(|v| beside(!p.level, v, r).into_iter().filter(|k| pieces[*k].from <= from + r && pieces[*k].to >= to - r).collect::<Vec<_>>());
        // Rails from one side of the form to the other are not closed by it.
        if ends.iter().any(Vec::is_empty) || ends.iter().flatten().all(|k| form(&pieces[*k])) {
            continue;
        }
        // Conductors from the box of one symbol to that of another one: both are closed beyond these lines too.
        let boxed = |k: usize, other_side: f64| {
            let a = &pieces[k];
            let out = |c: &Piece| (c.at - a.at) * (a.at - other_side) > 0.0 && (c.at - a.at).abs() > TOUCH;
            let closed = |c: &Piece| [a.from, a.to].iter().all(|v| beside(!a.level, *v, r).iter().any(|k| pieces[*k].from <= a.at.min(c.at) + r && pieces[*k].to >= a.at.max(c.at) - r));
            let mut like = ((a.from - r).floor() as i64..=(a.from + r).floor() as i64).filter_map(|v| begun.get(&(a.level, v))).flatten().map(|k| &pieces[*k]).filter(|c| alike(a, c, r));
            !other(a) && like.any(|c| out(c) && !other(c) && closed(c))
        };
        if boxed(a, pieces[b].at) && boxed(b, p.at) {
            continue;
        }
        // A line that begins at a side of a cell ends within the row; one that leads out of it is a branch of a conductor.
        let sides: Vec<f64> = cells.iter().map(|k| pieces[*k].at).chain([p.from, p.to]).collect();
        let on = |v: f64| sides.iter().any(|s| (s - v).abs() <= r);
        let begin = |v: f64| tips.range((p.level, (v - r).floor() as i64)..=(p.level, (v + r).floor() as i64)).flat_map(|t| t.1).filter(move |t| (t[0] - v).abs() <= r);
        if cells.iter().flat_map(|k| begin(pieces[*k].at)).any(|[_, end, at]| from + r < *at && *at < to - r && !on(*end)) {
            continue;
        }
        // A longer line at the end is of something else, a line from end to end divides the cells.
        let own = ends.into_iter().flatten().filter(|k| (pieces[*k].from - from).abs() <= r && (pieces[*k].to - to).abs() <= r);
        let amid: Vec<usize> = at.range((p.level, from.floor() as i64)..=(p.level, to.floor() as i64)).flat_map(|a| a.1).copied().filter(|k| from + TOUCH < pieces[*k].at && pieces[*k].at < to - TOUCH).collect();
        let across = amid.iter().copied().filter(|k| alike(p, &pieces[*k], r));
        // The body of a strip, a box that stands out at both ends of the row, joins the terminals no more than the cells do.
        let through: Vec<usize> = amid.iter().copied().filter(|k| !parts.contains(k) && pieces[*k].from <= p.from + r && pieces[*k].to >= p.to - r).collect();
        let closed = |k: usize, j: usize| {
            let (s, t) = (&pieces[k], &pieces[j]);
            let (low, high) = (s.at.min(t.at), s.at.max(t.at));
            high - low > TOUCH && alike(s, t, r) && [s.from, s.to].iter().all(|v| beside(!s.level, *v, r).iter().any(|c| (pieces[*c].from - low).abs() <= r && (pieces[*c].to - high).abs() <= r))
        };
        let body: Vec<usize> = through.iter().copied().filter(|k| through.iter().any(|j| closed(*k, *j))).collect();
        out.push([a, b].into_iter().chain(cells).chain(own).chain(across).chain(body).flat_map(|k| pieces[k].paths.iter().copied()).collect());
    }
    out
}

/// Solid lines drawn in several pieces that each begin where the one before ends, as one, and the places of these pieces.
fn end_to_end(pieces: &[Piece]) -> (Vec<Piece>, HashSet<usize>) {
    let row = |k: usize| (pieces[k].level, pieces[k].row(), pieces[k].width);
    let mut order: Vec<usize> = (0..pieces.len()).filter(|k| pieces[*k].dash.is_empty()).collect();
    order.sort_by(|a, b| row(*a).cmp(&row(*b)).then(pieces[*a].from.total_cmp(&pieces[*b].from)));
    let mut lines: Vec<(Piece, Vec<usize>)> = Vec::new();
    for k in order {
        let p = &pieces[k];
        match lines.last_mut() {
            Some((l, of)) if row(of[0]) == row(k) && p.from <= l.to + TOUCH => {
                l.to = l.to.max(p.to);
                l.paths.extend(&p.paths);
                of.push(k);
            }
            _ => lines.push((p.clone(), vec![k])),
        }
    }
    lines.retain(|l| l.1.len() > 1);
    let parts = lines.iter().flat_map(|l| l.1.iter().copied()).collect();
    (lines.into_iter().map(|l| l.0).collect(), parts)
}

/// The pieces that make a closed rectangle four by four.
fn boxes(pieces: &[Piece]) -> HashSet<usize> {
    rings(pieces).into_iter().flatten().collect()
}

fn rings(pieces: &[Piece]) -> Vec<[usize; 4]> {
    let level: Vec<usize> = (0..pieces.len()).filter(|k| pieces[*k].level).collect();
    let near = |a: f64, b: f64| (a - b).abs() <= TOUCH;
    // The upright ones by their place: a page of hatches has thousands of pairs of level lines.
    let place = |v: f64| (v / TOUCH).round() as i64;
    let mut steep: HashMap<i64, Vec<usize>> = HashMap::new();
    for k in (0..pieces.len()).filter(|k| !pieces[*k].level) {
        steep.entry(place(pieces[k].at)).or_default().push(k);
    }
    // The level ones by where they begin and end, as two sides of a box do so at the same places.
    let mut spans: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for &k in &level {
        spans.entry((place(pieces[k].from), place(pieces[k].to))).or_default().push(k);
    }
    let mut out = Vec::new();
    for &i in &level {
        let mut like: Vec<usize> = around((place(pieces[i].from), place(pieces[i].to))).filter_map(|s| spans.get(&s)).flatten().copied().filter(|j| *j > i).collect();
        like.sort_unstable();
        for j in like {
            let (p, q) = (&pieces[i], &pieces[j]);
            if !near(p.from, q.from) || !near(p.to, q.to) || (p.at - q.at).abs() < 1.0 {
                continue;
            }
            let (top, bottom) = (p.at.min(q.at), p.at.max(q.at));
            let side = |x: f64| (-1..=1).filter_map(|d| steep.get(&(place(x) + d))).flatten().copied().filter(|k| near(pieces[*k].at, x) && near(pieces[*k].from, top) && near(pieces[*k].to, bottom)).min();
            if let (Some(l), Some(r)) = (side(p.from), side(p.to)) {
                out.push([i, j, l, r]);
            }
        }
    }
    out
}

/// Three or more parallel lines from the same place to the same place, each closer to the next one than their width: one
/// thick line, as some programs draw a cable or a bar. Its cores would all be joined at it.
fn side_by_side(pieces: &[Piece]) -> BTreeSet<usize> {
    let mut order: Vec<usize> = (0..pieces.len()).collect();
    order.sort_by(|a, b| pieces[*a].at.total_cmp(&pieces[*b].at));
    let mut like: BTreeMap<(bool, Width), Vec<usize>> = BTreeMap::new();
    for k in order {
        like.entry((pieces[k].level, pieces[k].width)).or_default().push(k);
    }
    let mut out = BTreeSet::new();
    for ((_, width), group) in like {
        let most = BESIDE * width as f64 / 1000.0;
        for (n, &first) in group.iter().enumerate() {
            let (p, mut row) = (&pieces[first], vec![first]);
            for &k in &group[n + 1..] {
                let (q, last) = (&pieces[k], pieces[row[row.len() - 1]].at);
                if q.at - last > most {
                    break;
                }
                if q.at - last > SKEW && (q.from - p.from).abs() <= TOUCH && (q.to - p.to).abs() <= TOUCH {
                    row.push(k);
                }
            }
            if row.len() >= THICK {
                out.extend(row);
            }
        }
    }
    out
}

/// Lines that leave their row for a small detour and go on in it, with nothing in the row between that they go round: the
/// heater of an overload relay or a heating resistor, not a conductor. The pieces of each and where it begins.
fn heaters(pieces: &[Piece], dots: &[(Point, usize)]) -> Vec<(Point, Vec<usize>)> {
    let lines = whole_lines(pieces);
    let whole: Vec<Piece> = lines.iter().map(|l| l.0.clone()).collect();
    let grid = Grid::new(&whole);
    let mut out = Vec::new();
    for (first, row) in whole.iter().enumerate() {
        let (mut line, mut at, mut way) = (first, row.b(), Vec::new());
        while way.len() <= HEATER_LINES {
            let here: Vec<usize> = grid.at(at).iter().copied().filter(|k| whole[*k].holds(at)).collect();
            // A plain corner of this line and the next one.
            let next = match here[..] {
                [a, b] if a == line => b,
                [a, b] if b == line => a,
                _ => break,
            };
            let n = &whole[next];
            if n.level == whole[line].level || dots.iter().any(|d| dist(d.0, at) <= TOUCH) {
                break;
            }
            let to = if dist(n.a(), at) <= TOUCH {
                n.b()
            } else if dist(n.b(), at) <= TOUCH {
                n.a()
            } else {
                break;
            };
            let (along, beside) = row.along(to);
            let back = row.along(at).0;
            if n.level == row.level && (n.at - row.at).abs() <= TOUCH && way.len() >= 3 {
                let round = |k: &usize| {
                    let o = &whole[*k];
                    o.level != row.level && !way.contains(k) && row.to + TOUCH < o.at && o.at < back - TOUCH && o.holds(row.point(o.at))
                };
                // A branch from the detour, or another line across it.
                let branch = || way.iter().any(|w| {
                    let n = &whole[*w];
                    grid.near(n).into_iter().filter(|k| *k != first && *k != next && !way.contains(k)).any(|k| whole[k].level != n.level && n.holds(n.point(whole[k].at)) && whole[k].holds(n.point(whole[k].at)))
                });
                let between = Piece { from: row.to, to: back.max(row.to), ..row.clone() };
                if along > back && HEATER.contains(&(back - row.to)) && !grid.near(&between).iter().any(round) && !branch() {
                    out.push((row.b(), way.iter().flat_map(|k| lines[*k].1.iter().copied()).collect()));
                }
                break;
            }
            if (beside - row.at).abs() > HEATER_BESIDE || along < row.to - TOUCH || along - row.to > *HEATER.end() {
                break;
            }
            way.push(next);
            (line, at) = (next, to);
        }
    }
    out
}

/// The paths of a heater that is a device: solid lines of their own, and at both of its ends the line it is in goes on for
/// a while. Between the steps of a resistor, at a lever and in an outline it does not.
fn heater_alone(pieces: &[Piece], step: &[usize]) -> Option<Vec<usize>> {
    let paths: BTreeSet<usize> = step.iter().flat_map(|k| pieces[*k].paths.iter().copied()).collect();
    let others = || pieces.iter().enumerate().filter(|(k, _)| !step.contains(k)).map(|p| p.1);
    if step.iter().any(|k| !pieces[*k].dash.is_empty()) || others().any(|p| p.paths.iter().any(|i| paths.contains(i))) {
        return None;
    }
    let corners: Vec<Point> = step.iter().flat_map(|k| [pieces[*k].a(), pieces[*k].b()]).collect();
    let mut sides: Vec<&Piece> = others().filter(|p| [p.a(), p.b()].iter().any(|e| corners.iter().any(|c| dist(*e, *c) <= TOUCH))).collect();
    sides.dedup_by(|a, b| a.level == b.level && (a.from - b.from).abs() <= TOUCH && (a.at - b.at).abs() <= TOUCH);
    let [a, b] = sides[..] else { return None };
    let leads = |p: &Piece| p.dash.is_empty() && p.to - p.from >= HEATER_LEG;
    (a.level == b.level && (a.at - b.at).abs() <= TOUCH && leads(a) && leads(b)).then(|| paths.into_iter().collect())
}

/// A short line is the leg of a symbol: in its own colour a circle, an arc or the middle of a short bar is drawn at `end`.
fn leads_to_symbol(p: &Piece, end: Point, by_id: &HashMap<usize, &Path>) -> bool {
    let (along, _) = p.along(end);
    let bar = |a: Point, b: Point| {
        let ((u, v), (x, y)) = (p.along(a), p.along(b));
        (u - x).abs() <= SKEW && (u - along).abs() <= TOUCH && ((v + y) / 2.0 - p.at).abs() <= TOUCH && (TOUCH..=LEG_BAR).contains(&(v - y).abs())
    };
    p.length() <= OVERLAP && by_id.iter().filter(|(i, q)| !p.paths.contains(i) && q.fill.is_none() && q.stroke.as_ref().is_some_and(|s| s.color == p.color)).any(|(_, q)| match q.segments[..] {
        [Segment::Line(a, b)] => bar(a, b),
        _ => q.segments.iter().all(|s| matches!(s, Segment::Circle { .. } | Segment::Arc { .. } | Segment::Bezier(_))) && crate::symbols::all_stretches(q).into_iter().any(|(a, b)| crate::labels::from_line(end, a, b) <= TOUCH),
    })
}

/// One line goes on in the other: two single straight ones that overlap a little at their ends, as the leg of a symbol and
/// its conductor. They look the same, or one of them leads to a symbol. A third one that ends there may belong to either.
/// They overlap farther as the core of a cable, where one of them ends at the line of the cable with the stroke that marks
/// the core: one of the `marks`.
fn goes_on_in(s: &Piece, t: &Piece, pieces: &[Piece], by_id: &HashMap<usize, &Path>, tips: &Tips, marks: &[Point]) -> bool {
    let single = |p: &Piece| matches!(p.paths[..], [q] if by_id.get(&q).is_some_and(|q| q.segments.len() == 1));
    let (from, to) = (t.from, s.to);
    let over = |e: Point| {
        let (along, across) = s.along(e);
        (across - s.at).abs() <= TOUCH && from - TOUCH <= along && along <= to + TOUCH
    };
    // Some programs draw many lines as one path: no other one of them begins, turns or ends there.
    let alone = |p: &Piece| matches!(p.paths[..], [q] if by_id.get(&q).is_some_and(|q| q.segments.iter().filter_map(Segment::ends).filter(|e| over(e.0) || over(e.1)).count() == 1));
    let both_single = single(s) && single(t);
    if !((both_single || alone(s) && alone(t)) && s.width == t.width && s.dash.is_empty() && t.dash.is_empty()) || from - s.from <= TOUCH || t.to - to <= TOUCH || to - from > CORE_OVERLAP {
        return false;
    }
    if ends_of_their_own(s, t, tips) {
        return false;
    }
    // With a mark at both ends, or another one between them, they are the cores of two cables.
    let marked = |e: Point| marks.iter().any(|m| dist(*m, e) <= TOUCH);
    if to - from > OVERLAP && !(both_single && s.color == t.color && marked(s.b()) != marked(t.a()) && marks.iter().filter(|m| over(**m)).count() == 1) {
        return false;
    }
    let there = |p: &Piece| [p.a(), p.b()].into_iter().any(over);
    (s.color == t.color || both_single && (leads_to_symbol(s, s.a(), by_id) || leads_to_symbol(t, t.b(), by_id))) && !pieces.iter().any(|p| there(p) && p.paths != s.paths && p.paths != t.paths)
}

/// What a line may end at, by its place: the tips of arrows, terminals and the sides of boxes.
struct Tips {
    slants: HashMap<(i64, i64), Vec<Point>>,
    /// By the square their middle is in, the larger ones apart.
    circles: HashMap<(i64, i64), Vec<(Point, f64)>>,
    large: Vec<(Point, f64)>,
    /// By their axis and the millimetre they lie in: where each lies, and from where to where it goes.
    sides: HashMap<(usize, i64), Vec<[f64; 3]>>,
}

impl Tips {
    fn of<'a>(paths: impl Iterator<Item = &'a Path>) -> Tips {
        let mut out = Tips { slants: HashMap::new(), circles: HashMap::new(), large: Vec::new(), sides: HashMap::new() };
        for s in paths.flat_map(|p| &p.segments) {
            match s {
                Segment::Line(a, b) if (a[0] - b[0]).abs() > SKEW && (a[1] - b[1]).abs() > SKEW => [*a, *b].into_iter().for_each(|p| out.slants.entry(cell(p)).or_default().push(p)),
                Segment::Circle { c, r, .. } if *r < CELL - TOUCH => out.circles.entry(Tips::square(*c)).or_default().push((*c, *r)),
                Segment::Circle { c, r, .. } => out.large.push((*c, *r)),
                Segment::Rect(a, b) => (0..2).flat_map(|k| [(k, a), (k, b)]).for_each(|(k, p)| out.sides.entry((k, p[k].floor() as i64)).or_default().push([p[k], a[1 - k].min(b[1 - k]), a[1 - k].max(b[1 - k])])),
                _ => {}
            }
        }
        out
    }

    fn square(p: Point) -> (i64, i64) {
        ((p[0] / CELL).floor() as i64, (p[1] / CELL).floor() as i64)
    }

    /// A line, level or upright, ends at one of them.
    fn has(&self, e: Point, level: bool) -> bool {
        let k = usize::from(!level);
        let on = |(c, r): &(Point, f64)| (dist(*c, e) - r).abs() <= TOUCH;
        around(cell(e)).filter_map(|c| self.slants.get(&c)).flatten().any(|p| dist(*p, e) <= TOUCH)
            || around(Tips::square(e)).filter_map(|c| self.circles.get(&c)).flatten().chain(&self.large).any(on)
            || (-1..=1).filter_map(|d| self.sides.get(&(k, e[k].floor() as i64 + d))).flatten().any(|[at, from, to]| (at - e[k]).abs() <= TOUCH && *from < e[1 - k] && e[1 - k] < *to)
    }
}

/// Of two lines that overlap in a row each ends at something of its own: the tip of an arrow, a terminal or the box of a symbol.
fn ends_of_their_own(s: &Piece, t: &Piece, tips: &Tips) -> bool {
    s.from < t.from - TOUCH && t.from < s.to - TOUCH && s.to < t.to - TOUCH && tips.has(s.b(), s.level) && tips.has(t.a(), s.level)
}

/// Pairs of paths that overlap in a row and have a different number or name each, beside the part that is theirs alone.
fn named_apart(pieces: &[Piece], texts: &[Text]) -> HashSet<(usize, usize)> {
    // The names of connections stand at the outer ends.
    let beside = |p: &Piece, from: f64, to: f64| -> Vec<&Text> {
        let along = |t: &Text| {
            let (sin, cos) = t.angle.to_radians().sin_cos();
            let m = [t.at[0] + cos * t.width / 2.0 + sin * t.size * 0.35, t.at[1] + sin * t.width / 2.0 - cos * t.size * 0.35];
            let (at, across) = p.along(m);
            (if p.level { sin } else { cos }).abs() < 0.02 && from < at && at < to && (across - p.at).abs() <= NUMBER_DISTANCE
        };
        let name = |t: &Text| t.sure && t.role != Role::Apart && (1..=NUMBER_LENGTH).contains(&t.text.trim().chars().count()) && t.text.trim().chars().all(char::is_alphanumeric);
        texts.iter().filter(|t| name(t) && along(t)).collect()
    };
    let mut rows: HashMap<(bool, i64), Vec<&Piece>> = HashMap::new();
    for p in pieces {
        rows.entry((p.level, p.row())).or_default().push(p);
    }
    let mut out = HashSet::new();
    for s in pieces {
        for t in [-1, 0, 1].into_iter().filter_map(|d| rows.get(&(s.level, s.row() + d))).flatten() {
            if (s.at - t.at).abs() > SKEW || t.from - s.from <= TOUCH || t.to - s.to <= TOUCH || s.to - t.from <= TOUCH || s.paths.iter().any(|p| t.paths.contains(p)) {
                continue;
            }
            let (one, other) = (beside(s, s.from + OVERLAP, t.from), beside(t, s.to, t.to - OVERLAP));
            let digit = |t: &Text| t.text.trim().starts_with(|c: char| c.is_ascii_digit());
            let differ = |a: &Text, b: &Text| a.text.trim() != b.text.trim() && digit(a) == digit(b) && (a.size - b.size).abs() <= SKEW;
            if !one.is_empty() && !other.is_empty() && one.iter().all(|a| other.iter().all(|b| differ(a, b))) {
                out.extend(s.paths.iter().flat_map(|a| t.paths.iter().map(move |b| (*a.min(b), *a.max(b)))));
            }
        }
    }
    out
}

/// Pairs of paths running on top of each other for a while: the drawing does not show which goes where.
fn overlaid(pieces: &[Piece], by_id: &HashMap<usize, &Path>, marks: &[Point]) -> HashSet<(usize, usize)> {
    let tips = Tips::of(by_id.values().copied());
    let mut rows: HashMap<(bool, i64), Vec<&Piece>> = HashMap::new();
    for p in pieces {
        rows.entry((p.level, p.row())).or_default().push(p);
    }
    let mut out = HashSet::new();
    for mut row in rows.into_values() {
        row.sort_by(|a, b| a.from.total_cmp(&b.from));
        for (k, s) in row.iter().enumerate() {
            for t in row[k + 1..].iter().take_while(|t| t.from < s.to - TOUCH) {
                if s.paths.iter().any(|p| t.paths.contains(p)) || (s.at - t.at).abs() > SKEW || goes_on_in(s, t, pieces, by_id, &tips, marks) {
                    continue;
                }
                for &a in &s.paths {
                    for &b in &t.paths {
                        out.insert((a.min(b), a.max(b)));
                    }
                }
            }
        }
    }
    out
}

/// Where a conductor drawn as one path begins and ends; none when it has branches or curves. A line the path goes back and
/// forth on is one.
fn both_ends(path: &Path) -> Option<[Point; 2]> {
    let lines: Option<Vec<[Point; 2]>> = path.segments.iter().map(|s| if let Segment::Line(a, b) = s { Some([*a, *b]) } else { None }).collect();
    let mut single: Vec<[Point; 2]> = Vec::new();
    for [a, b] in lines? {
        let again = single.iter().any(|[c, d]| dist(a, *c).max(dist(b, *d)) <= TOUCH || dist(a, *d).max(dist(b, *c)) <= TOUCH);
        if !again {
            single.push([a, b]);
        }
    }
    let all: Vec<Point> = single.concat();
    let once: Vec<Point> = all.iter().copied().filter(|p| all.iter().filter(|q| dist(*p, **q) <= TOUCH).count() == 1).collect();
    <[Point; 2]>::try_from(once).ok()
}

/// Whether one of two conductors begins or ends on the other one, other than at `but`; so as well when that is not known.
fn meet(a: &Path, b: &Path, but: Option<Point>) -> bool {
    let (Some(from), Some(to)) = (both_ends(a), both_ends(b)) else { return true };
    let on = |path: &Path, p: Point| path.segments.iter().filter_map(Segment::ends).any(|(a, b)| (0..2).all(|k| a[k].min(b[k]) - TOUCH <= p[k] && p[k] <= a[k].max(b[k]) + TOUCH));
    let there = |p: &Point| but.is_none_or(|q| dist(*p, q) > TOUCH);
    from.iter().filter(|p| there(p)).any(|p| on(b, *p)) || to.iter().filter(|p| there(p)).any(|p| on(a, *p))
}

/// The conductors that only pass a dot on their way, on top of another one that turns there. Each is drawn as one path from
/// one connection to another, and neither ends on the other: the dot belongs to the one that turns.
fn passing(at: Point, here: &BTreeSet<usize>, shared: &HashSet<(usize, usize)>, by_id: &HashMap<usize, &Path>) -> Vec<usize> {
    let here: Vec<(usize, &Path)> = here.iter().filter_map(|q| Some((*q, *by_id.get(q)?))).collect();
    let turning: Vec<&(usize, &Path)> = here.iter().filter(|q| turn(q.1, at).is_some()).collect();
    let straight = |path: &Path| turn(path, at).is_none() && both_ends(path).is_some_and(|e| e.iter().all(|p| dist(*p, at) > TOUCH));
    here.iter().filter(|(a, path)| straight(path) && turning.iter().any(|(b, other)| shared.contains(&(*a.min(b), *a.max(b))) && !meet(path, other, None))).map(|q| q.0).collect()
}

/// The ways in which a path leaves a place where two of its lines meet at a right angle.
fn turn(path: &Path, at: Point) -> Option<[Dir; 2]> {
    let way = |to: Point| match ((to[0] - at[0]).abs() > (to[1] - at[1]).abs(), to[0] > at[0], to[1] > at[1]) {
        (true, true, _) => Dir::Right,
        (true, false, _) => Dir::Left,
        (false, _, true) => Dir::Down,
        (false, _, false) => Dir::Up,
    };
    let mut found = path.segments.windows(2).filter_map(|w| {
        let [Segment::Line(a, b), Segment::Line(c, d)] = *w else { return None };
        let mut ways = [way(a), way(d)];
        ways.sort();
        (dist(b, at) <= TOUCH && dist(c, at) <= TOUCH && ways[0] != ways[1] && ways[0] != ways[1].back()).then_some(ways)
    });
    found.next().filter(|_| found.next().is_none())
}

/// Where a conductor drawn as one path turns near a place.
fn corner(path: &Path, at: Point) -> Option<Point> {
    turn(path, at)?;
    path.segments.iter().filter_map(Segment::ends).map(|e| e.1).find(|e| dist(*e, at) <= TOUCH)
}

/// Somewhere on its way a conductor drawn as one path turns.
fn turns(path: &Path) -> bool {
    path.segments.iter().filter_map(Segment::ends).any(|e| turn(path, e.1).is_some())
}

/// Two conductors that turn away from each other at one place look like a crossing. Drawn as one path each they tell
/// which ways belong together. Nothing else may end there.
fn two_turns(ids: &[(usize, Dir)], st: &[Piece], by_id: &HashMap<usize, &Path>, at: Point) -> Option<[[Dir; 2]; 2]> {
    let mut pairs: BTreeSet<[Dir; 2]> = BTreeSet::new();
    for (i, way) in ids {
        let of: Vec<Option<[Dir; 2]>> = st[*i].paths.iter().map(|q| by_id.get(q).and_then(|p| turn(p, at))).collect();
        if of.is_empty() || of.iter().any(|t| t.is_none_or(|t| !t.contains(way))) {
            return None;
        }
        pairs.extend(of.into_iter().flatten());
    }
    let [one, other] = pairs.into_iter().collect::<Vec<_>>()[..] else { return None };
    one.iter().all(|d| !other.contains(d)).then_some([one, other])
}

/// The middles of short slanted strokes.
fn strokes(paths: &Paths) -> HashMap<(i64, i64), Vec<Point>> {
    let mut out: HashMap<_, Vec<_>> = HashMap::new();
    for s in paths.iter().filter(|(_, p)| p.fill.is_none() && p.stroke.is_some()).flat_map(|(_, p)| &p.segments) {
        let Segment::Line(a, b) = s else { continue };
        let (dx, dy) = ((a[0] - b[0]).abs(), (a[1] - b[1]).abs());
        if STROKE.contains(&dx) && STROKE.contains(&dy) && STROKE_SLOPE.contains(&(dx / dy)) {
            let m = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
            out.entry(cell(m)).or_default().push(m);
        }
    }
    out
}

/// The middles of slanted strokes that cross a line alone: neither the cross of a lamp nor the stroke through the circle of
/// a terminal.
fn slashes(paths: &Paths) -> Vec<Point> {
    let all = strokes(paths);
    let mut circles: HashMap<(i64, i64), Vec<Point>> = HashMap::new();
    for s in paths.iter().flat_map(|(_, p)| &p.segments) {
        if let Segment::Circle { c, .. } = s {
            circles.entry(cell(*c)).or_default().push(*c);
        }
    }
    let close = |of: &HashMap<(i64, i64), Vec<Point>>, m: Point| {
        around(cell(m)).filter_map(|c| of.get(&c)).flatten().filter(|o| dist(**o, m) <= TOUCH).count()
    };
    all.values().flatten().copied().filter(|m| close(&all, *m) == 1 && close(&circles, *m) == 0).collect()
}

/// The lines that pieces drawn in a row or over each other make, with these pieces.
fn whole_lines(pieces: &[Piece]) -> Vec<(Piece, Vec<usize>)> {
    let mut rows: BTreeMap<(bool, i64), Vec<usize>> = BTreeMap::new();
    for (k, p) in pieces.iter().enumerate() {
        rows.entry((p.level, p.row())).or_default().push(k);
    }
    let mut lines: Vec<(Piece, Vec<usize>)> = Vec::new();
    for mut row in rows.into_values() {
        row.sort_by(|a, b| pieces[*a].from.total_cmp(&pieces[*b].from));
        let first = lines.len();
        for k in row {
            match lines[first..].last_mut() {
                Some((l, on)) if pieces[k].from <= l.to + TOUCH => {
                    l.to = l.to.max(pieces[k].to);
                    on.push(k);
                }
                _ => lines.push((pieces[k].clone(), vec![k])),
            }
        }
    }
    lines
}

/// Which lines mark a cable: a stroke stands at each place where it meets a conductor, its core, never a dot, and it ends
/// at the outer strokes or soon after. A core that is marked in several cables goes on beyond them. Each piece that belongs
/// to one, and where the lines meet their first core.
fn cables(pieces: &[Piece], paths: &Paths, dots: &[(Point, usize)]) -> (Vec<bool>, Vec<Point>) {
    let strokes = strokes(paths);
    if strokes.is_empty() {
        return (vec![false; pieces.len()], Vec::new());
    }
    let marked = |at: Point| around(cell(at)).filter_map(|c| strokes.get(&c)).flatten().any(|m| dist(*m, at) <= TOUCH);
    // A circle with a stroke is a terminal.
    let circles = paths.iter().flat_map(|(_, p)| &p.segments).filter_map(|s| if let Segment::Circle { c, .. } = s { Some(*c) } else { None });
    let dots: HashSet<(i64, i64)> = dots.iter().map(|d| d.0).chain(circles).flat_map(|c| around(cell(c))).collect();
    let lines = whole_lines(pieces);
    let whole: Vec<Piece> = lines.iter().map(|l| l.0.clone()).collect();
    let grid = Grid::new(&whole);
    // The lines across it, and where along it they are.
    let across = |k: usize| -> Vec<(usize, f64)> {
        let p = &whole[k];
        grid.near(p).into_iter().filter(|j| whole[*j].level != p.level).filter(|j| p.holds(p.point(whole[*j].at)) && whole[*j].holds(p.point(whole[*j].at))).map(|j| (j, whole[j].at)).collect()
    };
    let may: Vec<bool> = (0..whole.len()).map(|k| {
        let p = &whole[k];
        let cores = across(k);
        let places: HashSet<i64> = cores.iter().map(|c| (c.1 / TOUCH).round() as i64).collect();
        if places.len() < CORES || !cores.iter().all(|c| marked(p.point(c.1)) && !dots.contains(&cell(p.point(c.1)))) {
            return false;
        }
        // A core that is not used has a stroke only.
        let (first, last) = strokes.values().flatten().filter(|m| p.holds(**m)).map(|m| p.along(*m).0).fold((f64::MAX, f64::MIN), |(a, b), at| (a.min(at), b.max(at)));
        first - p.from <= BEYOND && p.to - last <= BEYOND
    }).collect();
    let (mut out, mut begin) = (vec![false; pieces.len()], Vec::new());
    for (k, (line, on)) in lines.iter().enumerate() {
        // Of two such lines that meet it is not clear which is the core.
        if may[k] && !across(k).iter().any(|c| may[c.0]) {
            on.iter().for_each(|i| out[*i] = true);
            begin.extend(across(k).iter().map(|c| c.1).min_by(f64::total_cmp).map(|at| line.point(at)));
        }
    }
    begin.sort_by(|a, b| a[1].total_cmp(&b[1]).then(a[0].total_cmp(&b[0])));
    (out, begin)
}

/// What is written along a conductor about itself: its colour, its cross-section, its type or its cable, `BK 1,5mm²`.
pub(crate) fn of_conductor(s: &str) -> bool {
    let number = |n: &str| n.trim().replace(',', ".").parse::<f64>().is_ok();
    let size = |w: &str| ["mm²", "mm2", "AWG"].iter().any(|u| w.strip_suffix(u).is_some_and(|n| n.is_empty() || number(n))) || w.strip_prefix("AWG").is_some_and(number);
    let word = |w: &str| core(w).is_some() || size(w) || number(w) || ["H05", "H07"].iter().any(|t| w.starts_with(t));
    !s.trim().is_empty() && (cable_tag(s) || cores_of_type(s).is_some() || s.split_whitespace().all(word))
}

/// The name of a core in its cable, by its colour: `BK`, `GNYE`, `whog`, `gn/ye`, and `3pk` or `BK1` with a number.
fn core(s: &str) -> Option<String> {
    let s = s.trim().to_ascii_uppercase();
    let digit = |c: char| c.is_ascii_digit();
    let bare = s.trim_start_matches(digit).trim_end_matches(digit);
    let one = |c: &str| COLOURS.contains(&c) || c.len() == 4 && c.is_ascii() && COLOURS.contains(&&c[..2]) && COLOURS.contains(&&c[2..]);
    (s.len() - bare.len() <= 2 && bare.split(['/', '-']).all(one)).then_some(s)
}

/// The text names a core by its colour.
pub(crate) fn is_core(s: &str) -> bool {
    core(s).is_some()
}

/// `-W3`, `=A1+B2-W12.1`, `W7`, `-W-U1-X6`: the tag of a cable.
fn cable_tag(s: &str) -> bool {
    let word = |n: &str| n.chars().all(|c| c.is_ascii_alphanumeric() || c == '.');
    let mut parts = s.trim().split('-').skip_while(|p| p.is_empty() || p.starts_with(['=', '+']));
    parts.next().and_then(|p| p.strip_prefix('W')).is_some_and(|n| n.is_empty() || n.starts_with(|c: char| c.is_ascii_digit()) && word(n)) && parts.all(word) && s.trim() != "W"
}

/// The gap between a line and a text along it, where there is any of it beside the line.
fn beside(p: &Piece, r: Rect) -> Option<f64> {
    let k = usize::from(!p.level);
    let gap = (r[1 - k] - p.at).max(p.at - r[3 - k]).max(0.0);
    (r[k] <= p.to && p.from <= r[k + 2] && gap <= NUMBER_DISTANCE).then_some(gap)
}

/// The pieces, but the only one that crosses a line where others end from one side alone is cut there: a cable and the core right in
/// line with it may be one line. With each the piece it is of.
fn cut_at_bars(pieces: &[Piece]) -> (Vec<Piece>, Vec<usize>) {
    let whole: Vec<Piece> = whole_lines(pieces).into_iter().map(|l| l.0).collect();
    let grid = Grid::new(&whole);
    let one_sided = |b: &Piece| {
        let ends: Vec<bool> = grid.near(b).into_iter().map(|j| &whole[j]).filter(|o| o.level != b.level && b.holds(b.point(o.at))).filter_map(|o| {
            if (o.from - b.at).abs() <= TOUCH { Some(true) } else { ((o.to - b.at).abs() <= TOUCH).then_some(false) }
        }).collect();
        let through = grid.near(b).into_iter().map(|j| &whole[j]).filter(|o| o.level != b.level && b.holds(b.point(o.at)) && o.inside(b.point(o.at))).count();
        through == 1 && ends.len() >= CORES && ends.iter().all(|e| *e == ends[0])
    };
    let (mut out, mut of) = (Vec::new(), Vec::new());
    for (k, p) in pieces.iter().enumerate() {
        let mut at: Vec<f64> = grid.near(p).into_iter().map(|j| &whole[j]).filter(|b| b.level != p.level && p.inside(p.point(b.at)) && b.holds(b.point(p.at)) && one_sided(b)).map(|b| b.at).collect();
        at.sort_by(f64::total_cmp);
        at.insert(0, p.from);
        at.push(p.to);
        out.extend(at.windows(2).map(|w| Piece { from: w[0], to: w[1], ..p.clone() }));
        of.resize(out.len(), k);
    }
    (out, of)
}

/// The same lines, but one that goes on through a line where others end is two when it is drawn as two that meet there: a
/// core right in line with the cable it belongs to.
fn parted_at_bars(lines: Vec<(Piece, Vec<usize>)>, pieces: &[Piece]) -> Vec<(Piece, Vec<usize>)> {
    let whole: Vec<Piece> = lines.iter().map(|l| l.0.clone()).collect();
    let grid = Grid::new(&whole);
    let mut out = Vec::new();
    for (k, (line, mut own)) in lines.into_iter().enumerate() {
        let bar = |b: &Piece| {
            let ends = |o: &Piece| o.level != b.level && b.holds(b.point(o.at)) && [o.from, o.to].iter().any(|e| (e - b.at).abs() <= TOUCH);
            grid.near(b).into_iter().filter(|j| *j != k && ends(&whole[*j])).count() >= CORES
        };
        let drawn_in_two = |v: f64| own.iter().any(|i| (pieces[*i].from - v).abs() <= TOUCH || (pieces[*i].to - v).abs() <= TOUCH) && !own.iter().any(|i| pieces[*i].from < v - TOUCH - ASIDE && pieces[*i].to > v + TOUCH + ASIDE);
        let mut at: Vec<f64> = grid.near(&line).into_iter().map(|j| &whole[j]).filter(|b| b.level != line.level && line.inside(line.point(b.at)) && b.holds(b.point(line.at)) && drawn_in_two(b.at) && bar(b)).map(|b| b.at).collect();
        at.sort_by(f64::total_cmp);
        at.dedup_by(|a, b| (*a - *b).abs() <= TOUCH);
        let mut from = line.from;
        for to in at.into_iter().chain([line.to]) {
            let (part, rest): (Vec<usize>, Vec<usize>) = own.into_iter().partition(|i| (pieces[*i].from + pieces[*i].to) / 2.0 < to || to == line.to);
            if let Some(first) = part.first() {
                out.push((Piece { from, to, ..pieces[*first].clone() }, part));
            }
            (own, from) = (rest, to);
        }
    }
    out
}

/// Lines that stand for a whole cable: cores with names of their own run into one line. It joins none of them when it is
/// wider than they are, when the line with the tag of a cable crosses what leads on from it, or when they are of so many
/// colours that no potential has them. A dot joins, and so does a joint drawn on purpose: both stand in `dots`. Which pieces
/// belong to such lines, and where each bundle is.
fn bundles(pieces: &[Piece], every: &[Piece], texts: &[Text], dots: &[Point]) -> (Vec<bool>, Vec<Point>) {
    let (mut out, mut at) = (vec![false; pieces.len()], Vec::new());
    let known = || texts.iter().filter(|t| t.sure && t.role != Role::Apart);
    let names: Vec<(String, Rect)> = known().filter_map(|t| Some((core(&t.text)?, t.bounds()))).collect();
    if names.len() < CORES {
        return (out, at);
    }
    let tags: Vec<Rect> = known().filter(|t| cable_tag(&t.text)).map(Text::bounds).collect();
    let lines = parted_at_bars(whole_lines(pieces), pieces);
    let whole: Vec<Piece> = lines.iter().map(|l| l.0.clone()).collect();
    let grid = Grid::new(&whole);
    // A name is that of the nearest line of each direction.
    let mut named: BTreeMap<usize, BTreeSet<&str>> = BTreeMap::new();
    for (name, r) in &names {
        let d = NUMBER_DISTANCE;
        let corners = [[r[0] - d, r[1] - d], [r[2] + d, r[1] - d], [r[0] - d, r[3] + d], [r[2] + d, r[3] + d]];
        let around: BTreeSet<usize> = corners.iter().flat_map(|c| grid.at(*c)).copied().collect();
        for level in [true, false] {
            let mut near: Vec<(f64, usize)> = around.iter().filter(|k| whole[**k].level == level).filter_map(|k| Some((beside(&whole[*k], *r)?, *k))).collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            if near.first().is_some_and(|n| near.get(1).is_none_or(|o| o.0 - n.0 > SKEW)) {
                named.entry(near[0].1).or_default().insert(name);
            }
        }
    }
    let dotted = |k: usize| dots.iter().any(|d| whole[k].holds(*d));
    // Lines across that touch it where one of both ends.
    let touching = |k: usize| -> Vec<usize> {
        let p = &whole[k];
        let meets = |o: &Piece| {
            let q = p.point(o.at);
            o.level != p.level && p.holds(q) && o.holds(q) && !(p.inside(q) && o.inside(q))
        };
        grid.near(p).into_iter().filter(|j| meets(&whole[*j])).collect()
    };
    // Crossed by the line of a cable that crosses nothing else.
    let marked = |k: usize| {
        every.iter().filter(|m| m.level != whole[k].level && m.length() <= CABLE_LINE).any(|m| {
            let q = whole[k].point(m.at);
            let rect = [m.a()[0], m.a()[1], m.b()[0], m.b()[1]];
            whole[k].inside(q) && m.inside(q) && tags.iter().any(|t| crate::tags::between(*t, rect) <= NUMBER_DISTANCE) && grid.near(m).into_iter().all(|j| j == k || whole[j].level == m.level || !m.holds(m.point(whole[j].at)) || !whole[j].holds(m.point(whole[j].at)))
        })
    };
    let mut taken: BTreeSet<usize> = BTreeSet::new();
    for bar in 0..whole.len() {
        if taken.contains(&bar) {
            continue;
        }
        // Those that end at it, on which side and by which name.
        let ends_here: Vec<usize> = touching(bar).into_iter().filter(|j| [whole[*j].from, whole[*j].to].iter().any(|e| (e - whole[bar].at).abs() <= TOUCH)).collect();
        let cores: Vec<(usize, bool, &str)> = ends_here.iter().filter_map(|j| {
            let mut own = named.get(j)?.iter();
            let name = *own.next()?;
            own.next().is_none().then_some((*j, (whole[*j].from - whole[bar].at).abs() <= TOUCH, name))
        }).collect();
        let names: BTreeSet<&str> = cores.iter().map(|c| c.2).collect();
        let different = names.len();
        // One name twice at a side: conductors of several cables.
        if different < CORES || cores.iter().map(|c| (c.1, c.2)).collect::<BTreeSet<_>>().len() < cores.len() || dotted(bar) {
            continue;
        }
        let Some(width) = cores.iter().map(|c| whole[c.0].width).max() else { continue };
        let wide = |k: usize| whole[k].width as f64 >= WIDER * width as f64;
        let trunk = |k: usize| !named.contains_key(&k) && marked(k);
        let many = different >= MANY && names.iter().filter(|n| NO_LAMP.iter().any(|c| n.contains(c))).count() >= CORES;
        if !wide(bar) && !many && !ends_here.iter().any(|j| trunk(*j)) {
            continue;
        }
        let (mut own, mut todo, mut joined) = (BTreeSet::from([bar]), vec![bar], false);
        while let Some(k) = todo.pop() {
            let beyond = k != bar && !wide(k) && trunk(k);
            for j in touching(k) {
                let ends = || [whole[k].from, whole[k].to].iter().any(|e| (e - whole[j].at).abs() <= TOUCH);
                // Another line goes on from the cable, or leads from one line of the bundle to another.
                let within = || !named.contains_key(&j) && [whole[j].a(), whole[j].b()].iter().all(|e| own.iter().any(|o| whole[*o].holds(*e)));
                if !own.contains(&j) && (wide(j) || beyond && ends() || trunk(j) || within()) {
                    joined |= dotted(j);
                    own.insert(j);
                    todo.push(j);
                }
            }
        }
        if joined {
            continue;
        }
        at.push(whole[bar].point(whole[cores[0].0].at));
        own.iter().flat_map(|k| &lines[*k].1).for_each(|k| out[*k] = true);
        taken.extend(own);
    }
    (out, at)
}

/// How many cores a cable of this type has: `4G1.5`, `19G1`, `12 G1`, `27G 1.5` or `7x0,75mm²`, also with the name of the cable before it.
/// A text that names a cable without any number does not tell how many: `Cable type`.
pub(crate) fn cores_of_type(s: &str) -> Option<usize> {
    if !s.contains(|c: char| c.is_ascii_digit()) && s.split_whitespace().any(|w| ["cable", "câble", "kabel"].contains(&w.to_lowercase().as_str())) {
        return Some(usize::MAX);
    }
    let words: Vec<&str> = s.split_whitespace().collect();
    // The number of cores may stand as a word of its own before the letter of a protective conductor.
    let split = words.windows(2).filter(|w| w[1].starts_with(['G', 'g'])).map(|w| (w[0], &w[1][1..]));
    let apart = words.windows(2).filter_map(|w| Some((w[0].strip_suffix(['G', 'g'])?, w[1])));
    words.iter().filter_map(|w| w.split_once(['G', 'g', 'x', 'X'])).chain(split).chain(apart).find_map(|(count, size)| {
        let size = size.trim_end_matches("mm²").trim_end_matches("mm2");
        let number = size.starts_with(|c: char| c.is_ascii_digit()) && size.replace(',', ".").parse::<f64>().is_ok_and(|v| v > 0.0 && v < 100.0);
        (number && count.len() <= 2 && count.chars().all(|c| c.is_ascii_digit())).then(|| count.parse().ok()).flatten()
    })
}

/// Whether each of these cores has the letter of another colour beside it, right beyond the line `bar` they run into.
fn lettered(whole: &[Piece], cores: &[usize], bar: &Piece, forth: bool, letters: &[(char, Rect)]) -> bool {
    let k = usize::from(bar.level);
    let mut named: BTreeMap<usize, BTreeSet<char>> = BTreeMap::new();
    for (letter, r) in letters {
        let (near, far) = if forth { (bar.at - r[k + 2], bar.at - r[k]) } else { (r[k] - bar.at, r[k + 2] - bar.at) };
        if near < -TOUCH || far > LETTER_BEYOND {
            continue;
        }
        let core = cores.iter().filter_map(|c| Some((beside(&whole[*c], *r)?, *c))).min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, c)) = core {
            named.entry(c).or_default().insert(*letter);
        }
    }
    let all: BTreeSet<char> = named.values().flatten().copied().collect();
    cores.len() >= CORES && named.len() == cores.len() && named.values().all(|n| n.len() == 1) && all.len() == cores.len() && all.contains(&BROWN) && all.iter().any(|c| NO_POTENTIAL.contains(*c))
}

/// Whether a slanted stroke crosses each of these cores, all in one row beside the line `bar` they run into.
fn struck(whole: &[Piece], cores: &[usize], bar: &Piece, forth: bool, slashes: &[Point]) -> bool {
    // How far from the line the strokes of each core are.
    let rows: Vec<Vec<f64>> = cores.iter().map(|c| {
        let c = &whole[*c];
        slashes.iter().filter(|m| c.holds(**m)).map(|m| if forth { bar.at - c.along(*m).0 } else { c.along(*m).0 - bar.at }).filter(|d| (0.0..=LETTER_BEYOND).contains(d)).collect()
    }).collect();
    rows.len() >= FAN && rows[0].iter().any(|d| rows.iter().all(|r| r.iter().any(|o| (o - d).abs() <= TOUCH)))
}

/// The only line that begins a little beside the line `p`, away from its cores.
fn begins_beside(whole: &[Piece], p: &Piece, forth: bool) -> Option<usize> {
    let gap = |o: &Piece| if forth { o.from - p.at } else { p.at - o.to };
    let mut all = (0..whole.len()).filter(|k| whole[*k].level != p.level && p.from < whole[*k].at && whole[*k].at < p.to && (TOUCH..=CABLE_GAP).contains(&gap(&whole[*k])));
    all.next().filter(|_| all.next().is_none())
}

/// Cores that run from one side into a line from which a single one leads on, with the type of a cable along it that has as
/// many cores: this one is the cable. Dots join nothing there: they stand where the program puts them at each branch. A
/// joint the document draws on purpose does. The letters of their colours at all cores or a row of slanted strokes across
/// them show a cable as well, but only where no dot is: both stand in `dots`. Where each of these is, and which pieces the
/// line and the cable have.
fn fans(pieces: &[Piece], texts: &[Text], slashes: &[Point], joints: &[Point], dots: &[Point]) -> Vec<(Point, Vec<usize>)> {
    let types: Vec<(usize, bool, Rect)> = texts.iter().filter(|t| t.sure && t.role != Role::Apart).filter_map(|t| {
        let (count, r) = (cores_of_type(&t.text)?, t.bounds());
        (count >= FAN).then_some((count, r[2] - r[0] >= r[3] - r[1], r))
    }).collect();
    let letter = |s: &str| {
        let mut all = s.trim().chars();
        all.next().filter(|c| CORE_LETTERS.contains(*c) && all.next().is_none())
    };
    let letters: Vec<(char, Rect)> = texts.iter().filter(|t| t.sure && t.role != Role::Apart).filter_map(|t| Some((letter(&t.text)?, t.bounds()))).collect();
    let mut out = Vec::new();
    if types.is_empty() && letters.len() < CORES && slashes.len() < FAN {
        return out;
    }
    let lines = whole_lines(pieces);
    let whole: Vec<Piece> = lines.iter().map(|l| l.0.clone()).collect();
    let grid = Grid::new(&whole);
    for (bar, p) in whole.iter().enumerate() {
        let across: Vec<usize> = grid.near(p).into_iter().filter(|k| whole[*k].level != p.level && p.holds(p.point(whole[*k].at)) && whole[*k].holds(p.point(whole[*k].at))).collect();
        let before: Vec<usize> = across.iter().copied().filter(|k| whole[*k].from < p.at - TOUCH).collect();
        let after: Vec<usize> = across.iter().copied().filter(|k| whole[*k].to > p.at + TOUCH).collect();
        for (cores, on, forth) in [(&before, &after, true), (&after, &before, false)] {
            if cores.len() < CORES || joints.iter().any(|j| p.holds(*j)) {
                continue;
            }
            let (cable, touches) = match on[..] {
                [cable] => (cable, true),
                [] if cores.len() >= FAN && !types.is_empty() => match begins_beside(&whole, p, forth) {
                    Some(cable) => (cable, false),
                    None => continue,
                },
                _ => continue,
            };
            let c = &whole[cable];
            let (from, to) = if forth { (p.at, c.to) } else { (c.from, p.at) };
            let typed = cores.len() >= FAN && types.iter().any(|(count, level, r)| {
                let k = usize::from(!c.level);
                let beyond = if forth { r[k + 2] > p.at && r[k] <= to + TYPE_BEYOND } else { r[k] < p.at && r[k + 2] >= from - TYPE_BEYOND };
                *level == c.level && cores.len() <= *count && r[1 - k] - TYPE_BESIDE <= c.at && c.at <= r[3 - k] + TYPE_BESIDE && beyond
            });
            // Beside another line it may be one core of the cable, drawn like the others.
            let alone = || !whole.iter().enumerate().any(|(k, o)| k != cable && o.level == c.level && (o.at - c.at).abs() <= TYPE_BESIDE && o.to.min(to) - o.from.max(from) > TOUCH);
            let by_marks = || touches && !dots.iter().any(|d| p.holds(*d)) && (lettered(&whole, cores, p, forth, &letters) || struck(&whole, cores, p, forth, slashes));
            if !(typed || by_marks()) || !alone() {
                continue;
            }
            let part = |k: &usize| if forth { pieces[*k].to > p.at + TOUCH } else { pieces[*k].from < p.at - TOUCH };
            out.push((p.point(c.at), lines[bar].1.iter().chain(lines[cable].1.iter().filter(|k| part(k))).copied().collect()));
        }
    }
    out
}

/// The places where the document draws two joints on purpose: a slant to both sides.
fn twice(joints: &[Point]) -> Vec<Point> {
    joints.iter().enumerate().filter(|(k, j)| joints[..*k].iter().filter(|o| dist(**o, **j) <= TOUCH).count() == 1).map(|j| *j.1).collect()
}

/// What lines are that branch to both sides of another one with a slant each, at the places that are twice in `joints`.
#[derive(Default)]
struct Gathered {
    /// The place, and which pieces the line has that gathers the cores of a cable.
    cables: Vec<(Point, Vec<usize>)>,
    /// The other places where something says that the conductors are different ones.
    apart: Vec<Point>,
}

/// Two slants join a conductor with branches to both sides, but the cores of a cable are gathered into its line the same
/// way. That it is a cable say the colours or the numbers of its cores, the sign of a cable across what leads on, when no
/// core is named there, and the same cores gathered once more at the other end of this line.
fn gathered(pieces: &[Piece], every: &[Piece], texts: &[Text], joints: &[Point]) -> Gathered {
    let mut out = Gathered::default();
    let twice = twice(joints);
    if twice.is_empty() {
        return out;
    }
    let lines = whole_lines(pieces);
    let whole: Vec<Piece> = lines.iter().map(|l| l.0.clone()).collect();
    let grid = Grid::new(&whole);
    let known = || texts.iter().filter(|t| t.sure && t.role != Role::Apart);
    let colours: Vec<(String, Rect)> = known().filter_map(|t| Some((core(&t.text)?, t.bounds()))).collect();
    let numbers: Vec<(String, Rect)> = core_numbers(texts).into_iter().map(|(n, r)| (n.to_string(), r)).collect();
    let signs: Vec<Rect> = known().filter(|t| cable_tag(&t.text) || cores_of_type(&t.text).is_some_and(|n| n >= CORES)).map(Text::bounds).collect();
    /// A line across the other one: where along it, and on which side.
    type Arm = (usize, bool);
    // The names beside the arms of a line, each of the nearest line there, and no farther from it than `far`.
    let named = |bar: &Piece, arms: &[Arm], names: &[(String, Rect)], far: f64| -> BTreeMap<Arm, BTreeSet<String>> {
        let k = usize::from(bar.level);
        let mut found: BTreeMap<Arm, BTreeSet<String>> = BTreeMap::new();
        for (name, r) in names {
            let after = r[k] + r[k + 2] > 2.0 * bar.at;
            if if after { r[k] - bar.at } else { bar.at - r[k + 2] } > far {
                continue;
            }
            let near = (0..whole.len()).filter(|j| whole[*j].level != bar.level).filter_map(|j| Some((beside(&whole[j], *r)?, j))).min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some(arm) = near.map(|n| (n.1, after)).filter(|a| arms.contains(a)) {
                found.entry(arm).or_default().insert(name.clone());
            }
        }
        found
    };
    // The cores a place gathers at which line, what leads on from there, and the line itself.
    let fan = |j: Point, bar: usize| -> (Vec<Arm>, Option<Arm>) {
        let b = &whole[bar];
        let arms: Vec<Arm> = grid.near(b).into_iter().filter(|o| whole[*o].level != b.level).filter(|o| b.holds(b.point(whole[*o].at)) && whole[*o].holds(b.point(whole[*o].at))).flat_map(|o| {
            [(whole[o].from < b.at - TOUCH, false), (whole[o].to > b.at + TOUCH, true)].into_iter().filter(|s| s.0).map(move |s| (o, s.1))
        }).collect();
        let closed = [b.from, b.to].iter().all(|e| arms.iter().any(|a| (whole[a.0].at - e).abs() <= TOUCH));
        let alone = |after: bool| {
            let side: Vec<Arm> = arms.iter().copied().filter(|a| a.1 == after).collect();
            side.first().copied().filter(|a| side.len() == 1 && whole[a.0].holds(j))
        };
        let on = [false, true].into_iter().find_map(alone).filter(|_| closed && arms.len() > FAN);
        (arms, on)
    };
    for j in &twice {
        let mut cable = false;
        let mut apart = false;
        for bar in grid.at(*j).iter().copied().collect::<BTreeSet<usize>>().into_iter().filter(|k| whole[*k].inside(*j)) {
            let (arms, on) = fan(*j, bar);
            let b = &whole[bar];
            let [by_colour, by_number] = [(&colours, f64::MAX), (&numbers, CORE_NUMBER)].map(|(names, far)| named(b, &arms, names, far));
            let different = [&by_colour, &by_number].iter().any(|by| {
                // What leads on is one of them no more than the sign of the cable is.
                let own: Vec<&BTreeSet<String>> = by.iter().filter(|n| Some(*n.0) != on).map(|n| n.1).collect();
                own.len() >= CORES && own.iter().all(|n| n.len() == 1) && own.iter().collect::<BTreeSet<_>>().len() == own.len()
            });
            let Some(on) = on else {
                apart |= different;
                continue;
            };
            let (line, k) = (&whole[on.0], usize::from(b.level));
            let bare = !by_colour.contains_key(&on) && !by_number.contains_key(&on);
            let beyond = |r: Rect| if on.1 { r[k + 2] > b.at } else { r[k] < b.at };
            let crossed = || every.iter().filter(|m| m.level == b.level && m.length() <= CABLE_LINE && m.inside(m.point(line.at)) && line.inside(line.point(m.at)) && (m.at > b.at + TOUCH) == on.1 && (m.at - b.at).abs() > TOUCH).any(|m| {
                let rect = [m.a()[0], m.a()[1], m.b()[0], m.b()[1]];
                signs.iter().any(|t| beyond(*t) && crate::tags::between(*t, rect) <= NUMBER_DISTANCE)
            });
            // The other end: a line that gathers cores at the same places, and what leads on from it leads away from here.
            let again = || twice.iter().filter(|o| dist(**o, *j) > TOUCH && (line.along(**o).1 - line.at).abs() <= TOUCH).any(|o| {
                grid.at(*o).iter().filter(|k| whole[**k].level == b.level && whole[**k].inside(*o)).any(|other| {
                    let (more, lead) = fan(*o, *other);
                    let after = whole[*other].at > b.at;
                    let same = more.iter().filter(|m| m.1 != after && arms.iter().any(|a| a.1 == after && (whole[a.0].at - whole[m.0].at).abs() <= TOUCH)).count();
                    after != on.1 && lead.is_some_and(|l| l.1 == after) && same >= FAN
                })
            });
            cable = different || bare && crossed() || again();
            if cable {
                out.cables.push((*j, lines[bar].1.clone()));
                break;
            }
        }
        if apart && !cable {
            out.apart.push(*j);
        }
    }
    out
}

/// The numbers of cores and terminals: one or two digits, none in front.
fn core_numbers(texts: &[Text]) -> Vec<(usize, Rect)> {
    let known = texts.iter().filter(|t| t.sure && t.role != Role::Apart).map(|t| (t.text.trim(), t.bounds()));
    known.filter(|t| t.0.len() <= 2 && !t.0.starts_with('0')).filter_map(|(s, r)| Some((s.parse().ok()?, r))).collect()
}

/// The lines that end at the line `p`, in their order, and which of them have numbers beside them, where these count on from
/// 1: they are never those of one potential. None goes through the line, and `but` are not meant.
fn counted(whole: &[Piece], grid: &Grid, p: &Piece, but: &[usize], numbers: &[(usize, Rect)]) -> Option<(Vec<usize>, BTreeSet<usize>)> {
    let mut ends: Vec<usize> = grid.near(p).into_iter().filter(|k| !but.contains(k) && whole[*k].level != p.level && p.holds(p.point(whole[*k].at)) && whole[*k].holds(p.point(whole[*k].at))).collect();
    if ends.len() < MANY || ends.iter().any(|k| whole[*k].inside(p.point(whole[*k].at))) {
        return None;
    }
    ends.sort_by(|a, b| whole[*a].at.total_cmp(&whole[*b].at));
    // A number is that of the nearest line.
    let (along, across) = (usize::from(!p.level), usize::from(p.level));
    let mut named: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    for (number, r) in numbers.iter().filter(|n| (n.1[across] - p.at).max(p.at - n.1[across + 2]) <= CORE_NUMBER) {
        let gap = |k: usize| (r[along] - whole[k].at).max(whole[k].at - r[along + 2]).max(0.0);
        let beside = |k: &usize| gap(*k) <= TYPE_BESIDE && whole[*k].from <= r[across] && r[across + 2] <= whole[*k].to;
        if let Some(k) = (0..ends.len()).filter(|k| beside(&ends[*k])).min_by(|a, b| gap(ends[*a]).total_cmp(&gap(ends[*b]))) {
            named.entry(k).or_default().insert(*number);
        }
    }
    let order: Vec<usize> = named.values().filter_map(|n| n.first().copied().filter(|_| n.len() == 1)).collect();
    let counts = |n: &mut dyn Iterator<Item = usize>| n.enumerate().all(|(k, n)| n == k + 1);
    let on = order.len() >= MANY && order.len() == named.len() && (counts(&mut order.iter().copied()) || counts(&mut order.iter().rev().copied()));
    on.then(|| (ends, named.into_keys().collect()))
}

/// Cores numbered from 1 in the order they end at one line, where the only line more leads on with the type of a cable
/// along it that has as many: both are this cable, also where it turns to the side of its cores. Dots join nothing there.
/// The protective conductor may have no number. Where each of these is, and which pieces the line and the cable have.
fn numbered_cores(pieces: &[Piece], texts: &[Text], joints: &[Point]) -> Vec<(Point, Vec<usize>)> {
    let known = texts.iter().filter(|t| t.sure && t.role != Role::Apart);
    let types: Vec<(usize, Rect)> = known.filter_map(|t| Some((cores_of_type(&t.text).filter(|n| (MANY..usize::MAX).contains(n))?, t.bounds()))).collect();
    let mut out = Vec::new();
    if types.is_empty() {
        return out;
    }
    let numbers = core_numbers(texts);
    let lines = whole_lines(pieces);
    let whole: Vec<Piece> = lines.iter().map(|l| l.0.clone()).collect();
    let grid = Grid::new(&whole);
    for (bar, p) in whole.iter().enumerate().filter(|(_, p)| !joints.iter().any(|j| p.holds(*j))) {
        let Some((ends, named)) = counted(&whole, &grid, p, &[], &numbers) else { continue };
        let (along, across) = (usize::from(!p.level), usize::from(p.level));
        let more: Vec<usize> = (0..ends.len()).filter(|k| !named.contains(k)).map(|k| ends[k]).collect();
        let typed = |k: &usize| {
            let c = &whole[*k];
            types.iter().any(|(count, r)| named.len() <= *count && r[across + 2] - r[across] >= r[along + 2] - r[along] && r[across] <= c.to && c.from <= r[across + 2] && r[along] - TYPE_BESIDE <= c.at && c.at <= r[along + 2] + TYPE_BESIDE)
        };
        let cable: Vec<usize> = more.iter().copied().filter(typed).collect();
        if let (true, [cable], Some(first)) = (more.len() <= 2, &cable[..], named.first()) {
            out.push((p.point(whole[ends[*first]].at), lines[bar].1.iter().chain(&lines[*cable].1).copied().collect()));
        }
    }
    out
}

/// A half circle that stands on a line: whether this line is level, whether it bulges forth, where the line is, from where to
/// where along it, and how far it bulges.
type HalfTurn = (bool, bool, f64, f64, f64, f64);

/// The winding of a current transformer: half circles in a row to one side of a conductor that passes them all. Its leads
/// begin on this conductor, which goes through the transformer and has no connection with them. The first and the last end
/// of each with the way the half circles bulge, and how far.
fn windings(paths: &Paths, pieces: &[Piece]) -> Vec<(Point, Dir, f64)> {
    let bow = |s: &Segment| -> Option<(Point, Point, Point)> {
        match s {
            Segment::Bezier(q) => Some((q[0], q[3], [0, 1].map(|k| (q[0][k] + 3.0 * q[1][k] + 3.0 * q[2][k] + q[3][k]) / 8.0))),
            Segment::Arc { c, a, b, r, start, end } => {
                let (sin, cos) = ((start + end) / 2.0).to_radians().sin_cos();
                Some((*a, *b, [c[0] + r * cos, c[1] + r * sin]))
            }
            _ => None,
        }
    };
    // A half circle may be drawn as two quarters, which meet in its middle.
    let two = |s: &[Segment]| {
        let ((a, b, _), (c, d, _)) = (bow(&s[0])?, bow(&s[1])?);
        [(a, b, c, d), (a, b, d, c), (b, a, c, d), (b, a, d, c)].into_iter().find(|q| dist(q.1, q.2) <= TOUCH).map(|q| (q.0, q.3, q.1))
    };
    let bows = paths.iter().filter(|(_, p)| p.fill.is_none() && p.stroke.is_some()).flat_map(|(_, p)| p.segments.iter().filter_map(bow).chain(p.segments.windows(2).filter_map(two)));
    let halves = bows.filter_map(|(a, b, middle)| {
        let level = (a[1] - b[1]).abs() <= TOUCH;
        let (along, across) = (usize::from(!level), usize::from(level));
        let (long, deep) = ((a[along] - b[along]).abs(), middle[across] - a[across]);
        let round = HALF_TURN.contains(&long) && (a[across] - b[across]).abs() <= TOUCH && (deep.abs() / long - 0.5).abs() <= 0.15;
        round.then(|| (level, deep > 0.0, a[across], a[along].min(b[along]), a[along].max(b[along]), deep.abs()))
    });
    let mut rows: Vec<Vec<HalfTurn>> = Vec::new();
    let mut halves: Vec<HalfTurn> = halves.collect();
    halves.sort_by(|a, b| a.3.total_cmp(&b.3));
    // The rows by where they end: a page may have thousands of letters of curves.
    let mut last: HashMap<(bool, bool, (i64, i64)), usize> = HashMap::new();
    for h in halves {
        let before = around(cell([h.2, h.3])).filter_map(|c| last.get(&(h.0, h.1, c)).copied()).find(|k| rows[*k].last().is_some_and(|l| (l.2 - h.2).abs() <= TOUCH && (l.4 - h.3).abs() <= TOUCH));
        let k = before.unwrap_or(rows.len());
        if k == rows.len() {
            rows.push(Vec::new());
        }
        rows[k].push(h);
        last.insert((h.0, h.1, cell([h.2, h.4])), k);
    }
    rows.retain(|r| r.len() > 1);
    if rows.is_empty() {
        return Vec::new();
    }
    let whole = whole_lines(pieces);
    rows.iter().flat_map(|r| {
        let (level, forth, at, from, deep) = (r[0].0, r[0].1, r[0].2, r[0].3, r[0].5);
        let to = r[r.len() - 1].4;
        let passed = whole.iter().any(|(p, _)| p.level == level && (p.at - at).abs() <= TOUCH && p.from < from - TOUCH && to + TOUCH < p.to);
        let way = match (level, forth) {
            (true, true) => Dir::Down,
            (true, false) => Dir::Up,
            (false, true) => Dir::Right,
            (false, false) => Dir::Left,
        };
        [from, to].into_iter().filter(move |_| passed).map(move |e| (if level { [e, at] } else { [at, e] }, way, deep))
    }).collect()
}

/// The end of a curve, the way it goes on from there, and whether that is only roughly so.
type CurveEnd = (Point, Point, bool);
/// Where the leg of a symbol goes on, its direction, its length and its width.
type Leg = (Point, Dir, f64, Width);

/// Nothing but curves that close: the circle of a terminal in the pieces a reader makes of it. A line that leads
/// to it is no side of an outline.
fn is_round(p: &Path) -> bool {
    let ends = |s: &Segment| match s {
        Segment::Bezier(q) => Some([q[0], q[3]]),
        Segment::Arc { a, b, .. } => Some([*a, *b]),
        _ => None,
    };
    let Some(ends) = p.segments.iter().map(ends).collect::<Option<Vec<_>>>() else { return false };
    let all: Vec<Point> = ends.concat();
    ends.len() > 1 && all.iter().all(|p| all.iter().filter(|q| dist(*p, **q) <= SKEW).count() > 1)
}

/// The ends of the curves that may be the rounded corners of an outline. An area without a line around it is a letter or a
/// ground.
fn curve_ends(paths: &Paths) -> HashMap<(i64, i64), Vec<CurveEnd>> {
    let mut out: HashMap<_, Vec<_>> = HashMap::new();
    let mut add = |end: Point, to: Point, rough: bool| {
        if dist(end, to) > 1e-6 {
            out.entry(cell(end)).or_default().push((end, [to[0] - end[0], to[1] - end[1]], rough));
        }
    };
    let with_round = paths.iter().filter(|(_, p)| p.stroke.is_some()).map(|(_, p)| (p, is_round(p)));
    for (s, round) in with_round.flat_map(|(p, round)| p.segments.iter().map(move |s| (s, round))) {
        match s {
            Segment::Bezier(p) => {
                add(p[0], p[1], false);
                add(p[3], p[2], false);
            }
            Segment::Arc { c, a, b, r, start, end } => {
                let (sin, cos) = ((start + end) / 2.0).to_radians().sin_cos();
                let middle = [c[0] + r * cos, c[1] + r * sin];
                for p in [*a, *b] {
                    // Only the sides of a belt go on from a circle.
                    let along = [c[1] - p[1], p[0] - c[0]];
                    let way = (along[0] * (middle[0] - p[0]) + along[1] * (middle[1] - p[1])).signum();
                    add(p, if round { [0, 1].map(|k| p[k] + way * along[k]) } else { middle }, !round);
                }
            }
            _ => {}
        }
    }
    out
}

/// Two curves at the end of a conductor that show it broken off, as it goes on elsewhere: where they meet, whether they lie
/// across an upright one, and their paths.
pub struct Break {
    pub at: Point,
    pub level: bool,
    pub paths: [usize; 2],
}

/// A half of such a mark from one of its ends: its path, that end, and the ways to the other end and to its middle.
type Half = (usize, Point, Point, Point);
/// A slanted stroke of a twisted pair: the path, its ends, and the end of a conductor at each and whether that is steep.
type Crossing = (usize, Point, Point, [(usize, bool); 2]);

/// The marks `~` of conductors broken off: two single curves alone that meet, as long as each other, to opposite sides
/// and bent opposite ways. Where a line goes on from their other ends they are the edge of a body.
pub fn breaks(paths: &Paths) -> Vec<Break> {
    let mut ends: HashMap<(i64, i64), Vec<Half>> = HashMap::new();
    let mut all = Vec::new();
    for (id, p) in paths.iter().filter(|(_, p)| p.fill.is_none() && p.stroke.is_some()) {
        let [s] = &p.segments[..] else { continue };
        let middle = match s {
            Segment::Bezier(q) => [0, 1].map(|k| (q[0][k] + 3.0 * q[1][k] + 3.0 * q[2][k] + q[3][k]) / 8.0),
            Segment::Arc { c, r, start, end, .. } => {
                let (sin, cos) = ((start + end) / 2.0).to_radians().sin_cos();
                [c[0] + r * cos, c[1] + r * sin]
            }
            _ => continue,
        };
        let Some((a, b)) = s.ends().filter(|(a, b)| BREAK_HALF.contains(&dist(*a, *b))) else { continue };
        for (from, to) in [(a, b), (b, a)] {
            let v = |q: Point| [q[0] - from[0], q[1] - from[1]];
            ends.entry(cell(from)).or_default().push((*id, from, v(to), v(middle)));
            all.push((*id, from, v(to), v(middle)));
        }
    }
    // Where any line or curve ends.
    let mut tips: HashMap<(i64, i64), Vec<(usize, Point)>> = HashMap::new();
    for (id, p) in paths.iter().filter(|(_, p)| !all.is_empty() && p.fill.is_none() && p.stroke.is_some()) {
        for (a, b) in p.segments.iter().filter_map(Segment::ends) {
            tips.entry(cell(a)).or_default().push((*id, a));
            tips.entry(cell(b)).or_default().push((*id, b));
        }
    }
    let mut out = Vec::new();
    for (id, at, to, bent) in all {
        let there: Vec<_> = around(cell(at)).filter_map(|c| ends.get(&c)).flatten().filter(|e| dist(e.1, at) <= TOUCH && !(e.0 == id && e.1 == at)).collect();
        let [&(other, _, back, over)] = there[..] else { continue };
        if other <= id {
            continue;
        }
        let k = usize::from(to[0].abs() < to[1].abs());
        let long = to[0].hypot(to[1]);
        let across = |v: Point| v[1 - k].abs() <= BREAK_ASLANT * long;
        let goes_on = |v: Point| {
            let tip = [at[0] + v[0], at[1] + v[1]];
            around(cell(tip)).filter_map(|c| tips.get(&c)).flatten().any(|e| e.0 != id && e.0 != other && dist(e.1, tip) <= TOUCH)
        };
        if across(to) && across(back) && !goes_on(to) && !goes_on(back) && (long - back[0].hypot(back[1])).abs() <= BREAK_ASLANT * long && to[k] * back[k] < 0.0 && bent[1 - k] * over[1 - k] < 0.0 {
            out.push(Break { at, level: k == 0, paths: [id, other] });
        }
    }
    out
}

/// A line or a curve of the path at this place in the list, from one end to the other.
type Side = (usize, Point, Point);

/// The lines and curves of outlines drawn as paths of their own, such as the body of a module with wavy edges: a ring of
/// single ones, each end of which meets exactly one other, at least one of them a curve. A dot on a side shows conductors.
fn round_outlines(paths: &Paths, dots: &[(Point, usize)]) -> HashSet<usize> {
    let mut ends: HashMap<(i64, i64), Vec<Side>> = HashMap::new();
    let mut curves: Vec<Side> = Vec::new();
    for (k, (_, p)) in paths.iter().enumerate().filter(|(_, (_, p))| p.fill.is_none() && p.stroke.is_some()) {
        for s in &p.segments {
            let Some((a, b)) = s.ends() else { continue };
            ends.entry(cell(a)).or_default().push((k, a, b));
            ends.entry(cell(b)).or_default().push((k, b, a));
        }
        if let ([Segment::Bezier(_) | Segment::Arc { .. }], Some((a, b))) = (&p.segments[..], p.segments.first().and_then(Segment::ends)) {
            curves.push((k, a, b));
        }
    }
    let mut out = HashSet::new();
    for (first, start, end) in curves {
        if out.contains(&paths[first].0) || dist(start, end) <= TOUCH {
            continue;
        }
        let pen = &paths[first].1.stroke;
        let (mut ring, mut tip, mut sides) = (vec![first], end, Vec::new());
        while ring.len() <= OUTLINE && dist(tip, start) > TOUCH {
            let last = ring[ring.len() - 1];
            let mut there = around(cell(tip)).filter_map(|c| ends.get(&c)).flatten().filter(|e| e.0 != last && dist(e.1, tip) <= TOUCH);
            let (Some(&(next, from, to)), None) = (there.next(), there.next()) else { break };
            let p = paths[next].1;
            if ring.contains(&next) || p.segments.len() != 1 || p.stroke != *pen {
                break;
            }
            if matches!(p.segments[0], Segment::Line(..)) {
                sides.push((from, to));
            }
            ring.push(next);
            tip = to;
        }
        // Where the ring closes, only its first and its last line may end.
        let closed = dist(tip, start) <= TOUCH && around(cell(start)).filter_map(|c| ends.get(&c)).flatten().filter(|e| dist(e.1, start) <= TOUCH).count() == 2;
        let dotted = || dots.iter().any(|d| sides.iter().any(|(a, b)| crate::labels::from_line(d.0, *a, *b) <= TOUCH));
        if closed && sides.len() >= 2 && !dotted() {
            out.extend(ring.into_iter().map(|k| paths[k].0));
        }
    }
    out
}

/// What the drawing leaves open or shows in a way that is not taken over.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Doubt {
    /// Whether lines are joined here is not clear; they are not.
    Connection,
    /// Several texts could be the number of a wire.
    Number,
    /// A conductor ends without anything there.
    OpenEnd,
    /// Lines drawn like conductors that lead nowhere stay graphics.
    Graphics,
    /// Lines inside the box of a device that may be conductors.
    InBox,
    /// Lines that enclose several areas, as in a table.
    Table,
    /// The cores of a cable run into one line; they are not connected.
    Bundle,
}

#[derive(Clone, Debug)]
pub struct Finding {
    pub doubt: Doubt,
    pub at: Point,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct Wire {
    pub a: Point,
    pub b: Point,
    pub width: Width,
    pub color: Rgb,
    pub dashed: bool,
    pub paths: Vec<usize>,
    pub number: Option<String>,
    /// The texts showing its number.
    pub texts: Vec<usize>,
    /// Drawn like a conductor, but none.
    pub graphic: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeKind {
    Corner,
    Straight,
    Branch,
    Dot,
}

#[derive(Clone, Debug)]
pub struct Node {
    pub at: Point,
    pub kind: NodeKind,
    pub wires: Vec<usize>,
}

/// A loose end of a wire.
#[derive(Clone, Copy, Debug)]
pub struct End {
    pub wire: usize,
    pub at: Point,
    /// From the end into the wire.
    pub dir: Dir,
}

#[derive(Clone, Debug)]
pub struct Net {
    pub wires: Vec<usize>,
    pub ends: Vec<Point>,
    /// Taken over as an electrical net.
    pub real: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Wiring {
    pub wires: Vec<Wire>,
    pub nodes: Vec<Node>,
    /// Where wires cross without being joined, and these wires.
    pub crossings: Vec<(Point, Vec<usize>)>,
    pub ends: Vec<End>,
    pub nets: Vec<Net>,
    pub net_of: Vec<usize>,
    pub findings: Vec<Finding>,
    /// Wires with several texts that may be their number, and these texts.
    pub unnumbered: Vec<(usize, Vec<String>)>,
    /// The paths of each step in a line that is drawn like the heater of a relay, where they show nothing else and a
    /// conductor leads there from both sides.
    pub heaters: Vec<Vec<usize>>,
    /// The dots on the line of a cable, which belong to its drawing.
    pub cable_dots: Vec<Point>,
}

/// Lines that cannot be told in print from the side of a closed outline they lie on, where conductors end at several places
/// from outside: they would join them. Such a line may be the end of one of these, and the box drawn in single lines:
/// `single` are the lines of symbols. A dot shows a conductor.
fn on_sides(st: &[Piece], all: &Paths, single: &[Piece], dots: &[(Point, usize)]) -> HashSet<usize> {
    let row = |v: f64| (v / TOUCH).round() as i64;
    let whole = |p: &Path| if let [Segment::Rect(..)] = p.segments[..] { p.bounds() } else { rectangle(p) };
    let single: Vec<Piece> = merged(single.iter().filter(|p| p.dash.is_empty()).cloned().collect());
    // The sides at the top, at the bottom, at the left and at the right, with the way out of the box.
    let mut sides: HashMap<(bool, i64), Vec<(Piece, f64)>> = HashMap::new();
    let boxes = all.iter().filter(|p| !p.1.form && p.1.role != Role::Conductor && p.1.stroke.is_some()).filter_map(|(id, p)| {
        let r = whole(p)?;
        let c = [[r[0], r[1]], [r[2], r[1]], [r[2], r[3]], [r[0], r[3]]];
        Some([(0, 1, true), (3, 2, true), (0, 3, false), (1, 2, false)].map(|(i, j, level)| Piece::new(c[i], c[j], level, p, *id)))
    });
    for four in boxes.chain(rings(&single).into_iter().map(|r| r.map(|k| single[k].clone()))) {
        let way = |k: usize| if four[k].at < four[k ^ 1].at { -1.0 } else { 1.0 };
        for (k, l) in four.iter().enumerate().filter(|l| l.1.dash.is_empty()) {
            sides.entry((l.level, row(l.at))).or_default().push((l.clone(), way(k)));
        }
    }
    let near = |level: bool, at: f64| (-1..=1).map(move |d| (level, row(at) + d));
    let same = |p: &Piece, l: &Piece| (p.at - l.at).abs() <= TOUCH && l.from - TOUCH <= p.from && p.to <= l.to + TOUCH && p.width <= l.width && p.color == l.color && !p.paths.iter().any(|i| l.paths.contains(i));
    // The lines on a side by their place, each with the ways out there.
    let mut on: BTreeMap<usize, Vec<f64>> = BTreeMap::new();
    for (k, p) in st.iter().enumerate().filter(|p| p.1.dash.is_empty() && !dots.iter().any(|d| p.1.holds(d.0))) {
        let ways: Vec<f64> = near(p.level, p.at).filter_map(|c| sides.get(&c)).flatten().filter(|l| same(p, &l.0)).map(|l| l.1).collect();
        if !ways.is_empty() {
            on.insert(k, ways);
        }
    }
    let mut ends: HashMap<(bool, i64), Vec<(Point, f64)>> = HashMap::new();
    let mut rows: HashMap<(bool, i64), Vec<usize>> = HashMap::new();
    for (k, p) in st.iter().enumerate() {
        if on.contains_key(&k) {
            rows.entry((p.level, row(p.at))).or_default().push(k);
            continue;
        }
        for (tip, far) in [(p.a(), p.to), (p.b(), p.from)] {
            ends.entry((!p.level, row(if p.level { tip[0] } else { tip[1] }))).or_default().push((tip, far));
        }
    }
    // Several in a row are one, as where each cell of a strip has its own.
    let mut union = Union::new(st.len());
    for (k, p) in on.keys().map(|k| (*k, &st[*k])) {
        for j in near(p.level, p.at).filter_map(|c| rows.get(&c)).flatten().filter(|j| st[**j].from <= p.to + TOUCH && p.from <= st[**j].to + TOUCH) {
            union.join(k, *j);
        }
    }
    let mut reached: HashMap<usize, (f64, f64)> = HashMap::new();
    for (k, ways) in &on {
        let p = &st[*k];
        for (tip, far) in near(p.level, p.at).filter_map(|c| ends.get(&c)).flatten() {
            if p.holds(*tip) && ways.iter().any(|way| (far - p.at) * way > TOUCH) {
                let (v, r) = (p.along(*tip).0, reached.entry(union.find(*k)).or_insert((f64::MAX, f64::MIN)));
                *r = (r.0.min(v), r.1.max(v));
            }
        }
    }
    on.into_keys().filter(|k| reached.get(&union.find(*k)).is_some_and(|r| r.1 - r.0 > 2.0 * TOUCH)).collect()
}

/// Recognises the wires among `paths` in the line widths `widths`, those in `without` left out.
pub fn recognise(all: &Paths, texts: &[Text], widths: &BTreeSet<Width>, without: &HashSet<usize>) -> Wiring {
    with_joints(all, texts, widths, without, &[])
}

/// The same, where the document draws joints on purpose at `joints`: they are never taken for the line of a cable.
/// A place that is there twice has branches to both sides of a conductor that goes on.
pub fn with_joints(all: &Paths, texts: &[Text], widths: &BTreeSet<Width>, without: &HashSet<usize>, joints: &[Point]) -> Wiring {
    let mut out = Wiring::default();
    let (every, mut dots) = candidates(all);
    let mut raw: Vec<Piece> = every.iter().filter(|p| !without.contains(&p.paths[0])).cloned().collect();
    dots.retain(|d| !without.contains(&d.1));
    let legs_of_symbols: Vec<Piece> = every.iter().filter(|p| without.contains(&p.paths[0])).cloned().collect();
    // The sides of outlines with rounded corners are no conductors.
    let curves = curve_ends(all);
    let on_layer: HashSet<usize> = all.iter().filter(|p| p.1.role == Role::Conductor).map(|p| p.0).collect();
    let sure = |p: &Piece| p.paths.iter().any(|i| on_layer.contains(i));
    if !curves.is_empty() {
        // The ring some programs draw in a dot is no corner, and no line to a dot the side of an outline.
        let joints: HashSet<(i64, i64)> = dots.iter().flat_map(|d| around(cell(d.0))).collect();
        let marks = breaks(all);
        let broken = |p: &Piece| [p.a(), p.b()].iter().any(|e| marks.iter().any(|m| m.level != p.level && dist(m.at, *e) <= TOUCH));
        let bends = |end: Point, inner: Point| {
            if joints.contains(&cell(end)) && dots.iter().any(|d| dist(d.0, end) <= TOUCH) {
                return false;
            }
            let l = [end[0] - inner[0], end[1] - inner[1]];
            let long = l[0].hypot(l[1]).max(TOUCH);
            // Some corners begin a trace farther on in the row of the side.
            let on = [end[0] + l[0] / long * ROUND_GAP, end[1] + l[1] / long * ROUND_GAP];
            let places: BTreeSet<(i64, i64)> = around(cell(end)).chain(around(cell(on))).collect();
            places.iter().filter_map(|c| curves.get(c)).flatten().any(|(p, t, rough)| {
                let n = long * t[0].hypot(t[1]);
                let gap = !*rough && dist(*p, end) <= ROUND_GAP && crate::labels::from_line(*p, end, on) <= SKEW;
                (dist(*p, end) <= TOUCH || gap) && n > 0.0 && (l[0] * t[0] + l[1] * t[1]) / n > if *rough { 0.3 } else { 0.98 }
            })
        };
        let round = round_outlines(all, &dots);
        raw.retain(|p| sure(p) || !(round.contains(&p.paths[0]) || bends(p.a(), p.b()) && bends(p.b(), p.a()) && !broken(p)));
    }
    let width: HashMap<usize, f64> = all.iter().filter_map(|(id, p)| Some((*id, ink(p)?.1))).collect();
    settle(&mut dots, &width, &mut raw, |p| p.dash.len() < 4 && (widths.contains(&p.width) || sure(p)));
    let plain = |list: &[Piece]| -> Vec<Piece> { list.iter().filter(|p| (widths.contains(&p.width) || sure(p)) && p.dash.len() < 4).cloned().collect() };
    let (marks, mut open) = (Marks { joints: joints.to_vec(), ..Marks::of(all, texts) }, Vec::new());
    let short = short_dots(all, &raw, without, &marks);
    let tips = Tips::of(all.iter().map(|p| p.1));
    let single = merged_but(raw.clone(), &|s, t| ends_of_their_own(s, t, &tips));
    let lines = dashed(with_short_dots(over_gaps(single, &marks, &dots, widths), short, &marks), &marks, &mut open);
    // A line drawn a trace beside the others may fill the gap.
    let filled = |at: Point| lines.iter().any(|l| crate::labels::from_line(at, l.a(), l.b()) <= SKEW);
    for (at, _) in open.iter().filter(|o| widths.contains(&o.1) && !filled(o.0)) {
        out.findings.push(Finding { doubt: Doubt::Connection, at: at.map(r3), text: "Pieces of lines in a row may be a dashed conductor; they are not connected".to_string() });
    }
    let mut st = plain(&lines);
    // The ends as drawn: where ends from both directions meet at a crossing, it is not clear.
    let mut drawn: HashMap<(i64, i64), [bool; 2]> = HashMap::new();
    for p in raw.iter().filter(|p| widths.contains(&p.width) || sure(p)) {
        for e in [p.a(), p.b()] {
            drawn.entry(cell(e)).or_default()[usize::from(p.level)] = true;
        }
    }
    // The lines of the form close the tables that end at them, also those of a frame that is one rectangle.
    let lines_of = |p: &Path| p.segments.iter().flat_map(|s| match s {
        Segment::Rect(a, b) => {
            let c = [*a, [b[0], a[1]], *b, [a[0], b[1]]];
            (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect()
        }
        s => vec![s.clone()],
    }).collect();
    let form: Vec<(usize, Path)> = all.iter().filter(|p| p.1.form).map(|(i, p)| (*i, Path { role: Role::Open, segments: lines_of(p), ..(*p).clone() })).collect();
    let rim = merged(candidates(&form.iter().map(|(i, p)| (*i, p)).collect::<Vec<_>>()).0);
    let of_form: HashSet<usize> = form.iter().map(|f| f.0).collect();
    let joined = merged([every.clone(), rim.clone()].concat());
    let cells = rows_of_cells(&joined, |p| p.paths.iter().any(|i| !without.contains(i)), |p| p.paths.iter().any(|i| of_form.contains(i)));
    let ruled = ruled(&joined, all, &dots);
    let mut grids = if without.is_empty() {
        tables(&[st.clone(), plain(&rim)].concat(), &[lines.clone(), rim].concat(), &dots)
    } else {
        // Conductors between devices enclose areas together with their outlines, a table is divided within its frame by
        // solid lines. A dashed one across a device parts what is in it.
        let whole = merged([every.clone(), rim.clone()].concat());
        let other = |p: &&Piece| p.paths.iter().any(|i| !without.contains(i));
        // The lines that divide a box, looked up by where they begin and end.
        let mut spans: HashMap<(bool, (i64, i64)), Vec<&Piece>> = HashMap::new();
        for p in &whole {
            spans.entry((p.level, cell([p.from, p.to]))).or_default().push(p);
        }
        let dividing = |r: &Rect| -> Vec<&Piece> {
            let spans = &spans;
            let of = |level: bool| around(cell([r[usize::from(!level)], r[usize::from(!level) + 2]])).filter_map(move |c| spans.get(&(level, c)));
            of(true).chain(of(false)).flatten().copied().filter(|p| divides(p, *r)).collect()
        };
        let undivided = |r: &Rect| !dividing(r).iter().any(|p| p.dash.is_empty() && other(p));
        let outlines: Vec<Rect> = all.iter().filter(|p| without.contains(&p.0)).filter_map(|p| rectangle(p.1)).filter(undivided).collect();
        let whole_box = |p: &Path| if let [Segment::Rect(..)] = p.segments[..] { p.bounds() } else { rectangle(p) };
        let own: Vec<Piece> = whole.iter().filter(|p| p.dash.is_empty() && !other(p)).cloned().collect();
        let same = |r: &Rect, o: &Rect| (0..4).all(|k| (r[k] - o[k]).abs() <= TOUCH);
        let mut boxes: Vec<Rect> = all.iter().filter(|p| without.contains(&p.0)).filter_map(|p| whole_box(p.1)).collect();
        for [i, j, ..] in rings(&own) {
            let r = [own[i].from, own[i].at.min(own[j].at), own[i].to, own[i].at.max(own[j].at)];
            if !boxes.iter().any(|o| same(&r, o)) {
                boxes.push(r);
            }
        }
        let sheet = form.iter().filter_map(|p| p.1.bounds()).reduce(crate::page::union);
        // Cells of a table have a whole side in common.
        let corners = |r: &Rect| [[r[0], r[1]], [r[2], r[1]], [r[0], r[3]], [r[2], r[3]]];
        let mut met: HashMap<(i64, i64), Vec<&Rect>> = HashMap::new();
        for r in &outlines {
            corners(r).iter().for_each(|p| met.entry(cell(*p)).or_default().push(r));
        }
        let in_common = |r: &Rect, o: &Rect| corners(r).iter().filter(|p| corners(o).iter().any(|q| dist(**p, *q) <= TOUCH)).count();
        let of_table = |r: &Rect| corners(r).iter().flat_map(|p| around(cell(*p))).filter_map(|c| met.get(&c)).flatten().any(|o| in_common(r, o) == 2);
        let mut sides: HashMap<(usize, (i64, i64)), Vec<&Rect>> = HashMap::new();
        for (k, r) in boxes.iter().flat_map(|r| [(0, r), (1, r)]) {
            sides.entry((k, cell([r[k], r[k + 2]]))).or_default().push(r);
        }
        // The boxes of a list: many in a row, a few with others beside them in two more rows at least, or one that several
        // lines divide.
        let listed: Vec<Rect> = boxes.iter().filter(|r| {
            let alike = |k: usize| around(cell([r[k], r[k + 2]])).filter_map(|c| sides.get(&(k, c))).flatten().filter(|o| (r[k] - o[k]).abs() <= TOUCH && (r[k + 2] - o[k + 2]).abs() <= TOUCH).collect::<Vec<_>>();
            let in_row = (0..2).any(|k| {
                let row = alike(1 - k);
                row.iter().any(|o| (o[k] - r[k + 2]).abs().min((o[k + 2] - r[k]).abs()) <= TOUCH) && (row.len() >= LIST_LONG || row.len() >= LIST && alike(k).len() > 2)
            });
            let across = dividing(r);
            in_row || across.len() > 2 || across.iter().filter(|p| other(p)).count() > 1
        }).copied().collect();
        // From the boxes of devices conductors lead away, to something that is no side of another one; the lines at a list
        // all end at its boxes or at other closed lines. A third of a row is enough.
        let solid: Vec<Piece> = whole.iter().filter(|p| p.dash.is_empty()).cloned().collect();
        let closed: Vec<Rect> = rings(&solid).into_iter().map(|[i, j, ..]| [solid[i].from, solid[i].at.min(solid[j].at), solid[i].to, solid[i].at.max(solid[j].at)]).chain(listed.iter().copied()).collect();
        let on_side = |p: Point, r: &Rect| (0..2).all(|k| r[k] - TOUCH <= p[k] && p[k] <= r[k + 2] + TOUCH) && (0..2).any(|k| (p[k] - r[k]).abs().min((p[k] - r[k + 2]).abs()) <= TOUCH);
        let conductors: Vec<&Piece> = whole.iter().filter(other).filter(|p| !p.paths.iter().any(|i| form.iter().any(|f| f.0 == *i))).collect();
        let led: Vec<Rect> = listed.iter().filter(|r| conductors.iter().any(|p| {
            let k = usize::from(!p.level);
            let beyond = |from: f64, to: f64| r[k] - TOUCH <= from && from <= r[k + 2] + TOUCH && !(r[k] - TOUCH..=r[k + 2] + TOUCH).contains(&to);
            let free = |to: Point| !closed.iter().any(|o| on_side(to, o) && !(on_side(p.a(), o) && on_side(p.b(), o)));
            r[1 - k] + TOUCH < p.at && p.at < r[3 - k] - TOUCH && (beyond(p.from, p.to) && free(p.b()) || beyond(p.to, p.from) && free(p.a()))
        })).copied().collect();
        let of_devices: Vec<Rect> = listed.iter().filter(|r| (0..2).any(|k| {
            let row = |all: &[Rect]| all.iter().filter(|o| (r[k] - o[k]).abs() <= TOUCH && (r[k + 2] - o[k + 2]).abs() <= TOUCH).count();
            3 * row(&led) >= row(&listed)
        })).copied().collect();
        let listed: Vec<Rect> = listed.into_iter().filter(|r| !of_devices.iter().any(|o| within(*r, *o, TOUCH))).collect();
        let outlines: Vec<Rect> = outlines.iter().filter(|r| !of_table(r)).copied().collect();
        st.retain(|p| p.dash.is_empty() || !outlines.iter().any(|r| divides(p, *r)));
        // Lines of symbols close no area on the sheet either, or conductors between two symbols would be a table with them.
        let devices: HashSet<usize> = all.iter().filter(|p| without.contains(&p.0)).filter(|p| p.1.bounds().is_some_and(|b| {
            outlines.iter().any(|r| within(b, *r, TOUCH)) || sheet.is_some_and(|r| within(b, r, TOUCH)) && !listed.iter().any(|r| within(b, *r, TOUCH))
        })).map(|p| p.0).collect();
        let whole = dashed(merged(every.into_iter().filter(|p| !devices.contains(&p.paths[0])).chain(rim).collect()), &marks, &mut Vec::new());
        tables(&plain(&whole), &whole, &dots)
    };
    grids.extend(ruled);
    let meshes = grids.len();
    grids.extend(cells);
    // What is taken away as a table or a box may have gone on from the rest.
    let mut lost: Vec<Piece> = Vec::new();
    let mut dotted: HashSet<usize> = HashSet::new();
    let mut of_path: HashMap<usize, Vec<usize>> = HashMap::new();
    for (k, p) in st.iter().enumerate() {
        p.paths.iter().for_each(|i| of_path.entry(*i).or_default().push(k));
    }
    let mut left = vec![true; st.len()];
    for (n, paths) in grids.into_iter().enumerate() {
        let closed = paths.iter().any(|i| of_form.contains(i));
        let mut paths: HashSet<usize> = paths.into_iter().filter(|i| !on_layer.contains(i) && !of_form.contains(i)).collect();
        if closed {
            // A conductor may lead from one side of the form to the other: a line with a dot is one, and a line of a table
            // meets others of it.
            let still = || st.iter().zip(&left).filter(|p| *p.1).map(|p| p.0);
            let dotted: HashSet<usize> = still().filter(|p| dots.iter().any(|d| p.holds(d.0))).flat_map(|p| p.paths.iter().copied()).collect();
            paths.retain(|i| !dotted.contains(i));
            let on: Vec<&Piece> = still().filter(|p| p.paths.iter().any(|q| paths.contains(q))).collect();
            let alone = on.iter().enumerate().filter(|(k, p)| !on.iter().enumerate().any(|(j, q)| j != *k && meeting(p, q).is_some()));
            let alone: HashSet<usize> = alone.flat_map(|(_, p)| p.paths.iter().copied()).collect();
            paths.retain(|i| !alone.contains(i));
        }
        if paths.is_empty() {
            continue;
        }
        let here: BTreeSet<usize> = paths.iter().filter_map(|i| of_path.get(i)).flatten().copied().filter(|k| left[*k]).collect();
        let part: Vec<Piece> = here.iter().map(|k| st[*k].clone()).collect();
        if joined_by_dots(&part, &dots) {
            dotted.extend(paths);
            continue;
        }
        for k in here.into_iter().filter(|k| !sure(&st[*k])) {
            left[k] = false;
            lost.push(st[k].clone());
        }
        // Strips and devices with such rows stand in circuits: all of them do not make the page one of tables.
        if n >= meshes && out.findings.iter().any(|f| f.doubt == Doubt::Table) {
            continue;
        }
        let at = all.iter().filter(|p| paths.contains(&p.0)).filter_map(|p| p.1.bounds()).reduce(crate::page::union).unwrap_or_default();
        out.findings.push(Finding { doubt: Doubt::Table, at: [r3(at[0]), r3(at[1])], text: "Lines as wide as conductors enclosing several areas (a table, frame or strip) are not taken over as conductors".to_string() });
    }
    let mut left = left.into_iter();
    st.retain(|_| left.next().unwrap_or(true));
    let thick = side_by_side(&st);
    if let Some(p) = thick.iter().next().map(|k| &st[*k]) {
        out.findings.push(Finding { doubt: Doubt::Connection, at: p.a().map(r3), text: "Lines drawn side by side as one thick line may be a cable; they join nothing".to_string() });
    }
    let mut k = 0;
    st.retain(|p| {
        k += 1;
        sure(p) || !thick.contains(&(k - 1))
    });
    // Conductors with a dot may go round as the sides of a box do.
    let round = |p: &Piece| p.paths.iter().any(|i| dotted.contains(i)) && dots.iter().any(|d| p.holds(d.0));
    let mut boxed: HashSet<usize> = rings(&st).into_iter().filter(|r| !r.iter().any(|k| round(&st[*k]))).flatten().collect();
    // The sides of a device may be drawn in pieces from one conductor that ends at it to the next.
    let (sides, whole): (Vec<Vec<usize>>, Vec<Piece>) = whole_lines(&st).into_iter().map(|(l, on)| (on, l)).unzip();
    let side = |k: &usize| whole[*k].length() <= BOXED && !dots.iter().any(|d| whole[*k].holds(d.0));
    // A longer one is that of a strip or a plug where the numbers of the conductors that end at one side count on.
    let on_cores = core_numbers(texts);
    let grid = Grid::new(&whole);
    let long = |r: &[usize; 4]| !on_cores.is_empty() && r.iter().all(|k| !dots.iter().any(|d| whole[*k].holds(d.0))) && r.iter().any(|k| counted(&whole, &grid, &whole[*k], r, &on_cores).is_some());
    boxed.extend(rings(&whole).into_iter().filter(|r| r.iter().all(side) || long(r)).flatten().flat_map(|k| sides[k].iter().copied()));
    lost.extend(st.iter().enumerate().filter(|(k, p)| !sure(p) && boxed.contains(k)).map(|(_, p)| p.clone()));
    let mut k = 0;
    st.retain(|p| {
        k += 1;
        sure(p) || !boxed.contains(&(k - 1))
    });
    let hidden = on_sides(&st, all, &legs_of_symbols, &dots);
    let mut k = 0;
    st.retain(|p| {
        k += 1;
        sure(p) || !hidden.contains(&(k - 1))
    });
    let found = heaters(&st, &dots);
    for (at, _) in &found {
        out.findings.push(Finding { doubt: Doubt::Connection, at: at.map(r3), text: "A small detour of a line is drawn like the heater of a relay; it connects nothing".to_string() });
    }
    out.heaters = found.iter().filter(|h| !h.1.iter().any(|k| sure(&st[*k]))).filter_map(|h| heater_alone(&st, &h.1)).collect();
    let heater: HashSet<usize> = found.into_iter().flat_map(|h| h.1).collect();
    let mut k = 0;
    st.retain(|p| {
        k += 1;
        sure(p) || !heater.contains(&(k - 1))
    });
    let by_id: HashMap<usize, &Path> = all.iter().copied().collect();
    let marks = slashes(all);
    let mut shared = overlaid(&st, &by_id, &marks);
    shared.extend(named_apart(&st, texts));
    let (marks_cable, begin) = cables(&st, all, &dots);
    for at in begin {
        out.findings.push(Finding { doubt: Doubt::Connection, at: at.map(r3), text: UNCLEAR.to_string() });
    }
    let on_purpose: Vec<Point> = dots.iter().map(|d| d.0).chain(joints.iter().copied()).collect();
    let (halves, of_line) = cut_at_bars(&st);
    let (mut in_bundle, mut begin) = bundles(&halves, &lines, texts, &on_purpose);
    let gathered = gathered(&halves, &lines, texts, joints);
    for (at, ids) in fans(&halves, texts, &marks, joints, &on_purpose).into_iter().chain(numbered_cores(&halves, texts, joints)).chain(gathered.cables) {
        if ids.iter().any(|k| !in_bundle[*k]) {
            begin.push(at);
        }
        ids.into_iter().for_each(|k| in_bundle[k] = true);
    }
    for at in begin {
        out.findings.push(Finding { doubt: Doubt::Bundle, at: at.map(r3), text: "The cores of a cable run into one line; they are not connected".to_string() });
    }
    let mut path_ends: HashMap<usize, HashSet<(i64, i64)>> = HashMap::new();
    let mut style_ends: [HashSet<(i64, i64)>; 2] = Default::default();
    for p in &st {
        for e in [p.a(), p.b()].map(cell) {
            for q in &p.paths {
                path_ends.entry(*q).or_default().insert(e);
            }
            style_ends[usize::from(!p.dash.is_empty())].insert(e);
        }
    }
    // Cut at the dots and branches: then wires are joined at their ends only.
    let mut cuts: Vec<Point> = dots.iter().map(|d| d.0).chain(st.iter().flat_map(|p| [p.a(), p.b()])).collect();
    // Two lines that go through a slant to both sides have no end there.
    cuts.extend(twice(joints));
    // A cable and its core in one line part where the others begin.
    let bundled: Vec<&Piece> = halves.iter().zip(&in_bundle).filter(|h| *h.1).map(|h| h.0).collect();
    cuts.extend((1..halves.len()).filter(|k| of_line[*k] == of_line[k - 1]).map(|k| halves[k].a()).filter(|p| bundled.iter().any(|b| b.holds(*p))));
    let mut by_cell: HashMap<(i64, i64), Vec<Point>> = HashMap::new();
    for c in &cuts {
        by_cell.entry(((c[0] / CELL).floor() as i64, (c[1] / CELL).floor() as i64)).or_default().push(*c);
    }
    // Lines of one path that overlap and are apart all the same.
    let mut split: HashSet<(usize, usize)> = HashSet::new();
    let mut rows: HashMap<(bool, &[usize], i64), Vec<usize>> = HashMap::new();
    for (k, p) in st.iter().enumerate() {
        rows.entry((p.level, &p.paths, p.row())).or_default().push(k);
    }
    for (i, s) in st.iter().enumerate() {
        let row = (-1..=1).filter_map(|d| rows.get(&(s.level, &s.paths[..], s.row() + d))).flatten().copied();
        split.extend(row.filter(|j| (s.at - st[*j].at).abs() <= SKEW && ends_of_their_own(s, &st[*j], &tips)).flat_map(|j| [(i, j), (j, i)]));
    }
    let mut by_line: Vec<Vec<usize>> = vec![Vec::new(); st.len()];
    for k in (0..halves.len()).filter(|k| in_bundle[*k]) {
        by_line[of_line[k]].push(k);
    }
    let mut of: Vec<usize> = Vec::new();
    let (mut parts, mut cable, mut bundle) = (Vec::new(), Vec::new(), Vec::new());
    for (n, ((p, marks), bundled)) in st.iter().zip(&marks_cable).zip(&by_line).enumerate() {
        let mut at: Vec<f64> = Grid::cells(p).filter_map(|c| by_cell.get(&c)).flatten().filter(|c| p.inside(**c)).map(|c| p.along(*c).0).collect();
        at.extend([p.from, p.to]);
        at.sort_by(f64::total_cmp);
        at.dedup();
        parts.extend(at.windows(2).filter(|w| w[1] - w[0] >= TOUCH).map(|w| Piece { from: w[0], to: w[1], ..p.clone() }));
        of.resize(parts.len(), n);
        cable.resize(parts.len(), *marks);
        bundle.extend(parts[bundle.len()..].iter().map(|q| bundled.iter().any(|k| halves[*k].from <= (q.from + q.to) / 2.0 && (q.from + q.to) / 2.0 <= halves[*k].to)));
    }
    let coils = windings(all, &st);
    let st = parts;
    out.wires = st.iter().map(|p| Wire { a: p.a().map(r3), b: p.b().map(r3), width: p.width, color: p.color, dashed: !p.dash.is_empty(), paths: p.paths.clone(), number: None, texts: Vec::new(), graphic: false }).collect();

    let near = |c: (i64, i64), set: &HashSet<(i64, i64)>| around(c).any(|c| set.contains(&c));
    // Where a path only turns it goes on: another one that lies on it from there leads elsewhere.
    let ends = |q: usize, p: Point| path_ends.get(&q).is_some_and(|e| near(cell(p), e)) && by_id.get(&q).is_none_or(|q| turn(q, p).is_none());
    let mut told: HashSet<(bool, usize, usize)> = HashSet::new();
    let mut may_join = |i: usize, j: usize, p: Point, findings: &mut Vec<Finding>| {
        let c = cell(p);
        let mut doubt = |pair: (bool, usize, usize), text: &str| {
            if told.insert(pair) {
                findings.push(Finding { doubt: Doubt::Connection, at: p.map(r3), text: text.to_string() });
            }
        };
        let on_purpose = joints.iter().any(|j| dist(*j, p) <= TOUCH);
        if !on_purpose && st[i].dash.is_empty() != st[j].dash.is_empty() && !(near(c, &style_ends[0]) && near(c, &style_ends[1])) {
            // A conductor ending on a dashed line: the edge of a location box, not a branch.
            doubt((true, i.min(j), i.max(j)), "A solid and a dashed line meet without a dot; they are not connected");
            return false;
        }
        if split.contains(&(of[i], of[j])) {
            doubt((false, i.min(j), i.max(j)), ON_TOP);
            return false;
        }
        // Conductors drawn close beside each other: one that turns next to another one does not touch it,
        // unless one of them ends on the other.
        let beside = |i: usize, j: usize| {
            let turns_off = |q: &usize| by_id.get(q).and_then(|q| corner(q, p)).is_some_and(|c| (st[j].along(c).1 - st[j].at).abs() > SKEW);
            !st[i].paths.is_empty() && st[i].paths.iter().all(turns_off) && st[j].paths.iter().all(|b| !ends(*b, p) && st[i].paths.iter().all(|a| a != b && by_id.get(a).zip(by_id.get(b)).is_some_and(|(a, b)| !meet(a, b, None))))
        };
        if beside(i, j) || beside(j, i) {
            if let (Some(a), Some(b)) = (st[i].paths.first(), st[j].paths.first()) {
                doubt((false, *a.min(b), *a.max(b)), TURNS_BESIDE);
            }
            return false;
        }
        let pairs: Vec<(usize, usize)> = st[i].paths.iter().flat_map(|a| st[j].paths.iter().map(move |b| (*a.min(b), *a.max(b)))).filter(|p| shared.contains(p)).collect();
        if pairs.iter().all(|(a, b)| ends(*a, p) && ends(*b, p)) {
            return true;
        }
        for (a, b) in pairs {
            doubt((false, a, b), ON_TOP);
        }
        false
    };

    // Ends and dots at one place.
    let marks: Vec<(Point, Option<usize>)> = st.iter().enumerate().flat_map(|(k, p)| [(p.a(), Some(k)), (p.b(), Some(k))]).chain(dots.iter().map(|d| (d.0, None))).collect();
    let mut cells: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (n, m) in marks.iter().enumerate() {
        cells.entry(cell(m.0)).or_default().push(n);
    }
    let mut same = Union::new(marks.len());
    for (n, m) in marks.iter().enumerate() {
        for o in around(cell(m.0)).filter_map(|c| cells.get(&c)).flatten() {
            if *o > n && dist(marks[*o].0, m.0) <= TOUCH {
                same.join(n, *o);
            }
        }
    }
    let mut places: BTreeMap<usize, (BTreeSet<usize>, bool)> = BTreeMap::new();
    for (n, m) in marks.iter().enumerate() {
        let place = places.entry(same.find(n)).or_default();
        match m.1 {
            Some(k) => {
                place.0.insert(k);
            }
            None => place.1 = true,
        }
    }
    let mut places: Vec<(Point, Vec<usize>, bool)> = places.into_iter().map(|(n, (ids, dot))| (marks[n].0, ids.into_iter().collect(), dot)).collect();
    places.sort_by(|a, b| a.0[1].total_cmp(&b.0[1]).then(a.0[0].total_cmp(&b.0[0])));
    let dir = |p: &Piece, at: Point| {
        let from = (p.along(at).0 - p.from).abs() <= TOUCH;
        match (p.level, from) {
            (true, true) => Dir::Right,
            (true, false) => Dir::Left,
            (false, true) => Dir::Down,
            (false, false) => Dir::Up,
        }
    };
    // The upright lines of symbols that begin at a place, by the way they go, and their lengths.
    let mut legs: HashMap<(i64, i64), Vec<Leg>> = HashMap::new();
    for l in legs_of_symbols {
        for e in [l.a(), l.b()] {
            legs.entry(cell(e)).or_default().push((e, dir(&l, e), l.length(), l.width));
        }
    }
    let leg = |at: Point, way: Dir, least: f64, width: Option<Width>| {
        around(cell(at)).filter_map(|c| legs.get(&c)).flatten().find(|l| l.1 == way && l.2 >= least && width.is_none_or(|w| l.3 == w) && dist(l.0, at) <= TOUCH).map(|l| l.2)
    };
    // How far a side of a table or a box goes on from a place.
    let gone = |at: Point, way: Dir| {
        let on = |p: &Piece| {
            let v = way.vector()[usize::from(!p.level)];
            let q = p.along(at).0;
            if v > 0.0 { p.to - q } else if v < 0.0 { q - p.from } else { 0.0 }
        };
        lost.iter().filter(|p| p.holds(at)).map(on).find(|long| *long >= LEG)
    };
    // Some symbols have legs a little aslant: a single slanted line that goes on there.
    let mut slanted: HashMap<(i64, i64), Vec<(Point, Point)>> = HashMap::new();
    for (_, p) in all {
        for s in &p.segments {
            if let Segment::Line(a, b) = s {
                if (a[0] - b[0]).abs() > SKEW && (a[1] - b[1]).abs() > SKEW {
                    slanted.entry(cell(*a)).or_default().push((*a, *b));
                    slanted.entry(cell(*b)).or_default().push((*b, *a));
                }
            }
        }
    }
    let aslant = |at: Point, way: Dir| {
        let here: Vec<&(Point, Point)> = around(cell(at)).filter_map(|c| slanted.get(&c)).flatten().filter(|l| dist(l.0, at) <= TOUCH).collect();
        let &[(from, to)] = here.as_slice() else { return None };
        let v = way.vector();
        let (on, aside) = ((to[0] - from[0]) * v[0] + (to[1] - from[1]) * v[1], ((to[0] - from[0]) * v[1] - (to[1] - from[1]) * v[0]).abs());
        (on >= LEG && aside <= ASLANT * on && !joints.iter().any(|j| dist(*j, at) <= TOUCH)).then_some(on)
    };
    // The lead of a current transformer ends at its winding, not on the conductor that goes through.
    let wound = |at: Point, way: Dir| coils.iter().find(|t| t.1 == way && dist(t.0, at) <= TOUCH && !joints.iter().any(|j| dist(*j, at) <= TOUCH)).map(|t| t.2);
    // A dot may be drawn as pieces around its middle or as a hatched circle; then it is no crossing. The tick of a
    // dimension does not reach to all sides, nor does an arrow that points there.
    let drawn_dot = |at: Point| {
        let small = || all.iter().filter_map(|(_, p)| Some((*p, p.bounds()?))).filter(move |(_, b)| (b[2] - b[0]).max(b[3] - b[1]) <= *DOT.end() && (0..2).all(|k| b[k] - TOUCH <= at[k] && at[k] <= b[k + 2] + TOUCH));
        let pieces: Vec<Point> = small().filter(|s| s.0.fill.is_some()).flat_map(|s| s.0.segments.iter().flat_map(points)).collect();
        let round = |(p, b): (&Path, Rect)| p.segments.iter().any(|s| matches!(s, Segment::Circle { .. })) && dist([(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0], at) <= TOUCH;
        (0..8).map(|k| (f64::from(k) * 45.0).to_radians().sin_cos()).all(|(y, x)| pieces.iter().any(|p| (p[0] - at[0]) * x + (p[1] - at[1]) * y >= *DOT.start() / 2.0)) || small().any(round)
    };
    // The line that ends right on the side of a small box is that of the contact drawn there. A conductor that passes a
    // trace beside, over the box, is not joined with it.
    let contacts: Vec<Rect> = all.iter().filter_map(|(_, p)| if let [Segment::Rect(..)] = p.segments[..] { p.bounds() } else { rectangle(p) }).filter(|r| (r[2] - r[0]).max(r[3] - r[1]) <= CONTACT_BOX).collect();
    let of_contact = |i: usize, j: usize, p: Point| {
        let (s, o) = (&st[i], &st[j]);
        let end = if dist(s.a(), p) < dist(s.b(), p) { s.a() } else { s.b() };
        let k = usize::from(!s.level);
        let on_side = |r: &Rect| (end[k] - r[k]).abs().min((end[k] - r[k + 2]).abs()) <= EXACT && r[1 - k] < end[1 - k] && end[1 - k] < r[3 - k];
        s.level != o.level && dist(end, p) <= TOUCH && (o.at - end[k]).abs() > ASIDE && contacts.iter().any(|r| on_side(r) && r[k] < o.at && o.at < r[k + 2])
    };
    // Conductors a trace beside each other, drawn as lines of their own: two that end together at a corner are not joined with
    // one that passes there or turns there itself, nor are two that pass there. An end without such a partner belongs to the
    // line it nearly meets.
    let end_at = |k: usize, p: Point| if dist(st[k].a(), p) < dist(st[k].b(), p) { st[k].a() } else { st[k].b() };
    let traces = |i: usize, j: usize, p: Point, ids: &[usize]| {
        let with = |k: usize, other: usize, turned: bool| {
            let e = end_at(k, p);
            ids.iter().any(|m| *m != k && *m != other && (st[*m].level != st[k].level) == turned && dir(&st[*m], p) != dir(&st[k], p) && dist(end_at(*m, p), e) <= ASIDE)
        };
        let corner = |k: usize, other: usize| with(k, other, true) && !with(k, other, false);
        dist(end_at(i, p), end_at(j, p)) > ASIDE && (corner(i, j) && (corner(j, i) || with(j, i, false)) || corner(j, i) && with(i, j, false) || st[i].level == st[j].level && with(i, j, false) && with(j, i, false))
    };
    let mut union = Union::new(st.len());
    let mut slants: Vec<(usize, Wire)> = Vec::new();
    for (p, mut ids, dot) in places {
        // Two slants from one conductor to both sides say that all meet, as a dot does.
        let apart = || gathered.apart.iter().any(|j| dist(*j, p) <= TOUCH);
        let dot = dot || joints.iter().filter(|j| dist(**j, p) <= TOUCH).count() >= 2 && !apart() && ids.iter().map(|i| dir(&st[*i], p)).collect::<HashSet<_>>().len() == 4;
        let at = p.map(r3);
        if ids.iter().any(|i| cable[*i]) {
            // Its pieces are one line without an end that leads anywhere, and the cores go on as if it was not there.
            let line: Vec<usize> = ids.iter().copied().filter(|i| cable[*i]).collect();
            for w in line.windows(2) {
                union.join(w[0], w[1]);
            }
            ids.retain(|i| !cable[*i]);
            if ids.is_empty() {
                continue;
            }
        }
        if ids.iter().any(|i| bundle[*i]) {
            // The lines of the bundle are one, and each core ends at it.
            let (line, cores): (Vec<usize>, Vec<usize>) = ids.iter().partition(|i| bundle[**i]);
            for w in line.windows(2) {
                union.join(w[0], w[1]);
            }
            // The dot of a conductor drawn in one line across the cable is its own. Two cores may meet there as well.
            let one_line = |i: usize, j: usize| dir(&st[i], p) == dir(&st[j], p).back() && st[i].paths.iter().any(|k| st[j].paths.contains(k));
            if dot && matches!(cores[..], [i, j] if one_line(i, j)) {
                for w in cores.windows(2) {
                    union.join(w[0], w[1]);
                }
                out.nodes.push(Node { at, kind: NodeKind::Dot, wires: cores });
                continue;
            }
            if dot {
                out.cable_dots.push(p);
            }
            out.ends.extend(cores.iter().map(|i| End { wire: *i, at, dir: dir(&st[*i], p) }));
            continue;
        }
        if ids.is_empty() {
            out.findings.push(Finding { doubt: Doubt::Connection, at, text: "A dot without the end of a wire".to_string() });
            continue;
        }
        if ids.len() == 1 && !dot {
            out.ends.push(End { wire: ids[0], at, dir: dir(&st[ids[0]], p) });
            continue;
        }
        if !dot && ids.iter().map(|i| dir(&st[*i], p)).collect::<HashSet<_>>().len() == 4 {
            let ways: Vec<(usize, Dir)> = ids.iter().map(|i| (*i, dir(&st[*i], p))).collect();
            if let Some(turns) = two_turns(&ways, &st, &by_id, p) {
                for (n, turn) in turns.iter().enumerate() {
                    let own: Vec<(usize, Dir)> = ways.iter().copied().filter(|w| turn.contains(&w.1)).collect();
                    for w in own.windows(2) {
                        union.join(w[0].0, w[1].0);
                    }
                    if n == 0 {
                        out.nodes.push(Node { at, kind: NodeKind::Corner, wires: own.iter().map(|w| w.0).collect() });
                        continue;
                    }
                    // Two corners at one place would join them in the project.
                    let ends = turn.map(|way| {
                        let long = own.iter().filter(|w| w.1 == way).map(|w| st[w.0].length()).fold(2.0 * CUT_OFF, f64::min) / 2.0;
                        let v = way.vector();
                        let end = [p[0] + v[0] * long, p[1] + v[1] * long].map(r3);
                        for (i, _) in own.iter().filter(|w| w.1 == way) {
                            let wire = &mut out.wires[*i];
                            *if dist(wire.a, p) < dist(wire.b, p) { &mut wire.a } else { &mut wire.b } = end;
                        }
                        end
                    });
                    slants.push((own[0].0, Wire { a: ends[0], b: ends[1], number: None, texts: Vec::new(), ..out.wires[own[0].0].clone() }));
                }
                out.crossings.push((at, ids));
                out.findings.push(Finding { doubt: Doubt::Connection, at, text: UNCLEAR.to_string() });
                continue;
            }
            // Drawn like a crossing: only the straight pairs are joined.
            for level in [true, false] {
                let row: Vec<usize> = ids.iter().copied().filter(|i| st[*i].level == level).collect();
                // Of conductors on top of each other each goes on by itself.
                for (n, &i) in row.iter().enumerate() {
                    for &j in &row[n + 1..] {
                        if may_join(i, j, p, &mut out.findings) {
                            union.join(i, j);
                        }
                    }
                }
            }
            out.crossings.push((at, ids));
            out.findings.push(Finding { doubt: Doubt::Connection, at, text: UNCLEAR.to_string() });
            continue;
        }
        // A conductor that goes on as the leg of a symbol crosses the other one: it ends on the leg, off the crossing.
        // Several may lie on top of each other.
        let mut ways: BTreeMap<Dir, Vec<usize>> = BTreeMap::new();
        for i in &ids {
            ways.entry(dir(&st[*i], p)).or_default().push(*i);
        }
        let alone: Vec<Dir> = ways.keys().copied().filter(|way| !ways.contains_key(&way.back())).collect();
        let crossed: Vec<(Dir, f64)> = match alone[..] {
            [way] if !dot && ways.len() == 3 => {
                let other = ways[&way].iter().all(|i| ids.iter().all(|j| st[*i].level == st[*j].level || st[*i].color != st[*j].color));
                leg(p, way.back(), if other { LEG_OF_OTHER } else { LEG }, None).or_else(|| aslant(p, way.back())).or_else(|| wound(p, way.back())).map(|long| (way, long)).into_iter().collect()
            }
            // Both go on as legs of symbols, or as the sides of a box: it is no corner either. Lines of another width are the
            // outline of a device.
            [a, b] if !dot && !joints.iter().any(|j| dist(*j, p) <= TOUCH) => {
                let on = |way: Dir| leg(p, way.back(), LEG, Some(st[ways[&way][0]].width)).or_else(|| gone(p, way.back()));
                on(a).zip(on(b)).map(|(la, lb)| vec![(a, la), (b, lb)]).unwrap_or_default()
            }
            _ => Vec::new(),
        };
        if !crossed.is_empty() && !drawn_dot(p) {
            let across: Vec<usize> = ids.iter().copied().filter(|i| crossed.iter().all(|c| c.0 != dir(&st[*i], p))).collect();
            for row in crossed.iter().map(|c| &ways[&c.0]).chain([&across]) {
                for (n, &i) in row.iter().enumerate() {
                    for &j in &row[n + 1..] {
                        if may_join(i, j, p, &mut out.findings) {
                            union.join(i, j);
                        }
                    }
                }
            }
            for (way, long) in &crossed {
                let past = way.back().vector();
                let end = [p[0] + past[0] * long * ON_LEG, p[1] + past[1] * long * ON_LEG].map(r3);
                let one = &ways[way];
                for (n, &i) in one.iter().enumerate() {
                    let wire = &mut out.wires[i];
                    *if dist(wire.a, p) < dist(wire.b, p) { &mut wire.a } else { &mut wire.b } = end;
                    if one[..n].iter().all(|j| union.find(*j) != union.find(i)) {
                        out.ends.push(End { wire: i, at: end, dir: *way });
                    }
                }
            }
            if !across.is_empty() {
                out.nodes.push(Node { at, kind: NodeKind::Straight, wires: across });
            }
            out.crossings.push((at, ids));
            continue;
        }
        let over = if dot { passing(p, &ids.iter().flat_map(|i| &st[*i].paths).copied().collect(), &shared, &by_id) } else { Vec::new() };
        // One that passes goes on by itself, unless it is joined with the other at an end of one of them.
        let alone = |i: usize, j: usize| {
            let same = |a: usize, b: usize| a == b || by_id.get(&a).zip(by_id.get(&b)).is_none_or(|(a, b)| meet(a, b, Some(p)));
            let passes = |k: usize| st[k].paths.iter().all(|q| over.contains(q));
            !over.is_empty() && (passes(i) || passes(j)) && !st[i].paths.iter().any(|a| st[j].paths.iter().any(|b| same(*a, *b)))
        };
        let [mut join, mut apart]: [Vec<(usize, usize)>; 2] = Default::default();
        for (n, &i) in ids.iter().enumerate() {
            for &j in &ids[n + 1..] {
                if alone(i, j) {
                    continue;
                }
                let traced = !dot && ids.len() > 2 && traces(i, j, p, &ids);
                if traced && out.findings.last().is_none_or(|f| f.at != at || f.text != TURNS_BESIDE) {
                    out.findings.push(Finding { doubt: Doubt::Connection, at, text: TURNS_BESIDE.to_string() });
                }
                let beside = traced || !dot && ids.len() > 2 && (of_contact(i, j, p) || of_contact(j, i, p));
                if dot || !beside && may_join(i, j, p, &mut out.findings) { &mut join } else { &mut apart }.push((i, j));
            }
        }
        // A third line at such a place belongs to the one that ends there, not to the one that only passes. A single
        // straight line does not tell where it leads: it may be a part of the other one.
        let both = |list: &[(usize, usize)], a: usize, b: usize| list.contains(&(a.min(b), a.max(b)));
        let around_it = |k: usize, o: usize| st[o].paths.iter().any(|q| !ends(*q, p) && by_id.get(q).is_some_and(|q| turns(q))) && ids.iter().any(|t| both(&apart, o, *t) && both(&join, k, *t));
        for &(i, j) in join.iter().filter(|(i, j)| !around_it(*i, *j) && !around_it(*j, *i)) {
            union.join(i, j);
        }
        // Conductors of two colours and those to several places are drawn on top of each other from one end on.
        let way = dir(&st[ids[0]], p);
        if !dot && ids[1..].iter().all(|i| dir(&st[*i], p) == way && union.find(*i) == union.find(ids[0])) {
            out.ends.push(End { wire: ids[0], at, dir: way });
            continue;
        }
        let kind = match ids.len() {
            _ if dot => {
                let first = ids.iter().copied().find(|i| !st[*i].paths.iter().all(|q| over.contains(q))).unwrap_or(ids[0]);
                let own = ids.iter().copied().filter(|i| union.find(*i) == union.find(first)).collect::<Vec<_>>();
                if own.len() < ids.len() {
                    out.findings.push(Finding { doubt: Doubt::Connection, at, text: ON_TOP.to_string() });
                    out.crossings.push((at, std::mem::replace(&mut ids, own)));
                }
                NodeKind::Dot
            }
            2 if st[ids[0]].level == st[ids[1]].level => NodeKind::Straight,
            2 => NodeKind::Corner,
            _ => NodeKind::Branch,
        };
        out.nodes.push(Node { at, kind, wires: ids });
    }

    join_at_caps(&st, all, &mut union, &mut out);
    let turned = slants.len();
    for (path, [one, other]) in twisted(&st, all, &out.ends, texts) {
        let [e, f] = [out.ends[one], out.ends[other]];
        union.join(e.wire, f.wire);
        slants.push((e.wire, Wire { a: e.at, b: f.at, paths: vec![path], number: None, texts: Vec::new(), ..out.wires[e.wire].clone() }));
    }
    out.ends.retain(|e| !slants[turned..].iter().any(|(_, w)| w.a == e.at || w.b == e.at));

    let grid = Grid::new(&st);
    for (i, h) in st.iter().enumerate().filter(|p| p.1.level) {
        for (j, v) in grid.near(h).into_iter().map(|j| (j, &st[j])).filter(|p| !p.1.level) {
            let p = [v.at, h.at];
            if h.inside(p) && v.inside(p) {
                out.crossings.push((p.map(r3), vec![i, j]));
                if drawn.get(&cell(p)) == Some(&[true, true]) {
                    out.findings.push(Finding { doubt: Doubt::Connection, at: p.map(r3), text: UNCLEAR.to_string() });
                }
            }
        }
    }

    let mut nets: BTreeMap<usize, usize> = BTreeMap::new();
    for i in 0..st.len() {
        let root = union.find(i);
        let n = *nets.entry(root).or_insert_with(|| {
            out.nets.push(Net { wires: Vec::new(), ends: Vec::new(), real: true });
            out.nets.len() - 1
        });
        out.nets[n].wires.push(i);
        out.net_of.push(n);
    }
    for e in &out.ends {
        out.nets[out.net_of[e.wire]].ends.push(e.at);
    }
    for (of, wire) in slants {
        let (n, k) = (out.net_of[of], out.wires.len());
        out.nets[n].wires.push(k);
        out.net_of.push(n);
        out.wires.push(wire);
    }
    numbers(texts, &st, &mut out);
    out
}

/// The cores of a twisted pair change places: two slanted strokes in the pen of the conductors cross each other, and at each
/// of their four ends one conductor ends that leads straight away from the cross. Each stroke as its path and the two of
/// `ends` it joins. With a name of its own at each end it is a switch that changes both over.
fn twisted(st: &[Piece], all: &Paths, ends: &[End], texts: &[Text]) -> Vec<(usize, [usize; 2])> {
    let mut at: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (k, e) in ends.iter().enumerate() {
        at.entry(cell(e.at)).or_default().push(k);
    }
    // What else is drawn at an end or over the middle, as a dot or the circle of a lamp, makes it a symbol.
    let of_round = |s: &Segment| if let Segment::Circle { c, .. } = s { Some(*c) } else { None };
    let points: Vec<(usize, Point)> = all.iter().flat_map(|(i, p)| p.segments.iter().flat_map(move |s| points(s).into_iter().chain(of_round(s))).map(move |q| (*i, q))).collect();
    let end_at = |p: Point, toward: Point, pen: &Path| {
        let mut here = around(cell(p)).filter_map(|c| at.get(&c)).flatten().copied().filter(|k| dist(ends[*k].at, p) <= TOUCH);
        let (k, None) = (here.next()?, here.next()) else { return None };
        let (w, v) = (&st[ends[k].wire], ends[k].dir.vector());
        let away = (toward[0] - p[0]) * v[0] + (toward[1] - p[1]) * v[1] < 0.0;
        (away && Some(w.width) == width_of(pen) && w.dash.is_empty()).then_some((k, v[0] == 0.0))
    };
    let strokes: Vec<Crossing> = all.iter().filter(|(_, p)| p.fill.is_none()).filter_map(|(i, p)| {
        let [Segment::Line(a, b)] = p.segments[..] else { return None };
        let sides = [(a[0] - b[0]).abs(), (a[1] - b[1]).abs()];
        if !sides.iter().all(|s| TWIST.contains(s)) {
            return None;
        }
        Some((*i, a, b, [end_at(a, b, p)?, end_at(b, a, p)?])).filter(|s| s.3[0].1 == s.3[1].1)
    }).collect();
    let mut by: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    let middle = |a: Point, b: Point| [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    for (n, s) in strokes.iter().enumerate() {
        by.entry(cell(middle(s.1, s.2))).or_default().push(n);
    }
    let mut out = Vec::new();
    for (n, (i, a, b, of)) in strokes.iter().enumerate() {
        let m = middle(*a, *b);
        let mut others = around(cell(m)).filter_map(|c| by.get(&c)).flatten().copied().filter(|k| *k != n && dist(middle(strokes[*k].1, strokes[*k].2), m) <= TOUCH);
        let (Some(k), None) = (others.next(), others.next()) else { continue };
        let (j, c, d, o) = &strokes[k];
        // The other diagonal of the same rectangle.
        let [e, f] = [[a[0], b[1]], [b[0], a[1]]];
        let crossed = [(c, d), (d, c)].iter().any(|(c, d)| dist(**c, e) <= TOUCH && dist(**d, f) <= TOUCH);
        let within = |p: Point| (0..2).all(|k| a[k].min(b[k]) - TOUCH <= p[k] && p[k] <= a[k].max(b[k]) + TOUCH);
        let name = |p: Point| {
            let off = |t: &Text| { let r = t.bounds(); (0..2).map(|k| (r[k] - p[k]).max(p[k] - r[k + 2]).max(0.0)).fold(0.0, f64::hypot) };
            let short = |t: &&Text| (1..=SWITCH_LONG).contains(&t.text.trim().len()) && t.text.trim().bytes().all(|b| b.is_ascii_alphanumeric());
            texts.iter().filter(short).map(|t| (off(t), t.text.trim())).filter(|t| t.0 <= SWITCH_NAME).min_by(|a, b| a.0.total_cmp(&b.0)).map(|t| t.1)
        };
        let switch = || [*a, *b, *c, *d].into_iter().filter_map(name).collect::<BTreeSet<&str>>().len() == 4;
        let own = |q: usize| q == *i || q == *j || of.iter().chain(o).any(|e| st[ends[e.0].wire].paths.contains(&q));
        if crossed && of[0].1 == o[0].1 && !points.iter().any(|(q, p)| !own(*q) && within(*p)) && !switch() {
            out.push((*i, [of[0].0, of[1].0]));
        }
    }
    out
}

/// Joins loose ends in a row that touch in print through their caps: some programs draw a conductor only up to the width of
/// the pen before the leg of a symbol or the next conductor. Both then end where the shorter line does, as that is the leg.
/// With a line across the gap, the round outline of a symbol there or another end as near it is not clear.
fn join_at_caps(st: &[Piece], all: &Paths, union: &mut Union, out: &mut Wiring) {
    let square = |p: Point| ((p[0] / CAPS).floor() as i64, (p[1] / CAPS).floor() as i64);
    let ends: Vec<End> = std::mem::take(&mut out.ends);
    let mut at: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    // One moved off a crossing is no end of its line.
    for (k, e) in ends.iter().enumerate().filter(|(_, e)| [st[e.wire].a(), st[e.wire].b()].iter().any(|p| dist(*p, e.at) <= TOUCH)) {
        at.entry(square(e.at)).or_default().push(k);
    }
    let facing = |k: usize| -> Vec<usize> {
        let e = &ends[k];
        let way = e.dir.back();
        let v = way.vector();
        let meets = |j: &usize| {
            let f = &ends[*j];
            let d = [f.at[0] - e.at[0], f.at[1] - e.at[1]];
            let (gap, aside) = (d[0] * v[0] + d[1] * v[1], (d[0] * v[1] - d[1] * v[0]).abs());
            f.dir == way && aside <= SKEW && gap > 0.0 && gap <= (st[e.wire].cap + st[f.wire].cap + SKEW).min(CAPS)
        };
        around(square(e.at)).filter_map(|c| at.get(&c)).flatten().copied().filter(meets).collect()
    };
    let across = |a: Point, b: Point, level: bool| {
        let (middle, near, q) = ([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0], dist(a, b) / 2.0, usize::from(level));
        let within = |c: Point, d: Point, reach: f64| (c[q] - d[q]).abs() > SKEW && crate::labels::from_line(middle, c, d) <= reach;
        let crosses = |c: Point, d: Point| within(c, d, near);
        all.iter().flat_map(|(_, p)| &p.segments).any(|s| match s {
            Segment::Line(c, d) => crosses(*c, *d),
            Segment::Rect(c, d) => [([c[0], c[1]], [d[0], c[1]]), ([d[0], c[1]], [d[0], d[1]]), ([d[0], d[1]], [c[0], d[1]]), ([c[0], d[1]], [c[0], c[1]])].iter().any(|s| crosses(s.0, s.1)),
            // The conductor may end right at it.
            Segment::Circle { c, r } => (dist(middle, *c) - r).abs() <= near + SKEW,
            Segment::Arc { c, r, start, end, .. } => {
                // With a degree to spare, as an outline in several arcs may have an end right there.
                let turn = (middle[1] - c[1]).atan2(middle[0] - c[0]).to_degrees();
                (dist(middle, *c) - r).abs() <= near + SKEW && (turn - start + 1.0).rem_euclid(360.0) <= end - start + 2.0
            }
            Segment::Bezier(p) => crate::graphics::curve(p).windows(2).any(|l| within(l[0], l[1], near + SKEW)),
        })
    };
    let mut joined = HashSet::new();
    for (k, e) in ends.iter().enumerate() {
        let near = facing(k);
        let [j] = near[..] else { continue };
        let f = &ends[j];
        if j < k || facing(j) != [k] || across(e.at, f.at, st[e.wire].level) {
            continue;
        }
        let to = if st[e.wire].length() <= st[f.wire].length() { e.at } else { f.at };
        // Several may lie on top of each other.
        let mut ids = BTreeSet::new();
        for (i, p) in st.iter().enumerate().filter(|p| p.1.level == st[e.wire].level) {
            for end in [e.at, f.at] {
                if dist(p.a(), end) <= TOUCH {
                    out.wires[i].a = to;
                    ids.insert(i);
                } else if dist(p.b(), end) <= TOUCH {
                    out.wires[i].b = to;
                    ids.insert(i);
                }
            }
        }
        for i in &ids {
            union.join(e.wire, *i);
        }
        joined.extend([k, j]);
        out.nodes.push(Node { at: to, kind: NodeKind::Straight, wires: ids.into_iter().collect() });
    }
    out.ends = ends.into_iter().enumerate().filter(|(k, _)| !joined.contains(k)).map(|e| e.1).collect();
}

/// Gives the wires their numbers: a short text along exactly one wire next to it. A wire with
/// different ones gets none.
fn numbers(texts: &[Text], st: &[Piece], out: &mut Wiring) {
    let mut found: BTreeMap<usize, BTreeMap<String, Vec<usize>>> = BTreeMap::new();
    for (id, t) in texts.iter().enumerate() {
        let s = t.text.trim();
        if s.is_empty() || s.chars().count() > NUMBER_LENGTH || s.contains(' ') || s.starts_with(['-', '=', '+', ':', '/']) || !t.sure || t.role == Role::Apart {
            continue;
        }
        let (sin, cos) = t.angle.to_radians().sin_cos();
        let m = [t.at[0] + cos * t.width / 2.0 + sin * t.size * 0.35, t.at[1] + sin * t.width / 2.0 - cos * t.size * 0.35];
        let level = if sin.abs() < 0.02 {
            true
        } else if cos.abs() < 0.02 {
            false
        } else {
            continue;
        };
        let mut fits = st.iter().enumerate().filter(|(_, p)| {
            let (along, across) = p.along(m);
            let d = (across - p.at).abs();
            p.level == level && p.from - 0.5 <= along && along <= p.to + 0.5 && d > 0.0 && d <= NUMBER_DISTANCE
        });
        if let (Some((k, _)), None) = (fits.next(), fits.next()) {
            found.entry(k).or_default().entry(s.to_string()).or_default().push(id);
        }
    }
    for (k, by) in found {
        let w = &mut out.wires[k];
        if by.len() == 1 {
            for (s, ids) in by {
                w.number = Some(s);
                w.texts = ids;
            }
            continue;
        }
        let texts: Vec<String> = by.into_keys().collect();
        let list = texts.join(", ");
        let at = [r3((w.a[0] + w.b[0]) / 2.0), r3((w.a[1] + w.b[1]) / 2.0)];
        out.findings.push(Finding { doubt: Doubt::Number, at, text: format!("A wire with several numbers; none is taken over: {list}") });
        out.unnumbered.push((k, texts));
    }
}

/// The extent of a net, to hundredths of a millimetre.
pub fn extent(n: &Net, wires: &[Wire]) -> crate::page::Rect {
    crate::page::bounds(n.wires.iter().flat_map(|k| [wires[*k].a, wires[*k].b])).unwrap_or_default().map(|v| round_to(v, 2))
}

#[cfg(test)]
mod tests;
