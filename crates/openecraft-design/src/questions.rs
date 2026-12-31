//! Answers to what an import could not tell ([`Question`]): what a symbol is, the tag of a device, the number of a
//! wire, whether conductors are joined and where a line goes on. An answer changes what was asked and nothing else: the
//! nets before and after are compared, and one that would connect or separate anything besides is refused. An assistant
//! may propose an answer ([`suggest`]); that changes nothing until a person answers with it.

use crate::conndef;
use crate::functions::{self, FnCategory, FunctionDef};
use crate::geom::{p, P};
use crate::model::released::Refusal;
use crate::model::review::{Comment, Question, QuestionKind, Status, Suggestion};
use crate::model::{Junction, JunctionKind, Page, Project, SymbolInst, Wire};
use crate::netlist::{junctions, Netlist};
use crate::ops::check_tag_in;
use crate::placement_ops::{retag, set_main};
use crate::placements::{draws_main, main_candidates};
use crate::potentials::short_between;
use crate::properties::find_symbol;
use crate::strips::check_strip_change;
use crate::structure::complete_at;
use crate::symbols::{self, ContactKind, Func, PlcPoint, DEVICE_BOX};
use crate::wirenum;
use openecraft_i18n::{tr, tr_fmt};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

/// The answer that joins the points of a [`QuestionKind::Connection`].
pub const JOINED: &str = "joined";
/// The answer that leaves them as they are.
pub const NOT_JOINED: &str = "not_joined";

/// The answer that joins all ends of a [`QuestionKind::Continuation`].
pub const ALL: &str = "all";

/// How far beside a place its conductor may lie, in mm: an import asks about lines up to 0.15 mm apart.
const NEAR: f32 = 0.16;

/// The functions asked for most, in this order, before all others.
const FREQUENT: [&str; 21] = [
    "fn.terminal", "fn.coil", "fn.no", "fn.nc", "fn.co", "fn.main3", "fn.motor3", "fn.cb1", "fn.cb3", "fn.motor_protection", "fn.fuse", "fn.lamp", "fn.pb_no", "fn.pb_nc", "fn.selector", "fn.proximity", "fn.valve_coil", "fn.psu",
    "fn.plc_di", "fn.plc_do", "fn.black_box",
];

/// What an answer did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Answered {
    pub kind: QuestionKind,
    /// The placements, connections or ends it holds for.
    pub places: usize,
    /// What else it brought about, as sentences for the user.
    pub notes: Vec<String>,
    /// Further questions it settled.
    pub also: Vec<u64>,
}

/// The questions that wait for an answer, in the order they were asked.
pub fn open(prj: &Project) -> impl Iterator<Item = (&Comment, &Question)> {
    prj.review.live_comments().filter(|c| !c.status.is_done()).filter_map(|c| Some((c, c.question.as_ref()?)))
}

/// The functions a symbol can be said to have: those asked for most first, then the others by their category.
pub fn offered() -> Vec<&'static FunctionDef> {
    let fits = |d: &&FunctionDef| match d.category {
        FnCategory::Potentials | FnCategory::Process => false,
        FnCategory::Fluid => d.key == "fn.valve_coil",
        _ => !matches!(d.key.as_str(), "fn.instrument" | "fn.installation_device"),
    };
    let others = functions::builtin().iter().filter(|d| !FREQUENT.contains(&d.key.as_str()));
    FREQUENT.iter().filter_map(|key| functions::builtin_def(key)).chain(others).filter(fits).collect()
}

/// The answers a question offers: those found in the drawing, the two of a connection, the ids of the ends a line may go
/// on at and, of several, [`ALL`], of a bundle each pair of ends as `12=34`, of which an answer may name several apart by
/// spaces. None for a symbol, which takes every function [`offered`]; a tag and a number take any other text too.
pub fn choices(q: &Question) -> Vec<String> {
    match q.kind {
        QuestionKind::Symbol => Vec::new(),
        QuestionKind::Tag | QuestionKind::Number => q.choices.clone(),
        QuestionKind::Connection => vec![JOINED.into(), NOT_JOINED.into()],
        QuestionKind::Continuation => {
            let ends = q.items.iter().skip(1).map(u64::to_string);
            ends.chain((q.items.len() > 2).then(|| ALL.to_string())).collect()
        }
        QuestionKind::Bundle => {
            let (asked, others) = sides(q);
            asked.iter().flat_map(|a| others.iter().map(move |b| format!("{a}={b}"))).collect()
        }
    }
}

/// The ends of a [`QuestionKind::Bundle`] that are asked about, and those they may go on at.
pub fn sides(q: &Question) -> (&[u64], &[u64]) {
    q.items.split_at(q.asked.min(q.items.len()))
}

