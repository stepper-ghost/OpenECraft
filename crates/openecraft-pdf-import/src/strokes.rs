//! Drawing habits of CAD programs made plain before symbols and conductors are looked for: rings that fill a dot, lines a
//! trace off their axis, arcs over which a conductor passes another one, the element of an overload release drawn in
//! one line with its conductors, conductors drawn as dashes and dots, the dots in the gaps of a dashed line.

use crate::labels::from_line;
use crate::layers::Role;
use crate::page::{bounds, dist, union, within, Page, Path, Point, Rect, Segment};
use crate::symbols::{is_line, meet, only_line, terminal_circle, Stretch};
use crate::wires::{self, Union, SKEW, TOUCH};
use std::collections::{BTreeMap, HashMap, HashSet};

/// A dot of rings: its largest radius and the widest gap between two of them.
const RING: f64 = 1.0;
const RING_GAP: f64 = 0.35;
/// The same gap in widths of their pen.
const RING_PENS: f64 = 1.5;
/// How far the ends of a line may be off its axis, and in parts of its length.
const OFF_AXIS: f64 = 0.4;
const OFF_AXIS_SHARE: f64 = 0.015;
/// The way over another conductor: from one end of the arc to the other, how much of a half circle it is.
const HOP: std::ops::RangeInclusive<f64> = 1.0..=5.0;
const HALF: f64 = 0.15;
/// The same where the layer shows the arc to be a conductor.
const HOP_ON_LAYER: std::ops::RangeInclusive<f64> = 0.2..=12.0;
/// The point of an arrow drawn with an outline and lines across: its largest side and how many lines at least.
const HEAD: f64 = 5.0;
const HATCH: usize = 4;
/// A ring filled with triangles: how many sides they have at least, where between its middle and its rim the paper is looked
/// at, and how far they reach beyond the rim.
const FAN_SIDES: usize = 9;
const FAN_AT: f64 = 0.6;
const FAN_BEYOND: f64 = 0.06;
/// A bar filled with lines along or across it: its longest side, and the room between two lines beyond their width.
const BAR: f64 = 5.0;
const BAR_GAP: f64 = 0.01;
/// A round shape drawn as chords: how many an arc and a circle have at least, how far one turns from the last in degrees,
/// how much their lengths differ, the least radius and how far a corner is off the circle.
const CHORDS: usize = 6;
const CHORDS_AROUND: usize = 10;
const TURN: std::ops::RangeInclusive<f64> = 5.0..=46.0;
const CHORD_EQUAL: f64 = 0.15;
const CHORD_TRACE: f64 = 0.08;
const ROUND_LEAST: f64 = 0.4;
const OFF_ROUND: f64 = 0.05;
/// A circle in arcs and curves: its least radius, as the smaller ones of terminals are read as they are drawn, how many
/// parts it has, how much of its way round may be missing or double, and by how many degrees the points on it follow each other.
const ROUND_LARGE: f64 = 2.0;
const ROUND_PARTS: std::ops::RangeInclusive<usize> = 2..=16;
const ROUND_WAY: f64 = 0.03;
const ROUND_STEP: f64 = 5.0;
/// How far on both sides of its edge a line reaches that goes on into the circle.
const INTO: f64 = 0.2;
/// Corners that are the same point, and a chord without length.
const SAME: f64 = 0.01;
const NO_LENGTH: f64 = 0.02;
/// The element of an overload release: its sides, and the sides of the box around it.
const ELEMENT: std::ops::RangeInclusive<f64> = 1.0..=4.0;
const ELEMENT_BOX: std::ops::RangeInclusive<f64> = 2.0..=12.0;
/// A conductor of dashes and dots: how many numbers its pattern has at least, how long the line of a symbol is at least that
/// goes on from its end, the largest circle of a terminal and arrow of a reference, and the most such lines on a sheet.
const DOTTED: usize = 4;
const STUB: f64 = 0.3;
const STUB_GAP: f64 = 0.35;
const RIM: f64 = 1.5;
const TIP: f64 = 6.0;
const DOTTED_MOST: usize = 2000;
/// A line of dashes with a dot in each gap: how many dots follow each other in equal steps at least, how much the steps
/// differ and the longest one.
const BEADS: usize = 3;
const BEAD_EQUAL: f64 = 0.1;
const BEAD_STEP: f64 = 12.0;
/// A body drawn in one stroke with its leg: its sides, and in how many lines they are drawn.
const BODY_SIDE: std::ops::RangeInclusive<f64> = 1.0..=12.0;
const BODY_RING: std::ops::RangeInclusive<usize> = 4..=6;
/// All lines of one pen in one path: how many beside the points of arrows, how many of them are as long as a conductor at
/// least, and how far the short line through such a point reaches beyond it.
const PEN_LINES: std::ops::RangeInclusive<usize> = 3..=400;
const PEN_LONG: f64 = 6.0;
const PEN_CONDUCTORS: usize = 2;
const SHAFT: f64 = 0.5;
/// The same with the symbols among them: how many long lines stand in parts of their own, their least share of all it has
/// (the picture of a housing has more short ones), the least sides of the whole, and the most parts.
const PEN_APART: usize = 12;
const PEN_SHARE: f64 = 1.0 / 3.0;
const PEN_SIDE: f64 = 40.0;
const PEN_PARTS: usize = 2000;

pub fn tidy(page: &mut Page) {
    open_circles(page);
    fill_rings(page);
    fill_hatched(page);
    fill_bars(page);
    round_off(page);
    once_round(page);
    join_rings(page);
    beads(page);
    dots_and_dashes(page);
    over_others(page);
    branches(page);
    arrows_apart(page);
    pens_apart(page);
    apart(page);
    elements(page);
    crate::contacts::join(page);
}

/// The circle of a terminal filled with the colour of the paper is an open one: it hides what is below it, but it is no dot
/// that joins the conductors there.
fn open_circles(page: &mut Page) {
    let light = |c: &[u8; 3]| c.iter().all(|v| *v >= crate::hidden::LIGHT);
    for p in page.paths.iter_mut().filter(|p| p.fill.as_ref().is_some_and(light)) {
        let Some(s) = p.stroke.as_ref().filter(|s| !light(&s.color)) else { continue };
        // Nothing of the fill shows within a pen as wide as the circle.
        if terminal_circle(p).is_some() && p.bounds().is_some_and(|r| r[2] - r[0] > 2.0 * s.width) {
            p.fill = None;
        }
    }
}

