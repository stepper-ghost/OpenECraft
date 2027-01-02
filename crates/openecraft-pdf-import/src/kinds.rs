//! Tells the pages with circuits from lists, terminal diagrams and layouts: only circuits have wires.
//!
//! One page alone often does not say it, three straight wires look like a table. So the whole document decides: wires
//! cross or meet in dots on the sheets of a circuit or go on at another place and hardly ever on others, and a section
//! of the bookmarks holds sheets of one kind. Lines at the same place on half of the pages belong to the form, unless they
//! are the conductors of sheets drawn alike (`form`). A page
//! shows it alone when many devices with a name each stand in line with conductors and it names a potential, or when
//! some of them show what they are: names of two connections that belong together, the blade of a contact, a terminal.
//! Where the bookmarks list every device with the places of its connections, they tell the sheets of the circuit.

pub(crate) mod device_tree;
pub(crate) mod form;
mod reports;
mod strips;

use crate::page::{dist, Document, Page, Point, Rect, Rgb, Segment, Text};
use crate::symbols::{without_crosses, Drawing, Group};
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
/// So many of them do on a page that names a potential, beside one that is a circuit by itself.
const SOME_NAMED: usize = 3;
/// Devices in line with their conductors that show by themselves what they are, and how many of all shapes with a
/// conductor are in line at least: that alone makes a circuit. Lists, layouts, floor plans and machines have next to none.
const ELECTRICAL: usize = 4;
const IN_LINE_SHARE: f64 = 0.2;
/// Motors whose three phases come from a terminal each, and how far apart the names of these are, in heights of letters.
const MOTORS: usize = 2;
const PHASES: f64 = 8.0;
/// So many named devices do together with so many different potentials that stand at conductors.
const FEW_NAMED: usize = 5;
const POTENTIALS_AT: usize = 2;
/// How far from its device a name stands at most, in heights of its letters; that of a connection and of a conductor.
const BESIDE: f64 = 2.0;
const AT_PIN: f64 = 1.5;
const AT_WIRE: f64 = 1.2;
/// How far the number of a connection stands from it at most, in sizes of its letters, and how far two of them are apart.
const AT_NUMBER: f64 = 1.5;
const APART: f64 = 5.0;
/// So many conductors between numbered connections show a circuit beside another one.
const NUMBERED: usize = 4;
/// But not on a sheet with a table and so many places of connections, nor lines this near to the type of a cable.
const CONNECTIONS: usize = 6;
const OF_CABLE: f64 = 5.0;
/// On a sheet with a potential so many conductors that go on at another place are those of a circuit, where others are.
const GOES_ON: usize = 4;
/// The blade of a contact: how much shorter than the gap between the connections it is at most, how far from their line
/// it begins and beyond them it ends, and how many slanted lines a contact has.
const BLADE: f64 = 0.35;
const BLADE_AT: f64 = 0.4;
const BLADE_BEYOND: f64 = 0.6;
const BLADE_LEAST: f64 = 0.8;
const SLANT: f64 = 0.05;
const SLANTS: usize = 4;
const GAP: f64 = 1.0;
/// A device is not flat: least distance of its connections as a share of its width across the conductor.
const FLAT: f64 = 0.25;
/// Pages of a section with crossings: their least number and share.
const SECTION: usize = 2;
const SECTION_SHARE: f64 = 0.15;
/// A line of the form: on how many pages it stands at one place.
const FORM_SHARE: f64 = 0.5;
const FORM_LEAST: usize = 5;
/// On this share of them it leads to what a circuit has: then it is a conductor.
const LEADS_SHARE: f64 = 0.5;
const SAME_SHEET: f64 = 5.0;
const DEPTH: usize = 8;
/// The conductors of a page that are too few to make it a circuit when they join nothing, and connections at one place.
const HARDLY_ANY: usize = 2;
const SAME_PLACE: f64 = 0.5;
/// The connections of a terminal within a conductor are in one line.
const IN_LINE: f64 = 0.1;
/// A contact whose two sides are not in line by one shape: its blade and how far the tip is off its axis, the leg behind the
/// root of the blade, how far the fixed side is from the root, and how close to the tip a hook ends or another line may.
const CONTACT: f64 = 40.0;
const BLADE_LONG: std::ops::RangeInclusive<f64> = 2.0..=15.0;
const TIP_ASIDE: std::ops::RangeInclusive<f64> = 0.8..=4.5;
const LEG: f64 = 5.0;
const OPEN: std::ops::RangeInclusive<f64> = 2.0..=12.0;
const HOOK: f64 = 1.0;
const FREE: f64 = 0.3;
const ON_AXIS: f64 = 0.15;
/// Conductors from one symbol to another that show by themselves that they are some: with a name of their own in their own
/// colour, or from a square with a cross in it, a terminal, to another one with a name at both. How many of them make a
/// circuit, and their least share of all conductors between symbols.
const SHOWN: usize = 4;
const SHOWN_SHARE: f64 = 0.5;
/// How far a colour is from grey, the sides of such a square, and how far its name is from it, in sizes of its letters.
const COLOURED: u8 = 40;
const CROSSED: std::ops::RangeInclusive<f64> = 1.0..=5.0;
const AT_CROSSED: f64 = 1.0;
/// A door on a floor plan: the quarter circle it swings along, its width, how exactly its leaf ends there, and how many a page
/// has.
const SWING: std::ops::RangeInclusive<f64> = 80.0..=100.0;
const LEAF: std::ops::RangeInclusive<f64> = 6.0..=60.0;
const AT_LEAF: f64 = 0.05;
const DOORS: usize = 2;
/// Contacts joined with other symbols that make a sheet beside circuits one.
const JOINED_CONTACTS: usize = 2;
/// How many lines that join symbols make it worth asking whether a page is a circuit.
const JOINING: usize = 3;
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