/// The answers that can be suggested for a question: its [`choices`], for a symbol the keys of the functions
/// [`offered`]. A tag or a number that does not stand in the drawing is typed by a person, never suggested; nor is which
/// end of a bundle goes on at which, as the drawing does not show it.
pub fn suggestible(q: &Question) -> Vec<String> {
    match q.kind {
        QuestionKind::Symbol => offered().iter().map(|d| d.key.clone()).collect(),
        QuestionKind::Bundle => Vec::new(),
        _ => choices(q),
    }
}

/// Notes what an assistant proposes as the answer to the question of the comment `id`. Nothing else changes: the
/// question stays open until a person accepts the suggestion or answers otherwise. An answer the question does not
/// offer is refused.
pub fn suggest(prj: &mut Project, id: u64, suggestion: Suggestion) -> Result<(), String> {
    let q = asked(prj, id)?.question.clone().unwrap_or_default();
    let answer = suggestion.answer.trim().to_string();
    if !suggestible(&q).contains(&answer) {
        return Err(tr_fmt!("The question does not offer the answer {}", answer));
    }
    let one_line = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let noted = Suggestion { answer, reason: one_line(&suggestion.reason), by: one_line(&suggestion.by) };
    if let Some(c) = prj.review.comments.iter_mut().find(|c| c.id == id && !c.deleted) {
        if let Some(q) = c.question.as_mut().filter(|q| q.suggestion.as_ref() != Some(&noted)) {
            q.suggestion = Some(noted);
            c.rev += 1;
        }
    }
    Ok(())
}

/// How many places an answer to `q` settles: all placements of its symbols, else its items or points.
pub fn places(prj: &Project, q: &Question) -> usize {
    match q.kind {
        QuestionKind::Symbol => {
            let keys = symbol_keys(prj, q);
            prj.pages.iter().flat_map(|pg| pg.symbols.iter()).filter(|s| keys.contains(s.library_key())).count()
        }
        QuestionKind::Tag | QuestionKind::Number => q.items.len().max(1),
        QuestionKind::Continuation => q.items.len().max(1),
        QuestionKind::Bundle => {
            let (asked, others) = sides(q);
            (2 * asked.len().min(others.len())).max(1)
        }
        QuestionKind::Connection => 1,
    }
}

/// Answers the question of the comment `id` and resolves it. Refused, it changes nothing.
pub fn answer(prj: &mut Project, id: u64, text: &str) -> Result<Answered, String> {
    let c = asked(prj, id)?.clone();
    let before = prj.clone();
    let done = settle(prj, &before, &c, text.trim());
    if done.is_err() {
        *prj = before;
    }
    done
}

/// Closes the question of the comment `id` without an answer: the drawing stays as it is.
pub fn dismiss(prj: &mut Project, id: u64) -> Result<(), String> {
    asked(prj, id)?;
    close(prj, id, Status::Rejected);
    Ok(())
}

fn asked(prj: &Project, id: u64) -> Result<&Comment, String> {
    let c = prj.review.live_comments().find(|c| c.id == id).ok_or_else(|| tr_fmt!("No comment with id {}", id))?;
    if c.question.is_none() {
        return Err(tr_fmt!("Comment {} asks no question of an import", id));
    }
    if c.status.is_done() {
        return Err(tr("The question is answered or dismissed already").into());
    }
    Ok(c)
}

fn close(prj: &mut Project, id: u64, status: Status) {
    if let Some(c) = prj.review.comments.iter_mut().find(|c| c.id == id && !c.deleted) {
        c.status = status;
        c.rev += 1;
    }
}

fn gone() -> String {
    tr("What the question is about is not in the project any more").into()
}

fn settle(prj: &mut Project, before: &Project, c: &Comment, text: &str) -> Result<Answered, String> {
    let q = c.question.clone().unwrap_or_default();
    if text.is_empty() {
        return Err(tr("The answer is empty").into());
    }
    let mut out = Answered { kind: q.kind, ..Default::default() };
    let joins = match q.kind {
        QuestionKind::Symbol => symbol(prj, &q, text, &mut out)?,
        QuestionKind::Tag => tag(prj, &q, text, &mut out)?,
        QuestionKind::Number => number(prj, c, &q, text, &mut out)?,
        QuestionKind::Connection => connection(prj, c, &q, text, &mut out)?,
        QuestionKind::Continuation => continuation(prj, c.id, &q, text, &mut out)?,
        QuestionKind::Bundle => bundle(prj, c.id, &q, text, &mut out)?,
    };
    untouched_released(before, prj)?;
    if let Some(joins) = joins {
        joins.check(before, prj)?;
    }
    for id in std::iter::once(c.id).chain(out.also.iter().copied()) {
        close(prj, id, Status::Resolved);
    }
    Ok(out)
}

