//! Finds the symbols on a page and where conductors meet them, and tells the lines of symbols from
//! the conductors.
//!
//! CAD programs draw a symbol as a row of shapes, one after the other, and conductors as paths of their own. So paths
//! that follow each other, touch and stay small together make a symbol when some of them cannot be a conductor, when
//! they are three or more, or when they are a closed outline. Parts that do not touch or are drawn apart are put
//! together by their form: two bars with their leads, the circles at both sides of a fuse, the rings of a transformer,
//! the cross and the blade of a breaker.
//!
//! A line of a symbol that joins two of its connections is reported and connects nothing. A net is taken over when its
//! layer says that it is one, or when one of its ends leads to a symbol or goes on at a reference and nothing shows a
//! line of a symbol, a device, a linkage or the form. The others stay graphics.

use crate::labels::{self, from_line, Line};
use crate::layers::Role;
use crate::linkages;
use crate::page::{dist, holds, union, within, Page, Path, Point, Rect, Segment};
use crate::ruled::{self, Of, Run};
use crate::terminals;
use crate::wires::{self, points, r3, Dir, Doubt, End, Ends, Finding, NodeKind, Paths, Union, Width, Wiring, SKEW, TOUCH};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

pub mod bars;

/// Largest side of a symbol, and of one with nothing but lines as wide as conductors.
const SYMBOL_SIZE: f64 = 40.0;
const PLAIN_SIZE: f64 = 10.0;
/// Paths of a symbol touch, and are at most this many apart in the drawing order.
const PATHS_TOUCH: f64 = 0.3;
const ORDER: usize = 25;
/// Short neighbours in the drawing order may be apart a little, as the bars of an earth symbol.
const NEIGHBOUR_SIZE: f64 = 5.0;
const NEIGHBOUR_GAP: f64 = 1.0;
const NEIGHBOUR_ORDER: usize = 2;
/// End of a conductor at the graphics of a symbol, and how far along the conductor to look for them.
const REACH: f64 = 0.35;
/// The end of a conductor at the mark that shows it broken off.
const BREAK_REACH: f64 = 0.25;
const SEARCH: f64 = 1.5;
/// A conductor leads away from a symbol that reaches at least this far back from its end and beyond it by no more than
/// this share of that: a leg drawn over the conductor, the corner of a body.
const BACK: f64 = 2.0;
const BEYOND: f64 = 0.6;
/// Arms of an open arrow, the largest filled one, and the shortest line an arrow ends. On a grid of 2.5 mm the arms are up
/// to 2.6 mm long; the sides of the triangles of pneumatics are longer.
const ARROW: std::ops::RangeInclusive<f64> = 0.4..=2.65;
/// Arms this long are those of an arrow where its point is narrower than a corner of such a triangle and on its axis.
const LONG_ARROW: f64 = 3.4;
const NARROW_POINT: f64 = 0.56;
/// The line of such a long arrow is at most this thick, thicker ones end the bars of buses.
const THIN_ARROW: f64 = 0.5;
/// How far the arms of an arrow made of two paths are from being mirror images.
const ARM_SKEW: f64 = 0.1;
/// The sides of a box made of four paths are at most this many apart in the drawing order.
const BOX_ORDER: usize = 5;
/// The longest body of a fuse that a line runs through lengthwise in its middle, with room for rounding.
const BODY: f64 = 10.002;
/// A diode: how long its bar is, the foot of its triangle as a part of that, and the height of the triangle as a part of
/// its foot.
const DIODE_BAR: std::ops::RangeInclusive<f64> = 0.8..=9.0;
const DIODE_FOOT: std::ops::RangeInclusive<f64> = 0.5..=2.0;
const DIODE_HIGH: std::ops::RangeInclusive<f64> = 0.4..=2.0;
/// The shorter side of a body beside a conductor.
const BODY_LEAST: f64 = 1.5;
/// How much longer than wide it is at least: a line runs through the square knob of a drive too.
const BODY_RATIO: f64 = 1.5;
/// How far apart in the drawing order such a body and a line with a leg at both of its ends are at most.
const BODY_ORDER: usize = 10;
/// How many lines a body drawn in one stroke with the line through it has: one side may be begun in its middle.
const BODY_LINES: std::ops::RangeInclusive<usize> = 5..=8;
const TRIANGLE: f64 = 4.0;
/// The line that joins the triangle of an arrow with its conductor: its length and its place in the drawing order.
const LEAD: f64 = 3.0;
const LEAD_ORDER: usize = 2;
const ARROW_LINE: f64 = 5.0;
/// The shortest last piece of a conductor that ends at a reference without an arrow.
const NO_ARROW_LONG: f64 = 2.0;
/// The two legs of a contact shown again beside its coil: how long one is at most, and the room between them.
const MIRROR_LEG: f64 = 6.0;
const MIRROR_GAP: std::ops::RangeInclusive<f64> = 1.0..=8.0;
/// Largest circle of a terminal, and how close to its middle a conductor ends.
const TERMINAL: f64 = 2.5;
/// The largest terminal or half of a plug on the outline of a device.
const CUP: f64 = 3.0;
/// The circles at the two sides of a device, as those of a fuse, a breaker or a switch: their radius, how far apart they
/// are in the drawing order and in radii and on the sheet, and the gap between them and the body, in radii.
const SIDE_CIRCLE: std::ops::RangeInclusive<f64> = 0.3..=1.25;
const SIDE_ORDER: usize = 3;
const SIDES_APART: f64 = 4.0;
const SIDES_FAR: f64 = 25.0;
const SIDE_BODY_GAP: f64 = 1.2;
/// The cross that marks the fixed contact of a breaker: how long its lines are, how many slanted lines a symbol with one has
/// at most, how far its middle is from the tip of the blade along the leg, and how far apart both are in the drawing order.
const CROSS: std::ops::RangeInclusive<f64> = 0.8..=4.0;
const CROSS_LINES: usize = 12;
const CROSS_TIP: f64 = 1.5;
const CROSS_ORDER: usize = 50;
/// The two rings of a transformer: how far apart their middles are at least and at most, as part of the ring, how far apart
/// they are in the drawing order, and how much their sizes differ. They are ovals up to this much longer than wide.
const WINDINGS: std::ops::RangeInclusive<f64> = 0.5..=0.95;
const WINDINGS_ORDER: usize = 3;
const WINDINGS_EQUAL: f64 = 0.1;
const OVAL: f64 = 1.5;
/// A dashed line drawn as filled areas: how thick it is at most, how long and of how many dashes at least, and the widest
/// gap between two of them.
const FILLED_THICK: f64 = 0.8;
const FILLED_LONG: f64 = 8.0;
const FILLED_DASHES: usize = 4;
const FILLED_GAP: f64 = 3.0;
/// How far the last dash of such a side may stop before the corner, and more dashed lines than outlines are made of.
const OUTLINE_CORNER: f64 = 2.2;
const OUTLINE_SIDES: usize = 1000;
/// The circle around a detail drawn larger: its least radius.
const DETAIL: f64 = 20.0;
/// The knob of a switch, a square with its axis and its linkage through it, and the handle beside one: how long its lines
/// are together. So short a line at no symbol is none of a circuit either.
const KNOB: std::ops::RangeInclusive<f64> = 1.5..=5.0;
const HANDLE: f64 = 3.0;
/// The mark at the end of a conductor with the name of its potential: how long it is, and how far the name is from it.
const MARK: std::ops::RangeInclusive<f64> = 0.8..=3.0;
const MARK_NAME: f64 = 1.5;
/// The name of a supply in line with the open end of its conductor: how far from it, in sizes of its letters and at
/// most, and how long the conductor is.
const SUPPLY: f64 = 2.5;
const SUPPLY_FAR: f64 = 5.0;
const SUPPLY_LONG: f64 = 2.5;
/// The first piece of a conductor at an arrow.
const FIRST_PIECE: f64 = 4.0;
/// The lines and curves of a box with round corners at most.
const ROUND_PARTS: usize = 12;
/// Connections that begin inside the box of a device: the least side of the box, how far inside, and how far beyond its side.
const LEADS_BOX: f64 = 8.0;
const LEAD_IN: std::ops::RangeInclusive<f64> = 1.5..=12.0;
const LEAD_OUT: std::ops::RangeInclusive<f64> = 0.8..=6.0;
/// The hook of a contact closed at rest: how long it is, how far it ends from the tip of the blade, and the slanted line.
const REST_HOOK: std::ops::RangeInclusive<f64> = 0.8..=5.0;
const HOOK_TIP: f64 = 1.0;
const HOOK_BLADE: std::ops::RangeInclusive<f64> = 2.0..=15.0;
/// The least side of the square of a terminal.
const SOCKET: f64 = 1.0;
/// The smallest radius of a terminal: rings smaller than this are the dots where conductors meet.
const TERMINAL_RADIUS: f64 = 0.4;
/// A round body made of lines or curves: how many lines it has at least, and how much its points differ from one radius.
const ROUND_LINES: usize = 6;
const ROUND_EVEN: f64 = 0.05;
/// How straight a slanted leg leads to the middle of a round body at least: the cosine between both ways.
const LEG_STRAIGHT: f64 = 0.5;
/// The least part of the radius a conductor ending at a circle leads away from its middle.
const OUTWARD: f64 = 0.5;
/// The shortest leg of a symbol that ends right at a joint of conductors.
const JOINT_LEG: f64 = 0.4;
const MIDDLE: f64 = 0.15;
/// The open blade of a contact: how far its tip is from the leg across, and along it.
const BLADE: f64 = 5.0;
const BLADE_TIP: f64 = 1.0;
/// How long a blade is, how far before its tip a conductor on the same line ends, and one that turns towards it.
const BLADE_LONG: std::ops::RangeInclusive<f64> = 2.0..=15.0;
const BLADE_NEAR: f64 = 0.7;
/// The largest radius of the half circle at the contact of a contactor.
const CUP_MARK: f64 = 1.5;
const THROW: f64 = 4.0;
/// The longest blade with a bar across that it rests on.
const BLADE_BARRED: f64 = 6.5;
/// The bar and the leg of the fixed side of a switch, and how far the blade goes at least along them from there to its leg.
const FIXED_BAR: std::ops::RangeInclusive<f64> = 0.8..=3.0;
const FIXED_LEG: std::ops::RangeInclusive<f64> = 0.5..=3.0;
const FIXED_ON: f64 = 2.0;
/// How far from its root the connection is where a blade is held by more than a leg, as by the heater of a motor
/// protection switch.
const BLADE_HELD: f64 = 13.0;
/// The two throws of a changeover contact drawn as hooks that face each other: how long the hooks are and how far they are
/// apart, and its longest blade.
const THROW_HOOK: std::ops::RangeInclusive<f64> = 0.7..=2.7;
const THROW_GAP: std::ops::RangeInclusive<f64> = 2.0..=4.0;
const THROW_BLADE: f64 = 7.0;
/// The largest circle of a terminal that stands on a busbar.
const BAR_CIRCLE: f64 = 1.0;
/// The last piece of a conductor that turns towards the tip of a blade; the bar across the end of one before it.
const HOOK: f64 = 2.7;
const END_BAR: f64 = 1.5;
/// The slant of a joint of conductors on each axis, and how close its lines stand in the order of the paths.
const NODE: std::ops::RangeInclusive<f64> = 0.9..=2.05;
const NODE_ORDER: usize = 4;
/// How far a conductor goes on from the end of a line of a joint at least.
const LEAST_ON: f64 = 0.5;
/// Two bars across from each other, a contact or a capacitor: how long they are, and the least gap between them.
const PLATE: std::ops::RangeInclusive<f64> = 2.0..=5.002;
const PLATE_GAP: f64 = 0.8;
/// Lines from a symbol to its connections, with room for rounding.
const LEG: std::ops::RangeInclusive<f64> = 1.35..=5.002;
/// Part of the sheet a box may take to be a device.
const BOX_AREA: f64 = 0.1;
const INNER_SIZE: f64 = 5.0;
const CORNER: f64 = 5.0;
const BOX_SIDE: f64 = 2.0;
/// The lines that begin in a cell: the path, from there and to.
type LinesAt = HashMap<(i64, i64), Vec<(usize, Point, Point)>>;
/// Most pieces of an outline that are followed.
const MOST_PIECES: usize = 400;
/// How far inside the outline of a device the names of its connections begin at most.
const NAME_INSIDE: f64 = 3.5;
/// The shorter side of a box that may have partitions.
const PARTED_BOX: f64 = 3.0;
/// The sides of a box that do not quite meet: how far one may stop before the corner, about the width of a line, and how
/// long they are at least.
const OPEN_CORNER: f64 = 0.35;
const OPEN_BOX: f64 = 5.0;
/// How many lines the outline of a device with broken edges has at most.
const RING: usize = 12;
/// How long a box with a broken edge is at least.
const BROKEN_BOX: f64 = 10.0;
const BOX_EDGE: f64 = 1.0;

pub type Stretch = (Point, Point);

/// Where a conductor meets a symbol.
#[derive(Clone, Debug)]
pub struct Pin {
    pub at: Point,
    pub wire: Option<usize>,
    /// From here into the conductor; none when it runs through.
    pub dir: Option<Dir>,
}

#[derive(Clone, Debug, Default)]
pub struct Group {
    pub frame: Rect,
    pub paths: Vec<usize>,
    pub pins: Vec<Pin>,
    /// A mark of a connection on a sheet without conductors.
    pub mark: bool,
}

/// The end of a conductor that goes on elsewhere.
#[derive(Clone, Debug)]
pub struct Interruption {
    pub at: Point,
    pub target: String,
    /// Further places it goes on to.
    pub more: Vec<String>,
    pub name: Option<String>,
    pub net: usize,
    /// The arrow points away from the conductor.
    pub leaves: bool,
    /// Its arrow and its texts.
    pub path: usize,
    pub texts: Vec<usize>,
}

#[derive(Clone, Debug, Default)]
pub struct Drawing {
    pub groups: Vec<Group>,
    pub wiring: Wiring,
    pub interruptions: Vec<Interruption>,
    pub findings: Vec<Finding>,
    /// Recognised wires that are not taken over, as the page shows no circuit.
    pub dropped: usize,
    /// Those that lead to a symbol, but stand at the same place on many pages and show no circuit: lines of the form.
    pub repeated: usize,
    /// Nets that would be conductors but are lines of a form or of an outline.
    pub ruled: Vec<usize>,
    /// Nets that would be conductors but are part of a drawing. What they show about the page counts all the same.
    pub drawn: Vec<usize>,
    /// On a page that is not taken for a circuit though nothing shows that it is none: where each line that joins symbols
    /// begins.
    pub maybe: Vec<Point>,
}

#[derive(Clone, Debug, Default)]
struct Symbol {
    paths: Vec<usize>,
    /// Those of them that could be conductors, and those that could with a bevelled corner.
    plain: Vec<usize>,
    bevelled: Vec<usize>,
    legs: Vec<usize>,
    /// The outline of a device made of pieces, with round corners.
    outline: bool,
    round: bool,
}

impl Symbol {
    fn take(&mut self, path: usize) {
        self.paths.push(path);
        self.plain.push(path);
    }
}

pub fn is_line(s: &Segment) -> Option<Stretch> {
    match s {
        Segment::Line(a, b) => Some((*a, *b)),
        _ => None,
    }
}

pub fn only_line(p: &Path) -> Option<Stretch> {
    match &p.segments[..] {
        [s] => is_line(s),
        _ => None,
    }
}

/// A segment as straight stretches; curves by the points on them.
fn stretches(s: &Segment) -> Vec<Stretch> {
    match s {
        Segment::Arc { c, r, start, end, .. } => {
            let on = |deg: f64| [c[0] + r * deg.to_radians().cos(), c[1] + r * deg.to_radians().sin()];
            let n = ((end - start) / 22.5).ceil().max(2.0);
            let p: Vec<Point> = (0..=n as usize).map(|k| on(start + (end - start) * k as f64 / n)).collect();
            let mut out: Vec<Stretch> = p.windows(2).map(|w| (w[0], w[1])).collect();
            // Its uppermost points and the like as short tangents: a conductor meets them squarely.
            for k in 0..4 {
                let deg = f64::from(k) * 90.0;
                if (deg - start).rem_euclid(360.0) <= end - start + 1e-7 {
                    let (q, (sin, cos)) = (on(deg), deg.to_radians().sin_cos());
                    out.push(([q[0] + sin * 0.2, q[1] - cos * 0.2], [q[0] - sin * 0.2, q[1] + cos * 0.2]));
                }
            }
            out
        }
        Segment::Circle { .. } | Segment::Rect(..) => {
            let q = points(s);
            let ([x0, y0], [x1, y1]) = (q[0], q[1]);
            vec![([x0, y0], [x1, y0]), ([x1, y0], [x1, y1]), ([x1, y1], [x0, y1]), ([x0, y1], [x0, y0])]
        }
        Segment::Line(a, b) => vec![(*a, *b)],
        Segment::Bezier(p) => p.windows(2).map(|w| (w[0], w[1])).collect(),
    }
}

pub fn all_stretches(p: &Path) -> Vec<Stretch> {
    p.segments.iter().flat_map(stretches).collect()
}

/// Each line once: some programs draw one a dozen times to and fro in the same path.
fn each_once(mut lines: Vec<Stretch>) -> Vec<Stretch> {
    let mut seen = HashSet::new();
    lines.retain(|(a, b)| {
        let (a, b) = (a.map(f64::to_bits), b.map(f64::to_bits));
        seen.insert((a.min(b), a.max(b)))
    });
    lines
}

fn touching(a: &[Stretch], b: &[Stretch], slack: f64) -> bool {
    let frame = |s: &Stretch| [s.0[0].min(s.1[0]), s.0[1].min(s.1[1]), s.0[0].max(s.1[0]), s.0[1].max(s.1[1])];
    // Only what is close enough by its frame is measured.
    let close = |a: Rect, b: Rect| (0..2).all(|k| a[k] - slack - TOUCH <= b[k + 2] && b[k] - slack - TOUCH <= a[k + 2]);
    let (Some(whole_a), Some(whole_b)) = (a.iter().map(frame).reduce(union), b.iter().map(frame).reduce(union)) else { return false };
    let a: Vec<(Rect, &Stretch)> = a.iter().map(|s| (frame(s), s)).filter(|s| close(s.0, whole_b)).collect();
    let b: Vec<(Rect, &Stretch)> = b.iter().map(|t| (frame(t), t)).filter(|t| close(t.0, whole_a)).collect();
    if a.len() * b.len() > MANY && slack < SQUARE {
        // An end of one is close to the other.
        let ends_on = |a: &[(Rect, &Stretch)], b: &[(Rect, &Stretch)]| {
            let cells = Cells::new(b.iter().map(|t| *t.1));
            a.iter().flat_map(|s| [s.1 .0, s.1 .1]).any(|p| cells.at(p).any(|k| from_line(p, b[k].1 .0, b[k].1 .1) <= slack))
        };
        return ends_on(&a, &b) || ends_on(&b, &a);
    }
    a.iter().any(|(r, s)| b.iter().filter(|t| close(*r, t.0)).any(|(_, t)| from_line(s.0, t.0, t.1) <= slack || from_line(s.1, t.0, t.1) <= slack || from_line(t.0, s.0, s.1) <= slack || from_line(t.1, s.0, s.1) <= slack))
}

/// Smallest distance of two stretches.
fn between(a: Point, b: Point, c: Point, d: Point) -> f64 {
    let turn = |o: Point, p: Point, q: Point| (p[0] - o[0]) * (q[1] - o[1]) - (p[1] - o[1]) * (q[0] - o[0]) > 0.0;
    if turn(c, d, a) != turn(c, d, b) && turn(a, b, c) != turn(a, b, d) {
        return 0.0;
    }
    from_line(a, c, d).min(from_line(b, c, d)).min(from_line(c, a, b)).min(from_line(d, a, b))
}

fn conductor_width(p: &Path, widths: &BTreeSet<Width>) -> bool {
    p.fill.is_none() && p.role != Role::Apart && wires::width_of(p).is_some_and(|w| p.role == Role::Conductor || widths.contains(&w))
}

/// Nothing but upright lines as wide as conductors.
fn could_be_wire(p: &Path, widths: &BTreeSet<Width>) -> bool {
    conductor_width(p, widths) && !p.segments.is_empty() && wires::upright(&p.segments)
}

/// Not upright only for a bevelled corner.
fn bevelled_wire(p: &Path, widths: &BTreeSet<Width>, ends: (&Ends, usize)) -> bool {
    if !conductor_width(p, widths) {
        return false;
    }
    let s = wires::without_bevels(&p.segments, Some(ends));
    s != p.segments && wires::upright(&s)
}

fn closed(p: &Path) -> bool {
    let lines: Vec<Stretch> = p.segments.iter().filter_map(is_line).collect();
    lines.len() >= 3 && dist(lines[0].0, lines[lines.len() - 1].1) <= TOUCH || round_box(p)
}

/// The outline of a box with round corners: lines along the sheet and curves between them, end to end, all around.
fn round_box(p: &Path) -> bool {
    let turn = |s: &Segment| matches!(s, Segment::Bezier(_));
    let lines: Vec<Stretch> = p.segments.iter().filter_map(is_line).collect();
    let Some(ends) = p.segments.iter().map(Segment::ends).collect::<Option<Vec<_>>>() else { return false };
    let turns = p.segments.iter().filter(|s| turn(s)).count();
    (1..=4).contains(&turns) && lines.len() >= 4 && turns + lines.len() == p.segments.len() && lines.iter().all(|l| crate::strokes::axis(*l).is_some()) && (0..ends.len()).all(|k| dist(ends[k].1, ends[(k + 1) % ends.len()].0) <= TOUCH)
}

/// A closed outline, or a body with the line through it, or a box with its partitions.
fn is_outline(p: &Path) -> bool {
    closed(p) || drawn_through(p) || partitioned(p).is_some()
}

/// A box, alone or with partitions inside it drawn on in the same stroke.
fn partitioned(p: &Path) -> Option<Rect> {
    let r = p.bounds().filter(|r| p.fill.is_none() && p.stroke.is_some() && p.segments.len() >= 4 && wires::upright(&p.segments) && (r[2] - r[0]).min(r[3] - r[1]) >= PARTED_BOX)?;
    let around = Path { segments: p.segments.get(..4)?.to_vec(), ..p.clone() };
    let same = |q: Rect| (0..4).all(|k| (q[k] - r[k]).abs() <= SKEW);
    (p.segments.iter().all(|s| is_line(s).is_some()) && wires::rectangle(&around).is_some_and(same)).then_some(r)
}

/// Takes a line away that lies on a side of a box of the same pen and begins and ends within it, when two conductors or more
/// end on it from outside: nobody sees it, and it would join them. With a dot on it, it is a conductor.
pub fn drop_sides_drawn_again(page: &mut Page) {
    let boxes: Vec<(usize, Rect)> = page.paths.iter().enumerate().filter_map(|(k, p)| Some((k, partitioned(p)?))).collect();
    if boxes.is_empty() {
        return;
    }
    let lines: Vec<(usize, Stretch)> = page.paths.iter().enumerate().filter(|(_, p)| p.fill.is_none() && p.stroke.is_some()).flat_map(|(k, p)| p.segments.iter().filter_map(is_line).map(move |l| (k, l))).collect();
    let cells = Cells::new(lines.iter().map(|l| l.1));
    let dots: Vec<Point> = page.paths.iter().filter(|p| wires::is_dot(p)).filter_map(Path::bounds).map(|r| [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0]).collect();
    let mut gone: HashSet<usize> = HashSet::new();
    for (of, r) in boxes {
        for (k, across, out) in [(0, r[1], -1.0), (0, r[3], 1.0), (1, r[0], -1.0), (1, r[2], 1.0)] {
            let place = |along: f64| if k == 0 { [along, across] } else { [across, along] };
            let steps = ((r[k + 2] - r[k]) / SQUARE) as usize + 1;
            let near: BTreeSet<usize> = (0..=steps).flat_map(|n| cells.at(place((r[k] + n as f64 * SQUARE).min(r[k + 2])))).collect();
            for &n in &near {
                let (id, (a, b)) = lines[n];
                let within = [a, b].iter().all(|p| (p[1 - k] - across).abs() <= SKEW && r[k] - SKEW <= p[k] && p[k] <= r[k + 2] + SKEW);
                if id == of || !within || gone.contains(&id) || only_line(&page.paths[id]).is_none() || page.paths[id].stroke != page.paths[of].stroke || dots.iter().any(|d| from_line(*d, a, b) <= TOUCH) {
                    continue;
                }
                let ends: BTreeSet<i64> = near.iter().map(|m| lines[*m]).filter(|l| l.0 != id && l.0 != of).flat_map(|(_, (c, d))| [(c, d), (d, c)]).filter(|(tip, far)| from_line(*tip, a, b) <= TOUCH && (far[1 - k] - across) * out > TOUCH).map(|(tip, _)| (tip[k] / TOUCH).round() as i64).collect();
                if ends.iter().zip(ends.iter().skip(1)).any(|(one, next)| next - one > 2) {
                    gone.insert(id);
                }
            }
        }
    }
    let mut k = 0;
    page.paths.retain(|_| {
        k += 1;
        !gone.contains(&(k - 1))
    });
}

/// The body of a fuse drawn in one stroke with the line lengthwise through its middle: all of its sides once, the middle
/// line once and nothing else. The conductors on both sides end at it.
fn drawn_through(p: &Path) -> bool {
    let Some(lines) = p.segments.iter().map(is_line).collect::<Option<Vec<Stretch>>>().filter(|l| BODY_LINES.contains(&l.len())) else { return false };
    let Some(r) = p.bounds().filter(|_| p.fill.is_none() && lines.windows(2).all(|w| dist(w[0].1, w[1].0) <= SKEW)) else { return false };
    let k = usize::from(r[3] - r[1] > r[2] - r[0]);
    let (long, wide) = (r[k + 2] - r[k], r[3 - k] - r[1 - k]);
    if wide <= 2.0 * TOUCH || long > BODY || long < BODY_RATIO * wide {
        return false;
    }
    // How much is drawn on its long sides and the middle, and on its ends.
    let (rows, ends) = ([r[1 - k], (r[1 - k] + r[3 - k]) / 2.0, r[3 - k]], [r[k], r[k + 2]]);
    let (mut along, mut across) = ([0.0; 3], [0.0; 2]);
    for l in lines.iter().filter(|l| dist(l.0, l.1) > SKEW) {
        let on = |at: &[f64], v: f64| at.iter().position(|a| (a - v).abs() <= 2.0 * SKEW);
        match crate::strokes::axis(*l) {
            Some(x) if x == k => match on(&rows, l.0[1 - k]) {
                Some(n) => along[n] += dist(l.0, l.1),
                None => return false,
            },
            Some(_) => match on(&ends, l.0[k]) {
                Some(n) => across[n] += dist(l.0, l.1),
                None => return false,
            },
            None => return false,
        }
    }
    along.iter().all(|v| (v - long).abs() <= 2.0 * SKEW) && across.iter().all(|v| (v - wide).abs() <= 4.0 * SKEW)
}

/// A dashed line of which a printer made one filled area for each dash, all in one path: the side of a housing, the shield
/// of a cable or a linkage.
fn is_filled_row(p: &Path) -> bool {
    let Some(r) = p.bounds().filter(|_| p.fill.is_some()) else { return false };
    let k = usize::from(r[3] - r[1] > r[2] - r[0]);
    let thick = |r: Rect| r[3 - k] - r[1 - k];
    if thick(r) > FILLED_THICK || r[k + 2] - r[k] < FILLED_LONG {
        return false;
    }
    let mut parts: Vec<Rect> = p.segments.iter().map(Segment::bounds).collect();
    parts.sort_by(|a, b| a[k].total_cmp(&b[k]));
    let mut dashes: Vec<Rect> = Vec::new();
    for part in parts {
        match dashes.last_mut() {
            Some(last) if part[k] <= last[k + 2] + SKEW => *last = union(*last, part),
            _ => dashes.push(part),
        }
    }
    dashes.len() >= FILLED_DASHES && dashes.iter().all(|d| thick(r) - thick(*d) <= SKEW) && dashes.windows(2).all(|d| d[1][k] - d[0][k + 2] <= FILLED_GAP)
}

/// A blade leads across the line of a row of filled dashes, at most `beyond` past its ends.
fn is_moved_by(p: &Path, row: &Path, beyond: f64) -> bool {
    let Some(r) = row.bounds().filter(|_| p.fill.is_none()) else { return false };
    let k = usize::from(r[3] - r[1] > r[2] - r[0]);
    let at = (r[1 - k] + r[3 - k]) / 2.0;
    p.segments.iter().filter_map(is_line).any(|(a, b)| {
        let (from, to, along) = (a[1 - k] - at, b[1 - k] - at, b[k] - a[k]);
        if axis((a, b)).is_some() || !BLADE_LONG.contains(&dist(a, b)) || from * to >= 0.0 || (from - to).abs() <= along.abs() {
            return false;
        }
        let cut = a[k] + along * from / (from - to);
        r[k] - beyond <= cut && cut <= r[k + 2] + beyond
    })
}

/// An open run with level and upright parts: so CAD programs draw conductors. On their layer any line is one.
fn is_run(p: &Path, widths: &BTreeSet<Width>) -> bool {
    could_be_wire(p, widths) && (p.role == Role::Conductor || !is_outline(p) && !crate::contacts::is_capacitor(p) && p.segments.iter().filter_map(is_line).any(|(a, b)| (a[1] - b[1]).abs() <= SKEW) && p.segments.iter().filter_map(is_line).any(|(a, b)| (a[0] - b[0]).abs() <= SKEW))
}

/// An open arrow: its point and the ends of its arms.
fn arrow(p: &Path) -> Option<(Point, [Point; 2])> {
    let [s, t] = &p.segments[..] else { return None };
    let ((a1, b1), (a2, b2)) = (is_line(s)?, is_line(t)?);
    if p.fill.is_some() {
        return None;
    }
    let (x, o1, o2) = [(a1, b1, a2, b2), (a1, b1, b2, a2), (b1, a1, a2, b2), (b1, a1, b2, a2)].into_iter().find(|(x, _, y, _)| dist(*x, *y) <= TOUCH).map(|(x, o1, _, o2)| (x, o1, o2))?;
    let (l1, l2) = (dist(x, o1), dist(x, o2));
    let cos = ((o1[0] - x[0]) * (o2[0] - x[0]) + (o1[1] - x[1]) * (o2[1] - x[1])) / (l1 * l2);
    let even = || (0..2).any(|k| (o1[k] - o2[k]).abs() <= ARM_SKEW && (o1[1 - k] + o2[1 - k] - 2.0 * x[1 - k]).abs() <= ARM_SKEW);
    let fits = ARROW.contains(&l1) && ARROW.contains(&l2) || ARROW.start() <= &l1.min(l2) && l1.max(l2) <= LONG_ARROW && cos >= NARROW_POINT && p.stroke.as_ref().is_some_and(|s| s.width <= THIN_ARROW) && even();
    (fits && (l1 - l2).abs() <= 0.2 * l1.max(l2) && (-0.2..=0.97).contains(&cos)).then_some((x, [o1, o2]))
}

/// Makes one path of the arms of an open arrow drawn one after the other as paths of their own, as some printers write
/// each line alone.
pub fn join_arrows(page: &mut Page) {
    let slanted = |p: &Path| only_line(p).is_some_and(|(a, b)| (a[0] - b[0]).abs() > SKEW && (a[1] - b[1]).abs() > SKEW);
    let mut paths = std::mem::take(&mut page.paths).into_iter().peekable();
    while let Some(mut p) = paths.next() {
        let next = paths.next_if(|q| {
            if q.z.abs_diff(p.z) != 1 || p.stroke != q.stroke || p.group != q.group || !slanted(&p) || !slanted(q) {
                return false;
            }
            let both = Path { segments: [&p.segments[..], &q.segments[..]].concat(), ..p.clone() };
            arrow(&both).is_some_and(|(tip, arms)| (0..2).any(|k| (arms[0][k] - arms[1][k]).abs() <= ARM_SKEW && (arms[0][1 - k] + arms[1][1 - k] - 2.0 * tip[1 - k]).abs() <= ARM_SKEW))
        });
        p.segments.extend(next.into_iter().flat_map(|q| q.segments));
        page.paths.push(p);
    }
}

/// Makes one path of a shape that a printer filled first and then drew its outline.
pub fn join_fills(page: &mut Page) {
    let mut paths = std::mem::take(&mut page.paths).into_iter().peekable();
    while let Some(mut p) = paths.next() {
        if let Some(q) = paths.next_if(|q| q.z.abs_diff(p.z) == 1 && p.group == q.group && p.fill.is_some() && p.stroke.is_none() && q.fill.is_none() && q.stroke.is_some() && p.segments == q.segments) {
            p.stroke = q.stroke;
        }
        page.paths.push(p);
    }
}

/// The line of a path, also when it is drawn in several pieces one after the other.
fn one_line(p: &Path) -> Option<Stretch> {
    let lines: Vec<Stretch> = p.segments.iter().map(is_line).collect::<Option<_>>()?;
    let (a, b) = (lines.first()?.0, lines.last()?.1);
    let on = lines.windows(2).all(|w| dist(w[0].1, w[1].0) <= SKEW) && (0..2).any(|k| lines.iter().all(|(p, q)| (p[1 - k] - a[1 - k]).abs() <= SKEW && (q[1 - k] - a[1 - k]).abs() <= SKEW && (q[k] - p[k]) * (b[k] - a[k]) > 0.0));
    on.then_some((a, b))
}

/// Makes square what stands for a joint of conductors: a slant of 45° from the end of one to the side of another becomes
/// the lines over their corner. A printer writes it and the ends of the conductors as paths of their own, on top of
/// the conductors themselves; what lies on another line goes.
pub fn join_nodes(page: &mut Page) {
    let lines: Vec<(usize, Stretch)> = page.paths.iter().enumerate().filter(|(_, p)| p.fill.is_none() && p.stroke.as_ref().is_some_and(|s| s.dash.is_empty())).filter_map(|(k, p)| Some((k, only_line(p)?))).collect();
    let cells = Cells::new(lines.iter().map(|l| l.1));
    let at = |p: Point| cells.at(p).map(|k| &lines[k]);
    let is_upright = |(a, b): Stretch| (a[0] - b[0]).abs() <= SKEW || (a[1] - b[1]).abs() <= SKEW;
    let short = |l: Stretch| (NODE.start() - SKEW..=NODE.end() + SKEW).contains(&dist(l.0, l.1));
    let mut gone: HashSet<usize> = HashSet::new();
    let covered = |a: Point, b: Point, of: usize, gone: &HashSet<usize>| at(a).any(|&(k, (c, d))| k != of && !gone.contains(&k) && page.paths[k].stroke == page.paths[of].stroke && is_upright((c, d)) && from_line(a, c, d) <= SKEW && from_line(b, c, d) <= SKEW);
    let mut made: Vec<(usize, Vec<Segment>)> = Vec::new();
    let mut nodes: Vec<(usize, Point)> = Vec::new();
    for &(k, (a, b)) in &lines {
        let d = [(a[0] - b[0]).abs(), (a[1] - b[1]).abs()];
        if (d[0] - d[1]).abs() > 2.0 * SKEW || !NODE.contains(&d[0]) {
            continue;
        }
        // Lines the slant goes on from: a level one at one end, a plumb one at the other, both towards one corner.
        let of = k;
        // Also a shorter one that another line goes on from at its far end, as the one before a fuse.
        let goes_on = |i: usize, far: Point, from: Point| at(far).any(|&(j, (c, e))| {
            let k = usize::from((far[0] - from[0]).abs() <= SKEW);
            let long = [c, e].iter().map(|q| (q[k] - far[k]) * (far[k] - from[k]).signum()).fold(0.0, f64::max);
            // It may turn there, as from one of several conductors side by side to the next one.
            let turns = || axis((c, e)) == Some(1 - k) && dist(c, e) > 2.0 * NODE.end() + SKEW;
            j != i && j != of && page.paths[j].stroke == page.paths[of].stroke && dist(c, far).min(dist(e, far)) <= SKEW && (axis((c, e)) == Some(k) && long > NODE.end() + SKEW || turns())
        });
        let enough = |i: usize, (c, e): Stretch, p: Point| dist(c, e) > NODE.end() + SKEW || dist(c, e) >= *NODE.start() && (dist(c, p) <= SKEW && goes_on(i, e, c) || dist(e, p) <= SKEW && goes_on(i, c, e));
        let touches = |p: Point, corner: Point| at(p).any(|&(i, (c, e))| i != k && is_upright((c, e)) && page.paths[i].stroke == page.paths[k].stroke && enough(i, (c, e), p) && from_line(p, c, e) <= SKEW && from_line([2.0 * p[0] - corner[0], 2.0 * p[1] - corner[1]], c, e) <= SKEW);
        let corners: Vec<Point> = [[b[0], a[1]], [a[0], b[1]]].into_iter().filter(|c| touches(a, *c) && touches(b, *c)).collect();
        let [corner] = corners[..] else { continue };
        nodes.push((k, corner));
    }
    for &(k, corner) in &nodes {
        let Some((a, b)) = only_line(&page.paths[k]) else { continue };
        let near = |i: usize| page.paths[i].z.abs_diff(page.paths[k].z) <= NODE_ORDER;
        let mut there: Vec<(usize, Stretch)> = at(corner).copied().collect();
        there.sort_by_key(|l| l.0);
        for (i, l) in there {
            // Or a line over the corner, half of it on the leg of a symbol and half on the conductor that goes on from it.
            let middle = [(l.0[0] + l.1[0]) / 2.0, (l.0[1] + l.1[1]) / 2.0];
            let over = || dist(middle, corner) <= SKEW && dist(l.0, l.1) <= 2.0 * NODE.end() + SKEW && covered(l.0, corner, i, &gone) && covered(corner, l.1, i, &gone);
            if near(i) && is_upright(l) && (short(l) && dist(l.0, corner).min(dist(l.1, corner)) <= SKEW && covered(l.0, l.1, i, &gone) || over()) {
                gone.insert(i);
            }
        }
        let parts: Vec<Segment> = [(a, corner), (b, corner)].into_iter().filter(|(p, q)| !covered(*p, *q, k, &gone)).map(|(p, q)| Segment::Line(p, q)).collect();
        made.push((k, parts));
    }
    // The corner of two conductors: both short lines lie on them.
    for w in lines.windows(2) {
        let [(i, l), (j, m)] = [w[0], w[1]];
        let meet = [l.0, l.1].into_iter().any(|p| dist(p, m.0).min(dist(p, m.1)) <= SKEW);
        if page.paths[j].z.abs_diff(page.paths[i].z) == 1 && is_upright(l) && is_upright(m) && short(l) && short(m) && meet && covered(l.0, l.1, i, &gone) && covered(m.0, m.1, j, &gone) {
            gone.extend([i, j]);
        }
    }
    for (k, parts) in made {
        if parts.is_empty() {
            continue;
        }
        page.paths[k].segments = parts;
    }
    page.joints.extend(nodes.iter().map(|n| n.1));
    let mut k = 0;
    page.paths.retain(|_| {
        k += 1;
        !gone.contains(&(k - 1))
    });
}