/// The nets of each page that are lines of the form only, of those that `counts`. `leads`: what the nets of each page lead to.
fn form_nets(drawings: &[Option<Drawing>], leads: &[form::Nets], counts: impl Fn(&Drawing, usize) -> bool) -> Vec<HashSet<usize>> {
    let (pages, counts) = (drawings.iter().flatten().count(), &counts);
    let nets: Vec<Vec<(usize, Vec<Place>)>> = drawings.iter().map(|d| d.iter().flat_map(|d| (0..d.wiring.nets.len()).filter(move |n| counts(d, *n)).map(|n| (n, places(&d.wiring, n)))).collect()).collect();
    if pages < FORM_LEAST {
        return vec![HashSet::new(); drawings.len()];
    }
    // On how many pages something is there, and on how many it is a conductor.
    let mut count: HashMap<Place, (usize, usize)> = HashMap::new();
    for (page, leads) in nets.iter().zip(leads) {
        let conductors: HashSet<Place> = page.iter().filter(|n| leads.conductors.contains(&n.0)).flat_map(|n| &n.1).copied().collect();
        for p in page.iter().flat_map(|n| &n.1).collect::<HashSet<_>>() {
            let c = count.entry(*p).or_default();
            *c = (c.0 + 1, c.1 + usize::from(conductors.contains(p)));
        }
    }
    let least = (FORM_SHARE * pages as f64).max(FORM_LEAST as f64);
    let conducts = |p: &Place| count[p].1 as f64 >= LEADS_SHARE * count[p].0 as f64;
    nets.into_iter().zip(leads).map(|(page, leads)| {
        let form = |(n, places): &(usize, Vec<Place>)| places.iter().all(|p| count[p].0 as f64 >= least) && !leads.conductors.contains(n) && !places.iter().any(conducts);
        page.into_iter().filter(form).map(|n| n.0).collect()
    }).collect()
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
    /// Coils by the names of their connections, each of these at a conductor of its own.
    coils: usize,
    /// Devices in line with their conductors, each with a name of its own beside it.
    named_devices: usize,
    /// Devices in line with their conductors that show by themselves what they are, if enough of all are in line, or conductors
    /// that do.
    electrical: usize,
    /// So many that show it, however few of all are in line.
    shown: usize,
    /// Motors by the names of their phases, fed from terminals.
    motors: usize,
    /// Different potentials whose names stand at conductors.
    potentials: usize,
    /// It names a voltage or another potential.
    potential: bool,
    /// Lines of its own look like conductors but are those of a form.
    ruled: bool,
    /// None of its conductors joins anything.
    idle: bool,
    /// Contacts by their blade whose conductors lead on to other symbols, if most conductors join some.
    joined_contacts: usize,
}

/// `-K1`, `Q101`, `24VDC`.
fn is_name(s: &str) -> bool {
    let s = s.trim().trim_start_matches(['-', '=', '+']);
    let letters = s.bytes().take_while(u8::is_ascii_uppercase).count();
    let device = (1..=3).contains(&letters) && s.len() <= 8 && s.as_bytes().get(letters).is_some_and(u8::is_ascii_digit);
    let unit = s.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ',');
    device || unit.len() < s.len() && matches!(unit.trim_start(), "V" | "VAC" | "VDC" | "V AC" | "V DC")
}

/// Its connections are all on one net, as those of a circle a line is drawn over: that may be anything.
fn on_one_net(g: &Group, w: &Wiring) -> bool {
    let mut nets = g.pins.iter().map(|p| p.wire.map(|k| w.net_of[k]));
    let first = nets.next().flatten();
    g.pins.len() >= 2 && first.is_some() && nets.all(|n| n == first)
}

fn devices(page: &Page, d: &Drawing) -> usize {
    let count = |name: &str| page.texts.iter().filter(|t| t.text.trim() == name).count();
    let within = |g: &&Group| matches!(&g.pins[..], [a, b] if a.wire.is_some() && b.wire.is_some() && (0..2).any(|k| (a.at[k] - b.at[k]).abs() < IN_LINE));
    count("A1").min(count("A2")) + d.groups.iter().filter(within).filter(|g| is_circle(page, g) && !on_one_net(g, &d.wiring)).count()
}

/// Symbols with a conductor at `A1` and another one at `A2`.
fn coils(page: &Page, d: &Drawing, real: impl Fn(usize) -> bool) -> usize {
    let named = |name: &str| -> Vec<(f64, Rect)> { page.texts.iter().filter(|t| t.size > 0.0 && t.text.trim() == name).map(|t| (t.size, t.bounds())).collect() };
    let [first, second] = ["A1", "A2"].map(named);
    if first.is_empty() || second.is_empty() {
        return 0;
    }
    let at = |names: &[(f64, Rect)], p: Point| names.iter().any(|t| gap([p[0], p[1], p[0], p[1]], t.1) <= AT_PIN * t.0);
    d.groups.iter().filter(|g| {
        let ends: Vec<(Point, usize)> = g.pins.iter().filter_map(|p| Some((p.at, d.wiring.net_of[p.wire?]))).filter(|e| real(e.1)).collect();
        ends.iter().filter(|a| at(&first, a.0)).any(|a| ends.iter().any(|b| b.1 != a.1 && at(&second, b.0)))
    }).count()
}

/// `-K1`, `Q101`: letters and a number, nothing else.
pub(crate) fn is_device(s: &str) -> bool {
    let s = s.trim().trim_start_matches(['-', '=', '+']);
    let letters = s.bytes().take_while(u8::is_ascii_uppercase).count();
    (1..=3).contains(&letters) && (letters + 1..=8).contains(&s.len()) && s.bytes().skip(letters).all(|c| c.is_ascii_digit())
}

/// `24VDC`, `+5 V`, `132 kV`, `0V`, `L1`, `PE`.
pub(crate) fn is_potential(s: &str) -> bool {
    let s = s.trim();
    let volts = s.trim_start_matches(['-', '+']);
    let unit = volts.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ',');
    let number = &volts[..volts.len() - unit.len()];
    let voltage = number.ends_with(|c: char| c.is_ascii_digit()) && matches!(unit.trim_start(), "V" | "VAC" | "VDC" | "V AC" | "V DC" | "kV" | "KV");
    voltage || POTENTIALS.contains(&s)
}

/// A potential as it stands at the conductors of a supply.
pub(crate) fn is_supply(s: &str) -> bool {
    is_potential(s) || matches!(s.trim(), "L" | "N" | "L-")
}

fn gap(a: Rect, b: Rect) -> f64 {
    let along = |k: usize| (a[k] - b[k + 2]).max(b[k] - a[k + 2]).max(0.0);
    along(0).hypot(along(1))
}

/// Two connections of a shape in one line, conductors of different nets lead away from them on opposite sides.
struct InLine {
    ends: [Point; 2],
    /// The axis of the line: 0 level, 1 upright.
    along: usize,
}

fn in_line(g: &Group, w: &Wiring, real: impl Fn(usize) -> bool) -> Vec<InLine> {
    let ends: Vec<_> = g.pins.iter().filter_map(|p| Some((p.at, p.dir?.vector(), w.net_of[p.wire?]))).filter(|e| real(e.2)).collect();
    let mut out = Vec::new();
    for (k, a) in ends.iter().enumerate() {
        for b in &ends[..k] {
            let along = usize::from(a.1[0] == 0.0);
            let across = 1 - along;
            if a.2 != b.2 && a.1[along] == -b.1[along] && b.1[across] == 0.0 && (a.0[across] - b.0[across]).abs() < IN_LINE {
                out.push(InLine { ends: [a.0, b.0], along });
            }
        }
    }
    out
}

