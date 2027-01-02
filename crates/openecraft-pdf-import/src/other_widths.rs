//! Conductors in other line widths than most: main circuits drawn thicker than control circuits, or each potential in
//! its own width. A width proves nothing, as outlines, walls and dimensions have widths too. So each net counts for
//! itself, by what is at its ends: every one of them leads to a terminal, a plug, a fuse, a contact or a reference,
//! there are two at least, and not all of them are contacts. Hoses lead from port to port in the same way; a text at
//! them tells.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::layers::Role;
use crate::page::{dist, Page, Path, Point, Rect, Segment, Text};
use crate::strokes::axis;
use crate::symbols::{self, is_line, Cells, Stretch};
use crate::wires::{self, width_of, Union, Width, SKEW, TOUCH};

/// How far beside the middle of what it leads to a conductor ends.
const BESIDE: f64 = 0.12;
/// How far the two sides of an arrow differ, and how far the lines of a contact are from one axis.
const EVEN: f64 = 0.2;
const IN_LINE: f64 = 0.1;
/// The least length of a net, how many lines one has at most, and how many may ask for it on one page.
const LEAST: f64 = 6.0;
const LINES: usize = 400;
const MANY: usize = 5000;
/// So many nets whose ends tell make their width one of conductors, where only boxes have more corners.
const PROVEN: usize = 5;
/// So many lines that lead from symbol to symbol or to another line do as well, if they are more than this share of all in their width.
const LEADING: usize = 5;
const LEADING_SHARE: f64 = 0.5;
/// The least length of a rail, and how many of them come from it.
const RAIL: f64 = 40.0;
const BRANCHES: usize = 3;
/// How many conductors end in dots at one in a width of its own.
const RAIL_DOTS: usize = 2;
/// The leg of a symbol between a conductor and what it leads to, and how many follow each other.
const LEG: f64 = 6.5;
const LEGS: usize = 2;
/// Terminals: the largest circle, the least part of it an arc shows, and the sides of a square.
const RADIUS: f64 = 1.3;
const HALF: f64 = 150.0;
const SQUARE: std::ops::RangeInclusive<f64> = 0.5..=2.2;
const SIDE: std::ops::RangeInclusive<f64> = 0.9..=2.3;
/// Plugs, fuses and the like: narrow boxes with the conductor at the middle of a short side.
const NARROW: std::ops::RangeInclusive<f64> = 0.4..=4.0;
const BOX: f64 = 12.0;
/// The largest filled arrow, the head of an open one along the line and beside it, and how far beyond the text stands.
const ARROW: f64 = 5.0;
const HEAD: std::ops::RangeInclusive<f64> = 0.5..=5.0;
const HEAD_BESIDE: std::ops::RangeInclusive<f64> = 0.3..=2.5;
const TEXT_BESIDE: f64 = 1.5;
const TEXT_BEYOND: std::ops::RangeInclusive<f64> = -1.0..=8.0;
/// The blade of a contact beside the line and along it, the gap it spans, and how much longer than this gap it is.
const BLADE_BESIDE: std::ops::RangeInclusive<f64> = 0.8..=6.0;
const BLADE: std::ops::RangeInclusive<f64> = 2.0..=14.0;
const GAP: std::ops::RangeInclusive<f64> = 1.0..=14.5;
const LONGER: std::ops::RangeInclusive<f64> = -2.5..=3.5;
/// The least size of the body of a device, and how far its edge is from its terminals.
const BODY: f64 = 5.0;
const EDGE: f64 = 1.2;
/// How far from the middle of a terminal its lines begin.
const NEAR_TERMINAL: f64 = 1.5;
/// Lines this close beside each other are drawings of things.
const CLOSE: f64 = 0.8;

/// What hoses are made of, as names of them say, those of hoses alone, and words for one.
const PLASTICS: [&str; 11] = ["PA", "PA6", "PA11", "PA12", "PU", "PUN", "PAN", "PLN", "PUR", "PTFE", "FEP"];
const HOSES: [&str; 3] = ["PUN", "PAN", "PLN"];
const WORDS: [&str; 4] = ["HOSE", "TUBING", "SCHLAUCH", "TUYAU"];
/// The outer diameter of one, how much smaller the inner one is, and its least.
const OUTER: std::ops::RangeInclusive<f64> = 3.0..=16.0;
const WALLS: std::ops::RangeInclusive<f64> = 1.0..=4.0;
const INNER: f64 = 2.0;
/// How far a text is beside its line, and beside the mark of a cable, where the type is below the name.
const ALONG: f64 = 1.5;
const AT_MARK: f64 = 3.5;