/// Makes one path of the four sides of a box drawn one after the other as paths of their own.
pub fn join_boxes(page: &mut Page) {
    let corner = |a: Point, b: Point| dist(a, b) <= SKEW;
    let mut gone = HashSet::new();
    // The paths come in the drawing order; the parts of one that was taken apart have the same place in it.
    let lines: Vec<(usize, Stretch)> = page.paths.iter().enumerate().filter(|p| wires::upright(&p.1.segments)).filter_map(|(k, p)| Some((k, only_line(p)?))).filter(|l| dist(l.1 .0, l.1 .1) > TOUCH).collect();
    let cells = Cells::new(lines.iter().map(|l| l.1));
    for &(k, (start, end)) in &lines {
        let p = &page.paths[k];
        if gone.contains(&k) || p.fill.is_some() {
            continue;
        }
        let near = |j: usize| j > k && page.paths[j].z.abs_diff(p.z) <= BOX_ORDER && !gone.contains(&j) && page.paths[j].stroke == p.stroke && page.paths[j].group == p.group;
        // From corner to corner, each side square to the one before.
        let (mut ring, mut at) = (vec![(k, (start, end))], end);
        while ring.len() < 4 {
            let last = ring[ring.len() - 1].1;
            let level = |l: Stretch| (l.0[1] - l.1[1]).abs() <= SKEW;
            let next = cells.at(at).map(|i| lines[i]).filter(|&(j, (a, b))| (corner(a, at) || corner(b, at)) && level((a, b)) != level(last) && ring.iter().all(|r| r.0 != j) && near(j)).min_by_key(|l| l.0);
            let next = next.map(|(j, (a, b))| if corner(a, at) { (j, (a, b)) } else { (j, (b, a)) });
            let Some(next) = next else { break };
            at = next.1 .1;
            ring.push(next);
        }
        if ring.len() == 4 && corner(at, start) {
            gone.extend(ring[1..].iter().map(|r| r.0));
            page.paths[k].segments = ring.into_iter().map(|(_, (a, b))| Segment::Line(a, b)).collect();
        }
    }
    // The sides far apart in the order: a ring of four lines with nothing else at its corners and no dot on it.
    let lines: Vec<(usize, Stretch)> = page.paths.iter().enumerate().filter(|(k, p)| !gone.contains(k) && p.fill.is_none() && wires::upright(&p.segments)).filter_map(|(k, p)| Some((k, only_line(p)?))).filter(|l| dist(l.1 .0, l.1 .1) >= BOX_SIDE).collect();
    let key = |p: Point| ((p[0] * 10.0).round() as i64, (p[1] * 10.0).round() as i64);
    let mut at: BTreeMap<(i64, i64), Vec<usize>> = BTreeMap::new();
    for (n, (_, (a, b))) in lines.iter().enumerate() {
        at.entry(key(*a)).or_default().push(n);
        at.entry(key(*b)).or_default().push(n);
    }
    let dots: Vec<Point> = page.paths.iter().filter(|p| wires::is_dot(p)).filter_map(Path::bounds).map(|r| [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0]).collect();
    for (n, &(k, (start, end))) in lines.iter().enumerate() {
        if gone.contains(&k) {
            continue;
        }
        let (mut ring, mut tip) = (vec![(n, (start, end))], end);
        while ring.len() < 5 {
            let last = ring[ring.len() - 1].0;
            let [i, j] = at[&key(tip)][..] else { break };
            let next = if i == last { j } else { i };
            let (id, (a, b)) = lines[next];
            if next == last || page.paths[id].stroke != page.paths[k].stroke {
                break;
            }
            let side = if key(a) == key(tip) { (a, b) } else { (b, a) };
            if next == n {
                break;
            }
            tip = side.1;
            ring.push((next, side));
        }
        let level = |l: Stretch| (l.0[1] - l.1[1]).abs() <= SKEW;
        if ring.len() != 4 || key(tip) != key(start) || at[&key(start)].len() != 2 || (0..4).any(|i| level(ring[i].1) == level(ring[(i + 1) % 4].1)) || dots.iter().any(|d| ring.iter().any(|r| from_line(*d, r.1 .0, r.1 .1) <= TOUCH)) {
            continue;
        }
        // The lines of a table end at its frame, those through a device go on as conductors.
        let r = ring.iter().map(|r| [r.1 .0[0].min(r.1 .1[0]), r.1 .0[1].min(r.1 .1[1]), r.1 .0[0].max(r.1 .1[0]), r.1 .0[1].max(r.1 .1[1])]).reduce(union).unwrap_or_default();
        let table = lines.iter().enumerate().any(|(m, &(id, (a, b)))| {
            let k = usize::from(!level((a, b)));
            let across = a[k].min(b[k]) - r[k] <= TOUCH && r[k + 2] - a[k].max(b[k]) <= TOUCH && within([a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1])], r, TOUCH);
            let goes_on = |p: Point| at[&key(p)].iter().any(|o| *o != m && !within(page.paths[lines[*o].0].bounds().unwrap_or_default(), r, TOUCH));
            !gone.contains(&id) && ring.iter().all(|s| s.0 != m) && across && r[1 - k] + TOUCH < a[1 - k] && a[1 - k] < r[3 - k] - TOUCH && !goes_on(a) && !goes_on(b)
        });
        if table {
            continue;
        }
        gone.extend(ring[1..].iter().map(|r| lines[r.0].0));
        page.paths[k].segments = ring.into_iter().map(|(_, (a, b))| Segment::Line(a, b)).collect();
    }
    let mut k = 0;
    page.paths.retain(|_| {
        k += 1;
        !gone.contains(&(k - 1))
    });
}

/// The same with sides that stop within the ink of the line before their corner. As paths of their own they would be
/// conductors that join all that ends at the device.
pub fn join_open_boxes(page: &mut Page) {
    let lines: Vec<(usize, Stretch)> = page.paths.iter().enumerate().filter(|(_, p)| p.fill.is_none() && p.stroke.is_some() && wires::upright(&p.segments)).filter_map(|(k, p)| Some((k, only_line(p)?))).filter(|l| dist(l.1 .0, l.1 .1) >= OPEN_BOX).collect();
    let cells = Cells::new(lines.iter().map(|l| l.1));
    let dots: Vec<Point> = page.paths.iter().filter(|p| wires::is_dot(p)).filter_map(Path::bounds).map(|r| [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0]).collect();
    let level = |l: Stretch| (l.0[1] - l.1[1]).abs() <= SKEW;
    let mut gone = HashSet::new();
    for &(k, side) in &lines {
        if gone.contains(&k) {
            continue;
        }
        let p = &page.paths[k];
        let near = |j: usize| j > k && page.paths[j].z.abs_diff(p.z) <= BOX_ORDER && !gone.contains(&j) && page.paths[j].stroke == p.stroke && page.paths[j].group == p.group;
        let mut ring = vec![(k, side)];
        while ring.len() < 4 {
            let last = ring[ring.len() - 1].1;
            let turned = cells.at(last.1).map(|i| lines[i]).map(|(j, (a, b))| (j, if dist(a, last.1) <= dist(b, last.1) { (a, b) } else { (b, a) }));
            let next = turned.filter(|&(j, l)| dist(l.0, last.1) <= OPEN_CORNER && level(l) != level(last) && near(j) && ring.iter().all(|r| r.0 != j)).min_by(|a, b| dist(a.1 .0, last.1).total_cmp(&dist(b.1 .0, last.1)));
            let Some(next) = next else { break };
            ring.push(next);
        }
        // Conductors around in a ring have a dot somewhere.
        if ring.len() != 4 || dist(ring[3].1 .1, side.0) > OPEN_CORNER || dots.iter().any(|d| ring.iter().any(|r| from_line(*d, r.1 .0, r.1 .1) <= TOUCH)) {
            continue;
        }
        let corner = |n: usize| {
            let (one, other) = (ring[n].1, ring[(n + 1) % 4].1);
            if level(one) { [other.0[0], one.0[1]] } else { [one.0[0], other.0[1]] }
        };
        let c = [corner(3), corner(0), corner(1), corner(2)];
        gone.extend(ring[1..].iter().map(|r| r.0));
        page.paths[k].segments = (0..4).map(|n| Segment::Line(c[n], c[(n + 1) % 4])).collect();
    }
    let mut k = 0;
    page.paths.retain(|_| {
        k += 1;
        !gone.contains(&(k - 1))
    });
}

/// Makes one path of the outline of a device with round corners whose lines and curves are paths of their own. Nothing else
/// of the same stroke drawn with them is at their ends.
pub fn join_round_boxes(page: &mut Page) {
    let turn = |p: &Path| matches!(p.segments[..], [Segment::Bezier(_)]);
    let upright = |p: &Path| only_line(p).filter(|l| crate::strokes::axis(*l).is_some());
    let parts: Vec<(usize, Stretch)> = page.paths.iter().enumerate().filter(|(_, p)| p.fill.is_none() && p.stroke.is_some()).filter_map(|(k, p)| Some((k, if turn(p) { p.segments[0].ends()? } else { upright(p)? }))).collect();
    let cells = Cells::new(parts.iter().map(|l| l.1));
    let mut gone: HashSet<usize> = HashSet::new();
    for &(k, first) in &parts {
        // From a line on, so that a curve is the last.
        if gone.contains(&k) || turn(&page.paths[k]) {
            continue;
        }
        let p = &page.paths[k];
        let near = |j: usize| page.paths[j].z.abs_diff(p.z) <= ORDER && !gone.contains(&j) && page.paths[j].stroke == p.stroke && page.paths[j].group == p.group;
        for start in [first, (first.1, first.0)] {
            let mut ring = vec![(k, start)];
            while ring.len() < ROUND_PARTS && (ring.len() < 2 || dist(ring[ring.len() - 1].1 .1, start.0) > REACH) {
                let (own, last) = ring[ring.len() - 1];
                let next: BTreeSet<usize> = cells.at(last.1).filter(|i| parts[*i].0 != own && near(parts[*i].0)).filter(|i| dist(parts[*i].1 .0, last.1).min(dist(parts[*i].1 .1, last.1)) <= REACH).collect();
                let Some(i) = next.first().filter(|i| next.len() == 1 && ring.iter().all(|r| r.0 != parts[**i].0)) else { break };
                let (j, (a, b)) = parts[*i];
                ring.push((j, if dist(a, last.1) <= dist(b, last.1) { (a, b) } else { (b, a) }));
            }
            let (last, n) = (ring[ring.len() - 1], ring.len());
            let turns = ring.iter().filter(|r| turn(&page.paths[r.0])).count();
            let alone = cells.at(start.0).map(|i| parts[i]).filter(|(j, _)| near(*j)).all(|(j, l)| ring.iter().any(|r| r.0 == j) || dist(l.0, start.0).min(dist(l.1, start.0)) > REACH);
            if dist(last.1 .1, start.0) > REACH || !alone || !(1..=4).contains(&turns) || n - turns < 4 || !turn(&page.paths[last.0]) {
                continue;
            }
            let r = ring.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |r, (_, (a, b))| [r[0].min(a[0]).min(b[0]), r[1].min(a[1]).min(b[1]), r[2].max(a[0]).max(b[0]), r[3].max(a[1]).max(b[1])]);
            if r[2] - r[0] < LEADS_BOX || r[3] - r[1] < LEADS_BOX {
                continue;
            }
            // A curve goes from the end of the line before it to the start of the line after it.
            let mut segments = Vec::new();
            for (i, (j, (a, b))) in ring.iter().enumerate() {
                segments.push(match &page.paths[*j].segments[0] {
                    Segment::Bezier(c) => {
                        let mut c = *c;
                        if dist(c[0], *a) > dist(c[3], *a) {
                            c.reverse();
                        }
                        (c[0], c[3]) = (ring[i - 1].1 .1, ring[(i + 1) % n].1 .0);
                        Segment::Bezier(c)
                    }
                    _ => Segment::Line(*a, *b),
                });
            }
            gone.extend(ring[1..].iter().map(|r| r.0));
            page.paths[k].segments = segments;
            break;
        }
    }
    let mut k = 0;
    page.paths.retain(|_| {
        k += 1;
        !gone.contains(&(k - 1))
    });
}

/// Makes one path of the outline of a device that goes on beyond what is drawn of it, when each of its lines is a path of its
/// own: a ring from corner to corner with two slants in a row, which may be dashed, and nothing else at its corners.
pub fn join_broken_rings(page: &mut Page) {
    let lines: Vec<(usize, Stretch)> = page.paths.iter().enumerate().filter(|(_, p)| p.fill.is_none() && p.stroke.is_some()).filter_map(|(k, p)| Some((k, only_line(p)?))).filter(|l| dist(l.1 .0, l.1 .1) >= BOX_EDGE).collect();
    if lines.iter().all(|l| axis(l.1).is_some()) {
        return;
    }
    let key = |p: Point| ((p[0] * 10.0).round() as i64, (p[1] * 10.0).round() as i64);
    let mut at: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (n, (_, (a, b))) in lines.iter().enumerate() {
        at.entry(key(*a)).or_default().push(n);
        at.entry(key(*b)).or_default().push(n);
    }
    let pen = |n: usize| page.paths[lines[n].0].stroke.as_ref().map(|s| s.width);
    let dots: Vec<Point> = page.paths.iter().filter(|p| wires::is_dot(p)).filter_map(Path::bounds).map(|r| [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0]).collect();
    let mut rings: Vec<Vec<(usize, Stretch)>> = Vec::new();
    let mut seen: HashSet<usize> = HashSet::new();
    for (n, &(_, side)) in lines.iter().enumerate() {
        if seen.contains(&n) || axis(side).is_none() || dist(side.0, side.1) < BROKEN_BOX {
            continue;
        }
        let mut ring = vec![(n, side)];
        let closed = loop {
            let (last, (_, tip)) = ring[ring.len() - 1];
            let [i, j] = at[&key(tip)][..] else { break false };
            let next = if i == last { j } else { i };
            if next == n && ring.len() > 2 {
                break true;
            }
            if ring.len() == RING || ring.iter().any(|r| r.0 == next) || pen(next) != pen(n) {
                break false;
            }
            let (a, b) = lines[next].1;
            ring.push((next, if key(a) == key(tip) { (a, b) } else { (b, a) }));
        };
        let slanted = |k: usize| axis(ring[k % ring.len()].1).is_none();
        // A slant alone is the blade of a contact; the sides run along each other.
        let broken = (0..ring.len()).any(|k| slanted(k) && slanted(k + 1)) && (0..ring.len()).all(|k| !slanted(k) || slanted(k + 1) || slanted(k + ring.len() - 1));
        let beside = ring[1..].iter().any(|r| axis(r.1) == axis(side) && dist(r.1 .0, r.1 .1) >= BROKEN_BOX);
        if closed && broken && beside && !dots.iter().any(|d| ring.iter().any(|r| from_line(*d, r.1 .0, r.1 .1) <= TOUCH)) {
            seen.extend(ring.iter().map(|r| r.0));
            rings.push(ring);
        }
    }
    let mut gone: HashSet<usize> = HashSet::new();
    for ring in rings {
        gone.extend(ring[1..].iter().map(|r| lines[r.0].0));
        let first = lines[ring[0].0].0;
        page.paths[first].segments = ring.into_iter().map(|(_, (a, b))| Segment::Line(a, b)).collect();
    }
    let mut k = 0;
    page.paths.retain(|_| {
        k += 1;
        !gone.contains(&(k - 1))
    });
}

/// Makes one path of the outline of a device that goes on beyond what is drawn of it: its sides, and the broken edge with
/// two slants in a row at least. As a path of their own the sides would be conductors that join all that ends there.
pub fn join_broken_boxes(page: &mut Page) {
    let run = |p: &Path| {
        let lines = p.segments.iter().map(is_line).collect::<Option<Vec<Stretch>>>()?;
        let open = lines.len() >= 3 && lines.windows(2).all(|w| dist(w[0].1, w[1].0) <= SKEW) && dist(lines[0].0, lines[lines.len() - 1].1) > BOX_SIDE;
        (open && p.fill.is_none() && p.stroke.is_some()).then_some(lines)
    };
    let place = |p: Point| (p[0].round() as i64, p[1].round() as i64);
    let (mut sides, mut edges) = (Vec::new(), HashMap::<(i64, i64), Vec<(usize, Vec<Stretch>)>>::new());
    for (k, p) in page.paths.iter().enumerate() {
        let Some(lines) = run(p) else { continue };
        if wires::upright(&p.segments) {
            if p.bounds().is_some_and(|r| size(r) >= BROKEN_BOX) {
                sides.push((k, lines));
            }
        } else if lines.windows(2).any(|w| w.iter().all(|l| axis(*l).is_none())) {
            // From both of its ends.
            let back: Vec<Stretch> = lines.iter().rev().map(|l| (l.1, l.0)).collect();
            for way in [lines, back] {
                edges.entry(place(way[0].0)).or_default().push((k, way));
            }
        }
    }
    if edges.is_empty() {
        return;
    }
    let dots: Vec<Point> = page.paths.iter().filter(|p| wires::is_dot(p)).filter_map(Path::bounds).map(|r| [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0]).collect();
    let mut gone: HashSet<usize> = HashSet::new();
    for (k, lines) in sides {
        let (start, end) = (lines[0].0, lines[lines.len() - 1].1);
        let (x, y) = place(end);
        let around = (-1..=1).flat_map(|i| (-1..=1).map(move |j| (x + i, y + j)));
        let fits = |(id, way): &&(usize, Vec<Stretch>)| !gone.contains(id) && page.paths[*id].stroke == page.paths[k].stroke && dist(way[0].0, end) <= TOUCH && dist(way[way.len() - 1].1, start) <= TOUCH;
        let hits: Vec<&(usize, Vec<Stretch>)> = around.filter_map(|c| edges.get(&c)).flatten().filter(fits).collect();
        let [(id, way)] = hits[..] else { continue };
        // A dot makes it a ring of conductors.
        if dots.iter().any(|d| lines.iter().any(|l| from_line(*d, l.0, l.1) <= TOUCH)) {
            continue;
        }
        gone.insert(*id);
        page.paths[k].segments.extend(way.iter().map(|l| Segment::Line(l.0, l.1)));
    }
    let mut k = 0;
    page.paths.retain(|_| {
        k += 1;
        !gone.contains(&(k - 1))
    });
}

/// A side of an outline drawn dash by dash: how many dashes at least, the longest of them, the widest gap, how much the
/// dashes and the gaps differ and the least part of a dash a gap is.
const SIDE_DASHES: usize = 5;
const SIDE_DASH: f64 = 4.0;
const SIDE_GAP: f64 = 1.5;
const SIDE_SPREAD: f64 = 0.4;
const SIDE_GAP_EQUAL: f64 = 0.3;
const SIDE_GAP_LEAST: f64 = 0.15;
/// The least gap between the dashes of a coupling: conductors may end a trace before the next one.
const COUPLING_GAP: f64 = 0.5;
/// How long all lines of a loose piece of such a row are together at most.
const LOOSE: f64 = 10.0;

/// A dash along its row, the place of the row and its path.
struct Dash {
    from: f64,
    to: f64,
    at: f64,
    path: usize,
}

/// The length of the dashes and of the gaps when these are a dashed line for sure; its ends may be cut off.
fn dashed_side(row: &[Dash]) -> Option<[f64; 2]> {
    if row.len() < SIDE_DASHES {
        return None;
    }
    let median = |mut v: Vec<f64>| {
        v.sort_by(f64::total_cmp);
        v[v.len() / 2]
    };
    let inner = &row[1..row.len() - 1];
    let long = |d: &Dash| d.to - d.from;
    let length = median(inner.iter().map(long).collect());
    let gaps: Vec<f64> = row.windows(2).map(|w| w[1].from - w[0].to).collect();
    let gap = median(gaps.clone());
    let whole = inner.iter().all(|d| (long(d) - length).abs() <= SIDE_SPREAD * length) && [&row[0], &row[row.len() - 1]].iter().all(|d| long(d) <= (1.0 + SIDE_SPREAD) * length + TOUCH);
    (whole && gap >= SIDE_GAP_LEAST * length && gaps.iter().all(|g| (g - gap).abs() <= SIDE_GAP_EQUAL)).then_some([length, gap])
}

/// Conductors end at the outline of a device. One that goes on in it, also after the gap of its own dashes, leads
/// through the outline of a place, a cabinet or an option.
fn conductors_end_at(page: &Page, own: &BTreeSet<usize>, r: Rect) -> bool {
    let others = || page.paths.iter().enumerate().filter(move |(i, p)| p.fill.is_none() && !own.contains(i));
    let inside = |p: Point| (0..2).all(|k| r[k] + TOUCH < p[k] && p[k] < r[k + 2] - TOUCH);
    let mut ends = 0;
    for (a, b) in others().flat_map(|(_, p)| p.segments.iter().filter_map(is_line)) {
        if inside(a) && !holds(r, b, TOUCH) || inside(b) && !holds(r, a, TOUCH) {
            return false;
        }
        for k in (0..2).filter(|k| (a[1 - k] - b[1 - k]).abs() <= SKEW) {
            let at = a[1 - k];
            if dist(a, b) < SKEW || at <= r[1 - k] + TOUCH || r[3 - k] - TOUCH <= at {
                continue;
            }
            // How far a point is beyond an edge, to the inside.
            for beyond in [&(|p: Point| p[k] - r[k]) as &dyn Fn(Point) -> f64, &|p: Point| r[k + 2] - p[k]] {
                let (outer, inner) = (beyond(a).min(beyond(b)), beyond(a).max(beyond(b)));
                if outer >= -TOUCH || inner < -TOUCH {
                    continue;
                }
                if inner > TOUCH {
                    return false;
                }
                let goes_on = others().filter_map(|(_, p)| only_line(p)).any(|(c, d)| {
                    let (near, far) = (beyond(c).min(beyond(d)), beyond(c).max(beyond(d)));
                    [c, d].iter().all(|p| (p[1 - k] - at).abs() <= SKEW) && (-TOUCH..=SIDE_GAP).contains(&near) && far > near + SKEW
                });
                if goes_on {
                    return false;
                }
                ends += 1;
            }
        }
    }
    ends >= 2
}

/// The outlines of devices drawn dash by dash: the paths, the frame and the length of the dashes and gaps.
fn dashed_boxes(page: &Page) -> Vec<(BTreeSet<usize>, Rect, [f64; 2])> {
    let tenth = |v: f64| (v * 10.0).round() as i64;
    let mut rows: BTreeMap<_, Vec<Dash>> = BTreeMap::new();
    for (i, p) in page.paths.iter().enumerate() {
        let Some(s) = p.stroke.as_ref().filter(|s| s.dash.is_empty() && p.fill.is_none()) else { continue };
        if !wires::upright(&p.segments) || !p.bounds().is_some_and(|r| size(r) <= SIDE_DASH) {
            continue;
        }
        for (a, b) in p.segments.iter().filter_map(is_line) {
            let k = usize::from((a[1] - b[1]).abs() > SKEW);
            let at = (a[1 - k] + b[1 - k]) / 2.0;
            let row = rows.entry((k, (at * 5.0).round() as i64, wires::width_of(p), s.color, p.group.as_str())).or_default();
            row.push(Dash { from: a[k].min(b[k]), to: a[k].max(b[k]), at, path: i });
        }
    }
    // The sides by their way, place and ends, and the places of the level ones by their ends.
    let mut sides = BTreeMap::new();
    let mut level: BTreeMap<_, BTreeSet<i64>> = BTreeMap::new();
    for ((k, _, width, color, group), mut row) in rows {
        row.sort_by(|a, b| a.from.total_cmp(&b.from));
        while !row.is_empty() {
            let end = row.windows(2).position(|w| !(w[1].from > w[0].to && w[1].from - w[0].to <= SIDE_GAP)).map_or(row.len(), |n| n + 1);
            let side: Vec<Dash> = row.drain(..end).collect();
            let Some(dash) = dashed_side(&side) else { continue };
            let (from, to, at) = (side[0].from, side[side.len() - 1].to, side[0].at);
            let style = (width, color, group);
            if k == 0 {
                level.entry((tenth(from), tenth(to), style)).or_default().insert(tenth(at));
            }
            sides.insert((k, tenth(at), tenth(from), tenth(to), style), (at, from, to, dash, side.iter().map(|d| d.path).collect::<Vec<_>>()));
        }
    }
    let dots: Vec<Point> = page.paths.iter().filter(|p| wires::is_dot(p)).filter_map(Path::bounds).map(|r| [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0]).collect();
    let mut out = Vec::new();
    for ((from, to, style), at) in level {
        let at: Vec<i64> = at.into_iter().collect();
        for w in at.windows(2) {
            let keys = [(0, w[0], from, to, style), (0, w[1], from, to, style), (1, from, w[0], w[1], style), (1, to, w[0], w[1], style)];
            let [Some(top), Some(bottom), Some(left), Some(right)] = keys.map(|k| sides.get(&k)) else { continue };
            let r = [left.0, top.0, right.0, bottom.0];
            let own: BTreeSet<usize> = [top, bottom, left, right].iter().flat_map(|s| s.4.iter().copied()).collect();
            let c = [[r[0], r[1]], [r[2], r[1]], [r[2], r[3]], [r[0], r[3]]];
            let on_edge = |p: Point| (0..4).any(|k| from_line(p, c[k], c[(k + 1) % 4]) <= TOUCH);
            // A dot makes it a ring of conductors.
            if !dots.iter().any(|d| on_edge(*d)) && own.iter().flat_map(|i| &page.paths[*i].segments).filter_map(is_line).all(|(a, b)| on_edge(a) && on_edge(b)) && conductors_end_at(page, &own, r) {
                out.push((own, r, top.3));
            }
        }
    }
    out
}