/// A dot drawn as an open ring and, right before or after it, the filled triangles that cover the paper in it, becomes a
/// filled circle. Where paper shows within the ring, it is none.
fn fill_rings(page: &mut Page) {
    let mut gone: HashSet<usize> = HashSet::new();
    for i in 0..page.paths.len() {
        let p = &page.paths[i];
        let &[Segment::Circle { c, r }] = &p.segments[..] else { continue };
        if p.fill.is_some() || p.stroke.is_none() || r > RING {
            continue;
        }
        let of_ring = |from: usize, j: &usize| {
            let q = &page.paths[*j];
            let inside = q.bounds().is_some_and(|b| within(b, [c[0] - r, c[1] - r, c[0] + r, c[1] + r], FAN_BEYOND));
            inside && !gone.contains(j) && q.z.abs_diff(p.z) <= from.abs_diff(*j) && q.fill.is_some_and(|f| f.iter().any(|v| *v < crate::hidden::LIGHT)) && q.segments.iter().all(|s| is_line(s).is_some())
        };
        let after = || (i + 1..page.paths.len()).take_while(|j| of_ring(i, j)).collect::<Vec<usize>>();
        let before = || (0..i).rev().take_while(|j| of_ring(i, j)).collect::<Vec<usize>>();
        let covers = |ids: &Vec<usize>| {
            let sides: Vec<Vec<Stretch>> = ids.iter().map(|j| page.paths[*j].segments.iter().filter_map(is_line).collect()).collect();
            let inked = |at: Point| sides.iter().any(|l| l.iter().filter(|(a, b)| (a[1] > at[1]) != (b[1] > at[1]) && at[0] < a[0] + (at[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1])).count() % 2 == 1);
            // Aside of the axes, where the triangles meet.
            let around = (0..16).map(|k| (11.0 + 22.5 * f64::from(k)).to_radians().sin_cos());
            sides.iter().map(Vec::len).sum::<usize>() >= FAN_SIDES && around.into_iter().all(|(y, x)| inked([c[0] + FAN_AT * r * x, c[1] + FAN_AT * r * y]))
        };
        let Some(ids) = Some(after()).filter(covers).or_else(|| Some(before()).filter(covers)) else { continue };
        let fill = page.paths[ids[0]].fill;
        page.paths[i].fill = fill;
        gone.extend(ids);
    }
    if !gone.is_empty() {
        let mut k = 0..;
        page.paths.retain(|_| k.next().is_some_and(|k| !gone.contains(&k)));
    }
}

/// The point of an arrow filled with parallel lines, with or without a notch at its foot, becomes a filled triangle.
fn fill_hatched(page: &mut Page) {
    let mut paths = std::mem::take(&mut page.paths).into_iter().peekable();
    while let Some(mut p) = paths.next() {
        let Some((corners, frame)) = head(&p).zip(p.bounds()) else {
            page.paths.push(p);
            continue;
        };
        let (mut lines, mut z, mut along) = (Vec::new(), p.z, None);
        while let Some(q) = paths.next_if(|q| {
            let Some(k) = only_line(q).and_then(axis) else { return false };
            q.z.abs_diff(z) <= 1 && q.fill.is_none() && q.stroke == p.stroke && *along.get_or_insert(k) == k && q.bounds().is_some_and(|r| within(r, frame, SKEW))
        }) {
            z = q.z;
            lines.push(q);
        }
        if lines.len() >= HATCH {
            let [a, b, c] = corners;
            p.segments = vec![Segment::Line(a, b), Segment::Line(b, c), Segment::Line(c, a)];
            p.fill = p.stroke.as_ref().map(|s| s.color);
            lines.clear();
        }
        page.paths.push(p);
        page.paths.extend(lines);
    }
}

/// A small upright box filled with lines from side to side, none farther from the next than the pen is wide, as the contact
/// of a plug is drawn: on paper it is a filled one.
fn fill_bars(page: &mut Page) {
    let mut paths = std::mem::take(&mut page.paths).into_iter().peekable();
    while let Some(mut p) = paths.next() {
        let Some((r, pen)) = bar(&p) else {
            page.paths.push(p);
            continue;
        };
        let (mut lines, mut z, mut along) = (Vec::new(), p.z, None);
        while let Some(q) = paths.next_if(|q| {
            let Some((l, k)) = only_line(q).and_then(|l| Some((l, axis(l)?))) else { return false };
            let whole = (l.0[k].min(l.1[k]) - r[k]).abs() <= SKEW && (l.0[k].max(l.1[k]) - r[k + 2]).abs() <= SKEW;
            q.z.abs_diff(z) <= 1 && q.fill.is_none() && q.stroke == p.stroke && *along.get_or_insert(k) == k && whole && (r[1 - k] - SKEW..=r[3 - k] + SKEW).contains(&l.0[1 - k])
        }) {
            z = q.z;
            lines.push(q);
        }
        if let Some(k) = along.filter(|_| lines.len() >= HATCH) {
            let mut at: Vec<f64> = lines.iter().filter_map(only_line).map(|l| l.0[1 - k]).chain([r[1 - k], r[3 - k]]).collect();
            at.sort_by(f64::total_cmp);
            if at.windows(2).all(|w| w[1] - w[0] <= pen + BAR_GAP) {
                p.fill = p.stroke.as_ref().map(|s| s.color);
                lines.clear();
            }
        }
        page.paths.push(p);
        page.paths.extend(lines);
    }
}

/// The frame of a small upright box drawn as four lines, and the width of its pen.
fn bar(p: &Path) -> Option<(Rect, f64)> {
    let pen = p.stroke.as_ref().filter(|s| p.fill.is_none() && s.dash.is_empty())?.width;
    let lines: Vec<Stretch> = p.segments.iter().map(is_line).collect::<Option<_>>()?;
    let r = p.bounds()?;
    let around = lines.len() == 4 && (0..4).all(|k| axis(lines[k]).is_some_and(|x| axis(lines[(k + 1) % 4]) == Some(1 - x)) && dist(lines[k].1, lines[(k + 1) % 4].0) <= SKEW);
    (around && (r[2] - r[0]).max(r[3] - r[1]) <= BAR).then_some((r, pen))
}

/// Circles and arcs that some programs write as short chords, all in one path or each a path of its own, become round
/// again: the socket of a plug, the circle of a terminal.
fn round_off(page: &mut Page) {
    let all: Vec<Stretch> = page.paths.iter().flat_map(|p| p.segments.iter().filter_map(is_line)).collect();
    let mut paths = std::mem::take(&mut page.paths).into_iter().peekable();
    while let Some(mut p) = paths.next() {
        let solid = p.fill.is_none() && p.stroke.as_ref().is_some_and(|s| s.dash.is_empty());
        if let Some(round) = ring(&p.segments).filter(|round| solid && !goes_into(round, &all)) {
            p.segments = vec![round];
            page.paths.push(p);
            continue;
        }
        let Some(lines) = p.segments.iter().map(is_line).collect::<Option<Vec<Stretch>>>().filter(|l| solid && !l.is_empty()) else {
            page.paths.push(p);
            continue;
        };
        if lines.len() > 1 {
            if let Some(round) = corners(&lines).and_then(|c| on_circle(&c)) {
                p.segments = vec![round];
            }
            page.paths.push(p);
            continue;
        }
        // Single lines one after the other, each beginning where the last one ended.
        let mut row = vec![(p, lines[0])];
        while let Some(q) = paths.next_if(|q| {
            let (last, end) = &row[row.len() - 1];
            q.z.abs_diff(last.z) <= 1 && q.fill.is_none() && q.stroke == last.stroke && q.group == last.group && q.role == last.role && only_line(q).is_some_and(|l| dist(l.0, end.1) <= SAME)
        }) {
            let Some(line) = only_line(&q) else { break };
            row.push((q, line));
        }
        page.paths.extend(rounded(row));
    }
}

