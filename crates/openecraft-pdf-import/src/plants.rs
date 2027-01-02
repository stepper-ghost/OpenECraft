//! The plant of a part of a device that is drawn on a sheet of another one. Such a part has its short tag (`-K1`) and right
//! below it, or above a tag over its box, the place of its main function (`=S2/1/4`, `=S2+P1/1.4`): plant, sheet and column. The device is one of that
//! plant when the sheet shows the same short tag there.

mod addresses;

use crate::page::{Document, Page, Rect, Text};
use crate::references::{columns, in_field, sheet_places};
use crate::symbols::Drawing;
use crate::tags::{sheet_function, sheet_place, Tagged};
use std::collections::{BTreeMap, BTreeSet};

/// How far the edges of a tag and the reference below it differ, and two symbols or tags in one row.
const EDGE: f64 = 1.0;
const ROW: f64 = 0.5;
/// The type of a device beside its tag: its length, and how far its corner is from that of the tag.
const TYPE_LENGTH: usize = 6;
const TYPE_NEAR: f64 = 10.0;

/// What a page shows: its symbols and their tags.
pub type Shown<'a> = Option<(&'a Drawing, &'a mut BTreeMap<usize, Tagged>)>;

#[derive(Debug, PartialEq)]
struct Reference {
    function: String,
    place: String,
    sheet: String,
    column: String,
}

/// `=S2/1/4`, `=S2+P1/1.4`, `&E1=S2/1/4:B`; none within the plant of the sheet (`/1/4`).
fn reference(s: &str) -> Option<Reference> {
    let (structure, rest) = s.trim().split_once('/')?;
    let rest = rest.split_once(':').map_or(rest, |r| r.0);
    let (sheet, column) = rest.trim_end_matches(|c: char| c.is_ascii_uppercase()).rsplit_once(['/', '.'])?;
    let number = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !structure.starts_with(['=', '+', '&']) || !crate::references::sheet_number(sheet) || !number(column) {
        return None;
    }
    let (mut function, mut place) = (String::new(), String::new());
    let signs: Vec<usize> = structure.match_indices(['=', '+', '&']).map(|m| m.0).chain([structure.len()]).collect();
    for part in signs.windows(2).map(|w| &structure[w[0]..w[1]]) {
        let to = if part.starts_with('=') { &mut function } else if part.starts_with('+') { &mut place } else { continue };
        if part.len() < 2 || part.contains(char::is_whitespace) || !to.is_empty() {
            return None;
        }
        *to = part.to_string();
    }
    (!function.is_empty() || !place.is_empty()).then(|| Reference { function, place, sheet: crate::references::number(sheet), column: column.to_string() })
}

/// The text is a place within the plant: `/1/4`, `/1.4`.
fn within(s: &str) -> bool {
    s.trim().starts_with('/') && reference(&format!("=S{}", s.trim())).is_some()
}

fn device_text(t: &Text) -> Option<&str> {
    Some(t.text.trim()).filter(|s| t.angle.abs() < 0.5 && s.len() > 1 && s.starts_with('-'))
}

/// A page with its plant, its place and its number, and what stands on it.
struct Sheet<'a> {
    page: &'a Page,
    function: String,
    place: String,
    number: String,
    /// The texts of conductors that go on.
    arrows: BTreeSet<usize>,
}

impl Sheet<'_> {
    /// The next text right below a tag, or right above it, that begins, ends or has its middle as the tag and is none of a
    /// conductor.
    fn beside(&self, tag: Rect, above: bool) -> Option<&Text> {
        let gap = |r: Rect| if above { tag[1] - r[3] } else { r[1] - tag[3] };
        let next = |(k, t): &(usize, &Text)| {
            let r = t.bounds();
            let even = (r[0] - tag[0]).abs().min((r[2] - tag[2]).abs()).min((r[0] + r[2] - tag[0] - tag[2]).abs() / 2.0);
            t.angle.abs() < 0.5 && !self.arrows.contains(k) && !t.text.trim().is_empty() && even <= EDGE && (-0.5..=1.2 * t.size.max(1.0)).contains(&gap(r))
        };
        self.page.texts.iter().enumerate().filter(next).map(|t| t.1).min_by(|a, b| gap(a.bounds()).total_cmp(&gap(b.bounds())))
    }

    /// The place of the main function at a tag: below it, or above one that stands over its box. A text between two tags is
    /// that of the upper one.
    fn told(&self, tag: Rect) -> Option<&Text> {
        let place = |t: &&Text| reference(&t.text).is_some() || within(&t.text);
        let below = |r: Rect| self.beside(r, false).filter(place);
        let other = |t: &Text| self.page.texts.iter().filter(|o| o.angle.abs() < 0.5 && crate::tags::whole_tag(o.text.trim())).any(|o| o.bounds() != tag && below(o.bounds()).is_some_and(|b| b.bounds() == t.bounds()));
        below(tag).or_else(|| self.beside(tag, true).filter(place).filter(|t| !other(t)))
    }

    /// The reference to another plant at a tag.
    fn leads(&self, tag: Rect) -> Option<Reference> {
        reference(&self.told(tag)?.text)
    }
}