/// The text says that a line is a hose: its plastic with an outer and an inner diameter, or the word. Cables have plastic
/// sheaths too, with a number of cores and a cross-section: `PUR 3x0.75`.
fn names_hose(s: &str) -> bool {
    let s = s.to_uppercase().replace(',', ".");
    let words: Vec<&str> = s.split(|c: char| c.is_whitespace() || "-()".contains(c)).filter(|w| !w.is_empty()).collect();
    // Without the count before: 2xPA12 2x8/6.
    let bare = |w: &str| match w.split_once('X') {
        Some((n, rest)) if !n.is_empty() && !rest.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => rest.to_string(),
        _ => w.to_string(),
    };
    let plastic: Vec<String> = words.iter().map(|w| bare(w)).filter(|w| PLASTICS.contains(&w.as_str())).collect();
    let size = |w: &str| {
        let pair = |sep: char| w.split_once(sep).and_then(|(a, b)| Some((a.parse::<f64>().ok()?, b.parse::<f64>().ok()?))).filter(|p| OUTER.contains(&p.0));
        let inner = |(a, b): (f64, f64)| WALLS.contains(&(a - b)) && b >= INNER;
        pair('/').is_some_and(inner)
            // Two whole numbers may be cores and a cross-section in a cable with such a sheath.
            || pair('X').is_some_and(|p| inner(p) && p.0.fract() == 0.0 && p.1.fract() == 0.0) && !plastic.iter().any(|p| p == "PUR")
            || pair('X').is_some_and(|(a, b)| b > 0.0 && b <= a / 4.0) && plastic.iter().any(|p| HOSES.contains(&p.as_str()))
    };
    let sized = || words.iter().map(|w| w.strip_suffix("MM").unwrap_or(*w)).any(|w| w.strip_prefix(['Ø', '\u{2300}']).is_some_and(|d| d.parse::<f64>().is_ok()) || size(w) || size(&bare(w)));
    words.iter().any(|w| WORDS.contains(w)) || !plastic.is_empty() && !s.contains("MM²") && !s.contains("MM2") && sized()
}

struct Line {
    /// The left or upper end first.
    a: Point,
    b: Point,
    axis: usize,
    path: usize,
    width: Width,
}

impl Line {
    fn ends(&self) -> [Point; 2] {
        [self.a, self.b]
    }

    fn length(&self) -> f64 {
        self.b[self.axis] - self.a[self.axis]
    }

    fn holds(&self, p: Point) -> bool {
        (p[1 - self.axis] - self.a[1 - self.axis]).abs() <= TOUCH && self.a[self.axis] - TOUCH <= p[self.axis] && p[self.axis] <= self.b[self.axis] + TOUCH
    }

    /// How much of it lies between two places on its axis.
    fn within(&self, from: f64, to: f64) -> f64 {
        self.b[self.axis].min(from.max(to)) - self.a[self.axis].max(from.min(to))
    }
}

/// What a conductor may lead to.
#[derive(Clone, Copy)]
enum Mark {
    Ring(Point, f64),
    Square(Point),
    Contact,
    Other,
}

/// An end of a line and the way it points: along which axis, and whether to the right or down (1) or not (-1).
#[derive(Clone, Copy)]
struct End {
    at: Point,
    k: usize,
    way: f64,
}

impl End {
    fn of(l: &Line, last: bool) -> End {
        End { at: if last { l.b } else { l.a }, k: l.axis, way: if last { 1.0 } else { -1.0 } }
    }

    /// How far a point is ahead of it, and how far beside.
    fn ahead(&self, p: Point) -> f64 {
        (p[self.k] - self.at[self.k]) * self.way
    }

    fn beside(&self, p: Point) -> f64 {
        p[1 - self.k] - self.at[1 - self.k]
    }

    fn point(&self, ahead: f64) -> Point {
        let mut p = self.at;
        p[self.k] += self.way * ahead;
        p
    }
}

struct Sheet<'a> {
    page: &'a Page,
    lines: Vec<Line>,
    near: Cells,
    slants: Vec<Stretch>,
    near_slants: Cells,
    rings: Vec<(Point, f64)>,
    arcs: Vec<(Point, f64)>,
    squares: Vec<Rect>,
    /// The lines that are sides of squares.
    sides: HashSet<usize>,
    narrow: Vec<Rect>,
    triangles: Vec<[Point; 3]>,
    bodies: Vec<Rect>,
    /// The texts that name hoses.
    hoses: Vec<Rect>,
}

/// The upright rectangle a path draws, in one piece or in four lines.
fn rectangle(p: &Path) -> Option<Rect> {
    let r = p.bounds()?;
    match &p.segments[..] {
        [Segment::Rect(..)] => Some(r),
        [first, .., last] if matches!(p.segments.len(), 4 | 5) => {
            let ends = (is_line(first)?.0, is_line(last)?.1);
            (dist(ends.0, ends.1) <= TOUCH && wires::upright(&p.segments)).then_some(r)
        }
        _ => None,
    }
}

/// The solid outline of a device, of any form.
fn body(p: &Path) -> Option<Rect> {
    let round = p.segments.iter().any(|s| matches!(s, Segment::Arc { .. } | Segment::Bezier(_)));
    let closed = || p.segments.len() >= 4 && p.segments.first().and_then(Segment::ends).zip(p.segments.last().and_then(Segment::ends)).is_some_and(|(a, b)| dist(a.0, b.1) <= TOUCH);
    let solid = p.stroke.as_ref().is_none_or(|s| s.dash.is_empty()) && p.segments.len() <= 12 && !p.segments.iter().any(|s| matches!(s, Segment::Circle { .. }));
    p.bounds().filter(|r| solid && (round || matches!(p.segments[..], [Segment::Rect(..)]) || closed()) && r[2] - r[0] >= BODY && r[3] - r[1] >= BODY)
}