/// A line goes on from outside into the circle, as the conductor to the earth sign within one. At a motor it ends at the edge.
fn goes_into(round: &Segment, lines: &[Stretch]) -> bool {
    let Segment::Circle { c, r } = round else { return false };
    lines.iter().map(|l| (dist(l.0, *c), dist(l.1, *c))).any(|(a, b)| a.min(b) < r - INTO && a.max(b) > r + INTO)
}

/// The circle that arcs and curves draw together: with few decimals in the file they are not read as one, and the same
/// motor is drawn in other parts each time.
fn ring(segments: &[Segment]) -> Option<Segment> {
    if !ROUND_PARTS.contains(&segments.len()) {
        return None;
    }
    let parts: Vec<Vec<Point>> = segments.iter().map(on_curve).collect::<Option<_>>()?;
    let ends: Vec<Point> = parts.iter().flat_map(|q| [q[0], q[q.len() - 1]]).collect();
    // Each end meets the one of the next part.
    if ends.iter().any(|e| ends.iter().filter(|f| dist(**f, *e) <= OFF_ROUND).count() != 2) {
        return None;
    }
    let b = bounds(parts.iter().flatten().copied())?;
    let (c, r) = ([(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0], (b[2] - b[0] + b[3] - b[1]) / 4.0);
    let way: f64 = parts.iter().flat_map(|q| q.windows(2)).map(|w| dist(w[0], w[1])).sum();
    let round = r >= ROUND_LARGE && parts.iter().flatten().all(|p| (dist(*p, c) - r).abs() <= OFF_ROUND);
    (round && (way / (std::f64::consts::TAU * r) - 1.0).abs() <= ROUND_WAY).then_some(Segment::Circle { c, r })
}

/// Points along an arc or a curve; none for others.
fn on_curve(s: &Segment) -> Option<Vec<Point>> {
    match s {
        Segment::Arc { c, r, start, end, .. } => {
            let n = ((end - start).abs() / ROUND_STEP).ceil().clamp(1.0, 360.0) as usize;
            Some((0..=n).map(|i| {
                let (sin, cos) = (start + (end - start) * i as f64 / n as f64).to_radians().sin_cos();
                [c[0] + r * cos, c[1] + r * sin]
            }).collect())
        }
        Segment::Bezier(p) => {
            const PARTS: usize = 36;
            Some((0..=PARTS).map(|i| {
                let t = i as f64 / PARTS as f64;
                let u = 1.0 - t;
                [0, 1].map(|k| u * u * u * p[0][k] + 3.0 * u * u * t * p[1][k] + 3.0 * u * t * t * p[2][k] + t * t * t * p[3][k])
            }).collect())
        }
        _ => None,
    }
}

/// The lines of a row that are chords of a circle as one path, the others as they are.
fn rounded(row: Vec<(Path, Stretch)>) -> Vec<Path> {
    let mut out = Vec::new();
    let mut rest = row.into_iter().peekable();
    while let Some((mut p, first)) = rest.next() {
        // As many as are as long as the first one; what has no length is left out with them.
        let (mut own, mut lines) = (Vec::new(), vec![first]);
        while let Some((q, line)) = rest.next_if(|(_, l)| dist(l.0, l.1) <= NO_LENGTH || equal(dist(l.0, l.1), dist(first.0, first.1))) {
            own.push(q);
            lines.push(line);
        }
        if let Some(round) = corners(&lines).and_then(|c| on_circle(&c)) {
            p.segments = vec![round];
            own.clear();
        }
        out.push(p);
        out.extend(own);
    }
    out
}

fn equal(a: f64, b: f64) -> bool {
    (a - b).abs() <= (CHORD_EQUAL * a.max(b)).max(CHORD_TRACE)
}

/// The corners of lines that follow each other without a gap; none for others.
fn corners(lines: &[Stretch]) -> Option<Vec<Point>> {
    let mut out = vec![lines.first()?.0];
    for (a, b) in lines {
        let last = out[out.len() - 1];
        if dist(*a, last) > NO_LENGTH {
            return None;
        }
        if dist(*b, last) > NO_LENGTH {
            out.push(*b);
        }
    }
    Some(out)
}

/// The circle or the arc on which all these corners lie, about as far from each other, each the same way round.
fn on_circle(q: &[Point]) -> Option<Segment> {
    let n = q.len() - 1;
    let closed = n > 0 && dist(q[0], q[n]) <= NO_LENGTH;
    if n < if closed { CHORDS_AROUND } else { CHORDS } {
        return None;
    }
    let chords: Vec<f64> = q.windows(2).map(|w| dist(w[0], w[1])).collect();
    let (least, most) = chords.iter().fold((f64::MAX, 0.0_f64), |(a, b), c| (a.min(*c), b.max(*c)));
    let c = middle(if closed { [q[0], q[n / 3], q[2 * n / 3]] } else { [q[0], q[n / 2], q[n]] })?;
    let r = dist(c, q[0]);
    if !equal(least, most) || r < ROUND_LEAST || q.iter().any(|p| (dist(*p, c) - r).abs() > OFF_ROUND) {
        return None;
    }
    let angle = |p: Point| (p[1] - c[1]).atan2(p[0] - c[0]).to_degrees();
    let turns: Vec<f64> = q.windows(2).map(|w| (angle(w[1]) - angle(w[0]) + 180.0).rem_euclid(360.0) - 180.0).collect();
    let way = turns[0].signum();
    let around: f64 = turns.iter().map(|t| t * way).sum();
    if turns.iter().any(|t| !TURN.contains(&(t * way))) || around > 360.5 {
        return None;
    }
    if closed {
        return Some(Segment::Circle { c, r });
    }
    let (a, b) = if way > 0.0 { (q[0], q[n]) } else { (q[n], q[0]) };
    let start = angle(a).rem_euclid(360.0);
    Some(Segment::Arc { c, a, b, r, start, end: start + around })
}

/// The middle of the circle through three points; none for points in line.
fn middle([a, b, c]: [Point; 3]) -> Option<Point> {
    let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - a[0], c[1] - a[1]]);
    let d = 2.0 * (u[0] * v[1] - u[1] * v[0]);
    let (uu, vv) = (u[0] * u[0] + u[1] * u[1], v[0] * v[0] + v[1] * v[1]);
    (d.abs() > 1e-9).then(|| [a[0] + (v[1] * uu - u[1] * vv) / d, a[1] + (u[0] * vv - v[0] * uu) / d])
}

