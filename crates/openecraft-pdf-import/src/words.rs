//! Plans that name their relays with words: `up` at a coil and at each of its contacts. A word is a name only where the
//! drawing shows it: it stands at one coil and at a contact elsewhere, and several words of the plan do so.

use crate::page::{Page, Rect, Text};
use crate::symbols::{Drawing, Group};
use crate::tags::{between, from_frame, level, TITLE_BLOCK};
use std::collections::{BTreeMap, BTreeSet};

/// Farthest a word stands beside its symbol, and how much farther the next one.
const REACH: f64 = 7.0;
const CLEAR: f64 = 1.0;
/// The names `A1` and `A2` stand this close to the connections of a coil.
const AT_PIN: f64 = 3.5;
/// How far below each other two lines of one text stand, by their size, and how much smaller the upper one may be.
const NEXT_LINE: f64 = 1.6;
const ALIKE: f64 = 0.8;
const LETTERS: std::ops::RangeInclusive<usize> = 2..=8;
/// How many such words show that the plan names its relays so.
const WORDS: usize = 3;
/// Words at contacts that tell of what kind they are or what they switch.
const KINDS: [&str; 10] = ["AC", "COM", "DC", "GND", "NC", "NF", "NO", "PE", "OFF", "ON"];

fn is_word(s: &str) -> bool {
    LETTERS.contains(&s.len()) && s.starts_with(|c: char| c.is_ascii_alphabetic()) && s.bytes().all(|b| b.is_ascii_alphabetic() || b == b'_') && !KINDS.contains(&s.to_uppercase().as_str())
}

fn is_tag(s: &str) -> bool {
    let s = s.trim_start_matches('-');
    s.len() <= *LETTERS.end() && s.starts_with(|c: char| c.is_ascii_alphabetic()) && s.contains(|c: char| c.is_ascii_digit()) && s.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// A tag as large as the word stands at this symbol, nearer than at any other one. The names of its connections are none.
fn tagged(page: &Page, d: &Drawing, g: &Group, word: Rect) -> bool {
    let high = |r: Rect| r[3] - r[1];
    page.texts.iter().filter(|t| level(t) && is_tag(t.text.trim()) && !["A1", "A2"].contains(&t.text.trim())).map(Text::bounds).filter(|t| high(*t) >= ALIKE * high(word)).any(|t| {
        let far = between(t, g.frame);
        far <= REACH && d.groups.iter().all(|o| o.frame == g.frame || between(t, o.frame) > far)
    })
}

/// The line below a tag, where the plan writes what the device is for: `cuve` below `KPO1`.
fn below_a_tag(page: &Page, w: &Text) -> bool {
    let r = w.bounds();
    page.texts.iter().filter(|t| level(t) && t.size >= ALIKE * w.size && is_tag(t.text.trim())).any(|t| {
        let (down, o) = (w.at[1] - t.at[1], t.bounds());
        down > 0.0 && down <= NEXT_LINE * w.size.max(t.size) && o[0] <= r[2] && r[0] <= o[2]
    })
}

/// The only word right beside the symbol, and where it stands.
fn beside<'a>(r: Rect, words: &[(&'a str, Rect)]) -> Option<(&'a str, Rect)> {
    let mut near: Vec<(f64, (&str, Rect))> = words.iter().filter(|w| w.1[1] <= r[3] && r[1] <= w.1[3]).map(|w| (between(w.1, r), *w)).filter(|w| w.0 <= REACH).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let first = near.first()?;
    near.iter().skip(1).all(|w| w.0 - first.0 >= CLEAR).then_some(first.1)
}

/// The words that name relays on these pages.
pub fn names<'a>(pages: impl Iterator<Item = (&'a Page, &'a Drawing)>) -> BTreeSet<String> {
    let mut at: BTreeMap<&str, [usize; 2]> = BTreeMap::new();
    let mut told: BTreeSet<&str> = BTreeSet::new();
    for (page, d) in pages {
        told.extend(page.texts.iter().filter(|t| level(t) && is_word(t.text.trim()) && below_a_tag(page, t)).map(|t| t.text.trim()));
        let texts: Vec<(&str, Rect)> = page.texts.iter().filter(|t| level(t) && t.at[1] < page.height - TITLE_BLOCK).map(|t| (t.text.trim(), t.bounds())).collect();
        let words: Vec<(&str, Rect)> = texts.iter().copied().filter(|t| is_word(t.0)).collect();
        let named = |g: &Group, s: &str| g.pins.iter().any(|p| texts.iter().any(|t| t.0 == s && from_frame(p.at, t.1) <= AT_PIN));
        for g in d.groups.iter().filter(|g| g.pins.len() == 2) {
            let Some((word, at_word)) = beside(g.frame, &words) else { continue };
            match (named(g, "A1"), named(g, "A2")) {
                // Beside a coil with a tag the word tells what it is for.
                (true, true) if tagged(page, d, g, at_word) => _ = told.insert(word),
                (true, true) => at.entry(word).or_default()[0] += 1,
                (false, false) => at.entry(word).or_default()[1] += 1,
                _ => {}
            }
        }
    }
    let found: BTreeSet<String> = at.into_iter().filter(|(w, n)| n[0] == 1 && n[1] > 0 && !told.contains(w)).map(|w| w.0.to_string()).collect();
    if found.len() >= WORDS { found } else { BTreeSet::new() }
}

#[cfg(test)]
mod tests;
