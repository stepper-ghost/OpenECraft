//! Tags written upright along the side of an upright symbol.

use crate::page::{Page, Rect};
use crate::symbols::Drawing;
use crate::tags::{between, is_strip, level, middle, squarely, whole_tag, Block, Tagged};
use crate::terminals;
use std::collections::BTreeMap;

/// Farthest the text is from the side of its symbol, and how much farther the next symbol is.
const FAR: f64 = 3.0;
const CLEAR: f64 = 2.0;
/// The text is no longer than this times the symbol. Above a terminal it says where a conductor goes.
const LENGTH: f64 = 1.5;
/// How far a text at the side reaches into the frame, where the frame has room for more than the lines.
const OVERLAP: f64 = 0.5;

/// The texts and the symbol without a tag that each is of: clearly the nearest of the other, and no level tag is as near.
pub fn find(page: &Page, d: &Drawing, groups: &[usize], blocks: &[Block], tagged: &BTreeMap<usize, Tagged>) -> Vec<(String, Rect, usize)> {
    let frame = |g: usize| d.groups[g].frame;
    let free = |g: usize| tagged.get(&g).is_none_or(|t| t.tag.is_empty() && !t.plug_unclear);
    let devices: Vec<usize> = groups.iter().copied().filter(|g| !d.groups[*g].pins.is_empty() && !terminals::is_circle(page, &d.groups[*g])).collect();
    let texts: Vec<(&str, Rect)> = page.texts.iter().filter(|t| squarely(t) && !level(t)).map(|t| (t.text.trim(), t.bounds())).filter(|(s, _)| whole_tag(s) && s.ends_with(|c: char| c.is_ascii_digit())).collect();
    let along = |f: Rect, r: Rect| {
        let gap = (f[0] - r[2]).max(r[0] - f[2]);
        (-OVERLAP..=FAR).contains(&gap) && (r[1]..=r[3]).contains(&middle(f)[1]) && f[3] - f[1] <= LENGTH * (r[3] - r[1]) && r[3] - r[1] > r[2] - r[0]
    };
    let mut out = Vec::new();
    for (s, f) in texts.iter().filter(|t| !is_strip(t.0) && !crate::nearest::is_cable(t.0)) {
        let Some(&g) = devices.iter().min_by(|a, b| between(*f, frame(**a)).total_cmp(&between(*f, frame(**b)))) else { continue };
        let (r, far) = (frame(g), between(*f, frame(g)));
        let rival = devices.iter().any(|o| *o != g && between(*f, frame(*o)) < far + CLEAR)
            || texts.iter().any(|(o, b)| o != s && between(*b, r) < far + CLEAR)
            || blocks.iter().any(|b| between(b.frame, r) < far + CLEAR);
        if free(g) && along(*f, r) && !rival {
            out.push((s.to_string(), *f, g));
        }
    }
    out
}

#[cfg(test)]
mod tests;
