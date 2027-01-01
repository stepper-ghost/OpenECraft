//! Joints of conductors that a program draws with a slant: a branch shows by it which way its conductor goes. All its
//! ways are one potential, so the slant becomes the two lines over its corner.

use std::collections::BTreeSet;

use crate::labels::from_line;
use crate::page::{dist, Page, Path, Point, Segment};
use crate::strokes::axis;
use crate::symbols::{all_stretches, is_line, only_line, terminal_circle, Cells, Stretch};
use crate::wires::{width_of, Width, SKEW, TOUCH};

/// The slant of a joint on each axis, and how far it may be from 45°.
const SLANT: std::ops::RangeInclusive<f64> = 0.8..=3.05;
const EVEN: f64 = 0.1;
/// How far a conductor goes on from the joint at least.
const ON: f64 = 0.5;
/// The straight part of a branch, and the line it leaves when that ends at the slant: the bar of a contact is no longer.
const STRAIGHT: f64 = 2.05;
const TRUNK: f64 = 5.0;
/// How far from the end of that line something may be to hold it.
const HELD: f64 = 0.3;

/// The lines of an open path that consists of nothing else.
fn open_lines(p: &Path) -> Option<Vec<Stretch>> {
    p.segments.iter().map(is_line).collect::<Option<Vec<_>>>().filter(|l| !l.is_empty() && p.fill.is_none() && p.stroke.is_some())
}

/// The size on each axis of a slant as joints have it.
fn slant((a, b): Stretch) -> Option<f64> {
    let d = [(a[0] - b[0]).abs(), (a[1] - b[1]).abs()];
    (SLANT.contains(&d[0]) && SLANT.contains(&d[1]) && (d[0] - d[1]).abs() <= EVEN).then_some(d[0])
}

