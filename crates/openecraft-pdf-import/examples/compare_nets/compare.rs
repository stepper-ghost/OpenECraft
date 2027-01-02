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
/// Longest line between the connections of a symbol in both.
const STUB: f64 = 5.0;
/// Farthest the point of an interruption is from the end of the line, within its arrow.
const ARROW: f64 = 1.5;
/// Points of one project at one place.
const PLACE: f64 = 0.05;
/// How much of the wires of a page has to lie on lines of the PDF.
const ON_LINES: f64 = 0.8;
/// Shortest line the scale is taken from, and the finest steps of scale and offset.
const LONG: f64 = 8.0;
const SCALE_STEP: f64 = 0.002;
/// How far the scale of a fit a step beside may be from that of the first one, as a part of it.
const SCALE_OFF: f64 = 0.05;
const TRIED: usize = 40;
/// Offsets tried for each scale and direction.
const OFFSETS: usize = 3;
/// So many of the likeliest fits are compared by all wires that lie on lines of the print then.
const LIKELY: usize = 6;
const OFFSET_STEP: f64 = 0.5;
/// A solution without wires is laid on the print by its connection points: scales and offsets that are tried, how many
/// offsets of each scale, and the least number of points of a page.
const SCALES: (f64, f64) = (0.3, 1.5);
const SHIFT: f64 = 150.0;
const SHIFTS: usize = 4;
const POINTS: usize = 5;
/// Farthest a fit by the lines may be beside the right one on a grid, how many steps beside it are tried, and how many
/// times as many connection points have to stand at ends of lines there.
const BESIDE: f64 = 8.0;
const STEPS: usize = 8;
const CLEARER: f64 = 1.25;
/// Least number of connection points that show on their own that a page is the one of the print.
const SHOWING: usize = 10;
/// How many of them have to lie on lines of a page to show the same: the print may go on in one line where a conductor of
/// the solution ends at the leg of a symbol. Pages of the same kind have up to four fifths there.
const LYING: f64 = 0.95;
/// What the tags both pages have say of a pair of pages, and what the same number does, against all wires on lines.
const TAGS: f64 = 0.5;
const NUMBER: f64 = 0.05;
/// How many of the closest fits are refined.
const REFINED: usize = 40;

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
            Some(g) if bare(g) == bare(expected) || local(expected).unwrap_or(bare(expected)) == local(g).unwrap_or(bare(g)) => self.right += 1,
            Some(_) => self.wrong += 1,
        }
    }
}

/// `-K1` and `K1` name the same device.
fn bare(name: &str) -> &str {
    let name = name.trim();
    name.strip_prefix('-').unwrap_or(name)
}

/// The part of `=S1+A1-K1` a sheet shows, with the structure in its title block or not at all.
fn local(name: &str) -> Option<&str> {
    name.trim().starts_with(['=', '+', '&']).then(|| name.split_once('-')).flatten().map(|n| n.1.trim())
}

/// The tag without the function and the place of a page of the solution, which may have dashes themselves.
fn without_structure<'a>(tag: &'a str, solution: &Source) -> &'a str {
    let longest = |s: &'a str, sign: &str, values: &mut dyn Iterator<Item = &String>| -> &'a str {
        let Some(rest) = s.strip_prefix(sign) else { return s };
        let ends = |r: &str| r.starts_with(['+', '-']);
        values.filter(|v| !v.is_empty()).filter_map(|v| rest.strip_prefix(v.as_str()).filter(|r| ends(r))).min_by_key(|r| r.len()).unwrap_or(s)
    };
    let tag = longest(tag, "=", &mut solution.pages.iter().map(|p| &p.function));
    longest(tag, "+", &mut solution.pages.iter().map(|p| &p.location))
}

/// The tag of the import has the function or the place of another device: `=S1+A2-K1` or `+A2-K1` for `=S1+A1-K1`. A part
/// that one of them leaves out is no difference. `own`: the tag of the solution without its structure.
fn elsewhere(whole: &str, own: &str, got: &str) -> bool {
    let parts = |tag: &str| -> Option<[String; 2]> {
        let head = tag.trim().strip_suffix(own)?;
        let (function, place) = head.split_at(head.find('+').unwrap_or(head.len()));
        Some([function.to_string(), place.to_string()])
    };
    let (Some(expected), Some(found)) = (parts(whole).filter(|_| own.starts_with('-')), parts(got)) else { return false };
    expected.iter().zip(&found).any(|(e, f)| !e.is_empty() && !f.is_empty() && e != f)
}

/// `-X1:7`, a terminal or a pin of a plug the solution has as a device: its strip and number.
fn strip_and_number(tag: &str) -> Option<(&str, &str)> {
    let (strip, number) = tag.rsplit_once(':')?;
    let own = strip.rsplit_once('-').map_or(strip, |s| s.1).trim_start_matches(|c: char| c.is_ascii_digit());
    (own.starts_with('X') && !number.is_empty() && !number.contains(char::is_whitespace)).then_some((strip, number))
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// `-1L/2.2`: where a conductor goes on, which the solution has as a device.
fn is_reference(tag: &str) -> bool {
    tag.rsplit_once('/').and_then(|t| t.1.split_once('.')).is_some_and(|(page, column)| digits(page) && digits(column))
}

/// `?7`: the solution has no name and its reader gave it one, so that it joins nothing.
fn is_nameless(name: &str) -> bool {
    name.strip_prefix('?').is_some_and(|n| n.split('.').all(digits))
}

/// The label of an interruption without the `#2` the import adds to a name that several nets have. Whether they should
/// be joined is told by the connections.
fn as_printed<'a>(label: &'a str, expected: &str) -> &'a str {
    label.rsplit_once('#').filter(|(_, n)| bare(label) != bare(expected) && digits(n)).map_or(label, |l| l.0)
}

/// `-7` and `-PE`: the number of a terminal alone.
fn is_number(tag: &str) -> bool {
    digits(bare(tag)) || matches!(bare(tag), "N" | "PE")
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
    /// The connections of the page in the solution.
    pub connections: usize,
}

/// What the totals say nothing about.
#[derive(Debug, Default, PartialEq)]
pub struct Left {
    /// Pages of the solution that are not compared, and their connections.
    pub pages: usize,
    pub connections: usize,
    /// Those of them on pages without a conductor: the two sides of the terminals of a list.
    pub without_wire: usize,
    /// Pages of the PDF, by their number, that are none of the solution, with their wires in the import.
    pub of_pdf: Vec<(usize, usize)>,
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
    /// The connections the import has without a wire, as their conductor lies on another one.
    pub without_wire: usize,
    /// Those of the wrong ones on the sheets that are between points of one symbol of the solution.
    pub within_symbol: usize,
    pub unknown_joined: usize,
    /// Those joined with a point the solution has: neither right nor wrong.
    pub unknown_with_known: usize,
    pub left: Left,
    pub tags: Names,
    pub strips: Names,
    pub numbers: Names,
    pub pins: Names,
    pub interruptions: Names,
    /// Coils, contacts and terminals that are one; what else the import calls one is wrong.
    pub functions: Names,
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

/// The drawing alone: without the connections of its tables, unless it has no wires. `alone`: without what joins sheets.
/// A print has no tables: its import tells so which connections lie on another net and have no wire therefore.
fn drawn(src: &Source, alone: bool) -> Source {
    let mut out = Source { strips: BTreeMap::new(), net_names: Vec::new(), ..src.clone() };
    if src.pages.iter().any(|p| !p.wires.is_empty()) {
        out.connections.retain(|_| src.format == "pdf");
        out.same_net.clear();
    } else if alone {
        let page: HashMap<&str, usize> = src.pages.iter().enumerate().flat_map(|(p, page)| page.placements.iter().map(move |q| (q.id.as_str(), p))).collect();
        out.connections.retain(|c| page.get(c.a.0.as_str()).is_some_and(|p| page.get(c.b.0.as_str()) == Some(p)));
        out.same_net.clear();
    }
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
        out.extend(symbol_lines(src, q));
    }
    out
}

