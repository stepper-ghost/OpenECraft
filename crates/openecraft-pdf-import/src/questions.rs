//! What the import could not tell, as questions in the review of the project: an open comment at the place it is about.
//!
//! A plan has hundreds of doubts, and most of them a look at their place does not settle or their answer changes
//! nothing. So only those are asked that a person can answer from the drawing and that then change the project, once
//! for all equal symbols and all ends of one name, those first whose answer settles most. How many are not asked is told.

use crate::layers::Role;
use crate::page::{self, dist, Point, Rgb};
use crate::plan::{place, point, Place, Plan, Run};
use crate::references::Open;
use crate::source::{ALIKE, INTERRUPTION};
use crate::symbols::{Drawing, Pin};
use crate::tags::{self, Style, Tagged};
use crate::wires::{Doubt, TOUCH};
use openecraft_core::geom::{p, P};
use openecraft_core::model::{Page, Project};
use openecraft_core::review::{Comment, Question, QuestionKind};
use openecraft_i18n::{tr, tr_fmt};
use openecraft_import::model::{self, Definition, Function, Graphic, Source};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// The questions of a project, and those about symbols, at most: the ones left out settle one or two places each.
const MOST: usize = 200;
const SYMBOLS: usize = 60;
/// The remarks on joined potentials that stand before the questions, at most; the others follow them as far as the list
/// goes.
const REMARKS: usize = 100;
/// The pages asked about whether they are circuits, at most: those with the most lines that join symbols.
const PAGES: usize = 10;
/// A line is no symbol, and what is larger than one is the frame of a device or a sheet.
const FLAT: f64 = 0.5;
const LARGE: f64 = 40.0;
/// Symbols of so many strokes are the same when the strokes are; a plain box may stand for anything.
const TELLING: usize = 6;
/// Texts of a wire that may be its number; more are a list. The shortest number that is no name of a connection.
const TEXTS: usize = 4;
const NUMBER: usize = 3;
/// How long the name of a supply after its voltage is; a single letter may be a unit, as in `24VA`.
const SUPPLY: std::ops::RangeInclusive<usize> = 2..=4;
/// So many inputs or outputs of a controller on one net are not wired in parallel on purpose, and how many of them are
/// named.
const ADDRESSES: usize = 3;
const NAMED: usize = 4;
/// The name of a connection without one of its own stands at most so far beyond it, and so far beside its line.
const BEYOND: f64 = 5.0;
const BESIDE: f64 = 1.5;
/// How much stronger than its red and its blue the green of a protective conductor is.
const GREEN: u8 = 40;
/// Colours of cores as plans write them.
const COLORS: [&str; 26] = [
    "BK", "BN", "RD", "OG", "YE", "GN", "BU", "VT", "GY", "WH", "PK", "GD", "TQ", "SR", "BL", "WT", "OR", "SW", "BR", "RT", "GE", "GR", "WS", "RS", "VI", "GNYE",
];

/// What is not clear in the pages of a document.
#[derive(Debug, Default)]
pub struct Doubts {
    pub pages: Vec<OfPage>,
    pub ends: Vec<Open>,
    /// Ends that fit several without a name.
    pub bundles: Vec<crate::references::Bundle>,
    /// All ends without a name that are not joined, by their page and index.
    pub nameless: Vec<(usize, usize)>,
}

/// What is not clear on a page with a circuit, and whether another one may be a circuit.
#[derive(Debug, Default)]
pub struct OfPage {
    /// Places where conductors of different nets may be joined: the nearest point of each.
    pub joins: Vec<(Point, Vec<Point>)>,
    /// Wires by their ends, with the texts that may be their number.
    pub numbers: Vec<([Point; 2], Vec<String>)>,
    /// Symbols without a tag, by their group, with those that may be theirs.
    pub tags: Vec<(usize, Vec<String>)>,
    /// Conductors with the names of two potentials that are never joined: where the second one stands, and both.
    pub clashes: Vec<(Point, [String; 2])>,
    /// Protective conductors joined with a phase or a neutral: where, and the name of that one.
    pub earthed: Vec<(Point, String)>,
    /// Nets with the names of several inputs or outputs of a controller: where the first one stands, and all of them.
    pub addresses: Vec<(Point, Vec<String>)>,
    /// Where the cores of a cable run into one line.
    pub bundles: Vec<Point>,
    /// Arrows joined with one of another page by their name alone: where, the name and that page.
    pub by_name: Vec<(Point, String, usize)>,
    /// A page that is taken over as a drawing but may be a circuit: where the first line that joins symbols begins, and how
    /// many do.
    pub maybe: Option<(Point, usize)>,
    /// All places where lines may be joined and all wires with several texts.
    pub places: usize,
    pub numbered: usize,
}