/// A sign of its own for a joint, written as two paths one after the other: a short line with the corner in its middle, and
/// from one end of it the slant to the branch, or two slants to both sides of a fork. Others write three: a half of the short
/// line, the way of the branch and the slant from that to the other side. The conductors on its ways may
/// have other colours, be dashed, or end soon at a terminal.
pub fn signs(page: &mut Page) {
    let look = |k: usize| page.paths[k].stroke.as_ref().map(|s| ((s.width * 1000.0).round() as i64, s.dash.is_empty()));
    let lines: Vec<(usize, Stretch)> = page.paths.iter().enumerate().filter(|(_, p)| p.fill.is_none() && p.stroke.is_some()).flat_map(|(k, p)| p.segments.iter().filter_map(is_line).map(move |l| (k, l))).filter(|l| axis(l.1).is_some()).collect();
    let cells = Cells::new(lines.iter().map(|l| l.1));
    let mut made: Vec<(usize, Vec<Segment>)> = Vec::new();
    let mut marks = Vec::new();
    for first in 1..page.paths.len() {
        for (of, short) in [(first, first - 1), (first - 1, first)] {
            let (p, q) = (&page.paths[of], &page.paths[short]);
            if p.z.abs_diff(q.z) != 1 || look(of) != look(short) || q.fill.is_some() {
                continue;
            }
            let Some(slants) = open_lines(p).filter(|l| l.len() <= 2) else { continue };
            let Some(size) = slants.iter().map(|l| slant(*l)).collect::<Option<Vec<_>>>().map(|s| s[0]) else { continue };
            let Some((a, b)) = only_line(q).filter(|l| (dist(l.0, l.1) - 2.0 * size).abs() <= EVEN) else { continue };
            let Some(k) = axis((a, b)) else { continue };
            let corner = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
            // The other ends of the slants when all begin at this end of the short line.
            let tips = |end: Point| -> Option<Vec<Point>> {
                slants.iter().map(|(c, d)| if dist(*c, end) <= TOUCH { Some(*d) } else { (dist(*d, end) <= TOUCH).then_some(*c) }).collect::<Option<Vec<_>>>().filter(|t| t.iter().all(|p| (p[k] - corner[k]).abs() <= EVEN))
            };
            let Some((start, other, tips)) = [(a, b), (b, a)].into_iter().find_map(|(s, o)| Some((s, o, tips(s)?))) else { continue };
            if tips.len() == 2 && dist(tips[0], tips[1]) < 1.9 * size {
                continue;
            }
            // Another line that goes on from there, away from the corner.
            let leads = |from: Point| {
                let far = [0, 1].map(|i| from[i] + (from[i] - corner[i]) / size * ON);
                cells.at(from).map(|i| &lines[i]).any(|(i, l)| *i != of && *i != short && from_line(from, l.0, l.1) <= TOUCH && from_line(far, l.0, l.1) <= TOUCH)
            };
            let fork = tips.len() == 2;
            if !tips.iter().chain([&other]).all(|t| leads(*t)) || !fork && !leads(start) {
                continue;
            }
            // With a conductor on the fourth side the corner would look like a crossing.
            let opposite = if fork { start } else { [0, 1].map(|i| 2.0 * corner[i] - tips[0][i]) };
            let past = [0, 1].map(|i| corner[i] + (opposite[i] - corner[i]) / size * ON);
            if cells.at(corner).map(|i| &lines[i]).any(|(i, l)| *i != of && *i != short && from_line(corner, l.0, l.1) <= TOUCH && from_line(past, l.0, l.1) <= TOUCH) {
                continue;
            }
            if fork {
                made.push((of, vec![Segment::Line(tips[0], tips[1])]));
                made.push((short, vec![Segment::Line(other, corner)]));
            } else {
                made.push((of, vec![Segment::Line(tips[0], corner)]));
            }
            marks.push(corner);
        }
    }
    for first in 2..page.paths.len() {
        // A half of the short line, the other way from the corner and the slant over it, each a path of its own.
        let of = [first - 2, first - 1, first];
        if of.windows(2).any(|w| page.paths[w[0]].z.abs_diff(page.paths[w[1]].z) != 1 || look(w[0]) != look(w[1])) || of.iter().any(|k| made.iter().any(|m| m.0 == *k)) {
            continue;
        }
        let Some([half, way, over]) = of.iter().map(|k| only_line(&page.paths[*k]).filter(|_| page.paths[*k].fill.is_none())).collect::<Option<Vec<_>>>().and_then(|l| <[Stretch; 3]>::try_from(l).ok()) else { continue };
        let (Some(k), Some(across), Some(size)) = (axis(half), axis(way), slant(over)) else { continue };
        let Some(corner) = [half.0, half.1].into_iter().find(|p| dist(*p, way.0).min(dist(*p, way.1)) <= SKEW) else { continue };
        let far = |l: Stretch| if dist(l.0, corner) <= SKEW { l.1 } else { l.0 };
        let (start, tip) = (far(half), far(way));
        let opposite = [0, 1].map(|i| 2.0 * corner[i] - start[i]);
        let over_it = dist(over.0, tip).max(dist(over.1, opposite)).min(dist(over.1, tip).max(dist(over.0, opposite))) <= EVEN;
        if k == across || !over_it || [half, way].iter().any(|l| (dist(l.0, l.1) - size).abs() > EVEN) {
            continue;
        }
        let goes_on = |from: Point| {
            let past = [0, 1].map(|i| from[i] + (from[i] - corner[i]) / size * ON);
            cells.at(from).map(|i| &lines[i]).any(|(i, l)| !of.contains(i) && from_line(from, l.0, l.1) <= TOUCH && from_line(past, l.0, l.1) <= TOUCH)
        };
        // With a conductor on the fourth side the corner would look like a crossing.
        let fourth = [0, 1].map(|i| corner[i] + (corner[i] - tip[i]) / size * ON);
        let crossed = cells.at(corner).map(|i| &lines[i]).any(|(i, l)| !of.contains(i) && from_line(corner, l.0, l.1) <= TOUCH && from_line(fourth, l.0, l.1) <= TOUCH);
        if crossed || ![start, tip, opposite].into_iter().all(goes_on) {
            continue;
        }
        made.push((of[2], vec![Segment::Line(corner, opposite)]));
        marks.push(corner);
    }
    for (k, segments) in made {
        page.paths[k].segments = segments;
    }
    page.joints.extend(marks);
}

