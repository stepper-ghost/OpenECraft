//! Joins the conductors that go on on another sheet.
//!
//! An end is joined with one on another sheet only when both refer to each other: the same name, a reference to the
//! sheet of the other one and to the column it stands in, and arrows of opposite directions, or of the same one when no
//! other end can be meant. Where a name is missing, the row must fit too and no other text on the two sheets may refer
//! to the same place; of references without a row both ends must have the only one. In a ladder diagram that counts its
//! lines through all sheets each end names the line of the other one instead. Links of the file must not say otherwise,
//! and two ends whose links show exactly each other need no more than names that agree. All other ends stay without a
//! name; those that may belong together are told, for the questions of the import.

use crate::kinds::Kind;
use crate::labels::{before_row, is_voltage, ladder_line, lines};
use crate::page::{holds, Document, Link, Page, Point, Rect, Text};
use crate::symbols::{Drawing, Interruption};
use crate::wires::Union;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

pub mod names;

/// The part of a sheet its title block is in, and the head with the numbers of the columns.
const TITLE: f64 = 40.0;
const HEAD: f64 = 15.0;
const DEEP_HEAD: f64 = 25.0;
const NUMBER_RIGHT: f64 = 25.0;
const NUMBER_ROW: f64 = 1.5;
const COLUMNS: usize = 4;
/// How far the value of a cell with a sign of the structure stands from it.
const CELL_VALUE: f64 = 5.0;
/// How much nearer to another mark a place on the line between two fields may be.
const FIELD_EDGE: f64 = 1.0;
/// Numbers of sheets at one place of the title blocks: how close they are, their longest, and how many pairs of
/// references prove them.
const SPOT: f64 = 1.0;
const SHEET_DIGITS: usize = 4;
const PROOF: usize = 3;
/// Words before the number of a sheet, and those between it and the number of all sheets.
const SHEET_WORDS: [&str; 11] = ["blatt", "bl", "seite", "sheet", "page", "folio", "foglio", "folha", "hoja", "pagina", "página"];
const OF: [&str; 6] = ["von", "v", "of", "de", "sur", "di"];
/// The longest name in front of a reference in one text with it.
const NAME_LENGTH: usize = 20;
/// The middle of the target of a link from the other end.
const LINK_TARGET: f64 = 3.0;
/// How close to the edge of the sheet the frame of a link ends that was moved or cut to stay on it.
const LINK_EDGE: f64 = 0.5;
/// Farthest the other side of an arrow is from the end of the conductor.
const ARROW: f64 = 8.0;
/// The numbers at the lines of a ladder diagram: how many of them make a column at least, how far they stand off each
/// other's place, the step from one to the next and how even it is.
const RUNGS: usize = 8;
const RUNG_ASIDE: f64 = 1.5;
const RUNG_STEP: std::ops::RangeInclusive<f64> = 2.0..=40.0;
const RUNG_EVEN: f64 = 0.15;
const RUNG_DIGITS: usize = 7;
/// How far an end is from the line its partner names, in lines: a rail begins and ends between two of them.
const OWN_LINE: f64 = 0.75;
/// How far beyond the first and the last line of its column.
const BEYOND_LINES: f64 = 1.5;
/// The reference of an end that only its link pairs.
const LINKED: usize = usize::MAX;

/// The folder of the bookmarks a sheet is in, its structure and its number.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Sheet {
    folder: Option<Vec<String>>,
    structure: String,
    number: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Doubt {
    /// The sheet of a reference is not there, or there are several.
    Target,
    /// Several ends fit.
    Several,
    /// A link of the file leads elsewhere.
    Link,
    /// No reference, but one other end of the same name.
    SameName,
    /// An arrow with the name of its conductor alone, and not just one other that fits.
    NameOnly,
    /// Two of them are joined, though nothing but their name says so.
    ByName,
}

/// The names of the joined ends by their page and index, and what is not clear.
#[derive(Debug, Default)]
pub struct Joined {
    pub names: BTreeMap<(usize, usize), String>,
    pub doubts: Vec<(Doubt, usize)>,
    pub open: Vec<Open>,
    pub bundles: Vec<Bundle>,
    /// The ends without a name that are not joined, by their page and index.
    pub nameless: Vec<(usize, usize)>,
    /// The ends joined by their name alone, by their page and index.
    pub by_name: Vec<[(usize, usize); 2]>,
}

/// Ends of one name that may belong together, by their page and index: the first one is not joined.
#[derive(Clone, Debug, PartialEq)]
pub struct Open {
    pub name: String,
    pub ends: Vec<(usize, usize)>,
}

/// Ends of one sheet and those of another one that each of them may go on at, as all their references lead to each other:
/// nothing tells which goes on at which. By their page and index, with the reference that joined ends are named by.
#[derive(Clone, Debug, PartialEq)]
pub struct Bundle {
    pub name: String,
    pub ends: Vec<(usize, usize)>,
    pub to: Vec<(usize, usize)>,
}

pub(crate) fn number(s: &str) -> String {
    let s = s.trim().trim_start_matches('0');
    if s.is_empty() { "0" } else { s }.to_string()
}

fn digits(s: &str) -> (&str, &str) {
    s.split_at(s.len() - s.trim_start_matches(|c: char| c.is_ascii_digit()).len())
}

fn all_digits(s: &str) -> bool {
    !s.is_empty() && digits(s).1.is_empty()
}

/// `12`, and with sheets put in later: `1.2`, `3.a`, `3a`.
pub fn sheet_number(s: &str) -> bool {
    let mut parts = s.split('.');
    let first = parts.next().unwrap_or_default();
    let (n, letter) = digits(first);
    let one = |s: &str| s.len() == 1 && s.as_bytes()[0].is_ascii_lowercase();
    !n.is_empty() && (letter.is_empty() || one(letter)) && parts.all(|p| all_digits(p) || one(p))
}

