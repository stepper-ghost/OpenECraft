//! Joins arrows that have only the name of their conductor.
//!
//! Some plans write no reference at an arrow, or only at one of its two ends: the name along the conductor is all that
//! tells where it goes on. Two such arrows belong together when no third one of the plan has their name, they are on two
//! sheets, one leads away and the other one comes, and no reference of them leads elsewhere. With a sheet that was not
//! read, as it is a picture, nobody knows how many there are. All others stay open and are told.

use super::{columns, named, number, rows, same_name, sheets, target, targets, worded, Grid, Sheet, NAME_LENGTH, TITLE};
use crate::kinds::Kind;
use crate::labels::{lines, Line};
use crate::page::{dist, union, Document, Page, Point};
use crate::symbols::{arrow_head, Drawing, Interruption};
use crate::wires::{r3, Wiring, SKEW, TOUCH};
use std::collections::{BTreeSet, HashMap};

/// How far the name is from its conductor.
const NAME_OFF: f64 = 2.0;
/// The steepest text that is level, in degrees.
const LEVEL: f64 = 0.5;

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
    at: Point,
    leaves: bool,
    /// The one that was recognised by its reference.
    known: Option<usize>,
    references: Vec<String>,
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

fn arrows(p: usize, page: &Page, d: &Drawing) -> Vec<Arrow> {
    let (w, lines) = (&d.wiring, lines(&page.texts));
    let mut out = Vec::new();
    for (k, i) in d.interruptions.iter().enumerate().filter(|i| arrow_head(page, i.1.path).is_some()) {
        let name = i.name.clone().filter(|n| !n.trim().is_empty()).or_else(|| Some(name_along(page, &lines, w, i.net, i.at)?.0));
        let references = std::iter::once(&i.target).chain(&i.more).filter(|t| !t.trim_matches([' ', '/']).is_empty()).cloned().collect();
        out.extend(name.map(|name| Arrow { page: p, name, at: i.at, leaves: i.leaves, known: Some(k), references, of: i.clone() }));
    }
    for g in d.groups.iter().filter(|g| !g.mark && g.paths.len() == 2) {
        let Some(pin) = g.pins.first().filter(|p| g.pins.iter().all(|q| dist(p.at, q.at) <= TOUCH)) else { continue };
        let Some(net) = pin.wire.map(|k| w.net_of[k]).filter(|n| w.nets[*n].real) else { continue };
        if d.interruptions.iter().any(|i| dist(i.at, pin.at) <= TOUCH) {
            continue;
        }
        let Some((path, leaves)) = g.paths.iter().find_map(|i| Some((*i, arrow_head(page, *i).filter(|h| dist(h.0, pin.at) <= 2.0 * TOUCH)?.1))) else { continue };
        let Some((name, texts)) = name_along(page, &lines, w, net, pin.at) else { continue };
        let of = Interruption { at: pin.at.map(r3), target: String::new(), more: Vec::new(), name: Some(name.clone()), net, leaves, path, texts };
        out.push(Arrow { page: p, name, at: pin.at, leaves, known: None, references: Vec::new(), of });
    }
    out
}

/// The number of a sheet, or the one behind its word.
fn number_of(page: &Page, sheet: Option<&Sheet>) -> Option<String> {
    if let Some(s) = sheet {
        return Some(s.number.clone());
    }
    let found: BTreeSet<String> = page.texts.iter().filter(|t| t.at[1] >= page.height - TITLE).filter_map(|t| worded(&t.text)).map(|w| number(&w.1)).collect();
    if found.len() == 1 { found.into_iter().next() } else { None }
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
    let mut grids: HashMap<usize, Grid> = HashMap::new();
    let mut leads = |a: &Arrow, b: &Arrow| {
        let page = &doc.pages[b.page];
        let grid = grids.entry(b.page).or_insert_with(|| Grid { columns: columns(page), rows: rows(page), targets: targets(page) });
        let number = number_of(page, sheets.get(&b.page));
        a.references.iter().all(|r| target(named(r).map_or(r.as_str(), |n| n.1), "").is_some_and(|to| Some(&to.sheet) == number.as_ref() && grid.holds(&to, b.at)))
    };
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for (i, a) in all.iter().enumerate() {
        let same: Vec<usize> = (0..all.len()).filter(|j| *j != i && same_name(&all[*j].name, &a.name)).collect();
        let fits = |j: usize| {
            let b = &all[j];
            a.page != b.page && a.leaves != b.leaves && kinds[a.page] == Kind::Circuit && kinds[b.page] == Kind::Circuit
        };
        match same[..] {
            [j] if whole && fits(j) && !others.iter().any(|o| same_name(o.1, &a.name)) && leads(a, &all[j]) && leads(&all[j], a) => {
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
