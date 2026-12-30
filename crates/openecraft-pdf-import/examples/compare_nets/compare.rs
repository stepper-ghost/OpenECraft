//! Which connection points are joined in a project read from a PDF file, against the project it was printed from.
//!
//! Points are matched by their place on the sheet, never by a name the import may have read wrong. A net of `n` points
//! counts as `n - 1` connections; one that falls into `k` parts misses `k - 1` of them, and a net of the import with
//! points of `m` nets of the solution has `m - 1` wrong ones. So a large net does not outweigh all the others.

use openecraft_core::netlist::Netlist;
use openecraft_import::model::{Function, Graphic, Point, Source};
use openecraft_import::union::Union;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

#[cfg(test)]
mod tests;

/// Points of both this close, in millimetres of the PDF, are the same one.
const SAME: f64 = 0.6;
/// Points of one project at one place.
const PLACE: f64 = 0.05;
/// How much of the wires of a page has to lie on lines of the PDF.
const ON_LINES: f64 = 0.8;
/// Shortest line the scale is taken from, and the finest steps of scale and offset.
const LONG: f64 = 8.0;
const SCALE_STEP: f64 = 0.002;
const OFFSET_STEP: f64 = 0.5;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Count {
    pub right: usize,
    pub missing: usize,
    pub wrong: usize,
}

pub type Names = Count;

impl Count {
    fn add(&mut self, o: Count) {
        self.right += o.right;
        self.missing += o.missing;
        self.wrong += o.wrong;
    }

    fn name(&mut self, expected: &str, got: Option<&str>) {
        match got.map(str::trim) {
            None | Some("") => self.missing += 1,
            Some(g) if bare(g) == bare(expected) => self.right += 1,
            Some(_) => self.wrong += 1,
        }
    }
}

/// `-K1` and `K1` name the same device.
fn bare(name: &str) -> &str {
    let name = name.trim();
    name.strip_prefix('-').unwrap_or(name)
}

/// Where a place of the solution is on the pages of the PDF.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    pub scale: f64,
    pub offset: Point,
}

impl Fit {
    fn at(&self, p: Point) -> Point {
        (p.0 * self.scale + self.offset.0, p.1 * self.scale + self.offset.1)
    }
}

pub struct Sheet {
    pub on_lines: f64,
    /// `None`: the page of the PDF shows something else.
    pub count: Option<Count>,
}

#[derive(Default)]
pub struct Totals {
    pub sheets: Count,
    pub plan: Count,
    /// The nets of the tables of the solution against those of its drawing.
    pub table: Count,
    pub points: usize,
    pub found: usize,
    pub wire_only: usize,
    pub unknown: usize,
    /// The wires of the solution, those the import has too, and wires of the import that are none there.
    pub wires: usize,
    pub wires_found: usize,
    pub wires_unknown: usize,
    pub unknown_joined: usize,
    pub tags: Names,
    pub strips: Names,
    pub numbers: Names,
    pub pins: Names,
    pub interruptions: Names,
    pub list: Vec<String>,
}

pub struct Result {
    pub fit: Fit,
    pub pages: Vec<Sheet>,
    totals: Totals,
}

impl std::ops::Deref for Result {
    type Target = Totals;

    fn deref(&self) -> &Totals {
        &self.totals
    }
}

fn dist(a: Point, b: Point) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// A place of a page with the connection points there: the placement and the index of each.
#[derive(Clone)]
struct Spot {
    page: usize,
    at: Point,
    points: Vec<(usize, usize)>,
    /// The net it is in on its sheet alone and in the whole plan.
    sheet: usize,
    plan: usize,
}

/// The drawing alone: without the connections of its tables. `alone`: without what joins sheets.
fn drawn(src: &Source, alone: bool) -> Source {
    let mut out = Source { connections: Vec::new(), same_net: Vec::new(), strips: BTreeMap::new(), net_names: Vec::new(), ..src.clone() };
    for q in out.pages.iter_mut().flat_map(|p| &mut p.placements) {
        // A symbol moved off its place would lose its wires.
        q.movable = false;
        if alone {
            q.tag.clear();
            if src.definitions.get(&q.definition).is_some_and(|d| matches!(d.function, Function::Interruption | Function::Potential)) {
                q.label.clear();
            }
        }
    }
    out
}

