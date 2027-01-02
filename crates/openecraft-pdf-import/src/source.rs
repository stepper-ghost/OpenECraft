//! Puts together the project a PDF file shows: its drawing, and wires, symbols, designations and
//! cross-references recognised in it instead of their lines.

use crate::document::of_each;
use crate::functions::Devices;
use crate::kinds::{self, device_tree, Kind};
use crate::listed::Here;
use crate::page::{dist, round_to, Document, NoteKind, Page, Point, Segment};
use crate::plan::{place, plan, point, proved, Place, Plan};
use crate::questions::{self, Doubts};
use crate::references::{self, Doubt as Reference};
use crate::symbols::{self, Drawing};
use crate::tags::{self, Style, Tagged};
use crate::titles::{self, Title};
use crate::wires::{Doubt, NodeKind, SKEW};
use crate::{changeover, forms, graphics, idle, terminals};
use openecraft_core::symbols::{Anchor, ContactKind};
use openecraft_import::model::{self, Definition, Frame, Function, Loss, LossKind, Pin, Placement, Source};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::{Mutex, PoisonError};

pub(crate) const INTERRUPTION: &str = "pdf.interruption";
/// The place where a conductor goes on, and the end of its run.
const END: f64 = 0.15;
/// From a conductor to the middle of the texts above and below it.
const BESIDE: f64 = 1.76;

/// Where the name and the reference of an end at `from` stand whose conductor goes on to `to`: on the two sides of the
/// conductor and back along it, as its arrow is drawn beyond the end.
fn texts_beside(from: Place, to: Place) -> BTreeMap<String, (f64, f64, Option<Anchor>, f64)> {
    let (x, y) = (to.0 - from.0, to.1 - from.1);
    let (name, reference) = if x.abs() > y.abs() {
        let back = Some(if x < 0 { Anchor::Right } else { Anchor::Left });
        ((0.0, -BESIDE, back, 0.0), (0.0, BESIDE, back, 0.0))
    } else {
        let back = if y < 0 { -BESIDE } else { BESIDE };
        ((-BESIDE, back, Some(Anchor::Right), 0.0), (BESIDE, back, Some(Anchor::Left), 0.0))
    };
    BTreeMap::from([("label".into(), name), ("xref".into(), reference)])
}
/// A line of a path lies on a wire.
const ON_WIRE: f64 = 0.05;
/// Copies of a symbol differ by this in each coordinate.
pub(crate) const ALIKE: f64 = 0.06;
/// A title block the pages draw themselves.
const NO_TITLE_BLOCK: &str = "PDF";
const DROPPED: &str = "wires drawn only, as their page shows no circuit, by page";

struct Report {
    names: Vec<String>,
    losses: Vec<Loss>,
}

impl Report {
    fn add(&mut self, kind: LossKind, text: &str, count: usize, page: usize) {
        if count > 0 {
            self.losses.push(Loss { kind, text: text.into(), count, place: self.names[page].clone() });
        }
    }
}

fn page_names(doc: &Document, titles: &[Title]) -> Vec<String> {
    let distinct = |keys: Vec<String>| keys.iter().collect::<HashSet<_>>().len() == keys.len();
    let labels: Vec<String> = doc.pages.iter().map(|p| p.label.trim().to_string()).collect();
    if labels.iter().all(|l| !l.is_empty()) && distinct(labels.clone()) {
        return labels;
    }
    if titles.iter().all(|t| !t.number.is_empty()) && distinct(titles.iter().map(|t| format!("={}+{}/{}", t.function, t.place, t.number)).collect()) {
        return titles.iter().map(|t| t.number.clone()).collect();
    }
    (1..=doc.pages.len()).map(|k| k.to_string()).collect()
}

/// The paths and texts of a page the project draws itself.
#[derive(Default)]
struct Taken {
    paths: HashSet<usize>,
    texts: HashSet<usize>,
    /// What is connected without a wire in the project.
    connections: Vec<model::Connection>,
}

/// The paths that are wires in whole, and the dots on them.
fn wired(page: &Page, d: &Drawing) -> HashSet<usize> {
    let w = &d.wiring;
    let mut of: HashMap<usize, Vec<(Point, Point)>> = HashMap::new();
    for l in w.wires.iter().filter(|l| !l.graphic) {
        for p in &l.paths {
            of.entry(*p).or_default().push((l.a, l.b));
        }
    }
    let on = |lines: &[(Point, Point)], p: Point| lines.iter().any(|(a, b)| crate::labels::from_line(p, *a, *b) <= ON_WIRE);
    let covered = |lines: &[(Point, Point)], s: &Segment| match s {
        Segment::Line(a, b) => (a[0] - b[0]).abs().min((a[1] - b[1]).abs()) <= SKEW.max(ON_WIRE) && [0.05, 0.5, 0.95].iter().all(|t| on(lines, [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t])),
        _ => false,
    };
    let mut out: HashSet<usize> = of.iter().filter(|(p, lines)| page.paths[**p].segments.iter().all(|s| covered(lines, s))).map(|p| *p.0).collect();
    let dots: Vec<Point> = w.nodes.iter().filter(|n| n.kind == NodeKind::Dot && n.wires.iter().any(|k| !w.wires[*k].graphic)).map(|n| n.at).collect();
    let is_dot = |p: &crate::page::Path| p.fill.is_some() && p.segments.iter().any(|s| matches!(s, Segment::Circle { c, .. } if dots.iter().any(|d| dist(*c, *d) <= ON_WIRE)));
    out.extend(page.paths.iter().enumerate().filter(|p| is_dot(p.1)).map(|p| p.0));
    out
}