impl Sheet<'_> {
    fn of(page: &Page) -> Sheet<'_> {
        let (mut lines, mut slants) = (Vec::new(), Vec::new());
        for (path, p) in page.paths.iter().enumerate().filter(|p| p.1.fill.is_none()) {
            let Some(width) = width_of(p) else { continue };
            for (a, b) in p.segments.iter().filter_map(is_line).filter(|l| dist(l.0, l.1) > SKEW) {
                match axis((a, b)) {
                    Some(k) => lines.push(if a[k] <= b[k] { Line { a, b, axis: k, path, width } } else { Line { a: b, b: a, axis: k, path, width } }),
                    None => slants.push((a, b)),
                }
            }
        }
        let circles = |arcs: bool| -> Vec<(Point, f64)> {
            page.paths.iter().filter(|p| arcs != matches!(p.segments[..], [Segment::Circle { .. }])).flat_map(|p| {
                // A circle as dark inside as its rim is a dot.
                let open = p.fill.is_none() || (!arcs && p.stroke.as_ref().is_some_and(|s| Some(s.color) != p.fill));
                p.segments.iter().filter(move |_| open).filter_map(move |s| match s {
                    Segment::Circle { c, r } if !arcs && *r <= RADIUS => Some((*c, *r)),
                    Segment::Arc { c, r, start, end, .. } if arcs && *r <= RADIUS && end - start >= HALF => Some((*c, *r)),
                    _ => None,
                })
            }).collect()
        };
        // A whole circle in pieces: a reader makes arcs and curves of one that was drawn in four.
        let pieces = |p: &&Path| p.segments.len() > 1 && p.fill.is_none() && p.segments.iter().all(|s| matches!(s, Segment::Arc { .. } | Segment::Bezier(_)));
        let mut rings = circles(false);
        rings.extend(page.paths.iter().filter(pieces).filter_map(symbols::whole_circle).filter(|c| c.1 <= RADIUS));
        let boxes: Vec<(&Path, Rect, [f64; 2])> = page.paths.iter().filter_map(|p| rectangle(p).map(|r| (p, r, [r[2] - r[0], r[3] - r[1]]))).collect();
        let triangle = |p: &Path| {
            let [a, b, c] = &p.segments[..] else { return None };
            let (a, b, c) = (is_line(a)?, is_line(b)?, is_line(c)?);
            let r = p.bounds().filter(|_| p.fill.is_some() && dist(a.0, c.1) <= TOUCH)?;
            (r[2] - r[0] <= ARROW && r[3] - r[1] <= ARROW).then_some([a.0, b.0, c.0])
        };
        let mut out = Sheet {
            page,
            near: Cells::new(lines.iter().map(|l| (l.a, l.b))),
            near_slants: Cells::new(slants.iter().copied()),
            lines,
            slants,
            rings,
            arcs: circles(true),
            squares: boxes.iter().filter(|(p, _, d)| p.fill.is_none() && d.iter().all(|v| SQUARE.contains(v))).map(|b| b.1).collect(),
            sides: HashSet::new(),
            narrow: boxes.iter().filter(|(_, _, d)| NARROW.contains(&d[0].min(d[1])) && d[0].max(d[1]) <= BOX && d[0].max(d[1]) >= 2.0 * d[0].min(d[1])).map(|b| b.1).collect(),
            triangles: page.paths.iter().filter_map(triangle).collect(),
            bodies: page.paths.iter().filter_map(body).collect(),
            hoses: page.texts.iter().filter(|t| t.sure && names_hose(&t.text)).map(Text::bounds).collect(),
        };
        out.squares_of_lines();
        out
    }

    /// Small squares drawn side by side: three of them are enough, the edge of the device is the fourth.
    fn squares_of_lines(&mut self) {
        let small = |k: usize| SIDE.contains(&self.lines[k].length());
        let (mut sides, mut squares) = (HashSet::new(), Vec::new());
        for (n, l) in self.lines.iter().enumerate().filter(|l| small(l.0)) {
            let from = |p: Point| -> Vec<(usize, f64)> {
                self.near.at(p).filter(|j| small(*j) && self.lines[*j].axis != l.axis).filter_map(|j| {
                    let m = &self.lines[j];
                    if dist(m.a, p) <= TOUCH {
                        Some((j, m.length()))
                    } else {
                        (dist(m.b, p) <= TOUCH).then(|| (j, -m.length()))
                    }
                }).collect()
            };
            let others = from(l.b);
            for (i, d) in from(l.a) {
                if let Some((j, _)) = others.iter().find(|o| (o.1 - d).abs() <= TOUCH) {
                    sides.extend([n, i, *j]);
                    let mut r = [l.a[0], l.a[1], l.b[0], l.b[1]];
                    let side = if d < 0.0 { 1 - l.axis } else { 3 - l.axis };
                    r[side] += d;
                    squares.push(r);
                }
            }
        }
        self.sides = sides;
        self.squares.extend(squares);
    }

    /// The other ends of the slanted lines that begin at a point.
    fn slants_at(&self, p: Point) -> Vec<Point> {
        self.near_slants.at(p).filter_map(|i| {
            let (a, b) = self.slants[i];
            if dist(a, p) <= TOUCH { Some(b) } else { (dist(b, p) <= TOUCH).then_some(a) }
        }).collect()
    }

    /// The blade of a contact from one point to another: a triangle and an open arrow have a second one across from it.
    fn is_blade(&self, from: Point, to: Point, k: usize) -> bool {
        let (beside, along) = (to[1 - k] - from[1 - k], to[k] - from[k]);
        BLADE_BESIDE.contains(&beside.abs()) && BLADE.contains(&along.abs()) && !self.slants_at(from).iter().any(|q| (q[1 - k] - from[1 - k] + beside).abs() <= EVEN && (q[k] - to[k]).abs() <= EVEN)
    }

    /// Nothing is drawn on the axis from an end to a point ahead of it.
    fn is_gap(&self, e: End, to: Point) -> bool {
        let steps = (e.ahead(to) as usize) + 1;
        let on: BTreeSet<usize> = (0..=steps).flat_map(|n| self.near.at(e.point(n as f64))).collect();
        !on.iter().map(|i| &self.lines[*i]).any(|l| l.axis == e.k && e.beside(l.a).abs() <= IN_LINE && l.within(e.at[e.k], to[e.k]) > 0.3)
    }

    /// A contact across from the end: its blade begins here and leads to where another line goes on, or it comes from there.
    fn is_contact(&self, e: End) -> bool {
        let steps = GAP.end().ceil() as usize;
        let beyond: BTreeSet<usize> = (0..=steps).flat_map(|n| self.near.at(e.point(n as f64))).collect();
        let mut starts = beyond.iter().map(|i| &self.lines[*i]).filter(|l| l.axis == e.k && e.beside(l.a).abs() <= IN_LINE).map(|l| (if e.way > 0.0 { l.a } else { l.b }, l.length())).filter(|p| GAP.contains(&e.ahead(p.0)));
        starts.any(|(p, length)| {
            let fits = |from: Point, to: Point, sign: f64| self.is_blade(from, to, e.k) && LONGER.contains(&((to[e.k] - from[e.k]) * e.way * sign - e.ahead(p)));
            (self.slants_at(e.at).iter().any(|q| fits(e.at, *q, 1.0)) || length > 0.5 && self.slants_at(p).iter().any(|q| fits(p, *q, -1.0))) && self.is_gap(e, p)
        })
    }

    /// A text goes on in line from here: the name of a reference.
    fn is_named(&self, e: End, from: f64) -> bool {
        self.page.texts.iter().filter(|t| t.sure && t.role != Role::Apart && !t.text.trim().is_empty()).map(|t| t.bounds()).any(|r| {
            let gap = if e.way > 0.0 { r[e.k] } else { r[e.k + 2] };
            let across = e.at[1 - e.k];
            r[1 - e.k] - TEXT_BESIDE <= across && across <= r[3 - e.k] + TEXT_BESIDE && TEXT_BEYOND.contains(&((gap - from) * e.way))
        })
    }

    /// A line across the end that goes farther than this.
    fn is_crossed(&self, p: Point, k: usize, longer: f64) -> bool {
        self.near.at(p).map(|i| &self.lines[i]).any(|l| l.axis != k && l.holds(p) && l.length() > longer)
    }

    /// A filled arrow in line with the end, which is on it: whether it is a reference. That of a dimension points to a line
    /// across it.
    fn filled_arrow(&self, e: End) -> Option<bool> {
        let k = e.k;
        self.triangles.iter().find_map(|t| {
            let mut t = *t;
            t.sort_by(|a, b| e.beside(*a).abs().total_cmp(&e.beside(*b).abs()));
            let [tip, a, b] = t;
            let even = e.beside(tip).abs() <= BESIDE && (e.beside(a) + e.beside(b)).abs() <= 2.0 * BESIDE && (a[k] - b[k]).abs() <= BESIDE;
            let (from, to) = (e.ahead(tip).min(e.ahead(a)), e.ahead(tip).max(e.ahead(a)));
            if !even || from > TOUCH || to < -TOUCH {
                return None;
            }
            let end = e.point(to);
            Some(to > TOUCH && !self.is_crossed(end, k, 1.2 * (a[1 - k] - b[1 - k]).abs()) && self.is_named(e, end[k]))
        })
    }

    fn open_arrow(&self, e: End) -> Option<bool> {
        let head: Vec<Point> = self.slants_at(e.at).into_iter().filter(|p| HEAD.contains(&-e.ahead(*p)) && HEAD_BESIDE.contains(&e.beside(*p).abs())).collect();
        let even = |p: &Point, q: &Point| (e.beside(*p) + e.beside(*q)).abs() <= EVEN && (p[e.k] - q[e.k]).abs() <= EVEN;
        head.iter().any(|p| head.iter().any(|q| even(p, q) && dist(*p, *q) > 0.5)).then(|| !self.is_crossed(e.at, e.k, 0.0) && self.is_named(e, e.at[e.k]))
    }

    /// What is right at an end.
    fn mark(&self, e: End) -> Option<Mark> {
        let k = e.k;
        // A line ends at the rim of a circle or at its middle, or in the opening of a socket.
        let circle = |(c, r): &&(Point, f64)| e.beside(*c).abs() <= BESIDE && ((e.ahead(*c) - r).abs() <= TOUCH || e.ahead(*c).abs() <= TOUCH);
        let socket = |(c, r): &&(Point, f64)| e.beside(*c).abs() <= BESIDE && (e.ahead(*c) - r).abs() <= TOUCH + SKEW;
        let ring = |of: &(Point, f64)| Mark::Ring(of.0, of.1);
        let middle = |r: &Rect| [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0];
        let square = || self.squares.iter().find(|r| e.beside(middle(r)).abs() <= BESIDE && r[k] - TOUCH <= e.at[k] && e.at[k] <= r[k + 2] + TOUCH).map(|r| Mark::Square(middle(r)));
        let plug = || self.narrow.iter().any(|r| r[k + 2] - r[k] >= 2.0 * (r[3 - k] - r[1 - k]) && e.beside(middle(r)).abs() <= TOUCH && ((if e.way > 0.0 { r[k] } else { r[k + 2] }) - e.at[k]).abs() <= TOUCH + SKEW);
        if let Some(m) = self.rings.iter().find(circle).map(ring).or_else(square).or_else(|| self.arcs.iter().find(socket).map(ring)) {
            return Some(m);
        }
        if plug() {
            return Some(Mark::Other);
        }
        match self.filled_arrow(e).or_else(|| self.open_arrow(e)) {
            Some(reference) => reference.then_some(Mark::Other),
            None => self.is_contact(e).then_some(Mark::Contact),
        }
    }

    /// What is at the end of a line, a few legs of a symbol farther at most.
    fn led_to(&self, line: usize, last: bool) -> Option<Mark> {
        self.led_over(line, last, |l| l.width != self.lines[line].width)
    }

    /// The same over legs that fit.
    fn led_over(&self, line: usize, last: bool, fits: impl Fn(&Line) -> bool) -> Option<Mark> {
        let mut e = End::of(&self.lines[line], last);
        for _ in 0..LEGS {
            if let Some(m) = self.mark(e) {
                return Some(m);
            }
            let next = self.near.at(e.at).filter(|i| *i != line).map(|i| &self.lines[i]).filter(|l| l.axis == e.k && l.length() <= LEG && fits(l)).find_map(|l| {
                let (near, far) = if e.way > 0.0 { (l.a, l.b) } else { (l.b, l.a) };
                (dist(near, e.at) <= TOUCH).then_some(far)
            });
            e.at = next?;
        }
        self.mark(e)
    }

    /// The end is at the edge of a device and the line within it: it belongs to the device.
    fn is_inside(&self, e: End, c: Point) -> bool {
        let k = e.k;
        let inner = c[k] - 2.0 * e.way;
        self.bodies.iter().any(|b| b[1 - k] < c[1 - k] && c[1 - k] < b[3 - k] && (c[k] - b[k]).abs().min((c[k] - b[k + 2]).abs()) <= EDGE && b[k] < inner && inner < b[k + 2])
    }

    /// A conductor leaves a terminal to the side: this line may be the edge of the device from one terminal to the next.
    fn is_left_aside(&self, e: End, c: Point, r: f64) -> bool {
        self.near.at(c).chain(self.near.at(e.at)).map(|i| &self.lines[i]).any(|l| l.axis != e.k && l.length() >= 1.0 && (l.a[e.k] - c[e.k]).abs() <= TOUCH && l.ends().iter().any(|p| (p[1 - e.k] - c[1 - e.k]).abs() <= r + 0.2))
    }

    /// Lines lead on from a terminal to all four sides: a grid of things, as solar modules are drawn.
    fn is_crossing(&self, c: Point) -> bool {
        let far = |v: f64| v.abs() > NEAR_TERMINAL;
        let ways: HashSet<(usize, bool)> = self.near.at(c).map(|i| &self.lines[i]).filter(|l| l.length() >= 1.0 && (l.a[1 - l.axis] - c[1 - l.axis]).abs() <= TOUCH).flat_map(|l| {
            let (from, to) = (l.a[l.axis] - c[l.axis], l.b[l.axis] - c[l.axis]);
            [(from <= NEAR_TERMINAL && to > 0.0 && far(to)).then_some((l.axis, true)), (to >= -NEAR_TERMINAL && from < 0.0 && far(from)).then_some((l.axis, false))]
        }).flatten().collect();
        ways.len() == 4
    }

    /// The name of a hose stands along the line, so far beside it at most.
    fn is_told(&self, l: &Line, far: f64) -> bool {
        let k = l.axis;
        self.hoses.iter().any(|r| {
            let long = r[k + 2] - r[k];
            long > r[3 - k] - r[1 - k] && l.within(r[k], r[k + 2]) >= long / 2.0 && (r[1 - k] - l.a[1 - k]).max(l.a[1 - k] - r[3 - k]) <= far
        })
    }

    /// The lines are hoses: a name along one of them, or at the mark of a bundle, a line across it that leads to nothing.
    fn are_hoses(&self, of: &[usize]) -> bool {
        let ends_at_nothing = |n: usize| self.lines[n].ends().iter().all(|e| !self.near.at(*e).any(|i| i != n && self.lines[i].holds(*e)));
        let crossing = |l: &Line, m: &Line| {
            let mut p = l.a;
            p[l.axis] = m.a[l.axis];
            m.axis != l.axis && l.holds(p) && m.holds(p)
        };
        !self.hoses.is_empty()
            && (of.iter().any(|i| self.is_told(&self.lines[*i], ALONG))
                || (0..self.lines.len()).filter(|n| !of.contains(n) && self.is_told(&self.lines[*n], AT_MARK)).any(|n| of.iter().any(|i| crossing(&self.lines[*i], &self.lines[n])) && ends_at_nothing(n)))
    }

    /// The paths in these widths that are wholly within the outline of a device, with terminals at its edge: a picture of what
    /// is in it, and two of its terminals joined there are no conductor. An outline around such devices is that of a place.
    fn inside_devices(&self, widths: &BTreeSet<Width>) -> Vec<usize> {
        if widths.is_empty() {
            return Vec::new();
        }
        let at_edge = |r: &Rect, c: Point, half: f64| {
            let to = [c[0] - r[0], r[2] - c[0], c[1] - r[1], r[3] - c[1]];
            to.iter().all(|d| *d >= -half - TOUCH) && to.iter().any(|d| d.abs() <= half + TOUCH)
        };
        let terminals: Vec<(Point, f64)> = self.squares.iter().map(|r| ([(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0], (r[2] - r[0]) / 2.0)).chain(self.rings.iter().copied()).collect();
        let within = |r: &Rect, q: &Rect| r[0] < q[0] && r[1] < q[1] && q[2] < r[2] && q[3] < r[3];
        let large = |r: &Rect| r[2] - r[0] > LEG && r[3] - r[1] > LEG;
        let solid = |p: &&Path| p.stroke.as_ref().is_some_and(|s| s.dash.is_empty());
        let outlines: Vec<Rect> = self.page.paths.iter().filter(solid).filter_map(rectangle).filter(large).filter(|r| terminals.iter().filter(|t| at_edge(r, t.0, t.1)).count() >= 2).collect();
        let devices: Vec<&Rect> = outlines.iter().filter(|r| !outlines.iter().any(|q| within(r, q))).collect();
        let drawn = |p: &Path| may_be_wire(p) && width_of(p).is_some_and(|w| widths.contains(&w)) && p.bounds().is_some_and(|b| devices.iter().any(|r| within(r, &b)));
        (0..self.page.paths.len()).filter(|i| drawn(&self.page.paths[*i])).collect()
    }

    /// Another line runs close beside at least half of it.
    fn is_doubled(&self, l: &Line) -> bool {
        let middle = [(l.a[0] + l.b[0]) / 2.0, (l.a[1] + l.b[1]) / 2.0];
        l.length() >= 3.0 && self.near.at(middle).map(|i| &self.lines[i]).any(|m| {
            m.axis == l.axis && (SKEW..=CLOSE).contains(&(m.a[1 - l.axis] - l.a[1 - l.axis]).abs()) && m.within(l.a[l.axis], l.b[l.axis]) >= l.length() / 2.0
        })
    }
}