/// What the drawing of a page leaves open that a look at it may settle.
pub fn of_page(page: &page::Page, d: &Drawing, plan: &Plan, tagged: &BTreeMap<usize, Tagged>, style: Style) -> OfPage {
    let w = &d.wiring;
    let mut out = OfPage { numbered: w.unnumbered.len(), ..OfPage::default() };
    out.places = w.findings.iter().chain(&d.findings).filter(|f| f.doubt == Doubt::Connection).count();
    // Two conductors joined at one place are joined at the others too.
    let mut told = HashSet::new();
    for f in w.findings.iter().filter(|f| f.doubt == Doubt::Connection) {
        let near = nets_at(&plan.runs, f.at);
        if near.len() > 1 && told.insert(near.keys().copied().collect::<Vec<_>>()) {
            let mut points: Vec<Place> = near.into_values().map(place).collect();
            points.sort_unstable();
            points.dedup();
            out.joins.push((f.at, points.into_iter().map(point).collect()));
        }
    }
    let real = |k: usize| w.nets[w.net_of[k]].real;
    let clashes = clashes(d, tagged);
    out.earthed = earthed(page, d, tagged).into_iter().filter(|e| !clashes.contains_key(&e.0)).map(|e| e.1).collect();
    out.clashes = clashes.into_values().collect();
    out.addresses = addresses(d, tagged);
    out.bundles = w.findings.iter().filter(|f| f.doubt == Doubt::Bundle).map(|f| f.at).collect();
    let known: HashSet<usize> = (0..w.wires.len()).filter(|k| w.wires[*k].number.is_some()).map(|k| w.net_of[k]).collect();
    let used: HashSet<&str> = tagged.values().flat_map(|t| t.names.iter().chain([&t.number])).map(|n| n.rsplit(':').next().unwrap_or(n)).collect();
    let mut told = HashSet::new();
    for (k, texts) in &w.unnumbered {
        let texts: Vec<String> = texts.iter().filter(|t| !used.contains(t.as_str())).cloned().collect();
        let net = w.net_of[*k];
        if real(*k) && !known.contains(&net) && texts.len() <= TEXTS && texts.iter().any(|t| may_be_number(t)) && told.insert(net) {
            out.numbers.push(([w.wires[*k].a, w.wires[*k].b], texts));
        }
    }
    let without: Vec<usize> = (0..d.groups.len()).filter(|g| {
        let group = &d.groups[*g];
        let r = group.frame;
        plan.symbols[*g] && tagged.get(g).is_none_or(|t| t.tag.is_empty()) && (r[2] - r[0]).min(r[3] - r[1]) >= FLAT && group.pins.iter().any(|q| q.wire.is_some_and(real))
    }).collect();
    out.tags = tags::candidates(page, d, style, tagged, &without);
    out
}

/// What a name says about the voltage of a conductor.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Potential {
    Phase(char),
    Neutral,
    Earth,
    /// The positive side of a control voltage, with the voltage if the name has it.
    Plus(Option<u32>),
    Zero,
}

/// The text is the name of a potential.
pub(crate) fn names_potential(s: &str) -> bool {
    potential(s).is_some()
}

/// `2L3`, `L1.4`, `N`, `PE`, `+24V`, `24VTI`, `2L+`, `0V`, `GND`; nothing for what may be anything else, as `M` or `COM`.
fn potential(s: &str) -> Option<Potential> {
    let s: String = s.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_ascii_uppercase();
    let digits = |s: &str, most: usize| s.len() <= most && s.bytes().all(|c| c.is_ascii_digit());
    match s.as_str() {
        "PE" | "PEN" => return Some(Potential::Earth),
        "GND" => return Some(Potential::Zero),
        _ => {}
    }
    if let Some((before, after)) = s.split_once('N') {
        return (digits(before, 2) && digits(after, 2) && (before.is_empty() || after.is_empty())).then_some(Potential::Neutral);
    }
    if let Some((_, after)) = s.split_once('L').filter(|l| digits(l.0, 2)) {
        return match (after, after.split_once('.').unwrap_or((after, "0"))) {
            ("+", _) => Some(Potential::Plus(None)),
            ("-", _) => Some(Potential::Zero),
            (_, (n @ ("1" | "2" | "3"), rest)) if !rest.is_empty() && digits(rest, 3) => n.chars().next().map(Potential::Phase),
            _ => None,
        };
    }
    let volts = |s: &str| s.strip_prefix('+').unwrap_or(s).parse::<u32>().ok();
    // The name of a supply may follow, as that of the inputs in `24VTI`: it begins with a letter and is no kind of current.
    let named = || {
        let (before, name) = s.split_once('V')?;
        (SUPPLY.contains(&name.len()) && name.starts_with(|c: char| c.is_ascii_alphabetic()) && name.bytes().all(|c| c.is_ascii_alphanumeric()) && !name.starts_with("AC")).then(|| volts(before))?
    };
    match s.strip_suffix("VDC").or_else(|| s.strip_suffix('V')).and_then(volts).or_else(named)? {
        0 => Some(Potential::Zero),
        v @ (5 | 10 | 12 | 15 | 24 | 48) => Some(Potential::Plus(Some(v))),
        _ => None,
    }
}