/// `=S1.1&EFS/1 Drive` → `=S1.1`, `1`
fn structured(title: &str) -> Option<(String, String)> {
    if !title.starts_with(['=', '+']) {
        return None;
    }
    let k = title.find(|c: char| matches!(c, '&' | '/') || c.is_whitespace())?;
    let (structure, rest) = title.split_at(k);
    // `/13.a` and `/2.1 Drive` are sheets put in later; `/2.1` alone may be a sheet and a column.
    if let Some(r) = rest.strip_prefix('/') {
        let (n, after) = r.split_at(r.find(char::is_whitespace).unwrap_or(r.len()));
        if n.contains('.') && sheet_number(n) && (n.contains(|c: char| c.is_ascii_lowercase()) || !after.trim().is_empty()) {
            return Some((structure.to_string(), number(n)));
        }
    }
    let rest = if rest.starts_with('&') { &rest[..rest.find(char::is_whitespace).unwrap_or(rest.len())] } else { rest };
    let sheet = rest.match_indices('/').take(if rest.starts_with('/') { 1 } else { usize::MAX }).find_map(|(i, _)| {
        let (n, after) = digits(&rest[i + 1..]);
        (!n.is_empty() && !after.starts_with(|c: char| c.is_alphanumeric() || c == '_')).then(|| number(n))
    });
    if rest.starts_with(char::is_whitespace) { None } else { sheet }.map(|n| (structure.to_string(), n))
}

fn in_title_block(page: &Page) -> Option<String> {
    let low: Vec<_> = page.texts.iter().filter(|t| t.at[1] >= page.height - TITLE).collect();
    low.iter().filter(|t| matches!(t.text.trim().to_lowercase().as_str(), "blatt" | "seite" | "sheet" | "page" | "bl.")).find_map(|t| {
        let mut right: Vec<&Text> = low.iter().copied().filter(|u| {
            let d = u.at[0] - t.at[0];
            d > 0.0 && d <= NUMBER_RIGHT && (u.at[1] - t.at[1]).abs() <= NUMBER_ROW && !u.text.trim().is_empty()
        }).collect();
        right.sort_by(|a, b| a.at[0].total_cmp(&b.at[0]));
        // A number with a letter counts only right behind the word.
        right.first().filter(|u| sheet_number(u.text.trim())).or_else(|| right.iter().find(|u| all_digits(u.text.trim()))).map(|u| number(&u.text))
    })
}

/// The structure and the number of a title block with a cell for each part of the structure, `=` above `+`. The number of
/// the sheet stands alone in a row below them, that of all sheets beside another one.
fn structure_block(page: &Page) -> Option<(String, String)> {
    let low: Vec<&Text> = page.texts.iter().filter(|t| t.at[1] >= page.height - TITLE).collect();
    let row = |t: &Text, u: &Text| (t.at[1] - u.at[1]).abs() <= NUMBER_ROW / 2.0;
    let part = |sign: char| -> Option<(&Text, String)> {
        let mut found = low.iter().filter(|t| t.text.trim().starts_with(sign) && !t.text.contains(['/', '&']) && !t.text.trim()[1..].contains(['=', '+', ' ']));
        let (t, None) = (found.next()?, found.next()) else { return None };
        if t.text.trim().len() > 1 {
            return Some((t, t.text.trim().to_string()));
        }
        let beside = low.iter().filter(|u| row(t, u) && (0.1..=CELL_VALUE).contains(&(u.at[0] - t.at[0]))).min_by(|a, b| a.at[0].total_cmp(&b.at[0]));
        Some((t, beside.map_or(String::new(), |u| format!("{sign}{}", u.text.trim()))))
    };
    let ((above, function), (below, place)) = (part('=')?, part('+')?);
    if below.at[1] <= above.at[1] || (below.at[0] - above.at[0]).abs() > NUMBER_ROW {
        return None;
    }
    let numbers: Vec<&&Text> = low.iter().filter(|t| t.at[0] > above.at[0] && t.at[1] > above.at[1] + NUMBER_ROW / 2.0 && t.text.trim().split([' ', '/']).any(sheet_number)).collect();
    let mut alone = numbers.iter().filter(|t| sheet_number(t.text.trim()) && numbers.iter().filter(|u| row(t, u)).count() == 1);
    let (t, None) = (alone.next()?, alone.next()) else { return None };
    Some((function + &place, number(&t.text)))
}

/// The sheets by their bookmarks, else by the title block.
fn sheets(doc: &Document) -> HashMap<usize, Sheet> {
    let mut out: HashMap<usize, Sheet> = HashMap::new();
    let mut path: Vec<(usize, String)> = Vec::new();
    for b in &doc.bookmarks {
        let title = b.title.trim();
        while path.last().is_some_and(|p| p.0 >= b.level) {
            path.pop();
        }
        let folder: Vec<String> = path.iter().map(|p| p.1.clone()).collect();
        path.push((b.level, title.to_string()));
        let Some(page) = b.page.filter(|p| !out.contains_key(p)) else { continue };
        if let Some((structure, number)) = structured(title) {
            out.insert(page, Sheet { folder: Some(Vec::new()), structure, number });
            continue;
        }
        // `0002 : Drive`
        let (n, rest) = digits(title);
        if !n.is_empty() && rest.trim_start().starts_with(':') {
            out.insert(page, Sheet { folder: Some(folder), structure: String::new(), number: number(n) });
        }
    }
    for (p, page) in doc.pages.iter().enumerate() {
        if out.contains_key(&p) {
            continue;
        }
        if let Some((structure, number)) = structure_block(page) {
            out.insert(p, Sheet { folder: None, structure, number });
        } else if let Some(number) = in_title_block(page) {
            out.insert(p, Sheet { folder: None, structure: String::new(), number });
        }
    }
    out
}

/// The pages with the structure and the number of their sheets, as bookmarks or title blocks name them.
pub(crate) fn sheet_places(doc: &Document) -> Vec<(usize, String, String)> {
    sheets(doc).into_iter().map(|(p, s)| (p, s.structure, s.number)).collect()
}

/// The place a reference names; the row is often missing.
#[derive(Debug, PartialEq)]
struct Place {
    structure: String,
    sheet: String,
    column: String,
    row: String,
}

/// `2L/3.2` and `PE/=F1.E0/1.2` → the name of the conductor and the reference behind it.
fn named(text: &str) -> Option<(&str, &str)> {
    let (name, reference) = text.split_once('/').map(|(a, b)| (a.trim(), b.trim())).filter(|_| target(text, "").is_none())?;
    (name.chars().count() <= NAME_LENGTH && name.contains(char::is_alphabetic) && target(reference, "").is_some()).then_some((name, reference))
}

/// The number of the sheet behind its word: `Bl. 1 v. 5`, `Folio: 8 / 98`.
fn worded(text: &str) -> Option<(String, String)> {
    let parts: Vec<&str> = text.split(|c: char| c.is_whitespace() || matches!(c, ':' | '/')).map(|p| p.trim_end_matches('.')).filter(|p| !p.is_empty()).collect();
    let k = parts.iter().position(|p| SHEET_WORDS.contains(&p.to_lowercase().as_str()))?;
    let n = parts.get(k + 1).filter(|n| sheet_number(n))?;
    let alone = match parts[k + 2..] {
        [] => true,
        [all] => all_digits(all),
        [of, all] => OF.contains(&of.to_lowercase().as_str()) && all_digits(all),
        _ => false,
    };
    alone.then(|| (parts[k].to_lowercase(), number(n)))
}