/// The corners of a small closed triangle, a notch in one of its sides left out.
fn head(p: &Path) -> Option<[Point; 3]> {
    let lines: Vec<Stretch> = p.segments.iter().map(is_line).collect::<Option<_>>()?;
    let r = p.bounds()?;
    if p.fill.is_some() || !(3..=4).contains(&lines.len()) || (r[2] - r[0]).max(r[3] - r[1]) > HEAD || (0..lines.len()).any(|k| dist(lines[k].1, lines[(k + 1) % lines.len()].0) > SKEW) {
        return None;
    }
    let mut q: Vec<Point> = lines.iter().map(|l| l.0).collect();
    if q.len() == 4 {
        let turn = |k: usize| {
            let [a, b, c] = [q[(k + 3) % 4], q[k], q[(k + 1) % 4]];
            (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0])
        };
        let turns: Vec<f64> = (0..4).map(turn).collect();
        let notch: Vec<usize> = (0..4).filter(|k| turns[*k] * turns.iter().sum::<f64>() < 0.0).collect();
        let [k] = notch[..] else { return None };
        q.remove(k);
    }
    q.try_into().ok()
}

/// The axis along which a line runs: 0 level, 1 upright.
pub fn axis((a, b): Stretch) -> Option<usize> {
    (0..2).find(|k| (a[1 - k] - b[1 - k]).abs() <= SKEW && (a[*k] - b[*k]).abs() > SKEW)
}

/// The half circles by which a conductor passes another one become straight.
fn over_others(page: &mut Page) {
    let lines: Vec<Stretch> = page.paths.iter().filter(|p| p.fill.is_none() && p.stroke.is_some()).flat_map(|p| p.segments.iter().filter_map(is_line)).collect();
    // The ends of all arcs: one may follow another.
    let chord = |p: &Path| -> Option<Stretch> {
        if p.fill.is_some() || p.stroke.is_none() || p.segments.is_empty() || p.segments.iter().any(|s| !matches!(s, Segment::Arc { .. } | Segment::Bezier(_))) {
            return None;
        }
        let (a, b) = (p.segments.first()?.ends()?.0, p.segments.last()?.ends()?.1);
        let k = axis((a, b))?;
        let r: Rect = p.segments.iter().map(Segment::bounds).reduce(union)?;
        let long = (a[k] - b[k]).abs();
        let deep = r[3 - k] - r[1 - k];
        let hop = if p.role == Role::Conductor { HOP_ON_LAYER } else { HOP };
        (hop.contains(&long) && (deep - long / 2.0).abs() <= HALF * long && (r[k + 2] - r[k] - long).abs() <= HALF * long).then_some((a, b))
    };
    let hops: Vec<(usize, Stretch)> = page.paths.iter().enumerate().filter_map(|(i, p)| Some((i, chord(p)?))).collect();
    let straight: Vec<(usize, Stretch)> = hops.into_iter().filter(|(_, (a, b))| {
        let Some(k) = axis((*a, *b)) else { return false };
        let middle = (a[k] + b[k]) / 2.0;
        let across = lines.iter().any(|(c, d)| axis((*c, *d)) == Some(1 - k) && (c[k] - middle).abs() <= HALF * (a[k] - b[k]).abs() && c[1 - k].min(d[1 - k]) < a[1 - k] - TOUCH && c[1 - k].max(d[1 - k]) > a[1 - k] + TOUCH);
        // A conductor leads on in the same line at both ends.
        let on = |p: Point, o: Point| lines.iter().any(|(c, d)| axis((*c, *d)) == Some(k) && [(c, d), (d, c)].into_iter().any(|(e, f)| dist(*e, p) <= TOUCH && (f[k] - p[k]) * (p[k] - o[k]) > 0.0));
        across && on(*a, *b) && on(*b, *a)
    }).collect();
    for (i, (a, b)) in straight {
        page.paths[i].segments = vec![Segment::Line(a, b)];
    }
}

/// A conductor that leaves another one over a slant, on the layer of the conductors: one of the two ways over the corner
/// is drawn already, the slant becomes the other one. A slant with none or both corners like that stays.
fn branches(page: &mut Page) {
    let lines: Vec<Stretch> = page.paths.iter().filter(|p| p.role == Role::Conductor).flat_map(|p| p.segments.iter().filter_map(is_line)).filter(|l| axis(*l).is_some()).collect();
    let drawn = |a: Point, b: Point| lines.iter().any(|l| axis(*l) == axis((a, b)) && from_line(a, l.0, l.1) <= TOUCH && from_line(b, l.0, l.1) <= TOUCH);
    // Another conductor that ends beside the slant would be joined with it.
    let free = |way: Stretch, slant: Stretch| {
        let on = |p: Point, l: Stretch| from_line(p, l.0, l.1) <= TOUCH;
        let others = lines.iter().filter(|l| !on(slant.0, **l) && !on(slant.1, **l));
        !others.flat_map(|l| [l.0, l.1]).any(|p| on(p, way) && dist(p, way.0) > TOUCH && dist(p, way.1) > TOUCH)
    };
    let mut corners = Vec::new();
    for s in page.paths.iter_mut().filter(|p| p.role == Role::Conductor).flat_map(|p| &mut p.segments) {
        let Some((a, b)) = is_line(s).filter(|l| axis(*l).is_none() && dist(l.0, l.1) > SKEW) else { continue };
        let ways: Vec<Stretch> = [[a[0], b[1]], [b[0], a[1]]].into_iter().filter_map(|c| if drawn(a, c) { Some((c, b)) } else { drawn(c, b).then_some((a, c)) }).collect();
        if let [(from, to)] = ways[..] {
            if free((from, to), (a, b)) {
                *s = Segment::Line(from, to);
                corners.push(if to == b { from } else { to });
            }
        }
    }
    page.joints.extend(corners);
}

/// An outline that ends with its first line drawn a second time goes round once: it is closed as any other one.
fn once_round(page: &mut Page) {
    for p in page.paths.iter_mut().filter(|p| p.segments.len() >= 4) {
        let Some(lines) = p.segments.iter().map(is_line).collect::<Option<Vec<Stretch>>>() else { continue };
        let (first, last) = (lines[0], lines[lines.len() - 1]);
        let again = dist(first.0, last.0) <= SKEW && dist(first.1, last.1) <= SKEW && dist(first.0, first.1) > TOUCH;
        if again && lines.windows(2).all(|w| dist(w[0].1, w[1].0) <= SKEW) {
            p.segments.pop();
        }
    }
}

/// The lines of an open path that goes on from each to the next.
fn open_run(p: &Path) -> Option<Vec<Stretch>> {
    let lines: Vec<Stretch> = p.segments.iter().map(is_line).collect::<Option<_>>()?;
    let (first, last) = (lines.first()?, lines.last()?);
    let single = lines.len() == 1;
    (single || dist(first.0, last.1) > TOUCH && lines.windows(2).all(|w| dist(w[0].1, w[1].0) <= SKEW) && lines.iter().all(|l| dist(l.0, l.1) > SKEW)).then_some(lines)
}