/// Whether two names cannot be those of one conductor. The zero side may be earthed, and a neutral is one.
fn clash(a: Potential, b: Potential) -> bool {
    use Potential::{Earth, Neutral, Plus, Zero};
    a != b && !matches!((a, b), (Zero, Neutral | Earth) | (Neutral | Earth, Zero) | (Plus(None), Plus(_)) | (Plus(_), Plus(None)))
}

/// The nets whose wires, arrows and connections name potentials that are never joined, each once. Either lines were joined
/// that are not, or a text was taken for the wrong wire.
fn clashes(d: &Drawing, tagged: &BTreeMap<usize, Tagged>) -> BTreeMap<usize, (Point, [String; 2])> {
    let w = &d.wiring;
    let mut named: Vec<(usize, Point, &str)> = Vec::new();
    for (l, net) in w.wires.iter().zip(&w.net_of) {
        named.extend(l.number.as_deref().map(|n| (*net, [(l.a[0] + l.b[0]) / 2.0, (l.a[1] + l.b[1]) / 2.0], n)));
    }
    for i in &d.interruptions {
        // `2L3/1.4` goes on to a wire of this name.
        let target = i.target.split_once('/').map(|t| t.0);
        named.extend(i.name.as_deref().into_iter().chain(target).map(|n| (i.net, i.at, n)));
    }
    for (g, t) in tagged {
        for (pin, name) in d.groups[*g].pins.iter().zip(&t.names) {
            // The connection L1 of a device may be at any phase or at a control voltage.
            if let Some(wire) = pin.wire.filter(|_| !matches!(potential(name), Some(Potential::Phase(_)))) {
                named.push((w.net_of[wire], pin.at, name.as_str()));
            }
        }
    }
    let mut first: BTreeMap<usize, Vec<(Potential, &str)>> = BTreeMap::new();
    let mut out: BTreeMap<usize, (Point, [String; 2])> = BTreeMap::new();
    for (net, at, name) in named.into_iter().filter(|n| w.nets[n.0].real) {
        let Some(own) = potential(name) else { continue };
        let others = first.entry(net).or_default();
        if let Some((_, other)) = others.iter().find(|o| clash(o.0, own)) {
            out.entry(net).or_insert_with(|| (at, [other.trim().to_string(), name.trim().to_string()]));
        }
        others.push((own, name));
    }
    out
}

/// The text beyond a connection, in the device its conductor leads to.
fn beyond<'a>(texts: &[(&'a str, Point)], pin: &Pin) -> Option<&'a str> {
    let [dx, dy] = pin.dir?.vector();
    let near = texts.iter().filter_map(|(s, at)| {
        let v = [pin.at[0] - at[0], pin.at[1] - at[1]];
        let (along, across) = (v[0] * dx + v[1] * dy, (v[0] * dy - v[1] * dx).abs());
        ((0.0..=BEYOND).contains(&along) && across <= BESIDE).then_some((along, *s))
    });
    near.min_by(|a, b| a.0.total_cmp(&b.0)).map(|n| n.1)
}

/// The nets on which a protective conductor meets a phase or a neutral: it is drawn green beside lines of another colour
/// that are neither green nor yellow, or its connection is named so. A neutral at a connection named `PE` is no news when
/// their names clash, and otherwise mostly drawn on purpose, as all of a conductor named `PEN`.
fn earthed(page: &page::Page, d: &Drawing, tagged: &BTreeMap<usize, Tagged>) -> BTreeMap<usize, (Point, String)> {
    let w = &d.wiring;
    let middle = |a: Point, b: Point| [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    let phase = |s: &str| s.eq_ignore_ascii_case("L") || matches!(potential(s), Some(Potential::Phase(_)));
    let texts: Vec<(&str, Point)> = page.texts.iter().filter(|t| t.sure && t.role != Role::Apart).filter(|t| phase(t.text.trim()) || potential(&t.text).is_some()).map(|t| {
        let r = t.bounds();
        (t.text.trim(), middle([r[0], r[1]], [r[2], r[3]]))
    }).collect();
    let mut named: Vec<(usize, Point, &str)> = w.wires.iter().zip(&w.net_of).filter_map(|(l, net)| Some((*net, middle(l.a, l.b), l.number.as_deref()?.trim()))).collect();
    for (g, group) in d.groups.iter().enumerate() {
        let names = tagged.get(&g).map(|t| t.names.as_slice()).unwrap_or_default();
        for (k, pin) in group.pins.iter().enumerate() {
            let Some(wire) = pin.wire else { continue };
            let name = names.get(k).map(|n| n.trim()).filter(|n| !n.is_empty()).or_else(|| beyond(&texts, pin));
            named.extend(name.map(|n| (w.net_of[wire], pin.at, n)));
        }
    }
    let green = |c: Rgb| c[1] > c[0].saturating_add(GREEN) && c[1] > c[2].saturating_add(GREEN);
    let yellow = |c: Rgb| c[0].min(c[1]) > c[2].saturating_add(GREEN) && c[0].abs_diff(c[1]) <= GREEN;
    // Where each net is drawn green, and the nets drawn in another colour too.
    let mut drawn: BTreeMap<usize, Point> = BTreeMap::new();
    let mut other: HashSet<usize> = HashSet::new();
    for (l, net) in w.wires.iter().zip(&w.net_of).filter(|l| !l.0.graphic) {
        if green(l.color) {
            drawn.entry(*net).or_insert_with(|| middle(l.a, l.b));
        } else if !yellow(l.color) {
            other.insert(*net);
        }
    }
    let mut of: BTreeMap<usize, Vec<(Point, &str)>> = BTreeMap::new();
    for (net, at, name) in named.into_iter().filter(|n| w.nets[n.0].real) {
        of.entry(net).or_default().push((at, name));
    }
    of.into_iter().filter_map(|(net, names)| {
        if names.iter().any(|n| n.1.trim_matches(|c: char| c.is_ascii_digit()).eq_ignore_ascii_case("PEN")) {
            return None;
        }
        let first = |is: &dyn Fn(&str) -> bool| names.iter().find(|n| is(n.1));
        let live = first(&phase);
        let by_name = live.zip(first(&|s| potential(s) == Some(Potential::Earth))).map(|(l, e)| (e.0, l.1));
        let by_color = || Some((*drawn.get(&net).filter(|_| other.contains(&net))?, live.or_else(|| first(&|s| potential(s) == Some(Potential::Neutral)))?.1));
        by_name.or_else(by_color).map(|(at, name)| (net, (at, name.to_string())))
    }).collect()
}

/// What an input or output of a controller is called without its number: `I` for `%I9.20`; nothing for other names.
fn address(s: &str) -> Option<&str> {
    let s = s.strip_prefix('%').unwrap_or(s);
    let (letters, number) = s.split_at(s.find(|c: char| c.is_ascii_digit())?);
    let digits = |s: &str, most: usize| (1..=most).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_digit());
    (["I", "Q", "E", "A", "DI", "DO", "AI", "AO"].contains(&letters) && number.split_once('.').is_some_and(|(byte, bit)| digits(byte, 3) && digits(bit, 2))).then_some(letters)
}

