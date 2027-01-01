//! Macros of the devices of a plan: all symbols of a device that stand beside each other are one, however often the
//! plan draws it, and so are devices wired to each other alone, such as the breaker, contactor and motor of a branch,
//! that it draws again. The project keeps them, no library is changed.
//!
//! A device of which something is not recognised is no macro. In a macro is nothing of its plan: no structure, numbers,
//! texts or conductors to other devices. Its name comes from all of its drawing: the same drawing has one name in every
//! plan, and one of that name in the library is used in place of it. Drawings that differ by more than a trace have
//! different ones.
//!
//! A net of two connections ties its devices together, one of three or more is a rail and divides. The same symbols
//! wired the same way are one assembly, however long the conductors are. Two devices are one when several conductors
//! join them. One with a device without a tag is no macro.

use crate::source::{form, near};
use device::{Kind, Sheet, Times};
use drawing::Look;
use openecraft_core::macros::{as_kept, capture};
use openecraft_core::model::{Page, Project, SymbolInst, Wire};
use openecraft_core::ops::Clip;
use openecraft_core::symbols::{ContactKind, Func};
use openecraft_core::symlib::PREFIX;
use openecraft_import::model::{Definition, Source};
use std::collections::{BTreeMap, BTreeSet, HashMap};

mod device;
mod drawing;

/// An assembly is drawn at least this often.
const TIMES: usize = 2;
/// Symbols of an assembly; more are a whole circuit.
const SYMBOLS: std::ops::RangeInclusive<usize> = 2..=24;
/// Devices of an assembly besides its terminals; two are a contact and what it switches, unless so many conductors go
/// from one to the other, as from a contactor to its motor.
const DEVICES: usize = 3;
const CONDUCTORS: usize = 2;
/// Letters of a tag that say what a device is; a longer word is one of the plan.
const LETTERS: usize = 2;
/// A longer name of a connection is a text.
const NAME: usize = 8;
/// So many other macros of the same devices are named.
const RELATED: usize = 3;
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
    /// The same for the same devices wired the same way in this plan.
    look: String,
    /// The number of its drawing.
    print: u64,
}

/// The symbols of a device beside each other on a page. `unclear`: they are not all of it.
struct Beside {
    symbols: Vec<usize>,
    /// The shapes of the page that belong to them.
    shapes: Vec<u64>,
    unclear: bool,
}

/// Such symbols that are a macro.
struct Device {
    page: usize,
    tag: String,
    symbols: Vec<usize>,
    shapes: Vec<u64>,
    look: Look,
    /// Names of its connections that are known.
    told: usize,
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

/// The assemblies of a page whose devices are all there, by the symbols of its devices.
fn of_page(prj: &Project, types: &HashMap<String, usize>, number: usize, sheet: &Sheet, devices: &[Beside]) -> Vec<Assembly> {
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
        let tags: BTreeSet<&str> = symbols.iter().filter(|k| !terminal(**k)).map(|k| page.symbols[*k].tag.as_str()).collect();
        let split = |d: &Beside| d.symbols.iter().any(|k| symbols.contains(k)) && (d.unclear || !d.symbols.iter().all(|k| symbols.contains(k)));
        let joined = |k: usize| tags.len() + 1 == DEVICES && conductors(page, &pins, &other, &symbols, k, &terminal) >= CONDUCTORS;
        let enough = tags.len() >= DEVICES || symbols.iter().find(|k| !terminal(**k)).is_some_and(|k| joined(*k));
        if !SYMBOLS.contains(&symbols.len()) || !enough || devices.iter().any(split) {
            continue;
        }
        symbols.sort_by_key(|k| place(page.symbols[*k].pos));
        let wires: Vec<&Wire> = between.iter().filter(|b| root(&mut of, b.0) == group).flat_map(|b| &b.1).map(|k| &page.wires[*k]).collect();
        let shapes: Vec<u64> = devices.iter().filter(|d| d.symbols.iter().all(|k| symbols.contains(k))).flat_map(|d| d.shapes.iter().copied()).collect();
        let items = symbols.iter().map(|k| page.symbols[*k].id).chain(wires.iter().map(|w| w.id)).chain(shapes.iter().copied()).collect();
        let look = symbols.iter().map(|k| walk(page, types, &pins, &other, *k)).min().unwrap_or_default();
        let print = sheet.look(&symbols, &shapes, wires.iter().map(|w| [drawing::spot(w.a), drawing::spot(w.b)]).collect()).print();
        out.push(Assembly { page: number, symbols, items, look, print });
    }
    out
}