/// The structure a title block names, `=F1.E0`, alone or at the end of a text. None where there are several.
fn named_structure(page: &Page) -> Option<String> {
    let low = page.texts.iter().filter(|t| t.at[1] >= page.height - TITLE);
    let found: BTreeSet<&str> = low.filter_map(|t| t.text.split_whitespace().next_back()).filter(|s| s.strip_prefix('=').is_some_and(|r| r.starts_with(|c: char| c.is_ascii_alphanumeric()) && r.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_')))).collect();
    if found.len() == 1 { found.first().map(|s| s.to_string()) } else { None }
}

/// What a reference on a sheet leads to: `/2.2`, `=.7/6.0` (below the structure of the sheet), `+P1/1.6`, `3.0`.
fn target(reference: &str, own: &str) -> Option<Place> {
    let (s, row) = before_row(reference).unwrap_or((reference.trim(), ""));
    let (structure, rest) = if s.starts_with(['=', '+']) { s.split_at(s.find(|c: char| c == '/' || c.is_whitespace())?) } else { ("", s) };
    let rest = rest.trim_start();
    let (sheet, column) = rest.strip_prefix('/').unwrap_or(rest).trim_start().rsplit_once('.')?;
    if !sheet_number(sheet) || !all_digits(column) {
        return None;
    }
    let structure = match structure {
        "" => own.to_string(),
        s if (s.starts_with("=.") || s.starts_with("+.")) && !own.is_empty() => format!("{}{}", own.split('.').next().unwrap_or(own), &s[1..]),
        s => s.to_string(),
    };
    Some(Place { structure, sheet: number(sheet), column: column.to_string(), row: row.to_string() })
}

/// A structure with only one of its parts, `+P1`, with the other one of the sheet it stands on.
pub(crate) fn completed(structure: &str, own: &str) -> Option<String> {
    let parts = |s: &str| -> Option<[String; 2]> {
        let k = s.find('+').unwrap_or(s.len());
        let (function, place) = s.split_at(k);
        ((function.is_empty() || function.starts_with('=')) && !place[place.len().min(1)..].contains(['=', '+'])).then(|| [function.to_string(), place.to_string()])
    };
    let ([function, place], [f, p]) = (parts(structure)?, parts(own)?);
    let whole = [if function.is_empty() { f } else { function }, if place.is_empty() { p } else { place }].concat();
    (whole != structure).then_some(whole)
}

/// The same sheet number in the folder of another place: `+P1` in place of the only `+…` in the path.
fn other_folder(own: &Sheet, structure: &str, number: &str) -> Option<Sheet> {
    let single = |s: &str| s.starts_with(['=', '+']) && !s[1..].contains(['=', '+']);
    let sign = structure.chars().next().filter(|_| single(structure) && structure.len() > 1)?;
    let mut folder = own.folder.clone().filter(|_| own.structure.is_empty())?;
    let mut same = folder.iter_mut().filter(|f| f.starts_with(sign) && single(f));
    let (one, None) = (same.next()?, same.next()) else { return None };
    *one = structure.to_string();
    Some(Sheet { folder: Some(folder), structure: String::new(), number: number.to_string() })
}

/// The middles of the rising numbers in the head of the sheet.
pub(crate) fn columns(page: &Page) -> Vec<(f64, String)> {
    let numbers = |within: &dyn Fn(&Text) -> bool| -> Vec<(f64, u32, String)> {
        page.texts.iter().filter(|t| within(t)).filter_map(|t| {
            let s = t.text.trim();
            let n = s.parse().ok().filter(|_| all_digits(s) && s.len() <= 2)?;
            Some((t.at[0] + t.width / 2.0, n, s.to_string()))
        }).collect()
    };
    let mut head = numbers(&|t| t.at[1] <= HEAD);
    if head.is_empty() {
        // On a sheet with a margin, the first row of numbers.
        let first = page.texts.iter().filter(|t| t.at[1] <= DEEP_HEAD && all_digits(t.text.trim())).map(|t| t.at[1]).fold(f64::MAX, f64::min);
        head = numbers(&|t| (t.at[1] - first).abs() <= NUMBER_ROW);
    }
    head.sort_by(|a, b| a.0.total_cmp(&b.0));
    if head.len() < COLUMNS || head.windows(2).any(|w| w[0].1 >= w[1].1) {
        return Vec::new();
    }
    head.into_iter().map(|h| (h.0, h.2)).collect()
}

/// The middles of the letters at the left edge of the sheet, from `A` on without a gap.
fn rows(page: &Page) -> Vec<(f64, String)> {
    let mut edge: Vec<(f64, String)> = page.texts.iter().filter(|t| t.at[0] <= DEEP_HEAD).filter(|t| matches!(t.text.trim().as_bytes(), [b'A'..=b'Z'])).map(|t| (t.bounds(), t)).map(|(r, t)| ((r[1] + r[3]) / 2.0, t.text.trim().to_string())).collect();
    edge.sort_by(|a, b| a.0.total_cmp(&b.0));
    if edge.len() < COLUMNS || edge.iter().zip(b'A'..).any(|(e, c)| e.1.as_bytes() != [c]) {
        return Vec::new();
    }
    edge
}

/// How often each reference stands on a sheet.
fn targets(page: &Page) -> HashMap<String, usize> {
    let mut out = HashMap::new();
    for l in lines(&page.texts) {
        *out.entry(l.text.trim().to_string()).or_default() += 1;
    }
    out
}

/// `=S1.0-L1` → `-L1`
fn short(name: &str) -> &str {
    let s = name.trim();
    if s.starts_with(['=', '+']) { s.find('-').map_or(s, |k| &s[k..]) } else { s }
}

/// `-L1` and `L1` are one name, `-24V` and `24V` are not.
fn same_name(a: &str, b: &str) -> bool {
    fn bare(s: &str) -> &str {
        let s = short(s);
        s.strip_prefix('-').filter(|r| r.starts_with(|c: char| c.is_alphabetic())).unwrap_or(s)
    }
    bare(a) == bare(b)
}

/// The name with what the sheet leaves out because it is its own.
fn full(structure: &str, name: &str) -> String {
    if structure.is_empty() || matches!(name, "" | "+" | "-") {
        name.to_string()
    } else if name.starts_with('-') {
        format!("{structure}{name}")
    } else if name.starts_with('+') && !is_voltage(name) && structure.starts_with('=') {
        format!("{}{name}", structure.split('+').next().unwrap_or(structure))
    } else {
        name.to_string()
    }
}

fn link_at(links: &[Link], p: Point) -> Option<&Link> {
    let off = |l: &&Link| ((l.bounds[0] + l.bounds[2]) / 2.0 - p[0]).abs() + ((l.bounds[1] + l.bounds[3]) / 2.0 - p[1]).abs();
    links.iter().filter(|l| holds(l.bounds, p, 0.0)).min_by(|a, b| off(a).total_cmp(&off(b)))
}

/// Where on the sheet the place is that a link shows with this frame: in its middle. Of a frame that would leave the
/// sheet programs move or cut the side beyond the edge, then the place is anywhere between this side and the middle.
fn shown(frame: Rect, page: &Page) -> Rect {
    let mut out = [0.0; 4];
    for (k, long) in [page.width, page.height].into_iter().enumerate() {
        let (from, to) = (frame[k], frame[k + 2]);
        let middle = (from + to) / 2.0;
        let least = if from.abs() <= LINK_EDGE { from } else { middle };
        let most = if (to - long).abs() <= LINK_EDGE { to } else { middle };
        (out[k], out[k + 2]) = (least - LINK_TARGET, most + LINK_TARGET);
    }
    out
}

/// The link of an end: the one over its arrow, else the one over its texts.
fn link_of<'a>(page: &'a Page, of: &Interruption) -> Option<&'a Link> {
    if let Some(link) = link_at(&page.links, of.at) {
        return Some(link);
    }
    let mut found = of.texts.iter().filter_map(|t| page.texts.get(*t)).filter_map(|t| {
        let r = t.bounds();
        link_at(&page.links, [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0])
    });
    let first = found.next()?;
    found.all(|l| l.page == first.page && l.frame == first.frame).then_some(first)
}