/// A wire of a page and its net.
struct Wire {
    page: usize,
    line: Line,
    net: usize,
}

/// The nets of a project as the program joins them.
struct Nets {
    /// By page, placement and index of the point.
    of: HashMap<(usize, usize, usize), usize>,
    wires: Vec<Wire>,
}

fn nets(src: &Source) -> std::result::Result<Nets, String> {
    let project = openecraft_import::output::project(src)?.0;
    let list = Netlist::build(&project, true);
    let mut own = list.nets.len();
    let mut out = HashMap::new();
    for (p, page) in src.pages.iter().enumerate() {
        for (s, q) in page.placements.iter().enumerate() {
            let id = project.pages[p].symbols[s].id;
            for k in 0..src.definitions[&q.definition].pins.len() {
                let net = list.pin_net.get(&(id, k)).or_else(|| list.connection_point_net.get(&(id, k))).copied();
                out.insert((p, s, k), net.unwrap_or_else(|| {
                    own += 1;
                    own
                }));
            }
        }
    }
    let place = |p: openecraft_core::geom::P| (f64::from(p.x), f64::from(p.y));
    let wires = project.pages.iter().enumerate().flat_map(|(p, page)| page.wires.iter().map(move |w| (p, w))).filter_map(|(page, w)| Some(Wire { page, line: (place(w.a), place(w.b)), net: *list.wire_net.get(&w.id)? })).collect();
    Ok(Nets { of: out, wires })
}

/// The connection points, and the wires with their nets on the sheet alone and in the whole plan.
struct Joined {
    spots: Vec<Spot>,
    sheet: Vec<Wire>,
    plan: Vec<Wire>,
}

fn joined(src: &Source) -> std::result::Result<Joined, String> {
    let (Nets { of: sheet, wires: on_sheet }, Nets { of: plan, wires: in_plan }) = (nets(&drawn(src, true))?, nets(&drawn(src, false))?);
    let mut out: Vec<Spot> = Vec::new();
    for (p, page) in src.pages.iter().enumerate() {
        let first = out.len();
        for (s, q) in page.placements.iter().enumerate() {
            for (k, pin) in src.definitions[&q.definition].pins.iter().enumerate() {
                let at = (q.at.0 + pin.at.0, q.at.1 + pin.at.1);
                match out[first..].iter_mut().find(|o| dist(o.at, at) <= PLACE && o.sheet == sheet[&(p, s, k)]) {
                    Some(o) => o.points.push((s, k)),
                    None => out.push(Spot { page: p, at, points: vec![(s, k)], sheet: sheet[&(p, s, k)], plan: plan[&(p, s, k)] }),
                }
            }
        }
    }
    Ok(Joined { spots: out, sheet: on_sheet, plan: in_plan })
}

type Line = (Point, Point);

fn wires(page: &openecraft_import::model::Page) -> Vec<Line> {
    page.wires.iter().flat_map(|w| w.points.windows(2).map(|w| (w[0], w[1]))).collect()
}

/// All lines of a page: wires, shapes and those of the symbols.
fn lines(src: &Source, page: &openecraft_import::model::Page) -> Vec<Line> {
    let mut out = wires(page);
    out.extend(page.shapes.iter().filter(|s| matches!(s.kind.as_str(), "Line" | "Polyline")).flat_map(|s| s.points.windows(2).map(|w| (w[0], w[1]))));
    for q in &page.placements {
        for g in &src.definitions[&q.definition].graphics {
            if let Graphic::Path { points, .. } = g {
                out.extend(points.windows(2).map(|w| ((w[0].0 + q.at.0, w[0].1 + q.at.1), (w[1].0 + q.at.0, w[1].1 + q.at.1))));
            }
        }
    }
    out
}

