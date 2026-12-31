//! Mechanical linkages: the line that joins the blades of a switch with each other, with its knob or with its coil. It
//! runs across the way of the contacts, and many programs draw it as wide as conductors.

use crate::page::{dist, Page, Point, Segment};
use crate::ruled::Run;
use crate::symbols::Stretch;
use crate::wires::{SKEW, TOUCH};
use std::collections::{HashMap, HashSet};

/// How long a blade is, and how far its tip is off its leg: parts of its length and of its way along the leg.
const BLADE: std::ops::RangeInclusive<f64> = 2.0..=15.0;
const TIP: f64 = 0.12;
const SLANT: f64 = 0.75;
/// The shortest leg, and how far the fixed contact is from the tip along the leg.
const LEG: f64 = 0.3;
const FIXED: f64 = 2.5;
/// Which part of a blade a linkage meets.
const PART: std::ops::RangeInclusive<f64> = 0.1..=0.95;
/// How far before a blade a linkage may end, what still counts as its end, and the longest single dash.
const AHEAD: f64 = 3.0;
const AT_END: f64 = 0.3;
const DASH: f64 = 4.0;
/// A shorter line over a blade is the hook of its contact.
const HOOK: f64 = 2.0;

/// The arc of the pole of a breaker: how much of a circle it is in degrees, its radius, how far it is off the line of its
/// linkage, and how far from its top the linkage ends.
const ARC: std::ops::RangeInclusive<f64> = 120.0..=240.0;
const RADIUS: std::ops::RangeInclusive<f64> = 1.0..=5.0;
const OFF_TOP: f64 = 0.2;
const AT_TOP: f64 = 1.0;

/// The slanted line of a contact, and the axis along which its legs run.
struct Blade {
    tip: Point,
    root: Point,
    axis: usize,
}

/// The middle of an open arc, the axis on which its bulge points and the way it points.
struct Top {
    at: Point,
    axis: usize,
    way: f64,
}

/// How a line is drawn: solid, as one dash, or as several of them.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Drawn {
    Solid,
    Dash,
    Dashes,
}

/// The nets among `runs` that link contacts. `used`: paths of conductors. `paths`: those of a net.
pub fn linkages(page: &Page, used: &HashSet<usize>, runs: &[Run], paths: impl Fn(usize) -> Vec<usize>) -> HashSet<usize> {
    let (blades, tops) = (blades(page, used), tops(page));
    if blades.is_empty() && tops.is_empty() {
        return HashSet::new();
    }
    let how = |r: &Run| drawn(page, &paths(r.net));
    runs.iter().filter(|r| links(r, &blades, || how(r)) || from_top_to_top(r, &tops) && how(r) == Drawn::Dashes).map(|r| r.net).collect()
}

/// A straight run leads from the top of one arc to that of another one whose bulge points the same way: one of them it
/// leaves through its inside, as the linkage of a breaker does. Between two plugs a conductor meets both from outside.
fn from_top_to_top(run: &Run, tops: &[Top]) -> bool {
    let Some((at, k, from, to)) = straight(run) else { return false };
    let near = |end: f64| tops.iter().filter(move |t| t.axis == k && (t.at[1 - k] - at).abs() <= OFF_TOP && (t.at[k] - end).abs() <= AT_TOP);
    to - from > 2.0 * AT_TOP && near(from).any(|a| near(to).any(|b| a.way == b.way))
}

/// The middles of the open arcs that bulge along an axis.
fn tops(page: &Page) -> Vec<Top> {
    let top = |s: &Segment| {
        let Segment::Arc { c, r, start, end, .. } = s else { return None };
        if !ARC.contains(&(end - start).abs()) || !RADIUS.contains(r) {
            return None;
        }
        let (sin, cos) = ((start + end) / 2.0).to_radians().sin_cos();
        let v = [cos, sin];
        let axis = (0..2).find(|k| (r * v[1 - k]).abs() <= OFF_TOP)?;
        Some(Top { at: [c[0] + r * cos, c[1] + r * sin], axis, way: v[axis].signum() })
    };
    page.paths.iter().filter(|p| p.fill.is_none() && p.stroke.is_some()).flat_map(|p| &p.segments).filter_map(top).collect()
}

/// Where across a straight run is, the axis along which it goes, and from where to where.
fn straight(run: &Run) -> Option<(f64, usize, f64, f64)> {
    let (first, k) = run.lines.first().and_then(|l| Some((l.0, axis(*l)?)))?;
    let at = first[1 - k];
    if !run.lines.iter().all(|l| axis(*l) == Some(k) && (l.0[1 - k] - at).abs() <= SKEW) {
        return None;
    }
    let from = run.lines.iter().map(|l| l.0[k].min(l.1[k])).fold(f64::MAX, f64::min);
    let to = run.lines.iter().map(|l| l.0[k].max(l.1[k])).fold(f64::MIN, f64::max);
    Some((at, k, from, to))
}

