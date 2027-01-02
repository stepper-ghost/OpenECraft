//! Joins arrows that have only the name of their conductor.
//!
//! Some plans write no reference at an arrow: the name along the conductor is all that tells where it goes on. Two such
//! arrows belong together when no third one of the plan has their name, they are on two sheets of one plant and place, and
//! one leads away and the other one comes. The name of a potential tells nothing: each supply has its own `L1`. Nor does
//! the kind of the wire, `RD 2,5`. An arrow with a reference goes where that leads, and a text beyond one may be a reference
//! that was not understood. With a sheet that was not read, as it is a picture, nobody knows how many there are. All others
//! stay open and are told.

use super::{named, rows, same_name, sheets, target, DEEP_HEAD, NAME_LENGTH};
use crate::kinds::{is_supply, Kind};
use crate::labels::{lines, Line};
use crate::page::{dist, union, Document, Page, Point, Text};
use crate::questions::names_potential;
use crate::symbols::{arrow_head, Drawing, Interruption};
use crate::wires::{is_core, of_conductor, r3, Wiring, SKEW, TOUCH};

/// How far the name is from its conductor.
const NAME_OFF: f64 = 2.0;
/// The steepest text that is level, in degrees.
const LEVEL: f64 = 0.5;

/// How far beyond an arrow its reference begins at most, and how far beside its axis.
const BEYOND: f64 = 15.0;
const ASIDE: f64 = 3.0;

/// The name is that of a potential: `L1`, `24V`, `PE`, and with the number of its supply `5L4+`, `9M2`.
fn of_potential(name: &str) -> bool {
    let name = super::short(name);
    let bare = name.trim_start_matches('-');
    let inner = bare.trim_end_matches(['+', '-']).trim_matches(|c: char| c.is_ascii_digit() || c == '.');
    matches!(inner, "" | "L" | "M" | "N" | "P" | "PE" | "PEN") || [name, bare].iter().any(|n| is_supply(n) || names_potential(n))
}

/// The name without the reference some write behind it: `Motor on\10-A1`.
fn plain(name: &str) -> &str {
    name.split('\\').next().unwrap_or(name).trim()
}

/// The text tells the kind of a wire: its colour, its size or both, as `rd 2,5`, `BK 1.5mm²` and `14 AWG`.
fn of_wire(name: &str) -> bool {
    let size = |w: &str| {
        let w = w.trim_end_matches("mm²").trim_end_matches("mm2");
        w.contains(|c: char| c.is_ascii_digit()) && w.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | 'x' | 'X' | 'G'))
    };
    let unit = |w: &str| ["awg", "mm²", "mm2", "qmm"].contains(&w.to_lowercase().as_str());
    !name.trim().is_empty() && name.split_whitespace().all(|w| is_core(w) || size(w) || unit(w))
}

/// What the names alone tell: the arrows that belong together by their page and index, and the sheets with one that stays
/// open, each time one does.
#[derive(Debug, Default, PartialEq)]
pub struct Found {
    pub pairs: Vec<[(usize, usize); 2]>,
    pub open: Vec<usize>,
}

/// An arrow at the end of a conductor with a name.
struct Arrow {
    page: usize,
    name: String,
    leaves: bool,
    /// The one that was recognised by its reference.
    known: Option<usize>,
    /// It has a reference, or a text beyond it that was not read as one.
    refers: bool,
    /// What it becomes otherwise.
    of: Interruption,
}