/// The upright lines, those in one row that touch as one: level or not, the place across, from and to.
fn whole(lines: &[Line]) -> Vec<(bool, f64, f64, f64)> {
    let mut all: Vec<(bool, f64, f64, f64)> = lines.iter().filter_map(|&(a, b)| {
        if (a.1 - b.1).abs() <= PLACE {
            Some((true, a.1, a.0.min(b.0), a.0.max(b.0)))
        } else {
            ((a.0 - b.0).abs() <= PLACE).then(|| (false, a.0, a.1.min(b.1), a.1.max(b.1)))
        }
    }).collect();
    all.sort_by(|a, b| a.0.cmp(&b.0).then(((a.1 / PLACE).round()).total_cmp(&(b.1 / PLACE).round())).then(a.2.total_cmp(&b.2)));
    let mut out: Vec<(bool, f64, f64, f64)> = Vec::new();
    for l in all {
        match out.last_mut().filter(|o| o.0 == l.0 && (o.1 - l.1).abs() <= 2.0 * PLACE && l.2 <= o.3 + 2.0 * PLACE) {
            Some(o) => o.3 = o.3.max(l.3),
            None => out.push(l),
        }
    }
    out
}

/// The most frequent value, in steps of `step`, neighbours counted too.
fn mode(values: impl Iterator<Item = (f64, f64)>, step: f64) -> Option<f64> {
    let mut votes: BTreeMap<i64, f64> = BTreeMap::new();
    for (v, weight) in values {
        let k = (v / step).round() as i64;
        for (k, part) in [(k - 1, 0.5), (k, 1.0), (k + 1, 0.5)] {
            *votes.entry(k).or_default() += part * weight;
        }
    }
    votes.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).map(|v| v.0 as f64 * step)
}

/// How the pages of the solution lie on those of the PDF, from the lengths and places of all upright lines: a print has
/// one scale and one margin.
fn fit(pages: &[(Vec<Line>, Vec<Line>)]) -> Option<Fit> {
    let pairs: Vec<_> = pages.iter().flat_map(|(a, b)| {
        let (a, b) = (whole(a), whole(b));
        let long = |l: &&(bool, f64, f64, f64)| l.3 - l.2 >= LONG;
        a.iter().filter(long).flat_map(|p| b.iter().filter(long).filter(|q| p.0 == q.0).map(|q| (*p, *q))).collect::<Vec<_>>()
    }).collect();
    let scale = mode(pairs.iter().map(|(p, q)| ((q.3 - q.2) / (p.3 - p.2), p.3 - p.2)), SCALE_STEP)?;
    let fits = |p: &(bool, f64, f64, f64), q: &(bool, f64, f64, f64)| ((q.3 - q.2) - scale * (p.3 - p.2)).abs() <= SAME;
    let offset = |level: bool| mode(pairs.iter().filter(|(p, q)| p.0 == level && fits(p, q)).map(|(p, q)| ((q.2 + q.3) / 2.0 - scale * (p.2 + p.3) / 2.0, 1.0)), OFFSET_STEP);
    let mut out = Fit { scale, offset: (offset(true)?, offset(false)?) };
    // The ends of the lines that lie on each other say it exactly.
    for _ in 0..3 {
        let ends = |l: &(bool, f64, f64, f64)| if l.0 { [(l.2, l.1), (l.3, l.1)] } else { [(l.1, l.2), (l.1, l.3)] };
        let on: Vec<(Point, Point)> = pairs.iter().flat_map(|(p, q)| ends(p).into_iter().zip(ends(q))).filter(|(a, b)| dist(out.at(*a), *b) <= 1.0).collect();
        if on.is_empty() {
            return None;
        }
        let n = on.len() as f64;
        let mean = |f: &dyn Fn(&(Point, Point)) -> f64| on.iter().map(f).sum::<f64>() / n;
        let (ax, ay, bx, by) = (mean(&|p| p.0 .0), mean(&|p| p.0 .1), mean(&|p| p.1 .0), mean(&|p| p.1 .1));
        let over: f64 = on.iter().map(|(a, b)| (a.0 - ax) * (b.0 - bx) + (a.1 - ay) * (b.1 - by)).sum();
        let under: f64 = on.iter().map(|(a, _)| (a.0 - ax).powi(2) + (a.1 - ay).powi(2)).sum();
        let scale = if under > 0.0 { over / under } else { out.scale };
        out = Fit { scale, offset: (bx - scale * ax, by - scale * ay) };
    }
    Some(out)
}

