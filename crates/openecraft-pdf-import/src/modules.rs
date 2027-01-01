//! Read an outlined module whose bottom edge is interrupted by its connection rings.
//! The lines between rings must be graphics. Only the outward leads are electrical.

use crate::page::{dist, within, Page, Point, Rect, Segment, Text};
use crate::symbols::{Drawing, Group, Pin};
use crate::tags::{level, Side, Tagged};
use crate::wires::Wire;

/// Tolerance for a corner or the end of an outline at a ring, in mm.
const EDGE: f64 = 0.35;
const CONTACTS: usize = 3;
/// So many rings of a module at least lead to a conductor, or have names of their own on a spare card: a plate has holes as
/// well.
const WIRED: usize = 2;
const NAMED: usize = 2;
/// The longest such name, and how far it stands from its ring at most, in heights of its letters.
const NAME: usize = 4;
const NAME_FAR: f64 = 3.0;
/// Names of sizes, degrees of protection and colours, that a plate has as well.
const SIZES: [&str; 6] = ["M", "IP", "DN", "PN", "PG", "RAL"];

fn opposite(w: &Wire, p: Point) -> Option<Point> {
    if dist(w.a, p) <= EDGE { Some(w.b) } else if dist(w.b, p) <= EDGE { Some(w.a) } else { None }
}

fn is_size(s: &str) -> bool {
    SIZES.contains(&s.trim_end_matches(|c: char| c.is_ascii_digit()))
}

fn heading(page: &Page, r: Rect) -> Option<&Text> {
    let band = [r[0], r[1], r[2], (r[1] + r[3]) / 2.0];
    let mut names = page.texts.iter().filter(|t| {
        let s = t.text.trim().trim_start_matches('-');
        level(t) && within(t.bounds(), band, 0.0) && crate::kinds::is_device(s) && !crate::kinds::is_potential(s) && !crate::tags::is_strip(s)
            && !is_size(s)
    });
    let t = names.next()?;
    let b = t.bounds();
    (names.next().is_none() && (b[0] - r[0]).min(r[2] - b[2]) <= 3.0 * t.size).then_some(t)
}

/// How many of the rings have a name right above or below them that no other ring has.
fn named(page: &Page, rings: impl Iterator<Item = (Point, f64)>) -> usize {
    let at = |(c, radius): (Point, f64)| {
        let near = page.texts.iter().filter(|t| level(t) && (1..=NAME).contains(&t.text.trim().len()) && t.text.trim().bytes().all(|b| b.is_ascii_alphanumeric()) && !is_size(t.text.trim())).filter_map(|t| {
            let b = t.bounds();
            let gap = (c[1] - radius - b[3]).max(b[1] - c[1] - radius);
            (((b[0] + b[2]) / 2.0 - c[0]).abs() <= t.size && (-EDGE..=NAME_FAR * t.size).contains(&gap)).then(|| (gap, t.text.trim()))
        });
        near.min_by(|a, b| a.0.total_cmp(&b.0)).map(|n| n.1)
    };
    let names: Vec<&str> = rings.filter_map(at).collect();
    names.iter().filter(|n| names.iter().filter(|o| o == n).count() == 1).count()
}

/// Trace the three uninterrupted sides from a top edge and check the whole bottom,
/// including both end pieces. No line in this outline may carry a real net.
fn read(page: &Page, d: &Drawing, top: &Wire, lines: &[&Wire]) -> Option<(Group, Vec<usize>, Tagged)> {
    let (a, b) = if top.a[0] < top.b[0] { (top.a, top.b) } else { (top.b, top.a) };
    let side = |p: Point| lines.iter().find_map(|w| {
        let q = opposite(w, p)?;
        ((q[0] - p[0]).abs() <= EDGE && q[1] > p[1] + EDGE).then_some((*w, q))
    });
    let (left, l) = side(a)?;
    let (right, r) = side(b)?;
    let frame = [a[0], a[1], b[0], l[1]];
    if (l[1] - r[1]).abs() > EDGE || l[1] - a[1] > b[0] - a[0] {
        return None;
    }
    let title = heading(page, frame)?;
    let mut row = Vec::new();
    for (i, g) in d.groups.iter().enumerate().filter(|(_, g)| !g.pins.is_empty()) {
        if within(g.frame, frame, 0.0) {
            return None;
        }
        let [k] = g.paths[..] else { continue };
        let [Segment::Circle { c, r: radius }] = page.paths[k].segments[..] else { continue };
        if (c[1] - l[1]).abs() <= EDGE && c[0] > l[0] && c[0] < r[0] {
            row.push((c, radius, i));
        }
    }
    let w = &d.wiring;
    let wired = row.iter().filter(|r| d.groups[r.2].pins.iter().any(|p| p.wire.is_some_and(|k| w.nets[w.net_of[k]].real))).count();
    if row.len() < CONTACTS || wired < WIRED && named(page, row.iter().map(|r| (r.0, r.1))) < NAMED {
        return None;
    }
    row.sort_by(|x, y| x.0[0].total_cmp(&y.0[0]));
    let mut module = Group { frame, ..Group::default() };
    for edge in [top, left, right] {
        module.paths.extend(&edge.paths);
    }
    let join = |p: Point, q: Point| lines.iter().find(|w| opposite(w, p).is_some_and(|end| dist(end, q) <= EDGE));
    let mut last = l;
    for &(c, radius, i) in &row {
        let g = &d.groups[i];
        let start = [c[0] - radius, c[1]];
        let end = [c[0] + radius, c[1]];
        module.paths.extend(&join(last, start)?.paths);
        module.paths.extend(&g.paths);
        last = end;
        let mut pins = g.pins.iter().filter(|p| dist(p.at, start) > EDGE && dist(p.at, end) > EDGE);
        let at = [c[0], c[1] + radius];
        let pin = pins.next().cloned().unwrap_or(Pin { at, wire: None, dir: None });
        if pins.next().is_some() || dist(pin.at, at) > EDGE || (radius - row[0].1).abs() > EDGE {
            return None;
        }
        module.pins.push(pin);
    }
    module.paths.extend(&join(last, r)?.paths);
    let tag = format!("-{}", title.text.trim().trim_start_matches('-'));
    let name = Tagged { tag, block: Some((title.bounds(), Side::Own)), ..Tagged::default() };
    Some((module, row.iter().map(|p| p.2).collect(), name))
}

pub fn collect(page: &Page, d: &mut Drawing) -> Vec<(usize, Tagged)> {
    let w = &d.wiring;
    let lines: Vec<_> = w.wires.iter().enumerate().filter(|(k, _)| !w.nets[w.net_of[*k]].real).map(|p| p.1).collect();
    let mut found = Vec::new();
    for top in lines.iter().filter(|w| (w.a[1] - w.b[1]).abs() <= EDGE) {
        if let Some((module, members, name)) = read(page, d, top, &lines) {
            for i in members {
                d.groups[i].pins.clear();
            }
            found.push((d.groups.len(), name));
            d.groups.push(module);
        }
    }
    found
}