/// A tag of a page as it is written there, without a plant and a place, the symbols it is at, and the types beside it with
/// their place.
struct Mark<'a> {
    frame: Rect,
    short: &'a str,
    types: Vec<(&'a str, f64, f64)>,
    symbols: Vec<(Rect, &'a Tagged)>,
}

impl Mark<'_> {
    fn coil(&self) -> bool {
        self.symbols.iter().any(|s| s.1.names.iter().any(|n| n == "A1" || n == "A2"))
    }

    /// May be a part of a device of another sheet: no coil and no terminal.
    fn part(&self) -> bool {
        !self.coil() && !crate::tags::is_connector(self.short) && self.symbols.iter().all(|s| s.1.number.is_empty())
    }

    /// No connection of both has one name.
    fn apart(&self, o: &Mark) -> bool {
        self.names().is_disjoint(&o.names())
    }

    /// The names of its connections.
    fn names(&self) -> BTreeSet<String> {
        self.symbols.iter().flat_map(|s| &s.1.names).filter(|n| !n.is_empty()).cloned().collect()
    }

    /// Both have the text of one type at the same place.
    fn alike(&self, o: &Mark) -> bool {
        self.types.iter().any(|a| o.types.iter().any(|b| a.0 == b.0 && (a.1 - b.1).abs() <= ROW && (a.2 - b.2).abs() <= ROW))
    }

    /// May be one more symbol of the device of `o`: in its row, as high or of one type, no coil and no terminal.
    fn beside(&self, o: &Mark) -> bool {
        let even = self.symbols.iter().any(|a| o.symbols.iter().any(|b| (a.0[1] - b.0[1]).abs() <= ROW && (a.0[3] - b.0[3]).abs() <= ROW));
        (self.frame[3] - o.frame[3]).abs() <= ROW && (even || self.alike(o)) && self.part() && o.part()
    }
}

/// The texts right at a tag that may name a type: letters and digits, with no sign of a tag or a reference.
fn types(page: &Page, tag: Rect) -> Vec<(&str, f64, f64)> {
    let named = |s: &str| s.len() >= TYPE_LENGTH && !s.contains(['/', ':']) && !s.starts_with(['=', '+', '-', '&']) && s.bytes().any(|b| b.is_ascii_digit()) && s.bytes().any(|b| b.is_ascii_uppercase());
    page.texts.iter().filter(|t| t.angle.abs() < 0.5).map(|t| (t.text.trim(), t.bounds())).filter(|(s, _)| named(s)).map(|(s, r)| (s, r[0] - tag[0], r[1] - tag[1])).filter(|t| t.1.abs() <= TYPE_NEAR && t.2.abs() <= TYPE_NEAR).collect()
}

/// The tags of a page that are written without a plant or a place.
fn marks<'a>(page: &'a Page, shown: &'a Shown) -> Vec<Mark<'a>> {
    let Some((d, tags)) = shown else { return Vec::new() };
    let texts = page.texts.iter().filter_map(|t| device_text(t).map(|s| (t.bounds(), s)));
    let mut out: Vec<Mark> = texts.map(|(frame, short)| Mark { frame, short, types: types(page, frame), symbols: Vec::new() }).collect();
    for (g, t) in tags.iter() {
        let Some((frame, _)) = t.block else { continue };
        if let Some(m) = out.iter_mut().find(|m| m.frame == frame && t.tag.ends_with(m.short)) {
            m.symbols.push((d.groups[*g].frame, t));
        }
    }
    out
}

/// The whole tag of the main function `short` at the place of a reference, as the sheet there shows it.
fn main_function(sheets: &BTreeMap<usize, Sheet>, pages: &[Shown], to: &Reference, own: &Sheet, short: &str) -> Option<String> {
    // What the reference leaves out is that of its own sheet.
    let or = |part: &String, own: &String| if part.is_empty() { own.clone() } else { part.clone() };
    let (function, place) = (or(&to.function, &own.function), or(&to.place, &own.place));
    let mut fitting = sheets.iter().filter(|s| s.1.number == to.sheet && !function.is_empty() && s.1.function == function && s.1.place == place);
    let (Some((p, sheet)), None) = (fitting.next(), fitting.next()) else { return None };
    let (columns, marks) = (columns(sheet.page), marks(sheet.page, &pages[*p]));
    let in_column = |r: Rect| in_field(&columns, (r[0] + r[2]) / 2.0, &to.column);
    let symbols = |r: Rect| marks.iter().filter(move |m| m.frame == r).flat_map(|m| &m.symbols);
    // A tag with such a reference is a part as well.
    let shown: Vec<Rect> = sheet.page.texts.iter().filter(|t| device_text(t) == Some(short)).map(Text::bounds).filter(|r| sheet.leads(*r).is_none()).collect();
    let found: Vec<Rect> = if columns.is_empty() { Some(shown).filter(|s| s.len() == 1).unwrap_or_default() } else { shown.into_iter().filter(|r| in_column(*r) || symbols(*r).any(|s| in_column(s.0))).collect() };
    let named: BTreeSet<Option<String>> = found.iter().map(|r| match symbols(*r).next() {
        Some(s) => Some(s.1.tag.clone()),
        // The name of a place at a frame around it may not be read.
        None => (!crate::tags::in_place_box(sheet.page, [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0])).then(|| format!("{}{}{short}", sheet.function, sheet.place)),
    }).collect();
    if named.len() == 1 { named.into_iter().next()? } else { None }
}