/// Refuses an answer that changed a released page.
fn untouched_released(before: &Project, prj: &Project) -> Result<(), String> {
    let pages = before.pages.as_arcs().iter().zip(prj.pages.as_arcs());
    let changed: Vec<u64> = pages.filter(|(a, b)| a.locked && !Arc::ptr_eq(a, b) && a != b).map(|(a, _)| a.id).collect();
    refuse_released(prj, changed)
}

fn refuse_released(prj: &Project, pages: impl IntoIterator<Item = u64>) -> Result<(), String> {
    let refusal = Refusal::of(prj, pages);
    if refusal.is_empty() { Ok(()) } else { Err(refusal.refuse()) }
}

// ------------------------------------------------------------------ nets

/// A wire or a connection point (symbol, index), which are on a net.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Node {
    Wire(u64),
    Point(u64, usize),
}

/// What an answer may connect.
#[derive(Default)]
struct Joins {
    /// Joined for good.
    all: Vec<(Node, Node)>,
    /// Joined inside a terminal, which keeps its sides apart as connections.
    inside: Vec<(Node, Node)>,
    /// Points joined so far that a terminal keeps apart as connections.
    parts: bool,
}

/// The nets by number and the net of each node.
struct Nets {
    list: Netlist,
    of: BTreeMap<Node, usize>,
}

impl Nets {
    fn of(prj: &Project, bridged: bool) -> Nets {
        let list = Netlist::build(prj, bridged);
        let wires = list.wire_net.iter().map(|(id, net)| (Node::Wire(*id), *net));
        let of = wires.chain(list.connection_point_net.iter().map(|((id, i), net)| (Node::Point(*id, *i), *net))).collect();
        Nets { list, of }
    }
}

impl Joins {
    /// Refuses the change from `before` to `after` when it connects anything but these or separates anything.
    fn check(&self, before: &Project, after: &Project) -> Result<(), String> {
        for bridged in [false, true] {
            let (old, new) = (Nets::of(before, bridged), Nets::of(after, bridged));
            let inside: &[(Node, Node)] = if bridged { &self.inside } else { &[] };
            let joins: Vec<(Node, Node)> = self.all.iter().chain(inside).copied().collect();
            self.compare(&old, &new, &joins, self.parts && !bridged)?;
            let shorts = |prj: &Project, nets: &Nets| -> BTreeSet<(String, String)> {
                nets.list.nets.iter().filter_map(|n| short_between(prj, n)).map(|(a, b)| (a.to_string(), b.to_string())).collect()
            };
            let had = shorts(before, &old);
            if let Some((a, b)) = shorts(after, &new).into_iter().find(|s| !had.contains(s)) {
                return Err(tr_fmt!("The answer would connect the potentials {} and {}", a, b));
            }
        }
        Ok(())
    }

    fn compare(&self, old: &Nets, new: &Nets, joins: &[(Node, Node)], parts: bool) -> Result<(), String> {
        // Each net of before, and each node that was on none, is a group; the joins make groups one.
        let mut group: BTreeMap<Node, usize> = old.of.clone();
        let mut next = old.list.nets.len();
        for node in new.of.keys().filter(|n| matches!(n, Node::Point(..))) {
            group.entry(*node).or_insert_with(|| {
                next += 1;
                next - 1
            });
        }
        let mut into: Vec<usize> = (0..next).collect();
        for (a, b) in joins {
            if let (Some(&a), Some(&b)) = (group.get(a), group.get(b)) {
                let (a, b) = (into[a], into[b]);
                into.iter_mut().filter(|g| **g == b).for_each(|g| *g = a);
            }
            // A page that is not analysed has no nets: what a symbol joins inside is not seen there.
            let seen = new.of.contains_key(a) || !self.all.contains(&(*a, *b));
            if !seen || new.of.get(a) != new.of.get(b) {
                return Err(tr("The points cannot be joined there").into());
            }
        }
        let (mut holds, mut went): (HashMap<usize, usize>, HashMap<usize, usize>) = Default::default();
        for (node, net) in &new.of {
            let Some(&g) = group.get(node) else { continue };
            if *holds.entry(*net).or_insert(into[g]) != into[g] {
                return Err(tr("The answer would connect more than was asked for, for example connection points of one name in different nets").into());
            }
            if !parts && old.of.contains_key(node) && *went.entry(g).or_insert(*net) != *net {
                return Err(tr("The answer would separate what is connected").into());
            }
        }
        Ok(())
    }
}

// ------------------------------------------------------------------ symbol