/// The one name along the last straight part of a conductor that ends here, right beside it and nearer to no other one.
fn name_along(page: &Page, lines: &[Line], w: &Wiring, net: usize, at: Point) -> Option<(String, Vec<usize>)> {
    let of = |n: usize| w.nets[n].wires.iter().map(|k| (w.wires[*k].a, w.wires[*k].b));
    let (a, b) = of(net).find(|l| dist(l.0, at).min(dist(l.1, at)) <= TOUCH)?;
    let k = crate::strokes::axis((a, b))?;
    let mut run = (at[k], at[k]);
    let on: Vec<(f64, f64)> = of(net).filter(|(a, b)| (a[1 - k] - at[1 - k]).abs() <= SKEW && (b[1 - k] - at[1 - k]).abs() <= SKEW).map(|(a, b)| (a[k].min(b[k]), a[k].max(b[k]))).collect();
    for _ in 0..on.len() {
        for (from, to) in &on {
            if *from <= run.1 + TOUCH && run.0 <= to + TOUCH {
                run = (run.0.min(*from), run.1.max(*to));
            }
        }
    }
    let mut found: Vec<(String, Vec<usize>)> = Vec::new();
    for l in lines {
        let name = l.text.trim();
        let level = l.angle.abs() <= LEVEL;
        if name.chars().count() > NAME_LENGTH || !name.contains(char::is_alphabetic) || level != (k == 0) || target(name, "").is_some() || named(name).is_some() {
            continue;
        }
        let Some(r) = l.ids.iter().map(|i| page.texts[*i].bounds()).reduce(union) else { continue };
        let off = |v: f64| (r[1 - k] - v).max(v - r[3 - k]);
        if r[k] < run.0 - TOUCH || r[k + 2] > run.1 + TOUCH || !(-TOUCH..=NAME_OFF).contains(&off(at[1 - k])) {
            continue;
        }
        let nearer = |n: usize| n != net && w.nets[n].real && of(n).any(|(a, b)| crate::strokes::axis((a, b)) == Some(k) && a[k].min(b[k]) < r[k + 2] && r[k] < a[k].max(b[k]) && off(a[1 - k]) <= off(at[1 - k]) + TOUCH);
        if !(0..w.nets.len()).any(nearer) && !found.iter().any(|f| f.0 == name) {
            found.push((name.to_string(), l.ids.clone()));
        }
    }
    let [one] = &found[..] else { return None };
    Some(one.clone())
}

/// One of the letters at the edge of the sheet that tell its rows.
fn of_frame(page: &Page, t: &Text) -> bool {
    let r = t.bounds();
    let at_edge = r[0] <= DEEP_HEAD || r[2] >= page.width - DEEP_HEAD;
    at_edge && rows(page).iter().any(|(y, letter)| t.text.trim() == letter && ((r[1] + r[3]) / 2.0 - y).abs() <= TOUCH)
}

/// A text beyond the end of a conductor that is none of `known`.
fn text_beyond(page: &Page, w: &Wiring, net: usize, at: Point, known: &[usize]) -> bool {
    let ends = w.nets[net].wires.iter().map(|k| (w.wires[*k].a, w.wires[*k].b)).find_map(|(a, b)| if dist(a, at) <= TOUCH { Some((b, a)) } else if dist(b, at) <= TOUCH { Some((a, b)) } else { None });
    let Some(((from, to), k)) = ends.and_then(|l| Some((l, crate::strokes::axis(l)?))) else { return true };
    let away = (to[k] - from[k]).signum();
    page.texts.iter().enumerate().filter(|(i, t)| !known.contains(i) && t.text.contains(char::is_alphanumeric)).any(|(_, t)| {
        let r = t.bounds();
        let (near, far) = if away > 0.0 { (r[k] - at[k], r[k + 2] - at[k]) } else { (at[k] - r[k + 2], at[k] - r[k]) };
        far > TOUCH && near <= BEYOND && r[1 - k] - ASIDE <= at[1 - k] && at[1 - k] <= r[3 - k] + ASIDE && !of_frame(page, t)
    })
}

