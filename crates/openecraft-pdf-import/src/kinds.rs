//! Tells the pages with circuits from lists, terminal diagrams and layouts: only circuits have wires.
//!
//! One page alone often does not say it, three straight wires look like a table. So the whole document
//! decides: wires cross or meet in dots on the sheets of a circuit or go on at another place and hardly ever
//! on others, and a section of the bookmarks holds sheets of one kind. Lines at the same place on half of the pages belong to the form.
//! A page shows it alone when many devices with a name each stand in line with conductors and it names a potential.

use crate::page::{Document, Page, Rect};
use crate::symbols::{Drawing, Group};
use crate::terminals::is_circle;
use crate::wires::{Doubt, NodeKind, Wiring};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Crossings, lines that go on at another place or dots where conductors meet that show a circuit, and tables that show
/// none.
const CROSSINGS: usize = 2;
const REFERENCES: usize = 2;
const DOTS: usize = 3;
const TABLES: usize = 20;
/// Lines cross on drawings of machines and buildings too: crossings count in a section with so many names of devices or
/// voltages for each page. A page with fewer texts than this has its letters drawn as lines and says nothing about it.
const NAMES: usize = 3;
const TEXTS: usize = 10;
/// Names may be drawn as lines: then several coils or terminals on pages of the section do as well.
const DEVICES: usize = 2;
/// Named devices in line with their conductors that make a page a circuit on its own. Machines, floor plans and
/// tables have lines on both sides of a shape as well, but hardly ever a name of its own beside each of many.
const NAMED_DEVICES: usize = 6;
/// How far from its device a name stands at most, in heights of its letters.
const BESIDE: f64 = 2.0;
/// A device is not flat: least distance of its connections as a share of its width across the conductor.
const FLAT: f64 = 0.25;
/// Pages of a section with crossings: their least number and share.
const SECTION: usize = 2;
const SECTION_SHARE: f64 = 0.15;
/// A line of the form: on how many pages it stands at one place.
const FORM_SHARE: f64 = 0.5;
const FORM_LEAST: usize = 5;
const SAME_SHEET: f64 = 5.0;
const DEPTH: usize = 8;
/// The connections of a terminal within a conductor are in one line.
const IN_LINE: f64 = 0.1;
/// The section of all pages whose own has fewer than `SECTION` pages with wires: they are decided together.
const SMALL: usize = usize::MAX;
/// Potentials without a voltage in their name.
const POTENTIALS: [&str; 9] = ["L1", "L2", "L3", "PE", "GND", "L+", "VCC", "VDD", "VSS"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Circuit,
    /// It has wires, but nothing shows that it is a circuit.
    Unclear,
    Other,
}

#[derive(Default)]
struct Branch {
    level: usize,
    pages: BTreeSet<usize>,
    children: Vec<usize>,
}

/// The section each page is in: the highest level of bookmarks that shares out the pages. Bookmarks
/// for each single page say nothing, then sheets of one size make a section.
fn sections(doc: &Document) -> HashMap<usize, usize> {
    let mut all: Vec<Branch> = Vec::new();
    let (mut top, mut stack) = (Vec::new(), Vec::<usize>::new());
    for b in &doc.bookmarks {
        while stack.last().is_some_and(|k| all[*k].level >= b.level) {
            stack.pop();
        }
        let k = all.len();
        all.push(Branch { level: b.level, pages: BTreeSet::new(), children: Vec::new() });
        match stack.last() {
            Some(&p) => all[p].children.push(k),
            None => top.push(k),
        }
        stack.push(k);
        if let Some(page) = b.page {
            for &p in &stack {
                all[p].pages.insert(page);
            }
        }
    }
    let filled = |keys: &[usize]| keys.iter().copied().filter(|k| !all[*k].pages.is_empty()).collect::<Vec<_>>();
    let mut level = filled(&top);
    for _ in 0..DEPTH {
        let mut seen = HashSet::new();
        if level.len() >= 2 && level.iter().flat_map(|k| &all[*k].pages).all(|p| seen.insert(*p)) {
            if level.iter().any(|k| all[*k].pages.len() > 1) {
                return level.iter().flat_map(|k| all[*k].pages.iter().map(move |p| (*p, *k))).collect();
            }
            let mut sizes: Vec<[f64; 2]> = Vec::new();
            return doc.pages.iter().enumerate().map(|(p, page)| {
                let k = sizes.iter().position(|s| (s[0] - page.width).abs() <= SAME_SHEET && (s[1] - page.height).abs() <= SAME_SHEET).unwrap_or_else(|| {
                    sizes.push([page.width, page.height]);
                    sizes.len() - 1
                });
                (p, k)
            }).collect();
        }
        let Some(next) = level.iter().map(|k| filled(&all[*k].children)).find(|c| c.len() >= 2) else { return HashMap::new() };
        level = next;
    }
    HashMap::new()
}