fn symbol_lines(src: &Source, q: &openecraft_import::model::Placement) -> Vec<Line> {
    let points = src.definitions[&q.definition].graphics.iter().filter_map(|g| if let Graphic::Path { points, .. } = g { Some(points) } else { None });
    points.flat_map(|p| p.windows(2)).map(|w| ((w[0].0 + q.at.0, w[0].1 + q.at.1), (w[1].0 + q.at.0, w[1].1 + q.at.1))).collect()
}

/// An upright line: level or not, the place across, from and to.
type Upright = (bool, f64, f64, f64);

/// The long upright lines, those in one row that touch as one.
fn whole(lines: &[Line]) -> Vec<Upright> {
    let mut all: Vec<Upright> = lines.iter().filter_map(|&(a, b)| {
        if (a.1 - b.1).abs() <= PLACE {
            Some((true, a.1, a.0.min(b.0), a.0.max(b.0)))
        } else {
            ((a.0 - b.0).abs() <= PLACE).then(|| (false, a.0, a.1.min(b.1), a.1.max(b.1)))
        }
    }).collect();
    all.sort_by(|a, b| a.0.cmp(&b.0).then(((a.1 / PLACE).round()).total_cmp(&(b.1 / PLACE).round())).then(a.2.total_cmp(&b.2)));
    let mut out: Vec<Upright> = Vec::new();
    for l in all {
        match out.last_mut().filter(|o| o.0 == l.0 && (o.1 - l.1).abs() <= 2.0 * PLACE && l.2 <= o.3 + 2.0 * PLACE) {
            Some(o) => o.3 = o.3.max(l.3),
            None => out.push(l),
        }
    }
    out.retain(|l| l.3 - l.2 >= LONG);
    out
}

/// The values from the most frequent on, in steps of `step`, neighbours counted too.
fn modes(values: impl Iterator<Item = (f64, f64)>, step: f64) -> Vec<f64> {
    let mut votes: BTreeMap<i64, f64> = BTreeMap::new();
    for (v, weight) in values {
        let k = (v / step).round() as i64;
        for (k, part) in [(k - 1, 0.5), (k, 1.0), (k + 1, 0.5)] {
            *votes.entry(k).or_default() += part * weight;
        }
    }
    let mut votes: Vec<(i64, f64)> = votes.into_iter().collect();
    votes.sort_by(|a, b| b.1.total_cmp(&a.1).then(b.0.cmp(&a.0)));
    votes.into_iter().map(|v| v.0 as f64 * step).collect()
}

/// The first few values that are no neighbours of one before.
fn apart(values: Vec<f64>) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::new();
    for v in values {
        if out.len() < OFFSETS && out.iter().all(|o| (o - v).abs() > 1.0) {
            out.push(v);
        }
    }
    out
}

/// How the pages of the solution lie on those of the PDF, from the lengths and places of all upright lines: a print has
/// one scale and one margin. The likeliest first.
fn fits(pages: &[(&[Upright], &[Upright])]) -> Vec<Fit> {
    let pairs: Vec<_> = pages.iter().flat_map(|(a, b)| a.iter().flat_map(|p| b.iter().filter(|q| p.0 == q.0).map(|q| (*p, *q)))).collect();
    // In a large plan many lengths have some ratio by chance: the scale that lays the most whole lines on each other counts.
    let ratios = pairs.iter().map(|(p, q)| ((q.3 - q.2) / (p.3 - p.2), p.3 - p.2)).filter(|r| (SCALES.0..=SCALES.1).contains(&r.0));
    let whole = |fit: &Fit| -> f64 { pages.iter().map(|(a, b)| laid(fit, a, b)).sum() };
    let tried = modes(ratios, SCALE_STEP).into_iter().take(TRIED).filter_map(|scale| fit_scale(&pairs, scale, whole));
    let mut found: Vec<(f64, Fit)> = tried.map(|fit| (whole(&fit), fit)).collect();
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut out: Vec<Fit> = Vec::new();
    for (_, fit) in found {
        let same = |o: &Fit| dist(o.offset, fit.offset) <= SAME && (o.scale - fit.scale).abs() <= SCALE_STEP;
        if out.len() < LIKELY && !out.iter().any(same) {
            out.push(fit);
        }
    }
    out
}

/// The length of the lines of the print a line of the solution lies on from end to end, each line of both once.
fn laid(fit: &Fit, solution: &[Upright], print: &[Upright]) -> f64 {
    let mut left: Vec<&Upright> = solution.iter().collect();
    print.iter().filter_map(|q| {
        let i = left.iter().position(|p| {
            let (from, to) = if p.0 { (fit.at((p.2, p.1)), fit.at((p.3, p.1))) } else { (fit.at((p.1, p.2)), fit.at((p.1, p.3))) };
            let (a, b) = if q.0 { ((q.2, q.1), (q.3, q.1)) } else { ((q.1, q.2), (q.1, q.3)) };
            p.0 == q.0 && dist(from, a) <= SAME && dist(to, b) <= SAME
        })?;
        left.swap_remove(i);
        Some(q.3 - q.2)
    }).sum()
}

/// The fit with about this scale that lays the most `whole` lines on each other. On a grid the most frequent offset may be
/// a step beside the right one.
fn fit_scale(pairs: &[(Upright, Upright)], scale: f64, whole: impl Fn(&Fit) -> f64) -> Option<Fit> {
    let fits = |p: &Upright, q: &Upright| ((q.3 - q.2) - scale * (p.3 - p.2)).abs() <= SAME;
    let offsets = |level: bool| apart(modes(pairs.iter().filter(|(p, q)| p.0 == level && fits(p, q)).map(|(p, q)| ((q.2 + q.3) / 2.0 - scale * (p.2 + p.3) / 2.0, 1.0)), OFFSET_STEP));
    let (level, upright) = (offsets(true), offsets(false));
    let tried = level.iter().flat_map(|x| upright.iter().map(|y| Fit { scale, offset: (*x, *y) }));
    let mut out = tried.map(|fit| (whole(&fit), fit)).reduce(|a, b| if b.0 > a.0 { b } else { a })?.1;
    // The ends of the lines that lie on each other say it exactly.
    for _ in 0..3 {
        let ends = |l: &Upright| if l.0 { [(l.2, l.1), (l.3, l.1)] } else { [(l.1, l.2), (l.1, l.3)] };
        let on: Vec<(Point, Point)> = pairs.iter().flat_map(|(p, q)| ends(p).into_iter().zip(ends(q))).filter(|(a, b)| dist(out.at(*a), *b) <= 1.0).collect();
        out = through(&on, out.scale)?;
    }
    // One that shrinks lays everything on one place. The exact scale may be far from the first one on a grid.
    (SCALES.0..=SCALES.1).contains(&out.scale).then_some(out)
}