/// Makes one dashed path of the outline of a device that is drawn dash by dash, each a path of its own: otherwise its
/// sides are conductors that join all that ends there.
pub fn join_dashed_boxes(page: &mut Page) {
    let mut taken: HashSet<usize> = HashSet::new();
    let mut gone: HashSet<usize> = HashSet::new();
    for (own, r, dash) in dashed_boxes(page) {
        let Some(&first) = own.first().filter(|_| own.iter().all(|i| !taken.contains(i))) else { continue };
        let c = [[r[0], r[1]], [r[2], r[1]], [r[2], r[3]], [r[0], r[3]]];
        let p = &mut page.paths[first];
        p.segments = (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect();
        if let Some(s) = &mut p.stroke {
            s.dash = dash.to_vec();
        }
        gone.extend(own.iter().copied().filter(|i| *i != first));
        taken.extend(own);
    }
    let mut k = 0;
    page.paths.retain(|_| {
        k += 1;
        !gone.contains(&(k - 1))
    });
}

/// The fields of terminals along such an outline: how far apart its lines are there, and how many sides of fields at least.
const FIELD: std::ops::RangeInclusive<f64> = 1.0..=8.0;
const FIELD_SIDES: usize = 2;

/// Makes one path of the outline of a device that goes on on another page beyond an edge of dashes: its long sides end at
/// the row of dashes, which goes on a little beyond both, and at the other edge, a line or a row of dashes as well. Between
/// two of them stand the fields of its terminals. As conductors these lines would join all that ends at the device. The
/// fields make it one: across conductors side by side they would be joints without a dot.
pub fn join_boxes_that_go_on(page: &mut Page) {
    let mut lines: [BTreeMap<i64, Vec<Dash>>; 2] = Default::default();
    let mut dashes: BTreeMap<(usize, i64, Option<Width>), Vec<Dash>> = BTreeMap::new();
    let plain = |p: &Path| p.fill.is_none() && p.role == Role::Open && p.stroke.as_ref().is_some_and(|s| s.dash.is_empty());
    for (path, p) in page.paths.iter().enumerate().filter(|p| plain(p.1)) {
        let Some((k, (a, b))) = only_line(p).and_then(|l| Some((axis(l)?, l))) else { continue };
        let dash = || Dash { from: a[k].min(b[k]), to: a[k].max(b[k]), at: a[1 - k], path };
        lines[k].entry(a[1 - k].round() as i64).or_default().push(dash());
        if dist(a, b) <= SIDE_DASH {
            dashes.entry((k, (a[1 - k] * 5.0).round() as i64, wires::width_of(p))).or_default().push(dash());
        }
    }
    let mut rows: Vec<(usize, Vec<Dash>)> = Vec::new();
    for ((k, ..), mut row) in dashes {
        row.sort_by(|a, b| a.from.total_cmp(&b.from));
        while !row.is_empty() {
            let end = row.windows(2).position(|w| !(w[1].from > w[0].to && w[1].from - w[0].to <= SIDE_GAP)).map_or(row.len(), |n| n + 1);
            let side: Vec<Dash> = row.drain(..end).collect();
            if dashed_side(&side).is_some() {
                rows.push((k, side));
            }
        }
    }
    if rows.is_empty() {
        return;
    }
    let level: Vec<(usize, Stretch)> = page.paths.iter().filter(|p| plain(p)).flat_map(|p| p.segments.iter().filter_map(is_line)).filter(|l| FIELD.contains(&dist(l.0, l.1))).filter_map(|l| Some((axis(l)?, l))).collect();
    let dots: Vec<Point> = page.paths.iter().filter(|p| wires::is_dot(p)).filter_map(Path::bounds).map(|r| [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0]).collect();
    let beside = |k: usize, at: f64| {
        let c = at.round() as i64;
        lines[k].range(c - 1..=c + 1).flat_map(|r| r.1).filter(move |d| (d.at - at).abs() <= SKEW)
    };
    // How far the pieces of a line lead on from a place.
    let leads = |k: usize, at: f64, from: f64, way: f64| {
        let mut end = from;
        loop {
            let next = beside(k, at).map(|d| if way > 0.0 { (d.from, d.to) } else { (d.to, d.from) }).filter(|(near, far)| (near - end) * way <= TOUCH && (far - end) * way > TOUCH).map(|d| d.1).next();
            let Some(far) = next else { break end };
            end = far;
        }
    };
    let mut boxes: Vec<(usize, Rect, BTreeSet<usize>)> = Vec::new();
    for (k, row) in &rows {
        let (k, at, start, stop) = (*k, row[0].at, row[0].from, row[row.len() - 1].to);
        let n = 1 - k;
        let own: HashSet<usize> = row.iter().map(|d| d.path).collect();
        let dashes = &own;
        let across = || lines[n].range(start.floor() as i64..=stop.ceil() as i64).flat_map(|r| r.1).filter(move |d| start + SKEW < d.at && d.at < stop - SKEW && !dashes.contains(&d.path));
        let here = |v: f64| (v - at).abs() <= TOUCH;
        // What goes on through the row leads through the edge of a place.
        if across().any(|d| d.from < at - 2.0 * TOUCH && d.to > at + 2.0 * TOUCH) {
            continue;
        }
        for way in [1.0, -1.0] {
            let mut sides: Vec<(f64, f64)> = across().filter(|d| here(if way > 0.0 { d.from } else { d.to })).map(|d| (d.at, leads(n, d.at, at, way))).collect();
            sides.sort_by(|a, b| a.0.total_cmp(&b.0));
            let [(top, edge), .., (bottom, other)] = sides[..] else { continue };
            if (other - edge).abs() > TOUCH || (edge - at).abs() < BROKEN_BOX || bottom - top < *FIELD.start() {
                continue;
            }
            sides.retain(|s| (s.1 - edge).abs() <= TOUCH);
            let solid = leads(k, edge, top, 1.0) >= bottom - TOUCH && beside(k, edge).all(|d| d.to < top || d.from > bottom || top - TOUCH <= d.from && d.to <= bottom + TOUCH);
            let broken = rows.iter().find(|(m, r)| *m == k && (r[0].at - edge).abs() <= TOUCH && r[0].from < top && r[r.len() - 1].to > bottom);
            if !solid && broken.is_none() {
                continue;
            }
            let (low, high) = (at.min(edge), at.max(edge));
            let on_side = |p: &Point| sides.iter().any(|s| (p[k] - s.0).abs() <= TOUCH);
            let is_field = |(a, b): &Stretch| low + TOUCH < a[n] && a[n] < high - TOUCH && on_side(a) && on_side(b);
            if level.iter().filter(|(m, l)| *m == k && is_field(l)).count() < FIELD_SIDES {
                continue;
            }
            let r = if k == 1 { [low, top, high, bottom] } else { [top, low, bottom, high] };
            let c = [[r[0], r[1]], [r[2], r[1]], [r[2], r[3]], [r[0], r[3]]];
            // A dot makes it a ring of conductors.
            if dots.iter().any(|d| (0..4).any(|i| from_line(*d, c[i], c[(i + 1) % 4]) <= TOUCH)) {
                continue;
            }
            let mut all: BTreeSet<usize> = own.iter().copied().collect();
            all.extend(broken.iter().flat_map(|b| &b.1).map(|d| d.path));
            all.extend(sides.iter().flat_map(|s| beside(n, s.0)).filter(|d| low - TOUCH <= d.from && d.to <= high + TOUCH).map(|d| d.path));
            all.extend(beside(k, edge).filter(|d| top - TOUCH <= d.from && d.to <= bottom + TOUCH).map(|d| d.path));
            all.extend(page.paths.iter().enumerate().filter(|(_, p)| plain(p) && only_line(p).is_some_and(|l| axis(l) == Some(k) && FIELD.contains(&dist(l.0, l.1)) && is_field(&l))).map(|p| p.0));
            let Some(first) = beside(n, top).find(|d| all.contains(&d.path)).map(|d| d.path) else { continue };
            if boxes.iter().all(|b| b.2.is_disjoint(&all)) {
                boxes.push((first, r, all));
            }
        }
    }
    for (first, r, all) in boxes {
        for i in all.into_iter().filter(|i| *i != first) {
            page.paths[i].role = Role::Apart;
        }
        let c = [[r[0], r[1]], [r[2], r[1]], [r[2], r[3]], [r[0], r[3]]];
        page.paths[first].segments = (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect();
    }
}

/// The leg of a fuse that ends at another symbol and at no conductor becomes one, or nothing would show that both are
/// connected. All of it: a shorter piece may be too short for a net. In a holder, a dashed outline that the line leads
/// across from side to side, the legs are longer than those of a symbol, and both are conductors.
pub fn part_fuses(page: &mut Page) {
    let lines: Vec<(usize, Stretch)> = page.paths.iter().enumerate().filter(|(_, p)| p.fill.is_none() && p.stroke.is_some()).flat_map(|(k, p)| p.segments.iter().filter_map(is_line).map(move |l| (k, l))).collect();
    let cells = Cells::new(lines.iter().map(|l| l.1));
    // What a leg may end at: the circle of a terminal too.
    let shapes: Vec<(usize, Stretch)> = page.paths.iter().enumerate().flat_map(|(k, p)| all_stretches(p).into_iter().map(move |l| (k, l))).collect();
    let around = Cells::new(shapes.iter().map(|l| l.1));
    let last = page.paths.iter().map(|p| p.z).max().unwrap_or(0);
    let holders = std::cell::OnceCell::new();
    let mut new: Vec<Path> = Vec::new();
    for body in 0..page.paths.len() {
        let p = &page.paths[body];
        let Some(r) = p.bounds().filter(|r| p.stroke.is_some() && size(*r) <= BODY && size(*r) > 0.0) else { continue };
        if !(closed(p) && p.segments.len() <= 5 && wires::upright(&p.segments) || matches!(p.segments[..], [Segment::Rect(..)])) {
            continue;
        }
        let k = usize::from(r[3] - r[1] > r[2] - r[0]);
        if r[k + 2] - r[k] < BODY_RATIO * (r[3 - k] - r[1 - k]) {
            continue;
        }
        let middle = (r[1 - k] + r[3 - k]) / 2.0;
        let mut end = [middle; 2];
        end[k] = r[k];
        let ahead = |(a, b): Stretch| [r[k] - a[k].min(b[k]), a[k].max(b[k]) - r[k + 2]];
        // From one side of a dashed outline to the other, or to the edge of the terminals there. A text in the body is the
        // number of the conductor.
        let held = |(a, b): Stretch| {
            let (from, to) = (a[k].min(b[k]), a[k].max(b[k]));
            let across = |o: &Rect| (o[k] - from).abs() <= CUP / 2.0 && (o[k + 2] - to).abs() <= CUP / 2.0 && o[1 - k] < r[1 - k] && r[3 - k] < o[3 - k];
            ahead((a, b)).iter().all(|d| *d >= *LEG.start()) && holders.get_or_init(|| dashed_outlines(page)).iter().any(across) && !page.texts.iter().filter(|t| !t.text.trim().is_empty()).map(|t| t.bounds()).any(|t| holds(r, [(t[0] + t[2]) / 2.0, (t[1] + t[3]) / 2.0], 0.0))
        };
        let through = cells.at(end).map(|n| lines[n]).find(|&(i, l)| {
            i != body && only_line(&page.paths[i]).is_some() && page.paths[i].z.abs_diff(p.z) <= BODY_ORDER && [l.0, l.1].iter().all(|q| (q[1 - k] - middle).abs() <= SKEW) && (ahead(l).iter().all(|d| LEG.contains(d)) || held(l))
        });
        let Some((id, (a, b))) = through else { continue };
        let long = ahead((a, b)).iter().any(|d| d > LEG.end());
        let mut kept = [a, b];
        for (n, tip) in [a, b].into_iter().enumerate() {
            // A conductor may end a little before the leg; a piece of the leg would not be joined with it.
            let goes_on = cells.at(tip).map(|n| lines[n]).filter(|l| l.0 != id && l.0 != body).any(|(_, (c, d))| {
                let gap = dist(c, tip).min(dist(d, tip));
                gap <= TOUCH && dist(c, d) > *LEG.end() || gap > TOUCH && gap <= REACH && [c, d].iter().all(|q| (q[1 - k] - middle).abs() <= SKEW)
            });
            let meets = around.at(tip).map(|n| shapes[n]).any(|(i, (c, d))| i != id && i != body && from_line(tip, c, d) <= REACH);
            if !long && (goes_on || !meets) {
                continue;
            }
            let edge = if tip[k] < r[k] { r[k] } else { r[k + 2] };
            let mut root = tip;
            root[k] = edge;
            kept[n] = root;
            new.push(Path { segments: vec![Segment::Line(root, tip)], z: last + (new.len() + 1) * (2 * ORDER + 1), ..page.paths[id].clone() });
        }
        page.paths[id].segments = vec![Segment::Line(kept[0], kept[1])];
    }
    page.paths.extend(new);
}

/// A long body with a leg of its own at both ends, as a winding or a resistor: the tips of its legs along the axis `k`,
/// with the place across.
fn between_legs(page: &Page, lines: &[(usize, Stretch)], cells: &Cells, body: usize) -> Option<(usize, f64, [f64; 2])> {
    let p = &page.paths[body];
    let r = p.bounds().filter(|r| size(*r) <= BODY)?;
    if !(closed(p) && p.segments.len() <= 5 && wires::upright(&p.segments) || matches!(p.segments[..], [Segment::Rect(..)])) {
        return None;
    }
    let k = usize::from(r[3] - r[1] > r[2] - r[0]);
    if r[3 - k] - r[1 - k] <= 0.0 || r[k + 2] - r[k] < BODY_RATIO * (r[3 - k] - r[1 - k]) {
        return None;
    }
    Some((k, (r[1 - k] + r[3 - k]) / 2.0, leg_tips(page, lines, cells, body, r, k)?))
}

/// The tips of the legs in the middle of two sides of a body, along the axis `k`.
fn leg_tips(page: &Page, lines: &[(usize, Stretch)], cells: &Cells, body: usize, r: Rect, k: usize) -> Option<[f64; 2]> {
    let (p, middle) = (&page.paths[body], (r[1 - k] + r[3 - k]) / 2.0);
    let tip = |edge: f64, out: f64| {
        let mut root = [middle; 2];
        root[k] = edge;
        cells.at(root).map(|n| lines[n]).find_map(|(i, (a, b))| {
            if i == body || only_line(&page.paths[i]).is_none() || page.paths[i].z.abs_diff(p.z) > BOX_ORDER {
                return None;
            }
            let (from, to) = if dist(a, root) < dist(b, root) { (a, b) } else { (b, a) };
            (dist(from, root) <= TOUCH && (to[1 - k] - middle).abs() <= SKEW && LEG.contains(&(out * (to[k] - edge)))).then_some(to[k])
        })
    };
    Some([tip(r[k], -1.0)?, tip(r[k + 2], 1.0)?])
}

/// What is left of a line along the axis `k` at this place across when it is cut from one place to the other.
fn parted(s: &Segment, k: usize, across: f64, [from, to]: [f64; 2]) -> Vec<Segment> {
    let Some((a, b)) = is_line(s).filter(|l| [l.0, l.1].iter().all(|q| (q[1 - k] - across).abs() <= SKEW)) else { return vec![s.clone()] };
    let ends = if a[k] <= b[k] { [from, to] } else { [to, from] };
    let before = [ends[0] - a[k], b[k] - ends[1]].map(|d| if a[k] <= b[k] { d } else { -d });
    // One that only reaches from tip to tip is a line of the device.
    if before.iter().any(|d| *d < -TOUCH) || before.iter().all(|d| *d <= TOUCH) {
        return vec![s.clone()];
    }
    let at = |along: f64, of: Point| if k == 0 { [along, of[1]] } else { [of[0], along] };
    let parts = [(a, at(ends[0], a)), (at(ends[1], b), b)];
    parts.into_iter().zip(before).filter(|(_, d)| *d > TOUCH).map(|((a, b), _)| Segment::Line(a, b)).collect()
}

/// Ends a conductor drawn on straight through a device with legs of its own at their tips. Behind a filled body it is
/// not even seen, and it would bridge the device.
pub fn part_bridges(page: &mut Page) {
    let lines: Vec<(usize, Stretch)> = page.paths.iter().enumerate().filter(|(_, p)| p.fill.is_none() && p.stroke.is_some()).flat_map(|(k, p)| p.segments.iter().filter_map(is_line).map(move |l| (k, l))).collect();
    let cells = Cells::new(lines.iter().map(|l| l.1));
    for body in 0..page.paths.len() {
        let Some((k, middle, [from, to])) = between_legs(page, &lines, &cells, body) else { continue };
        let mut start = [middle; 2];
        start[k] = from;
        let z = page.paths[body].z;
        let near: BTreeSet<usize> = cells.at(start).map(|n| lines[n].0).filter(|i| page.paths[*i].z.abs_diff(z) > BOX_ORDER).collect();
        for i in near {
            page.paths[i].segments = page.paths[i].segments.iter().flat_map(|s| parted(s, k, middle, [from, to])).collect();
        }
    }
}

/// Cuts a conductor that runs along a side of a device whose legs both end at nothing, as a coil set down beside its place
/// in the conductor. As drawn it would bridge the device; it ends at each of its sides instead.
pub fn part_beside(page: &mut Page) {
    let lines: Vec<(usize, Stretch)> = page.paths.iter().enumerate().filter(|(_, p)| p.fill.is_none() && p.stroke.is_some()).flat_map(|(k, p)| p.segments.iter().filter_map(is_line).map(move |l| (k, l))).collect();
    let cells = Cells::new(lines.iter().map(|l| l.1));
    let shapes: Vec<(usize, Stretch)> = page.paths.iter().enumerate().flat_map(|(k, p)| all_stretches(p).into_iter().map(move |l| (k, l))).collect();
    let around = Cells::new(shapes.iter().map(|l| l.1));
    for body in 0..page.paths.len() {
        let p = &page.paths[body];
        let Some(r) = p.bounds().filter(|r| p.stroke.is_some() && size(*r) <= BODY && r[2] - r[0] >= BODY_LEAST && r[3] - r[1] >= BODY_LEAST) else { continue };
        if !(closed(p) && p.segments.len() <= 5 && wires::upright(&p.segments) || matches!(p.segments[..], [Segment::Rect(..)])) {
            continue;
        }
        for k in 0..2 {
            let Some(tips) = leg_tips(page, &lines, &cells, body, r, k) else { continue };
            let place = |across: f64, along: f64| if k == 0 { [along, across] } else { [across, along] };
            let free = |tip: f64| {
                let p = place((r[1 - k] + r[3 - k]) / 2.0, tip);
                around.at(p).map(|n| shapes[n]).filter(|(_, (a, b))| from_line(p, *a, *b) <= TOUCH).map(|s| s.0).collect::<BTreeSet<_>>().len() <= 1
            };
            if !tips.iter().all(|t| free(*t)) {
                continue;
            }
            for side in [r[1 - k], r[3 - k]] {
                // From before the one tip to beyond the other.
                let along: BTreeSet<usize> = cells.at(place(side, r[k])).map(|n| lines[n]).filter(|(i, (a, b))| {
                    *i != body && [a, b].iter().all(|q| (q[1 - k] - side).abs() <= SKEW) && a[k].min(b[k]) < tips[0] - TOUCH && a[k].max(b[k]) > tips[1] + TOUCH
                }).map(|l| l.0).collect();
                for i in along {
                    page.paths[i].segments = page.paths[i].segments.iter().flat_map(|s| parted(s, k, side, tips)).collect();
                }
            }
        }
    }
}

/// Ends a line drawn straight through a diode at its bar and at the foot of its triangle. As drawn it would bridge the
/// diode, also the one within a transistor. The bar may be drawn as two halves, and a diode for both ways has a triangle on
/// each side of it.
pub fn part_diodes(page: &mut Page) {
    let lines: Vec<(usize, Stretch)> = page.paths.iter().enumerate().filter(|(_, p)| p.fill.is_some() || p.stroke.is_some()).flat_map(|(i, p)| p.segments.iter().filter_map(is_line).map(move |l| (i, l))).collect();
    let cells = Cells::new(lines.iter().map(|l| l.1));
    // Along which axis a line goes through, where across, and from where to where it is no conductor.
    let mut cuts: Vec<(usize, f64, [f64; 2], BTreeSet<usize>)> = Vec::new();
    // The other half of a bar goes on from either end of a line, as long as it.
    let halves = lines.iter().enumerate().flat_map(|(n, &(i, l))| {
        let (lines, cells) = (&lines, &cells);
        [(l.0, l.1), (l.1, l.0)].into_iter().filter(move |_| axis(l).is_some()).flat_map(move |(far, tip)| {
            let to = [2.0 * tip[0] - far[0], 2.0 * tip[1] - far[1]];
            cells.at(tip).filter(move |m| *m > n).map(move |m| lines[m].1).filter(move |(a, b)| dist(*a, tip).max(dist(*b, to)).min(dist(*b, tip).max(dist(*a, to))) <= TOUCH).map(move |_| (i, (far, to)))
        })
    });
    let bars: Vec<(usize, Stretch)> = lines.iter().copied().chain(halves).collect();
    for (i, bar) in bars {
        let Some(k) = axis(bar).filter(|_| page.paths[i].fill.is_none() && DIODE_BAR.contains(&dist(bar.0, bar.1))) else { continue };
        let tip = [(bar.0[0] + bar.1[0]) / 2.0, (bar.0[1] + bar.1[1]) / 2.0];
        let x = 1 - k;
        // The far ends of the two sides that meet in the middle of the bar.
        let far: Vec<Point> = cells.at(tip).map(|n| lines[n].1).filter(|l| axis(*l).is_none()).filter_map(|(a, b)| if dist(a, tip) <= TOUCH { Some(b) } else { (dist(b, tip) <= TOUCH).then_some(a) }).collect();
        let feet = [-1.0, 1.0].map(|side| far.iter().filter(|u| u[k] < tip[k] && (u[x] - tip[x]) * side > 0.0).find_map(|u| {
            let v = far.iter().find(|v| (u[x] - v[x]).abs() <= TOUCH && (u[k] + v[k] - 2.0 * tip[k]).abs() <= TOUCH)?;
            let (wide, high) = (v[k] - u[k], (u[x] - tip[x]).abs());
            let closed = cells.at(*u).map(|n| lines[n].1).any(|(a, b)| dist(a, *u).max(dist(b, *v)).min(dist(b, *u).max(dist(a, *v))) <= TOUCH);
            (closed && DIODE_FOOT.contains(&(wide / dist(bar.0, bar.1))) && DIODE_HIGH.contains(&(high / wide))).then_some(u[x])
        }));
        if feet == [None, None] {
            continue;
        }
        let through: BTreeSet<usize> = cells.at(tip).map(|n| lines[n]).filter(|(j, l)| page.paths[*j].fill.is_none() && axis(*l) == Some(x) && [l.0, l.1].iter().all(|p| (p[k] - tip[k]).abs() <= SKEW)).map(|l| l.0).collect();
        cuts.extend(feet.into_iter().flatten().map(|foot| (x, tip[k], [foot.min(tip[x]), foot.max(tip[x])], through.clone())));
    }
    let mut single: BTreeSet<usize> = BTreeSet::new();
    for (x, across, ends, through) in cuts {
        for j in through {
            if only_line(&page.paths[j]).is_some() {
                single.insert(j);
            }
            page.paths[j].segments = page.paths[j].segments.iter().flat_map(|s| parted(s, x, across, ends)).collect();
        }
    }
    // A line in pieces would be taken for the drawing of a symbol: each piece is a line of its own.
    let last = page.paths.iter().map(|p| p.z).max().unwrap_or(0);
    let mut new: Vec<Path> = Vec::new();
    for j in single {
        for s in page.paths[j].segments.split_off(1) {
            new.push(Path { segments: vec![s], z: last + (new.len() + 1) * (2 * ORDER + 1), ..page.paths[j].clone() });
        }
    }
    page.paths.extend(new);
}

/// Parts the connections of a device that begin inside its box, beside their names, at the side they lead through: outside
/// they are the legs of the box, inside they join nothing. Two or more of one length lead through one side, drawn right
/// after the box, nothing is at their inner ends, and a conductor goes on from one of them at least.
pub fn part_leads(page: &mut Page) {
    let lines: Vec<(usize, Stretch)> = page.paths.iter().enumerate().filter(|(_, p)| p.fill.is_none() && p.stroke.is_some()).flat_map(|(k, p)| p.segments.iter().filter_map(is_line).map(move |l| (k, l))).collect();
    let cells = Cells::new(lines.iter().map(|l| l.1));
    let mut inner: Vec<(usize, Path)> = Vec::new();
    for body in 0..page.paths.len() {
        let p = &page.paths[body];
        let Some(r) = p.bounds().filter(|r| p.fill.is_none() && p.stroke.is_some() && r[2] - r[0] >= LEADS_BOX && r[3] - r[1] >= LEADS_BOX) else { continue };
        if !(closed(p) && (4..=5).contains(&p.segments.len()) && wires::upright(&p.segments) || matches!(p.segments[..], [Segment::Rect(..)])) {
            continue;
        }
        let after = || page.paths[body + 1..].iter().enumerate().map(|(n, q)| (body + 1 + n, q)).take_while(|(_, q)| q.z.abs_diff(p.z) <= ORDER);
        for (k, side, way) in [(0, r[0], -1.0), (0, r[2], 1.0), (1, r[1], -1.0), (1, r[3], 1.0)] {
            let lead = |q: &Path| {
                let (a, b) = only_line(q).filter(|_| q.stroke == p.stroke && q.group == p.group && q.fill.is_none() && q.role == Role::Open)?;
                let (from, to) = if (b[k] - a[k]) * way > 0.0 { (a, b) } else { (b, a) };
                let fits = (a[1 - k] - b[1 - k]).abs() <= SKEW && LEAD_IN.contains(&((side - from[k]) * way)) && LEAD_OUT.contains(&((to[k] - side) * way)) && r[1 - k] + TOUCH < a[1 - k] && a[1 - k] < r[3 - k] - TOUCH;
                fits.then_some((from, to))
            };
            let all: Vec<(usize, Point, Point)> = after().filter_map(|(i, q)| lead(q).map(|(from, to)| (i, from, to))).collect();
            let Some(first) = all.first().copied() else { continue };
            let alike = all.iter().all(|l| (l.1[k] - first.1[k]).abs() <= SKEW && (l.2[k] - first.2[k]).abs() <= SKEW);
            let free = |l: &(usize, Point, Point)| cells.at(l.1).map(|n| lines[n]).all(|(i, (a, b))| i == l.0 || from_line(l.1, a, b) > TOUCH);
            let goes_on = |l: &(usize, Point, Point)| cells.at(l.2).map(|n| lines[n]).any(|(i, (a, b))| i != l.0 && (a[1 - k] - b[1 - k]).abs() <= SKEW && [a, b].iter().any(|q| dist(*q, l.2) <= REACH));
            if all.len() < 2 || !alike || !all.iter().all(free) || !all.iter().any(goes_on) {
                continue;
            }
            for (i, from, to) in all {
                let mut at = from;
                at[k] = side;
                inner.push((i, Path { segments: vec![Segment::Line(from, at)], role: Role::Apart, ..page.paths[i].clone() }));
                inner.push((i, Path { segments: vec![Segment::Line(at, to)], ..page.paths[i].clone() }));
            }
        }
    }
    if inner.is_empty() {
        return;
    }
    let mut parts: HashMap<usize, Vec<Path>> = HashMap::new();
    for (i, p) in inner {
        parts.entry(i).or_default().push(p);
    }
    page.paths = std::mem::take(&mut page.paths).into_iter().enumerate().flat_map(|(i, p)| parts.remove(&i).map(|mut two| { two.truncate(2); two }).unwrap_or_else(|| vec![p])).collect();
}

/// Makes the hook of a contact closed at rest and the leg it hangs at one path with the blade, when they are drawn right
/// after or before it. Else they are as good as a conductor, which would end aside at the tip of the blade.
pub fn join_hooks(page: &mut Page) {
    let plain = |p: &Path| p.fill.is_none() && p.stroke.is_some() && p.role != Role::Conductor;
    let lines: Vec<(usize, Stretch)> = page.paths.iter().enumerate().filter(|(_, p)| plain(p)).flat_map(|(k, p)| p.segments.iter().filter_map(is_line).map(move |l| (k, l))).collect();
    let cells = Cells::new(lines.iter().map(|l| l.1));
    let all: Vec<Stretch> = page.paths.iter().filter(|p| p.stroke.is_some()).flat_map(|p| p.segments.iter().filter_map(is_line)).filter(|l| crate::strokes::axis(*l).is_some()).collect();
    let over = Cells::new(all.iter().copied());
    let mut gone: HashSet<usize> = HashSet::new();
    for blade in 0..page.paths.len() {
        let p = &page.paths[blade];
        let own: Vec<Stretch> = p.segments.iter().filter_map(is_line).collect();
        if !plain(p) || gone.contains(&blade) || own.len() != p.segments.len() || own.len() > 2 {
            continue;
        }
        let slants: Vec<Stretch> = own.iter().copied().filter(|l| crate::strokes::axis(*l).is_none() && HOOK_BLADE.contains(&dist(l.0, l.1))).collect();
        let [slant] = slants[..] else { continue };
        let near = |i: usize| i != blade && !gone.contains(&i) && page.paths[i].z.abs_diff(p.z) <= BODY_ORDER && page.paths[i].stroke == p.stroke && page.paths[i].group == p.group;
        let found = [slant, (slant.1, slant.0)].into_iter().find_map(|(root, tip)| {
            let k = usize::from((tip[1] - root[1]).abs() > (tip[0] - root[0]).abs());
            let way = (tip[k] - root[k]).signum();
            // Where the hook is on the axis of the contact, at the height of the tip.
            let mut corner = root;
            corner[k] = tip[k];
            let hook = cells.at(corner).map(|n| lines[n]).filter(|(i, _)| near(*i)).find_map(|(i, (a, b))| {
                let (from, to) = if (a[1 - k] - corner[1 - k]).abs() <= SKEW { (a, b) } else { (b, a) };
                let long = (to[1 - k] - from[1 - k]) * (tip[1 - k] - root[1 - k]).signum();
                let fits = (from[1 - k] - corner[1 - k]).abs() <= SKEW && (a[k] - b[k]).abs() <= SKEW && REST_HOOK.contains(&long) && dist(to, tip) <= HOOK_TIP;
                fits.then_some((i, from))
            })?;
            let leg = cells.at(hook.1).map(|n| lines[n]).filter(|(i, _)| near(*i)).find_map(|(i, (a, b))| {
                let (from, to) = if dist(a, hook.1) < dist(b, hook.1) { (a, b) } else { (b, a) };
                let fits = dist(from, hook.1) <= TOUCH && (to[1 - k] - from[1 - k]).abs() <= SKEW && LEG.contains(&((to[k] - from[k]) * way));
                // Something has to go on from it, and the hook and the leg are all there is of their paths.
                let goes_on = || cells.at(to).map(|n| lines[n]).any(|(j, (c, d))| j != i && [c, d].iter().any(|q| dist(*q, to) <= TOUCH || dist(*q, to) <= REACH && (c[1 - k] - d[1 - k]).abs() <= SKEW && (q[1 - k] - to[1 - k]).abs() <= SKEW));
                (fits && goes_on()).then_some(i)
            })?;
            // A conductor drawn over the contact takes its place.
            let mut gap = root;
            gap[k] = (root[k] + corner[k]) / 2.0;
            if over.at(gap).any(|n| (all[n].0[1 - k] - all[n].1[1 - k]).abs() <= SKEW && from_line(gap, all[n].0, all[n].1) <= TOUCH) {
                return None;
            }
            let parts = if leg == hook.0 { vec![leg] } else { vec![hook.0, leg] };
            (parts.iter().map(|i| page.paths[*i].segments.len()).sum::<usize>() == 2).then_some(parts)
        });
        // A changeover: the contact closed at rest stands beside the axis and its hook leads to the tip, and the other one
        // stands as far on the other side.
        let throws = || [slant, (slant.1, slant.0)].into_iter().find_map(|(root, tip)| {
            let k = usize::from((tip[1] - root[1]).abs() > (tip[0] - root[0]).abs());
            let (way, side) = ((tip[k] - root[k]).signum(), (tip[1 - k] - root[1 - k]).signum());
            let rest = cells.at(tip).map(|n| lines[n].0).filter(|i| near(*i)).find_map(|i| {
                let [l, m] = page.paths[i].segments.iter().filter_map(is_line).collect::<Vec<_>>()[..] else { return None };
                let (leg, hook) = if crate::strokes::axis(l) == Some(k) { (l, m) } else { (m, l) };
                let (inner, outer) = if (leg.0[k] - leg.1[k]) * way < 0.0 { leg } else { (leg.1, leg.0) };
                let (from, to) = if dist(hook.0, inner) <= dist(hook.1, inner) { hook } else { (hook.1, hook.0) };
                let fits = page.paths[i].segments.len() == 2 && (inner[1 - k] - outer[1 - k]).abs() <= SKEW && LEG.contains(&((outer[k] - inner[k]) * way));
                let meets = dist(from, inner) <= TOUCH && (to[k] - from[k]).abs() <= SKEW && (from[1 - k] - tip[1 - k]) * side > 0.0 && (tip[1 - k] - to[1 - k]) * side > 0.0 && dist(from, tip).max(dist(to, tip)) <= HOOK_TIP;
                (fits && meets).then_some((i, inner, outer))
            })?;
            let mut other = rest.2;
            other[1 - k] = 2.0 * root[1 - k] - other[1 - k];
            let open = cells.at(other).map(|n| lines[n]).filter(|(i, _)| *i != rest.0 && near(*i) && page.paths[*i].segments.len() == 1).find_map(|(i, (a, b))| {
                let (outer, inner) = if dist(a, other) <= dist(b, other) { (a, b) } else { (b, a) };
                (dist(outer, other) <= TOUCH && (inner[1 - k] - other[1 - k]).abs() <= SKEW && (inner[k] - rest.1[k]).abs() <= HOOK_TIP).then_some(i)
            })?;
            Some(vec![rest.0, open])
        });
        let found = found.or_else(throws);
        for i in found.into_iter().flatten() {
            let more = std::mem::take(&mut page.paths[i].segments);
            page.paths[blade].segments.extend(more);
            gone.insert(i);
        }
    }
    let mut k = 0;
    page.paths.retain(|_| {
        k += 1;
        !gone.contains(&(k - 1))
    });
}

/// `line` goes straight on from the leg of a contact that is one path with its blade: it is its conductor.
fn goes_on(contact: &Path, line: &Path) -> bool {
    let Some((a, b)) = only_line(line) else { return false };
    let Some(k) = crate::strokes::axis((a, b)) else { return false };
    let lines: Vec<Stretch> = contact.segments.iter().filter_map(is_line).collect();
    lines.iter().any(|l| crate::strokes::axis(*l).is_none())
        && lines.iter().filter(|l| crate::strokes::axis(**l) == Some(k)).any(|(c, d)| [(c, d), (d, c)].iter().any(|(end, far)| [(a, b), (b, a)].iter().any(|(p, q)| dist(**end, *p) <= TOUCH && (q[k] - p[k]) * (end[k] - far[k]) > 0.0)))
}

/// `line` is a conductor ending at the open arrow `head`; they are no symbol together.
fn ends_in_arrow(head: &Path, line: &Path, widths: &BTreeSet<Width>) -> bool {
    let (Some((x, arms)), Some((a, b))) = (arrow(head), only_line(line)) else { return false };
    let long = dist(a, b);
    if !could_be_wire(line, widths) || long < ARROW_LINE || dist(a, x).min(dist(b, x)) > TOUCH {
        return false;
    }
    let d = [(b[0] - a[0]) / long, (b[1] - a[1]) / long];
    let [q1, q2] = arms.map(|o| (o[1] - x[1]) * d[0] - (o[0] - x[0]) * d[1]);
    let [l1, l2] = arms.map(|o| (o[0] - x[0]) * d[0] + (o[1] - x[1]) * d[1]);
    q1 * q2 < 0.0 && l1 * l2 > 0.0 && (q1.abs() - q2.abs()).abs() <= 0.2
}

/// The small circle of a terminal; its middle.
pub fn terminal_circle(p: &Path) -> Option<Point> {
    p.bounds().filter(|r| size(*r) <= TERMINAL).and_then(|_| circle(p)).map(|c| c.0)
}

/// A whole circle, drawn as one or as arcs; its middle and its radius.
fn circle(p: &Path) -> Option<(Point, f64)> {
    let r = p.bounds()?;
    let (w, h) = (r[2] - r[0], r[3] - r[1]);
    if !(w > 0.0 && h > 0.0 && (w - h).abs() <= 0.2 * w.max(h)) {
        return None;
    }
    let round = p.segments.iter().all(|s| matches!(s, Segment::Circle { .. } | Segment::Arc { .. } | Segment::Bezier(_)));
    let whole = p.segments.iter().any(|s| matches!(s, Segment::Circle { .. }));
    // Arcs may run against the way of the path.
    let ends: Vec<Point> = p.segments.iter().filter_map(Segment::ends).flat_map(|(a, b)| [a, b]).collect();
    let back = || ends.iter().enumerate().all(|(i, a)| ends.iter().enumerate().any(|(j, b)| i != j && (i / 2 != j / 2 || p.segments.len() == 1) && dist(*a, *b) <= TOUCH));
    (round && (whole || back())).then_some(([(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0], (w + h) / 4.0))
}

/// An empty circle with a solid line, drawn as one, as arcs or in short lines; its middle and its radius.
pub fn whole_circle(p: &Path) -> Option<(Point, f64)> {
    let ends = || p.segments.first().and_then(Segment::ends).zip(p.segments.last().and_then(Segment::ends));
    round_body(p).filter(|_| circle(p).is_some() || p.segments.len() >= ROUND_LINES && ends().is_some_and(|(a, b)| dist(a.0, b.1) <= TOUCH))
}

/// An empty circle as at the sides of a device; its middle and its radius.
fn side_circle(p: &Path) -> Option<(Point, f64)> {
    if p.fill.is_some() {
        return None;
    }
    circle(p).filter(|c| SIDE_CIRCLE.contains(&c.1))
}

/// Two circles as large as each other, level or upright in line, and a body between them that reaches from one to the
/// other but for a small gap; `held`: the first one belongs to the body and ends it.
fn between_circles(body: Rect, a: Option<(Point, f64)>, b: Option<(Point, f64)>, held: bool) -> bool {
    let (Some((p, r)), Some((q, s))) = (a, b) else { return false };
    if (r - s).abs() > 0.1 * r {
        return false;
    }
    (0..2).any(|k| {
        let apart = (p[k] - q[k]).abs();
        if (p[1 - k] - q[1 - k]).abs() > MIDDLE || !(SIDES_APART * r..=SIDES_FAR).contains(&apart) {
            return false;
        }
        let (first, last) = (p[k].min(q[k]) + r, p[k].max(q[k]) - r);
        if !held {
            let beside = body[1 - k] - SIDES_APART * r <= p[1 - k] && p[1 - k] <= body[3 - k] + SIDES_APART * r;
            return beside && (body[k] - first).abs() <= SIDE_BODY_GAP * r && (body[k + 2] - last).abs() <= SIDE_BODY_GAP * r;
        }
        let (end, gap) = if p[k] < q[k] { (p[k] - r - body[k], last - body[k + 2]) } else { (body[k + 2] - p[k] - r, body[k] - first) };
        end.abs() <= PATHS_TOUCH && (-2.0 * r - MIDDLE..=SIDE_BODY_GAP * r).contains(&gap)
    })
}

/// Leads of a symbol that take part when it is drawn right at the next one, millimetres.
const LEADS: std::ops::RangeInclusive<f64> = 0.5..=15.0;
/// Connections of circuit symbols are farther apart. Closer ones are the edges of things drawn as they look.
const LEADS_APART: f64 = 2.0;

/// Two symbols drawn right at each other: the lead of one ends where that of the other begins, in line with it and without a
/// conductor between them. Both are connected there.
fn lead_to_lead(page: &Page, d: &Drawing) -> Vec<(usize, Pin)> {
    let w = &d.wiring;
    // (symbol, outer end, axis, away from the symbol)
    let mut leads: Vec<(usize, Point, usize, f64)> = Vec::new();
    for (g, group) in d.groups.iter().enumerate().filter(|(_, g)| !g.mark && !g.pins.is_empty()) {
        let solid = group.paths.iter().map(|i| &page.paths[*i]).filter(|p| p.stroke.as_ref().is_some_and(|s| s.dash.is_empty()));
        let lines = each_once(solid.flat_map(all_stretches).collect());
        for (n, l) in lines.iter().enumerate().filter(|(_, l)| LEADS.contains(&dist(l.0, l.1))) {
            let Some(k) = axis(*l) else { continue };
            for (end, far) in [(l.0, l.1), (l.1, l.0)] {
                let away = (end[k] - far[k]).signum();
                let edge = if away > 0.0 { group.frame[k + 2] } else { group.frame[k] };
                let alone = || lines.iter().enumerate().all(|(m, o)| m == n || dist(o.0, end) > TOUCH && dist(o.1, end) > TOUCH);
                // At the edge of the symbol with a conductor squarely at it, it is the side of a box.
                let outer = (end[1 - k] - group.frame[1 - k]).abs().min((end[1 - k] - group.frame[3 - k]).abs()) <= TOUCH;
                let side = |p: &Pin| outer && from_line(p.at, l.0, l.1) <= TOUCH && dist(p.at, far) > TOUCH && p.dir.is_some_and(|d| d.vector()[k] == 0.0);
                let bare = group.pins.iter().all(|p| dist(p.at, end) > REACH && !side(p));
                if (end[k] - edge).abs() <= TOUCH && bare && alone() {
                    leads.push((g, end, k, away));
                }
            }
        }
    }
    let mut met: Vec<(usize, usize, Point, usize)> = Vec::new();
    for a in &leads {
        let others: Vec<_> = leads.iter().filter(|b| b.0 != a.0 && dist(a.1, b.1) <= TOUCH).collect();
        if let [b] = others[..] {
            if a.0 < b.0 && a.2 == b.2 && a.3 != b.3 {
                met.push((a.0, b.0, a.1, a.2));
            }
        }
    }
    if met.iter().enumerate().any(|(n, a)| met[..n].iter().any(|b| dist(a.2, b.2) < LEADS_APART)) {
        return Vec::new();
    }
    met.retain(|(a, b, at, k)| {
        let conductor = w.wires.iter().enumerate().any(|(k, l)| w.nets[w.net_of[k]].real && from_line(*at, l.a, l.b) <= REACH);
        let third = d.groups.iter().enumerate().any(|(g, o)| g != *a && g != *b && o.pins.iter().any(|p| dist(p.at, *at) <= REACH));
        // A line across, as between the cells of a table.
        let across = |(a, b): Stretch| (a[1 - k] - b[1 - k]).abs() > SKEW && from_line(*at, a, b) <= TOUCH && dist(a, *at) > REACH && dist(b, *at) > REACH;
        let solid = |p: &&Path| p.stroke.as_ref().is_some_and(|s| s.dash.is_empty());
        !conductor && !third && !page.paths.iter().filter(solid).flat_map(|p| p.segments.iter().filter_map(is_line)).any(across)
    });
    met.into_iter().flat_map(|(a, b, at, _)| [a, b].map(|g| (g, Pin { at: at.map(r3), wire: None, dir: None }))).collect()
}

/// The other side of a device between two circles where only one of them is connected: a connection of the device that
/// the drawing leaves open.
fn open_sides(page: &Page, d: &Drawing) -> Vec<(usize, Pin)> {
    let w = &d.wiring;
    d.groups.iter().enumerate().filter_map(|(g, group)| {
        let [pin] = &group.pins[..] else { return None };
        if let Some(at) = bars::open_side(page, group).filter(|_| pin.wire.is_some_and(|k| w.nets[w.net_of[k]].real)) {
            return Some((g, Pin { at: at.map(r3), wire: None, dir: None }));
        }
        let circles: Vec<(usize, (Point, f64))> = group.paths.iter().filter_map(|i| Some((*i, side_circle(&page.paths[*i])?))).collect();
        let [a, b] = circles[..] else { return None };
        if group.mark || group.paths.len() < 3 || !d.wiring.nets.get(w.net_of[pin.wire?])?.real {
            return None;
        }
        let at_rim = |(m, r): (Point, f64)| dist(pin.at, m) <= r + REACH;
        let (own, other) = match (at_rim(a.1), at_rim(b.1)) {
            (true, false) => (a.1, b.1),
            (false, true) => (b.1, a.1),
            _ => return None,
        };
        let body = group.paths.iter().filter(|i| **i != a.0 && **i != b.0).filter_map(|i| page.paths[*i].bounds()).reduce(union)?;
        let k = (0..2).find(|k| (own.0[1 - k] - other.0[1 - k]).abs() <= MIDDLE)?;
        // Nothing of the device lies beyond its circles.
        let (from, to) = (own.0[k].min(other.0[k]) - own.1, own.0[k].max(other.0[k]) + own.1);
        if (own.1 - other.1).abs() > 0.1 * own.1 || body[k] < from - PATHS_TOUCH || body[k + 2] > to + PATHS_TOUCH {
            return None;
        }
        let mut at = other.0;
        at[k] += other.1 * (other.0[k] - own.0[k]).signum();
        let taken = w.wires.iter().any(|l| from_line(at, l.a, l.b) <= REACH) || d.groups.iter().enumerate().any(|(n, o)| n != g && o.pins.iter().any(|p| dist(p.at, at) <= SEARCH));
        (!taken).then(|| (g, Pin { at: at.map(r3), wire: None, dir: None }))
    }).collect()
}

/// The end of a conductor meets the graphics: a line of the symbol goes on outwards in the same
/// line, or the conductor ends squarely on an edge. Touching a slant, as the blade of a contact, it
/// is a part of the symbol itself.
fn meets(p: Point, dir: Dir, graphics: &[Stretch]) -> bool {
    let d = dir.vector();
    graphics.iter().any(|&(a, b)| {
        let v = [b[0] - a[0], b[1] - a[1]];
        let long = v[0].hypot(v[1]);
        if long < 1e-9 || from_line(p, a, b) > REACH {
            return false;
        }
        let across = (v[0] * d[1] - v[1] * d[0]).abs() / long;
        let far = if dist(p, a) >= dist(p, b) { a } else { b };
        across >= 0.999 || across <= 0.05 && (p[0] - far[0]) * d[0] + (p[1] - far[1]) * d[1] > REACH
    })
}

/// The conductor is drawn on over a line that leads out of the symbol, and ends on it or where it begins. What else of
/// the symbol lies on the conductor, as the leg on the other side of a contact, tells that it leads through.
fn over_leg(p: Point, dir: Dir, graphics: &[Stretch]) -> bool {
    let d = dir.vector();
    let along = |q: Point| (q[0] - p[0]) * d[0] + (q[1] - p[1]) * d[1];
    let aside = |q: Point| ((q[0] - p[0]) * d[1] - (q[1] - p[1]) * d[0]).abs();
    let ends = graphics.iter().filter(|(a, b)| aside(*a).max(aside(*b)) <= SKEW).filter_map(|&(a, b)| {
        let (near, far) = (along(a).min(along(b)), along(a).max(along(b)));
        (near <= REACH && far > REACH && far <= *LEG.end()).then_some(far)
    });
    let Some(outer) = ends.max_by(f64::total_cmp) else { return false };
    let on = |t: f64| [p[0] + d[0] * t, p[1] + d[1] * t];
    let (from, to) = (on(outer + REACH), on(outer + SYMBOL_SIZE));
    !graphics.iter().any(|(a, b)| between(from, to, *a, *b) <= TOUCH)
}

/// The most that half the line around a motor adds to its circle, millimetres.
const PEN: f64 = 0.25;

/// A conductor from outside ends right at the circle of a motor or another device, beside its middle: neither squarely nor
/// in line with anything. One that only passes the side of the circle does not end there.
fn meets_rim(p: Point, dir: Dir, path: &Path) -> bool {
    let Some(stroke) = path.stroke.as_ref().filter(|s| s.dash.is_empty()) else { return false };
    let Some((c, r)) = circle(path).filter(|c| 2.0 * c.1 > TERMINAL) else { return false };
    let (v, d) = ([p[0] - c[0], p[1] - c[1]], dir.vector());
    // It may end at the outer edge of the line around it.
    let pen = (stroke.width / 2.0).min(PEN);
    (-TOUCH..=TOUCH + pen).contains(&(dist(p, c) - r)) && v[0] * d[0] + v[1] * d[1] >= OUTWARD * r
}

/// A conductor goes on as a slanted line to the circle of a motor, both one path.
fn meets_slant(p: Point, dir: Dir, path: &Path) -> bool {
    let d = dir.vector();
    path.segments.iter().any(|s| matches!(s, Segment::Circle { .. }))
        && path.segments.iter().any(|s| match s {
            Segment::Line(a, b) => [(a, b), (b, a)].iter().any(|(end, far)| dist(**end, p) <= TOUCH && (p[0] - far[0]) * d[0] + (p[1] - far[1]) * d[1] > REACH),
            _ => false,
        })
}

/// The middle and the radius of an open circle or a part of one, drawn as an arc, in curves or in short lines.
fn round_body(p: &Path) -> Option<(Point, f64)> {
    if p.fill.is_some() || !p.stroke.as_ref().is_some_and(|s| s.dash.is_empty()) {
        return None;
    }
    if let [Segment::Arc { c, r, .. }] = &p.segments[..] {
        return Some((*c, *r));
    }
    let whole = circle(p);
    if whole.is_some() {
        return whole;
    }
    let mut on: Vec<Point> = vec![p.segments.first()?.ends()?.0];
    for s in &p.segments {
        match s {
            Segment::Line(_, b) if p.segments.len() >= ROUND_LINES => on.push(*b),
            Segment::Bezier(q) if p.segments.len() >= 2 => on.extend([[0, 1].map(|k| (q[0][k] + 3.0 * q[1][k] + 3.0 * q[2][k] + q[3][k]) / 8.0), q[3]]),
            _ => return None,
        }
    }
    // Around three of its points; the last one of a whole circle is the first again.
    let (a, b, c) = (on[0], on[on.len() / 3], on[2 * on.len() / 3]);
    let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - a[0], c[1] - a[1]]);
    let turn = 2.0 * (u[0] * v[1] - u[1] * v[0]);
    if turn.abs() <= SKEW {
        return None;
    }
    let (uu, vv) = (u[0] * u[0] + u[1] * u[1], v[0] * v[0] + v[1] * v[1]);
    let m = [a[0] + (v[1] * uu - u[1] * vv) / turn, a[1] + (u[0] * vv - v[0] * uu) / turn];
    let r = dist(m, a);
    on.iter().all(|q| (dist(m, *q) - r).abs() <= ROUND_EVEN * r).then_some((m, r))
}

/// A conductor goes on as a slanted line of its own towards the middle of a motor and ends at its circle. Nothing else of
/// the symbol is where they meet: the arms of an arrow and the blade of a contact are no legs.
fn meets_slanted_leg(p: Point, dir: Dir, page: &Page, ids: &[usize]) -> bool {
    let d = dir.vector();
    let leg = |i: usize| {
        let (a, b) = only_line(&page.paths[i]).filter(|l| axis(*l).is_none())?;
        let (near, far) = if dist(a, p) <= dist(b, p) { (a, b) } else { (b, a) };
        (dist(near, p) <= TOUCH && (p[0] - far[0]) * d[0] + (p[1] - far[1]) * d[1] > REACH).then_some((near, far))
    };
    let Some((own, (near, far))) = ids.iter().find_map(|i| Some((*i, leg(*i)?))) else { return false };
    let at = |i: usize, q: Point, reach: f64| all_stretches(&page.paths[i]).iter().any(|s| from_line(q, s.0, s.1) <= reach);
    let mut others = ids.iter().copied().filter(|i| *i != own);
    if others.clone().any(|i| at(i, p, TOUCH)) {
        return false;
    }
    others.any(|i| {
        let Some((m, r)) = round_body(&page.paths[i]).filter(|c| 2.0 * c.1 > TERMINAL) else { return false };
        let (v, to) = ([far[0] - near[0], far[1] - near[1]], [m[0] - far[0], m[1] - far[1]]);
        (dist(far, m) - r).abs() <= PATHS_TOUCH && at(i, far, PATHS_TOUCH) && v[0] * to[0] + v[1] * to[1] >= LEG_STRAIGHT * dist(near, far) * dist(m, far)
    })
}

/// The axis along which a line runs: 0 level, 1 upright.
fn axis((a, b): Stretch) -> Option<usize> {
    (0..2).find(|k| (a[1 - k] - b[1 - k]).abs() <= SKEW)
}

/// A whole open ring larger than a terminal, round or oval; the rectangle around it.
fn oval(p: &Path) -> Option<Rect> {
    let r = p.bounds().filter(|_| p.fill.is_none() && p.stroke.as_ref().is_some_and(|s| s.dash.is_empty()))?;
    let (w, h) = (r[2] - r[0], r[3] - r[1]);
    let round = p.segments.iter().all(|s| matches!(s, Segment::Circle { .. } | Segment::Arc { .. } | Segment::Bezier(_)));
    let closed = || p.segments.len() >= 2 && p.segments.first().and_then(Segment::ends).zip(p.segments.last().and_then(Segment::ends)).is_some_and(|(a, b)| dist(a.0, b.1) <= TOUCH);
    let whole = matches!(p.segments[..], [Segment::Circle { .. }]) || closed();
    (round && whole && w.min(h) > TERMINAL && w.max(h) <= OVAL * w.min(h)).then_some(r)
}

/// Two rings of one size side by side that overlap: the two windings of a transformer.
fn are_windings(a: Rect, b: Rect) -> bool {
    let long = |r: Rect, k: usize| r[k + 2] - r[k];
    let apart = |k: usize| (a[k] + a[k + 2] - b[k] - b[k + 2]).abs() / 2.0;
    (0..2).all(|k| (long(a, k) - long(b, k)).abs() <= WINDINGS_EQUAL * long(a, k)) && (0..2).any(|k| apart(1 - k) <= MIDDLE && WINDINGS.contains(&(apart(k) / long(a, k))))
}

/// The crosses on upright or level legs: the middle of each and the axis of its leg. Two short lines of one length halve
/// each other squarely, and the leg ends there or goes on through it.
fn crosses(lines: &[Stretch]) -> Vec<(Point, usize)> {
    let slanted: Vec<Stretch> = lines.iter().copied().filter(|l| axis(*l).is_none() && CROSS.contains(&dist(l.0, l.1))).collect();
    if slanted.len() > CROSS_LINES {
        return Vec::new();
    }
    let middle = |l: Stretch| [(l.0[0] + l.1[0]) / 2.0, (l.0[1] + l.1[1]) / 2.0];
    let pairs = slanted.iter().enumerate().flat_map(|(n, a)| slanted[n + 1..].iter().map(move |b| (*a, *b)));
    let square = pairs.filter(|(a, b)| {
        let (long, other) = (dist(a.0, a.1), dist(b.0, b.1));
        let turned = (a.1[0] - a.0[0]) * (b.1[0] - b.0[0]) + (a.1[1] - a.0[1]) * (b.1[1] - b.0[1]);
        dist(middle(*a), middle(*b)) <= TOUCH && (long - other).abs() <= 0.2 * long && turned.abs() <= 0.2 * long * other
    });
    let leg = |m: Point| {
        lines.iter().filter(|l| dist(l.0, l.1) >= *CROSS.start()).find_map(|l| {
            let k = axis(*l)?;
            let along = l.0[k].min(l.1[k]) - TOUCH <= m[k] && m[k] <= l.0[k].max(l.1[k]) + TOUCH;
            (along && (l.0[1 - k] - m[1 - k]).abs() <= TOUCH).then_some(k)
        })
    };
    square.filter_map(|(a, _)| leg(middle(a)).map(|k| (middle(a), k))).collect()
}

/// The lines without those of the crosses that mark the poles of a breaker.
pub fn without_crosses(lines: &[Stretch]) -> Vec<Stretch> {
    let marks = crosses(lines);
    let marked = |(a, b): Stretch| axis((a, b)).is_none() && CROSS.contains(&dist(a, b)) && marks.iter().any(|(m, _)| dist([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0], *m) <= TOUCH);
    lines.iter().copied().filter(|l| !marked(*l)).collect()
}

/// The open blade of a contact stands on the line of the leg with the cross at `m`, its free end beside the cross.
fn stands_before((a, b): Stretch, m: Point, k: usize) -> bool {
    BLADE_LONG.contains(&dist(a, b))
        && [(a, b), (b, a)].iter().any(|(foot, tip)| {
            (foot[1 - k] - m[1 - k]).abs() <= TOUCH && (SKEW..=BLADE).contains(&(tip[1 - k] - m[1 - k]).abs()) && (tip[k] - m[k]).abs() <= CROSS_TIP && (foot[k] - tip[k]).abs() >= *BLADE_LONG.start()
        })
}

/// Two bars of one length right across from each other; the axis along which they run.
fn plates(a: Stretch, b: Stretch) -> Option<usize> {
    let k = axis(a).filter(|k| axis(b) == Some(*k))?;
    let ends = |l: Stretch| [l.0[k].min(l.1[k]), l.0[k].max(l.1[k])];
    let (one, other) = (ends(a), ends(b));
    let (long, gap) = (one[1] - one[0], (a.0[1 - k] - b.0[1 - k]).abs());
    ((0..2).all(|n| (one[n] - other[n]).abs() <= TOUCH) && PLATE.contains(&long) && gap >= PLATE_GAP && gap < long).then_some(k)
}

/// The leads of two such bars, each away from the middle of its bar, with nothing at the ends of the bars.
fn leads(a: Stretch, b: Stretch, k: usize, near: &[(usize, Stretch)]) -> Option<[usize; 2]> {
    let lead = |bar: Stretch, other: Stretch| {
        let root = [(bar.0[0] + bar.1[0]) / 2.0, (bar.0[1] + bar.1[1]) / 2.0];
        let away = (bar.0[1 - k] - other.0[1 - k]).signum();
        let from = |r: Point, tip: Point| dist(r, root) <= TOUCH && (tip[1 - k] - root[1 - k]) * away > TOUCH;
        let mut hits = near.iter().filter(|(_, l)| axis(*l) == Some(1 - k) && dist(l.0, l.1) <= *LEG.end() && (from(l.0, l.1) || from(l.1, l.0)));
        let first = hits.next()?.0;
        hits.next().is_none().then_some(first)
    };
    let free = [a.0, a.1, b.0, b.1].iter().all(|p| near.iter().all(|(_, l)| from_line(*p, l.0, l.1) > TOUCH));
    let leads = [lead(a, b)?, lead(b, a)?];
    free.then_some(leads)
}

pub fn meet(a: Rect, b: Rect) -> bool {
    a[0] - TOUCH <= b[2] && b[0] - TOUCH <= a[2] && a[1] - TOUCH <= b[3] && b[1] - TOUCH <= a[3]
}

fn size(r: Rect) -> f64 {
    (r[2] - r[0]).max(r[3] - r[1])
}

fn area(r: Rect) -> f64 {
    (r[2] - r[0]) * (r[3] - r[1])
}

struct Sheet<'a> {
    page: &'a Page,
    paths: Vec<(usize, &'a Path)>,
    frames: Vec<Option<Rect>>,
    widths: &'a BTreeSet<Width>,
}

impl Sheet<'_> {
    fn frame(&self, ids: &[usize]) -> Rect {
        ids.iter().filter_map(|i| self.frames[*i]).reduce(union).unwrap_or_default()
    }

    fn graphics(&self, ids: &[usize]) -> Vec<Stretch> {
        ids.iter().flat_map(|i| all_stretches(&self.page.paths[*i])).collect()
    }

    fn z(&self, id: usize) -> usize {
        self.page.paths[id].z
    }

    /// A conductor by its layer.
    fn sure(&self, id: usize) -> bool {
        self.page.paths[id].role == Role::Conductor
    }

    /// Small enough to be a device and not the frame of a sheet or a place.
    fn box_sized(&self, r: Rect) -> bool {
        area(r) < BOX_AREA * self.page.width * self.page.height
    }

    fn wires(&self, without: &HashSet<usize>) -> Wiring {
        wires::with_joints(&self.paths, &self.page.texts, self.widths, without, &self.page.joints)
    }

    /// A row of filled dashes is taken neither for a conductor nor for a device: what crosses it goes on, and nothing is
    /// connected with it.
    /// The linkage of contacts, which leads across their blades, holds these together.
    fn is_housing(&self, p: &Path) -> bool {
        is_filled_row(p) && !self.page.paths.iter().any(|q| is_moved_by(q, p, FILLED_GAP))
    }

    /// The dashed outline of a device whose terminals or plugs are drawn on its sides. What leads from one of them to another
    /// within it is a conductor, and the outline itself has no connections.
    fn is_housed(&self, p: &Path) -> bool {
        !self.terminals_on(p).is_empty()
    }

    /// The terminals or plugs on the sides of a dashed outline, if there are two at least.
    fn terminals_on(&self, p: &Path) -> Vec<Rect> {
        let Some(r) = wires::rectangle(p).filter(|_| p.fill.is_none() && p.stroke.as_ref().is_some_and(|s| !s.dash.is_empty())) else { return Vec::new() };
        let round = |p: &Path| p.fill.is_none() && !p.segments.is_empty() && p.segments.iter().all(|s| !matches!(s, Segment::Line(..)));
        let on_side = |f: Rect| (0..2).any(|k| [r[k], r[k + 2]].iter().any(|v| f[k] + TOUCH < *v && *v < f[k + 2] - TOUCH) && r[1 - k] < f[1 - k] && f[3 - k] < r[3 - k]);
        let (mut at, mut frames): (Vec<Point>, Vec<Rect>) = (Vec::new(), Vec::new());
        for (i, _) in self.paths.iter().filter(|q| round(q.1)) {
            // A smaller ring is the edge of a dot.
            let Some(f) = self.frames[*i].filter(|f| (2.0 * SIDE_CIRCLE.start()..=CUP).contains(&size(*f)) && on_side(*f)) else { continue };
            let c = [(f[0] + f[2]) / 2.0, (f[1] + f[3]) / 2.0];
            if at.iter().all(|o| dist(*o, c) > CUP) {
                at.push(c);
            }
            frames.push(f);
        }
        if at.len() > 1 { frames } else { Vec::new() }
    }

    /// Paths that follow each other and touch, in the drawing order.
    fn bundles(&self) -> Vec<Vec<usize>> {
        let mut ids: Vec<usize> = (0..self.page.paths.len()).filter(|i| self.frames[*i].is_some() && self.page.paths[*i].role != Role::Apart).collect();
        ids.sort_by_key(|i| self.z(*i));
        let path = |k: usize| &self.page.paths[ids[k]];
        let frame = |k: usize| self.frames[ids[k]].unwrap_or_default();
        let alone: Vec<bool> = (0..ids.len()).map(|k| is_run(path(k), self.widths) || wires::is_dot(path(k)) || self.is_housing(path(k)) || self.is_housed(path(k))).collect();
        let rows: Vec<bool> = (0..ids.len()).map(|k| !alone[k] && is_filled_row(path(k))).collect();
        // A blade goes through a dash of its linkage anywhere, not only at the ends of the dash.
        let moved = |i: usize, j: usize| rows[j] && is_moved_by(path(i), path(j), TOUCH);
        let plain: Vec<bool> = (0..ids.len()).map(|k| could_be_wire(path(k), self.widths)).collect();
        let graphics: Vec<Vec<Stretch>> = (0..ids.len()).map(|k| each_once(all_stretches(path(k)))).collect();
        let frames: Vec<Rect> = (0..ids.len()).map(frame).collect();
        let mut hull = frames.clone();
        let mut same = Union::new(ids.len());
        for i in (0..ids.len()).filter(|i| !alone[*i]) {
            for j in i + 1..ids.len() {
                let apart = self.z(ids[j]) - self.z(ids[i]);
                if apart > ORDER {
                    break;
                }
                // What is farther apart than any gap within a symbol; most are.
                let (a, b) = (frames[i], frames[j]);
                if alone[j] || (0..2).any(|k| a[k] - NEIGHBOUR_GAP > b[k + 2] || b[k] - NEIGHBOUR_GAP > a[k + 2]) {
                    continue;
                }
                let (ri, rj) = (same.find(i), same.find(j));
                if ri == rj {
                    continue;
                }
                let both = union(hull[ri], hull[rj]);
                if size(both) > SYMBOL_SIZE {
                    continue;
                }
                // Lines of symbols touch exactly, conductors often end just before them.
                let mut slack = if plain[i] || plain[j] { TOUCH } else { PATHS_TOUCH };
                if apart <= NEIGHBOUR_ORDER && size(a) <= NEIGHBOUR_SIZE && size(b) <= NEIGHBOUR_SIZE {
                    slack = NEIGHBOUR_GAP;
                }
                if a[0] - slack > b[2] || b[0] - slack > a[2] || a[1] - slack > b[3] || b[1] - slack > a[3] {
                    continue;
                }
                if goes_on(path(i), path(j)) || goes_on(path(j), path(i)) || ends_in_arrow(path(i), path(j), self.widths) || ends_in_arrow(path(j), path(i), self.widths) || !(touching(&graphics[i], &graphics[j], slack) || moved(i, j) || moved(j, i)) {
                    continue;
                }
                same.join(ri, rj);
                hull[ri.min(rj)] = both;
            }
        }
        let mut out: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (k, id) in ids.iter().enumerate() {
            out.entry(same.find(k)).or_default().push(*id);
        }
        let marks: BTreeMap<usize, (Point, f64)> = self.page.paths.iter().enumerate().filter_map(|(i, p)| Some((i, terminals::mark(p)?))).collect();
        let groups = self.with_lines_through(out.into_values().flat_map(|g| self.without_conductors(g)).flat_map(|g| self.beyond_terminal(g)).flat_map(|g| self.without_jumpers(g, &marks)).flat_map(|g| self.along_a_conductor(g, &marks)).collect());
        let groups = self.interleaved(self.with_side_circles(self.with_sockets(self.with_plates(self.with_fixed_sides(self.with_bars(groups))))));
        // A body whose circle was with its conductor first is whole only now, and finds its other circle.
        self.with_windings(self.with_crosses(self.with_side_circles(groups)))
    }

    /// Parts of one symbol: they touch and were drawn by turns.
    fn interleaved(&self, mut groups: Vec<Vec<usize>>) -> Vec<Vec<usize>> {
        let span = |g: &[usize]| (g.iter().map(|i| self.z(*i)).min().unwrap_or(0), g.iter().map(|i| self.z(*i)).max().unwrap_or(0));
        // By their first path, so that only those that begin before the end of one are looked at.
        groups.sort_by_key(|g| span(g).0);
        let mut parts: Vec<_> = groups.iter().enumerate().filter(|g| g.1.len() > 1).map(|(k, g)| (k, span(g), self.frame(g), each_once(self.graphics(g)))).collect();
        let mut a = 0;
        while a < parts.len() {
            let (own, from, end) = (parts[a].0, parts[a].2, parts[a].1 .1);
            let more = (a + 1..parts.len()).take_while(|b| parts[*b].1 .0 < end).find(|b| {
                let (_, _, r, graphics) = &parts[*b];
                meet(from, *r) && size(union(from, *r)) <= SYMBOL_SIZE && touching(&parts[a].3, graphics, SKEW)
            });
            let Some(b) = more else {
                a += 1;
                continue;
            };
            let (other, (_, last), r, graphics) = parts.remove(b);
            let taken = std::mem::take(&mut groups[other]);
            groups[own].extend(taken);
            parts[a].1 .1 = end.max(last);
            parts[a].2 = union(from, r);
            parts[a].3.extend(graphics);
        }
        groups.retain(|g| !g.is_empty());
        groups
    }

    /// The groups by the place of their paths in the drawing order.
    fn by_order(&self, groups: &[Vec<usize>]) -> BTreeMap<usize, Vec<(usize, usize)>> {
        let mut out: BTreeMap<usize, Vec<(usize, usize)>> = BTreeMap::new();
        for (g, i) in groups.iter().enumerate().flat_map(|(g, ids)| ids.iter().map(move |i| (g, *i))) {
            out.entry(self.z(i)).or_default().push((g, i));
        }
        out
    }

    /// The bar a contact rests on: a short upright line drawn next to its blade, which passes through it.
    fn with_bars(&self, mut groups: Vec<Vec<usize>>) -> Vec<Vec<usize>> {
        let line = |i: usize| only_line(&self.page.paths[i]);
        let slanted = |(a, b): Stretch| (a[0] - b[0]).abs() > SKEW && (a[1] - b[1]).abs() > SKEW;
        // Blades stay in their group.
        let order = self.by_order(&groups);
        for g in 0..groups.len() {
            let [bar] = groups[g][..] else { continue };
            let Some((a, b)) = line(bar).filter(|l| !slanted(*l) && dist(l.0, l.1) <= BLADE) else { continue };
            let near = order.range(self.z(bar).saturating_sub(BOX_ORDER)..=self.z(bar) + BOX_ORDER).flat_map(|o| o.1);
            let through = |i: usize| line(i).is_some_and(|(c, d)| slanted((c, d)) && dist(c, d) <= BLADE_BARRED && between(a, b, c, d) <= SKEW && [a, b].iter().all(|p| from_line(*p, c, d) > TOUCH) && [c, d].iter().all(|p| from_line(*p, a, b) > TOUCH));
            if let Some(t) = near.filter(|(t, i)| *t != g && through(*i)).map(|(t, _)| *t).min() {
                groups[g].clear();
                groups[t].push(bar);
            }
        }
        groups.retain(|g| !g.is_empty());
        groups
    }

    /// The fixed side of a switch, as of one with a fuse in its blade: a leg that ends in the middle of a short bar. The open
    /// blade does not touch it: it stands on its own leg, on the same line, and its tip is beside the bar.
    fn with_fixed_sides(&self, mut groups: Vec<Vec<usize>>) -> Vec<Vec<usize>> {
        let line = |i: usize| only_line(&self.page.paths[i]).filter(|_| self.page.paths[i].fill.is_none());
        let order = self.by_order(&groups);
        for g in 0..groups.len() {
            let [one, other] = groups[g][..] else { continue };
            // The axis of the leg, where it meets the bar, half the bar, and which way the blade is from there.
            let fixed = [(one, other), (other, one)].into_iter().find_map(|(bar, leg)| {
                let ((a, b), (c, d)) = (line(bar)?, line(leg)?);
                let k = axis((c, d)).filter(|k| axis((a, b)) == Some(1 - k))?;
                let middle = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
                let far = if dist(c, middle) <= SKEW { d } else if dist(d, middle) <= SKEW { c } else { return None };
                (FIXED_BAR.contains(&dist(a, b)) && FIXED_LEG.contains(&dist(c, d))).then_some((k, middle, dist(a, b) / 2.0, (middle[k] - far[k]).signum()))
            });
            let Some((k, middle, half, way)) = fixed else { continue };
            let stands = |t: usize, (a, b): Stretch| {
                axis((a, b)).is_none()
                    && BLADE_LONG.contains(&dist(a, b))
                    && [(a, b), (b, a)].iter().any(|(root, tip)| {
                        let beside = (root[1 - k] - middle[1 - k]).abs() <= TOUCH && (root[k] - middle[k]) * way >= FIXED_ON && (tip[k] - middle[k]).abs() <= BLADE_TIP && (half + TOUCH..=BLADE).contains(&(tip[1 - k] - middle[1 - k]).abs());
                        let on_leg = |(c, d): Stretch| axis((c, d)) == Some(k) && [(c, d), (d, c)].iter().any(|(from, to)| dist(*from, *root) <= TOUCH && (to[k] - root[k]) * way > TOUCH);
                        beside && groups[t].iter().filter_map(|i| line(*i)).any(on_leg)
                    })
            };
            let (first, last) = (self.z(one).min(self.z(other)), self.z(one).max(self.z(other)));
            let near = order.range(first.saturating_sub(BODY_ORDER)..=last + BODY_ORDER).flat_map(|o| o.1).filter(|(t, _)| *t != g && !groups[*t].is_empty());
            let blades: BTreeSet<usize> = near.filter(|(t, i)| line(*i).is_some_and(|l| stands(*t, l))).map(|o| o.0).collect();
            let Some(&t) = blades.first().filter(|_| blades.len() == 1) else { continue };
            // Larger than that it may not count as a symbol any more.
            if size(union(self.frame(&groups[g]), self.frame(&groups[t]))) <= PLAIN_SIZE {
                let taken = std::mem::take(&mut groups[g]);
                groups[t].extend(taken);
            }
        }
        groups.retain(|g| !g.is_empty());
        groups
    }

    /// Two bars with a gap between them and their leads are one symbol, although no line of it goes over the gap.
    fn with_plates(&self, mut groups: Vec<Vec<usize>>) -> Vec<Vec<usize>> {
        let order = self.by_order(&groups);
        let mut of: HashMap<usize, usize> = order.values().flatten().map(|(g, i)| (*i, *g)).collect();
        let ids: Vec<usize> = order.values().flatten().map(|o| o.1).collect();
        let path = |i: usize| &self.page.paths[i];
        let line = |i: usize| only_line(path(i)).filter(|_| path(i).stroke.as_ref().is_some_and(|s| s.dash.is_empty()));
        for (n, &a) in ids.iter().enumerate() {
            let Some(bar) = line(a).filter(|l| PLATE.contains(&dist(l.0, l.1))) else { continue };
            for &b in ids[n + 1..].iter().take_while(|b| self.z(**b) <= self.z(a) + BOX_ORDER) {
                let Some((other, k)) = line(b).filter(|_| path(a).stroke == path(b).stroke).and_then(|l| Some((l, plates(bar, l)?))) else { continue };
                let around = order.range(self.z(a).saturating_sub(BOX_ORDER)..=self.z(b) + BOX_ORDER).flat_map(|o| o.1).map(|o| o.1).filter(|i| *i != a && *i != b);
                let near: Vec<(usize, Stretch)> = around.flat_map(|i| all_stretches(path(i)).into_iter().map(move |s| (i, s))).collect();
                let Some([c, d]) = leads(bar, other, k, &near).filter(|l| l.iter().all(|i| line(*i).is_some())) else { continue };
                let parts: BTreeSet<usize> = [a, b, c, d].iter().map(|i| of[i]).collect();
                let whole: Vec<usize> = parts.iter().flat_map(|g| groups[*g].iter().copied()).collect();
                if parts.len() < 2 || size(self.frame(&whole)) > PLAIN_SIZE {
                    continue;
                }
                for g in &parts {
                    groups[*g].clear();
                }
                let own = of[&a];
                of.extend(whole.iter().map(|i| (*i, own)));
                groups[own] = whole;
            }
        }
        groups.retain(|g| !g.is_empty());
        groups
    }

    /// The contact of a plug and its socket are drawn one after the other, but they do not touch.
    fn with_sockets(&self, mut groups: Vec<Vec<usize>>) -> Vec<Vec<usize>> {
        let order = self.by_order(&groups);
        for g in 0..groups.len() {
            let Some(at) = groups[g].iter().find(|i| terminals::is_socket(&self.page.paths[**i])).map(|i| self.z(*i)) else { continue };
            let near: BTreeSet<usize> = order.range(at.saturating_sub(BOX_ORDER)..=at + BOX_ORDER).flat_map(|o| o.1).map(|o| o.0).filter(|n| *n != g).collect();
            let plugs: Vec<usize> = near.into_iter().filter(|n| !groups[*n].is_empty() && terminals::is_mated(self.page, &[&groups[g][..], &groups[*n][..]].concat())).collect();
            // A contact that is whole already only finds loose lines.
            if let ([n], false) = (&plugs[..], terminals::is_mated(self.page, &groups[g])) {
                let plug = std::mem::take(&mut groups[*n]);
                groups[g].extend(plug);
            }
        }
        groups.retain(|g| !g.is_empty());
        groups
    }

    /// The two overlapping rings of a transformer, each with legs of its own: no line of one ends at the other, so they are
    /// two symbols so far.
    fn with_windings(&self, mut groups: Vec<Vec<usize>>) -> Vec<Vec<usize>> {
        let ring = |ids: &[usize]| {
            let mut rings = ids.iter().filter_map(|i| Some((self.z(*i), oval(&self.page.paths[*i])?)));
            let first = rings.next()?;
            let leg = ids.iter().any(|i| only_line(&self.page.paths[*i]).is_some_and(|l| axis(l).is_some()));
            (leg && rings.next().is_none()).then_some(first)
        };
        let mut rings: Vec<(usize, Rect, usize)> = groups.iter().enumerate().filter_map(|(g, ids)| ring(ids).map(|(z, r)| (z, r, g))).collect();
        rings.sort_by_key(|r| r.0);
        let near = |n: usize| {
            let (z, r, _) = rings[n];
            let (first, last) = (n.saturating_sub(WINDINGS_ORDER), (n + WINDINGS_ORDER).min(rings.len() - 1));
            (first..=last).filter(|m| *m != n && rings[*m].0.abs_diff(z) <= WINDINGS_ORDER && are_windings(r, rings[*m].1)).collect::<Vec<usize>>()
        };
        for n in 0..rings.len() {
            let [m] = near(n)[..] else { continue };
            let (g, other) = (rings[n].2, rings[m].2);
            if m < n || near(m)[..] != [n] || size(union(self.frame(&groups[g]), self.frame(&groups[other]))) > SYMBOL_SIZE {
                continue;
            }
            let taken = std::mem::take(&mut groups[other]);
            groups[g].extend(taken);
        }
        groups.retain(|g| !g.is_empty());
        groups
    }

    /// The fixed contact of a breaker is a leg with a cross, and nothing of it touches the open blade: both are one device
    /// where the blade stands on the line of this leg with its free end beside the cross, and only one does.
    fn with_crosses(&self, mut groups: Vec<Vec<usize>>) -> Vec<Vec<usize>> {
        let lines = |i: usize| {
            let p = &self.page.paths[i];
            p.segments.iter().filter(|_| p.fill.is_none()).filter_map(is_line).collect::<Vec<Stretch>>()
        };
        let mut blades: BTreeMap<usize, Vec<(usize, Stretch)>> = BTreeMap::new();
        let mut marked = Vec::new();
        for (g, ids) in groups.iter().enumerate().filter(|(_, ids)| size(self.frame(ids)) <= SYMBOL_SIZE) {
            let mut all = Vec::new();
            for &i in ids {
                let own = lines(i);
                blades.entry(self.z(i)).or_default().extend(own.iter().filter(|l| axis(**l).is_none() && BLADE_LONG.contains(&dist(l.0, l.1))).map(|l| (g, *l)));
                all.extend(own);
            }
            let first = ids.iter().map(|i| self.z(*i)).min().unwrap_or(0);
            let last = ids.iter().map(|i| self.z(*i)).max().unwrap_or(0);
            marked.extend(crosses(&all).into_iter().map(|(m, k)| (g, m, k, first.saturating_sub(CROSS_ORDER)..=last + CROSS_ORDER)));
        }
        // Where each group went.
        let mut now: Vec<usize> = (0..groups.len()).collect();
        for (g, m, k, near) in marked {
            let hits: BTreeSet<usize> = blades.range(near).flat_map(|b| b.1).filter(|(_, l)| stands_before(*l, m, k)).map(|b| b.0).collect();
            let Some(&other) = hits.first().filter(|_| hits.len() == 1) else { continue };
            let (from, to) = (now[g], now[other]);
            if from == to || size(union(self.frame(&groups[from]), self.frame(&groups[to]))) > SYMBOL_SIZE {
                continue;
            }
            let taken = std::mem::take(&mut groups[from]);
            groups[to].extend(taken);
            now.iter_mut().filter(|n| **n == from).for_each(|n| *n = to);
        }
        groups.retain(|g| !g.is_empty());
        groups
    }

    /// The circles at both sides of a device are drawn one after the other, but often its body touches only one of them or
    /// none: the slanted box of a fuse, the blade of a switch, the arc of a breaker. Left alone the other one would be a
    /// terminal beside a device with one connection.
    fn with_side_circles(&self, mut groups: Vec<Vec<usize>>) -> Vec<Vec<usize>> {
        let round = |i: usize| side_circle(&self.page.paths[i]);
        let order = self.by_order(&groups);
        for g in 0..groups.len() {
            let own: Vec<usize> = groups[g].iter().copied().filter(|i| round(*i).is_some()).collect();
            if own.len() > 1 || own.len() == groups[g].len() {
                continue;
            }
            // Beside a body that touches none, only the arc of a breaker is clear.
            let curved = |i: &usize| self.page.paths[*i].segments.iter().any(|s| matches!(s, Segment::Arc { .. } | Segment::Bezier(_)));
            if own.is_empty() && !(groups[g].len() <= 2 && groups[g].iter().any(curved)) {
                continue;
            }
            let frame = self.frame(&groups[g]);
            let next_to = |id: usize| order.range(self.z(id).saturating_sub(SIDE_ORDER)..=self.z(id) + SIDE_ORDER).flat_map(|o| o.1);
            let near = |id: usize| -> BTreeSet<usize> { next_to(id).filter(|(n, i)| *n != g && groups[*n][..] == [*i] && round(*i).is_some()).map(|o| o.1).collect() };
            let pairs: Vec<Vec<usize>> = match own[..] {
                [one] => near(one).into_iter().filter(|o| between_circles(frame, round(one), round(*o), true)).map(|o| vec![o]).collect(),
                _ => {
                    let all: Vec<usize> = groups[g].iter().flat_map(|i| near(*i)).collect::<BTreeSet<_>>().into_iter().collect();
                    let two = all.iter().enumerate().flat_map(|(k, a)| all[k + 1..].iter().map(move |b| [*a, *b]));
                    two.filter(|[a, b]| self.z(*a).abs_diff(self.z(*b)) <= SIDE_ORDER && between_circles(frame, round(*a), round(*b), false)).map(|p| p.to_vec()).collect()
                }
            };
            let [circles] = &pairs[..] else { continue };
            for id in circles {
                if let Some(n) = groups.iter().position(|o| o[..] == [*id]) {
                    groups[n].clear();
                    groups[g].push(*id);
                }
            }
        }
        groups.retain(|g| !g.is_empty());
        groups
    }

    /// A line as wide as a conductor ends here, across the lines along this axis.
    fn ends_across(&self, at: Point, k: usize) -> bool {
        let ends = |(a, b): Stretch| axis((a, b)) == Some(1 - k) && dist(a, at).min(dist(b, at)) <= TOUCH;
        self.paths.iter().filter(|(i, p)| self.frames[*i].is_some_and(|r| holds(r, at, TOUCH)) && could_be_wire(p, self.widths)).flat_map(|(_, p)| &p.segments).filter_map(is_line).any(ends)
    }

    /// The line through the body of a fuse touches it with no end: drawn with the body and hardly longer, it is a part
    /// of the symbol.
    fn with_lines_through(&self, mut groups: Vec<Vec<usize>>) -> Vec<Vec<usize>> {
        let mut frames: Vec<Rect> = groups.iter().map(|g| self.frame(g)).collect();
        let through = |(a, b): Stretch, g: &[usize], r: Rect| {
            let k = usize::from((a[0] - b[0]).abs() <= SKEW);
            let (from, to) = (a[k].min(b[k]), a[k].max(b[k]));
            let ahead = [r[k] - from, to - r[k + 2]];
            let lengthwise = r[k + 2] - r[k] > r[3 - k] - r[1 - k] && (r[1 - k] + r[3 - k] - a[1 - k] - b[1 - k]).abs() <= 2.0 * SKEW;
            // An area without an outline is the ground of a number on a conductor.
            let outlined = g.iter().any(|i| self.page.paths[*i].stroke.is_some());
            // The dot where another conductor ends on this one is no body.
            let joint = || g.iter().all(|i| wires::is_dot(&self.page.paths[*i])) && self.ends_across([(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0], k);
            if size(r) > if lengthwise && outlined { BODY } else { NEIGHBOUR_SIZE } || joint() || !ahead.iter().all(|d| (0.0..=*LEG.end()).contains(d)) {
                return false;
            }
            let graphics = self.graphics(g);
            let crossed = |at: f64| graphics.iter().any(|s| (s.0[k] - at).abs() <= SKEW && (s.1[k] - at).abs() <= SKEW && between(a, b, s.0, s.1) == 0.0);
            crossed(r[k]) && crossed(r[k + 2])
        };
        // A long body with a leg at both ends is clear enough to be drawn a little earlier or later.
        let long = |(a, b): Stretch, r: Rect| {
            let k = usize::from((a[0] - b[0]).abs() <= SKEW);
            r[k + 2] - r[k] >= BODY_RATIO * (r[3 - k] - r[1 - k]) && [r[k] - a[k].min(b[k]), a[k].max(b[k]) - r[k + 2]].iter().all(|d| LEG.contains(d))
        };
        let mut order = self.by_order(&groups);
        for n in 0..groups.len() {
            let [id] = groups[n][..] else { continue };
            let path = &self.page.paths[id];
            let Some(line) = only_line(path).filter(|_| could_be_wire(path, self.widths)) else { continue };
            let within = |far: usize| -> BTreeSet<usize> { order.range(self.z(id).saturating_sub(far)..=self.z(id) + far).flat_map(|o| o.1).map(|o| o.0).filter(|g| *g != n).collect() };
            let found = within(BOX_ORDER).into_iter().find(|g| through(line, &groups[*g], frames[*g]));
            let found = found.or_else(|| within(BODY_ORDER).into_iter().find(|g| long(line, frames[*g]) && through(line, &groups[*g], frames[*g])));
            if let Some(g) = found {
                order.entry(self.z(id)).or_default().iter_mut().filter(|o| o.1 == id).for_each(|o| o.0 = g);
                groups[g].push(id);
                frames[g] = self.frame(&groups[g]);
                groups[n].clear();
            }
        }
        groups.retain(|g| !g.is_empty());
        groups
    }

    /// Printers that write each line alone draw conductors right after the symbol they lead to. A line longer than a
    /// leg that nothing but its ends holds, and without which the bundle falls apart there, is a conductor.
    fn without_conductors(&self, ids: Vec<usize>) -> Vec<Vec<usize>> {
        let path = |i: usize| &self.page.paths[i];
        let long: Vec<(usize, Stretch)> = ids.iter().filter(|i| could_be_wire(path(**i), self.widths)).filter_map(|i| Some((*i, one_line(path(*i))?))).filter(|(_, l)| dist(l.0, l.1) > *LEG.end()).collect();
        if long.is_empty() || ids.len() < 2 {
            return vec![ids];
        }
        let graphics: Vec<Vec<Stretch>> = ids.iter().map(|i| each_once(all_stretches(path(*i)))).collect();
        let pairs: Vec<(usize, usize)> = (0..ids.len()).flat_map(|i| (i + 1..ids.len()).map(move |j| (i, j))).filter(|(i, j)| touching(&graphics[*i], &graphics[*j], PATHS_TOUCH)).collect();
        let mut beside: Vec<Vec<usize>> = vec![Vec::new(); ids.len()];
        for &(i, j) in &pairs {
            beside[i].push(j);
            beside[j].push(i);
        }
        let mut free = BTreeSet::new();
        for (id, (a, b)) in long {
            let others: Vec<usize> = (0..ids.len()).filter(|k| ids[*k] != id).collect();
            let near = |k: usize, p: Point| graphics[k].iter().any(|s| from_line(p, s.0, s.1) <= PATHS_TOUCH);
            // Something of the bundle on the line itself, away from its ends.
            let held = others.iter().any(|k| graphics[*k].iter().any(|s| between(a, b, s.0, s.1) <= TOUCH) && !near(*k, a) && !near(*k, b));
            if held {
                continue;
            }
            let at = |p: Point| others.iter().copied().filter(|k| near(*k, p)).collect::<Vec<_>>();
            // From what is at one end to what is at the other, without the line itself.
            let (mut open, at_b): (Vec<usize>, HashSet<usize>) = (at(a), at(b).into_iter().collect());
            let mut seen: HashSet<usize> = open.iter().copied().collect();
            let mut joined = false;
            while let Some(k) = open.pop() {
                joined = at_b.contains(&k);
                if joined {
                    break;
                }
                open.extend(beside[k].iter().copied().filter(|n| ids[*n] != id && seen.insert(*n)));
            }
            if !joined {
                free.insert(id);
            }
        }
        if free.is_empty() {
            return vec![ids];
        }
        let rest: Vec<usize> = (0..ids.len()).filter(|k| !free.contains(&ids[*k])).collect();
        let mut same = Union::new(ids.len());
        for (i, j) in pairs.into_iter().filter(|(i, j)| !free.contains(&ids[*i]) && !free.contains(&ids[*j])) {
            same.join(i, j);
        }
        let mut out: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for k in rest {
            out.entry(same.find(k)).or_default().push(ids[k]);
        }
        out.into_values().chain(free.into_iter().map(|i| vec![i])).collect()
    }

    /// The lines of a terminal begin at its circle; what goes on from them is a conductor, however short.
    fn beyond_terminal(&self, ids: Vec<usize>) -> Vec<Vec<usize>> {
        let circles: Vec<usize> = ids.iter().copied().filter(|i| self.page.paths[*i].fill.is_none() && terminal_circle(&self.page.paths[*i]).is_some()).collect();
        let [circle] = circles[..] else { return vec![ids] };
        if ids.iter().any(|i| *i != circle && !(could_be_wire(&self.page.paths[*i], self.widths) && only_line(&self.page.paths[*i]).is_some())) {
            return vec![ids];
        }
        if terminal_circle(&self.page.paths[circle]).is_some_and(|c| self.goes_around(&ids, c)) {
            return vec![ids];
        }
        let edge = all_stretches(&self.page.paths[circle]);
        let (own, rest): (Vec<usize>, Vec<usize>) = ids.into_iter().partition(|i| *i == circle || touching(&edge, &all_stretches(&self.page.paths[*i]), PATHS_TOUCH));
        [own].into_iter().chain(rest.into_iter().map(|i| vec![i])).collect()
    }

    /// The line from one terminal to another one that is not in the bundle is a conductor, however short: a jumper between
    /// two terminals that are far apart in the drawing order.
    fn without_jumpers(&self, ids: Vec<usize>, marks: &BTreeMap<usize, (Point, f64)>) -> Vec<Vec<usize>> {
        let own: Vec<(Point, f64)> = ids.iter().filter_map(|i| marks.get(i)).copied().collect();
        // A row of several joined ones keeps what it is drawn with.
        if own.len() != 1 {
            return vec![ids];
        }
        let jumper = |i: &usize| could_be_wire(&self.page.paths[*i], self.widths) && only_line(&self.page.paths[*i]).is_some_and(|l| own.iter().any(|m| marks.iter().any(|(k, o)| terminals::joins_marks(l, *m, *o) && !ids.contains(k))));
        let (free, rest): (Vec<usize>, Vec<usize>) = ids.iter().partition(|i| jumper(i));
        [rest].into_iter().chain(free.into_iter().map(|i| vec![i])).collect()
    }

    /// Rings one after the other on one conductor that goes on beyond the last one at both ends are terminals of their own. A
    /// row of one strip stands across its conductors.
    fn along_a_conductor(&self, ids: Vec<usize>, marks: &BTreeMap<usize, (Point, f64)>) -> Vec<Vec<usize>> {
        let own: Vec<(usize, Point, f64)> = ids.iter().filter_map(|i| marks.get(i).map(|m| (*i, m.0, m.1))).collect();
        let axis = |(a, b): Stretch| (0..2).find(|k| (a[1 - k] - b[1 - k]).abs() <= SKEW);
        let line = |i: usize| only_line(&self.page.paths[i]);
        let [first, .., last] = own[..] else { return vec![ids] };
        let Some(k) = axis((first.1, last.1)).filter(|k| own.iter().all(|m| (m.1[1 - k] - first.1[1 - k]).abs() <= SKEW && terminal_circle(&self.page.paths[m.0]).is_some())) else { return vec![ids] };
        let pen = |p: &Path| p.stroke.as_ref().map_or(0.0, |s| s.width / 2.0);
        let drawn: Vec<(Stretch, f64)> = self.paths.iter().filter(|p| could_be_wire(p.1, self.widths)).filter_map(|p| Some((only_line(p.1)?, pen(p.1)))).collect();
        // One of the dashes of a line across the conductor, as the edge of a box that the terminals stand at.
        let dash = |l: Stretch| axis(l) == Some(1 - k) && drawn.iter().any(|(o, _)| {
            let gap = (o.0[1 - k].min(o.1[1 - k]) - l.0[1 - k].max(l.1[1 - k])).max(l.0[1 - k].min(l.1[1 - k]) - o.0[1 - k].max(o.1[1 - k]));
            axis(*o) == Some(1 - k) && (o.0[k] - l.0[k]).abs() <= SKEW && (dist(o.0, o.1) - dist(l.0, l.1)).abs() <= SKEW && gap > SKEW && gap <= dist(l.0, l.1)
        });
        let (lines, signs): (Vec<usize>, Vec<usize>) = ids.iter().copied().filter(|i| !marks.contains_key(i)).partition(|i| line(*i).is_some_and(|l| axis(l) == Some(k) || dash(l)));
        // The slash of a ring goes through its middle.
        let ring_of = |i: usize| line(i).filter(|l| axis(*l).is_none()).and_then(|(a, b)| own.iter().position(|m| dist([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0], m.1) <= SKEW));
        // More than two rings without one may be the connections at the edge of a device, which is drawn from ring to ring.
        let slashed: BTreeSet<usize> = signs.iter().filter_map(|i| ring_of(*i)).collect();
        if signs.iter().any(|i| ring_of(*i).is_none()) || slashed.len() < own.len() && own.len() > 2 || lines.iter().any(|i| !could_be_wire(&self.page.paths[*i], self.widths)) {
            return vec![ids];
        }
        // A line may end where its stroke and that of the ring touch.
        let touch = |m: &(usize, Point, f64), half: f64| SKEW + half + pen(&self.page.paths[m.0]);
        // Also conductors that are one path with their corners.
        let all: Vec<(Stretch, f64)> = self.paths.iter().filter(|p| could_be_wire(p.1, self.widths)).flat_map(|p| all_stretches(p.1).into_iter().map(move |l| (l, pen(p.1)))).collect();
        let crossed = all.iter().any(|(l, half)| axis(*l) == Some(1 - k) && !dash(*l) && own.iter().any(|m| [l.0, l.1].iter().any(|p| (dist(*p, m.1) - m.2).abs() <= touch(m, *half))));
        let (low, high) = own.iter().fold((first, first), |e, m| (if m.1[k] < e.0 .1[k] { *m } else { e.0 }, if m.1[k] > e.1 .1[k] { *m } else { e.1 }));
        let goes_on = |m: (usize, Point, f64), side: f64| {
            let rim = m.1[k] + side * m.2;
            all.iter().filter(|(l, _)| axis(*l) == Some(k) && (l.0[1 - k] - m.1[1 - k]).abs() <= SKEW).any(|(l, half)| {
                let ends = [l.0[k], l.1[k]].map(|v| (v - rim) * side);
                ends[0].min(ends[1]) <= touch(&m, *half) && ends[0].max(ends[1]) > m.2
            })
        };
        if crossed || !goes_on(low, -1.0) || !goes_on(high, 1.0) {
            return vec![ids];
        }
        let mut out: Vec<Vec<usize>> = own.iter().map(|m| vec![m.0]).collect();
        for i in signs {
            out[ring_of(i).unwrap_or_default()].push(i);
        }
        out.into_iter().chain(lines.into_iter().map(|i| vec![i])).collect()
    }

    /// Lines past a point above, below, at the left and at the right of it: the body of a device with a circle in it.
    fn goes_around(&self, ids: &[usize], c: Point) -> bool {
        let lines: Vec<Stretch> = ids.iter().filter_map(|i| only_line(&self.page.paths[*i])).collect();
        (0..2).all(|k| {
            let past = |side: f64| {
                lines.iter().any(|(a, b)| {
                    let along = a[k].min(b[k]) < c[k] && c[k] < a[k].max(b[k]);
                    along && (a[1 - k] - b[1 - k]).abs() <= SKEW && (a[1 - k] - c[1 - k]) * side > SKEW
                })
            };
            past(1.0) && past(-1.0)
        })
    }

    /// Three short lines from one point, each with a conductor that goes on from it, and maybe a dot: some programs draw the
    /// joint of three conductors as a sign of its own between their ends. More ways than three could be a crossing. Lines as
    /// long as the legs of a symbol are one only with a dot, which may be drawn long before them.
    fn is_joint(&self, ids: &[usize]) -> bool {
        let (dots, lines): (Vec<usize>, Vec<usize>) = ids.iter().copied().partition(|i| self.page.paths[*i].fill.is_some());
        let Some(lines) = lines.iter().map(|i| only_line(&self.page.paths[*i]).filter(|_| could_be_wire(&self.page.paths[*i], self.widths))).collect::<Option<Vec<Stretch>>>() else { return false };
        let Some(corner) = lines.iter().flat_map(|l| [l.0, l.1]).find(|p| lines.iter().all(|l| from_line(*p, l.0, l.1) <= SKEW)) else { return false };
        let on_corner = |i: &usize| self.frames[*i].is_some_and(|r| size(r) <= 2.0 * NODE.end() && dist([(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0], corner) <= SKEW);
        if dots.len() > 1 || !dots.iter().all(on_corner) {
            return false;
        }
        let dotted = self.paths.iter().any(|(i, p)| wires::is_dot(p) && on_corner(i));
        let longest = if dotted { *LEG.end() } else { *NODE.end() };
        // The way from the corner to the end of a line, by its axis and side, and the farthest end each way.
        let mut arms: BTreeMap<(usize, bool), Point> = BTreeMap::new();
        for end in lines.iter().flat_map(|l| [l.0, l.1]).filter(|p| dist(*p, corner) > SKEW) {
            let k = usize::from((end[0] - corner[0]).abs() <= SKEW);
            let tip = arms.entry((k, end[k] > corner[k])).or_insert(end);
            if dist(*tip, corner) < dist(end, corner) {
                *tip = end;
            }
        }
        // A conductor goes straight on from the end.
        let leads = |(&(k, up), tip): (&(usize, bool), &Point)| {
            let mut far = *tip;
            far[k] += if up { LEAST_ON } else { -LEAST_ON };
            let on = |(a, b): Stretch| from_line(*tip, a, b) <= TOUCH && from_line(far, a, b) <= TOUCH;
            let near = |r: Rect| (0..2).all(|k| r[k] - TOUCH <= tip[k] && tip[k] <= r[k + 2] + TOUCH);
            dist(*tip, corner) <= longest + SKEW && self.paths.iter().any(|(i, p)| self.frames[*i].is_some_and(near) && !ids.contains(i) && could_be_wire(p, self.widths) && all_stretches(p).into_iter().any(on))
        };
        arms.len() == 3 && arms.iter().all(leads)
    }

    /// The short pieces of conductors around a joint that is marked as one, by a dot or a slant: nothing but upright lines without a way
    /// around, and each of their ends leads on, to a conductor straight ahead or to something else that is drawn there.
    fn is_joint_in_pieces(&self, ids: &[usize]) -> bool {
        let path = |i: &usize| &self.page.paths[*i];
        let pieces: Vec<&usize> = ids.iter().filter(|i| !wires::is_dot(path(i))).collect();
        let solid = |p: &Path| p.stroke.as_ref().is_some_and(|s| s.dash.is_empty());
        if pieces.len() < 2 || !pieces.iter().all(|i| could_be_wire(path(i), self.widths) && solid(path(i))) {
            return false;
        }
        let lines = each_once(pieces.iter().flat_map(|i| all_stretches(path(i))).collect());
        let mut at: Vec<Point> = Vec::new();
        for p in lines.iter().flat_map(|l| [l.0, l.1]) {
            if at.iter().all(|q| dist(*q, p) > TOUCH) {
                at.push(p);
            }
        }
        // Between which points lines are.
        let mut edges: BTreeSet<(usize, usize)> = BTreeSet::new();
        for (a, b) in &lines {
            let mut on: Vec<usize> = (0..at.len()).filter(|n| from_line(at[*n], *a, *b) <= TOUCH).collect();
            on.sort_by(|m, n| dist(at[*m], *a).total_cmp(&dist(at[*n], *a)));
            edges.extend(on.windows(2).map(|w| (w[0].min(w[1]), w[0].max(w[1]))));
        }
        let mut whole = Union::new(at.len());
        let tree = edges.len() + 1 == at.len() && edges.iter().all(|(a, b)| {
            let apart = whole.find(*a) != whole.find(*b);
            whole.join(*a, *b);
            apart
        });
        let ways = |n: usize| edges.iter().filter(|e| e.0 == n || e.1 == n).count();
        let mut dots: Vec<Point> = self.paths.iter().filter(|(_, p)| wires::is_dot(p)).filter_map(|(i, _)| self.frames[*i]).map(|r| [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0]).collect();
        // Drawn with a slant instead of a dot, one of its ways may be a conductor apart from these pieces.
        dots.extend(&self.page.joints);
        let marked = |n: usize| dots.iter().any(|d| dist(*d, at[n]) <= TOUCH);
        if !tree || !(0..at.len()).any(|n| ways(n) >= 2 && marked(n)) || (0..at.len()).any(|n| ways(n) >= 3 && !marked(n)) {
            return false;
        }
        edges.iter().flat_map(|(a, b)| [(*a, *b), (*b, *a)]).filter(|(tip, _)| ways(*tip) == 1).all(|(tip, from)| {
            let (tip, from) = (at[tip], at[from]);
            let long = dist(tip, from);
            let far = [0, 1].map(|k| tip[k] + (tip[k] - from[k]) / long * LEAST_ON);
            let holds_tip = |i: usize| self.frames[i].is_some_and(|r| holds(r, tip, TOUCH));
            self.paths.iter().filter(|(i, p)| !ids.contains(i) && holds_tip(*i) && !wires::is_dot(p)).any(|(_, p)| all_stretches(p).into_iter().any(|(a, b)| from_line(tip, a, b) <= TOUCH && (from_line(far, a, b) <= TOUCH || !could_be_wire(p, self.widths))))
        })
    }

    /// The symbols among the bundles, and dashed lines, which stay graphics.
    fn symbols(&self) -> (Vec<Symbol>, HashSet<usize>) {
        let (mut out, mut dashes, mut boxes) = (Vec::new(), HashSet::new(), Vec::new());
        let ends = Ends::of(&self.paths);
        let (bundles, contacts) = self.with_contacts_of_bars(self.bundles());
        out.extend(contacts.into_iter().map(|paths| {
            let plain = paths.iter().copied().filter(|i| could_be_wire(&self.page.paths[*i], self.widths)).collect();
            Symbol { paths, plain, ..Symbol::default() }
        }));
        for g in bundles {
            let path = |i: &usize| &self.page.paths[*i];
            if g.len() == 1 && (is_run(path(&g[0]), self.widths) || self.is_housing(path(&g[0]))) || g.len() >= 3 && (self.is_joint(&g) || self.is_joint_in_pieces(&g)) {
                continue;
            }
            let plain: Vec<usize> = g.iter().copied().filter(|i| could_be_wire(path(i), self.widths)).collect();
            let bevelled: Vec<usize> = g.iter().copied().filter(|i| !plain.contains(i) && bevelled_wire(path(i), self.widths, (&ends, *i))).collect();
            let graphics = plain.len() + bevelled.len() < g.len();
            let r = self.frame(&g);
            let symbol = Symbol { paths: g, plain, bevelled, ..Symbol::default() };
            if graphics || symbol.paths.len() >= 3 && size(r) <= PLAIN_SIZE || symbol.plain.iter().any(|i| is_outline(path(i)) || crate::contacts::is_earth(path(i)) || crate::contacts::is_capacitor(path(i))) {
                let straight = (r[2] - r[0]).min(r[3] - r[1]) <= 0.05 && !graphics;
                if !straight {
                    out.push(symbol);
                } else if self.gaps(&symbol.paths) {
                    dashes.extend(symbol.paths);
                }
            } else if self.is_box(&symbol.paths) {
                boxes.push((symbol, false));
            } else if symbol.bevelled.is_empty() {
                if let Some(paths) = self.box_with_legs(&symbol.paths) {
                    boxes.push((Symbol { plain: paths.clone(), paths, ..Symbol::default() }, true));
                }
            }
        }
        if !boxes.is_empty() {
            // A box of single lines is a symbol only when none of them would be a conductor.
            let w = self.wires(&excluded(&out));
            for (b, legs) in boxes {
                let of = |k: &usize| w.wires[*k].paths.iter().any(|p| b.paths.contains(p));
                let hit: Vec<usize> = (0..w.wires.len()).filter(of).collect();
                let hull = self.frame(&b.paths);
                let inside = || hit.iter().flat_map(|k| &w.nets[w.net_of[*k]].wires).all(|k| holds(hull, w.wires[*k].a, BOX_EDGE) && holds(hull, w.wires[*k].b, BOX_EDGE));
                if if legs { inside() } else { hit.is_empty() } {
                    out.push(b);
                }
            }
        }
        self.outlines(&mut out);
        self.inward(&mut out);
        (out, dashes)
    }

    /// Lines that begin on the outline of a device and run into it are a part of the device: conductors end there or
    /// go on across it.
    fn inward(&self, symbols: &mut [Symbol]) {
        let mut taken = excluded(symbols);
        for s in symbols.iter_mut().filter(|s| self.is_device_box(s)) {
            let r = self.frame(&s.paths);
            for (i, p) in &self.paths {
                let Some((a, b)) = only_line(p).filter(|_| !taken.contains(i) && !self.sure(*i) && could_be_wire(p, self.widths)) else { continue };
                let starts = |a: Point, b: Point| {
                    let k = usize::from((a[0] - b[0]).abs() <= SKEW);
                    let from = if b[k] > a[k] { r[k] } else { r[k + 2] };
                    let to = r[k] + r[k + 2] - from;
                    let beyond = (b[k] - to) * (to - from).signum();
                    (a[k] - from).abs() <= TOUCH && beyond <= *LEG.end() && r[1 - k] + TOUCH < a[1 - k] && a[1 - k] < r[3 - k] - TOUCH
                };
                if starts(a, b) || starts(b, a) {
                    s.take(*i);
                    taken.insert(*i);
                }
            }
        }
    }

    /// The pieces of a straight line have gaps.
    fn gaps(&self, ids: &[usize]) -> bool {
        let r = self.frame(ids);
        let k = usize::from(r[3] - r[1] > 0.05);
        let mut parts: Vec<(f64, f64)> = ids.iter().filter_map(|i| self.frames[*i]).map(|f| (f[k], f[k + 2])).collect();
        parts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let mut to = parts[0].1;
        parts[1..].iter().any(|p| {
            let gap = p.0 - to > TOUCH;
            to = to.max(p.1);
            gap
        })
    }

    /// The lines of paths that consist of nothing else, as rectangles without width or height.
    fn upright_lines(&self, ids: &[usize]) -> Option<Vec<(usize, Rect)>> {
        let mut out = Vec::new();
        for &i in ids {
            for s in &self.page.paths[i].segments {
                let (a, b) = is_line(s)?;
                if (a[0] - b[0]).abs() > 0.05 && (a[1] - b[1]).abs() > 0.05 {
                    return None;
                }
                out.push((i, s.bounds()));
            }
        }
        Some(out)
    }

    /// Only upright lines, four of them the whole hull.
    fn is_box(&self, ids: &[usize]) -> bool {
        let Some(lines) = self.upright_lines(ids) else { return false };
        let [x0, y0, x1, y1] = self.frame(ids);
        let there = |r: Rect| lines.iter().any(|(_, l)| (0..4).all(|k| (l[k] - r[k]).abs() <= 0.2));
        lines.len() >= 4 && x1 - x0 >= BOX_SIDE && y1 - y0 >= BOX_SIDE && there([x0, y0, x1, y0]) && there([x0, y1, x1, y1]) && there([x0, y0, x0, y1]) && there([x1, y0, x1, y1])
    }

    /// A box of single lines with short legs out of it: the paths of the box.
    fn box_with_legs(&self, ids: &[usize]) -> Option<Vec<usize>> {
        if ids.iter().any(|i| self.page.paths[*i].segments.len() != 1) {
            return None;
        }
        let lines = self.upright_lines(ids)?;
        let level: Vec<Rect> = lines.iter().map(|l| l.1).filter(|r| r[3] - r[1] <= 0.05).collect();
        let steep: Vec<Rect> = lines.iter().map(|l| l.1).filter(|r| r[2] - r[0] <= 0.05).collect();
        if level.len() < 2 || steep.len() < 2 {
            return None;
        }
        // The longest lines both ways make the hull.
        let hull = |all: &[Rect], k: usize| {
            let long = all.iter().map(|r| r[k + 2] - r[k]).fold(0.0, f64::max);
            let ends = all.iter().filter(|r| r[k + 2] - r[k] >= long - 0.2);
            ends.fold((f64::MAX, f64::MIN), |e, r| (e.0.min(r[k]), e.1.max(r[k + 2])))
        };
        let ((x0, x1), (y0, y1)) = (hull(&level, 0), hull(&steep, 1));
        // An edge may consist of several pieces.
        let covered = |all: &[Rect], k: usize, at: f64, from: f64, to: f64| {
            let mut parts: Vec<(f64, f64)> = all.iter().filter(|r| (r[1 - k] - at).abs() <= 0.2).map(|r| (r[k], r[k + 2])).collect();
            parts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let end = parts.iter().try_fold(from, |end, p| (p.0 <= end + 0.2).then_some(end.max(p.1)));
            end.is_some_and(|e| e >= to - 0.2)
        };
        if x1 - x0 < BOX_SIDE || y1 - y0 < BOX_SIDE || !(covered(&level, 0, y0, x0, x1) && covered(&level, 0, y1, x0, x1) && covered(&steep, 1, x0, y0, y1) && covered(&steep, 1, x1, y0, y1)) {
            return None;
        }
        let near = |a: f64, b: f64| (a - b).abs() <= 0.2;
        let (inner, outer): (Vec<_>, Vec<_>) = lines.into_iter().partition(|(_, l)| within(*l, [x0, y0, x1, y1], BOX_EDGE));
        let leg = |l: Rect| {
            let on = if l[2] - l[0] <= 0.05 { x0 < l[0] && l[0] < x1 && (near(l[1], y1) || near(l[3], y0)) } else { y0 < l[1] && l[1] < y1 && (near(l[0], x1) || near(l[2], x0)) };
            on && size(l) <= *LEG.end()
        };
        let (legs, others): (Vec<_>, Vec<_>) = outer.into_iter().partition(|(_, l)| leg(*l));
        // The dashes of the link to a handle are drawn next to the box, with a gap to it and to its legs.
        let apart = |l: Rect| size(l) <= *LEG.end() && inner.iter().chain(&legs).all(|(_, o)| (0..2).any(|k| l[k] - TOUCH > o[k + 2] || o[k] - TOUCH > l[k + 2]));
        (!legs.is_empty() && others.iter().all(|(_, l)| apart(*l))).then(|| inner.into_iter().map(|l| l.0).collect())
    }

    /// Adds the outlines of devices larger than a symbol, drawn in pieces: upright lines and small
    /// round corners, end to end in a closed ring.
    fn outlines(&self, symbols: &mut Vec<Symbol>) {
        let mut pieces: Vec<(usize, Point, Point)> = Vec::new();
        for (i, p) in &self.paths {
            let (Some(r), Some(s)) = (self.frames[*i], &p.stroke) else { continue };
            if p.fill.is_some() || p.role != Role::Open || !s.dash.is_empty() || is_run(p, self.widths) {
                continue;
            }
            let round = p.segments.iter().all(|s| matches!(s, Segment::Arc { .. } | Segment::Bezier(_)));
            if !(only_line(p).is_some() && (r[2] - r[0]).min(r[3] - r[1]) <= 0.05 || round && size(r) <= CORNER) {
                continue;
            }
            if let (Some((a, _)), Some((_, b))) = (p.segments[0].ends(), p.segments[p.segments.len() - 1].ends()) {
                pieces.push((*i, a, b));
            }
        }
        let key = |p: Point| ((p[0] * 10.0).round() as i64, (p[1] * 10.0).round() as i64);
        let mut at: BTreeMap<(i64, i64), Vec<usize>> = BTreeMap::new();
        for (k, (_, a, b)) in pieces.iter().enumerate() {
            at.entry(key(*a)).or_default().push(k);
            at.entry(key(*b)).or_default().push(k);
        }
        let mut same = Union::new(pieces.len());
        for ks in at.values() {
            for k in &ks[1..] {
                same.join(ks[0], *k);
            }
        }
        let mut rings: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for k in 0..pieces.len() {
            rings.entry(same.find(k)).or_default().push(k);
        }
        for ring in rings.into_values().filter(|r| r.len() >= 4) {
            let closed = ring.iter().all(|k| [pieces[*k].1, pieces[*k].2].into_iter().all(|p| at[&key(p)].len() == 2));
            let ids: Vec<usize> = ring.iter().map(|k| pieces[*k].0).collect();
            let r = self.frame(&ids);
            if !closed || size(r) <= SYMBOL_SIZE || !self.box_sized(r) {
                continue;
            }
            for s in symbols.iter_mut() {
                for list in [&mut s.paths, &mut s.plain, &mut s.bevelled] {
                    list.retain(|i| !ids.contains(i));
                }
            }
            let round = ids.iter().any(|i| only_line(&self.page.paths[*i]).is_none());
            symbols.push(Symbol { plain: ids.clone(), paths: ids, outline: true, round, ..Symbol::default() });
        }
        symbols.retain(|s| !s.paths.is_empty());
    }

    /// A closed, solid path larger than a symbol but small against the sheet: what lies in it belongs
    /// to a device.
    fn is_device_box(&self, s: &Symbol) -> bool {
        let [i] = s.paths[..] else { return s.round };
        let p = &self.page.paths[i];
        s.round || closed(p) && p.stroke.as_ref().is_some_and(|s| s.dash.is_empty()) && self.box_sized(self.frame(&s.paths))
    }

    /// Nets lying wholly in one symbol are a part of it. Those in the box of a device that may be
    /// wires are returned.
    fn inner_nets(&self, symbols: &mut [Symbol], w: &mut Wiring) -> Vec<Rect> {
        let mut doubtful = Vec::new();
        let at_first: Vec<bool> = symbols.iter().map(|s| self.is_device_box(s)).collect();
        // The lines already taken into each box.
        let mut taken: Vec<Vec<Stretch>> = vec![Vec::new(); symbols.len()];
        for _ in 0..3 {
            let hulls: Vec<Rect> = symbols.iter().map(|s| self.frame(&s.paths)).map(|r| [r[0] - 0.5, r[1] - 0.5, r[2] + 0.5, r[3] + 0.5]).collect();
            let boxes: Vec<bool> = symbols.iter().map(|s| self.is_device_box(s)).collect();
            let housed: Vec<bool> = symbols.iter().map(|s| matches!(s.paths[..], [i] if self.is_housed(&self.page.paths[i]))).collect();
            let mut without = excluded(symbols);
            let mut found = false;
            for n in &w.nets {
                let ids: BTreeSet<usize> = n.wires.iter().flat_map(|k| w.wires[*k].paths.iter().copied()).collect();
                if ids.iter().any(|i| self.sure(*i)) {
                    continue;
                }
                let frames: Vec<Rect> = ids.iter().filter_map(|i| self.frames[*i]).collect();
                let k = hulls.iter().enumerate().position(|(k, h)| !housed[k] && (size(*h) <= SYMBOL_SIZE + 1.0 || boxes[k] || at_first[k] && hangs_on(n, &taken[k])) && frames.iter().all(|r| within(*r, *h, 0.0)));
                let Some(k) = k else { continue };
                if self.between_terminals(n, w, symbols, k, hulls[k]) {
                    continue;
                }
                if boxes[k] && !inner_life(n, &hulls, k, &boxes) {
                    doubtful.push(wires::extent(n, &w.wires));
                }
                for i in ids {
                    if without.insert(i) {
                        symbols[k].take(i);
                        taken[k].extend(self.page.paths[i].segments.iter().filter_map(is_line));
                        found = true;
                    }
                }
            }
            if !found {
                break;
            }
            *w = self.wires(&without);
        }
        doubtful
    }

    /// A straight conductor from the leg of one terminal in a box to that of another: drawn as the conductors outside the
    /// box are, maybe with a second color on it, and not as the box and the legs. Terminals at the edge of the box are the
    /// connections of one device, a line between them is its picture.
    fn between_terminals(&self, n: &wires::Net, w: &Wiring, symbols: &[Symbol], k: usize, hull: Rect) -> bool {
        let stroke = |i: usize| self.page.paths[i].stroke.as_ref().map(|s| (s.width, s.color));
        let own: Vec<_> = n.wires.iter().flat_map(|k| w.wires[*k].paths.iter().map(|i| stroke(*i))).collect();
        let r = wires::extent(n, &w.wires);
        let (a, b) = ([r[0], r[1]], [r[2], r[3]]);
        if crate::strokes::axis((a, b)).is_none() || own.is_empty() || symbols[k].paths.first().is_none_or(|i| own.contains(&stroke(*i))) {
            return false;
        }
        let around = self.frame(&symbols[k].paths);
        let at = |p: Point| symbols.iter().enumerate().position(|(j, s)| j != k && within(self.frame(&s.paths), around, -TOUCH) && self.leg_ends(s, p) && s.paths.iter().all(|i| !own.contains(&stroke(*i))));
        let outside: Vec<_> = w.wires.iter().flat_map(|l| &l.paths).filter(|i| self.frames[**i].is_some_and(|f| !within(f, hull, 0.0))).map(|i| stroke(*i)).collect();
        at(a).zip(at(b)).is_some_and(|(i, j)| i != j) && own.iter().all(|s| outside.contains(s))
    }

    /// The symbol is a terminal and one of its lines ends there already.
    fn leg_ends(&self, s: &Symbol, p: Point) -> bool {
        let path = |i: &usize| &self.page.paths[*i];
        let circles = s.paths.iter().filter(|i| terminal_circle(path(i)).is_some()).count();
        circles == 1 && s.paths.iter().filter_map(|i| only_line(path(i))).any(|(a, b)| dist(a, p).min(dist(b, p)) <= TOUCH)
    }

    /// Gives symbols their legs: a short straight path of its own out of the symbol that one
    /// conductor of another path goes on from. The connection is at its outer end. A line with a number
    /// is a wire.
    fn legs(&self, symbols: &mut [Symbol], w: &Wiring) -> bool {
        let key = |p: Point| ((p[0] * 10.0).round() as i64, (p[1] * 10.0).round() as i64);
        let mut at: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        for (k, l) in w.wires.iter().enumerate() {
            at.entry(key(l.a)).or_default().push(k);
            at.entry(key(l.b)).or_default().push(k);
        }
        let graphics: Vec<Vec<Stretch>> = symbols.iter().map(|s| self.graphics(&s.paths)).collect();
        let frames: Vec<Rect> = symbols.iter().map(|s| self.frame(&s.paths)).collect();
        let mut without = excluded(symbols);
        let mut found = false;
        for e in &w.ends {
            let l = &w.wires[e.wire];
            let [id] = l.paths[..] else { continue };
            if !l.texts.is_empty() || self.sure(id) || without.contains(&id) || self.page.paths[id].segments.len() != 1 || !LEG.contains(&dist(l.a, l.b)) {
                continue;
            }
            let (p, outer) = (e.at, if dist(l.a, e.at) < dist(l.b, e.at) { l.b } else { l.a });
            let mut shapes = HashSet::new();
            let next: Vec<usize> = at[&key(outer)].iter().copied().filter(|k| *k != e.wire && shapes.insert(shape(&w.wires[*k]))).collect();
            let [next] = next[..] else { continue };
            let next = &w.wires[next];
            let steep = (l.a[0] - l.b[0]).abs() < 0.05;
            let axis = usize::from(!steep);
            if next.paths.contains(&id) || (next.a[axis] - next.b[axis]).abs() >= 0.05 {
                continue;
            }
            // Drawn with the symbol and apart from the conductor.
            let far = |ids: &[usize], order: usize| ids.iter().all(|i| self.z(*i).abs_diff(self.z(id)) > order);
            let apart = far(&next.paths, ORDER);
            for (k, s) in symbols.iter_mut().enumerate() {
                let r = frames[k];
                if size(r) > SYMBOL_SIZE && !self.box_sized(r) || far(&s.paths, 2 * ORDER) || !holds(r, p, 1.0) {
                    continue;
                }
                // Within the open gap of a contact its blade stands beside the leg.
                let (m, q) = (1 - axis, axis);
                let inside = r[m] + 0.1 < p[m] && p[m] < r[m + 2] - 0.1 && r[q] - 0.1 <= p[q] && p[q] <= r[q + 2] + 0.1;
                // Unless the symbol has a leg there already.
                let over_gap = || !meets(p, e.dir, &graphics[k]) && graphics[k].iter().flat_map(|(u, v)| [(u, v), (v, u)]).any(|(u, v)| {
                    let away = (v[q] - p[q]).abs();
                    (u[q] - p[q]).abs() <= TOUCH && (SKEW..=BLADE).contains(&away) && (v[m] - p[m]).abs() <= BLADE_TIP && (u[m] - p[m]) * (p[m] - outer[m]) > 0.0 && (u[m] - p[m]).abs() > BLADE_TIP
                });
                if apart && (meets(p, e.dir, &graphics[k]) && !self.leg_ends(s, p) || inside && !holds(r, outer, 0.0)) || !far(&s.paths, NEIGHBOUR_ORDER) && over_gap() {
                    s.take(id);
                    s.legs.push(id);
                    without.insert(id);
                    found = true;
                    break;
                }
            }
        }
        found
    }

    /// Boxes of single lines, one of them in a symbol: a net that only goes round between two corners
    /// of the same side is the rest of the outline.
    fn box_edges(&self, symbols: &mut [Symbol], w: &Wiring) -> bool {
        let mut ends: BTreeMap<usize, Vec<&End>> = BTreeMap::new();
        for e in &w.ends {
            ends.entry(w.net_of[e.wire]).or_default().push(e);
        }
        let mut without = excluded(symbols);
        let mut found = false;
        for (n, ends) in ends {
            let [a, b] = ends[..] else { continue };
            let d = a.dir.vector();
            if a.dir != b.dir || dist(a.at, b.at) < 1.0 || ((b.at[0] - a.at[0]) * d[0] + (b.at[1] - a.at[1]) * d[1]).abs() > 0.05 {
                continue;
            }
            let ids: BTreeSet<usize> = w.nets[n].wires.iter().flat_map(|k| w.wires[*k].paths.iter().copied()).collect();
            if ids.iter().any(|i| without.contains(i) || self.sure(*i)) {
                continue;
            }
            let corner = |r: Rect, p: Point| [[r[0], r[1]], [r[2], r[1]], [r[0], r[3]], [r[2], r[3]]].into_iter().any(|q| dist(p, q) <= REACH);
            if let Some(s) = symbols.iter_mut().find(|s| { let r = self.frame(&s.paths); corner(r, a.at) && corner(r, b.at) }) {
                for i in ids {
                    s.take(i);
                    without.insert(i);
                }
                found = true;
            }
        }
        found
    }

    /// The one side of a box that is no part of the symbol with the three others: a single line from corner to corner.
    /// Conductors that end at it would be connected with each other.
    fn last_sides(&self, symbols: &mut [Symbol], w: &Wiring) -> bool {
        let without = excluded(symbols);
        let dotted: HashSet<usize> = w.nodes.iter().filter(|n| n.kind == NodeKind::Dot).flat_map(|n| &n.wires).flat_map(|k| w.wires[*k].paths.iter().copied()).collect();
        let used: BTreeSet<usize> = w.wires.iter().flat_map(|l| l.paths.iter().copied()).collect();
        let free = |i: &usize| !without.contains(i) && !dotted.contains(i) && !self.sure(*i);
        let lines: Vec<(usize, Stretch)> = used.into_iter().filter(free).filter_map(|i| Some((i, only_line(&self.page.paths[i])?))).filter(|l| dist(l.1 .0, l.1 .1) >= BOX_SIDE).collect();
        let mut found = false;
        for s in symbols.iter_mut() {
            let r = self.frame(&s.paths);
            if r[2] - r[0] < BOX_SIDE || r[3] - r[1] < BOX_SIDE || !self.box_sized(r) {
                continue;
            }
            let c = [[r[0], r[1]], [r[2], r[1]], [r[2], r[3]], [r[0], r[3]]];
            let side = |k: usize| (c[k], c[(k + 1) % 4]);
            let drawn: Vec<Stretch> = s.paths.iter().flat_map(|i| &self.page.paths[*i].segments).filter_map(is_line).collect();
            let has = |k: usize| {
                let (a, b) = side(k);
                (1..10).all(|n| {
                    let t = f64::from(n) / 10.0;
                    let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                    let q = usize::from((a[0] - b[0]).abs() < (a[1] - b[1]).abs());
                    drawn.iter().any(|(u, v)| (u[1 - q] - v[1 - q]).abs() <= SKEW && from_line(p, *u, *v) <= REACH)
                })
            };
            let there: Vec<bool> = (0..4).map(has).collect();
            let Some(k) = (0..4).find(|k| (0..4).all(|j| there[j] != (j == *k))) else { continue };
            let (a, b) = side(k);
            for (i, (u, v)) in &lines {
                if dist(*u, a) <= REACH && dist(*v, b) <= REACH || dist(*u, b) <= REACH && dist(*v, a) <= REACH {
                    s.take(*i);
                    found = true;
                }
            }
        }
        found
    }

    /// The outlines of devices made of strokes that CAD programs draw conductors with too, as the rows of a box drawn one
    /// after the other: from the corner of such a stroke lines in the same pen lead end to end round a rectangle with a
    /// text in it. Several conductors end at it from outside; none leads into it or on from a corner, and it has no dot.
    /// Unless each of them has its name inside it may be a loop of conductors: where one ends at such an outline. `None`
    /// without any outline.
    fn outlines_in_strokes(&self, symbols: &mut Vec<Symbol>, w: &Wiring) -> Option<Vec<Point>> {
        let without = excluded(symbols);
        let dotted: HashSet<usize> = w.nodes.iter().filter(|n| n.kind == NodeKind::Dot).flat_map(|n| &n.wires).flat_map(|k| w.wires[*k].paths.iter().copied()).collect();
        let solid = |i: &usize| self.page.paths[*i].stroke.as_ref().is_some_and(|s| s.dash.is_empty()) && self.page.paths[*i].fill.is_none();
        // Also where the conductors at them are told apart already and only the device is missing.
        let free: BTreeSet<usize> = self.paths.iter().filter(|(i, p)| !without.contains(i) && !self.sure(*i) && solid(i) && could_be_wire(p, self.widths)).map(|p| p.0).collect();
        let cell = |p: Point| ((p[0] / REACH).floor() as i64, (p[1] / REACH).floor() as i64);
        let mut from: LinesAt = HashMap::new();
        for i in free.iter().copied().chain(symbols.iter().flat_map(|s| s.paths.iter().copied()).filter(solid)) {
            for (a, b) in all_stretches(&self.page.paths[i]).into_iter().filter(|l| crate::strokes::axis(*l).is_some() && dist(l.0, l.1) > TOUCH) {
                from.entry(cell(a)).or_default().push((i, a, b));
                from.entry(cell(b)).or_default().push((i, b, a));
            }
        }
        let mut found: Vec<(Vec<usize>, Rect)> = free.iter().filter_map(|i| self.round_from(*i, &from)).filter(|(_, r)| {
            let inside = |t: &crate::page::Text| !t.text.trim().is_empty() && holds(*r, crate::tags::middle(t.bounds()), -TOUCH);
            r[2] - r[0] >= BOX_SIDE && r[3] - r[1] >= BOX_SIDE && self.box_sized(*r) && self.page.texts.iter().any(inside)
        }).collect();
        // Each once, whichever of its strokes it was found from.
        found.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        found.dedup_by(|a, b| a.1.iter().zip(b.1).all(|(u, v)| (u - v).abs() <= TOUCH));
        if found.is_empty() {
            return None;
        }
        let on = |r: Rect, p: Point| holds(r, p, TOUCH) && !holds(r, p, -TOUCH);
        let along = |r: Rect, (a, b): Stretch| on(r, a) && on(r, b) && on(r, [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]);
        let drawn = |r: Rect, i: usize| all_stretches(&self.page.paths[i]).into_iter().all(|l| along(r, l));
        let cells = Cells::new(w.wires.iter().map(|l| (l.a, l.b)));
        let near: Vec<BTreeSet<usize>> = found.iter().map(|(_, r)| {
            let places = |k: usize| (0..=((r[k + 2] - r[k]) / SQUARE).ceil() as usize).map(move |n| (r[k] + n as f64 * SQUARE).min(r[k + 2]));
            let round = places(0).flat_map(|x| [[x, r[1]], [x, r[3]]]).chain(places(1).flat_map(|y| [[r[0], y], [r[2], y]]));
            round.flat_map(|p| cells.at(p)).collect()
        }).collect();
        let strokes: Vec<BTreeSet<usize>> = found.iter().zip(&near).map(|((round, r), near)| {
            let same = |j: &usize| free.contains(j) && self.page.paths[*j].stroke == self.page.paths[round[0]].stroke && drawn(*r, *j);
            near.iter().flat_map(|k| w.wires[*k].paths.iter().copied()).chain(round.iter().copied()).filter(same).collect()
        }).collect();
        let all: BTreeSet<usize> = strokes.iter().flatten().copied().collect();
        let (mut taken, mut unsure) = (HashSet::new(), Vec::new());
        for (((_, r), near), own) in found.iter().zip(&near).zip(&strokes) {
            let r = *r;
            let corner = |p: Point| [[r[0], r[1]], [r[2], r[1]], [r[0], r[3]], [r[2], r[3]]].into_iter().any(|c| dist(c, p) <= TOUCH);
            let others = || near.iter().map(|k| &w.wires[*k]).filter(|l| !l.paths.iter().any(|i| own.contains(i)));
            let leads_in = others().any(|l| (1..20).any(|n| {
                let t = f64::from(n) / 20.0;
                holds(r, [l.a[0] + (l.b[0] - l.a[0]) * t, l.a[1] + (l.b[1] - l.a[1]) * t], -TOUCH)
            }) || [l.a, l.b].into_iter().any(|p| holds(r, p, -TOUCH) || corner(p) && !l.paths.iter().any(|i| all.contains(i))));
            let tips: Vec<Point> = others().flat_map(|l| [(l.a, l.b), (l.b, l.a)]).filter(|(tip, far)| on(r, *tip) && !corner(*tip) && !holds(r, *far, TOUCH)).map(|e| e.0).collect();
            if leads_in || own.iter().any(|i| dotted.contains(i) || taken.contains(i)) || !tips.iter().any(|p| dist(*p, tips[0]) > 2.0 * TOUCH) {
                continue;
            }
            // The text inside beside the end of a conductor.
            let name = |p: &Point| {
                let side = usize::from((p[0] - r[0]).abs().min((p[0] - r[2]).abs()) <= TOUCH);
                self.page.texts.iter().enumerate().filter(|t| !t.1.text.trim().is_empty()).map(|(k, t)| (k, t.bounds())).filter(|(_, b)| holds(r, crate::tags::middle(*b), -TOUCH) && b[side] - TOUCH <= p[side] && p[side] <= b[side + 2] + TOUCH).map(|(k, b)| (k, (b[1 - side] - p[1 - side]).abs().min((b[3 - side] - p[1 - side]).abs()))).filter(|t| t.1 <= NAME_INSIDE).min_by(|a, b| a.1.total_cmp(&b.1)).map(|t| t.0)
            };
            let mut places = tips.clone();
            places.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            places.dedup_by(|a, b| dist(*a, *b) <= TOUCH);
            let names: BTreeSet<usize> = places.iter().filter_map(name).collect();
            if names.len() < places.len() {
                unsure.push(places[0]);
            }
            // What of the outline is a symbol already, with the strokes that lead to its conductors.
            let leads = |i: usize| only_line(&self.page.paths[i]).is_some_and(|(a, b)| on(r, a) != on(r, b) && !holds(r, a, -TOUCH) && !holds(r, b, -TOUCH));
            let parts: Vec<usize> = (0..symbols.len()).filter(|k| {
                let ids = &symbols[*k].paths;
                ids.iter().any(|i| drawn(r, *i)) && ids.iter().all(|i| drawn(r, *i) || leads(*i))
            }).collect();
            let mut s = Symbol::default();
            for k in parts {
                let p = std::mem::take(&mut symbols[k]);
                s.paths.extend(p.paths);
                s.plain.extend(p.plain);
                s.bevelled.extend(p.bevelled);
                s.legs.extend(p.legs);
            }
            own.iter().for_each(|i| s.take(*i));
            taken.extend(own.iter().copied());
            symbols.push(s);
        }
        symbols.retain(|s| !s.paths.is_empty());
        (!taken.is_empty()).then_some(unsure)
    }

    /// The rectangle that lines lead round, each from the end of the one before, from the end of this stroke with a corner
    /// back to its beginning, and their paths. At each end the next one is the one that turns in, before the one that
    /// leads straight on.
    fn round_from(&self, of: usize, from: &LinesAt) -> Option<(Vec<usize>, Rect)> {
        let p = &self.page.paths[of];
        let lines: Vec<Stretch> = p.segments.iter().map(is_line).collect::<Option<_>>()?;
        let way = |(a, b): Stretch| {
            let d = [b[0] - a[0], b[1] - a[1]];
            let k = usize::from(d[1].abs() > d[0].abs());
            let mut v = [0.0; 2];
            v[k] = d[k].signum();
            (d[1 - k].abs() <= SKEW).then_some(v)
        };
        let turn = |u: Point, v: Point| u[0] * v[1] - u[1] * v[0];
        let back = |u: Point, v: Point| u[0] * v[0] + u[1] * v[1] < 0.0;
        let ways: Vec<Point> = lines.iter().map(|l| way(*l)).collect::<Option<_>>()?;
        if lines.windows(2).any(|l| dist(l[0].1, l[1].0) > TOUCH) {
            return None;
        }
        let hand = ways.windows(2).map(|v| turn(v[0], v[1])).find(|t| *t != 0.0)?;
        let begin = lines[0].0;
        let (mut at, mut d) = (lines[lines.len() - 1].1, ways[ways.len() - 1]);
        if dist(begin, at) <= TOUCH || ways.windows(2).any(|v| back(v[0], v[1]) || turn(v[0], v[1]) == -hand) {
            return None;
        }
        let mut turns = ways.windows(2).filter(|v| turn(v[0], v[1]) != 0.0).count();
        let mut round = vec![of];
        let mut points: Vec<Point> = lines.iter().flat_map(|l| [l.0, l.1]).collect();
        while dist(begin, at) > TOUCH {
            if turns > 4 || points.len() > MOST_PIECES {
                return None;
            }
            let (x, y) = ((at[0] / REACH).floor() as i64, (at[1] / REACH).floor() as i64);
            let next = (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (x + dx, y + dy))).filter_map(|c| from.get(&c)).flatten().filter(|l| dist(l.1, at) <= TOUCH && self.page.paths[l.0].stroke == p.stroke).filter_map(|l| Some((l.2, way((l.1, l.2))?, l.0))).filter(|l| !back(d, l.1) && turn(d, l.1) != -hand);
            let (to, v, i) = next.min_by(|a, b| (turn(d, a.1) == 0.0).cmp(&(turn(d, b.1) == 0.0)).then(dist(a.0, at).total_cmp(&dist(b.0, at))))?;
            turns += usize::from(turn(d, v) != 0.0);
            points.push(to);
            round.push(i);
            (at, d) = (to, v);
        }
        turns += usize::from(turn(d, ways[0]) != 0.0);
        let r = points.iter().map(|p| [p[0], p[1], p[0], p[1]]).reduce(union)?;
        (turns == 4 && !back(d, ways[0])).then_some((round, r))
    }

    /// The stroke that closes the outline of a symbol: lines of the symbol in the same pen lead from its one end to the
    /// other, each from the end of the one before. Several conductors that end at it from outside would be connected with
    /// each other.
    fn closing_strokes(&self, symbols: &mut [Symbol], w: &Wiring) -> bool {
        let without = excluded(symbols);
        let dotted: HashSet<usize> = w.nodes.iter().filter(|n| n.kind == NodeKind::Dot).flat_map(|n| &n.wires).flat_map(|k| w.wires[*k].paths.iter().copied()).collect();
        let used: BTreeSet<usize> = w.wires.iter().flat_map(|l| l.paths.iter().copied()).collect();
        let strokes: Vec<(usize, Vec<Stretch>)> = used.into_iter().filter(|i| !without.contains(i) && !dotted.contains(i) && !self.sure(*i)).filter_map(|i| {
            let p = &self.page.paths[i];
            let lines: Vec<Stretch> = p.segments.iter().map(is_line).collect::<Option<_>>()?;
            let on = p.stroke.as_ref().is_some_and(|s| s.dash.is_empty()) && lines.windows(2).all(|l| dist(l[0].1, l[1].0) <= TOUCH);
            (on && dist(lines.first()?.0, lines.last()?.1) > BOX_SIDE).then_some((i, lines))
        }).collect();
        let mut found = false;
        for s in symbols.iter_mut() {
            let r = self.frame(&s.paths);
            if r[2] - r[0] < BOX_SIDE || r[3] - r[1] < BOX_SIDE || !self.box_sized(r) {
                continue;
            }
            let on_edge = |p: Point| (0..2).any(|k| (p[k] - r[k]).abs().min((p[k] - r[k + 2]).abs()) <= SKEW);
            for (i, lines) in strokes.iter().filter(|l| l.1.iter().all(|(a, b)| holds(r, *a, SKEW) && holds(r, *b, SKEW))) {
                let on = |p: Point| lines.iter().any(|(a, b)| from_line(p, *a, *b) <= TOUCH);
                let ends: Vec<Point> = w.wires.iter().filter(|l| !l.paths.contains(i)).flat_map(|l| [(l.a, l.b), (l.b, l.a)]).filter(|(tip, far)| on_edge(*tip) && !holds(r, *far, TOUCH) && on(*tip)).map(|e| e.0).collect();
                if ends.iter().any(|p| dist(*p, ends[0]) > 2.0 * TOUCH) && self.leads_round(&s.paths, *i, lines[0].0, lines[lines.len() - 1].1) {
                    s.take(*i);
                    found = true;
                }
            }
        }
        found
    }

    /// Lines of these paths in the pen of the path `of` lead from `from` to `to`, end to end.
    fn leads_round(&self, paths: &[usize], of: usize, from: Point, to: Point) -> bool {
        let stroke = &self.page.paths[of].stroke;
        let lines: Vec<Stretch> = paths.iter().map(|i| &self.page.paths[*i]).filter(|p| p.stroke == *stroke).flat_map(|p| p.segments.iter().filter_map(Segment::ends)).collect();
        let cell = |p: Point| ((p[0] / REACH).floor() as i64, (p[1] / REACH).floor() as i64);
        let mut at: LinesAt = HashMap::new();
        for (k, (a, b)) in lines.iter().enumerate() {
            at.entry(cell(*a)).or_default().push((k, *a, *b));
            at.entry(cell(*b)).or_default().push((k, *b, *a));
        }
        let (mut seen, mut next) = (vec![false; lines.len()], vec![from]);
        while let Some(p) = next.pop() {
            if dist(p, to) <= TOUCH {
                return true;
            }
            let (x, y) = cell(p);
            for (k, _, far) in (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (x + dx, y + dy))).filter_map(|c| at.get(&c)).flatten().filter(|l| dist(l.1, p) <= TOUCH) {
                if !std::mem::replace(&mut seen[*k], true) {
                    next.push(*far);
                }
            }
        }
        false
    }

    /// The middles of the small open squares of a symbol: some programs draw a terminal like that, with the conductor to
    /// its middle.
    fn sockets(&self, s: &Symbol) -> Vec<Point> {
        let square = |p: &&Path| p.fill.is_none() && p.stroke.is_some();
        let middle = |p: &Path| {
            let r = wires::rectangle(p)?;
            let (w, h) = (r[2] - r[0], r[3] - r[1]);
            ((w - h).abs() <= TOUCH && (SOCKET..=TERMINAL).contains(&w)).then_some([(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0])
        };
        s.paths.iter().map(|i| &self.page.paths[*i]).filter(square).filter_map(middle).collect()
    }

    /// The middles of the open terminal circles of a symbol.
    fn middles(&self, s: &Symbol) -> Vec<Point> {
        s.paths.iter().map(|i| &self.page.paths[*i]).filter(|p| p.fill.is_none()).filter_map(terminal_circle).collect()
    }
}

/// The paths of symbols that are no conductors.
fn excluded(symbols: &[Symbol]) -> HashSet<usize> {
    symbols.iter().flat_map(|s| s.plain.iter().chain(&s.bevelled)).copied().collect()
}

fn shape(w: &wires::Wire) -> [i64; 4] {
    let (a, b) = if (w.a[0], w.a[1]) <= (w.b[0], w.b[1]) { (w.a, w.b) } else { (w.b, w.a) };
    [a[0], a[1], b[0], b[1]].map(|v| (v * 10.0).round() as i64)
}

/// A net ends at one of these lines.
fn hangs_on(n: &wires::Net, lines: &[Stretch]) -> bool {
    n.ends.iter().any(|p| lines.iter().any(|(a, b)| from_line(*p, *a, *b) <= TOUCH))
}

/// A net in the box of a device goes out from one symbol only or joins small parts only.
fn inner_life(n: &wires::Net, hulls: &[Rect], k: usize, boxes: &[bool]) -> bool {
    let inner = |j: &usize| *j != k && within(hulls[*j], hulls[k], 0.0);
    let hit: Vec<usize> = (0..hulls.len()).filter(inner).filter(|j| n.ends.iter().any(|p| holds(hulls[*j], *p, 0.0))).collect();
    hit.len() == 1 || !hit.is_empty() && hit.iter().all(|j| boxes[*j] || size(hulls[*j]) - 1.0 <= INNER_SIZE)
}

/// Loose ends, and the places where only a piece and its double end.
fn ends_with_doubles(w: &Wiring) -> Vec<End> {
    let mut out = w.ends.clone();
    for n in w.nodes.iter().filter(|n| n.kind != NodeKind::Dot && n.wires.len() >= 2) {
        let first = shape(&w.wires[n.wires[0]]);
        if n.wires.iter().any(|k| shape(&w.wires[*k]) != first) {
            continue;
        }
        let l = &w.wires[n.wires[0]];
        let other = if dist(l.a, n.at) < dist(l.b, n.at) { l.b } else { l.a };
        let d = [other[0] - n.at[0], other[1] - n.at[1]];
        let dir = match (d[0].abs() > d[1].abs(), d[0] > 0.0, d[1] > 0.0) {
            (true, true, _) => Dir::Right,
            (true, false, _) => Dir::Left,
            (false, _, true) => Dir::Down,
            (false, _, false) => Dir::Up,
        };
        out.push(End { wire: n.wires[0], at: n.at, dir });
    }
    out
}

/// A dashed rectangle without a ground.
pub fn is_dashed_outline(p: &Path) -> bool {
    p.fill.is_none() && p.stroke.as_ref().is_some_and(|s| !s.dash.is_empty()) && (wires::rectangle(p).is_some() || matches!(p.segments[..], [Segment::Rect(..)]))
}

/// The dots on the sides of a dashed outline at which a single conductor ends that comes straight from outside.
pub fn at_dots(w: &Wiring, page: &Page, ids: &[usize], r: Rect) -> Vec<Pin> {
    let [i] = ids[..] else { return Vec::new() };
    if !is_dashed_outline(&page.paths[i]) {
        return Vec::new();
    }
    w.nodes.iter().filter(|n| n.kind == NodeKind::Dot).filter_map(|n| {
        let [wire] = n.wires[..] else { return None };
        let l = &w.wires[wire];
        let far = if dist(l.a, n.at) < dist(l.b, n.at) { l.b } else { l.a };
        let sides = [(0, r[0], false, Dir::Left), (0, r[2], true, Dir::Right), (1, r[1], false, Dir::Up), (1, r[3], true, Dir::Down)];
        let dir = sides.into_iter().find(|&(k, at, beyond, _)| {
            (n.at[k] - at).abs() <= TOUCH && r[1 - k] + TOUCH < n.at[1 - k] && n.at[1 - k] < r[3 - k] - TOUCH && (far[1 - k] - n.at[1 - k]).abs() <= SKEW && (far[k] > at) == beyond
        })?.3;
        Some(Pin { at: n.at, wire: Some(wire), dir: Some(dir) })
    }).collect()
}

/// Joints of conductors where a leg of the symbol ends at its edge, with nothing else of the symbol there. A dot joins
/// all it lies on, and so does a slant by which a conductor leaves another one there. Without one the leg goes on as its
/// conductor and another one branches off; a conductor that only passes the end of the leg may cross what goes on from it,
/// and is not connected. Where one conductor ends at the leg and another one begins there and is drawn on over it, both
/// meet at the connection.
fn at_joints(w: &Wiring, page: &Page, ids: &[usize], frame: Rect, pins: &[Pin]) -> Vec<Pin> {
    let mut out: Vec<Pin> = Vec::new();
    if size(frame) > SYMBOL_SIZE {
        return out;
    }
    let way = |from: Point, to: Point| match ((to[0] - from[0]).abs() > (to[1] - from[1]).abs(), to[0] > from[0], to[1] > from[1]) {
        (true, true, _) => Dir::Right,
        (true, false, _) => Dir::Left,
        (false, _, true) => Dir::Down,
        (false, _, false) => Dir::Up,
    };
    for n in w.nodes.iter().filter(|n| holds(frame, n.at, TOUCH)) {
        let first = w.net_of[n.wires[0]];
        if n.wires.iter().any(|k| w.net_of[*k] != first) || pins.iter().chain(&out).any(|p| dist(p.at, n.at) <= REACH) {
            continue;
        }
        let ways: BTreeSet<Dir> = n.wires.iter().map(|k| &w.wires[*k]).map(|l| way(n.at, if dist(l.a, n.at) < dist(l.b, n.at) { l.b } else { l.a })).collect();
        // The paths of the conductors that leave the place this way.
        let along = |to: Dir| -> BTreeSet<usize> { n.wires.iter().map(|k| &w.wires[*k]).filter(|l| way(n.at, if dist(l.a, n.at) < dist(l.b, n.at) { l.b } else { l.a }) == to).flat_map(|l| l.paths.iter().copied()).collect() };
        let sure = n.kind == NodeKind::Dot || page.joints.iter().any(|p| dist(*p, n.at) <= TOUCH);
        // One path would only pass here.
        let over = |inwards: Dir| n.kind != NodeKind::Dot && ways == BTreeSet::from([inwards, inwards.back()]) && along(inwards).is_disjoint(&along(inwards.back()));
        let leg = |id: usize| page.paths[id].fill.is_none() && page.paths[id].segments.iter().filter_map(is_line).flat_map(|(a, b)| [(a, b), (b, a)]).any(|(tip, root)| {
            if dist(tip, n.at) > TOUCH || dist(tip, root) < JOINT_LEG || axis((tip, root)).is_none() {
                return false;
            }
            let (inwards, k) = (way(tip, root), usize::from((tip[1] - root[1]).abs() > (tip[0] - root[0]).abs()));
            let edge = if root[k] < tip[k] { frame[k + 2] } else { frame[k] };
            let joined = sure || ways.contains(&inwards.back());
            let beside = ways.len() >= 2 && !ways.contains(&inwards) && joined && (sure || ways.len() == 2);
            (tip[k] - edge).abs() <= TOUCH && (beside || dist(tip, root) <= *LEG.end() && over(inwards))
        });
        let Some(own) = ids.iter().copied().find(|i| leg(*i)) else { continue };
        if ids.iter().filter(|i| **i != own).any(|i| all_stretches(&page.paths[*i]).iter().any(|(a, b)| from_line(n.at, *a, *b) <= TOUCH)) {
            continue;
        }
        out.push(Pin { at: n.at, wire: Some(n.wires[0]), dir: None });
    }
    out
}

fn m3(m: Point) -> (i64, i64) {
    ((m[0] * 1000.0).round() as i64, (m[1] * 1000.0).round() as i64)
}

/// Conductors running through the middles of several terminals, as a bridge does: by the middles, the
/// conductor and the place on it. For one running through a single circle see [`led_over`].
fn bridged(w: &Wiring, middles: &[Vec<Point>]) -> HashMap<(i64, i64), Vec<(usize, Point)>> {
    let mut out: HashMap<_, Vec<_>> = HashMap::new();
    for (k, l) in w.wires.iter().enumerate() {
        let d = [l.b[0] - l.a[0], l.b[1] - l.a[1]];
        let n = d[0] * d[0] + d[1] * d[1];
        let hit: Vec<Point> = middles.iter().flatten().copied().filter(|m| n > 0.0 && dist(l.a, *m).min(dist(l.b, *m)) > MIDDLE && from_line(*m, l.a, l.b) <= MIDDLE).collect();
        if hit.len() < 2 {
            continue;
        }
        for m in hit {
            let t = ((m[0] - l.a[0]) * d[0] + (m[1] - l.a[1]) * d[1]) / n;
            out.entry(m3(m)).or_default().push((k, [r3(l.a[0] + t * d[0]), r3(l.a[1] + t * d[1])]));
        }
    }
    out
}

/// The connections of terminals over which the conductor is drawn on: one on each side where it leads away, all on its
/// net. Where several conductors only cross, or something else is at the circle, nothing tells that they meet it.
fn led_over(page: &Page, d: &Drawing) -> Vec<(usize, Vec<Pin>)> {
    let w = &d.wiring;
    let open: Vec<(usize, Point, f64)> = d.groups.iter().enumerate().filter(|(_, g)| g.pins.is_empty() && !g.mark && g.paths.iter().all(|i| page.paths[*i].fill.is_none()) && terminals::is_circle(page, g)).filter_map(|(k, g)| {
        let mut round = g.paths.iter().map(|i| &page.paths[*i]).filter_map(circle);
        let (Some((m, r)), None) = (round.next(), round.next()) else { return None };
        (r >= TERMINAL_RADIUS && 2.0 * r <= TERMINAL).then_some((k, m, r))
    }).collect();
    if open.is_empty() {
        return Vec::new();
    }
    let shapes: Vec<(usize, Stretch)> = page.paths.iter().enumerate().flat_map(|(i, p)| all_stretches(p).into_iter().map(move |l| (i, l))).collect();
    let (around, wires) = (Cells::new(shapes.iter().map(|s| s.1)), Cells::new(w.wires.iter().map(|l| (l.a, l.b))));
    open.into_iter().filter_map(|(k, m, r)| {
        let over: BTreeSet<usize> = wires.at(m).filter(|n| from_line(m, w.wires[*n].a, w.wires[*n].b) <= MIDDLE).collect();
        let net = w.net_of[*over.first()?];
        if !w.nets[net].real || over.iter().any(|n| w.net_of[*n] != net || w.wires[*n].graphic) || w.nodes.iter().any(|n| n.kind == NodeKind::Dot && dist(n.at, m) <= r) {
            return None;
        }
        // Where the conductor leads away from the circle, and with which wire.
        let mut ways: BTreeMap<Dir, usize> = BTreeMap::new();
        for n in &over {
            for end in [w.wires[*n].a, w.wires[*n].b].into_iter().filter(|e| dist(*e, m) > r + REACH) {
                let v = [end[0] - m[0], end[1] - m[1]];
                let dir = match (v[0].abs() <= MIDDLE, v[1].abs() <= MIDDLE) {
                    (false, true) => if v[0] > 0.0 { Dir::Right } else { Dir::Left },
                    (true, false) => if v[1] > 0.0 { Dir::Down } else { Dir::Up },
                    _ => return None,
                };
                ways.entry(dir).or_insert(*n);
            }
        }
        // Four ways may be a crossing, two around a corner no terminal.
        if !(2..=3).contains(&ways.len()) || !ways.keys().any(|v| ways.contains_key(&v.back())) {
            return None;
        }
        let on_way = |(a, b): Stretch| ways.keys().any(|v| {
            let across = usize::from(v.vector()[0] != 0.0);
            (a[across] - m[across]).abs().max((b[across] - m[across]).abs()) <= MIDDLE
        });
        let own = &d.groups[k].paths;
        let mut legs = own.iter().flat_map(|i| &page.paths[*i].segments).filter_map(is_line);
        let touched = around.at(m).map(|s| shapes[s]).any(|(i, l)| !own.contains(&i) && !on_way(l) && from_line(m, l.0, l.1) <= r + MIDDLE);
        let covered = || page.paths.iter().enumerate().any(|(i, p)| !own.contains(&i) && p.fill.is_some() && p.bounds().is_some_and(|b| size(b) <= INNER_SIZE && holds(b, m, 0.0)));
        let lettered = || page.texts.iter().filter(|t| !t.text.trim().is_empty()).map(|t| t.bounds()).any(|b| dist([(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0], m) <= r);
        if touched || !legs.all(on_way) || covered() || lettered() {
            return None;
        }
        // At the edge of the circle, or at the end of its own line.
        let tips: Vec<Point> = own.iter().flat_map(|i| &page.paths[*i].segments).filter_map(is_line).flat_map(|(a, b)| [a, b]).collect();
        let pins = ways.iter().map(|(dir, n)| {
            let (v, l) = (dir.vector(), &w.wires[*n]);
            let ahead = |p: Point| (p[0] - m[0]) * v[0] + (p[1] - m[1]) * v[1];
            let far = tips.iter().map(|p| ahead(*p)).fold(r, f64::max).min(ahead(l.a).max(ahead(l.b)));
            let mut at = [m[0] + v[0] * far, m[1] + v[1] * far];
            // Right on the conductor.
            let across = usize::from(v[0] != 0.0);
            at[across] = (l.a[across] + l.b[across]) / 2.0;
            Pin { at: at.map(r3), wire: Some(*n), dir: Some(*dir) }
        }).collect();
        Some((k, pins))
    }).collect()
}

struct Reach {
    graphics: Vec<Stretch>,
    frame: Rect,
    /// Without the legs: conductors ending in it come from inside.
    body: Rect,
}

/// How far before the end of a conductor the graphics lie, met squarely or in line.
fn gap_before(p: Point, d: Point, graphics: &[Stretch]) -> Option<f64> {
    let out = [-d[0], -d[1]];
    let along = |q: Point| (q[0] - p[0]) * out[0] + (q[1] - p[1]) * out[1];
    let hits = graphics.iter().filter_map(|&(a, b)| {
        let v = [b[0] - a[0], b[1] - a[1]];
        let long = v[0].hypot(v[1]);
        if long < 1e-9 {
            return None;
        }
        let across = (v[0] * d[1] - v[1] * d[0]).abs() / long;
        let (ta, tb) = (along(a), along(b));
        if across >= 0.999 {
            let t = (ta + tb) / 2.0;
            (from_line([p[0] + t * out[0], p[1] + t * out[1]], a, b) <= SKEW).then_some(t)
        } else if across <= 0.05 {
            let aside = ((a[0] - p[0]) * out[1] - (a[1] - p[1]) * out[0]).abs();
            (aside <= SKEW && (ta - tb).abs() > REACH).then_some(ta.min(tb))
        } else {
            None
        }
    });
    hits.filter(|t| *t > REACH && *t <= SEARCH).min_by(f64::total_cmp)
}

/// Joins loose ends with a symbol straight ahead over a small, empty gap, when only one is there.
fn over_gaps(w: &Wiring, ends: &[End], reach: &[Reach], groups: &mut [Group]) {
    let key = |p: Point| ((p[0] * 100.0).round() as i64, (p[1] * 100.0).round() as i64);
    let mut done: HashSet<_> = groups.iter().flat_map(|g| &g.pins).map(|p| key(p.at)).collect();
    let lines: Vec<Stretch> = reach.iter().flat_map(|r| r.graphics.iter().copied()).chain(w.wires.iter().map(|l| (l.a, l.b))).collect();
    let own = lines.len() - w.wires.len();
    for e in ends {
        let (p, d) = (e.at, e.dir.vector());
        if done.contains(&key(p)) {
            continue;
        }
        let hits: Vec<(f64, usize)> = reach.iter().enumerate().filter(|(_, r)| holds(r.frame, p, SEARCH) && !holds(r.body, p, -SKEW)).filter_map(|(k, r)| gap_before(p, d, &r.graphics).map(|t| (t, k))).collect();
        let [(t, k)] = hits[..] else { continue };
        if reach[k].graphics.iter().any(|(a, b)| from_line(p, *a, *b) <= REACH) {
            continue;
        }
        let on = |t: f64| [p[0] - d[0] * t, p[1] - d[1] * t];
        let (q0, q1) = (on(TOUCH), on(TOUCH.max(t - 2.0 * TOUCH)));
        if lines.iter().enumerate().any(|(i, (a, b))| i != own + e.wire && between(q0, q1, *a, *b) <= TOUCH) {
            continue;
        }
        groups[k].pins.push(Pin { at: p, wire: Some(e.wire), dir: Some(e.dir) });
        done.insert(key(p));
    }
}

/// The blade of a contact: from its free tip to where it is held, along `axis` more than across.
struct Blade {
    group: usize,
    tip: Point,
    root: Point,
    axis: usize,
    /// Which way its root lies from the tip on this axis, 1 or -1.
    way: f64,
    /// The conductor at the root, where the blade is all there is of the contact.
    foot: Option<End>,
}

/// What meets a blade from the side between its ends is no connection when it is dashed or as short as a dash: a piece of
/// the line that moves the blade, which runs along the other axis than `k`.
fn is_linkage(w: &Wiring, p: &Pin, root: Point, tip: Point, k: usize) -> bool {
    let (Some(wire), Some(dir)) = (p.wire, p.dir) else { return false };
    let (l, way) = (&w.wires[wire], (root[k] - tip[k]).signum());
    let between = (p.at[k] - tip[k]) * way > REACH && (root[k] - p.at[k]) * way > REACH;
    // A conductor may end in a short piece as well: then more than this line belongs to its net.
    let straight = |o: &wires::Wire| [o.a, o.b].iter().all(|q| (q[k] - p.at[k]).abs() <= TOUCH);
    let alone = w.wires.iter().zip(&w.net_of).all(|(o, n)| *n != w.net_of[wire] || straight(o));
    between && alone && dir.vector()[k] == 0.0 && (l.dashed || dist(l.a, l.b) <= SIDE_DASH)
}

/// The slanted lines of symbols with a free tip whose other end goes on to a connection of the symbol in line. A contact
/// may be drawn as its blade alone, or with a dash of its linkage: then the only conductor that ends at the root goes on
/// from it in line, away from the tip. Where a line goes on from the root into a body, the connection may be farther down in
/// line, and the blade a symbol of its own within the frame of the one with the body.
fn blades(w: &Wiring, page: &Page, groups: &[Group], ends: &[End]) -> Vec<Blade> {
    let mut out = Vec::new();
    // The line goes on from this point along the axis `k`.
    let goes_on = |p: Point, k: usize, way: f64| {
        let from = |a: Point, b: Point| dist(a, p) <= TOUCH && (b[1 - k] - a[1 - k]).abs() <= SKEW && (b[k] - a[k]) * way > TOUCH;
        page.paths.iter().filter(|p| p.fill.is_none()).flat_map(|p| p.segments.iter().filter_map(is_line)).any(|(a, b)| from(a, b) || from(b, a))
    };
    for (group, g) in groups.iter().enumerate().filter(|(_, g)| size(g.frame) <= SYMBOL_SIZE) {
        let lines: Vec<Stretch> = g.paths.iter().map(|i| &page.paths[*i]).filter(|p| p.fill.is_none()).flat_map(|p| p.segments.iter().filter_map(is_line)).collect();
        for (n, &(a, b)) in lines.iter().enumerate().filter(|(_, l)| axis(**l).is_none() && BLADE_LONG.contains(&dist(l.0, l.1))) {
            for (root, tip) in [(a, b), (b, a)] {
                let k = usize::from((root[1] - tip[1]).abs() > (root[0] - tip[0]).abs());
                let way = (root[k] - tip[k]).signum();
                let in_line = |g: &Group, far: f64| g.pins.iter().any(|p| (p.at[1 - k] - root[1 - k]).abs() <= TOUCH && (-TOUCH..=far).contains(&((p.at[k] - root[k]) * way)));
                let held = in_line(g, *LEG.end()) || in_line(g, BLADE_HELD) && goes_on(root, k, way);
                let free = |p: Point| lines.iter().enumerate().all(|(m, l)| m == n || from_line(p, l.0, l.1) > TOUCH);
                let foot = || {
                    let mut at = ends.iter().filter(|e| dist(e.at, root) <= TOUCH);
                    let (Some(e), None) = (at.next(), at.next()) else { return None };
                    let edge = if way > 0.0 { g.frame[k + 2] } else { g.frame[k] };
                    let taken = groups.iter().flat_map(|g| &g.pins).any(|p| dist(p.at, e.at) <= REACH);
                    (e.dir.vector()[k] * way > 0.0 && (root[k] - edge).abs() <= TOUCH && free(root) && !taken).then_some(*e)
                };
                let foot = if g.pins.iter().all(|p| is_linkage(w, p, root, tip, k)) { foot() } else { None };
                if (held || foot.is_some()) && free(tip) {
                    out.push(Blade { group, tip, root, axis: k, way, foot });
                } else if g.pins.is_empty() && free(tip) {
                    let body = |(n, o): &(usize, &Group)| *n != group && size(o.frame) <= SYMBOL_SIZE && within(g.frame, o.frame, TOUCH) && in_line(o, BLADE_HELD);
                    let mut around = groups.iter().enumerate().filter(body);
                    if let (Some((group, _)), None) = (around.next(), around.next()) {
                        if goes_on(root, k, way) {
                            out.push(Blade { group, tip, root, axis: k, way, foot: None });
                        }
                    }
                }
            }
        }
    }
    out
}

/// The ends of conductors with a short bar across, as a load break switch has it: the bar ends free on both sides.
fn ends_with_bars(w: &Wiring) -> Vec<End> {
    let free = |p: Point| w.ends.iter().any(|e| dist(e.at, p) <= TOUCH);
    let mut out = Vec::new();
    for n in w.nodes.iter().filter(|n| n.kind != NodeKind::Dot) {
        let from_here = |k: usize| {
            let l = &w.wires[k];
            let far = if dist(l.a, n.at) < dist(l.b, n.at) { l.b } else { l.a };
            (far, [far[0] - n.at[0], far[1] - n.at[1]])
        };
        for &k in &n.wires {
            let (_, d) = from_here(k);
            let m = usize::from(d[1].abs() > d[0].abs());
            let same = |j: usize| shape(&w.wires[j]) == shape(&w.wires[k]);
            let bar: Vec<(Point, Point)> = n.wires.iter().filter(|j| !same(**j)).map(|j| from_here(*j)).collect();
            let [(p, u), (q, v)] = bar[..] else { continue };
            let half = |v: Point| v[m].abs() <= SKEW && v[1 - m].abs() <= END_BAR;
            if d[m].abs() > END_BAR && half(u) && half(v) && (u[1 - m] + v[1 - m]).abs() <= 2.0 * SKEW && free(p) && free(q) {
                let dir = match (m, d[m] > 0.0) {
                    (0, true) => Dir::Right,
                    (0, false) => Dir::Left,
                    (_, true) => Dir::Down,
                    (_, false) => Dir::Up,
                };
                out.push(End { wire: k, at: n.at, dir });
                break;
            }
        }
    }
    out
}

/// The conductors at the foot of blades without a leg that rest on a bar across. The conductor of the fixed side ends at the
/// bar in line with the foot; the other one begins at the foot and goes on in the same line, away from the bar.
fn feet_at_bars(w: &Wiring, ends: &[End], page: &Page, groups: &[Group]) -> Vec<(usize, End)> {
    let mut out = Vec::new();
    for (n, g) in groups.iter().enumerate() {
        let [Pin { at: p, wire: Some(fixed), .. }] = g.pins[..] else { continue };
        let lines: Vec<Stretch> = g.paths.iter().map(|i| &page.paths[*i]).filter(|p| p.fill.is_none()).flat_map(|p| p.segments.iter().filter_map(is_line)).collect();
        let mut slants = lines.iter().filter(|l| axis(**l).is_none());
        let (Some(&(a, b)), None) = (slants.next(), slants.next()) else { continue };
        if !(*BLADE_LONG.start()..=BLADE_BARRED).contains(&dist(a, b)) {
            continue;
        }
        for (root, tip) in [(a, b), (b, a)] {
            let k = usize::from((root[1] - tip[1]).abs() > (root[0] - tip[0]).abs());
            let way = (root[k] - tip[k]).signum();
            let rests = lines.iter().any(|l| axis(*l) == Some(1 - k) && from_line(p, l.0, l.1) <= TOUCH && between(l.0, l.1, a, b) <= SKEW);
            let in_line = (p[1 - k] - root[1 - k]).abs() <= TOUCH && (BLADE_TIP..=BLADE_BARRED).contains(&((root[k] - p[k]) * way));
            let held = lines.iter().any(|l| *l != (a, b) && from_line(root, l.0, l.1) <= TOUCH);
            let taken = groups.iter().flat_map(|g| &g.pins).any(|q| dist(q.at, root) <= REACH);
            let mut at = ends.iter().filter(|e| dist(e.at, root) <= TOUCH);
            let (Some(e), None) = (at.next(), at.next()) else { continue };
            if rests && in_line && !held && !taken && e.dir.vector()[k] * way > 0.0 && w.net_of[e.wire] != w.net_of[fixed] {
                out.push((n, *e));
            }
        }
    }
    out
}

/// The conductors at the throw of a changeover contact its blade does not rest at, where this throw is no part of the
/// symbol. The blade meets a hook of the other throw; the conductor ends in one as long that faces it at the same height
/// and turns off the same way, away from the root of the blade, which is between the corners of the two.
fn other_throws(w: &Wiring, ends: &[End], page: &Page, groups: &[Group]) -> Vec<(usize, End)> {
    let mut slants: Vec<(usize, Point, Point)> = Vec::new();
    for (n, g) in groups.iter().enumerate().filter(|(_, g)| !g.pins.is_empty() && size(g.frame) <= SYMBOL_SIZE) {
        let lines = g.paths.iter().map(|i| &page.paths[*i]).filter(|p| p.fill.is_none()).flat_map(|p| p.segments.iter().filter_map(is_line));
        let long = lines.filter(|l| axis(*l).is_none() && (*BLADE_LONG.start()..=THROW_BLADE).contains(&dist(l.0, l.1)));
        slants.extend(long.flat_map(|(a, b)| [(n, a, b), (n, b, a)]));
    }
    if slants.is_empty() {
        return Vec::new();
    }
    let lines: Vec<Stretch> = page.paths.iter().filter(|p| p.fill.is_none()).flat_map(|p| p.segments.iter().filter_map(is_line)).collect();
    let cells = Cells::new(lines.iter().copied());
    let mut out = Vec::new();
    for e in ends {
        let (p, d, l) = (e.at, e.dir.vector(), &w.wires[e.wire]);
        let corner = if dist(l.a, p) < dist(l.b, p) { l.b } else { l.a };
        let hook = dist(corner, p);
        if !THROW_HOOK.contains(&hook) || groups.iter().flat_map(|g| &g.pins).any(|q| dist(q.at, p) <= REACH) {
            continue;
        }
        // Along the hook and across it, and which way the conductor turns off at its corner.
        let m = usize::from(d[0] == 0.0);
        let q = 1 - m;
        let net: Vec<&wires::Wire> = w.wires.iter().zip(&w.net_of).filter(|(_, n)| **n == w.net_of[e.wire]).map(|o| o.0).collect();
        let turns: Vec<f64> = net.iter().filter(|o| shape(o) != shape(l)).filter_map(|o| if dist(o.a, corner) <= TOUCH { Some(o.b) } else { (dist(o.b, corner) <= TOUCH).then_some(o.a) }).map(|far| if (far[m] - corner[m]).abs() <= SKEW { (far[q] - corner[q]).signum() } else { 0.0 }).collect();
        let Some(turn) = turns.first().copied().filter(|t| *t != 0.0 && turns.iter().all(|o| o == t)) else { continue };
        // The hook of a throw that leads nowhere is no conductor.
        if !net.iter().any(|o| dist(o.a, o.b) > *LEG.end()) {
            continue;
        }
        let ahead = |from: Point, to: Point| (to[m] - from[m]) * d[m];
        let mut before = p;
        before[m] -= d[m] * (THROW_GAP.start() + THROW_GAP.end()) / 2.0;
        let mut hit: BTreeSet<usize> = BTreeSet::new();
        for (a, b) in cells.at(before).map(|k| lines[k]) {
            let (inner, outer) = if ahead(a, b) > 0.0 { (b, a) } else { (a, b) };
            let level = [a, b].iter().all(|o| (o[q] - p[q]).abs() <= TOUCH);
            if !level || (dist(a, b) - hook).abs() > TOUCH || !THROW_GAP.contains(&ahead(inner, p)) {
                continue;
            }
            let turned = |(s, t): (Point, Point)| dist(s, outer) <= TOUCH && (t[m] - outer[m]).abs() <= SKEW && (t[q] - outer[q]) * turn > TOUCH;
            if !cells.at(outer).map(|k| lines[k]).any(|(s, t)| turned((s, t)) || turned((t, s))) {
                continue;
            }
            hit.extend(slants.iter().filter(|(_, root, tip)| {
                let between_corners = ahead(outer, *root) >= -TOUCH && ahead(*root, corner) >= -TOUCH;
                between_corners && (root[q] - p[q]) * turn < -BLADE_TIP && between(inner, outer, *root, *tip) <= REACH
            }).map(|s| s.0));
        }
        let own = |g: usize| groups[g].pins.iter().any(|o| o.wire.is_some_and(|k| w.net_of[k] == w.net_of[e.wire]));
        if let (Some(g), None) = (hit.pop_first(), hit.pop_first()) {
            if !own(g) {
                out.push((g, *e));
            }
        }
    }
    out
}

/// Terminals that stand on a busbar: a small circle with its middle on the conductor and a short line of its own along it,
/// and a leg away from it to another conductor. The connection with the one it stands on, which goes on to both sides.
fn on_bars(page: &Page, d: &Drawing) -> Vec<(usize, Pin)> {
    let w = &d.wiring;
    d.groups.iter().enumerate().filter_map(|(n, g)| {
        let [Pin { at, wire: Some(own), .. }] = g.pins[..] else { return None };
        if g.mark || g.paths.iter().any(|i| page.paths[*i].fill.is_some()) {
            return None;
        }
        let (round, rest): (Vec<usize>, Vec<usize>) = g.paths.iter().copied().partition(|i| circle(&page.paths[*i]).is_some());
        let [round] = round[..] else { return None };
        let (m, r) = circle(&page.paths[round]).filter(|c| (TERMINAL_RADIUS..=BAR_CIRCLE).contains(&c.1))?;
        let rest: Vec<Stretch> = rest.iter().map(|i| only_line(&page.paths[*i])).collect::<Option<_>>()?;
        // Along the leg, and how far a point is on its side of the conductor.
        let k = usize::from((at[1] - m[1]).abs() > (at[0] - m[0]).abs());
        let side = |p: Point| (p[k] - m[k]) * (at[k] - m[k]).signum();
        let is_leg = |l: &Stretch| [l.0, l.1].iter().all(|p| (p[1 - k] - m[1 - k]).abs() <= MIDDLE && side(*p) >= r - TOUCH);
        let is_along = |l: &Stretch| [l.0, l.1].iter().all(|p| (p[k] - m[k]).abs() <= MIDDLE) && from_line(m, l.0, l.1) <= MIDDLE;
        let leg = rest.iter().filter(|l| is_leg(l)).any(|l| side(l.0).min(side(l.1)) <= r + TOUCH && from_line(at, l.0, l.1) <= TOUCH);
        if !leg || !rest.iter().any(is_along) || !rest.iter().all(|l| is_leg(l) || is_along(l)) {
            return None;
        }
        let over: Vec<usize> = (0..w.wires.len()).filter(|i| from_line(m, w.wires[*i].a, w.wires[*i].b) <= MIDDLE).collect();
        let bar = w.net_of[*over.first()?];
        if bar == w.net_of[own] || !w.nets[bar].real || over.iter().any(|i| w.net_of[*i] != bar || !is_along(&(w.wires[*i].a, w.wires[*i].b))) {
            return None;
        }
        let on: Vec<f64> = over.iter().flat_map(|i| [w.wires[*i].a, w.wires[*i].b]).map(|p| p[1 - k] - m[1 - k]).collect();
        if !(on.iter().any(|v| *v > r + REACH) && on.iter().any(|v| *v < -r - REACH)) {
            return None;
        }
        let l = &w.wires[over[0]];
        let mut at = m;
        at[k] = (l.a[k] + l.b[k]) / 2.0;
        Some((n, Pin { at: at.map(r3), wire: Some(over[0]), dir: None }))
    }).collect()
}

/// A contact without a connection so far whose two conductors are drawn on through it, each up to the leg on its far side:
/// both lie over each other there and are not joined. Each has its connection where it ends.
fn under_contacts(page: &Page, d: &Drawing) -> Vec<(usize, Pin)> {
    let w = &d.wiring;
    d.groups.iter().enumerate().filter(|(_, g)| g.pins.is_empty() && !g.mark && size(g.frame) <= SYMBOL_SIZE).filter_map(|(n, g)| {
        let lines = || g.paths.iter().flat_map(|i| &page.paths[*i].segments).filter_map(is_line);
        if !lines().any(|l| axis(l).is_none() && BLADE_LONG.contains(&dist(l.0, l.1))) {
            return None;
        }
        (0..2).find_map(|k| {
            // The outer ends of its legs, both on one line.
            let tip = |edge: f64| lines().filter(|l| axis(*l) == Some(k)).flat_map(|(a, b)| [a, b]).find(|p| (p[k] - edge).abs() <= TOUCH);
            let (a, b) = (tip(g.frame[k])?, tip(g.frame[k + 2])?);
            if (a[1 - k] - b[1 - k]).abs() > SKEW || b[k] - a[k] < BLADE_LONG.start() + LEAST_ON {
                return None;
            }
            // How far each net goes on this line.
            let mut runs: BTreeMap<usize, (f64, f64)> = BTreeMap::new();
            for (i, l) in w.wires.iter().enumerate().filter(|(i, l)| w.nets[w.net_of[*i]].real && axis((l.a, l.b)) == Some(k) && (l.a[1 - k] - a[1 - k]).abs() <= SKEW) {
                let (from, to) = (l.a[k].min(l.b[k]), l.a[k].max(l.b[k]));
                if from <= b[k] + REACH && to >= a[k] - REACH {
                    let run = runs.entry(w.net_of[i]).or_insert((from, to));
                    *run = (run.0.min(from), run.1.max(to));
                }
            }
            let mut pins = Vec::new();
            for (net, (from, to)) in &runs {
                let at = if (to - b[k]).abs() <= REACH && *from < a[k] - REACH { *to } else if (from - a[k]).abs() <= REACH && *to > b[k] + REACH { *from } else { return None };
                let mut p = a;
                p[k] = at;
                let wire = w.nets[*net].wires.iter().copied().find(|i| dist(w.wires[*i].a, p).min(dist(w.wires[*i].b, p)) <= TOUCH)?;
                pins.push(Pin { at: p.map(r3), wire: Some(wire), dir: None });
            }
            (pins.len() == 2 && dist(pins[0].at, pins[1].at) > LEADS_APART).then(|| pins.into_iter().map(|p| (n, p)).collect::<Vec<_>>())
        })
    }).flatten().collect()
}

/// How exactly the leg of a device ends on a conductor that runs past it.
const ON_RAIL: f64 = 0.02;

/// Devices that hang on a conductor which runs past them, as breakers on the rail before them or a motor between two
/// conductors: a leg amid one side of the symbol ends squarely right on the conductor, no other line of the symbol reaches it,
/// and nothing goes on beyond it. Only of a device that is connected with another net besides, and only of a solid line that
/// other connections are at.
fn on_rails(page: &Page, d: &Drawing) -> Vec<(usize, Pin)> {
    let w = &d.wiring;
    let solid = |p: &&Path| p.fill.is_none() && p.stroke.as_ref().is_some_and(|s| s.dash.is_empty());
    let mut out = Vec::new();
    // An outline or a link is no conductor: these are dashed, or nothing else ends at them.
    let used: HashSet<usize> = d.groups.iter().filter(|g| !g.mark).flat_map(|g| &g.pins).filter_map(|p| p.wire).chain(d.interruptions.iter().filter_map(|i| w.nets[i.net].wires.first().copied())).map(|k| w.net_of[k]).collect();
    let plain = |i: usize| !w.wires[i].dashed && used.contains(&w.net_of[i]) && w.wires[i].paths.iter().all(|k| solid(&&page.paths[*k]));
    let real: Vec<usize> = (0..w.wires.len()).filter(|i| w.nets[w.net_of[*i]].real && !w.wires[*i].graphic && plain(*i)).collect();
    let rails = Cells::new(real.iter().map(|i| (w.wires[*i].a, w.wires[*i].b)));
    let drawn: Vec<(usize, Stretch)> = page.paths.iter().enumerate().filter(|(_, p)| solid(p)).flat_map(|(i, p)| p.segments.iter().filter_map(is_line).map(move |l| (i, l))).collect();
    let around = Cells::new(drawn.iter().map(|l| l.1));
    for (n, g) in d.groups.iter().enumerate().filter(|(_, g)| !g.mark && g.pins.len() < 2 && g.paths.len() > 1 && size(g.frame) <= SYMBOL_SIZE) {
        // The leg of a terminal is as often open.
        if terminals::is_circle(page, g) || g.paths.iter().any(|i| crate::contacts::is_earth(&page.paths[*i])) {
            continue;
        }
        let lines = each_once(g.paths.iter().map(|i| &page.paths[*i]).filter(solid).flat_map(all_stretches).collect());
        let mut found: Vec<(Pin, usize)> = Vec::new();
        for (m, l) in lines.iter().enumerate().filter(|(_, l)| LEADS.contains(&dist(l.0, l.1))) {
            let Some(k) = axis(*l) else { continue };
            for (end, from) in [(l.0, l.1), (l.1, l.0)] {
                let way = (end[k] - from[k]).signum();
                let edge = if way > 0.0 { g.frame[k + 2] } else { g.frame[k] };
                let alone = lines.iter().enumerate().all(|(o, l)| o == m || [l.0, l.1].iter().all(|p| (p[k] - end[k]).abs() > TOUCH));
                let amid = g.frame[1 - k] + TOUCH < end[1 - k] && end[1 - k] < g.frame[3 - k] - TOUCH;
                // It leads to the body of the device, other than a bar of an earth.
                let body = || g.paths.iter().flat_map(|i| &page.paths[*i].segments).any(|s| {
                    let r = s.bounds();
                    holds(r, from, TOUCH) && r[3 - k] - r[1 - k] > TOUCH
                });
                if !alone || !amid || !body() || (end[k] - edge).abs() > TOUCH || g.pins.iter().any(|p| dist(p.at, end) <= SEARCH) {
                    continue;
                }
                let here: BTreeSet<usize> = rails.at(end).map(|r| real[r]).filter(|i| from_line(end, w.wires[*i].a, w.wires[*i].b) <= ON_RAIL).collect();
                let nets: BTreeSet<usize> = here.iter().map(|i| w.net_of[*i]).collect();
                let across = here.iter().all(|i| axis((w.wires[*i].a, w.wires[*i].b)) == Some(1 - k));
                let Some(net) = nets.first().copied().filter(|_| nets.len() == 1 && across) else { continue };
                let to = |side: f64| here.iter().flat_map(|i| [w.wires[*i].a, w.wires[*i].b]).any(|p| (p[1 - k] - end[1 - k]) * side > REACH);
                // A line that goes on beyond, or the leg of another symbol there.
                let on = |(a, b): Stretch| axis((a, b)) == Some(k) && from_line(end, a, b) <= TOUCH && [a, b].iter().any(|p| (p[k] - end[k]) * way > REACH);
                let beyond = around.at(end).map(|s| drawn[s]).any(|(i, l)| !g.paths.contains(&i) && on(l));
                if to(1.0) && to(-1.0) && !beyond {
                    let wire = here.iter().next().copied();
                    found.push((Pin { at: end.map(r3), wire, dir: None }, net));
                }
            }
        }
        let own = g.pins.iter().filter_map(|p| p.wire).map(|i| w.net_of[i]).filter(|n| w.nets[*n].real);
        let nets: BTreeSet<usize> = own.chain(found.iter().map(|f| f.1)).collect();
        if nets.len() == 2 && g.pins.len() + found.len() == 2 {
            out.extend(found.into_iter().map(|f| (n, f.0)));
        }
    }
    out
}

/// Connections of a device at its dashed outline that a conductor runs over on its way into the device: a short line of its
/// own from the outline outwards, as long as another one the device has and drawn with that one. The connection is at its
/// outer end, unless there is one on the line already.
fn run_over_legs(page: &Page, d: &Drawing) -> Vec<(usize, Pin)> {
    let w = &d.wiring;
    let mut out = Vec::new();
    for (n, g) in d.groups.iter().enumerate().filter(|g| !g.1.mark) {
        let dashed = |p: &Path| p.fill.is_none() && p.stroke.as_ref().is_some_and(|s| !s.dash.is_empty());
        let Some(r) = g.paths.iter().map(|i| &page.paths[*i]).filter(|p| dashed(p)).find_map(wires::rectangle) else { continue };
        // How long a line from the outline outwards is, and its outer end.
        let outwards = |i: usize| {
            let p = &page.paths[i];
            let (a, b) = only_line(p).filter(|_| p.fill.is_none() && !dashed(p))?;
            let k = axis((a, b))?;
            let way = |from: Point, to: Point| {
                let side = if to[k] < from[k] { r[k] } else { r[k + 2] };
                (from[k] - side).abs() <= TOUCH && r[1 - k] + TOUCH < from[1 - k] && from[1 - k] < r[3 - k] - TOUCH && !(r[k] < to[k] && to[k] < r[k + 2])
            };
            let end = if way(a, b) { b } else if way(b, a) { a } else { return None };
            Some((dist(a, b), end))
        };
        let own: Vec<(f64, usize)> = g.paths.iter().filter_map(|i| Some((outwards(*i)?.0, page.paths[*i].z))).collect();
        if own.is_empty() {
            continue;
        }
        for (k, l) in w.wires.iter().enumerate() {
            let [i] = l.paths[..] else { continue };
            let Some((long, at)) = outwards(i).filter(|_| w.nets[w.net_of[k]].real) else { continue };
            let like = own.iter().any(|(o, z)| (o - long).abs() <= TOUCH && page.paths[i].z.abs_diff(*z) <= ORDER);
            if like && !d.groups.iter().flat_map(|g| &g.pins).any(|p| from_line(p.at, l.a, l.b) <= REACH) {
                out.push((n, Pin { at: at.map(r3), wire: Some(k), dir: None }));
            }
        }
    }
    out
}

/// Conductors that end at the open side of a contact, where a gap or the tip of its blade is and no line of the symbol:
/// the blade leads away from the other side of the gap. The connection is added to the only symbol with such a blade. A
/// blade alone is a contact when conductors of two nets end at it, one at each side. Gives the conductors at those.
fn at_blades(w: &Wiring, ends: &[End], page: &Page, groups: &mut [Group]) -> HashSet<usize> {
    let mut alone = HashSet::new();
    for (g, e) in feet_at_bars(w, ends, page, groups) {
        alone.extend(groups[g].pins.iter().filter_map(|p| p.wire).chain([e.wire]));
        groups[g].pins.push(Pin { at: e.at, wire: Some(e.wire), dir: Some(e.dir) });
    }
    for (g, e) in other_throws(w, ends, page, groups) {
        alone.insert(e.wire);
        groups[g].pins.push(Pin { at: e.at, wire: Some(e.wire), dir: Some(e.dir) });
    }
    let blades = blades(w, page, groups, ends);
    if blades.is_empty() {
        return alone;
    }
    let bars = ends_with_bars(w);
    let mut by_end: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (k, l) in w.wires.iter().enumerate() {
        by_end.entry(wires::cell(l.a)).or_default().push(k);
        by_end.entry(wires::cell(l.b)).or_default().push(k);
    }
    let mut found: Vec<(usize, End)> = Vec::new();
    // By the blade, for those alone.
    let mut sides: BTreeMap<usize, Vec<End>> = BTreeMap::new();
    for (e, loose) in ends.iter().map(|e| (e, true)).chain(bars.iter().map(|e| (e, false))) {
        let (p, d) = (e.at, e.dir.vector());
        let there: Vec<&Group> = groups.iter().filter(|g| holds(g.frame, p, SEARCH) && g.pins.iter().any(|q| dist(q.at, p) <= REACH)).collect();
        // The half circle of a contactor at the fixed side of its contact is no device of its own.
        let marked = !there.is_empty() && there.iter().all(|g| matches!(g.paths[..], [i] if circle(&page.paths[i]).is_none() && round_body(&page.paths[i]).is_some_and(|c| c.1 <= CUP_MARK)));
        if !there.is_empty() && !marked {
            continue;
        }
        // Along the conductor, across it, and which way it ends.
        let m = usize::from(d[0] == 0.0);
        let (q, s) = (1 - m, -d[m]);
        let l = &w.wires[e.wire];
        let start = if dist(l.a, p) < dist(l.b, p) { l.b } else { l.a };
        // Where the conductor comes from when its last short piece turns off: 1 or -1.
        let turn = || {
            let sides: Vec<f64> = wires::around(wires::cell(start)).filter_map(|c| by_end.get(&c)).flatten().map(|k| &w.wires[*k]).filter(|o| shape(o) != shape(l)).filter_map(|o| if dist(o.a, start) <= TOUCH { Some(o.b) } else if dist(o.b, start) <= TOUCH { Some(o.a) } else { None }).map(|far| if (far[m] - start[m]).abs() <= SKEW { (far[q] - start[q]).signum() } else { 0.0 }).collect();
            sides.first().copied().filter(|t| *t != 0.0 && sides.iter().all(|o| o == t))
        };
        let from = if loose && dist(start, p) <= *LEG.end() { turn() } else { None };
        let fits = |b: &Blade| {
            if b.foot.is_some_and(|f| w.net_of[f.wire] == w.net_of[e.wire]) {
                return false;
            }
            let (across, along) = ((b.tip[q] - p[q]).abs(), (b.tip[m] - p[m]) * s);
            if b.axis == m {
                // Straight towards the root over the gap, or right to the tip.
                let gap = (b.root[q] - p[q]).abs() <= TOUCH && along.abs() <= BLADE_TIP && (SKEW..=BLADE).contains(&across);
                return b.way == s && (gap || loose && b.foot.is_none() && dist(b.tip, p) <= BLADE_NEAR);
            }
            // The conductor comes from the side away from the root and turns to the blade.
            if from != Some(-b.way) {
                return false;
            }
            let throw = across <= TOUCH && (TOUCH..=THROW).contains(&along) && dist(start, p) <= HOOK;
            let closed = (b.root[m] - start[m]).abs() <= TOUCH && between(start, p, b.root, b.tip) <= REACH && from_line(b.tip, start, p) <= END_BAR && (b.root[q] - start[q]) * b.way > BLADE_TIP;
            // A changeover at rest: its blade goes on over the end of the fixed contact beside, and the one in line with
            // the root is open. Two conductors end at its root and there.
            let aside = || {
                let (long, short) = ((b.root[m] - start[m]) * (p[m] - start[m]).signum(), dist(start, p));
                let in_line = groups[b.group].pins.iter().filter(|o| (o.at[m] - b.root[m]).abs() <= TOUCH).count() == 2;
                in_line && short <= HOOK && long > short + TOUCH && between(start, p, b.root, b.tip) <= TOUCH && from_line(b.tip, start, p) <= END_BAR
            };
            throw || closed || aside()
        };
        let hit: Vec<usize> = (0..blades.len()).filter(|k| (!marked || blades[*k].foot.is_some() && blades[*k].axis == m) && fits(&blades[*k])).collect();
        if hit.iter().any(|k| blades[*k].foot.is_some()) {
            if let [k] = hit[..] {
                sides.entry(k).or_default().push(*e);
            }
            continue;
        }
        let hit: BTreeSet<usize> = hit.into_iter().map(|k| blades[k].group).collect();
        if hit.len() == 1 {
            found.extend(hit.into_iter().map(|g| (g, *e)));
        }
    }
    for (k, at) in sides {
        let ([open], Some(foot)) = (&at[..], blades[k].foot) else { continue };
        // The dashes of the linkage before and after the blade move it, they are connected with nothing.
        let b = &blades[k];
        groups[b.group].pins.retain(|p| !is_linkage(w, p, b.root, b.tip, b.axis));
        for e in [&foot, open] {
            groups[blades[k].group].pins.push(Pin { at: e.at, wire: Some(e.wire), dir: Some(e.dir) });
            alone.insert(e.wire);
        }
    }
    for (g, e) in found {
        if !groups[g].pins.iter().any(|q| dist(q.at, e.at) <= REACH) {
            groups[g].pins.push(Pin { at: e.at, wire: Some(e.wire), dir: Some(e.dir) });
        }
    }
    alone
}

/// An end at two symbols, one a pin in a plug box or a device within the other, belongs to the inner one alone:
/// otherwise the device and the pin would be connected.
fn inner_first(groups: &mut [Group], plugs: &[Rect]) {
    let key = |p: &Pin| ((p.at[0] * 100.0).round() as i64, (p.at[1] * 100.0).round() as i64, p.wire);
    let mut at: BTreeMap<_, Vec<usize>> = BTreeMap::new();
    for (g, group) in groups.iter().enumerate() {
        for p in group.pins.iter().filter(|p| p.dir.is_some()) {
            at.entry(key(p)).or_default().push(g);
        }
    }
    let mut gone = HashSet::new();
    for (k, gs) in at {
        for i in gs.iter().map(|g| groups[*g].frame).filter(|r| plugs.iter().any(|s| within(*r, *s, 0.3))) {
            gone.extend(gs.iter().filter(|g| within(i, groups[**g].frame, 0.0) && area(i) < area(groups[**g].frame)).map(|g| (*g, k)));
        }
    }
    for (g, group) in groups.iter_mut().enumerate() {
        group.pins.retain(|p| p.dir.is_none() || !gone.contains(&(g, key(p))));
    }
}

/// A conductor that leads over the edge of a box to a part in it is not connected with the edge.
fn not_at_the_edge(groups: &mut [Group], boxes: &[Rect], w: &Wiring) {
    let net = |p: &Pin| p.wire.map(|k| w.net_of[k]);
    for b in boxes {
        let inner: Vec<(Point, usize)> = groups.iter().filter(|g| within(g.frame, *b, 0.3) && area(g.frame) < area(*b) / 2.0).flat_map(|g| &g.pins).filter_map(|p| Some((p.at, net(p)?))).collect();
        for g in groups.iter_mut().filter(|g| within(*b, g.frame, 0.3) && within(g.frame, *b, 0.3)) {
            g.pins.retain(|p| !inner.iter().any(|(at, n)| net(p) == Some(*n) && dist(p.at, *at) <= *LEG.end()));
        }
    }
}

/// The bar across the end of a conductor that goes on elsewhere, millimetres.
const CROSS_BAR: std::ops::RangeInclusive<f64> = 1.5..=5.0;

/// How far the heading of several conductors side by side is from their ends.
const HEADING: f64 = 8.0;
/// Short bars across the end of a conductor with a reference beyond them: an arrow drawn another way. Nothing else is at
/// them. Each with its middle, where the conductor ends.
fn end_bars(page: &Page) -> BTreeMap<usize, Point> {
    let lines = labels::lines(&page.texts);
    let plain = |p: &Path| p.fill.is_none() && p.stroke.as_ref().is_some_and(|s| s.dash.is_empty());
    let frames: Vec<Option<Rect>> = page.paths.iter().map(Path::bounds).collect();
    let bars = page.paths.iter().enumerate().filter_map(|(i, p)| {
        let (a, b) = only_line(p).filter(|l| plain(p) && CROSS_BAR.contains(&dist(l.0, l.1)))?;
        let k = axis((a, b))?;
        let c = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
        let text = |away: f64| {
            let mut dir = [0.0, 0.0];
            dir[1 - k] = away;
            labels::beyond_bar(c, &lines, &page.texts, dir).map(|_| dir)
        };
        let dir = text(1.0).or_else(|| text(-1.0))?;
        let near = |r: Rect| (0..2).all(|k| r[k] - TOUCH <= a[k].max(b[k]) && a[k].min(b[k]) <= r[k + 2] + TOUCH);
        let mut ends = 0;
        for (_, o) in page.paths.iter().enumerate().filter(|(j, _)| *j != i && frames[*j].is_some_and(near)) {
            for (u, v) in all_stretches(o) {
                if between(a, b, u, v) > TOUCH {
                    continue;
                }
                let into = |u: Point, v: Point| dist(u, c) <= TOUCH && (v[1 - k] - c[1 - k]) * dir[1 - k] > TOUCH && (v[k] - c[k]).abs() <= SKEW;
                if !into(u, v) && !into(v, u) {
                    return None;
                }
                ends += 1;
            }
        }
        (ends > 0).then_some((i, c))
    });
    bars.collect()
}

/// Recognises the symbols of a page and the conductors between them.
pub fn recognise(page: &Page) -> Drawing {
    let bars = end_bars(page);
    let over = terminals::dashed_over(page);
    let left_out = |i: &usize| bars.contains_key(i) || over.contains(i);
    let paths: Vec<(usize, &Path)> = page.paths.iter().enumerate().filter(|p| !left_out(&p.0)).collect();
    let mut widths = if page.counted_widths.is_empty() { wires::widths(&paths, &page.symbol_widths) } else { page.counted_widths.iter().copied().collect() };
    widths.extend(&page.wire_widths);
    let sheet = Sheet { page, frames: page.paths.iter().enumerate().map(|(i, p)| p.bounds().filter(|_| !left_out(&i))).collect(), paths, widths: &widths };
    let (mut symbols, dashes) = sheet.symbols();
    let mut w = sheet.wires(&excluded(&symbols));
    let mut doubtful = sheet.inner_nets(&mut symbols, &mut w);
    if sheet.legs(&mut symbols, &w) {
        w = sheet.wires(&excluded(&symbols));
    }
    if sheet.box_edges(&mut symbols, &w) {
        w = sheet.wires(&excluded(&symbols));
    }
    if sheet.last_sides(&mut symbols, &w) {
        w = sheet.wires(&excluded(&symbols));
    }
    let loops = sheet.outlines_in_strokes(&mut symbols, &w);
    if loops.is_some() {
        w = sheet.wires(&excluded(&symbols));
    }
    if sheet.closing_strokes(&mut symbols, &w) {
        w = sheet.wires(&excluded(&symbols));
    }
    // The heater of an overload relay without a box around it: a conductor ends at each side of it.
    if !w.heaters.is_empty() {
        symbols.extend(std::mem::take(&mut w.heaters).into_iter().map(|paths| Symbol { plain: paths.clone(), paths, ..Symbol::default() }));
        w = sheet.wires(&excluded(&symbols));
    }
    let loops = loops.into_iter().flatten();
    let mut findings: Vec<Finding> = loops.map(|at| Finding { doubt: Doubt::Connection, at: at.map(r3), text: "Lines round a text may be the outline of a device or a loop of conductors; what ends there is not connected".to_string() }).collect();
    // The dots on the line of a cable, also several on top of each other, are no terminals of its cores.
    let of_cable = |i: &usize| wires::is_dot(&page.paths[*i]) && page.paths[*i].bounds().is_some_and(|r| w.cable_dots.iter().any(|d| dist(*d, [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0]) <= TOUCH));
    if !w.cable_dots.is_empty() {
        symbols.retain(|s| !s.paths.iter().all(of_cable));
    }
    doubtful.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    doubtful.dedup();
    for r in doubtful {
        findings.push(Finding { doubt: Doubt::InBox, at: [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0], text: "A line in the box of a device may be a wire; it is not connected".to_string() });
    }
    let ends = ends_with_doubles(&w);
    let middles: Vec<Vec<Point>> = symbols.iter().map(|s| sheet.middles(s)).collect();
    let bridges = bridged(&w, &middles);
    let (mut reach, mut groups) = (Vec::new(), Vec::new());
    for (s, middles) in symbols.iter().zip(&middles) {
        let (graphics, frame) = (sheet.graphics(&s.paths), sheet.frame(&s.paths));
        let sockets = sheet.sockets(s);
        let bare: Vec<usize> = s.paths.iter().copied().filter(|i| !s.legs.contains(i)).collect();
        let body = if s.outline { sheet.frame(&bare) } else { frame };
        let from_inside = |e: &End| {
            let d = e.dir.vector();
            let q = [e.at[0] + d[0], e.at[1] + d[1]];
            body[0] < q[0] && q[0] < body[2] && body[1] < q[1] && q[1] < body[3]
        };
        let screws: Vec<(Point, f64)> = s.paths.iter().filter_map(|i| circle(&page.paths[*i])).collect();
        let slots: Vec<Stretch> = if screws.is_empty() { Vec::new() } else { s.paths.iter().filter_map(|i| only_line(&page.paths[*i])).collect() };
        let mut pins: Vec<Pin> = ends
            .iter()
            .filter(|e| holds(frame, e.at, 1.0) && !(s.outline && from_inside(e)))
            .filter(|e| meets(e.at, e.dir, &graphics) || over_leg(e.at, e.dir, &graphics) || s.paths.iter().any(|i| meets_slant(e.at, e.dir, &page.paths[*i]) || meets_rim(e.at, e.dir, &page.paths[*i]) || terminals::in_socket(&page.paths[*i], e.at, e.dir, &graphics)) || meets_slanted_leg(e.at, e.dir, page, &s.paths) || middles.iter().chain(&sockets).any(|m| dist(e.at, *m) <= MIDDLE) || screws.iter().any(|(m, r)| terminals::at_screw(*m, *r, e.at, e.dir, &slots)))
            .map(|e| Pin { at: e.at, wire: Some(e.wire), dir: Some(e.dir) })
            .collect();
        for m in middles {
            if !pins.iter().any(|p| dist(p.at, *m) <= MIDDLE) {
                pins.extend(bridges.get(&m3(*m)).into_iter().flatten().map(|(k, at)| Pin { at: *at, wire: Some(*k), dir: None }));
            }
        }
        pins.extend(at_joints(&w, page, &s.paths, frame, &pins));
        pins.extend(at_dots(&w, page, &s.paths, frame));
        findings.extend(joined_inside(&sheet, s, &pins));
        reach.push(Reach { graphics, frame, body });
        groups.push(Group { frame: frame.map(r3), paths: s.paths.clone(), pins, mark: false });
    }
    led_inside(&sheet, &w, &mut groups);
    over_gaps(&w, &ends, &reach, &mut groups);
    let contacts = at_blades(&w, &ends, page, &mut groups);
    let mut plugs: Vec<Rect> = crate::tags::plug_boxes(page, &w).into_iter().map(|p| p.frame).collect();
    plugs.extend(crate::tags::device_boxes(page, &crate::tags::blocks(page, crate::tags::Style::Signed)).into_iter().map(|b| b.frame));
    inner_first(&mut groups, &plugs);
    not_at_the_edge(&mut groups, &plugs, &w);
    let mut out = Drawing { groups, wiring: w, interruptions: Vec::new(), findings, dropped: 0, repeated: 0, ruled: Vec::new(), drawn: Vec::new(), maybe: Vec::new() };
    take_over(&mut out, page, &dashes, &contacts);
    // Last, as they say nothing about what is a conductor.
    for (g, pins) in led_over(page, &out) {
        out.groups[g].pins = pins;
    }
    for (g, pin) in open_sides(page, &out).into_iter().chain(on_bars(page, &out)).chain(run_over_legs(page, &out)).chain(under_contacts(page, &out)) {
        out.groups[g].pins.push(pin);
    }
    for (g, pin) in lead_to_lead(page, &out) {
        out.groups[g].pins.push(pin);
    }
    for (g, pin) in terminals::rows_in_pieces(page, &out) {
        out.groups[g].pins.push(pin);
    }
    for (g, pin) in on_rails(page, &out) {
        out.groups[g].pins.push(pin);
    }
    out
}

/// A terminal on a dashed outline from which a conductor leads inwards to a device within the outline, as to the fuse in its
/// holder, is connected with that device. The outline itself has the connections of its other terminals.
fn led_inside(sheet: &Sheet, w: &Wiring, groups: &mut [Group]) {
    for g in 0..groups.len() {
        let [i] = groups[g].paths[..] else { continue };
        if groups[g].pins.is_empty() {
            continue;
        }
        let terminals = sheet.terminals_on(&sheet.page.paths[i]);
        if terminals.is_empty() {
            continue;
        }
        let r = groups[g].frame;
        let inner: BTreeSet<usize> = groups.iter().enumerate().filter(|(k, o)| *k != g && within(o.frame, r, -TOUCH)).flat_map(|(_, o)| &o.pins).filter_map(|p| p.wire).map(|k| w.net_of[k]).collect();
        let led = |t: &Rect| w.wires.iter().enumerate().any(|(k, l)| inner.contains(&w.net_of[k]) && [(l.a, l.b), (l.b, l.a)].iter().any(|(from, to)| holds(*t, *from, TOUCH) && !holds(*t, *to, TOUCH) && holds(r, *to, -TOUCH)));
        let taken: Vec<Rect> = terminals.into_iter().filter(led).collect();
        groups[g].pins.retain(|p| !taken.iter().any(|t| holds(*t, p.at, TOUCH)));
    }
}

/// Reports lines of a symbol that join its connections.
fn joined_inside(sheet: &Sheet, s: &Symbol, pins: &[Pin]) -> Vec<Finding> {
    if s.plain.is_empty() || pins.len() < 2 {
        return Vec::new();
    }
    let paths: Vec<(usize, &Path)> = s.plain.iter().map(|i| (*i, &sheet.page.paths[*i])).collect();
    let w = wires::recognise(&paths as &Paths, &[], sheet.widths, &HashSet::new());
    let places: Vec<(Point, usize)> = w.ends.iter().map(|e| (e.at, w.net_of[e.wire])).chain(w.nodes.iter().map(|n| (n.at, w.net_of[n.wires[0]]))).collect();
    let mut by: BTreeMap<usize, Vec<Point>> = BTreeMap::new();
    for p in pins {
        if let Some((_, n)) = places.iter().find(|(q, _)| dist(p.at, *q) <= REACH) {
            by.entry(*n).or_default().push(p.at);
        }
    }
    by.into_values().filter(|p| p.len() >= 2).map(|p| Finding { doubt: Doubt::Connection, at: p[0], text: "A line of a symbol joins several of its connections; it is not taken over as a wire".to_string() }).collect()
}

struct Mark {
    a: Point,
    b: Point,
    net: Option<usize>,
    /// The path that draws it when it is no conductor.
    path: usize,
    /// Not upright, as the blade of a contact.
    slant: bool,
}

/// Side of the squares lines are looked up by, and the longest line entered in them.
const SQUARE: f64 = 2.0;
/// From so many pairs of lines on they are looked up by their squares.
const MANY: usize = 100_000;
const LONGEST: f64 = 3000.0;

/// Lines by the squares along them, with one more around.
pub struct Cells {
    by: HashMap<(i64, i64), Vec<usize>>,
    /// Lines longer than any sheet: near everything.
    long: Vec<usize>,
}

impl Cells {
    pub fn new(lines: impl Iterator<Item = (Point, Point)>) -> Cells {
        let mut out = Cells { by: HashMap::new(), long: Vec::new() };
        for (k, (a, b)) in lines.enumerate() {
            if dist(a, b) <= LONGEST {
                along(a, b).for_each(|c| out.by.entry(c).or_default().push(k));
            } else {
                out.long.push(k);
            }
        }
        out
    }

    /// The lines that may be less than a square away.
    pub fn at(&self, p: Point) -> impl Iterator<Item = usize> + '_ {
        self.by.get(&(square(p[0]), square(p[1]))).into_iter().flatten().chain(&self.long).copied()
    }
}

fn square(v: f64) -> i64 {
    (v / SQUARE).floor() as i64
}

/// The squares along a line and those beside them.
fn along(a: Point, b: Point) -> impl Iterator<Item = (i64, i64)> {
    let d = [b[0] - a[0], b[1] - a[1]];
    (square(a[0].min(b[0])).saturating_sub(1)..=square(a[0].max(b[0])).saturating_add(1)).flat_map(move |x| {
        // Only as high as the line is within this column and those beside it.
        let at = |x: f64| ((x * SQUARE - a[0]) / d[0]).clamp(0.0, 1.0);
        let (t0, t1) = if d[0].abs() < SQUARE { (0.0, 1.0) } else { (at(x as f64 - 1.0), at(x as f64 + 2.0)) };
        let (y0, y1) = (a[1] + t0 * d[1], a[1] + t1 * d[1]);
        (square(y0.min(y1)).saturating_sub(1)..=square(y0.max(y1)).saturating_add(1)).map(move |y| (x, y))
    })
}

/// Part of the sheet its frame takes at least, both ways.
const SHEET_FRAME: f64 = 0.9;

/// The frame of the sheet: what ends there is a line of the form.
fn is_sheet_frame(page: &Page, p: &Path) -> bool {
    wires::rectangle(p).is_some_and(|r| r[2] - r[0] >= SHEET_FRAME * page.width && r[3] - r[1] >= SHEET_FRAME * page.height)
}

/// The dashed outlines of devices: a dashed rectangle, or four dashed lines, each a stroke or a filled area for each dash.
fn dashed_outlines(page: &Page) -> Vec<Rect> {
    let dashed = |p: &Path| p.fill.is_none() && p.stroke.as_ref().is_some_and(|s| !s.dash.is_empty());
    let mut out: Vec<Rect> = page.paths.iter().filter(|p| dashed(p)).filter_map(wires::rectangle).collect();
    // The level and the upright ones: where they begin and end, and how far down or to the right they are.
    let mut sides: [Vec<[f64; 3]>; 2] = [Vec::new(), Vec::new()];
    for p in page.paths.iter().filter(|p| if p.fill.is_some() { is_filled_row(p) } else { dashed(p) && one_line(p).is_some() }) {
        let Some(r) = p.bounds() else { continue };
        let k = usize::from(r[3] - r[1] > r[2] - r[0]);
        if r[k + 2] - r[k] >= FILLED_LONG && r[3 - k] - r[1 - k] <= FILLED_THICK {
            sides[k].push([r[k], r[k + 2], (r[1 - k] + r[3 - k]) / 2.0]);
        }
    }
    if sides.iter().any(|s| s.len() > OUTLINE_SIDES) {
        return out;
    }
    let near = |a: f64, b: f64| (a - b).abs() <= OUTLINE_CORNER;
    for top in &sides[0] {
        for foot in sides[0].iter().filter(|f| f[2] - top[2] >= FILLED_LONG && near(f[0], top[0]) && near(f[1], top[1])) {
            let side = |x: f64| sides[1].iter().find(|s| near(s[2], x) && near(s[0], top[2]) && near(s[1], foot[2]));
            if let (Some(left), Some(right)) = (side(top[0]), side(top[1])) {
                out.push([left[2], top[2], right[2], foot[2]]);
            }
        }
    }
    out
}

/// The net is a line of the drawing in a device: it lies within its outline and leads to nothing but the terminals of the
/// device, circles with a line that ends at the outline, from the inside.
fn is_inside_device(page: &Page, groups: &[Group], w: &Wiring, net: usize, outlines: &[Rect]) -> bool {
    let at: Vec<&Group> = groups.iter().filter(|g| g.pins.iter().any(|p| p.wire.is_some_and(|k| w.net_of[k] == net))).collect();
    let terminal = |g: &Group, r: &Rect| {
        let mut round = g.paths.iter().filter_map(|i| circle(&page.paths[*i])).filter(|c| c.1 >= TERMINAL_RADIUS && 2.0 * c.1 <= TERMINAL);
        let (Some((c, _)), None) = (round.next(), round.next()) else { return false };
        let on_side = |p: Point| (0..2).any(|k| (p[1 - k] - c[1 - k]).abs() <= MIDDLE && r[1 - k] < p[1 - k] && p[1 - k] < r[3 - k] && (p[k] - r[k]).abs().min((p[k] - r[k + 2]).abs()) <= TOUCH);
        g.paths.iter().flat_map(|i| page.paths[*i].segments.iter().filter_map(is_line)).any(|(a, b)| on_side(a) || on_side(b))
    };
    !at.is_empty() && outlines.iter().any(|r| w.nets[net].wires.iter().flat_map(|k| [w.wires[*k].a, w.wires[*k].b]).all(|p| holds(*r, p, -REACH)) && at.iter().all(|g| terminal(g, r)))
}

/// The name of a potential beside its mark: no number or colour of a core and no tag.
fn names_potential(s: &str) -> bool {
    let mut first = s.chars();
    let begins = match first.next() {
        Some('-') => first.next().is_some_and(|c| c.is_ascii_digit()),
        c => c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '+'),
    };
    begins && s.chars().any(char::is_alphabetic) && openecraft_core::potentials::color_parts(s).is_empty()
}