/// The nets with different inputs or different outputs of a controller at their wires and connections: mostly the cores of
/// a cable drawn as one line, with a dot at each of them.
fn addresses(d: &Drawing, tagged: &BTreeMap<usize, Tagged>) -> Vec<(Point, Vec<String>)> {
    let w = &d.wiring;
    let wires = w.wires.iter().zip(&w.net_of).filter_map(|(l, net)| Some((*net, [(l.a[0] + l.b[0]) / 2.0, (l.a[1] + l.b[1]) / 2.0], l.number.as_deref()?)));
    let pins = tagged.iter().flat_map(|(g, t)| d.groups[*g].pins.iter().zip(&t.names)).filter_map(|(pin, name)| Some((w.net_of[pin.wire?], pin.at, name.as_str())));
    let mut found: BTreeMap<(usize, &str), (Point, BTreeSet<&str>)> = BTreeMap::new();
    for (net, at, name) in wires.chain(pins).filter(|n| w.nets[n.0].real) {
        let name = name.trim();
        if let Some(letters) = address(name) {
            found.entry((net, letters)).or_insert_with(|| (at, BTreeSet::new())).1.insert(name.strip_prefix('%').unwrap_or(name));
        }
    }
    found.into_values().filter(|f| f.1.len() >= ADDRESSES).map(|(at, names)| (at, names.into_iter().map(String::from).collect())).collect()
}

/// The conductors at a place by their net, each with its nearest point.
fn nets_at(runs: &[Run], at: Point) -> BTreeMap<usize, Point> {
    let mut out: BTreeMap<usize, Point> = BTreeMap::new();
    for (net, s) in runs.iter().flat_map(|r| r.points.windows(2).map(move |s| (r.net, s))) {
        let (a, b) = (point(s[0]), point(s[1]));
        if (0..2).any(|k| at[k] < a[k].min(b[k]) - TOUCH || at[k] > a[k].max(b[k]) + TOUCH) {
            continue;
        }
        let q = nearest(at, a, b);
        if dist(q, at) <= TOUCH && out.get(&net).is_none_or(|o| dist(q, at) < dist(*o, at)) {
            out.insert(net, q);
        }
    }
    out
}

/// The point of a line that is nearest to `at`.
fn nearest(at: Point, a: Point, b: Point) -> Point {
    let d = [b[0] - a[0], b[1] - a[1]];
    let n = d[0] * d[0] + d[1] * d[1];
    let t = if n == 0.0 { 0.0 } else { (((at[0] - a[0]) * d[0] + (at[1] - a[1]) * d[1]) / n).clamp(0.0, 1.0) };
    [a[0] + t * d[0], a[1] + t * d[1]]
}