/// Lines that go round enclose something: more pieces between the places where they end than a tree has.
fn goes_round(lines: &[&Line]) -> bool {
    let mut places: Vec<Point> = Vec::new();
    for p in lines.iter().flat_map(|l| l.ends()) {
        if !places.iter().any(|q| dist(*q, p) <= 0.2) {
            places.push(p);
        }
    }
    let mut pieces: BTreeSet<(usize, usize)> = BTreeSet::new();
    for l in lines {
        let mut on: Vec<usize> = (0..places.len()).filter(|i| l.holds(places[*i])).collect();
        on.sort_by(|a, b| places[*a][l.axis].total_cmp(&places[*b][l.axis]));
        pieces.extend(on.windows(2).map(|w| (w[0].min(w[1]), w[0].max(w[1]))));
    }
    pieces.len() >= places.len()
}

/// An open run of upright lines, solid, of which nothing is known.
fn may_be_wire(p: &Path) -> bool {
    let lines: Option<Vec<Stretch>> = p.segments.iter().map(is_line).collect();
    p.role == Role::Open && p.fill.is_none() && p.stroke.as_ref().is_some_and(|s| s.dash.is_empty()) && lines.is_some_and(|l| {
        !l.is_empty() && l.iter().all(|s| axis(*s).is_some() || dist(s.0, s.1) <= SKEW) && l.windows(2).all(|w| dist(w[0].1, w[1].0) <= SKEW) && !(l.len() >= 3 && dist(l[0].0, l[l.len() - 1].1) <= TOUCH)
    })
}