struct Sheet {
    drawing: Drawing,
    plan: Plan,
    tags: BTreeMap<usize, Tagged>,
    /// The terminals no conductor leads to, told by others that are drawn alike.
    free: Vec<usize>,
}

/// A connection by its page, group and index, and the net it is in.
type Named = ((usize, usize, usize), Option<usize>);

/// A terminal by its page and group, and the net it is in.
type Numbered = (usize, usize, Option<usize>);

/// Which of the places with one number lose it: where a single one of them has a conductor on both sides, it is the
/// terminal itself, and the others are ends that say where they lead.
fn cleared(list: &[Numbered], through: impl Fn(&Numbered) -> bool) -> Vec<Numbered> {
    let whole = list.iter().filter(|n| through(n)).count() == 1;
    list.iter().filter(|n| !whole || !through(n)).copied().collect()
}

/// A free terminal has no name or number that another symbol of its device has: that one has a conductor to tell by.
fn free_give_way(sheets: &mut [Option<Sheet>]) {
    let others = || sheets.iter().flatten().flat_map(|s| s.tags.iter().filter(|(g, t)| s.plan.symbols[**g] && !s.drawing.groups[**g].mark && !s.free.contains(g) && !t.tag.is_empty())).map(|t| t.1);
    let names: HashSet<(String, String)> = others().flat_map(|t| t.names.iter().filter(|n| !n.is_empty()).map(|n| (t.tag.clone(), n.clone()))).collect();
    let numbers: HashSet<(String, String)> = others().filter(|t| !t.number.is_empty()).map(|t| (t.tag.clone(), t.number.clone())).collect();
    for s in sheets.iter_mut().flatten() {
        for g in &s.free {
            let Some(t) = s.tags.get_mut(g) else { continue };
            if numbers.contains(&(t.tag.clone(), t.number.clone())) {
                t.number.clear();
            }
            for n in t.names.iter_mut().filter(|n| names.contains(&(t.tag.clone(), n.to_string()))) {
                n.clear();
            }
        }
    }
}

/// Takes names away from connections of one device in different nets of a sheet, where one of the tags may be wrong. On
/// several sheets each keeps what is printed at it: no net is joined by it, and the check of the project reports the
/// connections that several functions use. Terminals of one strip and name are one point for the sizing of conductors
/// and lose theirs. Nets of several sheets are one where an interruption of each has the same name in `joined`.
fn clear_conflicts(sheets: &mut [Option<Sheet>], joined: &BTreeMap<(usize, usize), String>, report: &mut Report) {
    let mut reached: BTreeMap<(usize, usize), BTreeSet<&str>> = BTreeMap::new();
    for ((p, k), name) in joined {
        if let Some(i) = sheets.get(*p).and_then(|s| s.as_ref()?.drawing.interruptions.get(*k)) {
            reached.entry((*p, i.net)).or_default().insert(name);
        }
    }
    let mut by: BTreeMap<(String, String), Vec<(Named, bool)>> = BTreeMap::new();
    let mut numbers: BTreeMap<(String, String), Vec<Numbered>> = BTreeMap::new();
    for (p, s) in sheets.iter().enumerate().filter_map(|(p, s)| Some((p, s.as_ref()?))) {
        for (g, t) in s.tags.iter().filter(|t| s.plan.symbols[*t.0] && !t.1.tag.is_empty()) {
            let group = &s.drawing.groups[*g];
            if !t.number.is_empty() {
                let net = group.pins[0].wire.map(|k| s.drawing.wiring.net_of[k]);
                numbers.entry((t.tag.clone(), t.number.clone())).or_default().push((p, *g, net));
            }
            for (i, name) in t.names.iter().enumerate().filter(|n| !n.1.is_empty()) {
                let net = group.pins[i].wire.map(|k| s.drawing.wiring.net_of[k]);
                by.entry((t.tag.clone(), name.clone())).or_default().push((((p, *g, i), net), group.mark));
            }
        }
    }
    for list in numbers.into_values().filter(|l| l.len() > 1) {
        let first = list[0];
        if first.2.is_some() && list.iter().all(|n| (n.0, n.2) == (first.0, first.2)) {
            continue;
        }
        let list = cleared(&list, |n| sheets[n.0].as_ref().is_some_and(|s| s.drawing.groups[n.1].pins.len() > 1));
        report.add(LossKind::Ambiguous, "number of a terminal at several places in different nets, left out", list.len(), first.0);
        for (p, g, _) in list {
            if let Some(t) = sheets[p].as_mut().and_then(|s| s.tags.get_mut(&g)) {
                t.number.clear();
            }
        }
    }
    for list in by.into_values() {
        // A mark without a conductor shows a connection a second time and joins nothing new.
        let drawn: Vec<&Named> = list.iter().filter(|n| !n.1).map(|n| &n.0).collect();
        let Some(first) = drawn.first() else { continue };
        if drawn.len() < 2 || first.1.is_some() && drawn.iter().all(|n| n.0 .0 == first.0 .0 && n.1 == first.1) {
            continue;
        }
        let names = |n: &Named| n.1.and_then(|net| reached.get(&(n.0 .0, net)));
        if names(first).is_some_and(|all| all.iter().any(|name| drawn.iter().all(|n| names(n).is_some_and(|o| o.contains(name))))) {
            continue;
        }
        let strip = sheets[first.0 .0].as_ref().is_some_and(|s| tags::is_strip(&s.tags[&first.0 .1].tag));
        let mut nets: HashMap<usize, Option<usize>> = HashMap::new();
        if !strip && drawn.iter().all(|n| nets.insert(n.0 .0, n.1).is_none_or(|net| net.is_some() && net == n.1)) {
            continue;
        }
        let at = first.0 .0;
        report.add(LossKind::Ambiguous, "name of a connection at several places in different nets, left out", drawn.len(), at);
        for (((p, g, i), _), _) in list {
            if let Some(t) = sheets[p].as_mut().and_then(|s| s.tags.get_mut(&g)) {
                t.names[i].clear();
            }
        }
    }
}