/// How far a point is beside a rectangle.
fn beside(r: Rect, p: Point) -> f64 {
    (0..2).map(|k| (r[k] - p[k]).max(p[k] - r[k + 2]).max(0.0)).fold(0.0, f64::max)
}

/// The circles around details no conductor leads into.
fn details(page: &Page, w: &Wiring) -> Vec<(Point, f64)> {
    let all = page.paths.iter().filter(|p| p.fill.is_none() && p.stroke.is_some()).filter_map(whole_circle).filter(|c| c.1 >= DETAIL);
    all.filter(|(c, r)| !w.wires.iter().any(|l| {
        let (a, b) = (dist(l.a, *c), dist(l.b, *c));
        a.min(b) < r - TOUCH && a.max(b) > r + TOUCH
    })).collect()
}

/// The knobs of switches: squares with a level and an upright line from side to side through the middle or farther.
fn knobs(page: &Page) -> Vec<Rect> {
    let squares: Vec<Rect> = page.paths.iter().filter(|p| p.fill.is_none() && p.stroke.is_some()).filter_map(wires::rectangle).filter(|r| KNOB.contains(&(r[2] - r[0])) && (r[2] - r[0] - r[3] + r[1]).abs() <= 2.0 * TOUCH).collect();
    if squares.is_empty() {
        return squares;
    }
    let lines: Vec<Stretch> = page.paths.iter().filter(|p| p.fill.is_none() && p.stroke.is_some()).flat_map(|p| p.segments.iter().filter_map(is_line)).collect();
    let cells = Cells::new(lines.iter().copied());
    squares.into_iter().filter(|r| {
        let c = [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0];
        (0..2).all(|k| cells.at(c).any(|n| leads_through(lines[n], r, k)))
    }).collect()
}

