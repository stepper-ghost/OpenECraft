//! What a filled box covers is not there on paper: a conductor that runs on below the body of a device does not connect
//! its two sides. Nor are the invisible texts some CAD programs write for searching.

use crate::page::{Page, Path, Rect, Segment};
use crate::wires::SKEW;
use std::collections::HashSet;

/// The least side of a box that covers lines, and how light its fill is at least: a dot or a bar joins what it covers.
const SIDE: f64 = 2.0;
pub const LIGHT: u8 = 242;
/// How far inside a line runs at least.
const INSIDE: f64 = 0.2;

/// How many letters a program puts before the tag in a text for searching, and how many such texts a page has at least.
const KIND_LETTERS: usize = 2;
const FOR_SEARCHING: usize = 3;

/// Takes the invisible texts away that only repeat a visible tag with letters before it, as `COR14` for the part and
/// `PIR1401` for its first connection at `R14`: they are no tags of their own. The text layer of a scan has no such ones.
pub fn drop_repeats(page: &mut Page) {
    let tag = |s: &str| s.len() >= 2 && s.starts_with(|c: char| c.is_ascii_uppercase()) && s.contains(|c: char| c.is_ascii_digit());
    let seen: HashSet<String> = page.texts.iter().filter(|t| !t.hidden).map(|t| t.text.trim()).filter(|s| tag(s)).map(str::to_string).collect();
    let repeats = |s: &str| {
        let s = s.trim();
        s.is_ascii() && s.len() > KIND_LETTERS && s[..KIND_LETTERS].bytes().all(|b| b.is_ascii_uppercase()) && (KIND_LETTERS + 1..=s.len()).any(|n| seen.contains(&s[KIND_LETTERS..n]))
    };
    let drop: Vec<bool> = page.texts.iter().map(|t| t.hidden && repeats(&t.text)).collect();
    if drop.iter().filter(|d| **d).count() >= FOR_SEARCHING {
        let mut drop = drop.into_iter();
        page.texts.retain(|_| !drop.next().unwrap_or(false));
    }
}

/// A box with an outline and a light fill, and its place in the drawing order.
fn cover(p: &Path) -> Option<(Rect, usize)> {
    let fill = p.fill.as_ref()?;
    let r = p.bounds().filter(|r| r[2] - r[0] >= SIDE && r[3] - r[1] >= SIDE)?;
    let on_edge = |a: &[f64; 2]| (0..2).all(|k| [r[k], r[k + 2]].iter().any(|v| (v - a[k]).abs() <= SKEW));
    let upright = |a: &[f64; 2], b: &[f64; 2]| (a[0] - b[0]).abs() <= SKEW || (a[1] - b[1]).abs() <= SKEW;
    let boxed = match &p.segments[..] {
        [Segment::Rect(..)] => true,
        lines => lines.len() >= 3 && lines.iter().all(|s| matches!(s, Segment::Line(a, b) if on_edge(a) && on_edge(b) && upright(a, b))),
    };
    (boxed && p.stroke.is_some() && fill.iter().all(|c| *c >= LIGHT)).then_some((r, p.z))
}

/// Takes the parts of level and upright lines away that a box drawn later covers.
pub fn uncover(page: &mut Page) {
    let covers: Vec<(Rect, usize)> = page.paths.iter().filter_map(cover).collect();
    if covers.is_empty() {
        return;
    }
    let mut out = Vec::with_capacity(page.paths.len());
    for mut p in std::mem::take(&mut page.paths) {
        if p.fill.is_some() || p.stroke.is_none() {
            out.push(p);
            continue;
        }
        let had = p.segments.len();
        p.segments = p.segments.iter().flat_map(|s| visible(s, p.z, &covers)).collect();
        // Each part of a line alone is a path, as two parts of a conductor are.
        if had == 1 && p.segments.len() > 1 {
            out.extend(p.segments.iter().map(|s| Path { segments: vec![s.clone()], ..p.clone() }));
        } else if !p.segments.is_empty() {
            out.push(p);
        }
    }
    page.paths = out;
}

/// The parts of a line that no box above it covers.
fn visible(s: &Segment, z: usize, covers: &[(Rect, usize)]) -> Vec<Segment> {
    let Segment::Line(a, b) = s else { return vec![s.clone()] };
    let Some(k) = (0..2).find(|k| (a[1 - *k] - b[1 - *k]).abs() <= SKEW && (a[*k] - b[*k]).abs() > SKEW) else { return vec![s.clone()] };
    let (from, to, at) = (a[k].min(b[k]), a[k].max(b[k]), a[1 - k]);
    let mut parts = vec![(from, to)];
    for (r, _) in covers.iter().filter(|(r, over)| *over > z && at >= r[1 - k] + INSIDE && at <= r[3 - k] - INSIDE && from < r[k + 2] - INSIDE && to > r[k] + INSIDE) {
        parts = parts.into_iter().flat_map(|(u, v)| [(u, v.min(r[k])), (u.max(r[k + 2]), v)]).filter(|(u, v)| v - u > SKEW).collect();
    }
    if parts == [(from, to)] {
        return vec![s.clone()];
    }
    let point = |v: f64| {
        let mut p = *a;
        p[k] = v;
        p
    };
    if a[k] <= b[k] { parts.into_iter().map(|(u, v)| Segment::Line(point(u), point(v))).collect() } else { parts.into_iter().rev().map(|(u, v)| Segment::Line(point(v), point(u))).collect() }
}

#[cfg(test)]
mod tests;