/// Gives the paths of such nets the role of conductors. Where the lines of the form alone meet as conductors do, those of
/// the few conductors on the page are in the width of such a net, and it counts as on any other page.
pub fn mark(page: &mut Page) {
    if page.scan || page.crowded {
        return;
    }
    let mut known = wires::widths(&page.paths.iter().enumerate().collect::<Vec<_>>(), &page.symbol_widths);
    let others = |known: &BTreeSet<Width>| (0..page.paths.len()).filter(|i| may_be_wire(&page.paths[*i]) && width_of(&page.paths[*i]).is_some_and(|w| !known.contains(&w))).collect::<HashSet<usize>>();
    let open = others(&known);
    if open.is_empty() {
        return;
    }
    let sheet = Sheet::of(page);
    let mut found = nets(&sheet, &open);
    let mut own: BTreeSet<Width> = BTreeSet::new();
    if !known.is_empty() && known.iter().all(|w| page.form_widths.contains(w)) {
        own.extend(found.iter().flatten().filter_map(|i| width_of(&page.paths[*i])));
    }
    if !own.is_empty() {
        known.extend(&own);
        found = nets(&sheet, &others(&known));
    }
    let beside = wires::widths_beside_boxes(&page.paths.iter().enumerate().collect::<Vec<_>>(), &page.symbol_widths);
    let proven = |w: &Width| found.iter().filter(|n| n.iter().any(|i| width_of(&page.paths[*i]) == Some(*w))).count() >= PROVEN;
    own.extend(beside.into_iter().filter(|w| !known.contains(w) && proven(w)));
    own.extend(wires::widths_in_line(&page.paths.iter().enumerate().collect::<Vec<_>>(), &page.symbol_widths, &known));
    let leading = leading_widths(&sheet, &others(&known));
    let pictures = sheet.inside_devices(&leading);
    found.push(rails(&sheet, &known, &others(&known)));
    own.extend(leading);
    page.wire_widths = own.into_iter().collect();
    for i in found.into_iter().flatten() {
        page.paths[i].role = Role::Conductor;
    }
    for i in pictures {
        page.paths[i].role = Role::Apart;
    }
}