/// The plant has a device of that name: a tag without a reference to another plant that is none of `but`, each with its page,
/// or one written with the plant.
fn own_device(sheets: &BTreeMap<usize, Sheet>, function: &str, short: &str, but: &[(usize, Rect)]) -> bool {
    sheets.iter().any(|(o, s)| {
        s.page.texts.iter().any(|t| {
            let text = t.text.trim();
            let whole = text.strip_suffix(short).is_some_and(|plant| !plant.is_empty() && (plant == function || plant.strip_prefix(function).is_some_and(|r| r.starts_with('+'))));
            whole || s.function == function && device_text(t) == Some(short) && s.leads(t.bounds()).is_none() && !but.contains(&(*o, t.bounds()))
        })
    })
}

/// A part of a device of another plant: its page and the place of its tag, whether it has no reference itself but stands
/// beside one that has, and the names of its connections.
struct Beside {
    at: (usize, Rect),
    joined: bool,
    names: BTreeSet<String>,
}

/// Gives the parts of devices of other plants the tags of their main functions.
pub fn assign(doc: &Document, pages: &mut [Shown]) {
    let sheets: BTreeMap<usize, Sheet> = sheet_places(doc).into_iter().map(|(p, structure, number)| {
        let (page, k) = (&doc.pages[p], structure.find('+').unwrap_or(structure.len()));
        let or = |s: &str, title: String| if s.is_empty() { title } else { s.to_string() };
        let arrows = pages[p].iter().flat_map(|s| &s.0.interruptions).flat_map(|i| i.texts.iter().copied()).collect();
        (p, Sheet { page, function: or(&structure[..k], sheet_function(page)), place: or(&structure[k..], sheet_place(page)), number, arrows })
    }).collect();
    let mut given: Vec<(usize, Rect, String)> = Vec::new();
    // Those without a reference beside a part that has one, by the plant, the short tag and the device: the sheets of a plant
    // say together that it has no device of its own of that name.
    let mut beside: BTreeMap<(&str, String, String), Vec<Beside>> = BTreeMap::new();
    for (p, own) in &sheets {
        let marks = marks(own.page, &pages[*p]);
        let told: Vec<Option<Option<String>>> = marks.iter().map(|m| {
            let to = own.told(m.frame)?;
            Some(reference(&to.text).filter(|_| !m.coil()).and_then(|to| main_function(&sheets, pages, &to, own, m.short)))
        }).collect();
        for (m, t) in marks.iter().zip(&told) {
            given.extend(t.clone().flatten().map(|f| (*p, m.frame, f)));
        }
        let shorts: BTreeSet<&str> = marks.iter().zip(&told).filter(|(_, t)| t.is_some()).map(|(m, _)| m.short).collect();
        for short in shorts {
            let same = || marks.iter().zip(&told).filter(|(m, _)| m.short == short);
            let all: BTreeSet<&Option<String>> = same().filter_map(|(_, t)| t.as_ref()).collect();
            let Some(one) = all.first().and_then(|f| f.as_ref()).filter(|_| all.len() == 1) else { continue };
            // Each beside all parts there are, one after the other.
            let (mut parts, mut free): (Vec<&Mark>, Vec<&Mark>) = (same().filter(|(_, t)| t.is_some()).map(|(m, _)| m).collect(), same().filter(|(_, t)| t.is_none()).map(|(m, _)| m).collect());
            let told = parts.len();
            while let Some(k) = free.iter().position(|m| parts.iter().any(|o| m.beside(o)) && parts.iter().all(|o| m.apart(o))) {
                parts.push(free.remove(k));
            }
            beside.entry((&own.function, short.to_string(), one.clone())).or_default().extend(parts.iter().enumerate().map(|(k, m)| Beside { at: (*p, m.frame), joined: k >= told, names: m.names() }));
        }
    }
    for ((function, short, one), all) in beside {
        // A connection shown on two sheets may be one of two devices.
        let twice = all.iter().enumerate().any(|(k, a)| all[..k].iter().any(|b| a.at.0 != b.at.0 && (a.joined || b.joined) && !a.names.is_disjoint(&b.names)));
        let joined: Vec<(usize, Rect)> = all.iter().filter(|a| a.joined).map(|a| a.at).collect();
        if !twice && !own_device(&sheets, function, &short, &joined) {
            given.extend(joined.into_iter().map(|(p, f)| (p, f, one.clone())));
        }
    }
    given.extend(addresses::cards(&sheets, pages, &given));
    for (p, frame, full) in given {
        let Some((_, tags)) = &mut pages[p] else { continue };
        for t in tags.values_mut().filter(|t| t.block.is_some_and(|b| b.0 == frame)) {
            (t.tag, t.place_box, t.place_unclear) = (full.clone(), false, false);
        }
    }
}

#[cfg(test)]
mod tests;