/// `I103`, `16L41`, `118`: no pin (`1`, `L1`), colour (`BK`, `BU-16`), cross section (`1.5`, `4x0,75`, `22AWG`) or name
/// of a main connection (`1/L1`).
fn may_be_number(s: &str) -> bool {
    let letters = &s[..s.len() - s.trim_start_matches(|c: char| c.is_ascii_alphabetic()).len()];
    let sized = s.contains("AWG") || s.contains("mm") || s.split_once(['x', 'X']).is_some_and(|(a, b)| !a.is_empty() && a.bytes().all(|c| c.is_ascii_digit()) && b.starts_with(|c: char| c.is_ascii_digit()));
    s.len() >= NUMBER
        && s.starts_with(|c: char| c.is_ascii_alphanumeric())
        && s.contains(|c: char| c.is_ascii_digit())
        && s.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b'_'))
        && !(s.contains('.') && s.bytes().all(|c| c.is_ascii_digit() || c == b'.'))
        && !COLORS.contains(&letters.to_ascii_uppercase().as_str())
        && !sized
}

/// A question before it is one: how many items its answer settles, and the page it is on. A remark has none.
struct Asked {
    settles: usize,
    page: usize,
    pos: P,
    question: Option<Question>,
    text: String,
}

/// Which question comes first of those that settle as much: what is joined counts more than how it is called.
fn rank(kind: QuestionKind) -> usize {
    match kind {
        QuestionKind::Connection => 0,
        QuestionKind::Continuation | QuestionKind::Bundle => 1,
        QuestionKind::Tag => 2,
        QuestionKind::Symbol => 3,
        QuestionKind::Number => 4,
    }
}

/// The page of an item of the project, its id and its place.
type Item = (usize, u64, P);