#[derive(Default)]
struct Symbols {
    devices: Devices,
    definitions: BTreeMap<String, Definition>,
    keys: HashMap<String, Vec<String>>,
    tags: HashSet<String>,
}

impl Symbols {
    /// The key of a definition: symbols that look the same share one, if their connections are at the same places.
    fn key(&mut self, d: Definition) -> String {
        let pins: Vec<Place> = d.pins.iter().map(|p| place([p.at.0, p.at.1])).collect();
        let alike = self.keys.entry(format!("{pins:?}{}", form(&d))).or_default();
        if let Some(k) = alike.iter().find(|k| near(&self.definitions[*k], &d)) {
            return k.clone();
        }
        let number = self.definitions.keys().filter(|k| *k != INTERRUPTION).count() + 1;
        let key = format!("pdf.symbol_{number}");
        alike.push(key.clone());
        self.definitions.insert(key.clone(), Definition { key: key.clone(), name: format!("PDF {}{number}", kind(d.function)), ..d });
        key
    }
}

fn kind(f: Function) -> &'static str {
    match f {
        Function::Coil => "coil ",
        Function::Contact(_) => "contact ",
        Function::Terminal => "terminal ",
        _ => "",
    }
}

/// What a symbol is drawn of, without the places.
pub(crate) fn form(d: &Definition) -> String {
    use model::Graphic;
    let graphics: Vec<String> = d.graphics.iter().map(|g| match g {
        Graphic::Path { points, closed, filled, dashed, width, color } => format!("{}{closed}{filled}{dashed}{width}{color:?}", points.len()),
        Graphic::Circle { filled, color, .. } => format!("{filled}{color:?}"),
        g => format!("{g:?}"),
    }).collect();
    format!("{:?}{}{:?}{}", d.function, d.pins.len(), d.bridges, graphics.join(";"))
}

/// Two symbols of one [`form`] have their connections and lines at the same places, but for the rounding of the program
/// that wrote them.
pub(crate) fn near(a: &Definition, b: &Definition) -> bool {
    use model::Graphic;
    let at = |a: &(f64, f64), b: &(f64, f64)| (a.0 - b.0).abs() <= ALIKE && (a.1 - b.1).abs() <= ALIKE;
    a.pins.iter().zip(&b.pins).all(|(a, b)| at(&a.at, &b.at)) && a.graphics.iter().zip(&b.graphics).all(|g| match g {
        (Graphic::Path { points: a, .. }, Graphic::Path { points: b, .. }) => a.iter().zip(b).all(|(a, b)| at(a, b)),
        (Graphic::Circle { center: a, radius: r, .. }, Graphic::Circle { center: b, radius: s, .. }) => at(a, b) && (r - s).abs() <= ALIKE,
        (a, b) => a == b,
    })
}