/// For each end the one on another sheet that its link shows, when it is the only one there and its own link shows this
/// end. That is what the program knew of the conductor, so it needs no number of a sheet, no column and no row.
fn linked(doc: &Document, drawings: &[Option<Drawing>], kinds: &[Kind]) -> Vec<Option<usize>> {
    let ends: Vec<(usize, &Interruption)> = drawings.iter().enumerate().flat_map(|(p, d)| d.iter().flat_map(|d| &d.interruptions).map(move |i| (p, i))).collect();
    let to: Vec<Option<usize>> = ends.iter().map(|(p, of)| {
        let link = link_of(&doc.pages[*p], of).filter(|_| kinds[*p] == Kind::Circuit)?;
        let page = link.page.filter(|q| q != p && kinds.get(*q) == Some(&Kind::Circuit))?;
        // A frame that may show a whole part of the sheet proves nothing.
        let place = shown(link.frame?, &doc.pages[page]);
        if (place[2] - place[0]).min(place[3] - place[1]) > 2.0 * LINK_TARGET + LINK_EDGE {
            return None;
        }
        let mut there = (0..ends.len()).filter(|k| ends[*k].0 == page && holds(place, ends[*k].1.at, 0.0));
        let (one, None) = (there.next()?, there.next()) else { return None };
        Some(one)
    }).collect();
    let agree = |a: &Interruption, b: &Interruption| {
        let [x, y] = [a, b].map(|i| i.name.iter().flat_map(|n| n.split_whitespace()).collect::<String>());
        match (x.is_empty(), y.is_empty()) {
            (true, true) => !a.target.trim().is_empty() && !b.target.trim().is_empty(),
            (false, false) => same_name(&x, &y),
            _ => true,
        }
    };
    to.iter().enumerate().map(|(k, other)| other.filter(|o| to[*o] == Some(k) && agree(ends[k].1, ends[*o].1))).collect()
}

/// A column of numbers that count the lines of a ladder diagram: its place, its first number, where that stands, the step
/// to the next one and how many there are.
#[derive(Clone, Debug)]
struct Rungs {
    x: f64,
    first: u32,
    top: f64,
    step: f64,
    count: u32,
}