/// Adds what is not clear in the project written from `src` to its review, and tells how much is asked and how much not.
pub fn add(prj: &mut Project, src: &Source, doubts: &Doubts) -> Vec<String> {
    // The symbols of a page are in the order of the source.
    let items: HashMap<&str, Item> = src.pages.iter().zip(prj.pages.iter()).enumerate().flat_map(|(k, (from, page))| from.placements.iter().zip(&page.symbols).map(move |(q, s)| (q.id.as_str(), (k, s.id, s.pos)))).collect();
    let symbols = unknown(src);
    let unknown_symbols = src.definitions.iter().filter(|d| d.1.function == Function::Main).count();
    let mut asked: Vec<Asked> = symbols.iter().take(SYMBOLS).filter_map(|s| about_symbol(s, &items)).collect();
    let told_symbols = symbols.iter().take(SYMBOLS).map(|s| s.keys.len()).sum::<usize>();
    let open: HashSet<u64> = src.pages.iter().flat_map(|q| &q.placements).filter(|q| q.definition == INTERRUPTION && q.label.is_empty()).filter_map(|q| Some(items.get(q.id.as_str())?.1)).collect();
    asked.extend(doubts.ends.iter().filter_map(|ends| about_ends(ends, &items, &open)));
    asked.extend(doubts.bundles.iter().filter_map(|ends| about_bundle(ends, &items, &open)));
    let mut maybe: Vec<(usize, Point, usize)> = doubts.pages.iter().enumerate().filter_map(|(k, q)| q.maybe.map(|(at, lines)| (k, at, lines))).collect();
    maybe.sort_by_key(|m| (std::cmp::Reverse(m.2), m.0));
    let not_pages = maybe.len().saturating_sub(PAGES);
    for (k, at, lines) in maybe.into_iter().take(PAGES) {
        let [dx, dy] = moved(&src.pages[k], &prj.pages[k]);
        let text = tr_fmt!("Is this page a circuit? The import could not tell and took it over as a drawing. If it is one, its lines from symbol to symbol are still to be drawn as wires: {}", lines);
        asked.push(Asked { settles: lines, page: k, pos: p((at[0] + dx) as f32, (at[1] + dy) as f32), question: None, text });
    }
    for (k, page) in doubts.pages.iter().enumerate() {
        asked.extend(about_tags(k, page, src, &items));
        let [dx, dy] = moved(&src.pages[k], &prj.pages[k]);
        let wires = || prj.pages[k].wires.iter().map(move |w| (w.id, [w.a, w.b].map(|q| [f64::from(q.x) - dx, f64::from(q.y) - dy])));
        let of = |q: Point| p((q[0] + dx) as f32, (q[1] + dy) as f32);
        for (at, [a, b]) in &page.clashes {
            asked.push(Asked { settles: usize::MAX, page: k, pos: of(*at), question: None, text: tr_fmt!("The potentials {} and {} are joined: check that this is intended", a, b) });
        }
        for (at, name) in &page.earthed {
            asked.push(Asked { settles: usize::MAX, page: k, pos: of(*at), question: None, text: tr_fmt!("A protective conductor is joined with {} here: check that this is intended", name) });
        }
        for (at, names) in &page.addresses {
            let more = if names.len() > NAMED { ", …" } else { "" };
            let some = names[..names.len().min(NAMED)].join(", ") + more;
            asked.push(Asked { settles: names.len(), page: k, pos: of(*at), question: None, text: tr_fmt!("The inputs or outputs {} are joined here: are these lines the cores of a cable?", some) });
        }
        for (at, name, other) in &page.by_name {
            let text = tr_fmt!("{} goes on at page {} here because both ends have this name and no other one in the plan does; no reference says so: check that it is the same conductor", name, prj.pages[*other].name);
            asked.push(Asked { settles: 2, page: k, pos: of(*at), question: None, text });
        }
        for at in &page.bundles {
            asked.push(Asked { settles: 2, page: k, pos: of(*at), question: None, text: tr("The cores of a cable run into one line here and are not connected: which of them go on to which others?").into() });
        }
        for (at, points) in &page.joins {
            let on = wires().filter(|w| dist(nearest(*at, w.1[0], w.1[1]), *at) <= TOUCH).map(|w| w.0).collect();
            let question = Question { kind: QuestionKind::Connection, items: on, points: points.iter().map(|q| of(*q)).collect(), ..Question::default() };
            asked.push(Asked { settles: 2, page: k, pos: of(*at), question: Some(question), text: tr("Are the wires connected here?").into() });
        }
        for ([a, b], texts) in &page.numbers {
            let at = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
            let level = |a: Point, b: Point| (a[0] - b[0]).abs() >= (a[1] - b[1]).abs();
            let off = |w: &(u64, [Point; 2])| dist(nearest(at, w.1[0], w.1[1]), at);
            let Some(wire) = wires().filter(|w| level(w.1[0], w.1[1]) == level(*a, *b) && off(w) <= TOUCH).min_by(|v, w| off(v).total_cmp(&off(w))) else { continue };
            let question = Question { kind: QuestionKind::Number, items: vec![wire.0], choices: texts.clone(), ..Question::default() };
            asked.push(Asked { settles: 1, page: k, pos: of(at), question: Some(question), text: tr("Which number does this wire have?").into() });
        }
    }
    asked.sort_by_key(|a| (std::cmp::Reverse(a.settles), a.question.as_ref().map_or(0, |q| rank(q.kind)), a.page));
    if asked.is_empty() {
        return Vec::new();
    }

    let of_kind = |kind: QuestionKind| asked.iter().filter_map(|a| a.question.as_ref()).filter(move |q| q.kind == kind);
    let settled = |kind| of_kind(kind).map(|q| q.items.len()).sum::<usize>();
    let all = |count: fn(&OfPage) -> usize| doubts.pages.iter().map(count).sum::<usize>();
    let told_ends: HashSet<u64> = of_kind(QuestionKind::Continuation).chain(of_kind(QuestionKind::Bundle)).flat_map(|q| &q.items).filter(|i| open.contains(*i)).copied().collect();
    let not_nameless = doubts.nameless.iter().filter_map(|(page, k)| items.get(end_id(*page, *k).as_str())).filter(|i| open.contains(&i.1) && !told_ends.contains(&i.1)).count();
    let untagged = src.pages.iter().flat_map(|q| &q.placements).filter(|q| q.definition != INTERRUPTION && q.tag.is_empty()).count();
    let not_symbols = unknown_symbols.saturating_sub(told_symbols);
    let not_tags = untagged.saturating_sub(settled(QuestionKind::Tag));
    let not_places = all(|q| q.places).saturating_sub(of_kind(QuestionKind::Connection).count());
    let not_numbers = all(|q| q.numbered).saturating_sub(of_kind(QuestionKind::Number).count());
    let not_ends = open.len().saturating_sub(told_ends.len() + not_nameless);
    // They are sorted to the front.
    let remarks = asked.iter().take_while(|a| a.settles == usize::MAX).count();
    if remarks > REMARKS {
        asked[REMARKS..].rotate_left(remarks - REMARKS);
    }
    let cut = asked.split_off(asked.len().min(MOST));
    let not_remarked = cut.iter().filter(|a| a.settles == usize::MAX).count();
    let full = cut.len() - not_remarked;
    let mut out = vec![tr_fmt!("Questions about what is not clear, as comments in the review of the project: {}", asked.len())];
    let left = [
        (not_symbols, tr_fmt!("Not asked what they are, as the plan shows them seldom or without a wire, or as they are lines or large frames: {} symbols", not_symbols)),
        (not_tags, tr_fmt!("Not asked for their tag, as no free tag stands beside them: {} symbols", not_tags)),
        (not_places, tr_fmt!("Not asked whether lines are connected, as no two separate wires meet there or another place of the two is asked about: {} places", not_places)),
        (not_numbers, tr_fmt!("Not asked for their number, as no text beside them looks like one or their net has one: {} wires", not_numbers)),
        (not_ends, tr_fmt!("Not asked where they go on, as no other end has their name: {} wires", not_ends)),
        (not_nameless, tr_fmt!("Not asked where they go on, as they have no name and their references offer no choice of ends: {} wires", not_nameless)),
        (not_pages, tr_fmt!("Not asked whether they are circuits, as others have more lines from symbol to symbol: {} pages", not_pages)),
        (full, tr_fmt!("Not asked, as the list is full and they settle least: {} further questions", full)),
        (not_remarked, tr_fmt!("Not noted, as the list is full: {} further places where different potentials are joined", not_remarked)),
    ];
    out.extend(left.into_iter().filter(|l| l.0 > 0).map(|l| l.1));
    out.push(tr("The other doubts of this report are not asked about, as a look at their place seldom settles them").into());
    for a in asked {
        let comment = Comment { id: prj.new_id(), rev: 1, page: prj.pages[a.page].id, pos: a.pos, author: tr("PDF import").into(), text: a.text, question: a.question, ..Comment::default() };
        prj.review.comments.push(comment);
    }
    out
}