/// What the symbol of a function is.
struct Role {
    func: Func,
    plc_point: Option<PlcPoint>,
    /// It carries the potential on between its connection points.
    passes: bool,
}

fn role(def: &FunctionDef) -> Role {
    use ContactKind as C;
    let contact = [C::No, C::Nc, C::Changeover, C::MainNo, C::NoOnDelay, C::NcOnDelay, C::NoOffDelay, C::NcOffDelay].into_iter().find(|c| c.function() == def.kind);
    let shown = symbols::builtin(&def.symbol);
    let func = match (contact, shown) {
        (Some(contact), _) => Func::Aux(contact),
        (None, Some(shown)) => shown.func,
        (None, None) => Func::Main { mirror: false },
    };
    Role { func, plc_point: shown.and_then(|s| s.plc_point), passes: func.is_feedthrough() && shown.is_some_and(|s| !s.bridges.is_empty()) }
}

/// The function definition an answer names: by its key, also without `fn.`, or by its name.
fn function_named(text: &str) -> Option<&'static FunctionDef> {
    let (low, all) = (text.to_lowercase(), offered());
    let by_key = all.iter().find(|d| d.key == low || d.key.strip_prefix("fn.") == Some(low.as_str()));
    by_key.or_else(|| all.iter().find(|d| d.title().to_lowercase() == low)).copied()
}

/// The library keys of the symbols asked about.
fn symbol_keys(prj: &Project, q: &Question) -> BTreeSet<String> {
    q.items.iter().filter_map(|id| find_symbol(prj, *id)).map(|(_, s)| s.library_key().to_string()).collect()
}

/// Gives the symbol asked about its function, for all its placements: its connection points, wires and graphics stay.
fn symbol(prj: &mut Project, q: &Question, text: &str, out: &mut Answered) -> Result<Option<Joins>, String> {
    let def = function_named(text).ok_or_else(|| tr_fmt!("Unknown function definition: {}", text))?;
    let role = role(def);
    let keys = symbol_keys(prj, q);
    if keys.is_empty() {
        return Err(gone());
    }
    let placed: Vec<(usize, usize, u64)> =
        prj.pages.iter().enumerate().flat_map(|(pi, pg)| pg.symbols.iter().enumerate().filter(|(_, s)| keys.contains(s.library_key())).map(move |(si, s)| (pi, si, s.id))).collect();
    // Their pages show another function, also where no item of the page changes.
    refuse_released(prj, placed.iter().map(|at| prj.pages[at.0].id))?;
    let mut joins = Joins::default();
    let mut bridged: BTreeSet<&str> = BTreeSet::new();
    for key in &keys {
        prj.refuse_shadowed("symbol", key)?;
        let shape = prj.symbols.iter_mut().find(|u| u.key == *key).ok_or_else(|| tr_fmt!("Unknown user symbol: {}", key))?;
        if !shape.bridges.is_empty() {
            // Only a terminal or a plug joins its points inside; as anything else it would short them.
            if !role.func.is_feedthrough() {
                return Err(tr("The connection points of the symbol are joined inside, as those of a terminal are: no other function fits").into());
            }
            joins.parts |= !shape.func.is_feedthrough();
        } else if role.passes && shape.pins.len() == 2 {
            shape.bridges = vec![(0, 1)];
            bridged.insert(key);
        } else if role.passes && shape.pins.len() > 2 {
            out.notes.push(tr_fmt!("The symbol has {} connection points: which of them it joins is not known, so it joins none", shape.pins.len()));
        }
        shape.func = role.func;
        shape.plc_point = role.plc_point;
        shape.function_kind = Some(def.kind).filter(|kind| *kind != openecraft_parts::FnKind::Generic);
        if shape.letter.is_empty() {
            shape.letter = def.letter.clone();
        }
    }
    for &(pi, si, id) in &placed {
        let s = &prj.pages[pi].symbols[si];
        if bridged.contains(s.library_key()) {
            joins.inside.push((Node::Point(id, 0), Node::Point(id, 1)));
        }
        if !s.is_placement() {
            functions::assign(prj, id, &def.key)?;
        }
    }
    if !joins.inside.is_empty() {
        out.notes.push(tr("The two connection points of the symbol now carry the same potential; they stay separate connections").into());
    }
    main_functions(prj, &placed.iter().map(|at| at.2).collect(), out)?;
    out.places = placed.len();
    Ok(Some(joins))
}

/// Whether the symbol shows the contacts of its device: a coil.
fn is_coil(prj: &Project, id: u64) -> bool {
    find_symbol(prj, id).and_then(|(_, s)| prj.symbol(&s.sym)).is_some_and(|d| d.func == Func::Main { mirror: true })
}

