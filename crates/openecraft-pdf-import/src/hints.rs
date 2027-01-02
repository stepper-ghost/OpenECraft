//! The device a connection of a card leads to, written in the card itself: `=S1+P1-B3` in a field between the address and the
//! type, while the tag of the card stands at a corner of its box. Such a text names no symbol there.

use crate::page::{holds, within, Document, Page, Path, Rect, Segment};
use crate::symbols::Drawing;
use crate::tags::{is_strip, level, long_edges, middle, whole_tag, TITLE_BLOCK};
use std::collections::BTreeSet;

/// How exactly lines meet, and how far a text reaches over the line of its field.
const MEET: f64 = 0.5;
const OVER: f64 = 0.3;
/// How far the tag of a card is from the corner of its box, along its side and across it.
const SIDE: f64 = 1.0;
const AWAY: f64 = 4.0;
/// A field is one line of text, in heights of its letters.
const FIELD: f64 = 4.0;

/// `=S1+P1-B3` → `-B3`; none for a tag without a plant and a place.
fn with_plant(s: &str) -> Option<&str> {
    let s = s.trim();
    let k = s.find('-').filter(|k| *k > 0 && whole_tag(s) && s.starts_with(['=', '+']))?;
    Some(&s[k..])
}

/// The tags of devices that stand in a plan by themselves, without a plant.
pub fn alone(doc: &Document) -> BTreeSet<&str> {
    let of = |p: &'_ Page, y: f64| y < p.height - TITLE_BLOCK;
    doc.pages.iter().flat_map(|p| p.texts.iter().filter(move |t| of(p, t.at[1]))).map(|t| t.text.trim()).filter(|s| s.starts_with('-') && whole_tag(s)).collect()
}

/// A box with a field across it.
struct Card {
    frame: Rect,
    field: [f64; 2],
}

/// The box around a text in a field of its own: lines above and below it from one side to the other, and the box goes on
/// beyond both.
fn card(r: Rect, [rows, columns]: &[Vec<[f64; 3]>; 2]) -> Option<Card> {
    let (near, [x, y]) = (|a: f64, b: f64| (a - b).abs() <= MEET, middle(r));
    let beside = || columns.iter().filter(|c| c[0] <= y && y <= c[1]);
    let left = beside().filter(|c| c[2] <= r[0] + OVER).max_by(|a, b| a[2].total_cmp(&b[2]))?;
    let right = beside().filter(|c| c[2] >= r[2] - OVER).min_by(|a, b| a[2].total_cmp(&b[2]))?;
    let across = |l: &&[f64; 3]| l[0] <= left[2] + MEET && l[1] >= right[2] - MEET;
    let top = rows.iter().filter(across).map(|l| l[2]).filter(|v| *v <= r[1] + OVER).max_by(f64::total_cmp)?;
    let bottom = rows.iter().filter(across).map(|l| l[2]).filter(|v| *v >= r[3] - OVER).min_by(f64::total_cmp)?;
    let (head, foot) = (left[0].max(right[0]), left[1].min(right[1]));
    let edge = |v: f64| rows.iter().filter(across).any(|l| near(l[2], v));
    // The height of a text on the page is that of its letters.
    let fits = bottom - top <= FIELD * (r[3] - r[1]) && x < right[2] && head < top - MEET && bottom + MEET < foot && edge(head) && edge(foot);
    fits.then_some(Card { frame: [left[2], head, right[2], foot], field: [top, bottom] })
}

/// The tags right at the left end of the upper or the lower side of a box, outside of it.
fn at_corner<'a>(page: &'a Page, f: Rect) -> Vec<&'a str> {
    let at = |r: Rect| (r[0] - f[0]).abs() <= SIDE && ((-OVER..=AWAY).contains(&(f[1] - r[3])) || (-OVER..=AWAY).contains(&(r[1] - f[3])));
    page.texts.iter().filter(|t| level(t) && whole_tag(t.text.trim()) && at(t.bounds())).map(|t| t.text.trim()).collect()
}

/// The page without such texts; `None` where it has none. The device has to stand elsewhere by itself, as one of `alone`,
/// and the card, or one of the same form in its row, has a tag of another device at its corner.
pub fn without(page: &Page, d: &Drawing, alone: &BTreeSet<&str>) -> Option<Page> {
    let texts: Vec<(usize, &str, Rect)> = page.texts.iter().enumerate().filter(|(_, t)| level(t) && t.at[1] < page.height - TITLE_BLOCK).filter_map(|(k, t)| Some((k, with_plant(&t.text).filter(|s| alone.contains(s))?, t.bounds()))).collect();
    if texts.is_empty() {
        return None;
    }
    let sides = |s: &Segment| match s {
        Segment::Rect(a, b) => {
            let c = [*a, [b[0], a[1]], *b, [a[0], b[1]]];
            (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect()
        }
        s => vec![s.clone()],
    };
    let lines = long_edges(std::iter::once(&Path { segments: page.paths.iter().flat_map(|p| &p.segments).flat_map(sides).collect(), ..Path::default() }));
    let cards: Vec<(usize, &str, Card)> = texts.into_iter().filter_map(|(k, s, r)| Some((k, s, card(r, &lines)?))).collect();
    let own = |c: &Card, s: &str| {
        let found = at_corner(page, c.frame);
        !found.is_empty() && found.iter().all(|t| !t.ends_with(s) && !is_strip(t) && !crate::nearest::is_cable(t))
    };
    let alike = |a: &Card, b: &Card| [a.frame[1] - b.frame[1], a.frame[3] - b.frame[3], a.field[0] - b.field[0], a.field[1] - b.field[1], a.frame[2] - a.frame[0] - b.frame[2] + b.frame[0]].iter().all(|v| v.abs() <= MEET);
    // Nothing else is in the field: no symbol, no connection. Its own lines may be symbols without connections.
    let empty = |c: &Card| {
        let field = [c.frame[0], c.field[0] + OVER, c.frame[2], c.field[1] - OVER];
        !d.groups.iter().any(|g| g.pins.iter().any(|p| holds(field, p.at, 0.0)) || within(g.frame, field, 0.0))
    };
    let shown = |c: &Card, s: &str| own(c, s) || at_corner(page, c.frame).is_empty() && cards.iter().any(|(_, o, b)| alike(c, b) && own(b, o));
    let found: Vec<usize> = cards.iter().filter(|(_, s, c)| empty(c) && shown(c, s)).map(|c| c.0).collect();
    (!found.is_empty()).then(|| {
        let mut out = page.clone();
        found.into_iter().for_each(|k| out.texts[k].text.clear());
        out
    })
}

#[cfg(test)]
mod tests;