/// It is a device and not flat as a bar.
fn is_thick(g: &Group, l: &InLine) -> bool {
    let across = 1 - l.along;
    (l.ends[0][l.along] - l.ends[1][l.along]).abs() >= FLAT * (g.frame[across + 2] - g.frame[across])
}

/// The shapes that have one of the names beside them. A name counts for one shape only.
fn beside(names: &[(&str, f64, Rect)], shapes: &[(usize, Rect)]) -> HashSet<usize> {
    let mut pairs: Vec<(f64, &str, usize)> = Vec::new();
    for (k, r) in shapes {
        pairs.extend(names.iter().map(|n| (gap(*r, n.2) / n.1, n.0, *k)).filter(|p| p.0 <= BESIDE));
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| (a.1, a.2).cmp(&(b.1, b.2))));
    let (mut used, mut found) = (HashSet::<&str>::new(), HashSet::<usize>::new());
    for (_, name, k) in pairs {
        if !used.contains(name) && found.insert(k) {
            used.insert(name);
        }
    }
    found
}

/// The texts a function picks, without the signs before them.
fn names_of(page: &Page, pick: fn(&str) -> bool) -> Vec<(&str, f64, Rect)> {
    page.texts.iter().filter(|t| t.size > 0.0 && pick(&t.text)).map(|t| (t.text.trim().trim_start_matches(['-', '=', '+']), t.size, t.bounds())).collect()
}

/// `-X3:22`, `X3.22`: a terminal of a strip, not a device or a place.
fn is_terminal_name(s: &str) -> bool {
    let digits = |s: &str, most: usize| (1..=most).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_digit());
    let s = s.trim().trim_start_matches(['-', '=', '+']);
    let letters = s.bytes().take_while(u8::is_ascii_uppercase).count();
    (1..=3).contains(&letters) && s[letters..].split_once([':', '.']).is_some_and(|(a, b)| digits(a, 4) && digits(b, 3))
}

/// Two names of connections of one device: `A1` and `A2`, `13` and `14`, `95` and `96`. `1` and `2` may be numbers of parts.
fn belong_together(a: &str, b: &str) -> bool {
    let (a, b) = if a <= b { (a, b) } else { (b, a) };
    match (a.as_bytes(), b.as_bytes()) {
        (b"A1", b"A2") => true,
        ([p @ b'1'..=b'9', a], [q, b]) => p == q && matches!((a, b), (b'1', b'2' | b'4') | (b'3', b'4') | (b'5', b'6') | (b'7', b'8')),
        _ => false,
    }
}

/// A slanted line in the gap between two connections, as the blade of a contact. Boxes, coils and hatches have none
/// or many.
fn has_blade(page: &Page, g: &Group, l: &InLine) -> bool {
    let (along, across) = (l.along, 1 - l.along);
    let (from, to) = (l.ends[0][along].min(l.ends[1][along]), l.ends[0][along].max(l.ends[1][along]));
    if to - from < GAP {
        return false;
    }
    let lines = |k: &usize| -> Vec<(Point, Point)> {
        let s = &page.paths[*k].segments;
        let all: Option<Vec<_>> = s.iter().map(|s| if let Segment::Line(a, b) = s { Some((*a, *b)) } else { None }).collect();
        all.filter(|l| l.len() <= SLANTS).unwrap_or_default()
    };
    // The poles of a breaker have a cross each.
    let own: Vec<(Point, Point)> = g.paths.iter().flat_map(lines).collect();
    let slants: Vec<(Point, Point)> = without_crosses(&own).into_iter().filter(|(a, b)| {
        let (long, short) = ((a[0] - b[0]).abs().max((a[1] - b[1]).abs()), (a[0] - b[0]).abs().min((a[1] - b[1]).abs()));
        long > BLADE_LEAST && short > SLANT * long && a[along].min(b[along]) >= from - BLADE_BEYOND && a[along].max(b[along]) <= to + BLADE_BEYOND
    }).collect();
    let at = l.ends[0][across];
    let blades = slants.iter().filter(|(a, b)| (a[across] - at).abs().min((b[across] - at).abs()) <= BLADE_AT && (a[along] - b[along]).abs() >= BLADE * (to - from)).count();
    (1..=2).contains(&blades) && slants.len() <= SLANTS
}

/// Contacts by their blade, though their two connections are not in line within one shape, and the shapes that are only the
/// fixed side of one. The blade leads from a leg in line with its conductor to a tip aside. Either the conductor of the
/// other side ends at a shape of its own on the axis ahead and nothing else is at the tip, or it comes over a hook from the
/// side to the tip, as at a contact that is closed at rest. Valves, arrows and hatches have several slanted lines at one
/// point.
fn by_blade(page: &Page, d: &Drawing, real: impl Fn(usize) -> bool) -> (HashSet<usize>, HashSet<usize>) {
    let distance = |a: Point, b: Point| (a[0] - b[0]).hypot(a[1] - b[1]);
    let pins: Vec<(usize, Point, Point, usize)> = d.groups.iter().enumerate().flat_map(|(g, group)| group.pins.iter().filter_map(move |p| Some((g, p.at, p.dir?.vector(), d.wiring.net_of[p.wire?])))).filter(|p| real(p.3)).collect();
    let (mut found, mut fixed) = (HashSet::new(), HashSet::new());
    for (g, group) in d.groups.iter().enumerate().filter(|(_, g)| (0..2).all(|k| g.frame[k + 2] - g.frame[k] <= CONTACT)) {
        let own: Vec<_> = pins.iter().filter(|p| p.0 == g).collect();
        if own.is_empty() {
            continue;
        }
        let lines: Vec<(Point, Point)> = group.paths.iter().map(|i| &page.paths[*i]).filter(|p| p.fill.is_none()).flat_map(|p| &p.segments).filter_map(|s| if let Segment::Line(a, b) = s { Some((*a, *b)) } else { None }).collect();
        let slants: Vec<usize> = (0..lines.len()).filter(|n| {
            let (a, b) = lines[*n];
            (0..2).all(|k| (a[k] - b[k]).abs() > SLANT) && BLADE_LONG.contains(&distance(a, b))
        }).collect();
        if !(1..=SLANTS).contains(&slants.len()) {
            continue;
        }
        let meets = |n: usize, p: Point| distance(lines[n].0, p).min(distance(lines[n].1, p)) <= FREE;
        for &n in &slants {
            for (root, tip) in [lines[n], (lines[n].1, lines[n].0)] {
                let k = usize::from((tip[1] - root[1]).abs() > (tip[0] - root[0]).abs());
                let (m, way, aside) = (1 - k, (tip[k] - root[k]).signum(), tip[1 - k] - root[1 - k]);
                if !TIP_ASIDE.contains(&aside.abs()) || slants.iter().any(|o| *o != n && meets(*o, root)) {
                    continue;
                }
                let on_axis = |p: Point| (p[m] - root[m]).abs() <= ON_AXIS;
                let free = (0..lines.len()).all(|o| o == n || !meets(o, tip));
                for leg in own.iter().filter(|p| on_axis(p.1) && p.2[k] * way < 0.0 && (-ON_AXIS..=LEG).contains(&((root[k] - p.1[k]) * way))) {
                    for p in pins.iter().filter(|p| p.3 != leg.3) {
                        let ahead = p.0 != g && free && on_axis(p.1) && p.2[k] * way > 0.0 && OPEN.contains(&((p.1[k] - root[k]) * way));
                        let hook = p.0 == g && p.2[k] == 0.0 && p.2[m] * aside < 0.0 && distance(p.1, tip) <= HOOK;
                        if ahead || hook {
                            found.insert(g);
                        }
                        if ahead {
                            fixed.insert(p.0);
                        }
                    }
                }
            }
        }
    }
    (found, fixed)
}

