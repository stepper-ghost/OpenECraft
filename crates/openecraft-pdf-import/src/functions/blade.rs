//! A contact by its drawing, as IEC 60617 has it: two legs on one axis with a gap between them and a blade that leaves
//! one of them aslant. It closes where the blade ends free beside the other leg, and opens where it rests on a bar of
//! that leg.

use crate::labels::from_line;
use crate::page::{dist, Page, Path, Point, Segment};
use crate::symbols::{Group, Stretch};
use openecraft_core::symbols::ContactKind;

/// A line runs along an axis of the sheet, and lies on that of the contact.
const STRAIGHT: f64 = 0.05;
const ON_AXIS: f64 = 0.15;
const JOINT: f64 = 0.12;
/// A blade along the axis, and how far it ends beside it at least.
const BLADE: std::ops::RangeInclusive<f64> = 2.0..=7.0;
const BESIDE: f64 = 0.8;
/// The gap, and how far the blade ends before or behind the other leg.
const GAP: f64 = 2.0;
const TIP: f64 = 1.0;
/// The half circle of a main contact, along the leg.
const HALF_CIRCLE: std::ops::RangeInclusive<f64> = 0.8..=3.0;
/// Something else reaches the blade, or a bar and a connection what they lead to.
const NEAR: f64 = 0.35;
/// What is drawn at the joint of the blade does not actuate it.
const FOOT: f64 = 1.0;

pub struct Contact {
    pub kind: ContactKind,
    /// Nothing else is drawn at its blade: no coupling, actuator or delay.
    pub alone: bool,
}

/// The straight lines of a segment; none of a curve.
fn straight(s: &Segment) -> Vec<Stretch> {
    match *s {
        Segment::Line(a, b) => vec![(a, b)],
        Segment::Rect(a, b) => {
            let c = [a, [b[0], a[1]], b, [a[0], b[1]]];
            (0..4).map(|k| (c[k], c[(k + 1) % 4])).collect()
        }
        _ => Vec::new(),
    }
}

/// The axis along which a line runs: 0 level, 1 upright.
fn axis(l: Stretch) -> Option<usize> {
    (0..2).find(|k| (l.0[1 - k] - l.1[1 - k]).abs() <= STRAIGHT)
}

/// The contact a symbol is; `None` where it is drawn otherwise or not clearly one.
pub fn contact(page: &Page, g: &Group) -> Option<Contact> {
    let paths = || g.paths.iter().map(|i| &page.paths[*i]);
    let plain = |p: &Path| p.fill.is_none() && p.stroke.as_ref().is_none_or(|s| s.dash.is_empty()) && p.segments.iter().all(|s| matches!(s, Segment::Line(..) | Segment::Rect(..)));
    if g.pins.len() != 2 || !paths().all(plain) {
        return None;
    }
    let lines: Vec<Stretch> = paths().flat_map(|p| &p.segments).flat_map(straight).filter(|l| dist(l.0, l.1) > STRAIGHT).collect();
    let slanted: Vec<Stretch> = lines.iter().copied().filter(|l| axis(*l).is_none()).collect();
    let [(a, b)] = slanted[..] else { return None };
    let (foot, tip, kind) = [(a, b, 0), (a, b, 1), (b, a, 0), (b, a, 1)].into_iter().find_map(|(foot, tip, k)| Some((foot, tip, read(&lines, g, foot, tip, k)?)))?;
    let (reached, alone) = surroundings(page, g, foot, tip);
    // A bar or a second throw may be drawn apart from the contact: it may be one that opens or a changeover.
    (kind != ContactKind::No || !reached).then_some(Contact { kind, alone })
}