/// The rails in a width of their own: single long lines at which conductors end in dots. The side of a box, which may have
/// dots as well, has other lines at both its ends.
fn rails(sheet: &Sheet, known: &BTreeSet<Width>, open: &HashSet<usize>) -> BTreeSet<usize> {
    let mut dots: HashMap<usize, BTreeSet<[i64; 2]>> = HashMap::new();
    for r in sheet.page.paths.iter().filter(|p| wires::is_dot(p)).filter_map(Path::bounds) {
        let c = [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0];
        let here: Vec<usize> = sheet.near.at(c).filter(|i| sheet.lines[*i].holds(c)).collect();
        for &i in here.iter().filter(|i| open.contains(&sheet.lines[**i].path) && sheet.lines[**i].length() >= RAIL) {
            let ends = |l: &Line| known.contains(&l.width) && l.axis != sheet.lines[i].axis && l.ends().iter().any(|e| dist(*e, c) <= TOUCH);
            if here.iter().any(|j| ends(&sheet.lines[*j])) {
                dots.entry(i).or_default().insert(c.map(|v| (v / TOUCH).round() as i64));
            }
        }
    }
    let single = |i: usize| sheet.page.paths[sheet.lines[i].path].segments.len() == 1;
    let free = |i: usize| sheet.lines[i].ends().iter().any(|e| !sheet.near.at(*e).any(|j| j != i && sheet.lines[j].axis != sheet.lines[i].axis && sheet.lines[j].width == sheet.lines[i].width && sheet.lines[j].holds(*e)));
    dots.into_iter().filter(|(i, n)| n.len() >= RAIL_DOTS && single(*i) && free(*i)).map(|(i, _)| sheet.lines[i].path).collect()
}

