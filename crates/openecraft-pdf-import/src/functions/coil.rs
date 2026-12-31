//! The coil of a relay or contactor by its drawing, as IEC 60617 has it: an empty box, not longer than wide along its
//! conductors, which come to the middle of two sides across from each other. Resistors and fuses are longer than wide,
//! and devices of other kinds look the same, so the tag has to say relay or contactor too.

use crate::page::{holds, Page, Point, Rect, Segment};
use crate::symbols::Group;
use crate::tags::Tagged;
use crate::wires::rectangle;

/// How long a coil is along its conductors, how wide at most, and how much longer than wide.
const LONG: std::ops::RangeInclusive<f64> = 2.0..=8.0;
const WIDE: f64 = 16.0;
const RATIO: f64 = 1.1;
/// How far a conductor may be off the middle, and how exact its end is.
const MIDDLE: f64 = 0.3;
const EDGE: f64 = 0.1;
/// Lines of a table of contacts beside the coil reach over its edge by less than this.
const RIM: f64 = 1.0;
/// A blade leaves the direction of the sheet by at least this much.
const SLANT: f64 = 0.5;

/// The box of a coil that a symbol is.
fn body(page: &Page, g: &Group) -> Option<Rect> {
    let [p, q] = &g.pins[..] else { return None };
    let paths = || g.paths.iter().map(|i| &page.paths[*i]);
    let area = |p: &crate::page::Path| if let [Segment::Rect(..)] = p.segments[..] { p.bounds() } else { rectangle(p) };
    let boxes: Vec<Rect> = paths().filter_map(area).collect();
    let [r] = boxes[..] else { return None };
    let k = (0..2).find(|k| {
        let m = 1 - k;
        let (low, high) = (p.at[*k].min(q.at[*k]), p.at[*k].max(q.at[*k]));
        [p.at, q.at].iter().all(|a| (a[m] - (r[m] + r[m + 2]) / 2.0).abs() <= MIDDLE) && low <= r[*k] + EDGE && high >= r[*k + 2] - EDGE
    })?;
    let m = 1 - k;
    let (long, wide) = (r[k + 2] - r[k], r[m + 2] - r[m]);
    if !LONG.contains(&long) || wide > WIDE || long > RATIO * wide {
        return None;
    }
    let on_axis = |a: Point, b: Point| [a, b].iter().all(|p| (p[m] - (r[m] + r[m + 2]) / 2.0).abs() <= MIDDLE) && (a[k].max(b[k]) <= r[k] + EDGE || a[k].min(b[k]) >= r[k + 2] - EDGE);
    let inside = |p: Point| (0..2).all(|k| r[k] + RIM < p[k] && p[k] < r[k + 2] - RIM);
    let empty = paths().filter(|p| area(p).is_none()).all(|p| {
        let solid = p.fill.is_none() && p.stroke.as_ref().is_none_or(|s| s.dash.is_empty());
        solid && p.segments.iter().all(|s| matches!(*s, Segment::Line(a, b) if on_axis(a, b) || !inside([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0])))
    });
    let written = || page.texts.iter().filter(|t| !t.hidden && !t.text.trim().is_empty()).any(|t| {
        let b = t.bounds();
        holds(r, [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0], 0.0)
    });
    let plain = paths().filter(|p| area(p).is_some()).all(|p| p.fill.is_none() && p.stroke.as_ref().is_none_or(|s| s.dash.is_empty()));
    (empty && plain && !written()).then_some(r)
}

/// The letters of the tag say relay or contactor: K, KM, KA and so on, or Q alone, by IEC 81346.
fn is_relay(tag: &str) -> bool {
    let own = tag.split('(').next().unwrap_or_default();
    let own = own.rsplit(['-', '+', '=']).next().unwrap_or_default();
    // The place may follow: `5K4/G`.
    let own = own.split('/').next().unwrap_or_default().trim_start_matches(|c: char| c.is_ascii_digit());
    let letters = own.split(|c: char| !c.is_ascii_uppercase()).next().unwrap_or_default();
    letters.starts_with('K') || letters == "Q"
}

/// Looks like a coil, its tag says so, and its connections have no other names than those of one.
pub fn may_be(page: &Page, g: &Group, t: &Tagged) -> bool {
    is_relay(&t.tag) && t.names.iter().all(|n| matches!(n.trim(), "" | "A1" | "A2")) && body(page, g).is_some()
}

/// One slanted line between two or three connections: a contact of some kind.
pub fn has_one_blade(page: &Page, g: &Group) -> bool {
    let slanted = |s: &&Segment| matches!(s, Segment::Line(a, b) if (a[0] - b[0]).abs() >= SLANT && (a[1] - b[1]).abs() >= SLANT);
    (2..=3).contains(&g.pins.len()) && g.paths.iter().flat_map(|i| &page.paths[*i].segments).filter(slanted).count() == 1
}

#[cfg(test)]
mod tests;