/// How far the project has moved a page onto its sheet, in whole millimetres.
fn moved(from: &model::Page, page: &Page) -> Point {
    let symbol = from.placements.first().zip(page.symbols.first()).map(|(q, s)| (q.at, s.pos));
    let wire = || from.wires.first().and_then(|w| w.points.first()).zip(page.wires.first()).map(|(q, w)| (*q, w.a));
    symbol.or_else(wire).map_or([0.0; 2], |(q, at)| [(f64::from(at.x) - q.0).round(), (f64::from(at.y) - q.1).round()])
}

/// Definitions that are one symbol, and its placements.
struct Symbol<'a> {
    keys: Vec<&'a str>,
    placements: Vec<&'a str>,
}

/// The symbols with a conductor whose function is not known, the most frequent first.
fn unknown(src: &Source) -> Vec<Symbol<'_>> {
    let mut of: BTreeMap<&str, (Vec<&str>, bool)> = BTreeMap::new();
    for page in &src.pages {
        let ends: HashSet<Place> = page.wires.iter().flat_map(|w| w.points.first().into_iter().chain(w.points.last())).map(|q| place([q.0, q.1])).collect();
        for q in &page.placements {
            let Some(d) = src.definitions.get(&q.definition).filter(|d| d.function == Function::Main) else { continue };
            let found = of.entry(&d.key).or_default();
            found.0.push(&q.id);
            found.1 |= d.pins.iter().any(|x| ends.contains(&place([q.at.0 + x.at.0, q.at.1 + x.at.1])));
        }
    }
    let mut all: Vec<(&Definition, Vec<&str>)> = of.into_iter().filter(|o| o.1 .1).filter_map(|(key, o)| Some((src.definitions.get(key)?, o.0))).filter(|d| like_a_symbol(d.0)).collect();
    // One with fewer connections in use is the same symbol, as long as it can be one only.
    all.sort_by_key(|(d, _)| (std::cmp::Reverse(d.pins.len()), order(&d.key)));
    let mut out: Vec<(&Definition, Symbol)> = Vec::new();
    for (d, placements) in all {
        let same: Vec<usize> = (0..out.len()).filter(|k| same_symbol(out[*k].0, d)).collect();
        if let [k] = same[..] {
            out[k].1.keys.push(&d.key);
            out[k].1.placements.extend(placements);
        } else {
            out.push((d, Symbol { keys: vec![d.key.as_str()], placements }));
        }
    }
    out.sort_by_key(|(d, s)| (std::cmp::Reverse(s.placements.len()), order(&d.key)));
    out.into_iter().map(|s| s.1).collect()
}

/// `pdf.symbol_9` before `pdf.symbol_10`: as the plan shows them.
fn order(key: &str) -> (usize, &str) {
    (key.len(), key)
}

fn points(g: &Graphic) -> Vec<(f64, f64)> {
    match g {
        Graphic::Path { points, .. } => points.clone(),
        Graphic::Circle { center: c, radius: r, .. } => vec![(c.0 - r, c.1 - r), (c.0 + r, c.1 + r)],
        _ => Vec::new(),
    }
}

/// Neither a line nor a large frame.
fn like_a_symbol(d: &Definition) -> bool {
    let Some(r) = page::bounds(d.graphics.iter().flat_map(points).map(|q| [q.0, q.1])) else { return false };
    let (w, h) = (r[2] - r[0], r[3] - r[1]);
    w.min(h) >= FLAT && w.max(h) <= LARGE
}

/// The strokes of `b` are those of `a` in any colour and width, enough of them to tell a symbol, and its connections are
/// some of those of `a`.
fn same_symbol(a: &Definition, b: &Definition) -> bool {
    let near = |a: &(f64, f64), b: &(f64, f64)| (a.0 - b.0).abs() <= ALIKE && (a.1 - b.1).abs() <= ALIKE;
    let strokes = |g: &Graphic| match g {
        Graphic::Path { points, closed, .. } => points.len().saturating_sub(1) + usize::from(*closed),
        _ => 1,
    };
    let same = |a: &Graphic, b: &Graphic| match (a, b) {
        (Graphic::Path { closed: c, filled: f, dashed: d, .. }, Graphic::Path { closed: k, filled: g, dashed: e, .. }) => (c, f, d) == (k, g, e),
        (Graphic::Circle { filled: f, .. }, Graphic::Circle { filled: g, .. }) => f == g,
        _ => false,
    };
    a.graphics.len() == b.graphics.len()
        && a.bridges == b.bridges
        && b.pins.iter().all(|q| a.pins.iter().any(|x| near(&x.at, &q.at)))
        && a.graphics.iter().map(strokes).sum::<usize>() >= TELLING
        && a.graphics.iter().zip(&b.graphics).all(|(a, b)| {
            let (p, q) = (points(a), points(b));
            same(a, b) && p.len() == q.len() && p.iter().zip(&q).all(|(a, b)| near(a, b))
        })
}

