//! Rows of terminals: the tag of their strip stands before the first one, and each has its number at the same place.

use crate::page::{holds, Page, Rect, Segment};
use crate::symbols::Drawing;
use crate::tags::{between, is_strip, middle, squarely, terminal_number, Block, Tagged, TITLE_BLOCK};
use crate::terminals;
use std::collections::{BTreeMap, BTreeSet};

/// Farthest the tag ends before the first terminal.
const BEFORE: f64 = 15.0;
/// How far the tag of a strip ends above its row, and how far all else is from it then.
const RAISED: f64 = 2.5;
const CLEAR: f64 = 5.0;
/// How far a number or the tag of another strip may be from its terminal.
const BESIDE: f64 = 3.0;
/// Terminals of one row, and the places of their numbers.
const EVEN: f64 = 0.3;
const SMALL: f64 = 6.0;
/// A symbol this large is a box around the row.
const AROUND: f64 = 100.0;
/// The largest symbol of a pin of a plug, and the fewest of a row that show where its numbers stand.
const PIN: f64 = 12.0;
const PINS: usize = 3;

fn local(tag: &str) -> &str {
    tag.rsplit_once('-').map_or(tag, |t| t.1)
}

fn size(r: Rect) -> f64 {
    (r[2] - r[0]).max(r[3] - r[1])
}

/// At the height of the other one.
fn level_with(a: Rect, b: Rect) -> bool {
    a[1] <= b[3] && a[3] >= b[1]
}

/// A row: the block with its tag, the terminals that do not have that tag yet, and the numbers of all of them, none where
/// two places beside the terminals would do as well.
pub struct Row {
    pub block: usize,
    pub new: Vec<usize>,
    pub numbers: BTreeMap<usize, String>,
}