/// A neutral or protective conductor in dashes and dots, with its corners in one path or each stretch a path of its
/// own, is a conductor as any other one where every free end of the whole run leads to something: the line of a symbol
/// goes on there, or it ends at the circle of a terminal or in an arrow. Boxes around devices, lines that part a sheet,
/// middles of holes, linkages and the rulings of lists have ends that lead to nothing or none at all; they stay as they
/// are.
fn dots_and_dashes(page: &mut Page) {
    let dotted: Vec<(usize, Vec<Stretch>)> = page.paths.iter().enumerate().filter(|(_, p)| p.fill.is_none() && p.role != Role::Apart && p.stroke.as_ref().is_some_and(|s| s.dash.len() >= DOTTED)).filter_map(|(i, p)| Some((i, open_run(p)?))).collect();
    if dotted.is_empty() || dotted.len() > DOTTED_MOST {
        return;
    }
    let on = |p: Point, run: &[Stretch]| run.iter().any(|l| from_line(p, l.0, l.1) <= TOUCH);
    // The two ends of a path, each with the point before it.
    let tips = |run: &[Stretch]| {
        let (first, last) = (run[0], run[run.len() - 1]);
        [first, (last.1, last.0)]
    };
    let alike = |i: usize, j: usize| {
        let (a, b) = (page.paths[i].stroke.as_ref(), page.paths[j].stroke.as_ref());
        a.zip(b).is_some_and(|(a, b)| a.width == b.width && a.dash == b.dash)
    };
    let mut run: Vec<usize> = (0..dotted.len()).collect();
    for k in 0..dotted.len() {
        for m in 0..k {
            let ((i, a), (j, b)) = (&dotted[k], &dotted[m]);
            if run[k] != run[m] && alike(*i, *j) && (tips(a).iter().any(|t| on(t.0, b)) || tips(b).iter().any(|t| on(t.0, a))) {
                let (from, to) = (run[k], run[m]);
                run.iter_mut().filter(|r| **r == from).for_each(|r| *r = to);
            }
        }
    }
    let mut ends = vec![(0, true); dotted.len()];
    for (k, (_, l)) in dotted.iter().enumerate() {
        for (end, from) in tips(l) {
            if dotted.iter().enumerate().any(|(m, o)| m != k && run[m] == run[k] && on(end, &o.1)) {
                continue;
            }
            let of = &mut ends[run[k]];
            of.0 += 1;
            of.1 = of.1 && page.paths.iter().any(|p| leads_on(p, end, from));
        }
    }
    for (k, (i, _)) in dotted.iter().enumerate() {
        if let (2.., true) = ends[run[k]] {
            if let Some(s) = &mut page.paths[*i].stroke {
                s.dash.clear();
            }
        }
    }
}

/// Whether the solid path `p` takes a line on that comes from `from` and ends at `end`.
fn leads_on(p: &Path, end: Point, from: Point) -> bool {
    if p.role == Role::Apart || p.stroke.as_ref().is_some_and(|s| !s.dash.is_empty()) {
        return false;
    }
    let way = [end[0] - from[0], end[1] - from[1]];
    let goes_on = |(a, b): Stretch| {
        [(a, b), (b, a)].into_iter().any(|(a, b)| {
            let v = [b[0] - a[0], b[1] - a[1]];
            let size = way[0].hypot(way[1]) * v[0].hypot(v[1]);
            // The line of a symbol may begin a trace farther on in the same line.
            let before = || dist(end, a) <= STUB_GAP && ((a[0] - end[0]) * way[1] - (a[1] - end[1]) * way[0]).abs() <= TOUCH * way[0].hypot(way[1]);
            dist(a, b) >= STUB && dist(end, b) > TOUCH && (from_line(end, a, b) <= TOUCH || before()) && way[0] * v[0] + way[1] * v[1] > 0.0 && (way[0] * v[1] - way[1] * v[0]).abs() <= OFF_AXIS_SHARE * size
        })
    };
    let at_rim = |c: Point, r: f64| r <= RIM && (dist(end, c) - r).abs() <= TOUCH;
    let arrow = || p.fill.is_some() && p.segments.len() >= 2 && p.segments.iter().all(|s| is_line(s).is_some()) && p.bounds().is_some_and(|b| b[2] - b[0] <= TIP && b[3] - b[1] <= TIP && crate::page::holds(b, end, TOUCH));
    arrow() || p.segments.iter().any(|s| match s {
        Segment::Circle { c, r } | Segment::Arc { c, r, .. } => at_rim(*c, *r),
        _ => is_line(s).is_some_and(goes_on),
    })
}

/// Where a stroke changes between a line and the box at its end, as of a resistor and its leg: the lines on one side of
/// that place go once round an upright box and end where they began, the others come from outside.
fn at_body(lines: &[Stretch]) -> Option<usize> {
    let around = |part: &[Stretch]| -> Option<Rect> {
        let r = bounds(part.iter().flat_map(|l| [l.0, l.1]))?;
        let sides = [r[2] - r[0], r[3] - r[1]];
        let on_edge = |p: Point| (0..2).any(|k| (p[k] - r[k]).abs().min((p[k] - r[k + 2]).abs()) <= SKEW);
        let once = (part.iter().map(|l| dist(l.0, l.1)).sum::<f64>() - 2.0 * (sides[0] + sides[1])).abs() <= TOUCH;
        let ring = dist(part[0].0, part[part.len() - 1].1) <= TOUCH && part.iter().all(|l| axis(*l).is_some() && on_edge([(l.0[0] + l.1[0]) / 2.0, (l.0[1] + l.1[1]) / 2.0]));
        (ring && once && sides.iter().all(|s| BODY_SIDE.contains(s))).then_some(r)
    };
    let outside = |p: Point, r: Rect| (0..2).any(|k| p[k] < r[k] - TOUCH || p[k] > r[k + 2] + TOUCH);
    if lines.len() < 5 || !lines.windows(2).all(|w| dist(w[0].1, w[1].0) <= SKEW) {
        return None;
    }
    (1..lines.len()).find(|&k| {
        let (first, second) = lines.split_at(k);
        BODY_RING.contains(&second.len()) && around(second).is_some_and(|r| outside(first[k - 1].0, r)) || BODY_RING.contains(&k) && around(first).is_some_and(|r| outside(second[0].1, r))
    })
}

/// Some programs write all lines of one pen as one path, with the points of arrows at the ends of conductors among them.
/// For their slants all of these conductors would be parts of a symbol: each point becomes a path of its own, with the short
/// line through it. A path with any other slant, or with lines that go round, may be a symbol and stays.
fn arrows_apart(page: &mut Page) {
    for p in std::mem::take(&mut page.paths) {
        let lines: Option<Vec<Stretch>> = p.segments.iter().map(is_line).collect();
        let Some(lines) = lines.filter(|_| p.fill.is_none() && p.stroke.is_some() && p.role != Role::Apart) else {
            page.paths.push(p);
            continue;
        };
        let Some(points) = arrow_points(&lines) else {
            page.paths.push(p);
            continue;
        };
        let rest: Vec<usize> = (0..lines.len()).filter(|n| !points.iter().any(|q| q.contains(n))).collect();
        page.paths.extend(std::iter::once(&rest).chain(&points).map(|part| Path { segments: part.iter().map(|n| p.segments[*n].clone()).collect(), ..p.clone() }));
    }
}

