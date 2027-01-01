//! The plant of a part of a device that is drawn on a sheet of another one. Such a part has its short tag (`-K1`) and right
//! below it the place of its main function (`=S2/1/4`, `=S2+P1/1.4`): plant, sheet and column. The device is one of that
//! plant when the sheet shows the same short tag there. Without a reference it is when a list of the devices of the plan has
//! the tag with the same type, and in no other plant.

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
/// The fewest rows of a list of devices.
const LIST_ROWS: usize = 5;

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
    /// The text right below a tag that begins, ends or has its middle as the tag, and is none of a conductor.
    fn below(&self, tag: Rect) -> Option<&Text> {
        let under = |(k, t): &(usize, &Text)| {
            let r = t.bounds();
            let even = (r[0] - tag[0]).abs().min((r[2] - tag[2]).abs()).min((r[0] + r[2] - tag[0] - tag[2]).abs() / 2.0);
            t.angle.abs() < 0.5 && !self.arrows.contains(k) && !t.text.trim().is_empty() && even <= EDGE && (-0.5..=1.2 * t.size.max(1.0)).contains(&(r[1] - tag[3]))
        };
        self.page.texts.iter().enumerate().filter(under).map(|t| t.1).min_by(|a, b| a.bounds()[1].total_cmp(&b.bounds()[1]))
    }

    /// The reference to another plant right below a tag.
    fn leads(&self, tag: Rect) -> Option<Reference> {
        reference(&self.below(tag)?.text)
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
        let names = |m: &Mark| m.symbols.iter().flat_map(|s| &s.1.names).filter(|n| !n.is_empty()).cloned().collect::<BTreeSet<String>>();
        names(self).is_disjoint(&names(o))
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

/// The plant has a device of that name: a tag without a reference to another plant that is none of `but` on its sheet `p`, or
/// one written with the plant.
fn own_device(sheets: &BTreeMap<usize, Sheet>, p: usize, short: &str, but: &[Rect]) -> bool {
    let function = &sheets[&p].function;
    sheets.iter().any(|(o, s)| {
        s.page.texts.iter().any(|t| {
            let text = t.text.trim();
            let whole = text.strip_suffix(short).is_some_and(|plant| !plant.is_empty() && (plant == function || plant.strip_prefix(function.as_str()).is_some_and(|r| r.starts_with('+'))));
            whole || s.function == *function && device_text(t) == Some(short) && s.leads(t.bounds()).is_none() && !(*o == p && but.contains(&t.bounds()))
        })
    })
}

/// `=S1+P1-K1` or `=S1-K1`, also with a connection behind it, → plant, place, device.
fn whole(s: &str) -> Option<[&str; 3]> {
    let s = s.trim();
    let s = s.split_once(':').map_or(s, |p| p.0);
    let (plant, device) = s.split_at(s.find('-').filter(|_| s.starts_with('='))?);
    let (function, place) = plant.split_at(plant.find('+').unwrap_or(plant.len()));
    (function.len() > 1 && place.len() != 1 && device.len() > 1 && !s.contains(char::is_whitespace)).then_some([function, place, device])
}

/// What the lists of a plan say of its devices.
#[derive(Default)]
struct Lists<'a> {
    /// The plants whose devices they have.
    functions: BTreeSet<&'a str>,
    /// Plant and device of each row, and what else stands in it.
    rows: BTreeMap<[&'a str; 2], Vec<&'a str>>,
    /// The plants and places each device is written with anywhere.
    written: BTreeMap<&'a str, BTreeSet<[&'a str; 2]>>,
}