/// The main contact of a contactor: one that closes, with the half circle at the end of its fixed leg that a switch and an
/// auxiliary contact do not have. What couples it with the others may be a part of its drawing.
pub fn main_contact(page: &Page, g: &Group) -> bool {
    let paths = || g.paths.iter().map(|i| &page.paths[*i]);
    if g.pins.len() != 2 || !paths().all(|p| p.fill.is_none() && p.stroke.as_ref().is_none_or(|s| s.dash.is_empty())) {
        return false;
    }
    let (round, plain): (Vec<&Segment>, Vec<&Segment>) = paths().flat_map(|p| &p.segments).partition(|s| matches!(s, Segment::Arc { .. } | Segment::Bezier(_)));
    if round.is_empty() || !plain.iter().all(|s| matches!(s, Segment::Line(..) | Segment::Rect(..))) {
        return false;
    }
    let lines: Vec<Stretch> = plain.into_iter().flat_map(straight).filter(|l| dist(l.0, l.1) > STRAIGHT).collect();
    let mut slanted = lines.iter().copied().filter(|l| axis(*l).is_none());
    let (Some((a, b)), None) = (slanted.next(), slanted.next()) else { return false };
    [(a, b, 0), (a, b, 1), (b, a, 0), (b, a, 1)].into_iter().any(|(foot, tip, k)| {
        let way = (tip[k] - foot[k]).signum();
        let ahead = |p: Point| (p[k] - foot[k]) * way;
        let at_blade = |p: Point| (FOOT..=ahead(tip) - FOOT).contains(&ahead(p));
        let own: Vec<Stretch> = lines.iter().copied().filter(|l| axis(*l) != Some(1 - k) || !at_blade(l.0)).collect();
        read(&own, g, foot, tip, k) == Some(ContactKind::No) && half_circle(&round, &own, foot, tip, k) && !surroundings(page, g, foot, tip).0
    })
}

/// Whether the curves are a half circle on the leg beyond the gap, from its end on, at the side of the blade.
fn half_circle(round: &[&Segment], lines: &[Stretch], foot: Point, tip: Point, k: usize) -> bool {
    let m = 1 - k;
    let (way, side) = ((tip[k] - foot[k]).signum(), (tip[m] - foot[m]).signum());
    let points: Vec<Point> = round.iter().flat_map(|s| match s {
        Segment::Arc { c, a, b, r, start, end } => {
            let (sin, cos) = ((start + end) / 2.0).to_radians().sin_cos();
            vec![*a, [c[0] + r * cos, c[1] + r * sin], *b]
        }
        Segment::Bezier(p) => crate::graphics::curve(p),
        _ => Vec::new(),
    }).collect();
    let extent = |along: usize, sign: f64| points.iter().map(|p| (p[along] - foot[along]) * sign).fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)));
    let ((from, to), (inner, outer)) = (extent(k, way), extent(m, side));
    let on_leg = |l: &&Stretch| axis(**l) == Some(k) && (l.0[m] - foot[m]).abs() <= ON_AXIS;
    let end = lines.iter().filter(on_leg).map(|l| ((l.0[k] - foot[k]) * way).min((l.1[k] - foot[k]) * way)).filter(|v| *v > JOINT).fold(f64::MAX, f64::min);
    HALF_CIRCLE.contains(&(to - from)) && (from - end).abs() <= JOINT && inner.abs() <= ON_AXIS && (2.0 * outer - (to - from)).abs() <= 2.0 * ON_AXIS
}

/// The kind of the contact with its legs along the axis `k` and a blade from `foot` to `tip`.
fn read(lines: &[Stretch], g: &Group, foot: Point, tip: Point, k: usize) -> Option<ContactKind> {
    let m = 1 - k;
    let (run, side) = (tip[k] - foot[k], tip[m] - foot[m]);
    if side.abs() < BESIDE || run.abs() <= side.abs() || !BLADE.contains(&run.abs()) {
        return None;
    }
    let ahead = |p: Point| (p[k] - foot[k]) * run.signum();
    let on_axis = |p: Point| (p[m] - foot[m]).abs() <= ON_AXIS;
    let (behind, before): (Vec<Point>, Vec<Point>) = g.pins.iter().map(|p| p.at).partition(|p| ahead(*p) <= NEAR);
    let ([near], [far]) = (&behind[..], &before[..]) else { return None };
    if !on_axis(*near) || !on_axis(*far) {
        return None;
    }
    let first = |l: &Stretch| ahead(l.0).min(ahead(l.1));
    let last = |l: &Stretch| ahead(l.0).max(ahead(l.1));
    let (legs, rest): (Vec<Stretch>, Vec<Stretch>) = lines.iter().copied().filter(|l| axis(*l).is_some()).partition(|l| axis(*l) == Some(k) && on_axis(l.0));
    let (back, forward): (Vec<Stretch>, Vec<Stretch>) = legs.into_iter().partition(|l| last(l) <= JOINT);
    let held = dist(*near, foot) <= NEAR || back.iter().any(|l| last(l).abs() <= JOINT);
    // Where the other leg ends at the gap.
    let end = forward.iter().map(first).fold(ahead(*far), f64::min);
    if !held || end < GAP || (end - run.abs()).abs() > TIP {
        return None;
    }
    match rest[..] {
        [] => Some(ContactKind::No),
        [bar] => {
            let beside = |p: Point| (p[m] - foot[m]) * side.signum();
            let (from, to) = (beside(bar.0).min(beside(bar.1)), beside(bar.0).max(beside(bar.1)));
            let on_leg = axis(bar) == Some(m) && (ahead(bar.0) - end).abs() <= JOINT && from.abs() <= JOINT;
            // The blade passes the bar or ends on it.
            (on_leg && to >= side.abs() * end / run.abs() - NEAR && run.abs() >= end - JOINT).then_some(ContactKind::Nc)
        }
        _ => None,
    }
}