/// How many conductors go from the device of the symbol `of` to another one of these symbols, also through terminals.
fn conductors(page: &Page, pins: &[Vec<Place>], other: &HashMap<End, End>, symbols: &[usize], of: usize, terminal: &dyn Fn(usize) -> bool) -> usize {
    let own = |k: usize| !terminal(k) && page.symbols[k].tag == page.symbols[of].tag;
    let leads = |mut at: End| {
        for _ in 0..symbols.len() {
            let Some(&(k, i)) = other.get(&at) else { return false };
            if !terminal(k) {
                return !own(k);
            }
            if pins[k].len() != 2 {
                return false;
            }
            at = (k, 1 - i);
        }
        false
    };
    symbols.iter().filter(|k| own(**k)).flat_map(|k| (0..pins[*k].len()).map(move |i| (*k, i))).filter(|e| leads(*e)).count()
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

/// The name read for a connection is the tag of its device once more.
fn is_tag(name: &str, tag: &str) -> bool {
    tag.rsplit(['-', '+', '=']).next() == Some(name)
}

/// The letters of a tag, by IEC 81346 the class of the device.
fn class(tag: &str) -> String {
    let tag = tag.rsplit(['-', ' ']).next().unwrap_or(tag);
    let word: String = tag.trim_start_matches(|c: char| !c.is_ascii_alphabetic()).chars().take_while(char::is_ascii_alphabetic).collect();
    let letters = if word.len() > LETTERS || word.bytes().any(|b| b.is_ascii_lowercase()) { 1 } else { LETTERS };
    word.chars().take(letters).collect::<String>().to_ascii_uppercase()
}

/// The letters of the devices, `Q-K-M`.
fn letters<'a>(tags: impl Iterator<Item = &'a str>) -> String {
    let mut out: Vec<String> = Vec::new();
    for word in tags.map(class) {
        if !word.is_empty() && !out.contains(&word) {
            out.push(word);
        }
    }
    out.join("-")
}

/// The clip without what belongs to its plan: the structure, texts and values, the numbers of tags and terminals.
fn clean(clip: Clip, terminals: &BTreeSet<u64>) -> Clip {
    let mut tags: BTreeMap<String, String> = BTreeMap::new();
    let mut used: BTreeMap<String, usize> = BTreeMap::new();
    let mut last: BTreeMap<String, usize> = BTreeMap::new();
    let mut symbols = Vec::new();
    for s in &clip.symbols {
        let tag = tags.entry(s.tag.clone()).or_insert_with(|| {
            let letters = Some(class(&s.tag)).filter(|l| !l.is_empty()).unwrap_or_else(|| "A".into());
            let n = used.entry(letters.clone()).or_default();
            *n += 1;
            format!("-{letters}{n}")
        }).clone();
        let label = if terminals.contains(&s.id) {
            let n = last.entry(tag.clone()).or_default();
            *n += 1;
            n.to_string()
        } else {
            String::new()
        };
        let pins = s.pins.iter().map(|n| if n.contains(':') || n.chars().count() > NAME || is_tag(n.trim(), &s.tag) { String::new() } else { n.clone() }).collect();
        symbols.push(SymbolInst { id: s.id, sym: s.sym.clone(), pos: s.pos, rot: s.rot, mirror: s.mirror, tag, label, pins, auxiliary: s.auxiliary, tag_offset: s.tag_offset, ..SymbolInst::default() });
    }
    // A device that leads on another sheet of its plan leads here itself.
    for tag in tags.values() {
        let own: Vec<usize> = (0..symbols.len()).filter(|k| symbols[*k].tag == *tag).collect();
        if own.iter().all(|k| symbols[*k].auxiliary) {
            if let Some(k) = own.into_iter().rev().max_by_key(|k| symbols[*k].pins.len()) {
                symbols[k].auxiliary = false;
            }
        }
    }
    let wires = clip.wires.iter().map(|w| Wire { id: w.id, a: w.a, b: w.b, ..Wire::default() }).collect();
    Clip { magic: clip.magic, symbols, symbol_defs: clip.symbol_defs, wires, shapes: clip.shapes, ..Clip::default() }
}

/// The devices of the plan by their drawing, the one that says most about its connections first, and its assemblies.
fn devices(prj: &Project, src: &Source) -> (Vec<Vec<Device>>, Vec<Assembly>) {
    let types = types(src);
    let mut times: HashMap<&str, Times> = HashMap::new();
    let table = prj.symbol_table();
    for page in &prj.pages {
        let ends: BTreeSet<Place> = page.wires.iter().flat_map(|w| [place(w.a), place(w.b)]).collect();
        for s in page.symbols.iter().filter(|s| !s.tag.is_empty()) {
            let def = table.get(&s.sym);
            let pole = def.as_ref().filter(|d| d.func == Func::Aux(ContactKind::MainNo)).is_some_and(|d| (0..d.pins.len()).any(|i| ends.contains(&place(d.pin_world(i, s.pos, s.rot, s.mirror)))));
            let of = times.entry(&s.tag).or_default();
            of.symbols += 1;
            of.poles += usize::from(pole);
            of.large += usize::from(def.as_ref().is_some_and(|d| d.pins.len() > 2));
            of.parts += usize::from(def.as_ref().is_none_or(|d| d.func != Func::Main { mirror: false }));
            of.names.extend(s.pins.iter().map(|n| n.trim()).filter(|n| !n.is_empty() && !is_tag(n, &s.tag)));
        }
    }
    let (mut all, mut assemblies) = (Vec::new(), Vec::new());
    for (number, page) in prj.pages.iter().enumerate() {
        let sheet = Sheet::new(prj, page, src);
        let mut out = Vec::new();
        for group in sheet.devices(&times) {
            let shapes = if let Kind::Whole(s) | Kind::Small(s) = &group.kind { s.clone() } else { Vec::new() };
            out.push(Beside { symbols: group.symbols.clone(), shapes, unclear: matches!(group.kind, Kind::Unclear) });
            if let Kind::Whole(shapes) = group.kind {
                let look = sheet.look(&group.symbols, &shapes, Vec::new());
                let told = group.symbols.iter().flat_map(|k| &page.symbols[*k].pins).filter(|n| !n.is_empty()).count();
                all.push(Device { page: number, tag: page.symbols[group.symbols[0]].tag.clone(), symbols: group.symbols, shapes, look, told });
            }
        }
        assemblies.extend(of_page(prj, &types, number, &sheet, &out));
    }
    all.sort_by_key(|d| std::cmp::Reverse(d.told));
    let mut kinds: Vec<Vec<Device>> = Vec::new();
    for d in all {
        match kinds.iter_mut().find(|k| k[0].look.alike(&d.look)) {
            Some(k) => k.push(d),
            None => kinds.push(vec![d]),
        }
    }
    kinds.sort_by_key(|k| (k[0].page, k[0].symbols[0]));
    (kinds, assemblies)
}