/// Each device of the symbols `changed` gets one main function: the one it has, but a coil before any other that is no
/// device box.
fn main_functions(prj: &mut Project, changed: &BTreeSet<u64>, out: &mut Answered) -> Result<(), String> {
    let mut tags: BTreeSet<String> = BTreeSet::new();
    let at: Vec<(usize, usize)> = prj.pages.iter().enumerate().flat_map(|(pi, pg)| pg.symbols.iter().enumerate().filter(|(_, s)| changed.contains(&s.id)).map(move |(si, _)| (pi, si))).collect();
    for (pi, si) in at {
        let s = &prj.pages[pi].symbols[si];
        if !s.tag.is_empty() {
            tags.insert(s.tag.clone());
        }
        if s.auxiliary {
            prj.pages[pi].symbols[si].auxiliary = false;
        }
    }
    for tag in tags {
        let mains = main_candidates(prj, &tag);
        let Some(&first) = mains.first() else { continue };
        let old = mains.iter().copied().find(|id| !changed.contains(id));
        let coil = mains.iter().copied().find(|id| is_coil(prj, *id));
        let boxed = |id: u64| find_symbol(prj, id).is_some_and(|(_, s)| s.library_key() == DEVICE_BOX);
        let main = match (old, coil) {
            (Some(old), Some(coil)) if !is_coil(prj, old) && !boxed(old) => coil,
            (Some(old), _) => old,
            (None, coil) => coil.unwrap_or(first),
        };
        let Some((_, s)) = find_symbol(prj, main) else { continue };
        if !draws_main(prj, s) || (mains.len() == 1 && !s.auxiliary) {
            continue;
        }
        set_main(prj, main)?;
        if old.is_some_and(|old| old != main) {
            out.notes.push(tr_fmt!("{}: the coil is the main function now, the symbol that was it an auxiliary one", tag));
        }
    }
    Ok(())
}

// ------------------------------------------------------------------ tag and number

/// Gives the symbols asked about the device tag `text`, completed by the structure at their place.
fn tag(prj: &mut Project, q: &Question, text: &str, out: &mut Answered) -> Result<Option<Joins>, String> {
    check_tag_in(&prj.structures.notation, text)?;
    let mut changed = BTreeSet::new();
    for &id in &q.items {
        let Some((page, s)) = find_symbol(prj, id) else { continue };
        let func = prj.symbol(&s.sym).map(|d| d.func);
        if s.is_cable_symbol() || !func.is_some_and(Func::has_tag) {
            return Err(tr_fmt!("Symbol {} belongs to no device: it is no placement of a function", id));
        }
        let new = complete_at(&prj.pages[page], s.pos, text);
        if func == Some(Func::Terminal) {
            let at = prj.pages[page].symbols.iter().position(|s| s.id == id).ok_or_else(gone)?;
            check_strip_change(prj, page, at, &new)?;
        }
        retag(prj, id, &new)?;
        changed.insert(id);
    }
    if changed.is_empty() {
        return Err(gone());
    }
    out.places = changed.len();
    main_functions(prj, &changed, out)?;
    Ok(Some(Joins::default()))
}

/// Gives the connections of the wires asked about the number `text`, as one set by hand.
fn number(prj: &mut Project, c: &Comment, q: &Question, text: &str, out: &mut Answered) -> Result<Option<Joins>, String> {
    let mut wires = q.items.clone();
    if wires.is_empty() {
        let page = prj.pages.iter().find(|pg| pg.id == c.page).ok_or_else(gone)?;
        wires.extend(conndef::wire_at(page, q.points.first().copied().unwrap_or(c.pos)).map(|w| w.id));
    }
    let open = Netlist::build(prj, false);
    let mut done: BTreeSet<(usize, u64)> = BTreeSet::new();
    for id in wires {
        let Some(unit) = wirenum::unit_of_wire(prj, &open, id) else { continue };
        if unit.wires.iter().any(|w| done.contains(w)) {
            continue;
        }
        conndef::set_number(prj, &unit.wires, text, true);
        done.extend(unit.wires);
        out.places += 1;
    }
    if done.is_empty() {
        return Err(gone());
    }
    Ok(Some(Joins::default()))
}

// ------------------------------------------------------------------ connection

/// The connection points on a page that nets have: their symbol, index and place.
fn pins(prj: &Project, page: &Page) -> Vec<(Node, P)> {
    let mut out = Vec::new();
    for s in &page.symbols {
        let Some(def) = prj.symbol(&s.sym) else { continue };
        if !matches!(s.func(&def), Func::Overview | Func::Graphic) {
            out.extend((0..def.pins.len()).map(|i| (Node::Point(s.id, i), def.pin_world(i, s.pos, s.rot, s.mirror))));
        }
    }
    out
}