/// The symbols, wires and interruptions of a page, and what of it the page need not draw any more.
fn electrical(number: usize, page: &Page, s: &Sheet, names: &BTreeMap<(usize, usize), String>, symbols: &mut Symbols, out: &mut model::Page, report: &mut Report) -> Taken {
    let mut taken = Taken { paths: wired(page, &s.drawing), ..Taken::default() };
    for (k, r) in s.plan.runs.iter().enumerate() {
        let points = r.points.iter().map(|p| point(*p)).map(|p| (p[0], p[1])).collect();
        // The number stays a text of the drawing.
        let source = BTreeMap::from([("hide_labels".to_string(), json!(true))]);
        out.wires.push(model::Wire { id: format!("pdf-{number}-{}-{k}", r.net), points, number: r.number.clone(), source, ..model::Wire::default() });
    }
    let w = &s.drawing.wiring;
    out.junctions = w.nodes.iter().filter(|n| matches!(n.kind, NodeKind::Branch | NodeKind::Dot) && n.wires.iter().any(|k| !w.wires[*k].graphic)).map(|n| (n.at[0], n.at[1])).collect();
    let (mut untagged, mut unclear, mut second, mut unnumbered) = (0, 0, 0, 0);
    let nothing = Tagged::default();
    let mut held: Vec<Point> = Vec::new();
    // Each connection with its net, and those of the nets that stay a drawing as they touch another one.
    let mut pinned: Vec<(Place, Option<usize>)> = Vec::new();
    let mut apart: Vec<(usize, model::Node, Point)> = Vec::new();
    let (strips, others): (Vec<usize>, Vec<usize>) = (0..s.drawing.groups.len()).filter(|g| s.plan.symbols[*g] && s.tags.get(g).is_none_or(|t| t.tag.is_empty() || tags::is_strip(&t.tag))).partition(|g| s.tags.get(g).is_some_and(|t| !t.tag.is_empty()));
    let jumpered = terminals::jumpered(page, &s.drawing, strips, &others);
    for (g, group) in s.drawing.groups.iter().enumerate().filter(|g| s.plan.symbols[g.0]) {
        let t = s.tags.get(&g).unwrap_or(&nothing);
        let from = place([group.frame[0], group.frame[1]]);
        let one = terminals::ends_at(page, group, &t.tag, &t.number);
        let terminal = terminals::is_terminal(page, group, &t.tag) || one;
        let free = if one {
            terminals::free_side(page, &s.drawing, group).into_iter().collect()
        } else if terminal || terminals::leads_along(page, group, &t.names) {
            terminals::free_stubs(page, &s.drawing, group)
        } else {
            Vec::new()
        };
        let pins: Vec<Pin> = group.pins.iter().map(|p| p.at).chain(free.iter().copied()).map(|p| {
            let at = place(p);
            Pin { at: ((at.0 - from.0) as f64 / 100.0, (at.1 - from.1) as f64 / 100.0), ..Pin::default() }
        }).collect();
        held.extend(group.pins.iter().map(|p| point(place(p.at))));
        let joined = terminals::joins_plug(page, group) || terminals::joins_pin(page, group, &t.names) || terminals::leads_through(page, group, &t.names) || terminals::leads_along(page, group, &t.names) || terminals::runs_through(page, group, &s.drawing.wiring) || jumpered.contains(&g);
        let across = if terminal { terminals::dashes_across(page, group, &s.drawing.wiring) } else { Vec::new() };
        let mut one_potential = (0..pins.len()).filter(|i| !across.contains(i));
        let bridges = if terminal || joined { one_potential.next().map(|i| one_potential.map(|j| (i, j)).collect()).unwrap_or_default() } else { Vec::new() };
        let function = if terminal && !t.tag.is_empty() || joined && tags::is_strip(&t.tag) { Function::Terminal } else { symbols.devices.function(page, group, t) };
        // The project takes the connections of a changeover contact in one order: common, opening, closing.
        let drawn = changeover::drawn(page, group, &t.names).filter(|_| function == Function::Main && symbols.devices.has_coil(&t.tag));
        let function = if drawn.is_some() { Function::Contact(ContactKind::Changeover) } else { function };
        let order = drawn.or_else(|| changeover::by_names(&t.names).filter(|_| function == Function::Contact(ContactKind::Changeover)));
        let pins = order.map_or(pins.clone(), |o| o.map(|i| pins[i].clone()).to_vec());
        let pin_names = order.filter(|_| !t.names.is_empty()).map_or(t.names.clone(), |o| o.map(|i| t.names[i].clone()).to_vec());
        pinned.extend(group.pins.iter().map(|p| (place(p.at), p.wire.map(|k| w.net_of[k]))).chain(free.iter().map(|p| (place(*p), None))));
        for (i, p) in group.pins.iter().enumerate() {
            let net = p.wire.map(|k| w.net_of[k]).filter(|n| s.plan.apart.contains(n));
            let index = order.map_or(Some(i), |o| o.iter().position(|k| *k == i));
            apart.extend(net.zip(index).map(|(n, index)| (n, (format!("pdf-{number}-{g}"), index), p.at)));
        }
        let contact = matches!(function, Function::Contact(_));
        let label = if t.tag.is_empty() { String::new() } else { t.number.clone() };
        unnumbered += usize::from(t.labelled || !bridges.is_empty() && label.is_empty());
        let paths: Vec<_> = group.paths.iter().map(|k| &page.paths[*k]).collect();
        let definition = Definition { function, graphics: graphics::symbol(&paths, point(from)), pins, bridges, show_tag: Some(false), shows_label: true, ..Definition::default() };
        untagged += usize::from(t.tag.is_empty());
        unclear += t.unclear.len();
        second += t.second.len();
        out.placements.push(Placement {
            id: format!("pdf-{number}-{g}"),
            definition: symbols.key(definition),
            at: (point(from)[0], point(from)[1]),
            auxiliary: !t.tag.is_empty() && !contact && function != Function::Terminal && !symbols.tags.insert(t.tag.clone()),
            tag: t.tag.clone(),
            label,
            pin_names,
            ..Placement::default()
        });
        taken.paths.extend(&group.paths);
    }
    report.add(LossKind::Ambiguous, "symbol without a clear device tag beside it", untagged, number);
    report.add(LossKind::Ambiguous, "connection with several texts that may be its name, left without one", unclear, number);
    report.add(LossKind::Ambiguous, "connection with a second text that may be its name", second, number);
    report.add(LossKind::Ambiguous, "terminal without a clear number", unnumbered, number);
    // The ends of the runs, and what is there.
    let mut count: BTreeMap<Place, usize> = BTreeMap::new();
    for r in &s.plan.runs {
        for p in [r.points[0], r.points[r.points.len() - 1]] {
            *count.entry(p).or_default() += 1;
        }
    }
    let (mut open, mut lost) = (0, 0);
    let out_name = out.name.clone();
    let beside = |q: Point| {
        let ends = s.plan.runs.iter().flat_map(|r| [[r.points[0], r.points[1]], [r.points[r.points.len() - 1], r.points[r.points.len() - 2]]]);
        ends.into_iter().find(|e| e[0] == place(q)).map_or_else(BTreeMap::new, |[from, to]| texts_beside(from, to))
    };
    let mut end = |k: usize, q: Point, label: String, values: model::Values| {
        symbols.definitions.entry(INTERRUPTION.into()).or_insert_with(|| Definition { key: INTERRUPTION.into(), name: "PDF interruption".into(), function: Function::Interruption, pins: vec![Pin { name: "1".into(), ..Pin::default() }], show_tag: Some(false), ..Definition::default() });
        out.placements.push(Placement { id: format!("pdf-{number}-i{k}"), definition: INTERRUPTION.into(), at: (q[0], q[1]), text_places: if label.is_empty() { BTreeMap::new() } else { beside(q) }, label, values, ..Placement::default() });
    };
    let mut named: BTreeMap<String, (usize, &String)> = BTreeMap::new();
    for (k, i) in s.drawing.interruptions.iter().enumerate() {
        held.push(i.at);
        // The end of a run beside it is that of another net.
        if s.plan.apart.contains(&i.net) {
            if let Some(name) = names.get(&(number, k)).filter(|n| !n.is_empty()) {
                let id = format!("pdf-{number}-i{k}");
                apart.push((i.net, (id.clone(), 0), i.at));
                pinned.push((place(i.at), Some(i.net)));
                named.insert(id, (k, name));
            } else {
                lost += 1;
            }
            continue;
        }
        let near = count.keys().map(|p| point(*p)).min_by(|a, b| dist(*a, i.at).total_cmp(&dist(*b, i.at)));
        let Some(q) = near.filter(|q| dist(*q, i.at) <= END) else {
            lost += 1;
            continue;
        };
        let name = names.get(&(number, k)).cloned().unwrap_or_default();
        let mut values = model::Values::new();
        if name.is_empty() {
            open += 1;
            values.insert("function.xref_display".into(), json!("Never"));
        } else {
            taken.texts.extend(&i.texts);
        }
        end(k, q, name, values);
    }
    // A way of its own for a connection could end at the corner of another net, and lines are drawn there already: two
    // interruptions of one name join just these points. Not where something else is, as they would be joined with it.
    apart.retain(|(net, _, at)| !s.plan.at_wire(point(place(*at))) && pinned.iter().all(|(q, n)| *q != place(*at) || *n == Some(*net)));
    let mut connected = 0;
    for net in &s.plan.apart {
        let here: Vec<&(usize, model::Node, Point)> = apart.iter().filter(|a| a.0 == *net).collect();
        let of_net: BTreeSet<usize> = w.nets[*net].wires.iter().flat_map(|k| w.wires[*k].paths.iter().copied()).collect();
        let paths: Vec<&crate::page::Path> = of_net.iter().map(|p| &page.paths[*p]).collect();
        let groups = proved(&paths, &here.iter().map(|a| a.2).collect::<Vec<_>>());
        connected += usize::from(!groups.is_empty());
        for (a, b) in groups.iter().flat_map(|g| g.windows(2)).map(|c| (here[c[0]], here[c[1]])) {
            taken.connections.push(model::Connection { id: format!("pdf-{number}-c{}", taken.connections.len()), a: a.1.clone(), b: b.1.clone(), page: out_name.clone(), ..model::Connection::default() });
        }
        for (_, node, at) in groups.iter().flatten().map(|n| here[*n]) {
            if let Some((k, name)) = named.remove(&node.0) {
                end(k, point(place(*at)), name.clone(), model::Values::new());
                taken.texts.extend(&s.drawing.interruptions[k].texts);
            }
        }
    }
    lost += named.len();
    report.add(LossKind::Ambiguous, "wire that goes on on another sheet without a proved other end, not connected", open, number);
    report.add(LossKind::GraphicOnly, "wire that goes on on another sheet, drawn only", lost, number);
    let loose = count.iter().filter(|c| *c.1 == 1 && !held.iter().any(|h| dist(point(*c.0), *h) <= END)).count();
    report.add(LossKind::Ambiguous, "end of a wire with nothing recognised there", loose, number);
    report.add(LossKind::GraphicOnly, "net drawn only, as it touches another one it is not connected with", s.plan.touching - connected, number);
    report.add(LossKind::Different, "net that lies on another one, connected without wires", connected, number);
    report.add(LossKind::GraphicOnly, "symbol drawn only, as another one lies over its connections", s.plan.overlaid, number);
    taken
}

