//! The tag of a device written upright at the left of its box, where only the connections in the box are symbols.

use crate::page::{holds, within, Page, Path, Rect, Segment};
use crate::symbols::Drawing;
use crate::tags::{between, is_strip, level, long_edges, middle, squarely, whole_tag, Block, Tagged};
use std::collections::BTreeMap;

/// How far the text is from the side of its box at most, as its reference may stand between them, and from the height of the
/// upper corner.
const FAR: f64 = 10.0;
const HEIGHT: f64 = 2.0;
/// How exactly lines meet.
const MEET: f64 = 0.5;
/// How far the tag of another device is from a corner that may be its own.
const RIVAL: f64 = 4.0;

/// The closed box whose left side is the next upright line right of the text.
fn beside(r: Rect, [rows, columns]: &[Vec<[f64; 3]>; 2]) -> Option<Rect> {
    let y = middle(r)[1];
    let left = columns.iter().filter(|c| c[0] - MEET <= y && y <= c[1] + MEET && c[2] >= r[2] - MEET).min_by(|a, b| a[2].total_cmp(&b[2]))?;
    if left[2] - r[2] > FAR || (r[1] - left[0]).abs() > HEIGHT || r[3] > left[1] + MEET {
        return None;
    }
    let from = |v: f64| rows.iter().filter(move |l| (l[2] - v).abs() <= MEET && (l[0] - left[2]).abs() <= MEET).map(|l| l[1]);
    let right = |x: f64| columns.iter().any(|c| (c[2] - x).abs() <= MEET && c[0] <= left[0] + MEET && c[1] >= left[1] - MEET);
    let end = from(left[0]).find(|x| right(*x) && from(left[1]).any(|o| (o - x).abs() <= MEET))?;
    Some([left[2], left[0], end, left[1]])
}

/// The texts and the symbols each is the tag of: all connections in its box. Not where another device has its tag in the box
/// or at a corner of it, where two such texts are at one box, or with something drawn between the text and the box.
pub fn find(page: &Page, d: &Drawing, groups: &[usize], blocks: &[Block], tagged: &BTreeMap<usize, Tagged>) -> Vec<(String, Rect, usize)> {
    let texts: Vec<(&str, Rect)> = page.texts.iter().filter(|t| squarely(t) && !level(t)).map(|t| (t.text.trim(), t.bounds())).filter(|(s, _)| whole_tag(s) && s.ends_with(|c: char| c.is_ascii_digit()) && !is_strip(s) && !crate::nearest::is_cable(s)).collect();
    if texts.is_empty() {
        return Vec::new();
    }
    let sides = |s: &Segment| match s {
        Segment::Rect(a, b) => {
            let c = [*a, [b[0], a[1]], *b, [a[0], b[1]]];
            (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect()
        }
        s => vec![s.clone()],
    };
    let lines = long_edges(std::iter::once(&Path { segments: page.paths.iter().flat_map(|p| &p.segments).flat_map(sides).collect(), ..Path::default() }));
    let boxes: Vec<(&str, Rect, Rect)> = texts.iter().filter_map(|(s, r)| Some((*s, *r, beside(*r, &lines)?))).collect();
    let mut out = Vec::new();
    for (s, r, frame) in &boxes {
        let same = |f: &Rect| within(*f, *frame, MEET) && within(*frame, *f, MEET);
        let two = boxes.iter().any(|(o, _, f)| o != s && same(f));
        let corner = |b: Rect| (frame[0] - RIVAL..=frame[2]).contains(&b[0]) && [frame[1], frame[3]].iter().any(|y| b[1] - RIVAL <= *y && *y <= b[3] + RIVAL);
        let rival = blocks.iter().any(|b| b.text != *s && (holds(*frame, middle(b.frame), 0.0) || corner(b.frame) && b.frame[0] <= frame[0] + RIVAL && between(b.frame, *frame) <= RIVAL));
        let gap = [r[2], r[1], frame[0] - MEET, r[3]];
        let drawn = page.paths.iter().flat_map(|p| &p.segments).any(|l| {
            let b = l.bounds();
            b[0] < gap[2] && gap[0] < b[2] && b[1] < gap[3] && gap[1] < b[3]
        });
        // A tag from inside the box stays.
        let free = |g: &usize| tagged.get(g).is_none_or(|t| t.tag.is_empty() || t.block.is_some_and(|b| !holds(*frame, middle(b.0), 0.0)) && t.number.is_empty());
        if !two && !rival && !drawn {
            out.extend(groups.iter().filter(|g| within(d.groups[**g].frame, *frame, MEET) && !same(&d.groups[**g].frame) && free(g)).map(|g| (s.to_string(), *r, *g)));
        }
    }
    out
}

#[cfg(test)]
mod tests;