/// The widths whose long lines lead to symbols, and those of the rails they come from. A rail with its name at the end leads
/// to nothing there, and no net with one is sure; but lines that do so one after the other are no outlines and no cells.
fn leading_widths(sheet: &Sheet, open: &HashSet<usize>) -> BTreeSet<Width> {
    let lines = &sheet.lines;
    let long: Vec<usize> = (0..lines.len()).filter(|i| open.contains(&lines[*i].path) && !sheet.sides.contains(i) && lines[*i].length() >= LEAST).collect();
    if long.len() > MANY {
        return BTreeSet::new();
    }
    let crossed = |i: usize, p: Point| sheet.near.at(p).filter(move |j| *j != i && lines[*j].axis != lines[i].axis && lines[*j].holds(p));
    let leads = |i: usize| {
        let marks = [false, true].map(|last| {
            let e = End::of(&lines[i], last);
            sheet.led_over(i, last, |_| true).filter(|m| match m {
                Mark::Ring(c, r) => !sheet.is_inside(e, *c) && !sheet.is_left_aside(e, *c, *r) && !sheet.is_crossing(*c),
                Mark::Square(c) => !sheet.is_inside(e, *c),
                Mark::Contact | Mark::Other => true,
            })
        });
        let known = |(p, m): (Point, &Option<Mark>)| m.is_some() || crossed(i, p).next().is_some();
        marks.iter().any(Option::is_some) && lines[i].ends().into_iter().zip(&marks).all(known) && !sheet.is_doubled(&lines[i]) && !sheet.are_hoses(&[i])
    };
    let leading: HashSet<usize> = long.iter().copied().filter(|i| leads(*i)).collect();
    // How many lines there are in each width, and how many of them do.
    let widths = |does: &dyn Fn(usize) -> bool, least: usize| -> BTreeSet<Width> {
        let mut count: BTreeMap<Width, [usize; 2]> = BTreeMap::new();
        for i in &long {
            let n = count.entry(lines[*i].width).or_default();
            *n = [n[0] + 1, n[1] + usize::from(does(*i))];
        }
        count.into_iter().filter(|(_, [all, n])| *n >= least && *n as f64 > LEADING_SHARE * *all as f64).map(|c| c.0).collect()
    };
    let mut found = widths(&|i| leading.contains(&i), LEADING);
    let mut branches: BTreeMap<usize, usize> = BTreeMap::new();
    for i in leading.iter().filter(|i| found.contains(&lines[**i].width)) {
        for j in lines[*i].ends().into_iter().flat_map(|p| crossed(*i, p).collect::<BTreeSet<_>>()) {
            *branches.entry(j).or_default() += 1;
        }
    }
    if !found.is_empty() {
        found.extend(widths(&|i| lines[i].length() >= RAIL && branches.get(&i).is_some_and(|n| *n >= BRANCHES), 1));
    }
    found
}