/// Devices in line with their conductors that have a name beside them.
fn named_devices(page: &Page, d: &Drawing, real: impl Fn(usize) -> bool) -> usize {
    let names = names_of(page, is_device);
    // Only saves time: fewer names are fewer devices than any use asks for.
    if names.len() < SOME_NAMED {
        return 0;
    }
    let shapes: Vec<(usize, Rect)> = d.groups.iter().enumerate().filter(|(_, g)| in_line(g, &d.wiring, &real).iter().any(|l| is_thick(g, l))).map(|(k, g)| (k, g.frame)).collect();
    let count = beside(&names, &shapes).len();
    if count < NAMED_DEVICES && cables(page, d, real) { NAMED_DEVICES } else { count }
}

/// A cable drawing can consist entirely of separate leads, without a junction or crossing.
/// Count independent nets between two single connections, each with a different connector name. A legend of plugs has lines
/// between two signs as well, but no potential at them.
fn cables(page: &Page, d: &Drawing, real: impl Fn(usize) -> bool) -> bool {
    let names = names_of(page, |s| is_device(s) && crate::tags::is_connector(s.trim()));
    if names.len() < NAMED_DEVICES || potentials_at(page, &d.wiring, &real) == 0 {
        return false;
    }
    let w = &d.wiring;
    let mut ends: BTreeMap<usize, Vec<&Group>> = BTreeMap::new();
    for g in &d.groups {
        for k in g.pins.iter().filter_map(|p| p.wire) {
            let n = w.net_of[k];
            if real(n) {
                ends.entry(n).or_default().push(g);
            }
        }
    }
    let mut shapes = Vec::new();
    for (n, pair) in ends {
        if pair.len() == 2 && pair.iter().all(|g| g.pins.len() == 1) {
            shapes.extend(pair.iter().map(|g| (n, g.frame)));
        }
    }
    beside(&names, &shapes).len() >= NAMED_DEVICES
}

/// Devices in line with their conductors that show by themselves what they are, and whether enough of all shapes with a
/// conductor are in line: on a drawing of something else only some lines happen to be.
fn electrical(page: &Page, d: &Drawing, real: impl Fn(usize) -> bool) -> (usize, bool) {
    let w = &d.wiring;
    let lines: Vec<(usize, Vec<InLine>)> = d.groups.iter().enumerate().map(|(k, g)| (k, in_line(g, w, &real))).filter(|l| !l.1.is_empty()).collect();
    let wired = d.groups.iter().filter(|g| g.pins.iter().any(|p| p.wire.is_some_and(|k| real(w.net_of[k])))).filter(|g| !(is_circle(page, g) && on_one_net(g, w))).count();
    let (contacts, fixed) = by_blade(page, d, &real);
    let in_line: HashSet<usize> = lines.iter().map(|l| l.0).chain(contacts.iter().copied()).collect();
    // The fixed side of a contact is no shape of its own.
    let shapes = wired - fixed.difference(&in_line).count();
    // The first condition only saves time: what is counted below is in line.
    if in_line.len() < ELECTRICAL {
        return (0, false);
    }
    let enough = in_line.len() as f64 >= IN_LINE_SHARE * shapes as f64;
    let connections: Vec<(&str, f64, Rect)> = page.texts.iter().filter(|t| t.size > 0.0).map(|t| (t.text.trim().trim_start_matches(':'), t.size, t.bounds())).filter(|t| matches!(t.0.as_bytes(), [b'A', b'1' | b'2'] | [b'1'..=b'9', b'1'..=b'8'])).collect();
    let at = |p: Point| connections.iter().filter(|t| gap([p[0], p[1], p[0], p[1]], t.2) <= AT_PIN * t.1).map(|t| t.0).collect::<HashSet<_>>();
    // Of a coil or of a contact.
    let named = |l: &InLine| -> Option<bool> {
        let [a, b] = l.ends.map(at);
        a.difference(&b).filter(|x| b.difference(&a).any(|y| belong_together(x, y))).map(|x| x.starts_with('A')).max()
    };
    let shapes: Vec<(usize, Rect)> = lines.iter().filter(|(k, l)| l.iter().any(|l| is_thick(&d.groups[*k], l))).map(|(k, _)| (*k, d.groups[*k].frame)).collect();
    let mut found = beside(&names_of(page, is_terminal_name), &shapes);
    let own = beside(&names_of(page, is_device), &shapes);
    let mut numbered = HashSet::new();
    for (k, l) in &lines {
        let g = &d.groups[*k];
        let coils: Vec<bool> = l.iter().filter_map(&named).collect();
        if is_circle(page, g) || l.iter().any(|l| has_blade(page, g, l)) || coils.contains(&true) || !coils.is_empty() && own.contains(k) {
            found.insert(*k);
        } else if !coils.is_empty() {
            numbered.insert(*k);
        }
    }
    found.extend(contacts);
    // Numbers at both sides of shapes without a name may be those of parts as well, when nothing else is electrical.
    (if found.is_empty() { 0 } else { found.union(&numbered).count() }, enough)
}