/// The lines of each point of an arrow in a path that has nothing else but conductors.
fn arrow_points(lines: &[Stretch]) -> Option<Vec<Vec<usize>>> {
    let slants: Vec<usize> = (0..lines.len()).filter(|n| axis(lines[*n]).is_none() && dist(lines[*n].0, lines[*n].1) > SKEW).collect();
    let mut points: Vec<Vec<usize>> = Vec::new();
    for (n, i) in slants.iter().enumerate() {
        let used = |j: usize| points.iter().any(|q| q.contains(&j));
        if !used(*i) {
            let point = slants[n + 1..].iter().filter(|j| !used(**j)).find_map(|j| arrow_point(lines, *i, *j))?;
            points.push(point);
        }
    }
    let rest: Vec<Stretch> = (0..lines.len()).filter(|n| !points.iter().any(|q| q.contains(n))).map(|n| lines[n]).filter(|l| dist(l.0, l.1) > SKEW).collect();
    let conductors = PEN_LINES.contains(&rest.len()) && rest.iter().filter(|l| dist(l.0, l.1) >= PEN_LONG).count() >= PEN_CONDUCTORS;
    (!points.is_empty() && conductors && !goes_round(&rest)).then_some(points)
}

/// The lines of the point of an arrow with these two slants: a small closed triangle, even on both sides of a conductor that
/// begins at it and leads away to one side only. Any other line at it, as the bar of a diode, makes it something else.
fn arrow_point(lines: &[Stretch], i: usize, j: usize) -> Option<Vec<usize>> {
    let ends = |(a, b): Stretch| [(a, b), (b, a)];
    let (tip, foot, other) = ends(lines[i]).into_iter().find_map(|(a, b)| ends(lines[j]).into_iter().find(|e| dist(a, e.0) <= SKEW).map(|e| (a, b, e.1)))?;
    let m = axis((foot, other))?;
    let k = 1 - m;
    let r = bounds([tip, foot, other])?;
    if (foot[m] + other[m] - 2.0 * tip[m]).abs() > SKEW || (r[2] - r[0]).max(r[3] - r[1]) > HEAD {
        return None;
    }
    let base: Vec<usize> = (0..lines.len()).filter(|n| ends(lines[*n]).iter().any(|(a, b)| dist(*a, foot) <= SKEW && dist(*b, other) <= SKEW)).collect();
    if base.is_empty() {
        return None;
    }
    let span = |n: usize, k: usize| (lines[n].0[k].min(lines[n].1[k]), lines[n].0[k].max(lines[n].1[k]));
    let at: Vec<usize> = (0..lines.len()).filter(|n| *n != i && *n != j && !base.contains(n) && dist(lines[*n].0, lines[*n].1) > SKEW).filter(|n| (0..2).all(|k| span(*n, k).0 <= r[k + 2] + TOUCH && span(*n, k).1 >= r[k] - TOUCH)).collect();
    if at.iter().any(|n| axis(lines[*n]) != Some(k) || (lines[*n].0[m] - tip[m]).abs() > SKEW) {
        return None;
    }
    let (shaft, on): (Vec<usize>, Vec<usize>) = at.into_iter().partition(|n| span(*n, k).0 >= r[k] - SHAFT && span(*n, k).1 <= r[k + 2] + SHAFT);
    let before = on.iter().map(|n| r[k] - span(*n, k).0).reduce(f64::max)?;
    let after = on.iter().map(|n| span(*n, k).1 - r[k + 2]).reduce(f64::max)?;
    (before.min(after) <= SHAFT).then(|| [i, j].into_iter().chain(base).chain(shaft).collect())
}

/// Some programs write all a pen draws on the sheet as one path, the conductors with the blades of contacts and the circles of
/// lamps. Where the pen is lifted between them each part becomes a path of its own. What is no larger than a symbol, or has
/// hardly a long line in a part of its own, is one symbol and stays.
fn pens_apart(page: &mut Page) {
    for p in std::mem::take(&mut page.paths) {
        let Some(parts) = pen_parts(&p) else {
            page.paths.push(p);
            continue;
        };
        page.paths.extend(parts.into_iter().map(|segments| Path { segments, ..p.clone() }));
    }
}

/// What the pen draws without being lifted, where it draws conductors and symbols.
fn pen_parts(p: &Path) -> Option<Vec<Vec<Segment>>> {
    let solid = p.fill.is_none() && p.role != Role::Apart && p.stroke.as_ref().is_some_and(|s| s.dash.is_empty());
    if !solid || p.segments.len() <= PEN_APART || crate::wires::upright(&p.segments) {
        return None;
    }
    p.bounds().filter(|r| (0..2).all(|k| r[k + 2] - r[k] >= PEN_SIDE))?;
    let mut parts: Vec<Vec<Segment>> = Vec::new();
    let mut at: Option<Point> = None;
    for s in &p.segments {
        let ends = s.ends();
        match parts.last_mut().filter(|_| at.zip(ends).is_some_and(|(a, e)| dist(a, e.0) <= SKEW)) {
            Some(last) => last.push(s.clone()),
            None => parts.push(vec![s.clone()]),
        }
        at = ends.map(|e| e.1);
    }
    let long = |part: &&Vec<Segment>| crate::wires::upright(part) && part.iter().filter_map(is_line).any(|l| dist(l.0, l.1) >= PEN_LONG);
    let lines = parts.iter().filter(long).flatten().filter_map(is_line).filter(|l| dist(l.0, l.1) >= PEN_LONG).count();
    let drawn = parts.iter().filter(long).count() >= PEN_APART && lines as f64 >= PEN_SHARE * p.segments.len() as f64;
    (drawn && parts.len() <= PEN_PARTS).then_some(parts)
}

/// Upright lines that enclose something: two places on them are joined in two ways.
fn goes_round(lines: &[Stretch]) -> bool {
    let mut places: Vec<Point> = Vec::new();
    for p in lines.iter().flat_map(|l| [l.0, l.1]) {
        if !places.iter().any(|q| dist(*q, p) <= TOUCH) {
            places.push(p);
        }
    }
    let mut pieces = std::collections::BTreeSet::new();
    for l in lines {
        let Some(k) = axis(*l) else { continue };
        let mut on: Vec<usize> = (0..places.len()).filter(|n| from_line(places[*n], l.0, l.1) <= TOUCH).collect();
        on.sort_by(|a, b| places[*a][k].total_cmp(&places[*b][k]));
        pieces.extend(on.windows(2).map(|w| (w[0].min(w[1]), w[0].max(w[1]))));
    }
    let mut parts = Union::new(places.len());
    pieces.into_iter().any(|(a, b)| {
        let joined = parts.find(a) == parts.find(b);
        parts.join(a, b);
        joined
    })
}