/// `-X24-2` is a strip with a number in its name.
fn names_strip(s: &str) -> bool {
    is_strip(s) || s.rsplit_once('-').is_some_and(|(a, n)| is_strip(a) && !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The rows of terminals on a page. Those in `fixed` keep their tags and numbers.
pub fn find(page: &Page, d: &Drawing, groups: &[usize], blocks: &[Block], fixed: &BTreeSet<usize>, tagged: &BTreeMap<usize, Tagged>) -> Vec<Row> {
    let tag = |g: usize| tagged.get(&g).map_or("", |t| local(&t.tag));
    let strips: Vec<(usize, &Block)> = blocks.iter().enumerate().filter(|b| is_strip(&b.1.text)).collect();
    if strips.is_empty() {
        return Vec::new();
    }
    // Terminals joined by a bridge may be one symbol, as high as the others.
    let joined = |g: usize| terminals::is_row(page, &d.groups[g]);
    let large: Vec<Rect> = groups.iter().filter(|g| !joined(**g)).map(|g| d.groups[*g].frame).filter(|r| size(*r) > SMALL).collect();
    // A circle in a larger symbol is a connection of that one.
    let alone = |r: Rect| !large.iter().any(|b| holds(*b, middle(r), 0.0));
    let small: Vec<(usize, Rect)> = groups.iter().map(|g| (*g, d.groups[*g].frame)).filter(|(g, r)| (size(*r) <= SMALL || joined(*g)) && alone(*r) && terminals::is_circle(page, &d.groups[*g])).collect();
    let texts = || page.texts.iter().filter(|t| squarely(t) && t.at[1] < page.height - TITLE_BLOCK).map(|t| (t.text.trim(), t.bounds()));
    let numbers: Vec<(&str, Rect)> = texts().filter_map(|(s, r)| Some((terminal_number(s)?, r))).collect();
    let names: Vec<(&str, Rect)> = texts().filter(|t| names_strip(t.0)).collect();
    let mut out = Vec::new();
    for &(k, b) in &strips {
        let (own, at) = (local(&b.text), middle(b.frame)[1]);
        let mut row: Vec<(usize, Rect)> = small.iter().copied().filter(|(_, r)| r[1] - 1.0 <= at && at <= r[3] + 1.0 && r[0] >= b.frame[2] - 1.0).collect();
        row.sort_by(|a, b| a.1[0].total_cmp(&b.1[0]));
        if row.is_empty() {
            row = below(page, d, groups, &small, b.frame);
        }
        let Some(&(first, f)) = row.first().filter(|r| r.1[0] - b.frame[2] <= BEFORE && (tag(r.0).is_empty() || tag(r.0) == own)) else { continue };
        // The row ends at the next tag of a strip.
        let end = strips.iter().map(|o| o.1.frame).filter(|o| o[0] > b.frame[0] && (level_with(*o, f) || level_with(*o, b.frame))).map(|o| o[0]).fold(f64::INFINITY, f64::min);
        row.retain(|(_, r)| (r[1] - f[1]).abs() <= EVEN && (r[3] - f[3]).abs() <= EVEN && r[2] <= end + 0.5);
        let between_them = |g: usize, r: Rect| g != first && r[0] < f[0] && r[2] > b.frame[2] && level_with(r, f) && size(r) < AROUND;
        if groups.iter().any(|g| between_them(*g, d.groups[*g].frame)) {
            continue;
        }
        let (found, clear) = numbers_at(&row, &numbers);
        let other = |r: Rect| names.iter().any(|(s, n)| local(s) != own && between(*n, r) <= BESIDE);
        let members: Vec<usize> = row.iter().take_while(|(g, r)| found.contains_key(g) && !other(*r)).map(|r| r.0).collect();
        if members.len() > 1 && members.iter().map(|g| found[g]).collect::<BTreeSet<_>>().len() == members.len() {
            let free: Vec<usize> = members.into_iter().filter(|g| !fixed.contains(g)).collect();
            let numbers = free.iter().filter(|g| clear && !joined(**g)).map(|g| (*g, found[g].to_string())).collect();
            out.push(Row { block: k, new: free.into_iter().filter(|g| tag(*g) != own).collect(), numbers });
        }
    }
    out
}

/// The terminals of the row right below the tag of a strip, which stands above the first of them or before it. None where the
/// tag may be of something else: another symbol is near it, or a level line is between it and the row or right above it.
fn below(page: &Page, d: &Drawing, groups: &[usize], small: &[(usize, Rect)], tag: Rect) -> Vec<(usize, Rect)> {
    let under = |r: &Rect| (-1.0..=RAISED).contains(&(r[1] - tag[3]));
    let Some(f) = small.iter().map(|s| s.1).filter(|r| under(r) && r[2] >= tag[0] && r[0] - tag[2] <= BEFORE).min_by(|a, b| a[0].total_cmp(&b[0])) else { return Vec::new() };
    let even = |r: &Rect| (r[1] - f[1]).abs() <= EVEN && (r[3] - f[3]).abs() <= EVEN;
    let mut row: Vec<(usize, Rect)> = small.iter().copied().filter(|s| even(&s.1)).collect();
    row.sort_by(|a, b| a.1[0].total_cmp(&b.1[0]));
    // One more at the left: the tag stands somewhere above the row.
    let first = row.first().is_some_and(|r| r.1 == f) || row.iter().all(|r| r.1[0] >= f[0] || f[0] - r.1[2] > 2.0 * BEFORE);
    let other = groups.iter().any(|g| !row.iter().any(|r| r.0 == *g) && size(d.groups[*g].frame) < AROUND && between(d.groups[*g].frame, tag) <= CLEAR);
    let line = page.paths.iter().flat_map(|p| &p.segments).any(|s| {
        let r = s.bounds();
        r[0] < tag[2] && r[2] > tag[0] && [r[1], r[3]].iter().any(|y| tag[1] - BESIDE <= *y && *y < f[1]) && (r[3] - r[1] <= EVEN || matches!(s, Segment::Rect(..)))
    });
    if !first || other || line {
        return Vec::new();
    }
    row.retain(|r| r.1[0] >= f[0]);
    row
}

/// The page with the sign at the strips it writes without one: `X5` before a row of terminals with their numbers, where the
/// plan names `-X5` elsewhere (`known`).
pub fn with_signs(page: &Page, d: &Drawing, known: &BTreeSet<&str>) -> Option<Page> {
    let bare: Vec<usize> = page.texts.iter().enumerate().filter(|(_, t)| known.contains(t.text.trim()) && t.angle.abs() < 0.5 && t.at[1] < page.height - TITLE_BLOCK).map(|t| t.0).collect();
    if bare.is_empty() {
        return None;
    }
    let all: Vec<usize> = (0..d.groups.len()).collect();
    // Every strip ends the row of the one before.
    let blocks: Vec<Block> = page.texts.iter().enumerate().filter(|(k, t)| bare.contains(k) || is_strip(t.text.trim())).map(|(k, t)| Block { text: format!("{}{}", if bare.contains(&k) { "-" } else { "" }, t.text.trim()), frame: t.bounds(), terminal: false }).collect();
    let heads: Vec<Rect> = find(page, d, &all, &blocks, &BTreeSet::new(), &BTreeMap::new()).into_iter().filter(|r| r.numbers.len() >= PINS && r.numbers.len() == r.new.len()).map(|r| blocks[r.block].frame).collect();
    let found: Vec<usize> = bare.into_iter().filter(|k| heads.contains(&page.texts[*k].bounds())).collect();
    if found.is_empty() {
        return None;
    }
    let mut out = page.clone();
    for k in found {
        out.texts[k].text = format!("-{}", page.texts[k].text.trim());
    }
    Some(out)
}

/// The numbers of the pins of plugs that are drawn as equal symbols in a row: each has one at the same place at its side.
pub fn of_plugs(page: &Page, d: &Drawing, tagged: &BTreeMap<usize, Tagged>) -> Vec<(usize, String)> {
    let plain = |t: &Tagged| is_strip(&t.tag) && t.number.is_empty() && t.names.iter().all(String::is_empty) && t.block.is_some();
    let pins: Vec<(usize, Rect, &str)> = tagged.iter().filter(|(g, t)| plain(t) && size(d.groups[**g].frame) <= PIN && !terminals::is_circle(page, &d.groups[**g])).map(|(g, t)| (*g, d.groups[*g].frame, t.tag.as_str())).collect();
    if pins.len() < PINS {
        return Vec::new();
    }
    let numbers: Vec<(&str, Rect)> = page.texts.iter().filter(|t| squarely(t) && t.at[1] < page.height - TITLE_BLOCK).filter_map(|t| Some((terminal_number(t.text.trim())?, t.bounds()))).collect();
    let (mut out, mut seen) = (Vec::new(), BTreeSet::new());
    for (g, f, tag) in &pins {
        if seen.contains(g) {
            continue;
        }
        let alike = |r: &Rect| (r[1] - f[1]).abs() <= EVEN && (r[3] - f[3]).abs() <= EVEN && (r[2] - r[0] - f[2] + f[0]).abs() <= EVEN;
        let row: Vec<(usize, Rect)> = pins.iter().filter(|p| p.2 == *tag && alike(&p.1)).map(|p| (p.0, p.1)).collect();
        seen.extend(row.iter().map(|r| r.0));
        // At the side of a symbol, not at a conductor above or below it.
        let beside: Vec<(&str, Rect)> = numbers.iter().copied().filter(|(_, n)| (f[1]..=f[3]).contains(&middle(*n)[1])).collect();
        let (found, clear) = numbers_at(&row, &beside);
        if clear && row.len() >= PINS && found.len() == row.len() && found.values().collect::<BTreeSet<_>>().len() == found.len() {
            out.extend(found.into_iter().map(|(g, n)| (g, n.to_string())));
        }
    }
    out
}

/// The numbers of the terminals at the one place beside them that gives most of them a number of its own, and
/// that no other place gives as many.
fn numbers_at<'a>(row: &[(usize, Rect)], texts: &[(&'a str, Rect)]) -> (BTreeMap<usize, &'a str>, bool) {
    // Terminal and text, and from the corner of the terminal to the start, the middle and the end of the text and its height.
    let mut spots: Vec<(usize, usize, [f64; 3], f64)> = Vec::new();
    for (g, r) in row {
        for (j, (_, t)) in texts.iter().enumerate().filter(|t| between(t.1 .1, *r) <= BESIDE) {
            let c = middle(*t);
            spots.push((*g, j, [t[0], c[0], t[2]].map(|x| x - r[0]), c[1] - r[1]));
        }
    }
    let (mut best, mut clear): (BTreeMap<usize, &str>, bool) = (BTreeMap::new(), true);
    for s in &spots {
        for m in 0..3 {
            let mut here: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
            for o in spots.iter().filter(|o| (o.2[m] - s.2[m]).abs() <= EVEN && (o.3 - s.3).abs() <= EVEN) {
                here.entry(o.0).or_default().push(o.1);
            }
            here.retain(|_, t| t.len() == 1);
            if here.len() < best.len() || here.values().collect::<BTreeSet<_>>().len() < here.len() {
                continue;
            }
            let here: BTreeMap<usize, &str> = here.into_iter().map(|(g, t)| (g, texts[t[0]].0)).collect();
            if here.len() > best.len() {
                (best, clear) = (here, true);
            } else if here.iter().any(|(g, t)| best.get(g).is_some_and(|b| b != t)) {
                clear = false;
            }
        }
    }
    (best, clear)
}

#[cfg(test)]
mod tests;