fn about_symbol(s: &Symbol, items: &HashMap<&str, Item>) -> Option<Asked> {
    let mut on: Vec<&Item> = s.placements.iter().filter_map(|id| items.get(id)).collect();
    on.sort_by_key(|i| (i.0, i.1));
    let &&(page, _, pos) = on.first()?;
    let text = if on.len() > 1 { tr_fmt!("What is this symbol? The plan shows it {} times.", on.len()) } else { tr("What is this symbol?").into() };
    Some(Asked { settles: on.len(), page, pos, question: Some(Question { kind: QuestionKind::Symbol, items: on.iter().map(|i| i.1).collect(), ..Question::default() }), text })
}

/// The id of an end of a conductor in the source, by its page and index.
fn end_id(page: usize, k: usize) -> String {
    format!("pdf-{page}-i{k}")
}

/// Which ends of one sheet go on at which of another one, where the references fit all of them. None of them goes on yet.
fn about_bundle(all: &crate::references::Bundle, items: &HashMap<&str, Item>, open: &HashSet<u64>) -> Option<Asked> {
    let of = |ends: &[(usize, usize)]| ends.iter().map(|(page, k)| items.get(end_id(*page, *k).as_str()).filter(|i| open.contains(&i.1)).copied()).collect::<Option<Vec<Item>>>();
    let (on, to) = (of(&all.ends)?, of(&all.to)?);
    let &(page, _, pos) = on.first()?;
    let text = match (on.len(), to.len()) {
        (n, 1) => tr_fmt!("Which of these {} wires goes on at the end on the other page? The references fit all of them.", n),
        (1, m) => tr_fmt!("At which of these {} ends does this wire go on? The references fit all of them.", m),
        (n, m) => tr_fmt!("Which of these {} wires goes on at which of the {} ends on the other page? The references fit all of them.", n, m),
    };
    let question = Question { kind: QuestionKind::Bundle, items: on.iter().chain(&to).map(|i| i.1).collect(), asked: on.len(), choices: vec![all.name.clone()], ..Question::default() };
    Some(Asked { settles: 2 * on.len().min(to.len()), page, pos, question: Some(question), text })
}

/// The first end is the one asked about: it has no name in the project yet.
fn about_ends(all: &Open, items: &HashMap<&str, Item>, open: &HashSet<u64>) -> Option<Asked> {
    let on: Vec<&Item> = all.ends.iter().filter_map(|(page, k)| items.get(end_id(*page, *k).as_str())).collect();
    let &&(page, first, pos) = on.first()?;
    if on.len() < 2 || !open.contains(&first) {
        return None;
    }
    let text = match on.len() {
        2 => tr_fmt!("Does the wire {} go on at the other end of this name?", all.name),
        n => tr_fmt!("Do these {} ends of wires with the name {} belong together?", n, all.name),
    };
    Some(Asked { settles: on.len(), page, pos, question: Some(Question { kind: QuestionKind::Continuation, items: on.iter().map(|i| i.1).collect(), choices: vec![all.name.clone()], ..Question::default() }), text })
}

/// Symbols beside one free tag are asked about together, as the terminals of a strip, unless connections of one name
/// would then be joined.
fn about_tags(k: usize, page: &OfPage, src: &Source, items: &HashMap<&str, Item>) -> Vec<Asked> {
    let names: HashMap<&str, BTreeSet<&str>> = src.pages[k].placements.iter().map(|q| (q.id.as_str(), q.pin_names.iter().map(String::as_str).filter(|n| !n.is_empty()).collect())).collect();
    let mut found: Vec<(&[String], BTreeSet<&str>, Vec<&Item>)> = Vec::new();
    for (g, choices) in &page.tags {
        let id = format!("pdf-{k}-{g}");
        let (Some(item), Some(own)) = (items.get(id.as_str()), names.get(id.as_str())) else { continue };
        match found.iter_mut().find(|f| choices.len() == 1 && f.0 == choices.as_slice() && f.1.is_disjoint(own)) {
            Some(f) => {
                f.1.extend(own);
                f.2.push(item);
            }
            None => found.push((choices.as_slice(), own.clone(), vec![item])),
        }
    }
    found.into_iter().map(|(choices, _, on)| {
        let text = match (choices, on.len()) {
            ([tag], 1) => tr_fmt!("Is {} the tag of this symbol?", tag),
            ([tag], n) => tr_fmt!("Is {} the tag of these {} symbols?", tag, n),
            _ => tr("Which of these tags does the symbol have?").into(),
        };
        Asked { settles: on.len(), page: k, pos: on[0].2, question: Some(Question { kind: QuestionKind::Tag, items: on.iter().map(|i| i.1).collect(), choices: choices.to_vec(), ..Question::default() }), text }
    }).collect()
}

#[cfg(test)]
mod tests;