/// The columns of numbers on a sheet that rise by one from line to line downwards at even steps.
fn rungs(page: &Page) -> Vec<Rungs> {
    let mut by: BTreeMap<u32, Vec<(Point, usize)>> = BTreeMap::new();
    for (k, t) in page.texts.iter().enumerate().filter(|t| t.1.angle.abs() < 0.5) {
        let s = t.text.trim();
        if all_digits(s) && s.len() <= RUNG_DIGITS {
            let r = t.bounds();
            by.entry(s.parse().unwrap_or_default()).or_default().push(([(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0], k));
        }
    }
    let at = |n: u32| by.get(&n).map_or(&[][..], Vec::as_slice);
    let (mut out, mut used) = (Vec::new(), HashSet::new());
    for (&first, all) in &by {
        for start in all {
            for second in at(first + 1) {
                let step = second.0[1] - start.0[1];
                if used.contains(&start.1) || (second.0[0] - start.0[0]).abs() > RUNG_ASIDE || !RUNG_STEP.contains(&step) {
                    continue;
                }
                let mut run = vec![*start, *second];
                while let Some(next) = at(first + run.len() as u32).iter().find(|n| run.last().is_some_and(|l| (n.0[0] - l.0[0]).abs() <= RUNG_ASIDE && (n.0[1] - l.0[1] - step).abs() <= RUNG_EVEN * step)) {
                    run.push(*next);
                }
                if run.len() < RUNGS || run.iter().any(|n| used.contains(&n.1)) {
                    continue;
                }
                used.extend(run.iter().map(|n| n.1));
                let (count, last) = (run.len(), run[run.len() - 1].0);
                out.push(Rungs { x: run.iter().map(|n| n.0[0]).sum::<f64>() / count as f64, first, top: start.0[1], step: (last[1] - start.0[1]) / (count - 1) as f64, count: count as u32 });
            }
        }
    }
    out
}

/// For each end the one that goes on at its line, in a drawing that counts its lines through all sheets: each names the
/// line of the other, one leads there and the other comes from there, no other end can be meant, and names agree. A
/// number that counts lines in two places proves nothing.
fn by_lines(doc: &Document, drawings: &[Option<Drawing>], kinds: &[Kind]) -> Vec<Option<usize>> {
    let ends: Vec<(usize, &Interruption)> = drawings.iter().enumerate().flat_map(|(p, d)| d.iter().flat_map(|d| &d.interruptions).map(move |i| (p, i))).collect();
    if !ends.iter().any(|e| ladder_line(&e.1.target).is_some()) {
        return vec![None; ends.len()];
    }
    let columns: Vec<Vec<Rungs>> = doc.pages.iter().map(rungs).collect();
    let mut uses: HashMap<u32, usize> = HashMap::new();
    for n in columns.iter().flatten().flat_map(|c| c.first..c.first + c.count) {
        *uses.entry(n).or_default() += 1;
    }
    // The line named, whether the conductor leads there, and its own line.
    let refers: Vec<Option<(f64, bool, f64)>> = ends.iter().map(|(p, of)| {
        let (line, _) = ladder_line(&of.target).filter(|_| kinds[*p] == Kind::Circuit)?;
        // On a sheet with two columns that to the left of the end.
        let own = columns[*p].iter().filter(|c| c.x <= of.at[0]).max_by(|a, b| a.x.total_cmp(&b.x))?;
        let at = (of.at[1] - own.top) / own.step;
        let once = (own.first..own.first + own.count).all(|n| uses[&n] == 1);
        (once && (-BEYOND_LINES..f64::from(own.count) - 1.0 + BEYOND_LINES).contains(&at)).then(|| (f64::from(line), of.leaves, f64::from(own.first) + at))
    }).collect();
    let agree = |a: &Interruption, b: &Interruption| a.name.is_none() || b.name.is_none() || a.name == b.name;
    let partner = |k: usize| -> Option<usize> {
        let (line, leaves, own) = refers[k]?;
        let mut fit = (0..ends.len()).filter(|o| *o != k && refers[*o].is_some_and(|r| r.1 != leaves && (r.0 - own).abs() <= OWN_LINE && (line - r.2).abs() <= OWN_LINE) && agree(ends[k].1, ends[*o].1));
        let (one, None) = (fit.next()?, fit.next()) else { return None };
        Some(one)
    };
    let to: Vec<Option<usize>> = (0..ends.len()).map(partner).collect();
    to.iter().enumerate().map(|(k, other)| other.filter(|o| to[*o] == Some(k))).collect()
}

struct End<'a> {
    page: usize,
    index: usize,
    of: &'a Interruption,
    /// The name in front of the reference in one text with it.
    inside: Option<&'a str>,
    /// The far side of its arrow: some programs name the place of the arrow and not that of the end.
    far: Point,
    /// The pages and the places there it refers to.
    to: Vec<(usize, Place)>,
}

impl End<'_> {
    fn name(&self) -> &str {
        self.inside.or(self.of.name.as_deref()).unwrap_or_default()
    }
}

/// The side of the arrow of an end that is farthest from it, in the row or the column of the end.
fn far_side(page: &Page, of: &Interruption) -> Point {
    let [x, y] = of.at;
    let Some(r) = page.paths.get(of.path).and_then(crate::page::Path::bounds) else { return of.at };
    [[r[0], y], [r[2], y], [x, r[1]], [x, r[3]]].into_iter().max_by(|a, b| crate::page::dist(*a, of.at).total_cmp(&crate::page::dist(*b, of.at))).filter(|p| crate::page::dist(*p, of.at) <= ARROW).unwrap_or(of.at)
}

/// The ends that refer to each other when the sheets have these numbers.
struct Pairs<'a> {
    ends: Vec<End<'a>>,
    pairs: Vec<(usize, usize)>,
    doubts: Vec<(Doubt, usize)>,
}

/// The numbers in the head of a sheet and the letters at its left edge.
struct Grid {
    columns: Vec<(f64, String)>,
    rows: Vec<(f64, String)>,
    /// How often a text refers to the same place.
    targets: HashMap<String, usize>,
}

/// The place is in the field of this mark, or on the line between it and the next one. Without marks it may be.
pub(crate) fn in_field(marks: &[(f64, String)], at: f64, mark: &str) -> bool {
    let least = marks.iter().map(|m| (m.0 - at).abs()).fold(f64::MAX, f64::min);
    marks.is_empty() || marks.iter().any(|m| m.1 == mark && (m.0 - at).abs() <= least + FIELD_EDGE)
}

impl Grid {
    /// The place `to` may be that of a point: its column, and its row where the reference names one.
    fn holds(&self, to: &Place, p: Point) -> bool {
        let any = to.column == "0" && !self.columns.iter().any(|c| c.1 == "0");
        (any || in_field(&self.columns, p[0], &to.column)) && (to.row.is_empty() || in_field(&self.rows, p[1], &to.row))
    }
}

/// The reference `to` leads to the end `b`, or with `arrow` to the far side of its arrow.
fn leads(grids: &[Grid], to: &(usize, Place), b: &End, arrow: bool) -> bool {
    to.0 == b.page && (grids[b.page].holds(&to.1, b.of.at) || arrow && grids[b.page].holds(&to.1, b.far))
}

/// The link of the end `a` leads elsewhere than to `b`.
fn against(doc: &Document, a: &End, b: &End) -> bool {
    link_at(&doc.pages[a.page].links, a.of.at).is_some_and(|l| {
        // The link of an end with several references is that of one of them.
        if a.to.len() > 1 {
            return !a.to.iter().any(|t| l.page == Some(t.0));
        }
        l.page != Some(b.page) || l.frame.is_some_and(|r| !holds(shown(r, &doc.pages[b.page]), b.of.at, 0.0))
    })
}