/// A line along the axis `k` through the middle of a square, from side to side at least.
fn leads_through((a, b): Stretch, r: &Rect, k: usize) -> bool {
    let middle = (r[1 - k] + r[3 - k]) / 2.0;
    [a, b].iter().all(|p| (p[1 - k] - middle).abs() <= TOUCH) && a[k].min(b[k]) <= r[k] + TOUCH && a[k].max(b[k]) >= r[k + 2] - TOUCH
}

/// Whether a net is part of a drawing by its shape: within a detail, through a knob, the handle of a switch, or a short
/// line at no symbol. `open`: how many of its ends are at nothing.
fn is_drawing(w: &Wiring, groups: &[Group], net: usize, open: usize, details: &[(Point, f64)], knobs: &[Rect]) -> bool {
    let of: Vec<Stretch> = w.nets[net].wires.iter().map(|k| (w.wires[*k].a, w.wires[*k].b)).collect();
    if details.iter().any(|(c, r)| of.iter().all(|(a, b)| dist(*a, *c).max(dist(*b, *c)) <= r + TOUCH)) {
        return true;
    }
    let pins = groups.iter().flat_map(|g| &g.pins).filter(|p| p.wire.is_some_and(|k| w.net_of[k] == net)).count();
    if pins > 1 {
        return false;
    }
    // Its wires may end at the middle of the knob.
    let through = |r: &Rect| (0..2).any(|k| {
        let on: Vec<&Stretch> = of.iter().filter(|(a, b)| [a, b].iter().all(|p| (p[1 - k] - (r[1 - k] + r[3 - k]) / 2.0).abs() <= TOUCH) && a[k].min(b[k]) < r[k + 2] + TOUCH && a[k].max(b[k]) > r[k] - TOUCH).collect();
        let reach = [on.iter().map(|(a, b)| a[k].min(b[k])).fold(r[k + 2], f64::min), on.iter().map(|(a, b)| a[k].max(b[k])).fold(r[k], f64::max)];
        // The rest of it may be part of the symbol.
        reach[0] <= r[k] + TOUCH && reach[1] >= r[k + 2] - TOUCH && (reach[0] < r[k] - TOUCH || reach[1] > r[k + 2] + TOUCH)
    });
    if knobs.iter().any(through) {
        return true;
    }
    let long: f64 = of.iter().map(|(a, b)| dist(*a, *b)).sum();
    long <= HANDLE && (pins == 0 || open > 0 && w.nets[net].ends.len() == 3)
}