/// The place on the page meant by `q`: itself where a conductor is, else a connection point or the end of a wire beside
/// it, else a wire running there.
fn place_at(prj: &Project, page: &Page, q: P) -> Option<P> {
    if !nodes_at(prj, page, q).is_empty() {
        return Some(q);
    }
    let ends = page.wires.iter().flat_map(|w| [w.a, w.b]).chain(pins(prj, page).into_iter().map(|pin| pin.1));
    if let Some(end) = ends.filter(|end| end.dist(q) <= NEAR).min_by(|a, b| a.dist(q).total_cmp(&b.dist(q))) {
        return Some(end);
    }
    let beside = |w: &Wire| foot(w, q).filter(|at| at.dist(q) <= NEAR);
    page.wires.iter().filter_map(beside).min_by(|a, b| a.dist(q).total_cmp(&b.dist(q)))
}

/// The point of the wire that is nearest to `q`; none for a wire without a length.
fn foot(w: &Wire, q: P) -> Option<P> {
    let (ab, aq) = (w.b - w.a, q - w.a);
    let length = ab.x * ab.x + ab.y * ab.y;
    let share = ((aq.x * ab.x + aq.y * ab.y) / length).clamp(0.0, 1.0);
    (length > 0.0).then(|| p(w.a.x + ab.x * share, w.a.y + ab.y * share))
}

/// The wires and connection points at a place.
fn nodes_at(prj: &Project, page: &Page, at: P) -> Vec<Node> {
    let wires = page.wires.iter().filter(|w| junctions::touches(w, at)).map(|w| Node::Wire(w.id));
    wires.chain(pins(prj, page).into_iter().filter(|pin| pin.1.same(at)).map(|pin| pin.0)).collect()
}

/// Joins the conductors at the points asked about, or leaves them.
fn connection(prj: &mut Project, c: &Comment, q: &Question, text: &str, out: &mut Answered) -> Result<Option<Joins>, String> {
    out.places = 1;
    match text.to_lowercase().replace([' ', '-'], "_").as_str() {
        JOINED => {}
        NOT_JOINED => return Ok(None),
        _ => return Err(tr_fmt!("{} is no answer to this question: joined or not_joined", text)),
    }
    let page = prj.pages.iter().position(|pg| pg.id == c.page).ok_or_else(gone)?;
    let mut places: Vec<P> = Vec::new();
    for &q in &q.points {
        let at = place_at(prj, &prj.pages[page], q).ok_or_else(gone)?;
        if !places.iter().any(|p| p.same(at)) {
            places.push(at);
        }
    }
    // Lines a little apart: those asked about that none of the points is on.
    for id in &q.items {
        let Some(w) = prj.pages[page].wires.iter().find(|w| w.id == *id) else { return Err(gone()) };
        if !places.iter().any(|at| junctions::touches(w, *at)) {
            places.push(foot(w, c.pos).filter(|at| at.dist(c.pos) <= 2.0 * NEAR).ok_or_else(gone)?);
        }
    }
    let there = |prj: &Project, places: &[P]| -> Vec<Node> {
        let all: BTreeSet<Node> = places.iter().flat_map(|at| nodes_at(prj, &prj.pages[page], *at)).collect();
        all.into_iter().collect()
    };
    // The points tell nothing of what else is at the place of the question.
    if there(prj, &places).len() < 2 {
        if let Some(at) = place_at(prj, &prj.pages[page], c.pos).filter(|at| !places.iter().any(|p| p.same(*at))) {
            places.push(at);
        }
    }
    let nodes = there(prj, &places);
    let Some((&one, rest)) = nodes.split_first().filter(|(_, rest)| !rest.is_empty()) else { return Err(gone()) };
    let joins = Joins { all: rest.iter().map(|other| (one, *other)).collect(), ..Default::default() };
    let nets = Nets::of(prj, false);
    if nets.of.contains_key(&one) && rest.iter().all(|other| nets.of.get(other) == nets.of.get(&one)) {
        return Ok(None);
    }
    // Another wire can lead through the place by now: nothing was asked about it.
    let asked: BTreeSet<usize> = q.items.iter().filter_map(|id| nets.of.get(&Node::Wire(*id)).copied()).collect();
    if !q.items.is_empty() && nodes.iter().any(|n| matches!(n, Node::Wire(_)) && nets.of.get(n).is_none_or(|net| !asked.contains(net))) {
        return Err(tr("Another wire than those asked about is at the place by now").into());
    }
    // Three and more ends meet in the middle, two are joined straight.
    let hub = if places.len() > 2 { place_at(prj, &prj.pages[page], c.pos).unwrap_or(c.pos) } else { places[0] };
    let explicit_junctions = prj.pages[page].wires.iter().find(|w| places.iter().any(|at| junctions::touches(w, *at))).and_then(|w| w.explicit_junctions);
    for &at in places.iter().filter(|at| !at.same(hub)) {
        let id = prj.new_id();
        prj.pages[page].wires.push(Wire { id, a: hub, b: at, hide_labels: true, explicit_junctions, ..Default::default() });
    }
    for at in places {
        join_at(prj, page, at);
    }
    Ok(Some(joins))
}