fn arrows(p: usize, page: &Page, d: &Drawing) -> Vec<Arrow> {
    let (w, lines) = (&d.wiring, lines(&page.texts));
    let mut out = Vec::new();
    for (k, i) in d.interruptions.iter().enumerate().filter(|i| arrow_head(page, i.1.path).is_some()) {
        let name = i.name.clone().filter(|n| !n.trim().is_empty()).or_else(|| Some(name_along(page, &lines, w, i.net, i.at)?.0));
        let refers = std::iter::once(&i.target).chain(&i.more).any(|t| !t.trim_matches([' ', '/']).is_empty()) || text_beyond(page, w, i.net, i.at, &i.texts);
        out.extend(name.map(|name| Arrow { page: p, name, leaves: i.leaves, known: Some(k), refers, of: i.clone() }));
    }
    for g in d.groups.iter().filter(|g| !g.mark && g.paths.len() == 2) {
        let Some(pin) = g.pins.first().filter(|p| g.pins.iter().all(|q| dist(p.at, q.at) <= TOUCH)) else { continue };
        let Some(net) = pin.wire.map(|k| w.net_of[k]).filter(|n| w.nets[*n].real) else { continue };
        if d.interruptions.iter().any(|i| dist(i.at, pin.at) <= TOUCH) {
            continue;
        }
        let Some((path, leaves)) = g.paths.iter().find_map(|i| Some((*i, arrow_head(page, *i).filter(|h| dist(h.0, pin.at) <= 2.0 * TOUCH)?.1))) else { continue };
        let Some((name, texts)) = name_along(page, &lines, w, net, pin.at) else { continue };
        let refers = text_beyond(page, w, net, pin.at, &texts);
        let of = Interruption { at: pin.at.map(r3), target: String::new(), more: Vec::new(), name: Some(name.clone()), net, leaves, path, texts };
        out.push(Arrow { page: p, name, leaves, known: None, refers, of });
    }
    out
}

/// Finds them in the whole plan. Arrows that were symbols so far become ends of conductors when they are joined.
pub fn add(doc: &Document, drawings: &mut [Option<Drawing>], kinds: &[Kind]) -> Found {
    let mut out = Found::default();
    let all: Vec<Arrow> = drawings.iter().enumerate().filter_map(|(p, d)| Some((p, d.as_ref()?))).flat_map(|(p, d)| arrows(p, &doc.pages[p], d)).collect();
    if all.iter().all(|a| a.known.is_some()) {
        return out;
    }
    // Ends without an arrow have names too.
    let others: Vec<(usize, &str)> = drawings.iter().enumerate().flat_map(|(p, d)| d.iter().flat_map(|d| &d.interruptions).map(move |i| (p, i))).filter(|(p, i)| arrow_head(&doc.pages[*p], i.path).is_none()).filter_map(|(p, i)| Some((p, i.name.as_deref()?))).collect();
    let whole = drawings.iter().all(Option::is_some);
    let sheets = sheets(doc);
    // Written on another sheet it is the name of something there, if only of an arrow that was not recognised.
    let elsewhere = |a: &Arrow, b: &Arrow| doc.pages.iter().zip(kinds).enumerate().any(|(p, (page, k))| p != a.page && p != b.page && *k == Kind::Circuit && page.texts.iter().any(|t| same_name(plain(&t.text), plain(&a.name))));
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for (i, a) in all.iter().enumerate() {
        let same: Vec<usize> = (0..all.len()).filter(|j| *j != i && same_name(plain(&all[*j].name), plain(&a.name))).collect();
        let fits = |j: usize| {
            let b = &all[j];
            let structure = |p: usize| sheets.get(&p).map_or("", |s| s.structure.as_str());
            let related = structure(a.page) == structure(b.page) && (!structure(a.page).is_empty() || sheets.values().all(|s| s.structure.is_empty()));
            related && !a.refers && !b.refers && ![a, b].iter().any(|a| a.name.contains('\\') || of_potential(&a.name) || of_wire(&a.name) || of_conductor(&a.name)) && a.page != b.page && a.leaves != b.leaves && kinds[a.page] == Kind::Circuit && kinds[b.page] == Kind::Circuit
        };
        match same[..] {
            [j] if whole && fits(j) && !others.iter().any(|o| same_name(plain(o.1), plain(&a.name))) && !elsewhere(a, &all[j]) => {
                if i < j && !(a.known.is_some() && all[j].known.is_some()) {
                    pairs.push((i, j));
                }
            }
            _ if a.known.is_none() && kinds[a.page] == Kind::Circuit => out.open.push(a.page),
            _ => {}
        }
    }
    for (i, j) in pairs {
        out.pairs.push([i, j].map(|k| {
            let a = &all[k];
            let index = a.known.or_else(|| {
                let list = &mut drawings[a.page].as_mut()?.interruptions;
                list.push(a.of.clone());
                Some(list.len() - 1)
            });
            (a.page, index.unwrap_or_default())
        }));
    }
    out
}

#[cfg(test)]
mod tests;