/// Shapes with the name of a device beside them, to which three conductors lead that are named U, V and W there and each
/// come from a terminal. The conductor may be drawn in pieces, the last one shorter than its name is high. In the diagram of
/// a cable they come from one line.
fn motors(page: &Page, d: &Drawing, real: impl Fn(usize) -> bool) -> usize {
    let w = &d.wiring;
    let phases = |name: &str| -> Vec<(Point, usize, f64)> {
        let texts = page.texts.iter().filter(|t| t.size > 0.0 && t.text.trim().strip_suffix('1').unwrap_or(t.text.trim()) == name);
        let ends = || w.wires.iter().zip(&w.net_of).filter(|l| real(*l.1)).flat_map(|(l, n)| [(l.a, *n), (l.b, *n)]);
        texts.filter_map(|t| {
            let far = |p: Point| gap([p[0], p[1], p[0], p[1]], t.bounds()) / t.size;
            ends().map(|(p, n)| (far(p), p, n)).filter(|e| e.0 <= AT_PIN).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, p, n)| (p, n, t.size))
        }).collect()
    };
    let [u, v, r] = ["U", "V", "W"].map(phases);
    if v.len() < MOTORS {
        return 0;
    }
    let terminals: HashSet<usize> = d.groups.iter().filter(|g| is_circle(page, g)).flat_map(|g| &g.pins).filter_map(|p| Some(w.net_of[p.wire?])).collect();
    let distance = |a: Point, b: Point| (a[0] - b[0]).hypot(a[1] - b[1]);
    let mut shapes: Vec<(usize, Rect)> = Vec::new();
    let mut fed = Vec::new();
    for (at, net, size) in v {
        let next = |all: &[(Point, usize, f64)]| all.iter().filter(|e| e.1 != net && distance(e.0, at) <= PHASES * size).min_by(|a, b| distance(a.0, at).total_cmp(&distance(b.0, at))).copied();
        let (Some(a), Some(b)) = (next(&u), next(&r)) else { continue };
        if a.1 == b.1 || ![a.1, b.1, net].iter().all(|n| terminals.contains(n)) {
            continue;
        }
        let touched: Vec<usize> = d.groups.iter().enumerate().filter(|(_, g)| g.pins.iter().any(|p| p.wire.is_some_and(|k| [(a.0, a.1), (b.0, b.1), (at, net)].iter().any(|e| w.net_of[k] == e.1 && distance(p.at, e.0) <= AT_PIN * size)))).map(|g| g.0).collect();
        shapes.extend(touched.iter().map(|k| (*k, d.groups[*k].frame)));
        fed.push(touched);
    }
    let named = beside(&names_of(page, is_device), &shapes);
    fed.iter().filter(|touched| touched.iter().any(|k| named.contains(k))).count()
}

/// A square with both of its diagonals and nothing else, as a terminal.
fn is_crossed(page: &Page, g: &Group) -> bool {
    let (w, h) = (g.frame[2] - g.frame[0], g.frame[3] - g.frame[1]);
    if !CROSSED.contains(&w) || (w - h).abs() > IN_LINE * w {
        return false;
    }
    let mut slants = [0; 2];
    for s in g.paths.iter().flat_map(|i| &page.paths[*i].segments) {
        match s {
            Segment::Rect(..) => {}
            Segment::Line(a, b) if (a[0] - b[0]).abs() > SLANT && (a[1] - b[1]).abs() > SLANT => {
                if dist(*a, *b) < 0.8 * w.hypot(h) {
                    return false;
                }
                slants[usize::from((a[0] - b[0]) * (a[1] - b[1]) > 0.0)] += 1;
            }
            Segment::Line(..) => {}
            _ => return false,
        }
    }
    slants == [1, 1]
}

/// How many conductors between symbols show by themselves that they are some, when enough of all do.
fn shown_conductors(page: &Page, d: &Drawing, real: impl Fn(usize) -> bool) -> usize {
    let w = &d.wiring;
    let mut at: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    for (g, group) in d.groups.iter().enumerate() {
        for net in group.pins.iter().filter_map(|p| p.wire).map(|k| w.net_of[k]).filter(|n| real(*n)) {
            at.entry(net).or_default().insert(g);
        }
    }
    at.retain(|_, groups| groups.len() >= 2);
    if at.len() < SHOWN {
        return 0;
    }
    let coloured = |c: Rgb| c.iter().max().zip(c.iter().min()).is_some_and(|(a, b)| a - b >= COLOURED);
    let lettered = |t: &&Text| t.size > 0.0 && t.text.contains(|c: char| c.is_ascii_alphabetic());
    // Each name is that of the conductor nearest to it, and each conductor has one of its own.
    let mut named: BTreeMap<usize, BTreeSet<&str>> = BTreeMap::new();
    for t in page.texts.iter().filter(lettered).filter(|t| coloured(t.color)) {
        let r = t.bounds();
        let along = |a: Point, b: Point| ((t.angle.rem_euclid(180.0) - 90.0).abs() > 45.0) == ((a[0] - b[0]).abs() > (a[1] - b[1]).abs()) && dist(a, b) >= t.width;
        let near = w.wires.iter().zip(&w.net_of).filter(|(l, n)| at.contains_key(n) && l.color == t.color && along(l.a, l.b));
        let away = |a: Point, b: Point| gap(r, [a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1])]);
        if let Some((_, n)) = near.map(|(l, n)| (away(l.a, l.b), *n)).filter(|n| n.0 <= AT_WIRE * t.size).min_by(|a, b| a.0.total_cmp(&b.0)) {
            named.entry(n).or_default().insert(t.text.trim());
        }
    }
    let names: BTreeSet<&str> = named.values().flatten().copied().collect();
    let crossed: HashSet<usize> = at.values().flatten().copied().collect::<BTreeSet<_>>().into_iter().filter(|g| {
        is_crossed(page, &d.groups[*g]) && page.texts.iter().filter(lettered).any(|t| gap(t.bounds(), d.groups[*g].frame) <= AT_CROSSED * t.size)
    }).collect();
    let between = at.values().filter(|groups| groups.iter().filter(|g| crossed.contains(g)).count() >= 2).count();
    let shown = names.len().min(named.len()).max(between);
    if shown as f64 >= SHOWN_SHARE * at.len() as f64 { shown } else { 0 }
}

/// How many different potentials are named at conductors.
fn potentials_at(page: &Page, w: &Wiring, real: impl Fn(usize) -> bool) -> usize {
    let wires: Vec<Rect> = w.wires.iter().zip(&w.net_of).filter(|l| real(*l.1)).map(|(l, _)| [l.a[0].min(l.b[0]), l.a[1].min(l.b[1]), l.a[0].max(l.b[0]), l.a[1].max(l.b[1])]).collect();
    page.texts.iter().filter(|t| is_potential(&t.text) && wires.iter().any(|r| gap(t.bounds(), *r) <= AT_WIRE * t.size)).map(|t| t.text.trim()).collect::<HashSet<_>>().len()
}