fn findings(number: usize, s: &Sheet, kind: Kind, report: &mut Report) {
    let d = &s.drawing;
    let count = |doubt| d.wiring.findings.iter().chain(&d.findings).filter(|f| f.doubt == doubt).count();
    if kind == Kind::Circuit {
        report.add(LossKind::Ambiguous, "place where lines may be connected, not connected", count(Doubt::Connection) + count(Doubt::Bundle), number);
        report.add(LossKind::Ambiguous, "wire with several texts that may be its number, left without one", count(Doubt::Number), number);
        report.add(LossKind::Ambiguous, "line in the box of a device that may be a wire, drawn only", count(Doubt::InBox), number);
    }
    report.add(LossKind::Ambiguous, "wire drawn only, as it is at the same place on many pages like a line of the form", s.drawing.repeated, number);
    report.add(LossKind::Ambiguous, "page that may be a circuit, its wires are drawn only", usize::from(kind == Kind::Unclear), number);
}

/// The wires given up on pages without a circuit: one sentence that names each page with their number.
fn dropped(sheets: &[Option<Sheet>], names: &[String]) -> Option<Loss> {
    let all: Vec<(&String, usize)> = names.iter().zip(sheets).filter_map(|(n, s)| Some((n, s.as_ref()?.drawing.dropped))).filter(|p| p.1 > 0).collect();
    let pages: Vec<String> = all.iter().map(|(n, count)| format!("{n} ({count})")).collect();
    (!all.is_empty()).then(|| Loss { kind: LossKind::GraphicOnly, text: format!("{DROPPED}: {}", pages.join(", ")), count: all.iter().map(|p| p.1).sum(), place: String::new() })
}