/// Some programs write what lies end to end as one path: a conductor, the leg of a symbol and the symbol itself. It is
/// taken apart where the line goes straight on, and where it turns into the body of a symbol.
fn apart(page: &mut Page) {
    for mut p in std::mem::take(&mut page.paths) {
        let lines: Option<Vec<Stretch>> = p.segments.iter().map(is_line).collect();
        let Some(lines) = lines.filter(|l| l.len() >= 2 && p.fill.is_none() && p.stroke.is_some()) else {
            page.paths.push(p);
            continue;
        };
        let body = at_body(&lines);
        let mut parts: Vec<Vec<Segment>> = vec![Vec::new()];
        for (k, l) in lines.iter().enumerate() {
            let on = k > 0 && dist(lines[k - 1].1, l.0) <= SKEW && axis(*l).is_some_and(|x| axis(lines[k - 1]) == Some(x) && (l.1[x] - l.0[x]) * (lines[k - 1].1[x] - lines[k - 1].0[x]) > 0.0);
            if on || body == Some(k) {
                parts.push(Vec::new());
            }
            if let Some(last) = parts.last_mut() {
                last.push(Segment::Line(l.0, l.1));
            }
        }
        p.segments.clear();
        page.paths.extend(parts.into_iter().map(|segments| Path { segments, ..p.clone() }));
    }
}

/// The element of an overload release, a step aside and back in a conductor within a box, belongs to the box with what of
/// the conductor is in it. It would else be a conductor with corners past the device.
fn elements(page: &mut Page) {
    let boxes: Vec<(usize, Rect)> = page.paths.iter().enumerate().filter_map(|(i, p)| {
        let lines: Vec<Stretch> = p.segments.iter().map(is_line).collect::<Option<_>>()?;
        let r = p.bounds()?;
        (p.fill.is_none() && lines.len() == 4 && lines.iter().all(|l| axis(*l).is_some()) && dist(lines[0].0, lines[3].1) <= TOUCH && ELEMENT_BOX.contains(&(r[2] - r[0])) && ELEMENT_BOX.contains(&(r[3] - r[1]))).then_some((i, r))
    }).collect();
    let mut frames: Vec<Option<Rect>> = page.paths.iter().map(Path::bounds).collect();
    for (i, r) in boxes {
        let inside = |p: Point| r[0] + TOUCH < p[0] && p[0] < r[2] - TOUCH && r[1] + TOUCH < p[1] && p[1] < r[3] - TOUCH;
        let stroke = page.paths[i].stroke.clone();
        let near: Vec<(usize, Vec<Stretch>)> = page.paths.iter().enumerate().filter(|(j, p)| *j != i && frames[*j].is_some_and(|f| meet(f, r)) && p.fill.is_none() && p.stroke == stroke).filter_map(|(j, p)| {
            let lines: Vec<Stretch> = p.segments.iter().map(is_line).collect::<Option<_>>()?;
            lines.iter().any(|(a, b)| inside(*a) || inside(*b)).then_some((j, lines))
        }).collect();
        let all: Vec<Stretch> = near.iter().flat_map(|n| n.1.iter().copied()).collect();
        if !(0..2).any(|k| is_element(&all, k, inside)) {
            continue;
        }
        let mut inner = Vec::new();
        for (j, lines) in near {
            let mut outer = Vec::new();
            for l in lines {
                let (within, out) = cut(l, r);
                inner.extend(within.map(|l| Segment::Line(l.0, l.1)));
                outer.extend(out.into_iter().map(|l| Segment::Line(l.0, l.1)));
            }
            page.paths[j].segments = outer;
            frames[j] = page.paths[j].bounds();
        }
        let at = 2.min(page.paths[i].segments.len());
        page.paths[i].segments.splice(at..at, inner);
        frames[i] = page.paths[i].bounds();
    }
    page.paths.retain(|p| !p.segments.is_empty());
}

/// The lines in a box are one conductor along the axis `k` with one step aside and back.
fn is_element(lines: &[Stretch], k: usize, inside: impl Fn(Point) -> bool) -> bool {
    let m = 1 - k;
    let across: Vec<&Stretch> = lines.iter().filter(|l| axis(**l) == Some(m)).collect();
    let along: Vec<&Stretch> = lines.iter().filter(|l| axis(**l) == Some(k)).collect();
    if across.len() != 2 || across.len() + along.len() != lines.len() || !across.iter().all(|l| inside(l.0) && inside(l.1) && ELEMENT.contains(&dist(l.0, l.1))) {
        return false;
    }
    let from = |l: &Stretch| [l.0[m], l.1[m]];
    let row = from(across[0]).into_iter().find(|v| from(across[1]).iter().any(|w| (v - w).abs() <= TOUCH) && along.iter().any(|l| (l.0[m] - v).abs() <= TOUCH && !(inside(l.0) && inside(l.1))));
    let Some(row) = row else { return false };
    let (outside, step): (Vec<&Stretch>, Vec<&Stretch>) = along.into_iter().partition(|l| (l.0[m] - row).abs() <= TOUCH);
    let [side] = step[..] else { return false };
    let gap = (across[0].0[k] - across[1].0[k]).abs();
    // Nothing leads straight on past the step.
    let (low, high) = (across[0].0[k].min(across[1].0[k]), across[0].0[k].max(across[1].0[k]));
    let past = outside.iter().any(|l| l.0[k].min(l.1[k]) < high - TOUCH && l.0[k].max(l.1[k]) > low + TOUCH);
    ELEMENT.contains(&gap) && (dist(side.0, side.1) - gap).abs() <= TOUCH && !past
}

/// What of an upright line is in a box, and the rest.
fn cut((a, b): Stretch, r: Rect) -> (Option<Stretch>, Vec<Stretch>) {
    let Some(k) = axis((a, b)) else { return (Some((a, b)), Vec::new()) };
    let (low, high) = (a[k].min(b[k]), a[k].max(b[k]));
    let point = |v: f64| {
        let mut p = a;
        p[k] = v;
        p
    };
    let (from, to) = (low.max(r[k]), high.min(r[k + 2]));
    let within = (to - from > SKEW).then(|| (point(from), point(to)));
    let out = [(low, high.min(r[k])), (low.max(r[k + 2]), high)].into_iter().filter(|(u, v)| v - u > SKEW).map(|(u, v)| (point(u), point(v))).collect();
    (within, out)
}

/// A dot some programs fill with rings around one middle, each as far from the next as they are wide, becomes one.
fn join_rings(page: &mut Page) {
    let ring = |p: &Path| match p.segments[..] {
        [Segment::Circle { c, r }] if p.fill.is_none() => p.stroke.as_ref().filter(|s| s.dash.is_empty()).map(|s| (c, r, s.width)),
        _ => None,
    };
    let mut k = 0;
    while k < page.paths.len() {
        let Some((c, outer, pen)) = ring(&page.paths[k]) else {
            k += 1;
            continue;
        };
        let same = |p: &Path| p.stroke == page.paths[k].stroke && ring(p).is_some_and(|(o, ..)| dist(o, c) <= TOUCH / 2.0);
        let end = (k + 1..page.paths.len()).find(|j| !same(&page.paths[*j])).unwrap_or(page.paths.len());
        let mut radii: Vec<f64> = page.paths[k..end].iter().filter_map(|p| ring(p).map(|r| r.1)).collect();
        radii.sort_by(f64::total_cmp);
        let most = radii.last().copied().unwrap_or(outer);
        // Some leave a trace of white between them, but not as much as two thin circles of a terminal.
        let gap = RING_GAP.min(RING_PENS * pen);
        if radii.len() >= 2 && most <= RING && radii[0] <= gap && radii.windows(2).all(|w| w[1] - w[0] <= gap) {
            page.paths[k].segments = vec![Segment::Circle { c, r: most }];
            page.paths[k].fill = page.paths[k].stroke.as_ref().map(|s| s.color);
            page.paths.drain(k + 1..end);
            k += 1;
        } else {
            k = end;
        }
    }
}