/// The drawn items of a page as a macro of the project, with nothing of the plan in it. One whose name is there already is
/// the same drawing but for a trace and not kept twice: a number behind the name would depend on the order in the plan.
fn add(prj: &mut Project, page: usize, items: &BTreeSet<u64>, what: &str, print: u64, description: String) -> Option<usize> {
    let name = format!("PDF {what}{}{print:016x}", if what.is_empty() { "" } else { " " });
    if prj.component_classes.iter().any(|k| k.name == name) {
        return None;
    }
    let mut m = capture(prj, page, Some(items), "").ok()?;
    let table = prj.symbol_table();
    let terminals = m.clip.symbols.iter().filter(|s| table.get(&s.sym).is_some_and(|d| d.func == Func::Terminal)).map(|s| s.id).collect();
    m.clip = clean(m.clip, &terminals);
    m.properties = Default::default();
    m.name = name;
    m.category = CATEGORY.into();
    m.description = description;
    prj.component_classes.push(as_kept(&m).into());
    Some(prj.component_classes.len() - 1)
}

/// Keeps the devices and assemblies of the project written from `src` as its macros and gives their number.
pub fn keep(prj: &mut Project, src: &Source) -> usize {
    let (kinds, assemblies) = devices(prj, src);
    let before = prj.component_classes.len();
    let mut all: BTreeMap<String, Vec<Assembly>> = BTreeMap::new();
    for a in assemblies {
        all.entry(a.look.clone()).or_default().push(a);
    }
    let mut found: Vec<Vec<Assembly>> = all.into_values().filter(|l| l.len() >= TIMES).collect();
    found.sort_by_key(|l| (l[0].page, l[0].items.first().copied()));
    for list in found {
        // The one that says most about its devices.
        let of = |a: &Assembly| a.symbols.iter().map(|k| prj.pages[a.page].symbols[*k].clone()).collect::<Vec<_>>();
        let told = |a: &&Assembly| of(a).iter().flat_map(|s| s.pins.clone()).filter(|n| !n.is_empty()).count();
        let Some(best) = list.iter().rev().filter(|a| of(a).iter().all(|s| !s.tag.is_empty())).max_by_key(told) else { continue };
        let what = letters(of(best).iter().map(|s| s.tag.as_str()));
        add(prj, best.page, &best.items, &what, best.print, format!("{what} ×{}", list.len()));
    }
    let mut kept: Vec<(usize, BTreeSet<&str>)> = Vec::new();
    for list in &kinds {
        let best = &list[0];
        let items: BTreeSet<u64> = best.symbols.iter().map(|k| prj.pages[best.page].symbols[*k].id).chain(best.shapes.iter().copied()).collect();
        let what = letters(std::iter::once(best.tag.as_str()));
        if let Some(k) = add(prj, best.page, &items, &what, best.look.print(), format!("{what} ×{}", list.len()).trim().to_string()) {
            kept.push((k, list.iter().map(|d| d.tag.as_str()).collect()));
        }
    }
    // The coil of a contactor and its main contacts are two macros of one device: each says which the other is.
    for (k, tags) in &kept {
        let mut other: Vec<(usize, usize)> = kept.iter().filter(|o| o.0 != *k).map(|o| (o.1.intersection(tags).count(), o.0)).filter(|o| o.0 > 0).collect();
        other.sort_by_key(|o| (std::cmp::Reverse(o.0), o.1));
        let names: Vec<String> = other.iter().take(RELATED).map(|o| prj.component_classes[o.1].name.clone()).collect();
        if !names.is_empty() {
            let mut m = (*prj.component_classes[*k]).clone();
            m.description = format!("{} + {}", m.description, names.join(", "));
            prj.component_classes[*k] = m.into();
        }
    }
    prj.component_classes.len() - before
}

#[cfg(test)]
mod tests;
