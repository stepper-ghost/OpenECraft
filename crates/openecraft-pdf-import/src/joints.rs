//! Joints of conductors that a program draws with a slant: a branch shows by it which way its conductor goes. All its
//! ways are one potential, so the slant becomes the two lines over its corner.

use crate::labels::from_line;
use crate::page::{dist, Page, Path, Point, Segment};
use crate::strokes::axis;
use crate::symbols::{is_line, only_line, Cells, Stretch};
use crate::wires::{SKEW, TOUCH};

/// The slant of a joint on each axis, and how far it may be from 45°.
const SLANT: std::ops::RangeInclusive<f64> = 0.8..=3.05;
const EVEN: f64 = 0.1;
/// How far a conductor goes on from the joint at least.
const ON: f64 = 0.5;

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
/// from one end of it the slant to the branch, or two slants to both sides of a fork. The conductors on its ways may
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
    for (k, segments) in made {
        page.paths[k].segments = segments;
    }
    page.joints.extend(marks);
}

#[cfg(test)]
mod tests;