/// The pairs by the references and by the links of the file, `linked`.
fn pairs<'a>(doc: &Document, drawings: &'a [Option<Drawing>], kinds: &[Kind], sheets: &HashMap<usize, Sheet>, grids: &[Grid], linked: &[Option<usize>]) -> Pairs<'a> {
    let by_link = |k: usize| linked.get(k).copied().flatten();
    let mut doubts = Vec::new();
    let mut pages: HashMap<&Sheet, Vec<usize>> = HashMap::new();
    for (p, s) in sheets {
        pages.entry(s).or_default().push(*p);
    }
    let mut ends = Vec::new();
    for (page, d) in drawings.iter().enumerate() {
        for (index, of) in d.iter().flat_map(|d| &d.interruptions).enumerate() {
            let own = sheets.get(&page).filter(|_| kinds[page] == Kind::Circuit);
            let known = by_link(ends.len()).is_some();
            let inside = named(&of.target);
            let to = std::iter::once(inside.map_or(of.target.as_str(), |n| n.1)).chain(of.more.iter().map(String::as_str)).filter_map(|reference| {
                let own = own?;
                let mut place = target(reference, &own.structure)?;
                let there = |s: &Sheet| pages.get(s).cloned().unwrap_or_default();
                let mut found = there(&Sheet { folder: own.folder.clone(), structure: place.structure.clone(), number: place.sheet.clone() });
                if found.is_empty() {
                    found = other_folder(own, &place.structure, &place.sheet).map(|s| there(&s)).unwrap_or_default();
                }
                if found.is_empty() {
                    if let Some(whole) = completed(&place.structure, &own.structure) {
                        found = there(&Sheet { folder: own.folder.clone(), structure: whole.clone(), number: place.sheet.clone() });
                        place.structure = whole;
                    }
                }
                if let [p] = found[..] {
                    return Some((p, place));
                }
                if !known {
                    doubts.push((Doubt::Target, page));
                }
                None
            }).collect();
            ends.push(End { page, index, of, inside: inside.map(|n| n.0), far: far_side(&doc.pages[page], of), to });
        }
    }
    let mut referring: HashMap<(usize, &str), usize> = HashMap::new();
    for e in &ends {
        *referring.entry((e.page, e.of.target.trim())).or_default() += 1;
    }
    // The reference stands on the sheet at recognised ends only: no other end can be meant, also none that was not
    // recognised.
    let only = |e: &End| matches!(&e.to[..], [(_, to)] if !to.row.is_empty()) && !grids[e.page].columns.is_empty() && !grids[e.page].rows.is_empty() && grids[e.page].targets.get(e.of.target.trim()) == referring.get(&(e.page, e.of.target.trim()));
    let nameless = |a: &End, b: &End| a.name().is_empty() || b.name().is_empty();
    // A reference without a row, and how often it stands on its sheet: it means one end only when it stands there once.
    // That two of several ends stand at one height does not tell that they are one conductor.
    let without_row = |e: &End| matches!(&e.to[..], [(_, to)] if to.row.is_empty()) && !grids[e.page].columns.is_empty();
    let once = |e: &End| grids[e.page].targets.get(e.of.target.trim()) == Some(&1);
    let one_place = |a: &End, b: &End| without_row(a) && without_row(b) && once(a) && once(b);
    // Several conductors of a bundle have one text of name and reference: only one that stands there once tells enough.
    let clear = |a: &End, b: &End| a.inside.is_none() && b.inside.is_none() || once(a) && once(b);
    let same = |a: &End, b: &End| if nameless(a, b) { only(a) && only(b) || one_place(a, b) } else { same_name(a.name(), b.name()) && clear(a, b) };
    // Nothing is left to find for an end with one reference and the other end by its link.
    let settled = |k: usize| by_link(k).is_some() && ends[k].of.more.is_empty();
    // The two ends of a pair, each with which of its references leads to the other one.
    let mut pairs: Vec<[(usize, usize); 2]> = (0..ends.len()).filter_map(|i| by_link(i).filter(|j| i < *j).map(|j| [(i, LINKED), (j, LINKED)])).collect();
    for (i, a) in ends.iter().enumerate().filter(|e| !settled(e.0)) {
        for (k, to) in a.to.iter().enumerate() {
            // Without names all that may be meant count, with them the arrows only when no end is at the place.
            let there = |arrow: bool| -> Vec<(usize, usize)> {
                let others = ends.iter().enumerate().filter(|(j, b)| *j != i && !settled(*j) && leads(grids, to, b, arrow || nameless(a, b)) && same(a, b));
                others.flat_map(|(j, b)| b.to.iter().enumerate().filter(move |(_, t)| leads(grids, t, a, arrow || nameless(a, b))).map(move |(n, _)| (j, n))).collect()
            };
            let back = Some(there(false)).filter(|b| !b.is_empty()).unwrap_or_else(|| there(true));
            let mut found: Vec<(usize, usize)> = back.iter().copied().filter(|(j, _)| ends[*j].of.leaves != a.of.leaves).collect();
            if found.is_empty() {
                // Some plans draw both arrows into the conductor: with names, the references that agree tell enough.
                found = back.into_iter().filter(|(j, _)| !nameless(a, &ends[*j])).collect();
            }
            match found[..] {
                [] => {}
                [other] => {
                    let pair = [(i, k).min(other), (i, k).max(other)];
                    if !pairs.contains(&pair) {
                        pairs.push(pair);
                    }
                }
                _ => doubts.push((Doubt::Several, a.page)),
            }
        }
    }
    let mut uses: HashMap<(usize, usize), usize> = HashMap::new();
    for one in pairs.iter().flatten() {
        *uses.entry(*one).or_default() += 1;
    }
    pairs.retain(|&[one, other]| {
        let (a, b) = (one.0, other.0);
        let doubt = if uses[&one] > 1 || uses[&other] > 1 {
            Doubt::Several
        } else if against(doc, &ends[a], &ends[b]) || against(doc, &ends[b], &ends[a]) {
            Doubt::Link
        } else {
            return true;
        };
        doubts.push((doubt, ends[a].page));
        false
    });
    let mut pairs: Vec<(usize, usize)> = pairs.into_iter().map(|[a, b]| (a.0, b.0)).collect();
    pairs.sort_unstable();
    pairs.dedup();
    Pairs { ends, pairs, doubts }
}

/// The ends that are not joined, each group with all it may belong to: those of the same full name, and those of its name
/// on the sheets it refers to. Of ends joined already one stands for all.
fn open(ends: &[End], pairs: &[(usize, usize)], kinds: &[Kind], sheets: &HashMap<usize, Sheet>) -> Vec<Open> {
    let named: Vec<usize> = (0..ends.len()).filter(|k| kinds[ends[*k].page] == Kind::Circuit && !ends[*k].name().trim().is_empty()).collect();
    let mut on: HashMap<usize, Vec<usize>> = HashMap::new();
    for &k in &named {
        on.entry(ends[k].page).or_default().push(k);
    }
    let (mut alike, mut joined) = (Union::new(ends.len()), Union::new(ends.len()));
    let (mut names, mut nets) = (HashMap::new(), HashMap::new());
    for &k in &named {
        let e = &ends[k];
        let structure = sheets.get(&e.page).map_or("", |s| s.structure.as_str());
        // The sign of a pole is the name of many conductors.
        if !matches!(e.name().trim(), "+" | "-") {
            alike.join(k, *names.entry(full(structure, e.name())).or_insert(k));
        }
        joined.join(k, *nets.entry((e.page, e.of.net)).or_insert(k));
        for other in e.to.iter().filter_map(|t| on.get(&t.0)).flatten().filter(|o| same_name(e.name(), ends[**o].name())) {
            alike.join(k, *other);
        }
    }
    let mut paired = HashSet::new();
    for &(a, b) in pairs {
        joined.join(a, b);
        paired.extend([a, b]);
    }
    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for &k in &named {
        groups.entry(alike.find(k)).or_default().push(k);
    }
    let mut out: Vec<Open> = groups.into_values().filter_map(|mut group| {
        group.sort_by_key(|k| (paired.contains(k), *k));
        let first = *group.first().filter(|k| !paired.contains(*k))?;
        let mut told = HashSet::new();
        let all: Vec<(usize, usize)> = group.iter().filter(|k| told.insert(joined.find(**k))).map(|k| (ends[*k].page, ends[*k].index)).collect();
        (all.len() > 1).then(|| Open { name: short(ends[first].name()).to_string(), ends: all })
    }).collect();
    out.sort_by_key(|o| o.ends[0]);
    out
}