impl<'a> Lists<'a> {
    /// A list has a column of whole tags of several plants and a text right of each of them.
    fn read(doc: &'a Document) -> Self {
        let mut out = Self::default();
        for page in &doc.pages {
            let all: Vec<(Rect, [&str; 3])> = page.texts.iter().filter(|t| t.angle.abs() < 0.5).filter_map(|t| whole(&t.text).map(|w| (t.bounds(), w))).collect();
            for (_, [function, place, device]) in &all {
                out.written.entry(device).or_default().insert([function, place]);
            }
            for (first, _) in &all {
                let column: Vec<&(Rect, [&str; 3])> = all.iter().filter(|t| (t.0[0] - first[0]).abs() <= ROW).collect();
                let functions: BTreeSet<&str> = column.iter().map(|t| t.1[0]).collect();
                // Each column once, from its uppermost tag.
                if column.len() < LIST_ROWS || functions.len() < 2 || column.iter().any(|t| t.0[1] < first[1]) {
                    continue;
                }
                let rows = column.iter().map(|(r, w)| (w, page.texts.iter().filter(|t| t.angle.abs() < 0.5 && t.bounds()[0] > r[2] && (t.bounds()[3] - r[3]).abs() <= EDGE).map(|t| t.text.trim()).collect::<Vec<_>>()));
                let rows: Vec<_> = rows.filter(|r| !r.1.is_empty()).collect();
                if rows.len() == column.len() {
                    out.functions.extend(functions);
                    rows.into_iter().for_each(|(w, texts)| out.rows.entry([w[0], w[2]]).or_default().extend(texts));
                }
            }
        }
        out
    }

    /// The device of the tag `m` on a sheet of the plant `own`: the only one of that name in all lists, with the type at the tag.
    fn device(&self, m: &Mark, own: &str) -> Option<String> {
        let written = self.written.get(m.short)?;
        let functions: BTreeSet<&str> = written.iter().map(|w| w[0]).collect();
        let places: BTreeSet<&str> = written.iter().map(|w| w[1]).filter(|p| !p.is_empty()).collect();
        let (1, Some(function), 1, Some(place)) = (functions.len(), functions.first(), places.len(), places.first()) else { return None };
        let typed = |row: &str| m.types.iter().any(|t| row.match_indices(t.0).any(|(k, s)| !row[..k].ends_with(char::is_alphanumeric) && !row[k + s.len()..].starts_with(char::is_alphanumeric)));
        let listed = self.rows.get(&[*function, m.short]).is_some_and(|r| r.iter().any(|t| typed(t)));
        (listed && *function != own && self.functions.contains(own)).then(|| format!("{function}{place}{}", m.short))
    }
}

/// Gives the parts of devices of other plants the tags of their main functions.
pub fn assign(doc: &Document, pages: &mut [Shown]) {
    let sheets: BTreeMap<usize, Sheet> = sheet_places(doc).into_iter().map(|(p, structure, number)| {
        let (page, k) = (&doc.pages[p], structure.find('+').unwrap_or(structure.len()));
        let or = |s: &str, title: String| if s.is_empty() { title } else { s.to_string() };
        let arrows = pages[p].iter().flat_map(|s| &s.0.interruptions).flat_map(|i| i.texts.iter().copied()).collect();
        (p, Sheet { page, function: or(&structure[..k], sheet_function(page)), place: or(&structure[k..], sheet_place(page)), number, arrows })
    }).collect();
    let lists = Lists::read(doc);
    let mut given: Vec<(usize, Rect, String)> = Vec::new();
    for (p, own) in &sheets {
        let marks = marks(own.page, &pages[*p]);
        let told: Vec<Option<Option<String>>> = marks.iter().map(|m| {
            let to = own.below(m.frame).filter(|t| reference(&t.text).is_some() || within(&t.text))?;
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
            let joined: Vec<Rect> = parts[told..].iter().map(|m| m.frame).collect();
            if !own_device(&sheets, *p, short, &joined) {
                given.extend(joined.into_iter().map(|f| (*p, f, one.clone())));
            }
        }
        for (m, _) in marks.iter().zip(&told).filter(|(m, t)| t.is_none() && m.part()) {
            if let Some(full) = lists.device(m, &own.function).filter(|_| !given.iter().any(|g| g.0 == *p && g.1 == m.frame)) {
                given.push((*p, m.frame, full));
            }
        }
    }
    for (p, frame, full) in given {
        let Some((_, tags)) = &mut pages[p] else { continue };
        for t in tags.values_mut().filter(|t| t.block.is_some_and(|b| b.0 == frame)) {
            (t.tag, t.place_box, t.place_unclear) = (full.clone(), false, false);
        }
    }
}

#[cfg(test)]
mod tests;
