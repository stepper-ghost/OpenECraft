//! Macros of what a plan draws again and again: devices wired to each other alone, such as the breaker, contactor and
//! motor of a branch, and single devices with many connections. The project keeps them, no library is changed.
//!
//! A net of two connections ties its devices together, one of three or more is a rail and divides. The same symbols wired
//! the same way are one assembly, however long the conductors are. One with a device without a tag is no macro.

use crate::source::{form, near};
use openecraft_core::macros::{as_kept, capture};
use openecraft_core::model::{Page, Project};
use openecraft_core::symbols::Func;
use openecraft_core::symlib::PREFIX;
use openecraft_import::model::{Definition, Source};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// An assembly is drawn at least this often.
const TIMES: usize = 2;
/// Connections of a device that is a macro by itself.
const CONNECTIONS: usize = 4;
/// Devices of an assembly; more are a whole circuit.
const DEVICES: std::ops::RangeInclusive<usize> = 2..=24;
const CATEGORY: &str = "PDF";

type Place = (i64, i64);
/// A symbol of a page and its connection.
type End = (usize, usize);

fn place(q: openecraft_core::geom::P) -> Place {
    ((f64::from(q.x) * 100.0).round() as i64, (f64::from(q.y) * 100.0).round() as i64)
}

/// A level or upright wire holds the place between its ends.
fn holds((a, b): (Place, Place), q: Place) -> bool {
    let (low, high) = ((a.0.min(b.0), a.1.min(b.1)), (a.0.max(b.0), a.1.max(b.1)));
    (a.0 == b.0 || a.1 == b.1) && (low.0..=high.0).contains(&q.0) && (low.1..=high.1).contains(&q.1)
}

fn root(of: &mut [usize], mut k: usize) -> usize {
    while of[k] != k {
        of[k] = of[of[k]];
        k = of[k];
    }
    k
}

/// Devices of a page with the conductors between them.
struct Assembly {
    page: usize,
    symbols: Vec<usize>,
    items: BTreeSet<u64>,
    look: String,
}

/// The nets of a page: their wires and connections.
fn nets(page: &Page, pins: &[Vec<Place>]) -> Vec<(Vec<usize>, Vec<End>)> {
    let lines: Vec<(Place, Place)> = page.wires.iter().map(|w| (place(w.a), place(w.b))).collect();
    let mut of: Vec<usize> = (0..lines.len()).collect();
    let marks: BTreeSet<Place> = lines.iter().flat_map(|l| [l.0, l.1]).chain(page.junctions.iter().map(|j| place(j.pos))).chain(pins.iter().flatten().copied()).collect();
    let mut at: HashMap<Place, usize> = HashMap::new();
    for q in marks {
        let on: Vec<usize> = (0..lines.len()).filter(|k| holds(lines[*k], q) || lines[*k].0 == q || lines[*k].1 == q).collect();
        let Some(&first) = on.first() else { continue };
        at.insert(q, first);
        for k in on {
            let (a, b) = (root(&mut of, first), root(&mut of, k));
            of[b] = a;
        }
    }
    let mut out: BTreeMap<usize, (Vec<usize>, Vec<End>)> = BTreeMap::new();
    for k in 0..lines.len() {
        out.entry(root(&mut of, k)).or_default().0.push(k);
    }
    for (s, q) in pins.iter().enumerate().flat_map(|(s, l)| l.iter().enumerate().map(move |(i, q)| ((s, i), q))) {
        if let Some(k) = at.get(q) {
            out.entry(root(&mut of, *k)).or_default().1.push(s);
        }
    }
    out.into_values().collect()
}

/// Each symbol of the project by the first that looks the same.
fn types(src: &Source) -> HashMap<String, usize> {
    let mut of: HashMap<String, Vec<(&Definition, usize)>> = HashMap::new();
    src.definitions.values().enumerate().map(|(k, d)| {
        let alike = of.entry(form(d)).or_default();
        let first = alike.iter().find(|a| near(a.0, d)).map(|a| a.1).unwrap_or_else(|| {
            alike.push((d, k));
            k
        });
        (format!("{PREFIX}{}", d.key), first)
    }).collect()
}