/// The fit with the least squares over places of both.
fn through(on: &[(Point, Point)], scale: f64) -> Option<Fit> {
    if on.is_empty() {
        return None;
    }
    let n = on.len() as f64;
    let mean = |f: &dyn Fn(&(Point, Point)) -> f64| on.iter().map(f).sum::<f64>() / n;
    let (ax, ay, bx, by) = (mean(&|p| p.0 .0), mean(&|p| p.0 .1), mean(&|p| p.1 .0), mean(&|p| p.1 .1));
    let over: f64 = on.iter().map(|(a, b)| (a.0 - ax) * (b.0 - bx) + (a.1 - ay) * (b.1 - by)).sum();
    let under: f64 = on.iter().map(|(a, _)| (a.0 - ax).powi(2) + (a.1 - ay).powi(2)).sum();
    let scale = if under > 0.0 { over / under } else { scale };
    Some(Fit { scale, offset: (bx - scale * ax, by - scale * ay) })
}

/// How the connection points of a page lie on ends of the lines of another, and how many do.
fn fit_points(points: &[Point], ends: &[Point]) -> Option<(usize, Fit)> {
    let cell = |p: Point| ((p.0 / SAME).round() as i64, (p.1 / SAME).round() as i64);
    let near = |p: Point| (-1..=1).flat_map(move |x| (-1..=1).map(move |y| (cell(p).0 + x, cell(p).1 + y)));
    let cells: HashSet<(i64, i64)> = ends.iter().map(|p| cell(*p)).collect();
    let values = |list: &[Point], level: bool| -> Vec<f64> {
        let all: BTreeSet<i64> = list.iter().map(|p| ((if level { p.0 } else { p.1 }) / OFFSET_STEP).round() as i64).collect();
        all.into_iter().map(|v| v as f64 * OFFSET_STEP).collect()
    };
    let axes = [true, false].map(|level| (values(points, level), values(ends, level)));
    let mut tried: Vec<(usize, Fit)> = Vec::new();
    for k in (SCALES.0 / SCALE_STEP) as i64..=(SCALES.1 / SCALE_STEP) as i64 {
        let scale = k as f64 * SCALE_STEP;
        let [x, y] = [0, 1].map(|n| {
            let mut votes = vec![0_u32; (2.0 * SHIFT / OFFSET_STEP) as usize + 1];
            for (a, b) in axes[n].0.iter().flat_map(|a| axes[n].1.iter().map(move |b| (a, b))) {
                let v = ((b - a * scale + SHIFT) / OFFSET_STEP).round();
                if v >= 0.0 && (v as usize) < votes.len() {
                    votes[v as usize] += 1;
                }
            }
            let mut order: Vec<usize> = (0..votes.len()).collect();
            order.sort_by_key(|v| std::cmp::Reverse(votes[*v]));
            order.into_iter().take(SHIFTS).map(|v| v as f64 * OFFSET_STEP - SHIFT).collect::<Vec<_>>()
        });
        for offset in x.iter().flat_map(|x| y.iter().map(move |y| (*x, *y))) {
            let fit = Fit { scale, offset };
            let n = points.iter().filter(|p| near(fit.at(**p)).any(|c| cells.contains(&c))).count();
            tried.push((n, fit));
        }
    }
    tried.sort_by_key(|t| std::cmp::Reverse(t.0));
    tried.truncate(REFINED);
    // The steps are coarse for a large sheet: of the closest ones the one that meets most points exactly.
    let exact = |fit: &Fit| points.iter().filter(|p| ends.iter().any(|e| dist(*e, fit.at(**p)) <= SAME / 3.0)).count();
    let refined = tried.into_iter().filter_map(|(n, fit)| Some((n, refine(points, ends, fit)?)));
    refined.map(|(n, fit)| (exact(&fit), n, fit)).reduce(|a, b| if b.0 > a.0 { b } else { a }).map(|(_, n, fit)| (n, fit))
}

fn refine(points: &[Point], ends: &[Point], mut fit: Fit) -> Option<Fit> {
    for _ in 0..3 {
        let on: Vec<(Point, Point)> = points.iter().filter_map(|p| {
            let e = ends.iter().min_by(|a, b| dist(**a, fit.at(*p)).total_cmp(&dist(**b, fit.at(*p))))?;
            (dist(*e, fit.at(*p)) <= 2.0 * SAME).then_some((*p, *e))
        }).collect();
        fit = through(&on, fit.scale)?;
    }
    Some(fit)
}

/// Places by the squares they are in, for the nearest ones: the ends of all lines, and those of the wires among them.
struct Places(HashMap<(i64, i64), Vec<Point>>, HashMap<(i64, i64), Vec<Point>>);

impl Places {
    #[cfg(test)]
    fn of(lines: &[Line]) -> Places {
        Places::with(lines, &[])
    }

    fn with(lines: &[Line], wires: &[Point]) -> Places {
        let squares = |points: &mut dyn Iterator<Item = Point>| {
            let mut out: HashMap<(i64, i64), Vec<Point>> = HashMap::new();
            points.for_each(|p| out.entry(Places::cell(p)).or_default().push(p));
            out
        };
        Places(squares(&mut lines.iter().flat_map(|l| [l.0, l.1])), squares(&mut wires.iter().copied()))
    }

    fn cell(p: Point) -> (i64, i64) {
        ((p.0 / BESIDE).floor() as i64, (p.1 / BESIDE).floor() as i64)
    }

    fn near(&self, p: Point) -> impl Iterator<Item = Point> + '_ {
        Places::beside(&self.0, p)
    }

    fn beside(squares: &HashMap<(i64, i64), Vec<Point>>, p: Point) -> impl Iterator<Item = Point> + '_ {
        let (x, y) = Places::cell(p);
        (-1..=1).flat_map(move |dx| (-1..=1).map(move |dy| (x + dx, y + dy))).filter_map(move |c| squares.get(&c)).flatten().copied()
    }

    /// How many of the points stand at an end of a line.
    fn met(&self, fit: Fit, points: &[Point]) -> usize {
        points.iter().map(|p| fit.at(*p)).filter(|p| self.near(*p).any(|e| dist(e, *p) <= SAME / 2.0)).count()
    }

    /// How many of them stand at an end of a wire.
    fn wired(&self, fit: Fit, points: &[Point]) -> usize {
        points.iter().map(|p| fit.at(*p)).filter(|p| Places::beside(&self.1, *p).any(|e| dist(e, *p) <= SAME / 2.0)).count()
    }
}