/// Joins what meets at `at`: wires running through get a junction there, or end there where a connection point is, which
/// takes no wire in passing.
fn join_at(prj: &mut Project, page: usize, at: P) {
    let pg = &prj.pages[page];
    let through: Vec<u64> = pg.wires.iter().filter(|w| w.contact_inside(at)).map(|w| w.id).collect();
    if through.is_empty() {
        return;
    }
    if pins(prj, pg).iter().any(|pin| pin.1.same(at)) {
        for id in through {
            split(prj, page, id, at);
        }
    } else if !pg.junctions.iter().any(|j| j.pos.same(at)) {
        let shape = junction(pg, at);
        let id = prj.new_id();
        prj.pages[page].junctions.push(Junction { id, dot: true, ..shape });
    }
}

/// The junction that fits the wires at `at`.
fn junction(page: &Page, at: P) -> Junction {
    let arms = junctions::arms(page, at).unwrap_or_default();
    match junctions::stem_of(&arms) {
        Some(dir) => Junction { dir, variant: 3, ..Junction::new(JunctionKind::Tee, at) },
        None if arms.len() == 4 => Junction::new(JunctionKind::Crossing, at),
        None => Junction { pos: at, ..Default::default() },
    }
}

/// Cuts a wire at `at`: the first part keeps its id, cable core and labels, both keep its other properties, the definition
/// points stay at their places.
fn split(prj: &mut Project, page: usize, wire: u64, at: P) {
    let id = prj.new_id();
    let pg = &mut prj.pages[page];
    let Some(w) = pg.wires.iter_mut().find(|w| w.id == wire) else { return };
    let rest = Wire { id, a: at, labels: Vec::new(), cable: String::new(), cable_ref: Default::default(), core: String::new(), core_offset: None, cable_offset: None, ..w.clone() };
    w.b = at;
    pg.wires.push(rest);
    pg.bind_points();
}

// ------------------------------------------------------------------ continuation

const SCOPE: &str = "function.connection_scope";

/// The name and the scope of an interruption point, each "" when it has none.
fn name_of(prj: &Project, id: u64) -> Result<(String, String), String> {
    let (_, end) = find_symbol(prj, id).ok_or_else(gone)?;
    if !prj.symbol(&end.sym).is_some_and(|d| d.func.is_interruption()) {
        return Err(gone());
    }
    Ok((end.label.clone(), end.values.connection_scope().to_string()))
}

/// A name no interruption point has: `base` itself or with a number.
fn free_name(prj: &Project, base: &str) -> String {
    let taken: BTreeSet<&str> = prj.pages.iter().flat_map(|pg| pg.symbols.iter()).map(|s| s.label.as_str()).collect();
    if !base.is_empty() && !taken.contains(base) {
        return base.to_string();
    }
    let first = if base.is_empty() { 1 } else { 2 };
    (first..).map(|n| format!("{base}#{n}")).find(|name| !taken.contains(name.as_str())).unwrap_or_default()
}

/// Gives an interruption point this name in this scope.
fn name_end(prj: &mut Project, id: u64, name: &str, scope: &str) -> Result<(), String> {
    let (page, end) = find_symbol(prj, id).ok_or_else(gone)?;
    if end.label == name && end.values.connection_scope() == scope {
        return Ok(());
    }
    let Some(end) = prj.pages[page].symbols.iter_mut().find(|s| s.id == id) else { return Ok(()) };
    end.label = name.to_string();
    if scope.is_empty() {
        end.values.remove(SCOPE);
    } else {
        end.values.insert(SCOPE.into(), scope.to_string());
    }
    Ok(())
}

/// The questions about nothing but these ends: the answer that joined them settles them too.
fn settled_too(prj: &Project, comment: u64, ends: &[u64]) -> Vec<u64> {
    let about = |q: &Question| matches!(q.kind, QuestionKind::Continuation | QuestionKind::Bundle) && !q.items.is_empty() && q.items.iter().all(|id| ends.contains(id));
    open(prj).filter(|(c, q)| c.id != comment && about(q)).map(|(c, _)| c.id).collect()
}