/// An end of a line, its other end and the path.
type LineEnd = (Point, Point, usize);
/// Where a dot is along its line, its path, the ends of the dashes beside it and the path of one of them.
type Bead = (f64, usize, Stretch, usize);

/// The dots in the gaps of a dashed line, each a path of its own, belong to the line: they join nothing that crosses it
/// and are no symbols between two conductors. The dashes beside each end at its rim; together they become one line. A joint
/// lies on a line that goes on below it, or has a third line.
fn beads(page: &mut Page) {
    let dots: Vec<(usize, Rect)> = page.paths.iter().enumerate().filter(|(_, p)| wires::is_dot(p)).filter_map(|(i, p)| Some((i, p.bounds()?))).collect();
    if dots.len() < BEADS {
        return;
    }
    let cell = |p: Point| (p[0].round() as i64, p[1].round() as i64);
    let mut ends: HashMap<(i64, i64), Vec<LineEnd>> = HashMap::new();
    for (i, p) in page.paths.iter().enumerate().filter(|(_, p)| p.fill.is_none() && p.stroke.is_some()) {
        for (a, b) in p.segments.iter().filter_map(is_line) {
            ends.entry(cell(a)).or_default().push((a, b, i));
            ends.entry(cell(b)).or_default().push((b, a, i));
        }
    }
    let mut rows: BTreeMap<(usize, i64, i64), Vec<Bead>> = BTreeMap::new();
    for (dot, r) in dots {
        let (c, radius) = ([(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0], (r[2] - r[0]) / 2.0);
        let (x, y) = cell(c);
        let around = (-2..=2).flat_map(|i| (-2..=2).map(move |j| (x + i, y + j)));
        let near: Vec<&LineEnd> = around.filter_map(|q| ends.get(&q)).flatten().filter(|e| dist(e.0, c) <= radius + TOUCH).collect();
        let [&(a, from, i), &(b, to, j)] = near[..] else { continue };
        let Some(k) = axis((a, b)) else { continue };
        let (one, other) = (&page.paths[i], &page.paths[j]);
        let same = one.stroke == other.stroke && one.stroke.as_ref().map(|s| s.color) == page.paths[dot].fill;
        let at_rim = [a, b].iter().all(|p| (dist(*p, c) - radius).abs() <= TOUCH && (p[1 - k] - c[1 - k]).abs() <= SKEW) && (a[k] - c[k]) * (b[k] - c[k]) < 0.0;
        let away = [(a, from), (b, to)].iter().all(|l| axis(*l) == Some(k) && dist(l.1, c) > dist(l.0, c));
        if same && at_rim && away {
            rows.entry((k, (c[1 - k] * 10.0).round() as i64, (radius * 10.0).round() as i64)).or_default().push((c[k], dot, (a, b), i));
        }
    }
    let mut gone: HashSet<usize> = HashSet::new();
    for ((k, ..), mut row) in rows {
        row.sort_by(|a, b| a.0.total_cmp(&b.0));
        let equal = |w: &[Bead]| {
            let steps: Vec<f64> = w.windows(2).map(|p| p[1].0 - p[0].0).collect();
            steps.iter().all(|s| *s <= BEAD_STEP && (s - steps[0]).abs() <= BEAD_EQUAL)
        };
        let mut beads = vec![false; row.len()];
        for (n, _) in row.windows(BEADS).enumerate().filter(|(_, w)| equal(w)) {
            beads[n..n + BEADS].fill(true);
        }
        let row: Vec<_> = row.into_iter().zip(beads).filter(|b| b.1).map(|b| b.0).collect();
        let Some(&(_, _, (at, _), of)) = row.first() else { continue };
        let stroke = page.paths[of].stroke.clone();
        // The dots and the dashes along the line: from where to where, and the path.
        let mut parts: Vec<(f64, f64, usize)> = row.iter().map(|(_, dot, (a, b), _)| (a[k].min(b[k]), a[k].max(b[k]), *dot)).collect();
        let dashes = page.paths.iter().enumerate().filter(|(_, p)| p.fill.is_none() && p.stroke == stroke).filter_map(|(i, p)| Some((i, only_line(p)?)));
        parts.extend(dashes.filter(|(_, (a, b))| axis((*a, *b)) == Some(k) && (a[1 - k] - at[1 - k]).abs() <= SKEW && dist(*a, *b) <= BEAD_STEP).map(|(i, (a, b))| (a[k].min(b[k]), a[k].max(b[k]), i)));
        parts.sort_by(|a, b| a.0.total_cmp(&b.0));
        while let Some(&(from, mut to, _)) = parts.first() {
            let mut n = 1;
            while parts.get(n).is_some_and(|p| p.0 <= to + TOUCH) {
                to = to.max(parts[n].1);
                n += 1;
            }
            let line: Vec<usize> = parts.drain(..n).map(|p| p.2).collect();
            let Some(&first) = line.iter().find(|i| page.paths[**i].fill.is_none()).filter(|_| line.iter().any(|i| page.paths[*i].fill.is_some())) else { continue };
            let end = |v: f64| if k == 0 { [v, at[1]] } else { [at[0], v] };
            page.paths[first].segments = vec![Segment::Line(end(from), end(to))];
            gone.extend(line.into_iter().filter(|i| *i != first));
        }
    }
    let mut k = 0;
    page.paths.retain(|_| {
        k += 1;
        !gone.contains(&(k - 1))
    });
}

/// A long line that is off its axis by a trace, as conductors drawn without a grid are, becomes two on it with a step
/// in the middle. Its ends stay where they are.
pub fn square_up(page: &mut Page) {
    for p in page.paths.iter_mut().filter(|p| p.fill.is_none() && p.stroke.is_some()) {
        let Some((a, b)) = only_line(p) else { continue };
        let d = [(b[0] - a[0]).abs(), (b[1] - a[1]).abs()];
        let (off, k) = if d[0] < d[1] { (d[0], 0) } else { (d[1], 1) };
        if off <= SKEW || off > OFF_AXIS || off > OFF_AXIS_SHARE * d[1 - k] {
            continue;
        }
        let half = (a[1 - k] + b[1 - k]) / 2.0;
        let on = |p: Point| if k == 0 { [p[0], half] } else { [half, p[1]] };
        p.segments = vec![Segment::Line(a, on(a)), Segment::Line(on(a), on(b)), Segment::Line(on(b), b)];
    }
}

#[cfg(test)]
mod tests;