type Place = [i64; 4];

fn places(w: &Wiring, net: usize) -> Vec<Place> {
    let place = |k: &usize| {
        let l = &w.wires[*k];
        let [a, b] = [l.a, l.b].map(|p| p.map(|v| v.round_ties_even() as i64));
        let (a, b) = (a.min(b), a.max(b));
        [a[0], a[1], b[0], b[1]]
    };
    w.nets[net].wires.iter().map(place).collect()
}

/// The nets of each page that are lines of the form only.
fn form_nets(drawings: &[Option<Drawing>]) -> Vec<HashSet<usize>> {
    let pages = drawings.iter().flatten().count();
    let nets: Vec<Vec<(usize, Vec<Place>)>> = drawings.iter().map(|d| d.iter().flat_map(|d| (0..d.wiring.nets.len()).filter(|n| d.wiring.nets[*n].real).map(|n| (n, places(&d.wiring, n)))).collect()).collect();
    if pages < FORM_LEAST {
        return vec![HashSet::new(); drawings.len()];
    }
    let mut count: HashMap<Place, usize> = HashMap::new();
    for page in &nets {
        for p in page.iter().flat_map(|n| &n.1).collect::<HashSet<_>>() {
            *count.entry(*p).or_default() += 1;
        }
    }
    let least = (FORM_SHARE * pages as f64).max(FORM_LEAST as f64);
    nets.into_iter().map(|page| page.into_iter().filter(|(_, places)| places.iter().all(|p| count[p] as f64 >= least)).map(|n| n.0).collect()).collect()
}

#[derive(Clone, Copy, Default)]
struct Signs {
    wires: usize,
    crossings: usize,
    dots: usize,
    tables: usize,
    references: usize,
    /// The names of devices and voltages; none when there are too few texts to tell.
    names: Option<usize>,
    /// Coils by the names of their connections, and terminals within a conductor.
    devices: usize,
    /// Devices in line with their conductors, each with a name of its own beside it.
    named_devices: usize,
    /// It names a voltage or another potential.
    potential: bool,
}

/// `-K1`, `Q101`, `24VDC`.
fn is_name(s: &str) -> bool {
    let s = s.trim().trim_start_matches(['-', '=', '+']);
    let letters = s.bytes().take_while(u8::is_ascii_uppercase).count();
    let device = (1..=3).contains(&letters) && s.len() <= 8 && s.as_bytes().get(letters).is_some_and(u8::is_ascii_digit);
    let unit = s.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ',');
    device || unit.len() < s.len() && matches!(unit.trim_start(), "V" | "VAC" | "VDC" | "V AC" | "V DC")
}

fn devices(page: &Page, d: &Drawing) -> usize {
    let count = |name: &str| page.texts.iter().filter(|t| t.text.trim() == name).count();
    let within = |g: &&Group| matches!(&g.pins[..], [a, b] if a.wire.is_some() && b.wire.is_some() && (0..2).any(|k| (a.at[k] - b.at[k]).abs() < IN_LINE));
    count("A1").min(count("A2")) + d.groups.iter().filter(within).filter(|g| is_circle(page, g)).count()
}

/// `-K1`, `Q101`: letters and a number, nothing else.
fn is_device(s: &str) -> bool {
    let s = s.trim().trim_start_matches(['-', '=', '+']);
    let letters = s.bytes().take_while(u8::is_ascii_uppercase).count();
    (1..=3).contains(&letters) && (letters + 1..=8).contains(&s.len()) && s.bytes().skip(letters).all(|c| c.is_ascii_digit())
}