/// Whether something else on the page reaches the free end of the blade, and whether nothing else comes to its middle.
fn surroundings(page: &Page, g: &Group, foot: Point, tip: Point) -> (bool, bool) {
    let (mut reached, mut alone) = (false, true);
    let long = dist(foot, tip);
    let frame = Segment::Line(foot, tip).bounds();
    let inner = |p: Point| from_line(p, foot, tip) <= NEAR && dist(p, foot) > FOOT && dist(p, tip) > FOOT;
    for s in page.paths.iter().enumerate().filter(|(i, _)| !g.paths.contains(i)).flat_map(|(_, p)| &p.segments) {
        let b = s.bounds();
        if b[0] > frame[2] + FOOT || b[2] < frame[0] - FOOT || b[1] > frame[3] + FOOT || b[3] < frame[1] - FOOT {
            continue;
        }
        if matches!(s, Segment::Circle { .. } | Segment::Arc { .. } | Segment::Bezier(_)) {
            alone &= b[0] > frame[2] || b[2] < frame[0] || b[1] > frame[3] || b[3] < frame[1];
        }
        for (a, b) in straight(s).into_iter().filter(|l| dist(l.0, l.1) > STRAIGHT) {
            let at = crossing((foot, tip), (a, b));
            reached |= from_line(tip, a, b) <= NEAR || at.is_some_and(|t| t >= 2.0 / 3.0);
            alone &= !inner(a) && !inner(b) && !at.is_some_and(|t| t * long > FOOT && (1.0 - t) * long > FOOT);
        }
    }
    (reached, alone)
}

/// How far along the first line, from 0 to 1, the second one crosses it.
fn crossing(l: Stretch, by: Stretch) -> Option<f64> {
    let side = |p: Point, q: Point, r: Point| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
    let (a, b) = (side(by.0, by.1, l.0), side(by.0, by.1, l.1));
    (a * b < 0.0 && side(l.0, l.1, by.0) * side(l.0, l.1, by.1) < 0.0).then(|| a / (a - b))
}

/// Whether the names of the connections say this kind too, by their second digits as in EN 50005; `None` without any.
/// Of a changeover contact only the half that closes may be drawn: `11`, `14`.
pub fn names_agree(names: &[String], kind: ContactKind) -> Option<bool> {
    let names: Vec<&[u8]> = names.iter().map(|n| n.trim().as_bytes()).filter(|n| !n.is_empty()).collect();
    let place = names.first()?.first()?;
    let digits: Option<Vec<u8>> = names.iter().map(|n| match n {
        [p, d] if p == place && matches!(p, b'1'..=b'9') && d.is_ascii_digit() => Some(*d),
        _ => None,
    }).collect();
    let Some(digits) = digits else { return Some(false) };
    let of = |own: &[u8]| digits.iter().all(|d| own.contains(d)) && digits.iter().any(|d| *d != b'1');
    let own = match kind {
        ContactKind::Nc => of(b"12") || *place == b'9' && of(b"56"),
        ContactKind::No => of(b"34") || of(b"14") || *place == b'9' && of(b"78"),
        _ => false,
    };
    Some(own && (digits.len() < 2 || digits[0] != digits[1]))
}

#[cfg(test)]
mod tests;