/// Lets ends of a bundle go on at others, as the pairs of the answer say: each pair gets a name of its own, and an end no
/// pair names stays as it is. No end is in two pairs or goes on already, as different conductors would then be one.
fn bundle(prj: &mut Project, comment: u64, q: &Question, text: &str, out: &mut Answered) -> Result<Option<Joins>, String> {
    let (asked, others) = sides(q);
    let example = choices(q).into_iter().next().unwrap_or_default();
    let mut pairs: Vec<(u64, u64)> = Vec::new();
    for one in text.split([' ', ',', ';']).filter(|one| !one.is_empty()) {
        let id = |s: &str| s.trim_start_matches('#').parse::<u64>().ok();
        let pair = one.split_once('=').and_then(|(a, b)| Some((id(a)?, id(b)?))).filter(|(a, b)| asked.contains(a) && others.contains(b));
        let (a, b) = pair.ok_or_else(|| tr_fmt!("{} is no pair of the ends asked about; name each pair as {}", one, example))?;
        if let Some(twice) = pairs.iter().flat_map(|p| [p.0, p.1]).find(|id| [a, b].contains(id)) {
            return Err(tr_fmt!("The end {} is named twice, but goes on at one other end only", twice));
        }
        pairs.push((a, b));
    }
    if pairs.is_empty() {
        return Err(tr("The answer is empty").into());
    }
    let ends: Vec<u64> = pairs.iter().flat_map(|p| [p.0, p.1]).collect();
    for id in &ends {
        let (name, _) = name_of(prj, *id)?;
        if !name.is_empty() {
            return Err(tr_fmt!("The end {} goes on elsewhere already: {}", id, name));
        }
    }
    for &(a, b) in &pairs {
        let name = free_name(prj, q.choices.first().map_or("", |c| c.trim()));
        name_end(prj, a, &name, "")?;
        name_end(prj, b, &name, "")?;
    }
    out.also = settled_too(prj, comment, &ends);
    out.places = ends.len();
    Ok(Some(Joins { all: pairs.iter().map(|(a, b)| (Node::Point(*a, 0), Node::Point(*b, 0))).collect(), ..Default::default() }))
}

/// Lets the line go on at the interruption point the answer names, or joins all ends asked about: they get one name, as
/// the ends an import is sure of have.
fn continuation(prj: &mut Project, comment: u64, q: &Question, text: &str, out: &mut Answered) -> Result<Option<Joins>, String> {
    let (&own, others) = q.items.split_first().ok_or_else(gone)?;
    let all = text.eq_ignore_ascii_case(ALL);
    let ends: Vec<u64> = if all {
        q.items.iter().copied().filter(|id| find_symbol(prj, *id).is_some()).collect()
    } else {
        let other = text.trim_start_matches('#').parse::<u64>().ok().filter(|id| others.contains(id));
        vec![own, other.ok_or_else(|| tr_fmt!("{} is none of the ends the line may go on at", text))?]
    };
    if ends.len() < 2 || ends[0] != own {
        return Err(gone());
    }
    let named = ends.iter().map(|id| name_of(prj, *id)).collect::<Result<Vec<_>, _>>()?;
    let mut names: Vec<(String, String)> = named.into_iter().filter(|(name, _)| !name.is_empty()).collect();
    names.sort_unstable();
    names.dedup();
    if let ([a, b, ..], false) = (names.as_slice(), all) {
        return Err(tr_fmt!("Both ends go on elsewhere already: {} and {}", a.0, b.0));
    }
    let (name, scope) = names.first().cloned().unwrap_or_else(|| (free_name(prj, q.choices.first().map_or("", |c| c.trim())), String::new()));
    // An end that goes on already stands for all ends of its name: they are joined with it.
    let mut group: BTreeSet<u64> = ends.iter().copied().collect();
    for (old, old_scope) in names.iter().skip(1) {
        let same = |s: &&SymbolInst| s.label == *old && prj.function_of(s).values.connection_scope() == old_scope && prj.symbol(&s.sym).is_some_and(|d| d.func.is_interruption());
        group.extend(prj.pages.iter().flat_map(|pg| pg.symbols.iter()).filter(same).map(|s| s.id));
        out.notes.push(tr_fmt!("The ends named {} are now named {}, as they belong together", old, name));
    }
    for id in group {
        name_end(prj, id, &name, &scope)?;
    }
    out.also = settled_too(prj, comment, &ends);
    out.places = ends.len();
    let joins = ends[1..].iter().map(|id| (Node::Point(own, 0), Node::Point(*id, 0))).collect();
    Ok(Some(Joins { all: joins, ..Default::default() }))
}

#[cfg(test)]
mod tests;