fn from_line(p: Point, (a, b): Line) -> f64 {
    let d = (b.0 - a.0, b.1 - a.1);
    let n = d.0 * d.0 + d.1 * d.1;
    let t = if n == 0.0 { 0.0 } else { (((p.0 - a.0) * d.0 + (p.1 - a.1) * d.1) / n).clamp(0.0, 1.0) };
    dist(p, (a.0 + t * d.0, a.1 + t * d.1))
}

/// How much of `wires` lies on `lines`.
fn on_lines(fit: Fit, wires: &[Line], lines: &[Line]) -> f64 {
    let on = |p: Point| lines.iter().any(|l| from_line(p, *l) <= SAME / 2.0);
    let middle = |(a, b): &Line| fit.at(((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0));
    wires.iter().filter(|w| on(fit.at(w.0)) && on(middle(w)) && on(fit.at(w.1))).count() as f64 / wires.len().max(1) as f64
}

/// The spot of the import at each one of the solution: the nearest to each other.
fn matched(fit: Fit, solution: &[Spot], got: &[Spot]) -> Vec<Option<usize>> {
    let mut near: Vec<(f64, usize, usize)> = Vec::new();
    for (i, s) in solution.iter().enumerate() {
        let at = fit.at(s.at);
        near.extend(got.iter().enumerate().filter(|(_, g)| g.page == s.page).map(|(j, g)| (dist(at, g.at), i, j)).filter(|n| n.0 <= SAME));
    }
    near.sort_by(|a, b| a.0.total_cmp(&b.0).then((a.1, a.2).cmp(&(b.1, b.2))));
    let mut out = vec![None; solution.len()];
    let mut taken = HashSet::new();
    for (_, i, j) in near {
        if out[i].is_none() && taken.insert(j) {
            out[i] = Some(j);
        }
    }
    out
}

/// The nets whose wires in `among` lie under the whole of `line`. A wire crossing it is under one place only.
fn under(page: usize, line: Line, among: &[Wire]) -> BTreeSet<usize> {
    let at = |t: f64| (line.0 .0 + (line.1 .0 - line.0 .0) * t, line.0 .1 + (line.1 .1 - line.0 .1) * t);
    let nets = |p: Point| -> BTreeSet<usize> { among.iter().filter(|w| w.page == page && from_line(p, w.line) <= SAME / 2.0).map(|w| w.net).collect() };
    [0.1, 0.3, 0.7, 0.9].into_iter().map(|t| nets(at(t))).reduce(|a, b| &a & &b).unwrap_or_default()
}

/// The nets of the wires of the import and those of the solution they lie on; how many lie on none.
fn overlay(solution: &[Wire], got: &[Wire]) -> (Vec<(usize, usize)>, Vec<usize>) {
    let (mut pairs, mut none) = (BTreeSet::new(), Vec::new());
    for (i, w) in got.iter().enumerate() {
        let nets = under(w.page, w.line, solution);
        if nets.is_empty() {
            none.push(i);
        }
        pairs.extend(nets.into_iter().map(|n| (n, w.net)));
    }
    (pairs.into_iter().collect(), none)
}

/// The connections among points given by their net in the solution and in the import, where they have a point there.
/// `wires`: nets of both whose wires lie on each other; they show what is wrong without a point as well.
/// `split` and `mixed` get the nets concerned, as indexes of the points.
fn count(points: &[(usize, Option<usize>)], wires: &[(usize, usize)], split: &mut dyn FnMut(Vec<Vec<usize>>), mixed: &mut dyn FnMut(Vec<Vec<usize>>)) -> Count {
    let mut out = Count::default();
    let mut by: BTreeMap<usize, BTreeMap<(bool, usize), Vec<usize>>> = BTreeMap::new();
    let mut back: BTreeMap<usize, BTreeMap<usize, Vec<usize>>> = BTreeMap::new();
    for (i, (net, got)) in points.iter().enumerate() {
        // A point the import does not have is alone.
        by.entry(*net).or_default().entry(got.map_or((false, i), |g| (true, g))).or_default().push(i);
        if let Some(g) = got {
            back.entry(*g).or_default().entry(*net).or_default().push(i);
        }
    }
    for (net, got) in wires {
        back.entry(*got).or_default().entry(*net).or_default();
    }
    for parts in by.into_values() {
        out.right += parts.values().map(|p| p.len() - 1).sum::<usize>();
        out.missing += parts.len() - 1;
        if parts.len() > 1 {
            split(parts.into_values().collect());
        }
    }
    for nets in back.into_values().filter(|n| n.len() > 1) {
        out.wrong += nets.len() - 1;
        mixed(nets.into_values().collect());
    }
    out
}

/// The nets the tables of the solution say, against those of its drawing.
fn table(src: &Source, spots: &[Spot]) -> Count {
    let mut nets: Union<(usize, usize)> = Union::default();
    let ids: HashMap<&str, (usize, usize)> = src.pages.iter().enumerate().flat_map(|(p, page)| page.placements.iter().enumerate().map(move |(s, q)| (q.id.as_str(), (p, s)))).collect();
    let mut of: HashMap<(usize, usize, usize), usize> = HashMap::new();
    for (i, s) in spots.iter().enumerate() {
        for (n, k) in &s.points {
            of.insert((s.page, *n, *k), i);
        }
    }
    let node = |n: &(String, usize)| ids.get(n.0.as_str()).and_then(|(p, s)| of.get(&(*p, *s, n.1))).map(|i| (0, *i));
    // A point on no page still joins those it is connected with.
    let mut others: HashMap<(String, usize), usize> = HashMap::new();
    let mut key = |n: &(String, usize)| node(n).unwrap_or_else(|| {
        let next = others.len();
        (1, *others.entry(n.clone()).or_insert(next))
    });
    let mut told = BTreeSet::new();
    let pairs = src.connections.iter().map(|c| (&c.a, &c.b)).chain(src.same_net.iter().flat_map(|g| g.windows(2).map(|w| (&w[0], &w[1]))));
    for (a, b) in pairs {
        let (a, b) = (key(a), key(b));
        nets.join(a, b);
        told.extend([a, b]);
    }
    for (p, page) in src.pages.iter().enumerate() {
        for (s, q) in page.placements.iter().enumerate() {
            for (i, j) in &src.definitions[&q.definition].bridges {
                if let (Some(a), Some(b)) = (of.get(&(p, s, *i)), of.get(&(p, s, *j))) {
                    nets.join((0, *a), (0, *b));
                }
            }
        }
    }
    let points: Vec<(usize, Option<usize>)> = told.iter().filter(|t| t.0 == 0).map(|t| (nets.root(*t), Some(spots[t.1].plan))).collect();
    count(&points, &[], &mut |_| {}, &mut |_| {})
}

fn describe(src: &Source, s: &Spot) -> String {
    let names: Vec<String> = s.points.iter().map(|(n, k)| {
        let q = &src.pages[s.page].placements[*n];
        let d = &src.definitions[&q.definition];
        let pin = q.pin_names.get(*k).filter(|p| !p.is_empty()).or(d.pins.get(*k).map(|p| &p.name)).map_or("", String::as_str);
        match d.function {
            Function::Interruption | Function::Potential => format!(">{}", q.label),
            Function::Terminal => format!("{}:{}/{pin}", q.tag, q.label),
            _ => format!("{}:{pin}", q.tag),
        }
    }).collect();
    names.join("=")
}

/// The index of a point, and the points of the import at its place.
type Meets<'a> = (usize, &'a [(usize, usize)]);