/// Whether no conductor leads from one symbol to another or on to another place, and there are hardly any or each one only
/// goes from a symbol back to it: lines of a picture, a text or a list. On the sheet of a terminal strip or of a card many
/// conductors begin at one symbol and end open.
fn joins_nothing(d: &Drawing, real: impl Fn(usize) -> bool) -> bool {
    let w = &d.wiring;
    let mut nets: BTreeMap<usize, Vec<(usize, Point)>> = (0..w.nets.len()).filter(|n| real(*n)).map(|n| (n, Vec::new())).collect();
    for (g, p) in d.groups.iter().enumerate().flat_map(|(g, group)| group.pins.iter().map(move |p| (g, p))) {
        if let Some(at) = p.wire.and_then(|k| nets.get_mut(&w.net_of[k])) {
            at.push((g, p.at));
        }
    }
    // Two connections at different places, of one symbol or of two.
    let joins = |at: &[(usize, Point)], one: bool| at.iter().enumerate().any(|(k, a)| at[..k].iter().any(|b| (a.0 == b.0) == one && dist(a.1, b.1) > SAME_PLACE));
    let few = || nets.len() <= HARDLY_ANY || nets.values().all(|at| joins(at, true));
    // Sides of plates on a door and lines of a list: no end at a symbol, no corner and no crossing.
    let straight = |n: &usize| (0..2).any(|k| w.nets[*n].wires.iter().all(|l| (w.wires[*l].a[k] - w.wires[*l].b[k]).abs() < IN_LINE));
    let drawn = || w.crossings.is_empty() && w.nodes.iter().all(|n| n.kind != NodeKind::Dot) && nets.iter().all(|(n, at)| at.is_empty() && straight(n));
    d.interruptions.is_empty() && !nets.values().any(|at| joins(at, false)) && (few() || drawn())
}

/// Contacts by their blade, from which conductors lead on to other symbols, if most conductors of the page lead from one
/// symbol to another or to another place. A list of symbols has contacts as well, but joins none.
fn joined_contacts(page: &Page, d: &Drawing, real: impl Fn(usize) -> bool) -> usize {
    let w = &d.wiring;
    let mut at: BTreeMap<usize, BTreeSet<usize>> = (0..w.nets.len()).filter(|n| real(*n)).map(|n| (n, BTreeSet::new())).collect();
    for (g, net) in d.groups.iter().enumerate().flat_map(|(g, group)| group.pins.iter().filter_map(move |p| Some((g, w.net_of[p.wire?])))) {
        if let Some(groups) = at.get_mut(&net) {
            groups.insert(g);
        }
    }
    let on: HashSet<usize> = d.interruptions.iter().map(|i| i.net).collect();
    let joins: HashSet<usize> = at.iter().filter(|(n, groups)| groups.len() >= 2 || on.contains(n)).map(|n| *n.0).collect();
    if 2 * joins.len() <= at.len() {
        return 0;
    }
    let (blades, _) = by_blade(page, d, &real);
    d.groups.iter().enumerate().filter(|(k, g)| {
        let all = || g.pins.iter().filter_map(|p| p.wire).map(|k| w.net_of[k]).filter(|n| at.contains_key(n)).all(|n| joins.contains(&n));
        (blades.contains(k) || in_line(g, w, &real).iter().any(|l| has_blade(page, g, l))) && all()
    }).count()
}

/// The sheet shows the terminals of a strip or the cores of cables in a table, each with the connection it leads to: `K3:24`.
/// Its lines are those of the circuits once more, or stand for a whole cable.
fn tells_connections(page: &Page) -> bool {
    let place = |s: &str| s.split_once(':').is_some_and(|(device, pin)| {
        let own = device.rsplit(['-', '=', '+']).next().unwrap_or(device);
        own.starts_with(|c: char| c.is_ascii_uppercase()) && own.ends_with(|c: char| c.is_ascii_digit()) && own.chars().all(|c| c.is_ascii_alphanumeric() || c == '.') && !pin.is_empty() && pin.chars().count() <= 4
    });
    page.texts.iter().filter(|t| place(t.text.trim())).count() >= CONNECTIONS
}

/// How many conductors lead from one connection with a number to another one: `13`, `2A` or `X1` beside the end, each such
/// text at one end alone. None beside the type of a cable with several cores.
fn numbered(page: &Page, d: &Drawing, form: &HashSet<usize>) -> usize {
    let w = &d.wiring;
    let pins: Vec<(Point, usize)> = d.groups.iter().flat_map(|g| &g.pins).filter_map(|p| Some((p.at, w.net_of[p.wire?]))).filter(|p| shows(d, p.1) && !form.contains(&p.1)).collect();
    let number = |s: &str| {
        let s = s.strip_prefix(|c: char| c.is_ascii_uppercase()).unwrap_or(s);
        let s = s.strip_suffix(|c: char| c.is_ascii_uppercase()).unwrap_or(s);
        (1..=2).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit())
    };
    let mut at: BTreeMap<usize, Vec<Point>> = BTreeMap::new();
    for t in page.texts.iter().filter(|t| t.size > 0.0 && number(t.text.trim())) {
        let r = t.bounds();
        let away = |p: Point| gap([p[0], p[1], p[0], p[1]], r);
        if let Some((p, net)) = pins.iter().filter(|p| away(p.0) <= AT_NUMBER * t.size).min_by(|a, b| away(a.0).total_cmp(&away(b.0))) {
            at.entry(*net).or_default().push(*p);
        }
    }
    let types: Vec<Rect> = page.texts.iter().filter(|t| crate::wires::cores_of_type(&t.text).is_some_and(|n| n > 1)).map(|t| t.bounds()).collect();
    let cable = |n: usize| w.nets[n].wires.iter().map(|k| &w.wires[*k]).any(|l| {
        let line = [l.a[0].min(l.b[0]), l.a[1].min(l.b[1]), l.a[0].max(l.b[0]), l.a[1].max(l.b[1])];
        types.iter().any(|r| gap(line, *r) <= OF_CABLE)
    });
    at.iter().filter(|(n, at)| at.iter().any(|p| dist(*p, at[0]) > APART) && !cable(**n)).count()
}

/// Where each line begins that joins two symbols or more.
fn joining(d: &Drawing, real: impl Fn(usize) -> bool) -> Vec<Point> {
    let w = &d.wiring;
    let mut at: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    for (g, group) in d.groups.iter().enumerate() {
        for net in group.pins.iter().filter_map(|p| p.wire).map(|k| w.net_of[k]).filter(|n| real(*n)) {
            at.entry(net).or_default().insert(g);
        }
    }
    at.into_iter().filter(|(_, groups)| groups.len() >= 2).filter_map(|(net, _)| Some(w.wires[*w.nets[net].wires.first()?].a)).collect()
}

