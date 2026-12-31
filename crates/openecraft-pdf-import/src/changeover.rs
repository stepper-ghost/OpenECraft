//! A changeover contact by its drawing, as IEC 60617 has it: a blade from its common connection to one of two others,
//! at which it rests. A project takes the common connection first, then the one that opens, then the one that closes.

use crate::labels::from_line;
use crate::page::{dist, Page, Point, Segment};
use crate::symbols::{Group, Stretch};

const STRAIGHT: f64 = 0.05;
const ON_AXIS: f64 = 0.15;
const JOINT: f64 = 0.12;
/// A blade along the axis, and how far it ends beside it at least.
const BLADE: std::ops::RangeInclusive<f64> = 2.0..=7.0;
const BESIDE: f64 = 0.8;
/// Lines of one throw and its connection meet this closely.
const MEETS: f64 = 0.3;
/// How far the throws are from the height of the end of the blade, the one it rests at from it at most, and the other
/// one at least.
const HEIGHT: f64 = 1.2;
const RESTS: f64 = 0.7;
const APART: f64 = 1.2;
/// The connection of the common leg is at the joint of the blade.
const NEAR: f64 = 0.35;
/// What is drawn this close to the ends of the blade does not actuate it.
const FOOT: f64 = 1.0;

/// The connections of a changeover contact in the order of a project: common, opening, closing. `None` where the symbol
/// is drawn otherwise, something moves its blade or a name says something else.
pub fn drawn(page: &Page, g: &Group, names: &[String]) -> Option<[usize; 3]> {
    if g.pins.len() != 3 {
        return None;
    }
    let mut lines: Vec<Stretch> = Vec::new();
    for p in g.paths.iter().map(|i| &page.paths[*i]) {
        if p.fill.is_some() || p.stroke.as_ref().is_some_and(|s| !s.dash.is_empty()) {
            return None;
        }
        for s in &p.segments {
            let Segment::Line(a, b) = *s else { return None };
            if dist(a, b) > STRAIGHT {
                lines.push((a, b));
            }
        }
    }
    let axis = |l: &Stretch| (0..2).find(|k| (l.0[1 - k] - l.1[1 - k]).abs() <= STRAIGHT);
    let slanted: Vec<Stretch> = lines.iter().copied().filter(|l| axis(l).is_none()).collect();
    let [(a, b)] = slanted[..] else { return None };
    lines.retain(|l| axis(l).is_some());
    let order = [(a, b, 0), (a, b, 1), (b, a, 0), (b, a, 1)].into_iter().find_map(|(foot, tip, k)| read(&lines, g, foot, tip, k))?;
    (!moved(page, g, a, b) && agrees(names, order)).then_some(order)
}

/// The order of the connections of the contact with its common leg along the axis `k` and a blade from `foot` to `tip`.
fn read(lines: &[Stretch], g: &Group, foot: Point, tip: Point, k: usize) -> Option<[usize; 3]> {
    let m = 1 - k;
    let (run, side) = (tip[k] - foot[k], tip[m] - foot[m]);
    if side.abs() < BESIDE || run.abs() <= side.abs() || !BLADE.contains(&run.abs()) {
        return None;
    }
    let ahead = |p: Point| (p[k] - foot[k]) * run.signum();
    let at = |i: usize| g.pins[i].at;
    let common: Vec<usize> = (0..3).filter(|i| (at(*i)[m] - foot[m]).abs() <= ON_AXIS && ahead(at(*i)) <= NEAR).collect();
    let [common] = common[..] else { return None };
    let is_back = |l: &&Stretch| [l.0, l.1].iter().all(|p| (p[m] - foot[m]).abs() <= ON_AXIS && ahead(*p) <= JOINT);
    let back = lines.iter().filter(is_back).any(|l| ahead(l.0).max(ahead(l.1)).abs() <= JOINT);
    if !back && dist(at(common), foot) > NEAR {
        return None;
    }
    let throws: Vec<&Stretch> = lines.iter().filter(|l| !is_back(l)).collect();
    // The points of a throw: its connection and the ends of the lines that lead on from it.
    let mut taken = vec![false; throws.len()];
    let mut spots = |from: usize| {
        let mut points = vec![at(from)];
        while let Some(i) = (0..throws.len()).find(|i| !taken[*i] && points.iter().any(|p| dist(throws[*i].0, *p).min(dist(throws[*i].1, *p)) <= MEETS)) {
            taken[i] = true;
            points.extend([throws[i].0, throws[i].1]);
        }
        let near = points.iter().map(|p| from_line(*p, foot, tip)).fold(f64::INFINITY, f64::min);
        let high = points.iter().map(|p| (ahead(*p) - run.abs()).abs()).fold(f64::INFINITY, f64::min);
        (from, near, high)
    };
    let others: Vec<(usize, f64, f64)> = (0..3).filter(|i| *i != common).map(&mut spots).collect();
    let &[one, other] = &others[..] else { return None };
    if taken.contains(&false) || one.2.max(other.2) > HEIGHT {
        return None;
    }
    let (rests, free) = if one.1 <= other.1 { (one, other) } else { (other, one) };
    (rests.1 <= RESTS && free.1 >= APART).then_some([common, rests.0, free.0])
}

/// Something else on the page comes to the middle of the blade: a coupling, an actuator or a delay.
fn moved(page: &Page, g: &Group, a: Point, b: Point) -> bool {
    let inner = |p: Point| from_line(p, a, b) <= NEAR && dist(p, a) > FOOT && dist(p, b) > FOOT;
    let side = |p: Point, q: Point, r: Point| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
    let frame = Segment::Line(a, b).bounds();
    page.paths.iter().enumerate().filter(|(i, _)| !g.paths.contains(i)).flat_map(|(_, p)| &p.segments).any(|s| match *s {
        Segment::Line(c, d) => {
            let (from, to) = (side(c, d, a), side(c, d, b));
            let at = from / (from - to) * dist(a, b);
            inner(c) || inner(d) || from * to < 0.0 && side(a, b, c) * side(a, b, d) < 0.0 && at > FOOT && dist(a, b) - at > FOOT
        }
        // The frame of a page or a device goes around it.
        Segment::Rect(..) => false,
        _ => {
            let r = s.bounds();
            r[0] <= frame[2] && frame[0] <= r[2] && r[1] <= frame[3] && frame[1] <= r[3]
        }
    })
}

/// The names there are say the same, by their second digits as in EN 50005: 1 common, 2 opening, 4 closing.
fn agrees(names: &[String], order: [usize; 3]) -> bool {
    let named: Vec<(&[u8], u8)> = order.iter().zip(*b"124").filter_map(|(i, digit)| Some((names.get(*i)?.trim().as_bytes(), digit))).filter(|n| !n.0.is_empty()).collect();
    named.iter().all(|(n, digit)| matches!(n, [p @ b'1'..=b'9', d] if d == digit && *p == named[0].0[0]))
}

/// The order of the connections of a contact whose names are those of a changeover contact.
pub fn by_names(names: &[String]) -> Option<[usize; 3]> {
    let find = |digit: char| names.iter().position(|n| n.trim().ends_with(digit));
    let order = [find('1')?, find('2')?, find('4')?];
    (names.len() == 3 && agrees(names, order)).then_some(order)
}

#[cfg(test)]
mod tests;