/// The ends that are not joined, each with all on the other sheet that it may go on at, one of the two without a name and
/// their references leading to each other. Those with the same choice are told together, from the first of the two sheets.
/// Not told is a single one that fits a single one: the end it goes on at may be one that was not recognised.
fn bundles(doc: &Document, ends: &[End], pairs: &[(usize, usize)], grids: &[Grid]) -> Vec<Bundle> {
    let paired: HashSet<usize> = pairs.iter().flat_map(|p| [p.0, p.1]).collect();
    // Without the numbers of the columns every end of the sheet would fit.
    let single = |e: &End| e.to.len() == 1 && e.of.more.is_empty() && !grids[e.page].columns.is_empty();
    let free: Vec<usize> = (0..ends.len()).filter(|k| !paired.contains(k) && single(&ends[*k])).collect();
    let fits = |a: &End, b: &End| {
        a.page != b.page && a.of.leaves != b.of.leaves && (a.name().is_empty() || b.name().is_empty())
            && leads(grids, &a.to[0], b, true) && leads(grids, &b.to[0], a, true) && !against(doc, a, b) && !against(doc, b, a)
    };
    let mut times: HashMap<usize, usize> = HashMap::new();
    let mut found: BTreeMap<(usize, Vec<usize>), Vec<usize>> = BTreeMap::new();
    for &a in free.iter().filter(|a| ends[**a].page < ends[**a].to[0].0) {
        let to: Vec<usize> = free.iter().copied().filter(|b| fits(&ends[a], &ends[*b])).collect();
        for b in &to {
            *times.entry(*b).or_default() += 1;
        }
        if !to.is_empty() {
            found.entry((ends[a].page, to)).or_default().push(a);
        }
    }
    let of = |all: &[usize]| all.iter().map(|k| (ends[*k].page, ends[*k].index)).collect::<Vec<_>>();
    let mut out: Vec<Bundle> = found.into_iter().filter(|((_, to), _)| to.len() > 1 || to.iter().any(|b| times[b] > 1)).map(|((_, to), all)| {
        // Named as those that are joined: by the place the conductor comes from.
        let from = if ends[all[0]].of.leaves { to[0] } else { all[0] };
        Bundle { name: ends[from].of.target.trim().to_string(), ends: of(&all), to: of(&to) }
    }).collect();
    out.sort_by_key(|b| b.ends[0]);
    out
}

/// How often the references of sheets with these numbers lead to each other, and which do.
type Way = (usize, BTreeSet<(usize, usize)>, HashMap<usize, Sheet>);

/// The numbers of the sheets where no bookmark and no title block with clear cells tells them: numbers that stand at
/// one place of the title blocks or behind one word there, or the order of the pages; each of them also as the number
/// within the structure the title block names, where numbers may repeat. Only those are right with which the references
/// of the sheets lead to each other, more often than with all others.
fn proved(doc: &Document, drawings: &[Option<Drawing>], kinds: &[Kind], grids: &[Grid], circuits: &[usize]) -> HashMap<usize, Sheet> {
    let mut found: BTreeMap<(i64, i64), BTreeMap<usize, String>> = BTreeMap::new();
    let mut words: BTreeMap<String, BTreeMap<usize, BTreeSet<String>>> = BTreeMap::new();
    let structures: BTreeMap<usize, String> = circuits.iter().filter_map(|p| Some((*p, named_structure(&doc.pages[*p])?))).collect();
    for &p in circuits {
        let page = &doc.pages[p];
        for (word, n) in page.texts.iter().filter(|t| t.at[1] >= page.height - TITLE).filter_map(|t| worded(&t.text)) {
            words.entry(word).or_default().entry(p).or_default().insert(n);
        }
        for t in page.texts.iter().filter(|t| t.at[1] >= page.height - TITLE && sheet_number(t.text.trim()) && t.text.trim().len() <= SHEET_DIGITS) {
            // Numbers of different length begin, end or have their middle at one place.
            for (k, x) in [t.at[0], t.at[0] + t.width / 2.0, t.at[0] + t.width].into_iter().enumerate() {
                found.entry(((x / SPOT).round() as i64 * 3 + k as i64, (t.at[1] / SPOT).round() as i64)).or_default().insert(p, number(&t.text));
            }
        }
    }
    let order = circuits.iter().map(|p| (*p, (p + 1).to_string())).collect();
    let words = words.into_values().map(|w| w.into_iter().filter(|(_, n)| n.len() == 1).flat_map(|(p, n)| n.into_iter().map(move |n| (p, n))).collect::<BTreeMap<usize, String>>());
    let mut ways: BTreeSet<BTreeMap<usize, (String, String)>> = BTreeSet::new();
    for way in found.into_values().chain(words).chain([order]) {
        if way.keys().any(|p| structures.contains_key(p)) {
            let within: BTreeMap<usize, (String, String)> = way.iter().map(|(p, n)| (*p, (structures.get(p).cloned().unwrap_or_default(), n.clone()))).collect();
            let mut times: HashMap<&(String, String), usize> = HashMap::new();
            for s in within.values() {
                *times.entry(s).or_default() += 1;
            }
            // Of two sheets with one number no reference tells which it means.
            ways.insert(within.iter().filter(|(_, s)| times[s] == 1).map(|(p, s)| (*p, s.clone())).collect());
        }
        if way.values().collect::<BTreeSet<_>>().len() == way.len() {
            ways.insert(way.into_iter().map(|(p, n)| (p, (String::new(), n))).collect());
        }
    }
    ways.retain(|w| w.len() >= 2);
    let mut best: Vec<Way> = ways.into_iter().map(|w| {
        let sheets: HashMap<usize, Sheet> = w.into_iter().map(|(p, (structure, number))| (p, Sheet { folder: None, structure, number })).collect();
        // Links lead to the same ends with all numbers, so they prove none.
        let pairs = pairs(doc, drawings, kinds, &sheets, grids, &[]).pairs;
        (pairs.len(), pairs.into_iter().collect(), sheets)
    }).collect();
    best.sort_by_key(|b| std::cmp::Reverse(b.0));
    let Some(first) = best.first().filter(|b| b.0 >= PROOF) else { return HashMap::new() };
    // Another way may prove a part of the same pairs, but none that differ.
    if best.iter().any(|b| !b.1.is_subset(&first.1)) {
        return HashMap::new();
    }
    best.swap_remove(0).2
}