/// How wide a line is, and its dashes.
type Pen = (Option<Width>, Vec<i64>);

fn pen(p: &Path) -> Pen {
    (width_of(p), p.stroke.iter().flat_map(|s| &s.dash).map(|d| (d * 100.0).round() as i64).collect())
}

/// An upright line and the path it belongs to.
struct Line {
    path: usize,
    at: Stretch,
    axis: usize,
    pen: Pen,
}

/// A line in a row through a point: from, to and the lines that make it.
struct Trunk {
    from: f64,
    to: f64,
    lines: BTreeSet<usize>,
}

/// The lines of one pen end to end through a point along an axis, those of one path left out.
fn trunk(lines: &[Line], cells: &Cells, p: Point, axis: usize, pen: &Pen, but: usize) -> Option<Trunk> {
    let mut out = Trunk { from: p[axis], to: p[axis], lines: BTreeSet::new() };
    let mut open = vec![p];
    while let Some(q) = open.pop() {
        for k in cells.at(q) {
            let l = &lines[k];
            if l.axis != axis || l.pen != *pen || l.path == but || (l.at.0[1 - axis] - p[1 - axis]).abs() > SKEW || from_line(q, l.at.0, l.at.1) > SKEW || !out.lines.insert(k) {
                continue;
            }
            for v in [l.at.0[axis], l.at.1[axis]] {
                let mut end = p;
                end[axis] = v;
                open.push(end);
                (out.from, out.to) = (out.from.min(v), out.to.max(v));
            }
        }
    }
    (!out.lines.is_empty()).then_some(out)
}