/// The names of the placements against those of the symbols of the import at their points.
fn names(solution: &Source, got: &Source, compared: &[bool], a: &[Spot], b: &[Spot], pairs: &[Option<usize>], t: &mut Totals) {
    // For each point of a placement those of the import at its place.
    let mut at: BTreeMap<(usize, usize), Vec<Meets>> = BTreeMap::new();
    for (s, j) in a.iter().zip(pairs) {
        for (n, k) in &s.points {
            at.entry((s.page, *n)).or_default().push((*k, j.map_or(&[], |j| &b[j].points)));
        }
    }
    for ((page, n), points) in at.into_iter().filter(|p| compared[p.0 .0]) {
        let q = &solution.pages[page].placements[n];
        let d = &solution.definitions[&q.definition];
        let there = &got.pages[page].placements;
        let is_end = |m: usize| got.definitions[&there[m].definition].function == Function::Interruption;
        let is_end_here = d.function == Function::Interruption;
        // The symbol most of its points are at.
        let mut votes: BTreeMap<usize, usize> = BTreeMap::new();
        for (m, _) in points.iter().flat_map(|p| p.1).filter(|p| is_end(p.0) == is_end_here) {
            *votes.entry(*m).or_default() += 1;
        }
        let symbol = votes.into_iter().max_by_key(|v| (v.1, std::cmp::Reverse(v.0))).map(|v| v.0);
        let of = symbol.map(|m| &there[m]);
        let mut told = |what: &str, expected: &str, found: Option<&str>, c: &mut Names| {
            let before = c.right;
            c.name(expected, found);
            if c.right == before {
                t.list.push(format!("name    page {} {what} {expected}: {}", page + 1, found.map_or("no symbol".to_string(), |f| format!("{f:?}"))));
            }
        };
        match d.function {
            Function::Interruption => told("interruption", &q.label, of.map(|o| o.label.as_str()), &mut t.interruptions),
            Function::Terminal => {
                told("terminal", &q.tag, of.map(|o| o.tag.as_str()), &mut t.strips);
                told("terminal number", &q.label, of.map(|o| o.label.as_str()), &mut t.numbers);
            }
            _ if q.tag.is_empty() => {}
            _ => {
                told("device", &q.tag, of.map(|o| o.tag.as_str()), &mut t.tags);
                for (k, here) in points {
                    let expected = q.pin_names.get(k).filter(|p| !p.is_empty() && !q.replaced_pin_names.contains(&k));
                    let Some(expected) = expected else { continue };
                    let pin = here.iter().find(|p| Some(p.0) == symbol).map(|p| there[p.0].pin_names.get(p.1).map_or("", String::as_str));
                    told("point", &format!("{}:{expected}", q.tag), pin.map(|p| format!("{}:{p}", q.tag)).as_deref().filter(|p| !p.ends_with(':')), &mut t.pins);
                }
            }
        }
    }
}