/// `24VDC`, `+5 V`, `132 kV`, `0V`, `L1`, `PE`.
fn is_potential(s: &str) -> bool {
    let s = s.trim();
    let volts = s.trim_start_matches(['-', '+']);
    let unit = volts.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ',');
    let number = &volts[..volts.len() - unit.len()];
    let voltage = number.ends_with(|c: char| c.is_ascii_digit()) && matches!(unit.trim_start(), "V" | "VAC" | "VDC" | "V AC" | "V DC" | "kV" | "KV");
    voltage || POTENTIALS.contains(&s)
}

fn gap(a: Rect, b: Rect) -> f64 {
    let along = |k: usize| (a[k] - b[k + 2]).max(b[k] - a[k + 2]).max(0.0);
    along(0).hypot(along(1))
}

/// Conductors of different nets lead away from it on opposite sides, in one line.
fn passes(g: &Group, w: &Wiring, real: impl Fn(usize) -> bool) -> bool {
    let ends: Vec<_> = g.pins.iter().filter_map(|p| Some((p.at, p.dir?.vector(), w.net_of[p.wire?]))).filter(|e| real(e.2)).collect();
    ends.iter().enumerate().any(|(k, a)| ends[..k].iter().any(|b| {
        let along = usize::from(a.1[0] == 0.0);
        let across = 1 - along;
        a.2 != b.2
            && a.1[along] == -b.1[along]
            && b.1[across] == 0.0
            && (a.0[across] - b.0[across]).abs() < IN_LINE
            && (a.0[along] - b.0[along]).abs() >= FLAT * (g.frame[across + 2] - g.frame[across])
    }))
}

/// Devices in line with their conductors that have a name beside them. A name counts for one device only.
fn named_devices(page: &Page, d: &Drawing, real: impl Fn(usize) -> bool) -> usize {
    let names: Vec<(&str, f64, Rect)> = page.texts.iter().filter(|t| t.size > 0.0 && is_device(&t.text)).map(|t| (t.text.trim().trim_start_matches(['-', '=', '+']), t.size, t.bounds())).collect();
    if names.len() < NAMED_DEVICES {
        return 0;
    }
    let mut pairs: Vec<(f64, &str, usize)> = Vec::new();
    for (k, g) in d.groups.iter().enumerate().filter(|(_, g)| passes(g, &d.wiring, &real)) {
        pairs.extend(names.iter().map(|n| (gap(g.frame, n.2) / n.1, n.0, k)).filter(|p| p.0 <= BESIDE));
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| (a.1, a.2).cmp(&(b.1, b.2))));
    let (mut used, mut found) = (HashSet::<&str>::new(), HashSet::<usize>::new());
    for (_, name, k) in pairs {
        if !used.contains(name) && found.insert(k) {
            used.insert(name);
        }
    }
    found.len()
}

impl Signs {
    fn of(page: &Page, d: &Drawing, form: &HashSet<usize>) -> Signs {
        let w = &d.wiring;
        let real = |n: usize| w.nets[n].real && !form.contains(&n);
        let names: HashSet<&str> = page.texts.iter().map(|t| t.text.trim()).filter(|t| is_name(t)).collect();
        Signs {
            names: (page.texts.len() >= TEXTS).then_some(names.len()),
            devices: devices(page, d),
            named_devices: named_devices(page, d, real),
            potential: page.texts.iter().any(|t| is_potential(&t.text)),
            wires: (0..w.nets.len()).filter(|n| real(*n)).map(|n| w.nets[n].wires.len()).sum(),
            crossings: w.crossings.iter().filter(|c| c.1.iter().all(|k| real(w.net_of[*k]))).count(),
            dots: w.nodes.iter().filter(|n| n.kind == NodeKind::Dot).count(),
            tables: w.findings.iter().filter(|f| f.doubt == Doubt::Table).count(),
            references: d.interruptions.iter().filter(|i| !i.target.trim_matches([' ', '/']).is_empty()).count(),
        }
    }