/// A conductor that leaves another one over a slant, both in one path or each a path of its own: the slant becomes the
/// line from the corner. The other conductor passes the corner or ends there, and goes on past the foot of the slant or to
/// something else. The blade of a contact and its bar, the point of an arrow and a cut corner have not all of that.
pub fn taps(page: &mut Page) {
    let paths: Vec<Option<Vec<Stretch>>> = page.paths.iter().map(open_lines).collect();
    let lines: Vec<Line> = paths.iter().enumerate().flat_map(|(k, l)| l.iter().flatten().map(move |l| (k, *l))).filter_map(|(path, at)| Some(Line { path, at, axis: axis(at)?, pen: pen(&page.paths[path]) })).collect();
    let slants: Vec<(usize, usize, Stretch, f64)> = paths.iter().enumerate().flat_map(|(k, l)| l.iter().flatten().enumerate().map(move |(n, l)| (k, n, *l))).filter_map(|(k, n, l)| Some((k, n, l, slant(l)?))).collect();
    if slants.is_empty() {
        return;
    }
    let cells = Cells::new(lines.iter().map(|l| l.at));
    // Everything there is, to see what a line ends at.
    let all: Vec<(usize, Stretch)> = page.paths.iter().enumerate().flat_map(|(k, p)| all_stretches(p).into_iter().map(move |l| (k, l))).collect();
    let around = Cells::new(all.iter().map(|l| l.1));
    let mut found: Vec<Tap> = Vec::new();
    for (k, n, (a, b), size) in slants {
        let Some(own) = &paths[k] else { continue };
        let pen = pen(&page.paths[k]);
        let mut ways = Vec::new();
        for (foot, start) in [(a, b), (b, a)] {
            // The straight part begins where the slant ends: the next line of the path, or one drawn alone.
            let straight: Vec<(usize, Point)> = if own.len() > 1 {
                let next = if start == b { (n == 0).then_some(1) } else { (n + 1 == own.len()).then(|| n - 1) };
                let far = next.map(|m| if start == b { own[m] } else { (own[m].1, own[m].0) }).filter(|l| dist(l.0, start) <= SKEW && axis(*l).is_some());
                far.map(|l| (k, l.1)).into_iter().collect()
            } else {
                cells.at(start).map(|i| &lines[i]).filter(|l| l.path != k && l.pen == pen).filter_map(|l| if dist(l.at.0, start) <= SKEW { Some((l.path, l.at.1)) } else { (dist(l.at.1, start) <= SKEW).then_some((l.path, l.at.0)) }).collect()
            };
            for (of, far) in straight {
                let Some(along) = axis((start, far)) else { continue };
                let across = 1 - along;
                let mut corner = start;
                corner[along] = foot[along];
                if (far[along] - start[along]) * (start[along] - foot[along]) <= 0.0 || dist(start, far) < STRAIGHT.max(size) {
                    continue;
                }
                let Some(t) = trunk(&lines, &cells, foot, across, &pen, k) else { continue };
                // How far it goes on past the corner, and past the foot.
                let (past, on) = if foot[across] > corner[across] { (corner[across] - t.from, t.to - foot[across]) } else { (t.to - corner[across], foot[across] - t.from) };
                if past < -SKEW {
                    continue;
                }
                let long = t.to - t.from;
                let mut end = foot;
                end[across] = if foot[across] > corner[across] { t.to } else { t.from };
                if on < size - EVEN || long <= TRUNK {
                    let held = around.at(end).map(|i| &all[i]).any(|(i, l)| *i != k && *i != of && !t.lines.iter().any(|m| lines[*m].path == *i) && from_line(end, l.0, l.1) <= HELD);
                    if !held || long <= TRUNK && past > TOUCH {
                        continue;
                    }
                }
                // A short line that leads from the corner to the circle of a terminal is no bar of a contact.
                let to_terminal = || past <= TOUCH && around.at(end).map(|i| &all[i]).any(|(i, l)| from_line(end, l.0, l.1) <= TOUCH && page.paths[*i].fill.is_none() && terminal_circle(&page.paths[*i]).is_some());
                // What else ends on the way would be joined. With a line on the other side the corner is a crossing, or
                // the bar that of a contact that opens.
                let beside = |p: Point| from_line(p, corner, start) <= TOUCH && dist(p, corner) > TOUCH && dist(p, start) > TOUCH;
                let other = |l: &Line| l.path != k && l.path != of && l.axis == along && from_line(corner, l.at.0, l.at.1) <= TOUCH;
                if cells.at(corner).chain(cells.at(start)).any(|i| !t.lines.contains(&i) && lines[i].path != k && lines[i].path != of && (beside(lines[i].at.0) || beside(lines[i].at.1)) || other(&lines[i]) && (past > TOUCH || long <= TRUNK && !to_terminal())) {
                    continue;
                }
                ways.push(Tap { path: k, line: n, corner, start, passed: past > TOUCH });
            }
        }
        if ways.len() == 1 {
            found.append(&mut ways);
        }
    }
    // Two branches at one corner of a line that goes on there would look like a crossing of it.
    let alone: Vec<bool> = found.iter().enumerate().map(|(i, t)| !t.passed || found.iter().enumerate().all(|(j, o)| i == j || dist(o.corner, t.corner) > TOUCH || dist(o.start, t.start) <= TOUCH)).collect();
    // From the back, as the slant goes and the straight part begins at the corner.
    for (t, _) in found.into_iter().zip(alone).filter(|t| t.1).rev() {
        let segments = &mut page.paths[t.path].segments;
        if segments.len() == 1 {
            segments[0] = Segment::Line(t.start, t.corner);
        } else {
            segments.remove(t.line);
            let next = t.line.saturating_sub(1);
            if let Segment::Line(a, b) = &mut segments[next] {
                *(if t.line == 0 { a } else { b }) = t.corner;
            }
        }
        page.joints.push(t.corner);
    }
}

/// A branch over a slant: its path and which line of that, the corner, and where the straight part begins.
struct Tap {
    path: usize,
    line: usize,
    corner: Point,
    start: Point,
    passed: bool,
}

#[cfg(test)]
mod tests;