/// The doors of a floor plan: a quarter circle and the leaf, a line from its middle to one of its ends. The corner of a round
/// box goes on in its sides, and a divided circle has several quarters around one point.
fn doors(page: &Page) -> usize {
    let drawn = || page.paths.iter().filter(|p| p.stroke.is_some());
    let mut swings: Vec<(Point, [Point; 2], f64)> = Vec::new();
    for s in drawn().filter(|p| p.segments.len() <= 2).flat_map(|p| &p.segments) {
        if let Segment::Arc { c, a, b, r, start, end } = s {
            if SWING.contains(&(end - start).abs()) && LEAF.contains(r) {
                swings.push((*c, [*a, *b], *r));
            }
        }
    }
    if swings.len() < DOORS {
        return 0;
    }
    let mut leaf = vec![false; swings.len()];
    for s in drawn().flat_map(|p| &p.segments) {
        let Segment::Line(a, b) = s else { continue };
        for (found, (c, ends, r)) in leaf.iter_mut().zip(&swings).filter(|l| !*l.0) {
            let near = |p: &Point, q: &Point| dist(*p, *q) <= AT_LEAF * r;
            *found = [(a, b), (b, a)].into_iter().any(|(a, b)| near(a, c) && ends.iter().any(|e| near(b, e)));
        }
    }
    let single = |k: usize| swings.iter().enumerate().all(|(n, s)| n == k || dist(s.0, swings[k].0) > AT_LEAF * s.2);
    (0..swings.len()).filter(|k| leaf[*k] && single(*k)).count()
}

/// Whether a net says what the page is: a conductor, or a line of a drawing that is like one. The letters drawn on the
/// conductors of a circuit cross them, and a page does not change its kind as these lines are known better.
fn shows(d: &Drawing, net: usize) -> bool {
    d.wiring.nets[net].real || d.drawn.contains(&net)
}

impl Signs {
    fn of(page: &Page, d: &Drawing, form: &HashSet<usize>) -> Signs {
        let w = &d.wiring;
        let real = |n: usize| shows(d, n) && !form.contains(&n);
        let names: HashSet<&str> = page.texts.iter().map(|t| t.text.trim()).filter(|t| is_name(t)).collect();
        let (shown, enough) = electrical(page, d, real);
        let conductors = shown_conductors(page, d, real);
        Signs {
            names: (page.texts.len() >= TEXTS).then_some(names.len()),
            devices: devices(page, d),
            coils: coils(page, d, real),
            named_devices: named_devices(page, d, real),
            electrical: if enough { shown.max(conductors) } else { conductors },
            shown: shown.max(conductors),
            motors: motors(page, d, real),
            potentials: potentials_at(page, w, real),
            potential: page.texts.iter().any(|t| is_potential(&t.text)),
            wires: (0..w.nets.len()).filter(|n| real(*n)).map(|n| w.nets[n].wires.len()).sum(),
            crossings: w.crossings.iter().filter(|c| c.1.iter().all(|k| real(w.net_of[*k]))).count(),
            // A slant at a joint is drawn in place of a dot.
            dots: w.nodes.iter().filter(|n| n.kind == NodeKind::Dot || n.wires.iter().any(|k| real(w.net_of[*k])) && page.joints.iter().any(|j| dist(*j, n.at) <= SAME_PLACE)).count(),
            tables: w.findings.iter().filter(|f| f.doubt == Doubt::Table).count(),
            references: d.interruptions.iter().filter(|i| !i.target.trim_matches([' ', '/']).is_empty()).count(),
            ruled: false,
            idle: joins_nothing(d, real),
            joined_contacts: joined_contacts(page, d, real),
        }
    }

    fn circuit(&self, named: bool) -> bool {
        (self.crossings >= CROSSINGS && named || self.references >= REFERENCES || self.dots >= DOTS) && self.tables < TABLES && self.wires > 0
    }

    /// Something on it is electrical: a dot, a potential, a device by its shape or by its name in line with conductors, or a
    /// line that goes on at another place beside names of devices. Lines cross on maps, floor plans and layouts as well, and
    /// an arrow on a pipe points at a room. Letters drawn as lines do not tell.
    fn is_electrical(&self) -> bool {
        let goes_on = self.references > 0 && self.names.is_some_and(|n| n > 0);
        let device = self.devices > 0 || self.named_devices > 0 || self.motors > 0 || self.shown >= ELECTRICAL;
        device || goes_on || self.potential || self.dots >= DOTS || self.names.is_none()
    }

    /// Whatever the other pages show.
    fn circuit_alone(&self) -> bool {
        let named = self.named_devices >= NAMED_DEVICES && self.potential || self.named_devices >= FEW_NAMED && self.potentials >= POTENTIALS_AT;
        (named || self.electrical >= ELECTRICAL || self.motors >= MOTORS) && self.tables < TABLES && self.wires > 0
    }

    /// On a sheet that stands alone one crossing or dot is enough beside coils by the names of their connections or terminals
    /// within conductors, and a voltage. Many coils with a conductor at both connections need none.
    fn circuit_by_coils(&self) -> bool {
        (self.crossings > 0 || self.dots > 0 || self.coils >= ELECTRICAL) && self.devices >= DEVICES && self.potential && self.tables < TABLES && self.wires > 0
    }