/// The same fit a step beside, where clearly more connection points stand at ends of lines. A solution without the way of
/// its conductors has lines its reader made up: they may lie on each other better in the wrong place. There the points may
/// stand at ends of the lines of symbols, but not at those of wires: these count once more.
fn stepped(fit: Fit, pages: &[(&[Point], &Places)]) -> Fit {
    let met = |fit: Fit| pages.iter().map(|(points, ends)| ends.met(fit, points)).sum::<usize>();
    let mut votes: BTreeMap<(i64, i64), usize> = BTreeMap::new();
    for (points, ends) in pages {
        for p in points.iter().map(|p| fit.at(*p)) {
            let steps: BTreeSet<(i64, i64)> = ends.near(p).map(|e| (e.0 - p.0, e.1 - p.1)).filter(|d| d.0.hypot(d.1) <= BESIDE).map(|d| ((d.0 / SAME).round() as i64, (d.1 / SAME).round() as i64)).collect();
            for d in steps {
                *votes.entry(d).or_default() += 1;
            }
        }
    }
    let mut votes: Vec<((i64, i64), usize)> = votes.into_iter().collect();
    votes.sort_by_key(|v| (std::cmp::Reverse(v.1), v.0));
    let refined = votes.into_iter().take(STEPS).filter_map(|((x, y), _)| {
        let there = Fit { offset: (fit.offset.0 + x as f64 * SAME, fit.offset.1 + y as f64 * SAME), ..fit };
        let on: Vec<(Point, Point)> = pages.iter().flat_map(|(points, ends)| points.iter().filter_map(|p| {
            let at = there.at(*p);
            ends.near(at).map(|e| (dist(e, at), e)).filter(|e| e.0 <= SAME).min_by(|a, b| a.0.total_cmp(&b.0)).map(|e| (*p, e.1))
        }).collect::<Vec<_>>()).collect();
        through(&on, fit.scale).filter(|f| (f.scale - fit.scale).abs() <= SCALE_STEP.max(SCALE_OFF * fit.scale))
    });
    let all = |fit: Fit| met(fit) + pages.iter().map(|(points, ends)| ends.wired(fit, points)).sum::<usize>();
    let before = all(fit);
    match refined.map(|f| (all(f), f)).reduce(|a, b| if b.0 > a.0 { b } else { a }) {
        Some((n, there)) if met(there) >= SHOWING && n as f64 > CLEARER * before as f64 => there,
        _ => fit,
    }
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
fn matched(fits: &[Fit], solution: &[Spot], got: &[Spot]) -> Vec<Option<usize>> {
    let mut near: Vec<(f64, usize, usize)> = Vec::new();
    for (i, s) in solution.iter().enumerate() {
        let at = fits[s.page].at(s.at);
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

/// A connection at the outer end of a short line of its symbol is the one of the import at the inner end: next to it
/// along a wire of the import that joins both places. Only for those without one at their place, and only where the
/// symbol has a line there: else a point the import lacks would pass for another one on the same wire.
fn along_wires(fits: &[Fit], src: &Source, solution: &[Spot], got: &[Spot], wires: &[Wire], pairs: &mut [Option<usize>]) {
    let mut taken: HashSet<usize> = pairs.iter().flatten().copied().collect();
    let mut near: Vec<(f64, usize, usize)> = Vec::new();
    for (i, s) in solution.iter().enumerate().filter(|s| pairs[s.0].is_none()) {
        let fit = fits[s.page];
        let at = fit.at(s.at);
        let own: Vec<Line> = s.points.iter().flat_map(|(n, _)| symbol_lines(src, &src.pages[s.page].placements[*n])).map(|l| (fit.at(l.0), fit.at(l.1))).collect();
        let drawn = |to: Point| own.is_empty() || (1..10).map(|k| f64::from(k) / 10.0).all(|t| own.iter().any(|l| from_line((at.0 + (to.0 - at.0) * t, at.1 + (to.1 - at.1) * t), *l) <= SAME / 2.0));
        let on: BTreeSet<usize> = wires.iter().filter(|w| w.page == s.page && from_line(at, w.line) <= SAME / 2.0).map(|w| w.net).collect();
        for (j, g) in got.iter().enumerate().filter(|(j, g)| g.page == s.page && on.contains(&g.sheet) && !taken.contains(j)) {
            let straight = (at.0 - g.at.0).abs().min((at.1 - g.at.1).abs()) <= SAME / 2.0;
            let joined = under(s.page, (at, g.at), wires).contains(&g.sheet);
            if straight && joined && dist(at, g.at) <= STUB && drawn(g.at) {
                near.push((dist(at, g.at), i, j));
            }
        }
    }
    near.sort_by(|a, b| a.0.total_cmp(&b.0).then((a.1, a.2).cmp(&(b.1, b.2))));
    for (_, i, j) in near {
        if pairs[i].is_none() && taken.insert(j) {
            pairs[i] = Some(j);
        }
    }
}

/// The end of a conductor in an arrow: the solution may have the point in the arrow and the import where the line ends.
/// Only for two interruptions that have no other one as near, with the point where the wire of the import would go on.
fn at_arrows(fits: &[Fit], solution: (&Source, &[Spot]), got: (&Source, &[Spot]), wires: &[Wire], pairs: &mut [Option<usize>]) {
    let ends = |(src, spots): (&Source, &[Spot])| -> Vec<usize> {
        let is_end = |s: &Spot| s.points.iter().all(|(n, _)| src.definitions[&src.pages[s.page].placements[*n].definition].function == Function::Interruption);
        (0..spots.len()).filter(|i| is_end(&spots[*i])).collect()
    };
    let (ours, theirs) = (ends(solution), ends(got));
    let place = |i: usize| (solution.1[i].page, fits[solution.1[i].page].at(solution.1[i].at));
    let near = |i: usize, j: usize| place(i).0 == got.1[j].page && dist(place(i).1, got.1[j].at) <= ARROW;
    let goes_on = |i: usize, g: &Spot| {
        let at = place(i).1;
        let on = |from: Point| dist(from, at) > dist(from, g.at) && from_line(g.at, (from, at)) <= SAME / 2.0;
        wires.iter().filter(|w| w.page == g.page).any(|w| [(w.line.0, w.line.1), (w.line.1, w.line.0)].iter().any(|(end, from)| dist(*end, g.at) <= PLACE && dist(*from, g.at) > ARROW && on(*from)))
    };
    let taken: HashSet<usize> = pairs.iter().flatten().copied().collect();
    for &i in ours.iter().filter(|i| pairs[**i].is_none()).collect::<Vec<_>>() {
        let mut found = theirs.iter().copied().filter(|j| near(i, *j));
        let (Some(j), None) = (found.next(), found.next()) else { continue };
        if !taken.contains(&j) && ours.iter().filter(|o| near(**o, j)).count() == 1 && goes_on(i, &got.1[j]) {
            pairs[i] = Some(j);
        }
    }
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

/// How many of the wrong connections of a net of the import with points of these nets are between points of one symbol: where
/// nets have a point of the same symbol each, the import joined the points of the symbol.
fn within_symbol(parts: &[Vec<usize>], spot: impl Fn(usize) -> Spot) -> usize {
    let mut same: Union<usize> = Union::default();
    let mut first: HashMap<(usize, usize), usize> = HashMap::new();
    for (n, part) in parts.iter().enumerate() {
        for s in part.iter().map(|k| spot(*k)) {
            for (placement, _) in &s.points {
                same.join(*first.entry((s.page, *placement)).or_insert(n), n);
            }
        }
    }
    parts.len() - (0..parts.len()).map(|n| same.root(n)).collect::<HashSet<_>>().len()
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

fn class(f: Function) -> Option<&'static str> {
    use openecraft_core::symbols::ContactKind;
    Some(match f {
        Function::Coil => "coil",
        Function::Terminal => "terminal",
        Function::Contact(ContactKind::Nc) => "opening contact",
        Function::Contact(ContactKind::Changeover) => "changeover contact",
        Function::Contact(_) => "contact",
        _ => return None,
    })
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
        if let Some(o) = of.filter(|_| !is_end_here) {
            let (expected, found) = (class(d.function), class(got.definitions[&o.definition].function));
            match (expected, found) {
                (None, None) => {}
                (Some(_), None) => t.functions.missing += 1,
                (a, b) if a == b => t.functions.right += 1,
                (a, b) => {
                    t.functions.wrong += 1;
                    t.list.push(format!("kind    page {} {}: {} for {}", page + 1, q.tag, b.unwrap_or("device"), a.unwrap_or("device")));
                }
            }
        }
        let mut told = |what: &str, expected: &str, found: Option<&str>, c: &mut Names| {
            let before = c.right;
            c.name(expected, found);
            // Of a device and a strip the import must not tell another function or place either.
            if c.right > before && matches!(what, "device" | "terminal") && found.is_some_and(|f| elsewhere(&q.tag, expected, f)) {
                c.right -= 1;
                c.wrong += 1;
            }
            if c.right == before {
                t.list.push(format!("name    page {} {what} {expected}: {}", page + 1, found.map_or("no symbol".to_string(), |f| format!("{f:?}"))));
            }
        };
        match d.function {
            Function::Interruption if is_nameless(&q.label) => {}
            Function::Interruption => told("interruption", &q.label, of.map(|o| as_printed(&o.label, &q.label)), &mut t.interruptions),
            Function::Terminal => {
                // A strip the reader of the solution made up is on no sheet, and none in both is no difference.
                let found = of.map(|o| o.tag.as_str());
                if !q.tag.ends_with("-X?") && !(q.tag.is_empty() && found.is_none_or(str::is_empty)) {
                    told("terminal", without_structure(&q.tag, solution), found, &mut t.strips);
                }
                // Some solutions have the whole `-X1:7` there, and those without a number one their reader made up.
                let number = strip_and_number(&q.label).map_or(q.label.as_str(), |s| s.1);
                if !is_nameless(number) {
                    told("terminal number", number, of.map(|o| o.label.as_str()), &mut t.numbers);
                }
            }
            _ if q.tag.is_empty() || points.len() == 1 && is_reference(&q.tag) => {}
            _ => {
                let tag = without_structure(&q.tag, solution);
                let (found, label) = (of.map(|o| o.tag.as_str()), of.map(|o| o.label.as_str()));
                if let Some((strip, number)) = strip_and_number(tag) {
                    told("terminal", strip, found, &mut t.strips);
                    told("terminal number", number, label, &mut t.numbers);
                } else if is_number(tag) {
                    told("terminal number", bare(tag), label, &mut t.numbers);
                } else {
                    told("device", tag, found, &mut t.tags);
                }
                for (k, here) in points {
                    let expected = q.pin_names.get(k).filter(|p| !p.is_empty() && !is_nameless(p.rsplit(':').next().unwrap_or(p)) && !q.replaced_pin_names.contains(&k));
                    let Some(expected) = expected else { continue };
                    let pin = here.iter().find(|p| Some(p.0) == symbol).map(|p| there[p.0].pin_names.get(p.1).map_or("", String::as_str));
                    told("point", &format!("{}:{expected}", q.tag), pin.map(|p| format!("{}:{p}", q.tag)).as_deref().filter(|p| !p.ends_with(':')), &mut t.pins);
                }
            }
        }
    }
}

/// How many of the tags of each page of the solution stand on each page of the print, as a part of the most.
fn tags_in_both(solution: &Source, got: &Source) -> Vec<Vec<f64>> {
    let there: Vec<HashSet<&str>> = got.pages.iter().map(|p| p.placements.iter().map(|q| q.tag.as_str()).chain(p.texts.iter().map(|t| t.text.as_str())).map(|t| local(t).unwrap_or(bare(t))).collect()).collect();
    solution.pages.iter().map(|p| {
        let own: HashSet<&str> = p.placements.iter().map(|q| bare(without_structure(&q.tag, solution))).filter(|t| !t.is_empty()).collect();
        let both: Vec<usize> = there.iter().map(|t| own.intersection(t).count()).collect();
        let most = both.iter().copied().max().unwrap_or(0).max(1) as f64;
        both.into_iter().map(|n| n as f64 / most).collect()
    }).collect()
}

/// The page of the PDF for each one of the solution and how much of its wires is on lines there. Pages drawn alike are told
/// apart by their tags, then by their numbers. A page with few lines may be on those of another one as well: the pairs are
/// the best for all pages together.
fn matching(fit: Fit, ours: &[Vec<Line>], theirs: &[Vec<Line>], tags: &[Vec<f64>]) -> Vec<Option<(f64, usize)>> {
    let shares: Vec<Vec<f64>> = ours.iter().map(|a| if a.is_empty() { Vec::new() } else { theirs.iter().map(|b| on_lines(fit, a, b)).collect() }).collect();
    let same = |i: usize, j: usize| tags.get(i).and_then(|t| t.get(j)).copied().unwrap_or(0.0);
    let mut all: Vec<(f64, usize, usize)> = shares.iter().enumerate().flat_map(|(i, s)| s.iter().enumerate().map(move |(j, share)| (*share, i, j))).collect();
    all.sort_by(|a, b| b.0.total_cmp(&a.0).then(ours[b.1].len().cmp(&ours[a.1].len())).then(same(b.1, b.2).total_cmp(&same(a.1, a.2))).then(a.1.abs_diff(a.2).cmp(&b.1.abs_diff(b.2))));
    let mut of: Vec<Option<usize>> = vec![None; ours.len()];
    let mut taken = HashSet::new();
    for (_, i, j) in all {
        if of[i].is_none() && taken.insert(j) {
            of[i] = Some(j);
        }
    }
    let worth = |i: usize, j: Option<usize>| j.map_or(0.0, |j| shares[i][j] + TAGS * same(i, j) + if i == j { NUMBER } else { 0.0 });
    let drawn: Vec<usize> = (0..ours.len()).filter(|i| !ours[*i].is_empty()).collect();
    // Each change makes the whole better, so it ends.
    let mut better = true;
    while better {
        better = false;
        for (n, &i) in drawn.iter().enumerate() {
            for &k in &drawn[n + 1..] {
                if worth(i, of[k]) + worth(k, of[i]) > worth(i, of[i]) + worth(k, of[k]) + 1e-6 {
                    of.swap(i, k);
                    better = true;
                }
            }
            for j in 0..theirs.len() {
                if worth(i, Some(j)) > worth(i, of[i]) + 1e-6 && !of.contains(&Some(j)) {
                    of[i] = Some(j);
                    better = true;
                }
            }
        }
    }
    of.into_iter().enumerate().map(|(i, j)| j.map(|j| (shares[i][j], j))).collect()
}

/// Where the pages of the solution are in the PDF, by the wires of both or by the connection points.
type Laid = (Vec<Option<(f64, usize)>>, Fit);

fn by_wires(ours: &[Vec<Line>], theirs: &[Vec<Line>], tags: &[Vec<f64>]) -> Option<Laid> {
    let (long, long_there): (Vec<_>, Vec<_>) = (ours.iter().map(|l| whole(l)).collect(), theirs.iter().map(|l| whole(l)).collect());
    // The two pages with the most in common say how all lie on each other.
    let one = (0..ours.len()).flat_map(|i| (0..theirs.len()).map(move |j| (i, j))).flat_map(|(i, j)| {
        fits(&[(&long[i], &long_there[j])]).into_iter().map(move |fit| (on_lines(fit, &ours[i], &theirs[j]) * ours[i].len() as f64, fit))
    }).max_by(|a, b| a.0.total_cmp(&b.0)).filter(|b| b.0 > 0.0)?.1;
    let of = matching(one, ours, theirs, tags);
    let same: Vec<(&[Upright], &[Upright])> = of.iter().enumerate().filter_map(|(i, o)| o.filter(|o| o.0 >= ON_LINES).map(|o| (&long[i][..], &long_there[o.1][..]))).collect();
    let lie = |fit: Fit| -> f64 { of.iter().enumerate().filter_map(|(i, o)| o.map(|o| on_lines(fit, &ours[i], &theirs[o.1]) * ours[i].len() as f64)).sum() };
    let fit = fits(&same).into_iter().map(|fit| (lie(fit), fit)).reduce(|a, b| if b.0 > a.0 { b } else { a }).map_or(one, |f| f.1);
    Some((matching(fit, ours, theirs, tags), fit))
}

/// The different places of the connection points of each page at which a conductor of the solution ends. No line of the
/// print needs to lead to the others.
fn wired_places(solution: &Source) -> Vec<Vec<Point>> {
    let cell = |p: Point| ((p.0 / PLACE).round() as i64, (p.1 / PLACE).round() as i64);
    solution.pages.iter().map(|page| {
        let ends: HashSet<(i64, i64)> = page.wires.iter().filter_map(|w| Some([*w.points.first()?, *w.points.last()?])).flatten().map(cell).collect();
        let near = |(x, y): (i64, i64)| (-1..=1).any(|dx| (-1..=1).any(|dy| ends.contains(&(x + dx, y + dy))));
        let points = page.placements.iter().flat_map(|q| solution.definitions[&q.definition].pins.iter().map(|pin| cell((q.at.0 + pin.at.0, q.at.1 + pin.at.1))));
        let places: BTreeSet<(i64, i64)> = points.filter(|c| near(*c)).collect();
        places.into_iter().map(|p| (p.0 as f64 * PLACE, p.1 as f64 * PLACE)).collect()
    }).collect()
}

/// The points that are connected with another placement. No line of the print leads to the others: the free side of a
/// terminal has a connection on the circle where nothing is drawn.
fn joined_points(solution: &Source) -> HashSet<(&str, usize)> {
    let ends = solution.connections.iter().map(|c| (&c.a, &c.b)).filter(|(a, b)| a.0 != b.0);
    ends.flat_map(|(a, b)| [a, b]).map(|e| (e.0.as_str(), e.1)).collect()
}

/// The pages of the solution the fit by points is taken from: those with the most.
const LARGEST: usize = 5;

/// How many points of all pages stand at ends of lines of the print, each page of it for one of the solution only: a page
/// full of lines, as a list of parts, has an end for any point.
fn met_in_all(fit: Fit, points: &[Vec<Point>], ends: &[Places]) -> usize {
    let mut all: Vec<(usize, usize, usize)> = points.iter().enumerate().filter(|(_, p)| p.len() >= POINTS).flat_map(|(i, p)| ends.iter().enumerate().map(move |(j, e)| (e.met(fit, p), i, j))).collect();
    all.sort_by_key(|m| (std::cmp::Reverse(m.0), m.1.abs_diff(m.2)));
    let (mut ours, mut theirs) = (HashSet::new(), HashSet::new());
    all.into_iter().map(|(n, i, j)| if !ours.contains(&i) && !theirs.contains(&j) { ours.insert(i); theirs.insert(j); n } else { 0 }).sum()
}

/// Short lines at the ends of conductors that go on elsewhere: the import has no lines of an arrow, and the solution has its
/// point in it.
fn at_ends(got: &Source, page: &openecraft_import::model::Page) -> Vec<Line> {
    let ends = page.placements.iter().filter(|q| got.definitions.get(&q.definition).is_some_and(|d| d.function == Function::Interruption));
    ends.flat_map(|q| [((q.at.0 - ARROW, q.at.1), (q.at.0 + ARROW, q.at.1)), ((q.at.0, q.at.1 - ARROW), (q.at.0, q.at.1 + ARROW))]).collect()
}

fn by_points(solution: &Source, got: &Source, theirs: &[Vec<Line>], tags: &[Vec<f64>]) -> Option<Laid> {
    let joined = joined_points(solution);
    let is_joined = |id: &str, k: usize| joined.is_empty() || joined.contains(&(id, k));
    let points: Vec<BTreeSet<(i64, i64)>> = solution.pages.iter().map(|p| p.placements.iter().flat_map(|q| solution.definitions[&q.definition].pins.iter().enumerate().filter(|(k, _)| is_joined(&q.id, *k)).map(|(_, pin)| (((q.at.0 + pin.at.0) / PLACE).round() as i64, ((q.at.1 + pin.at.1) / PLACE).round() as i64))).collect()).collect();
    let points: Vec<Vec<Point>> = points.into_iter().map(|p| p.into_iter().map(|p| (p.0 as f64 * PLACE, p.1 as f64 * PLACE)).collect()).collect();
    let mut largest: Vec<usize> = (0..points.len()).collect();
    largest.sort_by_key(|i| std::cmp::Reverse(points[*i].len()));
    let most = *largest.first()?;
    // Pages without a wire show no circuit, unless none has one.
    let circuits = got.pages.iter().any(|p| !p.wires.is_empty());
    let ends = |j: usize| theirs[j].iter().flat_map(|l| [l.0, l.1]).collect::<Vec<_>>();
    let shows = |j: &usize| *j < theirs.len() && (!circuits || !got.pages[*j].wires.is_empty());
    // The largest page on each one of the print, and other large ones on that of their number.
    let first = (0..theirs.len()).filter(shows).filter_map(|j| fit_points(&points[most], &ends(j))).collect::<Vec<_>>();
    let mut found: Vec<Fit> = first.iter().max_by_key(|f| f.0).map(|f| f.1).into_iter().collect();
    found.extend(largest.iter().take(LARGEST).copied().filter(shows).filter(|i| points[*i].len() >= POINTS).filter_map(|i| Some(fit_points(&points[i], &ends(i))?.1)));
    let places: Vec<Places> = theirs.iter().map(|l| Places::with(l, &[])).collect();
    let fit = found.into_iter().map(|f| (met_in_all(f, &points, &places), f)).reduce(|a, b| if b.0 > a.0 { b } else { a })?.1;
    // A point is a line without length.
    let ours: Vec<Vec<Line>> = points.into_iter().map(|p| if p.len() >= POINTS { p.into_iter().map(|p| (p, p)).collect() } else { Vec::new() }).collect();
    let theirs: Vec<Vec<Line>> = theirs.iter().zip(&got.pages).map(|(l, page)| l.iter().copied().chain(at_ends(got, page)).collect()).collect();
    Some((matching(fit, &ours, &theirs, tags), fit))
}

struct Ordered {
    /// The pages of the PDF in the order of the solution, those it does not have after them.
    got: Source,
    fit: Fit,
    /// The fit of each page: a print may have another scale on each.
    fits: Vec<Fit>,
    /// How much of the wires or points of the solution is on lines of each page.
    shares: Vec<f64>,
    /// The wires of the solution are drawn as in the PDF.
    wires: bool,
    /// Pages of the PDF that are none of the solution, by their number, with their wires.
    of_pdf: Vec<(usize, usize)>,
}

/// How the solution lies on the PDF. A print may have another order and leave pages out. A solution may join its points
/// without the way of the wires: when no page has them on lines, the points say it.
fn in_order(solution: &Source, got: &Source) -> Option<Ordered> {
    let theirs: Vec<Vec<Line>> = got.pages.iter().map(|p| lines(got, p)).collect();
    let ours: Vec<Vec<Line>> = solution.pages.iter().map(wires).collect();
    let met = |laid: &Laid| laid.0.iter().flatten().any(|o| o.0 >= ON_LINES);
    let tags = tags_in_both(solution, got);
    let drawn = by_wires(&ours, &theirs, &tags);
    let (wires, (mut of, mut fit)) = match drawn {
        Some(laid) if met(&laid) => (true, laid),
        drawn => match (by_points(solution, got, &theirs, &tags), drawn) {
            (Some(laid), other) if met(&laid) || other.is_none() => (false, laid),
            (_, other) => (true, other?),
        },
    };
    let mut fits = vec![fit; got.pages.len().max(ours.len())];
    if wires {
        let points = wired_places(solution);
        let of_wires = |page: &openecraft_import::model::Page| page.wires.iter().filter_map(|w| Some([*w.points.first()?, *w.points.last()?])).flatten().collect::<Vec<Point>>();
        let ends: Vec<Places> = theirs.iter().zip(&got.pages).map(|(l, page)| Places::with(l, &of_wires(page))).collect();
        let sure: Vec<(&[Point], &Places)> = of.iter().zip(&points).filter_map(|(o, p)| o.filter(|o| o.0 >= ON_LINES).map(|o| (&p[..], &ends[o.1]))).collect();
        let there = stepped(fit, &sure);
        if there != fit {
            // The pages were told apart in the wrong place.
            let on_sheet = |of: &[Option<(f64, usize)>]| of.iter().enumerate().filter(|(i, o)| o.is_some_and(|o| on_lines(there, &ours[*i], &theirs[o.1]) >= ON_LINES)).count();
            let again = matching(there, &ours, &theirs, &tags);
            if on_sheet(&again) > on_sheet(&of) {
                of = again;
            }
            fit = there;
        }
        fits.fill(fit);
        // How much of a page of the solution is there by its connection points alone, when it has enough of them.
        let shown = |fit: Fit, i: usize, j: usize| if points[i].len() < SHOWING { 0.0 } else { ends[j].met(fit, &points[i]) as f64 / points[i].len() as f64 };
        let lying = |i: usize, j: usize| {
            let on = points[i].iter().map(|p| fit.at(*p)).filter(|p| theirs[j].iter().any(|l| from_line(*p, *l) <= SAME / 2.0)).count();
            if points[i].len() < SHOWING { 0.0 } else { on as f64 / points[i].len() as f64 }
        };
        for i in 0..of.len() {
            let Some((_, j)) = of[i] else { continue };
            let lines = on_lines(fit, &ours[i], &theirs[j]);
            of[i] = Some((lines.max(shown(fit, i, j)), j));
        }
        let mut taken: HashSet<usize> = of.iter().flatten().filter(|o| o.0 >= ON_LINES).map(|o| o.1).collect();
        for i in 0..of.len() {
            let Some((_, j)) = of[i].filter(|o| o.0 < ON_LINES) else { continue };
            // The page of its number and the one it is likest to.
            let there: BTreeSet<usize> = [i, j].into_iter().filter(|j| *j < theirs.len() && !taken.contains(j)).collect();
            // In the place of all pages its points lie on the lines there.
            if let Some((share, j)) = there.iter().map(|j| (lying(i, *j), *j)).filter(|o| o.0 >= LYING).reduce(|a, b| if b.0 > a.0 { b } else { a }) {
                of[i] = Some((share, j));
                taken.insert(j);
                continue;
            }
            let own = there.into_iter().flat_map(|j| self::fits(&[(&whole(&ours[i])[..], &whole(&theirs[j])[..])]).into_iter().map(move |f| (f, j))).map(|(f, j)| (stepped(f, &[(&points[i][..], &ends[j])]), j)).map(|(f, j)| (shown(f, i, j), f, j)).reduce(|a, b| if b.0 > a.0 { b } else { a });
            // Ways the reader of the solution made up may say nothing of the scale of the page: its points do.
            let by_points = || {
                let all: Vec<Point> = theirs.get(i).filter(|_| points[i].len() >= SHOWING && !taken.contains(&i))?.iter().flat_map(|l| [l.0, l.1]).collect();
                fit_points(&points[i], &all).map(|(_, f)| (shown(f, i, i), f, i)).filter(|o| o.0 >= ON_LINES)
            };
            if let Some((share, own, j)) = own.filter(|o| o.0 >= ON_LINES).or_else(by_points) {
                (of[i], fits[i]) = (Some((share, j)), own);
                taken.insert(j);
            }
        }
        // No page of the print twice.
        for o in &mut of {
            if o.is_some_and(|o| o.0 < ON_LINES && taken.contains(&o.1)) {
                *o = None;
            }
        }
    }
    let of_pdf = got.pages.iter().enumerate().filter(|(j, _)| !of.iter().flatten().any(|o| o.0 >= ON_LINES && o.1 == *j)).map(|(j, page)| (j + 1, page.wires.len())).collect();
    let taken: HashSet<usize> = of.iter().flatten().map(|o| o.1).collect();
    let empty = |p: usize| openecraft_import::model::Page { name: format!("none {p}"), ..Default::default() };
    let mut pages: Vec<_> = of.iter().enumerate().map(|(p, o)| o.map_or_else(|| empty(p), |o| got.pages[o.1].clone())).collect();
    pages.extend(got.pages.iter().enumerate().filter(|p| !taken.contains(&p.0)).map(|p| p.1.clone()));
    fits.resize(pages.len(), fit);
    Some(Ordered { got: Source { pages, ..got.clone() }, fit, fits, shares: of.iter().map(|o| o.map_or(0.0, |o| o.0)).collect(), wires, of_pdf })
}

/// The connections of each page.
fn connections(spots: &[Spot], pages: usize) -> Vec<usize> {
    let mut nets: HashMap<(usize, usize), usize> = HashMap::new();
    for s in spots {
        *nets.entry((s.page, s.sheet)).or_default() += 1;
    }
    let mut out = vec![0; pages];
    for ((page, _), n) in nets {
        out[page] += n - 1;
    }
    out
}

pub fn compare(solution: &Source, got: &Source) -> std::result::Result<Result, String> {
    let truth = joined(solution)?;
    let all = connections(&truth.spots, solution.pages.len());
    let none = || format!("no line of the PDF has the place of a wire of the solution: {} pages with {} connections are not compared", all.len(), all.iter().sum::<usize>());
    let Ordered { got, fit, fits, shares, wires, of_pdf } = in_order(solution, got).ok_or_else(none)?;
    let got = &got;
    let mut compared: Vec<bool> = shares.iter().map(|s| *s >= ON_LINES).collect();
    compared.resize(got.pages.len(), false);

    let mut t = Totals { without_wire: got.connections.len(), ..Totals::default() };
    let left: Vec<usize> = (0..all.len()).filter(|p| !compared[*p]).collect();
    t.left = Left { pages: left.len(), connections: left.iter().map(|p| all[*p]).sum(), without_wire: left.iter().filter(|p| wires && solution.pages[**p].wires.is_empty()).map(|p| all[*p]).sum(), of_pdf };
    let mut own = joined(got)?;
    t.table = table(solution, &truth.spots);
    let a: Vec<Spot> = truth.spots.into_iter().filter(|s| compared[s.page]).collect();
    let b: Vec<Spot> = own.spots.into_iter().filter(|s| compared[s.page]).collect();
    let on_print = |list: Vec<Wire>| -> Vec<Wire> { list.into_iter().filter(|w| compared[w.page]).map(|w| Wire { line: (fits[w.page].at(w.line.0), fits[w.page].at(w.line.1)), ..w }).collect() };
    // Wires the program drew for a table are not those of the print.
    let (sheet, plan) = if wires { (on_print(truth.sheet), on_print(truth.plan)) } else { Default::default() };
    own.sheet.retain(|w| compared[w.page]);
    own.plan.retain(|w| compared[w.page]);
    // The reader of the solution made up the way of a conductor its file has none for: it proves nothing about the wires
    // it happens to cross or to run along, unless the print has all of it.
    let print: Vec<Vec<Line>> = got.pages.iter().enumerate().map(|(p, page)| if compared[p] { lines(got, page) } else { Vec::new() }).collect();
    let printed = |w: &Wire| {
        let (a, b) = w.line;
        let steps = (dist(a, b) / SAME).ceil().max(1.0) as usize;
        (0..=steps).map(|k| k as f64 / steps as f64).all(|t| print[w.page].iter().any(|l| from_line((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t), *l) <= SAME / 2.0))
    };
    let proving = |list: &[Wire]| -> Vec<Wire> { list.iter().filter(|w| printed(w)).map(|w| Wire { ..*w }).collect() };
    let (on_sheet, in_plan) = (overlay(&proving(&sheet), &own.sheet).0, overlay(&proving(&plan), &own.plan).0);
    let none = overlay(&sheet, &own.sheet).1;
    (t.wires, t.wires_unknown) = (sheet.len(), none.len());
    t.wires_found = sheet.iter().filter(|w| !under(w.page, w.line, &own.sheet).is_empty()).count();
    t.list.extend(none.iter().map(|i| &own.sheet[*i]).map(|w| format!("no wire page {} ({:.1}, {:.1}) to ({:.1}, {:.1})", w.page + 1, w.line.0 .0, w.line.0 .1, w.line.1 .0, w.line.1 .1)));
    let mut pairs = matched(&fits, &a, &b);
    along_wires(&fits, solution, &a, &b, &own.sheet, &mut pairs);
    at_arrows(&fits, (solution, &a), (got, &b), &own.sheet, &mut pairs);
    (t.points, t.found) = (a.len(), pairs.iter().flatten().count());
    t.wire_only = a.iter().zip(&pairs).filter(|(s, j)| j.is_none() && got.pages[s.page].wires.iter().any(|w| [w.points[0], w.points[w.points.len() - 1]].iter().any(|e| dist(*e, fits[s.page].at(s.at)) <= SAME))).count();

    let known: HashSet<usize> = pairs.iter().flatten().copied().collect();
    let with_known: HashSet<usize> = known.iter().map(|j| b[*j].sheet).collect();
    let mut sizes: HashMap<usize, usize> = HashMap::new();
    for s in &b {
        *sizes.entry(s.sheet).or_default() += 1;
    }
    for (_, s) in b.iter().enumerate().filter(|(j, _)| !known.contains(j)) {
        t.unknown += 1;
        let joined = sizes[&s.sheet] > 1;
        t.unknown_joined += usize::from(joined);
        t.unknown_with_known += usize::from(with_known.contains(&s.sheet));
        t.list.push(format!("unknown page {} x {:.1} y {:.1}: {}{}", s.page + 1, s.at.0, s.at.1, describe(got, s), if joined { ", joined" } else { "" }));
    }

    let mut pages = Vec::new();
    for p in 0..solution.pages.len() {
        if !compared[p] {
            pages.push(Sheet { on_lines: shares[p], count: None, connections: all[p] });
            continue;
        }
        let here: Vec<usize> = (0..a.len()).filter(|i| a[*i].page == p).collect();
        let points: Vec<_> = here.iter().map(|i| (a[*i].sheet, pairs[*i].map(|j| b[j].sheet))).collect();
        let text = |parts: Vec<Vec<usize>>| parts.iter().map(|part| part.iter().map(|k| {
            let i = here[*k];
            let at = fits[p].at(a[i].at);
            format!("{}{} ({:.1}, {:.1})", describe(solution, &a[i]), if pairs[i].is_none() { " [no point]" } else { "" }, at.0, at.1)
        }).collect::<Vec<_>>().join(", ")).map(|p| if p.is_empty() { "a wire".to_string() } else { p }).collect::<Vec<_>>().join(" | ");
        let (mut split, mut mixed, mut within) = (Vec::new(), Vec::new(), 0);
        let nets: HashSet<usize> = own.sheet.iter().filter(|w| w.page == p).map(|w| w.net).collect();
        let on_page: Vec<(usize, usize)> = on_sheet.iter().copied().filter(|w| nets.contains(&w.1)).collect();
        let c = count(&points, &on_page, &mut |parts| split.push(text(parts)), &mut |parts| {
            within += within_symbol(&parts, |k| a[here[k]].clone());
            mixed.push(text(parts));
        });
        t.within_symbol += within;
        if within > 0 {
            t.list.push(format!("symbol  page {}: {within} of its wrong connections are between the points of one element", p + 1));
        }
        t.list.extend(split.into_iter().map(|l| format!("missing page {} {l}", p + 1)));
        t.list.extend(mixed.into_iter().map(|l| format!("WRONG   page {} {l}", p + 1)));
        t.sheets.add(c);
        pages.push(Sheet { on_lines: shares[p], count: Some(c), connections: all[p] });
    }
    let points: Vec<_> = a.iter().zip(&pairs).map(|(s, j)| (s.plan, j.map(|j| b[j].plan))).collect();
    let mut wrong = Vec::new();
    t.plan = count(&points, &in_plan, &mut |_| {}, &mut |parts| wrong.push(parts.iter().map(|part| part.iter().map(|i| format!("{}/{}", a[*i].page + 1, describe(solution, &a[*i]))).collect::<Vec<_>>().join(", ")).collect::<Vec<_>>().join(" | ")));
    t.list.extend(wrong.into_iter().map(|l| format!("WRONG   plan {l}")));
    names(solution, got, &compared, &a, &b, &pairs, &mut t);
    Ok(Result { fit, pages, totals: t })
}