/// A straight run links contacts when it crosses two blades, or one as a dashed line, or when it begins and ends at
/// one. A dashed line may also lead from one blade to a knob.
fn links(run: &Run, blades: &[Blade], drawn: impl Fn() -> Drawn) -> bool {
    let Some((at, k, from, to)) = straight(run) else { return false };
    let (mut over, mut before, mut after) = (0, false, false);
    for b in blades.iter().filter(|b| b.axis != k) {
        let part = (at - b.tip[1 - k]) / (b.root[1 - k] - b.tip[1 - k]);
        if !PART.contains(&part) {
            continue;
        }
        let x = b.tip[k] + part * (b.root[k] - b.tip[k]);
        over += usize::from(from + AT_END < x && x < to - AT_END);
        before |= from - AHEAD <= x && x <= from + AT_END;
        after |= to - AT_END <= x && x <= to + AHEAD;
    }
    over >= 2 || before && after || over == 1 && to - from > HOOK && drawn() >= Drawn::Dash || (before || after) && drawn() == Drawn::Dashes
}

fn drawn(page: &Page, paths: &[usize]) -> Drawn {
    let dashed = |i: &usize| page.paths[*i].stroke.as_ref().is_some_and(|s| !s.dash.is_empty());
    if !paths.is_empty() && paths.iter().all(dashed) {
        return Drawn::Dashes;
    }
    let mut pieces = 0;
    for s in paths.iter().flat_map(|i| &page.paths[*i].segments) {
        match s {
            Segment::Line(a, b) if dist(*a, *b) <= DASH => pieces += 1,
            _ => return Drawn::Solid,
        }
    }
    match pieces {
        0 => Drawn::Solid,
        1 => Drawn::Dash,
        _ => Drawn::Dashes,
    }
}

/// The axis along which a line runs.
fn axis((a, b): Stretch) -> Option<usize> {
    (0..2).find(|k| (a[1 - k] - b[1 - k]).abs() <= SKEW)
}

/// An end of a level or vertical line, its other end and its axis.
type Leg = (Point, Point, usize);

/// The slanted lines that go on in a leg at one end and have a fixed contact in line with it beyond the other.
fn blades(page: &Page, used: &HashSet<usize>) -> Vec<Blade> {
    let mut slanted: Vec<Stretch> = Vec::new();
    // By the square millimetre.
    let mut ends: HashMap<(i64, i64), Vec<Leg>> = HashMap::new();
    let cell = |p: Point| (p[0].round() as i64, p[1].round() as i64);
    for (i, p) in page.paths.iter().enumerate().filter(|(_, p)| p.fill.is_none() && p.stroke.is_some()) {
        for s in &p.segments {
            let Segment::Line(a, b) = s else { continue };
            match axis((*a, *b)) {
                Some(k) if dist(*a, *b) > LEG => [(*a, *b), (*b, *a)].into_iter().for_each(|(p, q)| ends.entry(cell(p)).or_default().push((p, q, k))),
                None if !used.contains(&i) && BLADE.contains(&dist(*a, *b)) => slanted.push((*a, *b)),
                _ => {}
            }
        }
    }
    let near = |p: Point, r: i64| {
        let (x, y) = cell(p);
        (x - r..=x + r).flat_map(move |i| (y - r..=y + r).map(move |j| (i, j))).filter_map(|c| ends.get(&c)).flatten()
    };
    slanted.into_iter().flat_map(|(a, b)| [(a, b), (b, a)]).filter_map(|(root, tip)| {
        let k = usize::from((root[1] - tip[1]).abs() > (root[0] - tip[0]).abs());
        let (along, off) = (root[k] - tip[k], (root[1 - k] - tip[1 - k]).abs());
        if off < TIP * dist(root, tip) || off > SLANT * along.abs() {
            return None;
        }
        let leg = near(root, 1).any(|(p, q, axis)| *axis == k && dist(*p, root) <= TOUCH && (q[k] - p[k]) * along.signum() > LEG);
        // Where the tip of a closed contact would be.
        let mut rest = root;
        rest[k] = tip[k];
        let fixed = || near(rest, 3).any(|(p, q, axis)| *axis == k && (p[1 - k] - root[1 - k]).abs() <= TOUCH && (p[k] - tip[k]).abs() <= FIXED && (q[k] - p[k]) * along.signum() < -LEG);
        (leg && fixed()).then_some(Blade { tip, root, axis: k })
    }).collect()
}

#[cfg(test)]
mod tests;