    /// In a section with a circuit: a sheet with a few sensors has no crossing and no dot.
    fn circuit_beside(&self) -> bool {
        self.named_devices >= SOME_NAMED && self.potential && self.tables < TABLES && self.wires > 0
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
    let leads: Vec<form::Nets> = doc.pages.iter().zip(drawings.iter()).map(|(p, d)| d.as_ref().map(|d| form::nets(p, d)).unwrap_or_default()).collect();
    let form = form_nets(drawings, &leads, shows);
    // Lists with lines like conductors tell as much about the other pages as before their lines were known to be ruled.
    let of_all = form_nets(drawings, &leads, |d, n| shows(d, n) || d.ruled.contains(&n));
    let ruled: Vec<bool> = drawings.iter().zip(&of_all).map(|(d, f)| d.as_ref().is_some_and(|d| d.ruled.iter().any(|n| !f.contains(n)))).collect();
    let signs: Vec<Option<Signs>> = doc.pages.iter().zip(drawings.iter().zip(&form)).zip(&ruled).map(|((p, (d, f)), ruled)| d.as_ref().map(|d| Signs { ruled: *ruled, ..Signs::of(p, d, f) })).collect();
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
        let lists = all.iter().filter(|s| s.wires == 0 && s.ruled).count();
        let named = named(all);
        let sure = all.iter().filter(|s| s.circuit(named) && counts(**section, s)).count();
        // Without sections one page with wires is enough when it is the only one.
        let least = if section.is_none() { SECTION.min(wired) } else { SECTION };
        let electrical = all.iter().any(|s| s.wires > 0 && s.is_electrical());
        electrical && sure >= least && sure as f64 >= SECTION_SHARE * (wired + lists) as f64
    }).map(|s| *s.0).collect();
    let with_circuit: BTreeSet<Option<usize>> = members.iter().filter(|(_, all)| all.iter().any(|s| s.circuit_alone())).map(|s| *s.0).collect();
    let numbered = |p: usize| drawings[p].as_ref().map_or(0, |d| numbered(&doc.pages[p], d, &form[p]));
    let program: Vec<bool> = doc.pages.iter().map(reports::is_program).collect();
    let mut kinds: Vec<Kind> = signs.iter().enumerate().map(|(p, s)| {
        let Some(s) = s else { return Kind::Other };
        let section = sections.get(&p).copied();
        let own = s.crossings > 0 || s.dots > 0;
        let circuit = circuits.contains(&section) && counts(section, s);
        if circuit && s.references > 0 {
            // Lists have no arrows at the ends of their lines.
            Kind::Circuit
        } else if s.wires == 0 || s.idle && (s.potentials == 0 || s.wires == 1) {
            // A single line at the name of a potential is one of a table.
            Kind::Other
        } else if s.tables >= TABLES {
            if own { Kind::Unclear } else { Kind::Other }
        } else if circuit || s.circuit_alone() || alone.contains(&p) && s.circuit_by_coils() || with_circuit.contains(&section) && (s.circuit_beside() || !(s.tables > 0 && tells_connections(&doc.pages[p])) && numbered(p) >= NUMBERED) || !circuits.is_empty() && s.references >= GOES_ON && s.potential {
            Kind::Circuit
        } else if s.circuit(true) || own && alone.contains(&p) {
            Kind::Unclear
        } else {
            Kind::Other
        }
    }).collect();
    // A sheet with a switch or two at a card has no crossing, no dot and no voltage. It is one of the circuits by its size.
    let size = |p: usize| [doc.pages[p].width, doc.pages[p].height];
    let sizes: Vec<[f64; 2]> = (0..kinds.len()).filter(|p| kinds[*p] == Kind::Circuit).map(size).collect();
    for (p, kind) in kinds.iter_mut().enumerate() {
        let few = signs[p].is_some_and(|s| s.joined_contacts >= JOINED_CONTACTS && s.names.is_some_and(|n| n > 0) && s.tables < TABLES);
        if *kind != Kind::Circuit && few && sizes.iter().filter(|s| (0..2).all(|k| (s[k] - size(p)[k]).abs() <= SAME_SHEET)).count() >= SECTION {
            *kind = Kind::Circuit;
        }
    }
    if let Some(places) = device_tree::connections(doc) {
        let of = |p: usize| places.get(&p).copied().unwrap_or(0);
        for (p, kind) in kinds.iter_mut().enumerate() {
            if *kind != Kind::Circuit && of(p) >= device_tree::ON_SHEET && signs[p].is_some_and(|s| s.wires > 0) {
                *kind = Kind::Circuit;
            }
        }
        // Sheets of another document among them have no devices in the bookmarks.
        let without: Vec<usize> = (0..kinds.len()).filter(|p| kinds[*p] == Kind::Circuit && !places.contains_key(p)).collect();
        if without.len() < places.len() {
            without.into_iter().for_each(|p| kinds[p] = Kind::Unclear);
        }
    }
    for p in (0..kinds.len()).filter(|p| program[*p]) {
        kinds[p] = Kind::Other;
    }
    // What repeats the connections of the circuits, or lists parts, says so in its title. Alone it repeats nothing.
    // A sheet named after a strip whose conductors lead to other symbols shows them, without what gathers several terminals.
    let strips: Vec<Option<BTreeSet<usize>>> = kinds.iter().zip(drawings.iter()).enumerate().map(|(p, (kind, d))| d.as_ref().filter(|_| *kind == Kind::Circuit && reports::is_strip(doc, p)).and_then(|d| strips::leading(&doc.pages[p], d))).collect();
    let repeats: Vec<bool> = kinds.iter().enumerate().map(|(p, kind)| *kind == Kind::Circuit && strips[p].is_none() && reports::is_report(doc, p)).collect();
    if kinds.iter().zip(&repeats).any(|(kind, repeats)| *kind == Kind::Circuit && !repeats) {
        kinds.iter_mut().zip(&repeats).filter(|k| *k.1).for_each(|k| *k.0 = Kind::Unclear);
    }
    // A layout, a floor plan or a first page is none, alone as well, unless it shows by itself that it is one.
    for (p, kind) in kinds.iter_mut().enumerate() {
        if *kind == Kind::Circuit && signs[p].is_some_and(|s| !s.circuit_alone() && !s.circuit_by_coils()) && (reports::is_picture(doc, p) || doors(&doc.pages[p]) >= DOORS) {
            *kind = Kind::Unclear;
        }
    }
    for (p, (d, kind)) in drawings.iter_mut().zip(&kinds).enumerate() {
        let (Some(s), Some(d)) = (&signs[p], d) else { continue };
        if *kind == Kind::Other {
            d.dropped = s.wires;
        }
        // Reports and tables say what they are.
        if *kind != Kind::Circuit && s.tables < TABLES && !program[p] && !reports::is_report(doc, p) && !reports::is_picture(doc, p) {
            d.maybe = joining(d, |n| d.wiring.nets[n].real && !form[p].contains(&n));
            if d.maybe.len() < JOINING {
                d.maybe.clear();
            }
        }
        // On another page a few of them are lines of a list or a picture.
        let repeated: Vec<usize> = form[p].iter().copied().filter(|n| d.wiring.nets[*n].real && leads[p].attached.contains(n)).collect();
        if *kind == Kind::Circuit || repeated.len() >= JOINING && s.tables < TABLES && !program[p] && !reports::is_report(doc, p) {
            d.repeated = repeated.into_iter().map(|n| d.wiring.nets[n].wires.len()).sum();
        }
        let w = &mut d.wiring;
        for n in 0..w.nets.len() {
            if w.nets[n].real && (*kind != Kind::Circuit || form[p].contains(&n) || strips[p].as_ref().is_some_and(|none| none.contains(&n))) {
                w.nets[n].real = false;
                for k in w.nets[n].wires.clone() {
                    w.wires[k].graphic = true;
                }
            }
        }
    }
    kinds
}

#[cfg(test)]
mod tests;