#[cfg(test)]
pub fn join(doc: &Document, drawings: &[Option<Drawing>], kinds: &[Kind]) -> Joined {
    join_with(doc, drawings, kinds, &names::Found::default())
}

/// `by_name`: what the names of arrows without a reference tell.
pub fn join_with(doc: &Document, drawings: &[Option<Drawing>], kinds: &[Kind], by_name: &names::Found) -> Joined {
    let grids: Vec<Grid> = doc.pages.iter().map(|p| Grid { columns: columns(p), rows: rows(p), targets: targets(p) }).collect();
    let mut sheets = sheets(doc);
    let circuits = (0..doc.pages.len()).filter(|p| kinds[*p] == Kind::Circuit);
    // Of a plan with numbers on some sheets those that refer to others and have none.
    let refers = |p: &usize| drawings[*p].iter().flat_map(|d| &d.interruptions).any(|i| target(&i.target, "").is_some() || named(&i.target).is_some());
    let missing: Vec<usize> = if sheets.is_empty() { circuits.collect() } else { circuits.filter(|p| !sheets.contains_key(p) && refers(p)).collect() };
    if !missing.is_empty() {
        sheets.extend(proved(doc, drawings, kinds, &grids, &missing));
    }
    // What the program knew counts more than what the texts say.
    let mut known = linked(doc, drawings, kinds);
    let by_lines = by_lines(doc, drawings, kinds);
    for (k, o) in by_lines.into_iter().enumerate().filter_map(|(k, o)| Some((k, o?))) {
        if k < o && known[k].is_none() && known[o].is_none() {
            (known[k], known[o]) = (Some(o), Some(k));
        }
    }
    let first: Vec<usize> = drawings.iter().scan(0, |n, d| Some(std::mem::replace(n, *n + d.as_ref().map_or(0, |d| d.interruptions.len())))).collect();
    for [a, b] in by_name.pairs.iter().map(|p| p.map(|(page, index)| first[page] + index)) {
        if known[a].is_none() && known[b].is_none() {
            (known[a], known[b]) = (Some(b), Some(a));
        }
    }
    let Pairs { ends, pairs, doubts } = pairs(doc, drawings, kinds, &sheets, &grids, &known);
    let mut doubts = doubts;
    doubts.extend(by_name.open.iter().map(|p| (Doubt::NameOnly, *p)));
    let mut out = Joined { doubts, open: open(&ends, &pairs, kinds, &sheets), ..Joined::default() };
    out.bundles = bundles(doc, &ends, &pairs, &grids);
    let end = |k: usize| (ends[k].page, ends[k].index);
    out.by_name = by_name.pairs.iter().copied().filter(|p| pairs.iter().any(|(a, b)| [end(*a), end(*b)] == *p || [end(*b), end(*a)] == *p)).collect();
    out.doubts.extend(out.by_name.iter().map(|p| (Doubt::ByName, p[0].0)));
    let structure = |e: &End| sheets.get(&e.page).map_or("", |s| s.structure.as_str());
    let joined: HashSet<usize> = pairs.iter().flat_map(|p| [p.0, p.1]).collect();
    out.nameless = ends.iter().enumerate().filter(|(k, e)| !joined.contains(k) && e.name().trim().is_empty()).map(|(_, e)| (e.page, e.index)).collect();
    // A pair without a name on one side has that of the other one, without any that of the place it comes from.
    let mut given: HashMap<usize, String> = HashMap::new();
    for &(a, b) in &pairs {
        let from = if ends[a].of.leaves { b } else { a };
        for (k, other) in [(a, b), (b, a)].into_iter().filter(|(k, _)| ends[*k].name().is_empty()) {
            let name = Some(full(structure(&ends[other]), ends[other].name())).filter(|n| !n.is_empty());
            given.insert(k, name.unwrap_or_else(|| ends[from].of.target.trim().to_string()));
        }
    }
    // Ends in one net of a sheet are one group; separate groups of one name must not be joined by it.
    let mut groups = Union::new(ends.len());
    let mut nets = HashMap::new();
    for &(a, b) in &pairs {
        groups.join(a, b);
    }
    for k in (0..ends.len()).filter(|k| joined.contains(k)) {
        groups.join(k, *nets.entry((ends[k].page, ends[k].of.net)).or_insert(k));
    }
    let mut named: HashMap<String, Vec<usize>> = HashMap::new();
    // The project joins equal names: what is one conductor on sheets of different structure gets the name of its first end.
    let mut twins = Union::new(ends.len());
    for &(a, b) in &pairs {
        twins.join(a, b);
    }
    for (k, e) in ends.iter().enumerate().filter(|e| joined.contains(&e.0)) {
        let first = twins.find(k);
        let name = given.get(&first).cloned().unwrap_or_else(|| full(structure(&ends[first]), ends[first].name()));
        let same = named.entry(name.clone()).or_default();
        let group = groups.find(k);
        let i = same.iter().position(|g| *g == group).unwrap_or_else(|| {
            same.push(group);
            same.len() - 1
        });
        out.names.insert((e.page, e.index), if i == 0 { name } else { format!("{name}#{}", i + 1) });
    }
    let mut by_name: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (k, e) in ends.iter().enumerate().filter(|e| !e.1.name().is_empty()) {
        by_name.entry(full(structure(e), e.name())).or_default().push(k);
    }
    for two in by_name.values() {
        let [a, b] = two[..] else { continue };
        let open = |k: usize| ends[k].of.target.trim_matches([' ', '/']).is_empty() && !joined.contains(&k);
        if ends[a].page != ends[b].page && open(a) && open(b) {
            out.doubts.extend([(Doubt::SameName, ends[a].page), (Doubt::SameName, ends[b].page)]);
        }
    }
    out
}

#[cfg(test)]
mod tests;