/// The coil stands for its device, also where a sheet before it shows another symbol of the device: contacts refer to it.
fn lead_with_coils(src: &mut Source) {
    let function = |p: &Placement| src.definitions.get(&p.definition).map(|d| d.function);
    let coils: HashSet<String> = src.pages.iter().flat_map(|p| &p.placements).filter(|p| !p.tag.is_empty() && function(p) == Some(Function::Coil)).map(|p| p.tag.clone()).collect();
    let mut led: HashSet<String> = HashSet::new();
    for p in src.pages.iter_mut().flat_map(|p| &mut p.placements).filter(|p| coils.contains(&p.tag)) {
        match src.definitions.get(&p.definition).map(|d| d.function) {
            Some(Function::Coil) => p.auxiliary = !led.insert(p.tag.clone()),
            Some(Function::Main) => p.auxiliary = true,
            _ => {}
        }
    }
}

/// The project a PDF file shows. `name`: that of the project.
pub fn source(doc: &Document, name: &str) -> Source {
    with_doubts(doc, name).0
}

/// The project a PDF file shows, and where it is not clear what the drawing means.
pub fn with_doubts(doc: &Document, name: &str) -> (Source, Doubts) {
    let titles = titles::read(doc);
    let mut report = Report { names: page_names(doc, &titles), losses: Vec::new() };
    let dotted = crate::slashes::with_dots(doc);
    let referring = dotted.as_ref().unwrap_or(doc);
    let mut drawings: Vec<Option<Drawing>> = of_each(&referring.pages, |p| (!p.scan && !p.crowded).then(|| symbols::recognise(p)));
    let kinds = kinds::decide(referring, &mut drawings);
    let by_name = references::names::add(referring, &mut drawings, &kinds);
    let mut joined = references::join_with(referring, &drawings, &kinds, &by_name);
    if let Some(dotted) = &dotted {
        let printed = crate::slashes::printed(doc, dotted, &drawings);
        joined.names.values_mut().chain(joined.bundles.iter_mut().map(|b| &mut b.name)).for_each(|name| crate::slashes::as_printed(name, &printed));
    }
    let style = tags::style(doc.pages.iter().zip(&kinds).filter(|p| *p.1 == Kind::Circuit).map(|p| p.0));
    let known = if style == Style::Signed { tags::signed_names(&doc.pages) } else { BTreeSet::new() };
    let circuits = doc.pages.iter().zip(&drawings).zip(&kinds).filter(|p| *p.1 == Kind::Circuit).filter_map(|p| Some((p.0 .0, p.0 .1.as_ref()?)));
    let words = if style == Style::Bare { crate::words::names(circuits) } else { BTreeSet::new() };
    let strips = if style == Style::Signed { tags::signed_strips(&doc.pages) } else { BTreeSet::new() };
    let listed = device_tree::listed(doc);
    let alone = if style == Style::Signed { crate::hints::alone(doc) } else { BTreeSet::new() };
    let of_pages: Vec<_> = drawings.into_iter().map(Mutex::new).zip(&doc.pages).zip(&kinds).enumerate().collect();
    let mut sheets: Vec<Option<Sheet>> = of_each(&of_pages, |(k, ((d, page), kind))| {
        let (page, kind) = (*page, *kind);
        let mut drawing = d.lock().unwrap_or_else(PoisonError::into_inner).take()?;
        if *kind != Kind::Circuit {
            drawing.groups = terminals::marks(page);
            drawing.interruptions.clear();
        }
        idle::leave_sheet_frame(page, &mut drawing);
        idle::leave_drives(page, &mut drawing, style);
        let (modules, free) = if *kind == Kind::Circuit {
            tags::spare_contacts(page, &mut drawing);
            let modules = crate::modules::collect(page, &mut drawing);
            (modules, crate::spare::terminals(page, &mut drawing))
        } else {
            <(Vec<_>, Vec<_>)>::default()
        };
        let mut plan = plan(&mut drawing, *kind == Kind::Circuit);
        let mut tags = if *kind == Kind::Circuit {
            let named = tags::with_names(page, &words);
            let page = named.as_ref().unwrap_or(page);
            let signed = tags::with_signs(page, &known);
            let page = signed.as_ref().unwrap_or(page);
            let headed = crate::rows::with_signs(page, &drawing, &strips);
            let page = headed.as_ref().unwrap_or(page);
            let hinted = crate::hints::without(page, &drawing, &alone);
            let page = hinted.as_ref().unwrap_or(page);
            let here = listed.get(k).filter(|_| style == Style::Signed).and_then(|l| Here::of(page, l));
            let told = here.as_ref().and_then(|h| h.with_signs(page));
            let mut tags = crate::spare::beside(page, &mut drawing, &free, |drawing| {
                let mut tags = tags::read(told.as_ref().unwrap_or(page), drawing, style);
                if let Some(here) = &here {
                    here.complete(page, drawing, &mut tags);
                }
                tags
            });
            for (g, name) in modules {
                let t = tags.entry(g).or_default();
                if t.tag.is_empty() {
                    t.tag = name.tag;
                    t.block = name.block;
                }
            }
            tags
        } else {
            tags::read_marks(page, &drawing)
        };
        if *kind == Kind::Circuit {
            idle::uncouple(&mut drawing, &mut plan, &mut tags);
            idle::leave_rings(page, &drawing, &mut plan, &mut tags);
        }
        Some(Sheet { drawing, plan, tags, free })
    });
    if style == Style::Signed {
        let mut shown: Vec<_> = sheets.iter_mut().zip(&kinds).map(|(s, k)| s.as_mut().filter(|_| *k == Kind::Circuit).map(|s| (&s.drawing, &mut s.tags))).collect();
        crate::plants::assign(doc, &mut shown);
        crate::nested::assign(doc, &mut shown);
    }
    let contacts: Vec<BTreeSet<String>> = sheets.iter().map(|s| s.as_ref().map_or_else(BTreeSet::new, |s| tags::contact_names(&s.drawing, &s.tags))).collect();
    let mut shown: BTreeMap<&str, usize> = BTreeMap::new();
    for name in contacts.iter().flatten() {
        *shown.entry(name).or_default() += 1;
    }
    for ((s, page), own) in sheets.iter_mut().zip(&doc.pages).zip(&contacts).zip(&kinds).filter(|p| *p.1 == Kind::Circuit).map(|p| p.0) {
        let Some(s) = s else { continue };
        let elsewhere = |name: &str| shown.get(name).is_some_and(|n| *n > usize::from(own.contains(name)));
        tags::coils_of_contacts(page, &s.drawing, style, &elsewhere, &mut s.tags);
    }
    for ((s, page), kind) in sheets.iter_mut().zip(&doc.pages).zip(&kinds) {
        let Some(s) = s else { continue };
        if tags::without_names(page, &mut s.drawing, &s.tags) {
            s.plan.runs = plan(&mut s.drawing, *kind == Kind::Circuit).runs;
        }
    }
    free_give_way(&mut sheets);
    clear_conflicts(&mut sheets, &joined.names, &mut report);
    let mut pages: Vec<questions::OfPage> = sheets.iter().zip(&doc.pages).zip(&kinds).map(|((s, page), kind)| match s {
        Some(s) if *kind == Kind::Circuit => questions::of_page(page, &s.drawing, &s.plan, &s.tags, style),
        Some(s) => questions::OfPage { maybe: s.drawing.maybe.first().map(|at| (*at, s.drawing.maybe.len())), ..questions::OfPage::default() },
        None => questions::OfPage::default(),
    }).collect();
    for [(page, index), (other, _)] in &joined.by_name {
        let at = sheets[*page].as_ref().and_then(|s| s.drawing.interruptions.get(*index)).map(|i| i.at);
        pages[*page].by_name.extend(at.zip(joined.names.get(&(*page, *index))).map(|(at, name)| (at, name.clone(), *other)));
    }
    let doubts = Doubts { pages, ends: joined.open, bundles: joined.bundles, nameless: joined.nameless };

    let mut src = Source { name: name.into(), format: "pdf".into(), ..Source::default() };
    let mut descriptions: HashMap<usize, &str> = HashMap::new();
    for b in doc.bookmarks.iter().filter(|b| !b.title.trim().is_empty()) {
        if let Some(p) = b.page {
            descriptions.entry(p).or_insert(b.title.trim());
        }
    }
    let mut symbols = Symbols::default();
    for (s, (g, t)) in sheets.iter().flatten().flat_map(|s| s.tags.iter().map(move |t| (s, t))) {
        if s.plan.symbols[*g] {
            symbols.devices.add(t);
        }
    }
    let circuits = sheets.iter().zip(&doc.pages).zip(&kinds).filter(|s| *s.1 == Kind::Circuit).filter_map(|((s, page), _)| Some((s.as_ref()?, page)));
    let tagged: Vec<_> = circuits.flat_map(|(s, page)| s.tags.iter().filter(move |t| s.plan.symbols[*t.0]).map(move |(g, t)| (page, &s.drawing.groups[*g], t))).collect();
    symbols.devices.add_drawn(&tagged);
    for (k, page) in doc.pages.iter().enumerate() {
        let title = &titles[k];
        let frame = format!("PDF {} × {} mm", round_to(page.width, 1), round_to(page.height, 1));
        src.frames.entry(frame.clone()).or_insert_with(|| Frame { name: frame.clone(), width: page.width, height: page.height, ..Frame::default() });
        let mut out = model::Page { name: report.names[k].clone(), title: descriptions.get(&k).map_or(title.title.clone(), |d| d.to_string()), frame, ..model::Page::default() };
        if out.name == title.number {
            (out.function, out.location) = (title.function.clone(), title.place.clone());
        } else if !title.number.is_empty() {
            out.source.insert("pdf.sheet".into(), json!(title.number));
        }
        out.source.insert("pdf.page".into(), json!((k + 1).to_string()));
        for (key, value) in [("page.created_by", &title.author), ("page.created", &title.date)] {
            if !value.is_empty() {
                out.title_block.insert(key.into(), value.clone());
            }
        }
        if !title.file.is_empty() {
            out.source.insert("pdf.file".into(), json!(title.file));
        }
        let mut taken = match &sheets[k] {
            Some(s) => {
                findings(k, s, kinds[k], &mut report);
                electrical(k, page, s, &joined.names, &mut symbols, &mut out, &mut report)
            }
            None => {
                report.add(LossKind::GraphicOnly, "scanned page, taken over as a picture", 1, k);
                Taken::default()
            }
        };
        src.connections.append(&mut taken.connections);
        out.kind = json!(if kinds[k] == Kind::Circuit || !out.placements.is_empty() { "Schematic" } else { "Graphic" });
        out.shapes = page.paths.iter().enumerate().filter(|p| !taken.paths.contains(&p.0)).flat_map(|p| graphics::shapes(p.1)).collect();
        let mut texts: Vec<_> = page.texts.iter().enumerate().filter(|(i, t)| !t.hidden && !taken.texts.contains(i)).map(|(_, t)| (t, graphics::text(t))).collect();
        report.add(LossKind::Missing, "web link without a text", graphics::links(&page.links, &mut texts), k);
        report.add(LossKind::Missing, "link to another page", page.links.iter().filter(|l| l.page.is_some()).count(), k);
        report.add(LossKind::Missing, "link to another file", page.links.iter().filter(|l| l.uri.starts_with("file:")).count(), k);
        report.add(LossKind::Ambiguous, "text whose characters the file does not name for sure", texts.iter().filter(|t| !t.0.sure).count(), k);
        report.add(LossKind::Missing, "hidden text", page.texts.iter().filter(|t| t.hidden).count(), k);
        out.texts = texts.into_iter().map(|t| t.1).collect();
        for (i, p) in page.pictures.iter().enumerate() {
            if p.data.is_empty() {
                report.add(LossKind::Missing, "picture that cannot be read", 1, k);
                continue;
            }
            let (image, crooked) = graphics::image(p, format!("{}-{}", k + 1, i + 1));
            report.add(LossKind::Different, "turned or skewed picture, taken over upright", usize::from(crooked), k);
            out.images.push(image);
        }
        src.pages.push(out);
    }
    src.definitions = symbols.definitions;
    lead_with_coils(&mut src);
    for (doubt, page) in joined.doubts {
        report.add(LossKind::Ambiguous, match doubt {
            Reference::Target => "cross-reference to a sheet that is not found or not clear",
            Reference::Several => "cross-reference with several possible other ends, not connected",
            Reference::Link => "cross-reference and link of the file lead to different places, not connected",
            Reference::SameName => "interruption without a reference, though just one other one has its name; not connected",
            Reference::ByName => "arrows joined because both have this name and no other one in the plan does",
            Reference::NameOnly => "arrow with the name of its conductor alone, without just one other that fits; not connected",
        }, 1, page);
    }
    src.losses.extend(doc.lost.iter().map(|n| Loss { kind: LossKind::Missing, text: "page missing, as the file is damaged or incomplete".into(), count: 1, place: n.to_string() }));
    for n in &doc.notes {
        let kind = match n.kind {
            NoteKind::Missing => LossKind::Missing,
            NoteKind::GraphicOnly => LossKind::GraphicOnly,
            NoteKind::Different => LossKind::Different,
            NoteKind::Info => LossKind::Note,
        };
        src.losses.push(Loss { kind, text: n.text.clone(), count: n.count, place: n.page.map(|p| report.names[p].clone()).unwrap_or_default() });
    }
    src.losses.extend(report.losses);
    src.losses.extend(dropped(&sheets, &report.names));
    if !doc.attachments.is_empty() {
        src.losses.push(Loss { kind: LossKind::Missing, text: "attached file".into(), count: doc.attachments.len(), place: String::new() });
    }
    if let Some(t) = doc.info.get("Title").map(|t| t.trim()).filter(|t| !t.is_empty()) {
        src.info.insert("project.description".into(), t.into());
    }
    // The sizes of its texts are heights of the capitals.
    src.info.insert(openecraft_core::model::ISO_TEXT_HEIGHTS.into(), "true".into());
    // The pages draw their title block themselves.
    src.forms = json!({ "title_blocks": [{ "name": NO_TITLE_BLOCK, "items": [] }], "default_title_block": NO_TITLE_BLOCK });
    forms::share(&mut src);
    (src, doubts)
}

#[cfg(test)]
mod tests;
