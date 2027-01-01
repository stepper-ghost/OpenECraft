//! The coil of a relay or contactor by its drawing, as IEC 60617 has it: an empty box, not longer than wide along its
//! conductors, which come to the middle of two sides across from each other. Resistors and fuses are longer than wide,
//! and devices of other kinds look the same, so the tag has to say relay or contactor too.
//!
//! Ladder plans draw an empty circle instead. Motors, lamps and instruments are circles as well, so there only a contact
//! of the same tag tells that it is a coil.

use crate::labels::from_line;
use crate::page::{holds, Page, Point, Rect, Segment};
use crate::symbols::{bars, whole_circle, Group};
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
/// How far across a coil drawn as a circle is; the circles of terminals are smaller.
const ROUND: std::ops::RangeInclusive<f64> = 3.0..=16.0;
/// Letters of the devices with a coil in American plans, where the number may come first.
const AMERICAN: [&str; 5] = ["CR", "TR", "TD", "M", "MCR"];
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

/// The device of a tag, without its place, which may come before it or follow: `5K4/G`.
fn device(tag: &str) -> &str {
    let own = tag.split('(').next().unwrap_or_default();
    let own = own.rsplit(['-', '+', '=']).next().unwrap_or_default();
    own.split('/').next().unwrap_or_default().trim()
}

/// An empty circle with a conductor at two sides across from each other, as the coil of a ladder plan, whose tag has the
/// letters of a device with a coil and a number. Only the tag itself may be written in it: a letter alone is a motor, a lamp
/// or an instrument.
fn is_round(page: &Page, g: &Group, tag: &str) -> bool {
    let own = device(tag);
    let letters = own.trim_matches(|c: char| c.is_ascii_digit());
    if letters.len() == own.len() || !(is_relay(tag) || AMERICAN.contains(&letters)) {
        return false;
    }
    let [p, q] = &g.pins[..] else { return false };
    let paths = || g.paths.iter().map(|i| &page.paths[*i]);
    let rings: Vec<(Point, f64)> = paths().filter_map(whole_circle).collect();
    let [(c, r)] = rings[..] else { return false };
    if !ROUND.contains(&(2.0 * r)) {
        return false;
    }
    let across = (0..2).any(|k| {
        let m = 1 - k;
        let (a, b) = (p.at[k] - c[k], q.at[k] - c[k]);
        [p.at, q.at].iter().all(|a| (a[m] - c[m]).abs() <= MIDDLE) && a * b < 0.0 && a.abs().min(b.abs()) >= r - EDGE && legs(page, g, c, r, k)
    });
    let strange = |t: &crate::page::Text| {
        let b = t.bounds();
        let d = [(b[0] + b[2]) / 2.0 - c[0], (b[1] + b[3]) / 2.0 - c[1]];
        !t.hidden && !t.text.trim().is_empty() && d[0].hypot(d[1]) < r && device(t.text.trim()) != own
    };
    across && !page.texts.iter().any(strange)
}

/// All but the circle are lines on the axis `k` outside of it, and nothing else on the sheet is drawn in it.
fn legs(page: &Page, g: &Group, c: Point, r: f64, k: usize) -> bool {
    let on_axis = |s: &Segment| matches!(*s, Segment::Line(a, b) if [a, b].iter().all(|p| (p[1 - k] - c[1 - k]).abs() <= MIDDLE && (p[k] - c[k]).abs() >= r - EDGE) && (a[k] - c[k]) * (b[k] - c[k]) > 0.0);
    let inner = r - RIM;
    let enters = |s: &Segment| match *s {
        Segment::Line(a, b) => from_line(c, a, b) < inner,
        _ => {
            let b = s.bounds();
            (0..2).all(|k| c[k] - inner < b[k] && b[k + 2] < c[k] + inner)
        }
    };
    let own = g.paths.iter().map(|i| &page.paths[*i]).filter(|p| whole_circle(p).is_none()).all(|p| p.fill.is_none() && p.segments.iter().all(on_axis));
    own && !page.paths.iter().flat_map(|p| &p.segments).any(enters)
}

/// The letters of the tag say relay or contactor: K, KM, KA and so on, or Q alone, by IEC 81346.
fn is_relay(tag: &str) -> bool {
    let own = device(tag).trim_start_matches(|c: char| c.is_ascii_digit());
    let letters = own.split(|c: char| !c.is_ascii_uppercase()).next().unwrap_or_default();
    letters.starts_with('K') || letters == "Q"
}

/// Looks like a coil, its tag says so, and its connections have no other names than those of one.
pub fn may_be(page: &Page, g: &Group, t: &Tagged) -> bool {
    t.names.iter().all(|n| matches!(n.trim(), "" | "A1" | "A2")) && (is_relay(&t.tag) && body(page, g).is_some() || is_round(page, g, &t.tag))
}

/// A coil by its drawing whose name of a connection is evidence enough: a box. A circle needs a contact.
pub fn is_box(page: &Page, g: &Group) -> bool {
    body(page, g).is_some()
}

/// A contact of some kind: two bars, or one blade.
pub fn is_contact(page: &Page, g: &Group) -> bool {
    bars::opens(page, g).is_some() || has_one_blade(page, g)
}

/// One slanted line between two or three connections: a contact of some kind.
fn has_one_blade(page: &Page, g: &Group) -> bool {
    let slanted = |s: &&Segment| matches!(s, Segment::Line(a, b) if (a[0] - b[0]).abs() >= SLANT && (a[1] - b[1]).abs() >= SLANT);
    (2..=3).contains(&g.pins.len()) && g.paths.iter().flat_map(|i| &page.paths[*i].segments).filter(slanted).count() == 1
}

#[cfg(test)]
mod tests;