/// Decides which nets are taken over: those with at least one end where something else is, a symbol
/// or an arrow with a reference, and that are no part of a symbol. The others stay graphics. `contacts`: conductors that
/// end at a contact drawn as its blade alone.
fn take_over(d: &mut Drawing, page: &Page, dashes: &HashSet<usize>, contacts: &HashSet<usize>) {
    let bars = end_bars(page);
    let w = &mut d.wiring;
    let used: HashSet<usize> = w.wires.iter().flat_map(|l| l.paths.iter().copied()).collect();
    let mut marks: Vec<Mark> = Vec::new();
    let (mut arrows, mut triangles, mut leads) = (Vec::new(), Vec::new(), Vec::new());
    for (i, p) in page.paths.iter().enumerate().filter(|(i, p)| !used.contains(i) && !is_sheet_frame(page, p)) {
        let head = arrow(p);
        let small = terminal_circle(p).is_some();
        for s in &p.segments {
            let may = head.is_none() && !matches!(s, Segment::Arc { .. }) && (matches!(s, Segment::Line(..)) || !small);
            for (a, b) in stretches(s) {
                let long = dist(a, b);
                marks.push(Mark { a, b, net: None, path: i, slant: may && long > 1e-9 && (b[0] - a[0]).abs().min((b[1] - a[1]).abs()) / long > 0.05 });
            }
        }
        arrows.extend(head.map(|(tip, arms)| (i, tip, arms)));
        if let Some((r, tip)) = triangle(p) {
            leads.extend(lead(page, i, tip).map(|(root, leaves)| (i, root, tip, leaves)));
            if p.fill.is_some() {
                triangles.push((i, r, tip));
            }
        }
    }
    marks.extend(w.wires.iter().enumerate().map(|(k, l)| Mark { a: l.a, b: l.b, net: Some(w.net_of[k]), path: usize::MAX, slant: false }));
    let cells = Cells::new(marks.iter().map(|m| (m.a, m.b)));
    let near = |p: Point| cells.at(p).map(|k| &marks[k]);
    let lines: Vec<Line> = labels::lines(&page.texts);
    let ladder = lines.iter().any(|l| labels::ladder_line(&l.text).is_some());
    let breaks = if ladder { wires::breaks(&page.paths.iter().enumerate().collect::<Vec<_>>()) } else { Vec::new() };
    // A conductor that leads away from the edge of a symbol is no part of it.
    let from_edge = |e: &End| {
        let v = e.dir.vector();
        let k = usize::from(v[0] == 0.0);
        d.groups.iter().any(|g| g.pins.iter().any(|p| p.wire == Some(e.wire) && dist(p.at, e.at) <= TOUCH) && (e.at[k] - if v[k] > 0.0 { g.frame[k + 2] } else { g.frame[k] }).abs() <= TOUCH)
    };
    // The symbol with a connection at the end of a conductor.
    let symbol_at = |e: &End| d.groups.iter().position(|g| g.pins.iter().any(|p| p.wire.is_some_and(|k| w.net_of[k] == w.net_of[e.wire]) && dist(p.at, e.at) <= TOUCH));
    let behind = |e: &End, g: usize| {
        let v = e.dir.vector();
        let k = usize::from(v[0] == 0.0);
        let r = d.groups[g].frame;
        let (before, after) = (e.at[k] - r[k], r[k + 2] - e.at[k]);
        let (back, beyond) = if v[k] > 0.0 { (before, after) } else { (after, before) };
        back >= BACK && beyond <= BEYOND * back
    };
    // Or the one that draws the slanted line there, as the blade of a breaker without a leg, and lies behind the end.
    let at_slant = |e: &End| near(e.at).filter(|m| m.net.is_none() && m.slant && dist(e.at, m.a).min(dist(e.at, m.b)) <= TOUCH).find_map(|m| d.groups.iter().position(|g| g.paths.contains(&m.path)));
    let symbol = |e: &End| symbol_at(e).or_else(|| at_slant(e).filter(|g| behind(e, *g)));
    let leads_away = |e: &End| symbol(e).is_some_and(|g| behind(e, g));
    let (mut inner, mut held, mut goes_on) = (HashSet::new(), HashSet::new(), HashSet::new());
    let mut from_slant = HashSet::new();
    for (k, e) in w.ends.iter().enumerate() {
        let (p, net, dir) = (e.at, w.net_of[e.wire], e.dir.vector());
        // The mark of a potential: a slanted line alone, at the end of the conductor with one end and with nothing at the
        // other one, and the name beside it.
        let mark = || {
            let mut here = near(p).filter(|m| m.net != Some(net) && from_line(p, m.a, m.b) <= TOUCH);
            let (m, None) = (here.next()?, here.next()) else { return None };
            let (root, tip) = if dist(m.a, p) < dist(m.b, p) { (m.a, m.b) } else { (m.b, m.a) };
            let (dx, dy) = ((m.a[0] - m.b[0]).abs(), (m.a[1] - m.b[1]).abs());
            let alone = m.net.is_none() && only_line(&page.paths[m.path]).is_some() && dist(root, p) <= TOUCH && near(tip).all(|o| o.path == m.path && o.net.is_none() || from_line(tip, o.a, o.b) > TOUCH);
            if !alone || !MARK.contains(&dist(root, tip)) || dx.min(dy) < 0.8 * dx.max(dy) {
                return None;
            }
            let off = |l: &Line| {
                let r = l.ids.iter().map(|i| page.texts[*i].bounds()).reduce(union)?;
                Some(beside(r, tip))
            };
            let name = lines.iter().filter(|l| names_potential(l.text.trim())).filter_map(|l| Some((off(l)?, l))).filter(|l| l.0 <= MARK_NAME).min_by(|a, b| a.0.total_cmp(&b.0))?.1;
            Some((m.path, name))
        };
        if let Some((path, name)) = mark() {
            held.insert(k);
            goes_on.insert(net);
            d.interruptions.push(Interruption { at: p, target: String::new(), more: Vec::new(), name: Some(name.text.trim().to_string()), net, leaves: false, path, texts: name.ids.clone() });
            continue;
        }
        if !from_edge(e) && near(p).any(|m| m.net.is_none() && m.slant && dist(p, m.a).min(dist(p, m.b)) <= TOUCH) {
            let nets = if leads_away(e) { &mut from_slant } else { &mut inner };
            nets.insert(net);
        }
        // The line of a ladder diagram at which it goes on, at the mark of a conductor broken off or right at its end.
        let broken = breaks.iter().find(|b| b.level == (dir[0] == 0.0) && dist(b.at, p) <= BREAK_REACH);
        let l = &w.wires[e.wire];
        let free = || broken.is_some() || dist(l.a, l.b) >= NO_ARROW_LONG && symbol_at(e).is_none();
        if let (Some((label, leaves)), [path, ..]) = ((ladder && free()).then_some(e).and_then(|_| labels::at_ladder_line(p, &lines, &page.texts, broken.is_some())), &l.paths[..]) {
            held.insert(k);
            goes_on.insert(net);
            d.interruptions.push(Interruption { at: p, target: label.target, more: label.more, name: label.name, net, leaves, path: broken.map_or(*path, |b| b.paths[0]), texts: label.ids });
            continue;
        }
        if let Some((label, path)) = bars.iter().find(|b| dist(*b.1, p) <= TOUCH).and_then(|b| Some((labels::beyond_bar(p, &lines, &page.texts, dir)?, *b.0))) {
            held.insert(k);
            goes_on.insert(net);
            d.interruptions.push(Interruption { at: p, target: label.target, more: label.more, name: label.name, net, leaves: true, path, texts: label.ids });
            continue;
        }
        let along = |q: Point| (q[0] - p[0]) * dir[0] + (q[1] - p[1]) * dir[1];
        let open = arrows.iter().filter(|a| dist(a.1, p) <= REACH).min_by(|a, b| dist(a.1, p).total_cmp(&dist(b.1, p)));
        // The point of an arrow, the path and whether the arrow points away from the conductor.
        let head = match open {
            Some((i, tip, arms)) if arms.iter().all(|a| along(*a) > 0.0) => Some((*tip, *i, true)),
            Some((i, tip, arms)) if arms.iter().all(|a| along(*a) < 0.0) => Some((*tip, *i, false)),
            Some(_) => None,
            None => triangles.iter().filter(|t| holds(t.1, p, REACH)).find(|t| ((t.2[0] - p[0]) * dir[1] - (t.2[1] - p[1]) * dir[0]).abs() <= REACH).and_then(|(i, r, tip)| {
                // A point right at the end of the conductor tells no way, the body behind it does.
                let body = along([(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0]);
                let ahead = if along(*tip).abs() > TOUCH { -along(*tip) } else { body };
                (ahead.abs() > SKEW).then_some((*tip, *i, ahead > 0.0))
            }),
        };
        type Head = (Point, usize, bool);
        let label = |h: Head| labels::at_end(p, &lines, h.0).map(|l| (l, h));
        // A name alone over several conductors side by side is the heading of all of them.
        let heading = |l: &labels::Label| l.target.is_empty() && l.ids.first().map(|i| page.texts[*i].bounds()).is_some_and(|r| {
            let k = usize::from(dir[0] == 0.0);
            let over = |q: Point| r[1 - k] <= q[1 - k] && q[1 - k] <= r[3 - k] && (r[k] - q[k]).max(q[k] - r[k + 2]) <= HEADING;
            over(p) && w.ends.iter().any(|o| w.net_of[o.wire] != net && o.dir.vector() == dir && (o.at[1 - k] - p[1 - k]).abs() > TOUCH && over(o.at))
        });
        let at_arrow = |h: Head| labels::at_arrow(p, &lines, &page.texts, h.0, dir).filter(|l| !heading(l)).map(|l| (l, h));
        // A symbol with a leg may be anything, only the reference makes it an arrow.
        // The first piece of the conductor may be taken for a part of the arrow.
        let led = |root: Point| dist(root, p) <= REACH || dist(root, p) <= FIRST_PIECE + REACH && near(p).filter(|m| m.net.is_none() && m.path != usize::MAX && !m.slant).any(|m| [(m.a, m.b), (m.b, m.a)].iter().any(|(a, b)| dist(*a, p) <= TOUCH && dist(*b, root) <= REACH && dist(*a, *b) <= FIRST_PIECE && along(*b) < 0.0));
        let on_leg = || leads.iter().find(|(_, root, tip, _)| along(*tip) < 0.0 && ((tip[0] - p[0]) * dir[1] - (tip[1] - p[1]) * dir[0]).abs() <= REACH && led(*root)).map(|(i, _, tip, leaves)| (*tip, *i, *leaves));
        // An arrow into a symbol shows the way of the supply, a name without a page is that of the connection there.
        let into = |path: usize| symbol_at(e).is_some_and(|g| behind(e, g) && !d.groups[g].paths.contains(&path));
        // The reference of a long arrow stands beyond it, farther from the conductor than that of a short one.
        let beyond = |h: Head| {
            let out = page.paths[h.1].segments.iter().filter_map(is_line).map(|l| along(l.0)).fold(0.0, f64::min);
            let far = [p[0] + dir[0] * out, p[1] + dir[1] * out];
            labels::at_end(far, &lines, far).map(|l| (l, h))
        };
        let to = |f: &dyn Fn(Head) -> Option<(labels::Label, Head)>| on_leg().and_then(f).filter(|l| !l.0.target.is_empty());
        if let Some((label, (_, path, leaves))) = head.and_then(at_arrow).filter(|(l, h)| !l.target.is_empty() || !into(h.1)).or_else(|| to(&label)).or_else(|| to(&beyond)) {
            held.insert(k);
            goes_on.insert(net);
            d.interruptions.push(Interruption { at: p, target: label.target, more: label.more, name: label.name, net, leaves, path, texts: label.ids });
            continue;
        }
        // Without an arrow, where nothing else is at the end. Which way it leads nothing tells, only names and references that
        // agree join it with another one.
        let l = &w.wires[e.wire];
        let open = || dist(l.a, l.b) >= NO_ARROW_LONG && symbol_at(e).is_none() && !near(p).any(|m| m.net != Some(net) && from_line(p, m.a, m.b) <= TOUCH);
        // Beside a coil the contacts of the device are shown again with the page they are on: two legs as long as each other,
        // the blade at one of them, and nothing at its outer end. The reference tells where the contact is, no conductor goes on.
        let mirrored = || {
            let long = dist(l.a, l.b);
            let k = usize::from(dir[0] == 0.0);
            let far = if dist(l.a, p) < dist(l.b, p) { l.b } else { l.a };
            let own = &w.nets[net].wires;
            let leg = |m: &Mark| {
                let (root, outer) = if (m.b[k] - m.a[k]) * dir[k] > 0.0 { (m.a, m.b) } else { (m.b, m.a) };
                let fits = m.net != Some(net) && (dist(m.a, m.b) - long).abs() <= 2.0 * SKEW && [m.a, m.b].iter().all(|q| (q[1 - k] - p[1 - k]).abs() <= SKEW) && MIRROR_GAP.contains(&((root[k] - far[k]) * dir[k]));
                let blade = || near(root).any(|o| o.slant && dist(o.a, root).min(dist(o.b, root)) <= TOUCH);
                // Nothing but itself, drawn once more.
                let free = || near(outer).all(|o| from_line(outer, o.a, o.b) > TOUCH || [o.a, o.b].iter().all(|q| from_line(*q, m.a, m.b) <= SKEW));
                fits && blade() && free() && labels::beyond_end(outer, &lines, &page.texts, [-dir[0], -dir[1]]).is_none()
            };
            own.len() <= 2 && own.iter().all(|n| dist(w.wires[*n].a, w.wires[*n].b) <= MIRROR_LEG) && marks.iter().any(leg)
        };
        let label = if head.is_none() && open() { labels::beyond_end(p, &lines, &page.texts, dir).filter(|l| l.name.is_some() || !mirrored()) } else { None };
        if let (Some(label), [path, ..]) = (label, &l.paths[..]) {
            held.insert(k);
            goes_on.insert(net);
            d.interruptions.push(Interruption { at: p, target: label.target, more: label.more, name: label.name, net, leaves: true, path: *path, texts: label.ids });
            continue;
        }
        // The supply that comes in has only its name there. Above the bar of a capacitor stands the name of a device.
        let far = if dist(l.a, p) < dist(l.b, p) { l.b } else { l.a };
        let bar = || dist(far, p) < SUPPLY_LONG || l.paths.iter().filter_map(|i| only_line(&page.paths[*i])).any(|s| dist([(s.0[0] + s.1[0]) / 2.0, (s.0[1] + s.1[1]) / 2.0], far) <= REACH);
        let supply = || lines.iter().filter(|t| crate::kinds::is_supply(&t.text)).filter_map(|t| {
            let r = t.ids.iter().map(|i| page.texts[*i].bounds()).reduce(union)?;
            let k = usize::from(dir[0] == 0.0);
            let gap = if dir[k] > 0.0 { p[k] - r[k + 2] } else { r[k] - p[k] };
            let fits = gap >= -REACH && gap <= (SUPPLY * t.size).min(SUPPLY_FAR) && ((r[1 - k] + r[3 - k]) / 2.0 - p[1 - k]).abs() <= t.size / 2.0;
            fits.then_some((gap, t))
        }).min_by(|a, b| a.0.total_cmp(&b.0)).map(|n| n.1);
        if let (Some(name), [path, ..]) = (if head.is_none() && !bar() && open() { supply() } else { None }, &l.paths[..]) {
            held.insert(k);
            goes_on.insert(net);
            d.interruptions.push(Interruption { at: p, target: String::new(), more: Vec::new(), name: Some(name.text.trim().to_string()), net, leaves: false, path: *path, texts: name.ids.clone() });
            continue;
        }
        let q = [p[0] - dir[0] * SEARCH, p[1] - dir[1] * SEARCH];
        let contact = || contacts.contains(&e.wire) && d.groups.iter().flat_map(|g| &g.pins).any(|o| o.wire == Some(e.wire) && dist(o.at, p) <= TOUCH);
        if near(p).chain(near(q)).any(|m| m.net != Some(net) && between(p, q, m.a, m.b) <= REACH) || contact() {
            held.insert(k);
        }
    }
    for find in [labels::own_references, labels::steady_references] {
        let ends: Vec<labels::Labelled> = d.interruptions.iter().map(|i| labels::Labelled { at: i.at, target: &i.target, ids: if i.more.is_empty() { &i.texts } else { &[] }, net: i.net }).collect();
        for (k, old, new) in find(&ends, &lines) {
            let i = &mut d.interruptions[k];
            i.target = new.map(|t| t.text.clone()).unwrap_or_default();
            i.texts.retain(|t| !old.ids.contains(t));
            i.texts.extend(new.iter().flat_map(|t| &t.ids));
        }
    }
    let mut by: Vec<Vec<usize>> = vec![Vec::new(); w.nets.len()];
    for (k, e) in w.ends.iter().enumerate() {
        by[w.net_of[e.wire]].push(k);
    }
    // From the slanted line of a symbol, as the blade of a switch, a conductor leads to other symbols with all its ends.
    for n in from_slant {
        let at: Vec<Option<usize>> = by[n].iter().map(|k| symbol(&w.ends[*k])).collect();
        // Between slanted lines alone runs the line of a bus or a wall.
        let connected = by[n].iter().any(|k| symbol_at(&w.ends[*k]).is_some());
        if !connected || at.contains(&None) || at.iter().all(|g| *g == at[0]) {
            inner.insert(n);
        }
    }
    // A dashed line that joins the poles of a device mechanically: over two symbols, at the connection of none.
    let coupling = |n: usize| {
        let [k] = w.nets[n].wires[..] else { return false };
        let l = &w.wires[k];
        let r = [l.a[0].min(l.b[0]), l.a[1].min(l.b[1]), l.a[0].max(l.b[0]), l.a[1].max(l.b[1])];
        let on = |g: &&Group| meet(r, g.frame) && union(r, g.frame) != g.frame;
        l.dashed && !d.groups.iter().flat_map(|g| &g.pins).any(|p| p.wire == Some(k)) && d.groups.iter().filter(on).count() >= 2
    };
    // Dash by dash, where the symbols took the dashes before and after it: a piece in a row with others as long as it is,
    // beyond a gap at both of its ends. A conductor reaches what it leads to.
    let rests: Vec<(Stretch, Width)> = page.paths.iter().enumerate().filter(|(i, p)| !used.contains(i) && p.fill.is_none()).filter_map(|(_, p)| Some((p, wires::width_of(p)?))).flat_map(|(p, width)| p.segments.iter().filter_map(is_line).map(move |l| (l, width))).collect();
    // By the row they lie in: a page of hatches has a million of them.
    let place = |v: f64| (v / TOUCH).floor() as i64;
    let mut rows: HashMap<(usize, i64), Vec<usize>> = HashMap::new();
    for (n, ((a, b), _)) in rests.iter().enumerate() {
        for k in (0..2).filter(|k| (a[1 - k] - b[1 - k]).abs() <= TOUCH) {
            rows.entry((k, place(a[1 - k]))).or_default().push(n);
        }
    }
    let one_dash = |n: usize| {
        let of: Vec<&wires::Wire> = w.nets[n].wires.iter().map(|k| &w.wires[*k]).collect();
        let Some(first) = of.first() else { return false };
        // Along which way it runs, and from where to where.
        let k = usize::from((first.a[0] - first.b[0]).abs() <= SKEW);
        let in_row = |a: Point, b: Point| (a[1 - k] - first.a[1 - k]).abs() <= SKEW && (b[1 - k] - first.a[1 - k]).abs() <= SKEW;
        if !of.iter().all(|l| in_row(l.a, l.b)) {
            return false;
        }
        let own: BTreeSet<usize> = of.iter().flat_map(|l| l.paths.iter().copied()).collect();
        let dashes: Vec<f64> = own.iter().filter_map(|i| only_line(&page.paths[*i])).map(|(a, b)| dist(a, b)).collect();
        if dashes.len() < own.len() || dashes.iter().any(|l| *l > SIDE_DASH) {
            return false;
        }
        let from = of.iter().map(|l| l.a[k].min(l.b[k])).fold(f64::MAX, f64::min);
        let to = of.iter().map(|l| l.a[k].max(l.b[k])).fold(f64::MIN, f64::max);
        let another = |gap: &dyn Fn(f64, f64) -> f64| {
            let row = place(first.a[1 - k]);
            (row - 1..=row + 1).filter_map(|r| rows.get(&(k, r))).flatten().map(|n| &rests[*n]).any(|((a, b), width)| {
                let next = gap(a[k].min(b[k]), a[k].max(b[k]));
                *width == first.width && in_row(*a, *b) && (COUPLING_GAP..=SIDE_GAP).contains(&next) && dashes.iter().any(|l| (l - dist(*a, *b)).abs() <= SIDE_SPREAD)
            })
        };
        another(&|_, end| from - end) && another(&|start, _| start - to)
    };
    // Or a short piece of one, often a hook or a T: beyond its ends are gaps, and where it seems to reach something that is
    // the next dash in its row. A conductor ends right at what it is connected with.
    let pens: Vec<(usize, Stretch, Width)> = page.paths.iter().enumerate().filter(|(_, p)| p.fill.is_none()).filter_map(|(i, p)| Some((i, p, wires::width_of(p)?))).flat_map(|(i, p, width)| p.segments.iter().filter_map(is_line).map(move |l| (i, l, width))).collect();
    let loose_piece = |n: usize| {
        let of: Vec<&wires::Wire> = w.nets[n].wires.iter().map(|k| &w.wires[*k]).collect();
        let own: BTreeSet<usize> = of.iter().flat_map(|l| l.paths.iter().copied()).collect();
        let short = own.iter().flat_map(|i| &page.paths[*i].segments).all(|s| is_line(s).is_some_and(|(a, b)| dist(a, b) <= SIDE_DASH));
        let bent = of.iter().any(|l| (l.a[0] - l.b[0]).abs() <= SKEW) && of.iter().any(|l| (l.a[1] - l.b[1]).abs() <= SKEW);
        // Several dashes in a row may be a dashed conductor.
        if !short || !bent && own.len() > 1 || of.iter().map(|l| dist(l.a, l.b)).sum::<f64>() > LOOSE || w.nets[n].wires.iter().any(|k| contacts.contains(k)) {
            return false;
        }
        let apart = |e: &End| near(e.at).all(|m| m.net == Some(n) || from_line(e.at, m.a, m.b) >= COUPLING_GAP);
        let before_next = |e: &End| {
            let (p, v) = (e.at, e.dir.vector());
            let k = usize::from(v[0] == 0.0);
            pens.iter().any(|(i, (a, b), width)| {
                let gap = ((p[k] - a[k]) * v[k]).min((p[k] - b[k]) * v[k]);
                *width == w.wires[e.wire].width && !own.contains(i) && [a, b].iter().all(|q| (q[1 - k] - p[1 - k]).abs() <= SKEW) && (COUPLING_GAP..=SIDE_GAP).contains(&gap)
            })
        };
        let ends = || by[n].iter().map(|k| (*k, &w.ends[*k]));
        // A straight one with something at both of its ends may be a short conductor.
        let free = ends().any(|e| !held.contains(&e.0)) || bent && ends().all(|e| before_next(e.1));
        free && ends().all(|e| apart(e.1)) && ends().any(|e| before_next(e.1))
    };
    let couplings: HashSet<usize> = (0..w.nets.len()).filter(|n| coupling(*n) || !goes_on.contains(n) && (one_dash(*n) || loose_piece(*n))).collect();
    // What the layers show to be conductors is one whatever is at its ends, unless lines of another kind alone join them.
    let on_layer: Vec<bool> = w.wires.iter().map(|l| l.paths.iter().any(|i| page.paths[*i].role == Role::Conductor)).collect();
    let mut joined = Union::new(w.wires.len());
    for n in &w.nodes {
        let ids: Vec<usize> = n.wires.iter().copied().filter(|k| on_layer[*k]).collect();
        ids.windows(2).for_each(|p| joined.join(p[0], p[1]));
    }
    let sure: Vec<bool> = w.nets.iter().map(|n| {
        let parts: BTreeSet<usize> = n.wires.iter().filter(|k| on_layer[**k]).map(|k| joined.find(*k)).collect();
        parts.len() == 1
    }).collect();
    let devices = dashed_outlines(page);
    let (details, knobs) = (details(page, w), knobs(page));
    let mut real: Vec<bool> = by.iter().enumerate().map(|(n, ends)| {
        if !sure[n] && !goes_on.contains(&n) && is_inside_device(page, &d.groups, w, n, &devices) {
            return false;
        }
        let long: f64 = w.nets[n].wires.iter().map(|k| dist(w.wires[*k].a, w.wires[*k].b)).sum();
        sure[n] || !couplings.contains(&n) && (!inner.contains(&n) || goes_on.contains(&n)) && long >= *LEG.start() && ends.iter().any(|k| held.contains(k))
    }).collect();
    d.drawn = (0..by.len()).filter(|n| real[*n] && !sure[*n] && !goes_on.contains(n) && !w.nets[*n].wires.iter().any(|k| contacts.contains(k))).filter(|n| {
        let open = by[*n].iter().filter(|k| !held.contains(k)).count();
        is_drawing(w, &d.groups, *n, open, &details, &knobs)
    }).collect();
    d.drawn.iter().for_each(|n| real[*n] = false);
    // What may still be a line of a form: no arrow with a reference and no contact at its ends.
    let (may, others): (Vec<usize>, Vec<usize>) = (0..by.len()).filter(|n| real[*n]).partition(|n| !sure[*n] && !goes_on.contains(n) && !by[*n].iter().any(|k| contacts.contains(&w.ends[*k].wire)));
    let runs: Vec<Run> = may.iter().map(|n| {
        let ends = by[*n].iter().map(|k| {
            let (p, dir) = (w.ends[*k].at, w.ends[*k].dir.vector());
            let q = [p[0] - dir[0] * SEARCH, p[1] - dir[1] * SEARCH];
            let held = near(p).chain(near(q)).filter(|m| m.net != Some(*n) && between(p, q, m.a, m.b) <= REACH);
            (p, held.map(|m| (m.net.map_or(Of::Path(m.path), Of::Net), (m.a, m.b))).collect())
        }).collect();
        Run { net: *n, lines: w.nets[*n].wires.iter().map(|k| (w.wires[*k].a, w.wires[*k].b)).collect(), ends }
    }).collect();
    let elsewhere: Vec<Point> = others.iter().flat_map(|n| &by[*n]).map(|k| w.ends[*k].at).collect();
    for n in ruled::lines(page, &used, &runs, &elsewhere).into_iter().chain(ruled::outlines(page, &runs)) {
        if real[n] {
            d.ruled.push(n);
        }
        real[n] = false;
    }
    let paths_of = |n: usize| -> Vec<usize> { w.nets[n].wires.iter().flat_map(|k| w.wires[*k].paths.iter().copied()).collect::<BTreeSet<usize>>().into_iter().collect() };
    for n in linkages::linkages(page, &used, &runs, paths_of) {
        real[n] = false;
    }
    // From one connection of a symbol around to another one of it: the outline of the device, which would bridge it.
    for r in &runs {
        let at: Vec<Option<usize>> = by[r.net].iter().map(|k| symbol_at(&w.ends[*k])).collect();
        if real[r.net] && at.iter().all(|g| g.is_some() && *g == at[0]) && ruled::goes_around(r) {
            real[r.net] = false;
            d.findings.push(Finding { doubt: Doubt::Connection, at: r.ends[0].0, text: "A line goes around a device from one of its connections to another one like an outline; it connects nothing".to_string() });
        }
    }
    let mut graphics = Vec::new();
    for (n, ends) in by.iter().enumerate() {
        w.nets[n].real = real[n];
        if real[n] {
            d.findings.extend(ends.iter().filter(|k| !held.contains(k)).map(|k| Finding { doubt: Doubt::OpenEnd, at: w.ends[*k].at, text: "The end of a wire without anything there".to_string() }));
            continue;
        }
        graphics.push(n);
        for &k in &w.nets[n].wires {
            w.wires[k].graphic = true;
        }
    }
    for n in w.nodes.iter().filter(|n| n.kind == NodeKind::Corner) {
        let dashed = n.wires.iter().filter(|k| w.wires[**k].paths.iter().all(|p| dashes.contains(p))).count();
        if dashed > 0 && dashed < n.wires.len() {
            d.findings.push(Finding { doubt: Doubt::OpenEnd, at: n.at, text: "A dashed line begins at the end of a wire; a connection there is not recognised".to_string() });
        }
    }
    if let Some(n) = graphics.first() {
        d.findings.push(Finding { doubt: Doubt::Graphics, at: w.nets[*n].ends.first().copied().unwrap_or_default(), text: format!("Runs of lines as wide as wires that lead to nothing are taken over as graphics: {}", graphics.len()) });
    }
}

/// The outer end of the line that joins a triangle with its conductor, drawn right before or after it, and whether it
/// starts at the foot across from the point.
fn lead(page: &Page, i: usize, tip: Point) -> Option<(Point, bool)> {
    let p = &page.paths[i];
    let foot: Vec<Point> = p.segments.iter().filter_map(is_line).map(|l| l.0).filter(|q| dist(*q, tip) > TOUCH).collect();
    let [a, b] = foot[..] else { return None };
    let foot = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    let long = dist(foot, tip);
    page.paths[i.saturating_sub(LEAD_ORDER)..].iter().take(2 * LEAD_ORDER + 1).filter(|q| q.stroke == p.stroke).filter_map(only_line).filter(|l| dist(l.0, l.1) <= LEAD).find_map(|(c, d)| {
        [(c, d), (d, c)].into_iter().find_map(|(near, far)| {
            let on = |from: Point, to: Point| dist(near, from) <= TOUCH && dist(far, to) > long && (dist(far, to) - long - dist(near, far)).abs() <= SKEW;
            if on(foot, tip) { Some((far, true)) } else { on(tip, foot).then_some((far, false)) }
        })
    })
}

/// The outer end of an arrow made of a triangle and the line that joins it with its conductor, and whether it points away
/// from there.
pub fn arrow_head(page: &Page, i: usize) -> Option<(Point, bool)> {
    lead(page, i, triangle(page.paths.get(i)?)?.1)
}

/// A small triangle: its frame and its point, the corner across from the shortest side.
fn triangle(p: &Path) -> Option<(Rect, Point)> {
    let [a, b, c] = &p.segments[..] else { return None };
    let (a, b, c) = (is_line(a)?, is_line(b)?, is_line(c)?);
    let r = p.bounds()?;
    if dist(c.1, a.0) > TOUCH || size(r) > TRIANGLE {
        return None;
    }
    let q = [a.0, b.0, c.0];
    let k = (0..3).min_by(|i, j| dist(q[*i], q[(i + 1) % 3]).total_cmp(&dist(q[*j], q[(j + 1) % 3])))?;
    Some((r, q[(k + 2) % 3]))
}

#[cfg(test)]
mod tests;