/// The paths among `open` that are conductors, by their nets.
fn nets(sheet: &Sheet, open: &HashSet<usize>) -> Vec<BTreeSet<usize>> {
    let lines = &sheet.lines;
    let ours: Vec<usize> = (0..lines.len()).filter(|i| open.contains(&lines[*i].path) && !sheet.sides.contains(i)).collect();
    if ours.len() > MANY {
        return Vec::new();
    }
    let is_ours: HashSet<usize> = ours.iter().copied().collect();
    let marks: BTreeMap<usize, [Option<Mark>; 2]> = ours.iter().map(|i| (*i, [false, true].map(|last| sheet.led_to(*i, last)))).collect();
    let mut same = Union::new(lines.len());
    // The ends without a mark, and whether something else is there: a net with one is not certain.
    let mut loose: Vec<usize> = Vec::new();
    for (i, m) in &marks {
        for p in lines[*i].ends().into_iter().zip(m).filter(|e| e.1.is_none()).map(|e| e.0) {
            // Where another line of a net leads to something, nothing else belongs to it.
            let marked = |j: usize| lines[j].ends().iter().zip(&marks[&j]).any(|(q, m)| m.is_some() && dist(*q, p) <= TOUCH);
            let on: Vec<usize> = sheet.near.at(p).filter(|j| j != i && is_ours.contains(j) && lines[*j].holds(p) && (lines[*j].width == lines[*i].width || lines[*j].axis != lines[*i].axis) && !marked(*j)).collect();
            on.iter().for_each(|j| same.join(*i, *j));
            if on.is_empty() {
                loose.push(*i);
            }
        }
    }
    let loose: HashSet<usize> = loose.into_iter().map(|i| same.find(i)).collect();
    let mut nets: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in ours {
        nets.entry(same.find(i)).or_default().push(i);
    }
    let sure = |of: &[usize]| {
        let ends: Vec<(End, Mark)> = of.iter().flat_map(|i| [false, true].into_iter().zip(marks[i]).filter_map(move |(last, m)| m.map(|m| (End::of(&lines[*i], last), m)))).collect();
        let drawing = |(e, m): &(End, Mark)| match m {
            Mark::Ring(c, r) => sheet.is_inside(*e, *c) || sheet.is_left_aside(*e, *c, *r) || sheet.is_crossing(*c),
            Mark::Square(c) => sheet.is_inside(*e, *c),
            Mark::Contact | Mark::Other => false,
        };
        ends.iter().any(|e| dist(e.0.at, ends[0].0.at) > TOUCH)
            // The outline of a large letter N has blades at both ends.
            && !ends.iter().all(|e| matches!(e.1, Mark::Contact))
            && of.len() <= LINES
            && of.iter().map(|i| lines[*i].length()).sum::<f64>() >= LEAST
            && !of.iter().any(|i| sheet.is_doubled(&lines[*i]))
            && !ends.iter().any(drawing)
            && !sheet.are_hoses(of)
            && !goes_round(&of.iter().map(|i| &lines[*i]).collect::<Vec<_>>())
    };
    let sure: Vec<Vec<usize>> = nets.into_iter().filter(|(n, of)| !loose.contains(n) && sure(of)).map(|n| n.1).collect();
    let taken: HashSet<usize> = sure.iter().flatten().copied().collect();
    // A path belongs to a net with all of its lines.
    let part: HashSet<usize> = is_ours.iter().filter(|i| !taken.contains(i)).map(|i| lines[*i].path).collect();
    sure.iter().map(|of| of.iter().map(|i| lines[*i].path).filter(|p| !part.contains(p)).collect()).collect()
}

#[cfg(test)]
mod tests;