pub fn compare(solution: &Source, got: &Source) -> std::result::Result<Result, String> {
    if solution.pages.len() != got.pages.len() {
        return Err(format!("{} pages in the solution, {} in the PDF", solution.pages.len(), got.pages.len()));
    }
    let drawn: Vec<(Vec<Line>, Vec<Line>)> = solution.pages.iter().zip(&got.pages).map(|(a, b)| (wires(a), lines(got, b))).collect();
    let fit = fit(&drawn).ok_or("no line of the PDF has the place of a wire of the solution")?;
    let shares: Vec<f64> = drawn.iter().map(|(a, b)| on_lines(fit, a, b)).collect();
    let compared: Vec<bool> = shares.iter().map(|s| *s >= ON_LINES).collect();

    let mut t = Totals::default();
    let (truth, mut own) = (joined(solution)?, joined(got)?);
    t.table = table(solution, &truth.spots);
    let a: Vec<Spot> = truth.spots.into_iter().filter(|s| compared[s.page]).collect();
    let b: Vec<Spot> = own.spots.into_iter().filter(|s| compared[s.page]).collect();
    let on_print = |list: Vec<Wire>| -> Vec<Wire> { list.into_iter().filter(|w| compared[w.page]).map(|w| Wire { line: (fit.at(w.line.0), fit.at(w.line.1)), ..w }).collect() };
    let (sheet, plan) = (on_print(truth.sheet), on_print(truth.plan));
    own.sheet.retain(|w| compared[w.page]);
    own.plan.retain(|w| compared[w.page]);
    let ((on_sheet, none), (in_plan, _)) = (overlay(&sheet, &own.sheet), overlay(&plan, &own.plan));
    (t.wires, t.wires_unknown) = (sheet.len(), none.len());
    t.wires_found = sheet.iter().filter(|w| !under(w.page, w.line, &own.sheet).is_empty()).count();
    t.list.extend(none.iter().map(|i| &own.sheet[*i]).map(|w| format!("no wire page {} ({:.1}, {:.1}) to ({:.1}, {:.1})", w.page + 1, w.line.0 .0, w.line.0 .1, w.line.1 .0, w.line.1 .1)));
    let pairs = matched(fit, &a, &b);
    (t.points, t.found) = (a.len(), pairs.iter().flatten().count());
    t.wire_only = a.iter().zip(&pairs).filter(|(s, j)| j.is_none() && got.pages[s.page].wires.iter().any(|w| [w.points[0], w.points[w.points.len() - 1]].iter().any(|e| dist(*e, fit.at(s.at)) <= SAME))).count();

    let known: HashSet<usize> = pairs.iter().flatten().copied().collect();
    let mut sizes: HashMap<usize, usize> = HashMap::new();
    for s in &b {
        *sizes.entry(s.sheet).or_default() += 1;
    }
    for (_, s) in b.iter().enumerate().filter(|(j, _)| !known.contains(j)) {
        t.unknown += 1;
        let joined = sizes[&s.sheet] > 1;
        t.unknown_joined += usize::from(joined);
        t.list.push(format!("unknown page {} x {:.1} y {:.1}: {}{}", s.page + 1, s.at.0, s.at.1, describe(got, s), if joined { ", joined" } else { "" }));
    }

    let mut pages = Vec::new();
    for p in 0..solution.pages.len() {
        if !compared[p] {
            pages.push(Sheet { on_lines: shares[p], count: None });
            continue;
        }
        let here: Vec<usize> = (0..a.len()).filter(|i| a[*i].page == p).collect();
        let points: Vec<_> = here.iter().map(|i| (a[*i].sheet, pairs[*i].map(|j| b[j].sheet))).collect();
        let text = |parts: Vec<Vec<usize>>| parts.iter().map(|part| part.iter().map(|k| {
            let i = here[*k];
            let at = fit.at(a[i].at);
            format!("{}{} ({:.1}, {:.1})", describe(solution, &a[i]), if pairs[i].is_none() { " [no point]" } else { "" }, at.0, at.1)
        }).collect::<Vec<_>>().join(", ")).map(|p| if p.is_empty() { "a wire".to_string() } else { p }).collect::<Vec<_>>().join(" | ");
        let (mut split, mut mixed) = (Vec::new(), Vec::new());
        let nets: HashSet<usize> = own.sheet.iter().filter(|w| w.page == p).map(|w| w.net).collect();
        let on_page: Vec<(usize, usize)> = on_sheet.iter().copied().filter(|w| nets.contains(&w.1)).collect();
        let c = count(&points, &on_page, &mut |parts| split.push(text(parts)), &mut |parts| mixed.push(text(parts)));
        t.list.extend(split.into_iter().map(|l| format!("missing page {} {l}", p + 1)));
        t.list.extend(mixed.into_iter().map(|l| format!("WRONG   page {} {l}", p + 1)));
        t.sheets.add(c);
        pages.push(Sheet { on_lines: shares[p], count: Some(c) });
    }
    let points: Vec<_> = a.iter().zip(&pairs).map(|(s, j)| (s.plan, j.map(|j| b[j].plan))).collect();
    let mut wrong = Vec::new();
    t.plan = count(&points, &in_plan, &mut |_| {}, &mut |parts| wrong.push(parts.iter().map(|part| part.iter().map(|i| format!("{}/{}", a[*i].page + 1, describe(solution, &a[*i]))).collect::<Vec<_>>().join(", ")).collect::<Vec<_>>().join(" | ")));
    t.list.extend(wrong.into_iter().map(|l| format!("WRONG   plan {l}")));
    names(solution, got, &compared, &a, &b, &pairs, &mut t);
    Ok(Result { fit, pages, totals: t })
}