    fn circuit(&self, named: bool) -> bool {
        (self.crossings >= CROSSINGS && named || self.references >= REFERENCES || self.dots >= DOTS) && self.tables < TABLES && self.wires > 0
    }

    /// Whatever the other pages show.
    fn circuit_alone(&self) -> bool {
        self.named_devices >= NAMED_DEVICES && self.potential && self.tables < TABLES && self.wires > 0
    }
}

/// Pages of a section name devices, as far as they have texts, or show them.
fn named(all: &[Signs]) -> bool {
    if all.iter().filter(|s| s.wires > 0 && s.devices >= DEVICES).count() >= SECTION {
        return true;
    }
    let names: Vec<usize> = all.iter().filter(|s| s.wires > 0).filter_map(|s| s.names).collect();
    names.iter().sum::<usize>() >= NAMES * names.len()
}

/// Decides for each page and takes the wires away from those without a circuit, and those of the form.
pub fn decide(doc: &Document, drawings: &mut [Option<Drawing>]) -> Vec<Kind> {
    let form = form_nets(drawings);
    let signs: Vec<Option<Signs>> = doc.pages.iter().zip(drawings.iter().zip(&form)).map(|(p, (d, f))| d.as_ref().map(|d| Signs::of(p, d, f))).collect();
    let mut sections = sections(doc);
    let members = |sections: &HashMap<usize, usize>| {
        let mut out: BTreeMap<Option<usize>, Vec<Signs>> = BTreeMap::new();
        for (p, s) in signs.iter().enumerate() {
            if let Some(s) = s {
                out.entry(sections.get(&p).copied()).or_default().push(*s);
            }
        }
        out
    };
    let own = members(&sections);
    let alone: HashSet<usize> = (0..signs.len()).filter(|p| own.get(&sections.get(p).copied()).is_some_and(|all| all.len() == 1)).collect();
    for k in sections.values_mut() {
        if own.get(&Some(*k)).is_none_or(|all| all.iter().filter(|s| s.wires > 0).count() < SECTION) {
            *k = SMALL;
        }
    }
    let members = members(&sections);
    // Programs of controllers are drawn like circuits: of pages that only share being few, those with a potential count.
    let counts = |section: Option<usize>, s: &Signs| section != Some(SMALL) || s.potential;
    let circuits: BTreeSet<Option<usize>> = members.iter().filter(|(section, all)| {
        let wired = all.iter().filter(|s| s.wires > 0).count();
        let named = named(all);
        let sure = all.iter().filter(|s| s.circuit(named) && counts(**section, s)).count();
        // Without sections one page with wires is enough when it is the only one.
        let least = if section.is_none() { SECTION.min(wired) } else { SECTION };
        sure >= least && sure as f64 >= SECTION_SHARE * wired as f64
    }).map(|s| *s.0).collect();
    signs.iter().enumerate().zip(drawings).map(|((p, s), d)| {
        let (Some(s), Some(d)) = (s, d) else { return Kind::Other };
        let section = sections.get(&p).copied();
        let own = s.crossings > 0 || s.dots > 0;
        let circuit = circuits.contains(&section) && counts(section, s);
        let kind = if circuit && s.references > 0 {
            // Lists have no arrows at the ends of their lines.
            Kind::Circuit
        } else if s.wires == 0 {
            Kind::Other
        } else if s.tables >= TABLES {
            if own { Kind::Unclear } else { Kind::Other }
        } else if circuit || s.circuit_alone() {
            Kind::Circuit
        } else if s.circuit(true) || own && alone.contains(&p) {
            Kind::Unclear
        } else {
            Kind::Other
        };
        if kind == Kind::Other {
            d.dropped = s.wires;
        }
        let w = &mut d.wiring;
        for n in 0..w.nets.len() {
            if w.nets[n].real && (kind != Kind::Circuit || form[p].contains(&n)) {
                w.nets[n].real = false;
                for k in w.nets[n].wires.clone() {
                    w.wires[k].graphic = true;
                }
            }
        }
        kind
    }).collect()
}

#[cfg(test)]
mod tests;
