//! Tags above and below symbols. The nearest one in the column of a symbol may be that of another device far away: it
//! counts as far as the drawing between them shows that both belong together.

use crate::page::{within, Page, Rect};
use crate::symbols::Drawing;
use crate::tags::{between, Side, Tagged};
use std::collections::{BTreeMap, BTreeSet};

/// Farthest a tag stands from its symbol where nothing else shows that it is its own.
const FAR: f64 = 20.0;
/// From one pole to the next, all of one device.
const POLES: f64 = 10.0;
/// The box of a device: its smaller side, and how close its connections are to it.
const BOX: f64 = 8.0;
const BOX_TOUCH: f64 = 0.3;
/// The tag again without its sign, this close to the symbol.
const AGAIN: f64 = 10.0;
/// Widest contact in the list of contacts below a coil, at least twice as wide as high.
const LISTED: f64 = 15.0;

/// How far the tag is above or below the symbol, if it stands there.
fn away(d: &Drawing, g: usize, t: &Tagged) -> Option<f64> {
    let frame = d.groups[g].frame;
    match t.block? {
        (b, Side::Above) => Some(frame[1] - b[3]),
        (b, Side::Below) => Some(b[1] - frame[3]),
        _ => None,
    }
}

fn local(tag: &str) -> &str {
    tag.rsplit_once('-').map_or(tag, |t| t.1)
}

/// The symbols are in one column.
fn over(a: Rect, b: Rect) -> bool {
    a[0] <= b[2] && a[2] >= b[0]
}

/// The tags above and below symbols that are those of something else are taken away, the nearest ones first.
pub fn clear(page: &Page, d: &Drawing, groups: &[usize], fixed: &BTreeSet<usize>, tagged: &mut BTreeMap<usize, Tagged>) {
    let mut all: Vec<(f64, usize)> = tagged.iter().filter(|t| !fixed.contains(t.0) && !t.1.tag.is_empty()).filter_map(|(g, t)| Some((away(d, *g, t)?, *g))).collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, g) in all {
        if !is_own(page, d, groups, tagged, g) {
            tagged.remove(&g);
        }
    }
}

fn is_own(page: &Page, d: &Drawing, groups: &[usize], tagged: &BTreeMap<usize, Tagged>, g: usize) -> bool {
    let Some(t) = tagged.get(&g) else { return true };
    let (Some(far), Some((block, side))) = (away(d, g, t), t.block) else { return true };
    // As if the tag were above.
    let turned = |r: Rect| if side == Side::Below { [r[0], -r[3], r[2], -r[1]] } else { r };
    let (r, b) = (turned(d.groups[g].frame), turned(block));
    let again = |s: &str, f: Rect| s == local(&t.tag) && f != block && between(f, d.groups[g].frame) <= AGAIN;
    if page.texts.iter().any(|t| again(t.text.trim(), t.bounds())) {
        return true;
    }
    // In or at the box of a device right below the tag.
    let boxed = d.groups.iter().enumerate().filter(|o| o.0 != g).any(|(_, o)| {
        let q = turned(o.frame);
        let touches = || between(q, r) <= BOX_TOUCH && (q[2] - q[0]).min(q[3] - q[1]) >= BOX && q[1] < r[1];
        (0.0..=FAR).contains(&(q[1] - b[3])) && q[2] - q[0] < 0.5 * page.width && over(b, q) && (within(r, q, BOX_TOUCH) || touches())
    });
    if boxed {
        return true;
    }
    let same = |o: usize| tagged.get(&o).is_some_and(|o| local(&o.tag) == local(&t.tag));
    let mut path: Vec<(usize, Rect)> = groups.iter().filter(|o| **o != g).map(|o| (*o, turned(d.groups[*o].frame))).filter(|(_, q)| over(*q, r)).collect();
    // A contact in the list below the coil, which has the tag beside it.
    let listed = r[2] - r[0] <= LISTED && r[2] - r[0] >= 2.0 * (r[3] - r[1]) && path.iter().any(|(o, q)| same(*o) && b[1] <= q[3] && q[3] <= r[1]);
    path.retain(|(_, q)| b[3] <= q[1] && q[3] <= r[1]);
    path.sort_by(|a, b| a.1[1].total_cmp(&b.1[1]));
    // Another device between them. Its own tag may be one from farther away.
    let other = |o: usize| tagged.get(&o).is_some_and(|t| !t.tag.is_empty() && away(d, o, t).is_none_or(|n| n <= far));
    if path.iter().any(|(o, _)| !same(*o) && other(*o)) {
        return false;
    }
    let ends: Vec<Rect> = [b].into_iter().chain(path.iter().map(|p| p.1)).chain([r]).collect();
    let poles = !path.is_empty() && path.iter().all(|(o, _)| same(*o)) && ends.windows(2).all(|w| w[1][1] - w[0][3] <= POLES);
    far <= FAR || listed || poles
}

#[cfg(test)]
mod tests;