fn of_page(prj: &Project, types: &HashMap<String, usize>, number: usize) -> Vec<Assembly> {
    let page = &prj.pages[number];
    let table = prj.symbol_table();
    let mut pins = Vec::new();
    let mut device = Vec::new();
    for s in &page.symbols {
        let def = table.get(&s.sym);
        pins.push(def.as_ref().map(|d| (0..d.pins.len()).map(|i| place(d.pin_world(i, s.pos, s.rot, s.mirror))).collect()).unwrap_or_default());
        device.push(def.is_some_and(|d| !matches!(d.func, Func::Interruption | Func::Graphic)));
    }
    let mut of: Vec<usize> = (0..page.symbols.len()).collect();
    let mut between: Vec<(usize, Vec<usize>)> = Vec::new();
    let mut other: HashMap<End, End> = HashMap::new();
    for (wires, ends) in nets(page, &pins) {
        if let [a, b] = ends[..] {
            if a.0 != b.0 && device[a.0] && device[b.0] {
                let (x, y) = (root(&mut of, a.0), root(&mut of, b.0));
                of[y] = x;
                between.push((a.0, wires));
                other.extend([(a, b), (b, a)]);
            }
        }
    }
    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for k in (0..page.symbols.len()).filter(|k| device[*k]) {
        groups.entry(root(&mut of, k)).or_default().push(k);
    }
    let terminal = |k: usize| table.get(&page.symbols[k].sym).is_some_and(|d| d.func == Func::Terminal);
    let mut out = Vec::new();
    for (group, mut symbols) in groups {
        let single = symbols.len() == 1 && pins[symbols[0]].len() >= CONNECTIONS && !terminal(symbols[0]);
        if !single && (!DEVICES.contains(&symbols.len()) || symbols.iter().all(|k| terminal(*k))) {
            continue;
        }
        symbols.sort_by_key(|k| place(page.symbols[*k].pos));
        let wires = between.iter().filter(|b| root(&mut of, b.0) == group).flat_map(|b| &b.1).map(|k| page.wires[*k].id);
        let items = symbols.iter().map(|k| page.symbols[*k].id).chain(wires).collect();
        let look = symbols.iter().map(|k| walk(page, types, &pins, &other, *k)).min().unwrap_or_default();
        out.push(Assembly { page: number, symbols, items, look });
    }
    out
}

/// The symbols and the connections between them, numbered on the way from `start`. Each connection leads to one other
/// at most, so the same assembly gives the same text from the same device.
fn walk(page: &Page, types: &HashMap<String, usize>, pins: &[Vec<Place>], other: &HashMap<End, End>, start: usize) -> String {
    let (mut order, mut out, mut k) = (vec![start], String::new(), 0);
    while k < order.len() {
        let s = order[k];
        out += &format!("{:?};", types.get(&page.symbols[s].sym));
        for i in 0..pins[s].len() {
            let Some(&(t, j)) = other.get(&(s, i)) else { continue };
            let n = order.iter().position(|o| *o == t).unwrap_or_else(|| {
                order.push(t);
                order.len() - 1
            });
            out += &format!("{i}-{n}.{j};");
        }
        k += 1;
    }
    out
}

/// The letters of the devices, `Q-K-M`.
fn letters(page: &Page, symbols: &[usize]) -> String {
    let mut out: Vec<String> = Vec::new();
    for tag in symbols.iter().map(|k| page.symbols[*k].tag.as_str()).filter(|t| !t.is_empty()) {
        let tag = tag.rsplit(['-', ' ']).next().unwrap_or(tag);
        let word: String = tag.trim_start_matches(|c: char| !c.is_alphabetic()).chars().take_while(|c| c.is_alphabetic()).collect();
        if !word.is_empty() && !out.contains(&word) {
            out.push(word);
        }
    }
    out.join("-")
}

/// Keeps the assemblies of the project written from `src` as its macros and gives their number.
pub fn keep(prj: &mut Project, src: &Source) -> usize {
    let types = types(src);
    let mut all: BTreeMap<String, Vec<Assembly>> = BTreeMap::new();
    for number in 0..prj.pages.len() {
        for a in of_page(prj, &types, number) {
            all.entry(a.look.clone()).or_default().push(a);
        }
    }
    let mut found: Vec<Vec<Assembly>> = all.into_values().filter(|l| l[0].symbols.len() == 1 || l.len() >= TIMES).collect();
    found.sort_by_key(|l| (l[0].page, l[0].items.first().copied()));
    let mut kept = 0;
    for list in found {
        // The one that says most about its devices.
        let of = |a: &Assembly| a.symbols.iter().map(|k| prj.pages[a.page].symbols[*k].clone()).collect::<Vec<_>>();
        let told = |a: &&Assembly| of(a).iter().flat_map(|s| s.pins.clone()).filter(|n| !n.is_empty()).count();
        let Some(best) = list.iter().rev().filter(|a| of(a).iter().all(|s| !s.tag.is_empty())).max_by_key(told) else { continue };
        let Ok(mut m) = capture(prj, best.page, Some(&best.items), "") else { continue };
        let what = letters(&prj.pages[best.page], &best.symbols);
        // The same name in two projects shall not stand for different drawings.
        let print = openecraft_core::macro_boxes::fingerprint(&m.clip) as u32;
        m.name = format!("PDF {what}{}{print:08x}", if what.is_empty() { "" } else { " " });
        m.category = CATEGORY.into();
        m.description = format!("{what} ×{}", list.len());
        if prj.component_classes.iter().any(|k| k.name == m.name) {
            continue;
        }
        prj.component_classes.push(as_kept(&m).into());
        kept += 1;
    }
    kept
}

#[cfg(test)]
mod tests;
