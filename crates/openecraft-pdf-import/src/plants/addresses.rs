//! The cards of a controller by their addresses. An overview shows a card with all its addresses, one below the other; the
//! sheets of other plants show the card once more at each connection, with its address and often without a reference. An
//! address is of one card in the whole plan.

use super::{device_text, Mark, Rect, Sheet, Shown, Text, ROW};
use crate::page::Point;
use crate::tags::{between, middle};
use std::collections::{BTreeMap, BTreeSet};

/// The fewest addresses of an overview, one below the other.
const COLUMN: usize = 4;
/// How far an address is from the symbol of its card, and how much nearer than to any other.
const NEAR: f64 = 5.0;
const CLEARLY: f64 = 1.0;
/// How far the number of a connection is from its address on an overview, along and across the row.
const NUMBER: f64 = 20.0;
const NUMBER_ROW: f64 = 3.0;

/// `E2.0`, `A20.7`, `%IX0.1`: an input or an output with its byte and bit.
fn address(s: &str) -> Option<&str> {
    let s = s.trim();
    let s = s.strip_prefix('%').unwrap_or(s);
    let rest = s.strip_prefix(['E', 'A', 'I', 'Q'])?;
    let (byte, bit) = rest.strip_prefix('X').unwrap_or(rest).split_once('.')?;
    let byte_fits = (1..=4).contains(&byte.len()) && byte.bytes().all(|b| b.is_ascii_digit());
    (byte_fits && matches!(bit.as_bytes(), [b'0'..=b'7'])).then_some(s)
}

/// A card on an overview: its sheet, its tag there and for each address the number of its connection.
struct Card<'a> {
    page: usize,
    short: &'a str,
    frame: Rect,
    addresses: BTreeMap<&'a str, Option<&'a str>>,
}

/// The tag of a heading, also one written without its sign.
fn heading(t: &Text) -> Option<&str> {
    let bare = |s: &str| s.len() <= 5 && s.starts_with(|c: char| c.is_ascii_uppercase()) && s.trim_start_matches(|c: char| c.is_ascii_uppercase()).parse::<u32>().is_ok();
    device_text(t).or_else(|| Some(t.text.trim()).filter(|s| bare(s)))
}

/// Addresses one below the other on a sheet, with the next tag at the left above them and none at their height.
struct Column<'a> {
    page: usize,
    short: &'a str,
    frame: Rect,
    addresses: Vec<(&'a str, Rect)>,
}

fn columns<'a>(sheets: &BTreeMap<usize, Sheet<'a>>, tag: fn(&Text) -> Option<&str>) -> Vec<Column<'a>> {
    let mut out = Vec::new();
    for (p, sheet) in sheets {
        let level = || sheet.page.texts.iter().filter(|t| t.angle.abs() < 0.5);
        let mut left: Vec<(&str, Rect)> = level().filter_map(|t| Some((address(&t.text)?, t.bounds()))).collect();
        left.sort_by(|a, b| a.1[1].total_cmp(&b.1[1]));
        let tags: Vec<(&str, Rect)> = level().filter_map(|t| Some((tag(t)?, t.bounds()))).collect();
        while let Some(&(_, top)) = left.first() {
            let (addresses, rest): (Vec<_>, Vec<_>) = left.into_iter().partition(|a| (a.1[0] - top[0]).abs() <= ROW);
            left = rest;
            let tags = || tags.iter().filter(|(_, r)| r[0] <= top[0]);
            let Some(&(short, frame)) = tags().filter(|t| t.1[3] <= top[1]).max_by(|a, b| a.1[0].total_cmp(&b.1[0]).then(a.1[1].total_cmp(&b.1[1]))) else { continue };
            if !tags().any(|t| t.1[0] >= frame[0] - ROW && t.1 != frame) {
                out.push(Column { page: *p, short, frame, addresses });
            }
        }
    }
    out
}

/// The letter and the byte of an address, and its bit.
fn byte(address: &str) -> (&str, &str) {
    address.split_once('.').unwrap_or((address, ""))
}

/// The addresses of each letter follow one another without a gap.
fn consecutive(addresses: &BTreeSet<&str>) -> bool {
    let mut of: BTreeMap<&str, BTreeSet<u32>> = BTreeMap::new();
    for a in addresses {
        let (front, bit) = byte(a);
        let at = front.find(|c: char| c.is_ascii_digit()).unwrap_or(front.len());
        let (Ok(byte), Ok(bit)) = (front[at..].parse::<u32>(), bit.parse::<u32>()) else { return false };
        of.entry(&front[..at]).or_default().insert(8 * byte + bit);
    }
    of.values().all(|all| all.first().zip(all.last()).is_some_and(|(a, b)| (b - a) as usize + 1 == all.len()))
}

/// The cards with a column of addresses right below their tag.
fn overviews<'a>(sheets: &BTreeMap<usize, Sheet<'a>>) -> Vec<Card<'a>> {
    let mut out = Vec::new();
    for Column { page, short, frame, addresses: column } in columns(sheets, device_text) {
        let level = || sheets[&page].page.texts.iter().filter(|t| t.angle.abs() < 0.5);
        let all: BTreeSet<&str> = column.iter().map(|a| a.0).collect();
        if all.len() < COLUMN || all.len() < column.len() || !consecutive(&all) || crate::tags::is_connector(short) {
            continue;
        }
        let number = |r: Rect| {
            let digits = |t: &&Text| !t.text.trim().is_empty() && t.text.trim().len() <= 3 && t.text.trim().bytes().all(|b| b.is_ascii_digit());
            let beside = level().filter(digits).map(|t| (t.text.trim(), t.bounds())).filter(|(_, n)| (0.0..=NUMBER).contains(&(n[0] - r[2])) && (middle(*n)[1] - middle(r)[1]).abs() <= NUMBER_ROW);
            let mut beside: Vec<(f64, &str)> = beside.map(|(s, n)| ((middle(n)[1] - middle(r)[1]).abs(), s)).collect();
            beside.sort_by(|a, b| a.0.total_cmp(&b.0));
            beside.first().filter(|n| beside.get(1).is_none_or(|m| m.0 > n.0 + ROW)).map(|n| n.1)
        };
        out.push(Card { page, short, frame, addresses: column.iter().map(|a| (a.0, number(a.1))).collect() });
    }
    out
}

/// An address and which text of its page it is.
type Found<'a> = (&'a str, usize);
/// Addresses, each with its way from the tag of its card.
type Ways<'a> = Vec<(Found<'a>, Point)>;

/// The addresses at the symbols of each mark, with how far each is from the tag; none for one that is as near to another mark.
fn at_marks<'a>(sheet: &Sheet<'a>, marks: &[Mark]) -> Vec<Ways<'a>> {
    let mut out = vec![Vec::new(); marks.len()];
    for (name, r) in sheet.page.texts.iter().enumerate().filter_map(|(i, t)| Some(((address(&t.text)?, i), t.bounds()))) {
        let mut near: Vec<(f64, usize)> = marks.iter().enumerate().filter_map(|(k, m)| m.symbols.iter().map(|s| between(s.0, r)).min_by(f64::total_cmp).map(|d| (d, k))).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        if let Some(&(_, k)) = near.first().filter(|n| n.0 <= NEAR && near.get(1).is_none_or(|m| m.0 - n.0 >= CLEARLY)) {
            out[k].push((name, [r[0] - marks[k].frame[0], r[1] - marks[k].frame[1]]));
        }
    }
    out
}

/// The short tags of a sheet; those without a symbol too, as of a sheet that is no circuit.
fn all_marks<'a>(sheet: &Sheet<'a>, shown: &'a Shown) -> Vec<Mark<'a>> {
    if shown.is_some() {
        return super::marks(sheet.page, shown);
    }
    sheet.page.texts.iter().filter_map(|t| Some(Mark { frame: t.bounds(), short: device_text(t)?, types: Vec::new(), symbols: Vec::new() })).collect()
}

/// A card drawn on a sheet of another plant, and the card of an overview it may be.
struct Part<'a> {
    page: usize,
    frame: Rect,
    addresses: Vec<Found<'a>>,
    /// The name of a connection is that of the address on the overview.
    numbered: bool,
    card: Option<usize>,
}

/// The tags of cards without a reference whose addresses are those of one card in another plant. All of that short tag in the
/// plant have to be of this card, with two addresses, or one with the number of its connection. `known`: what has a tag from
/// its reference.
pub(super) fn cards<'a>(sheets: &BTreeMap<usize, Sheet<'a>>, pages: &[Shown], known: &[(usize, Rect, String)]) -> Vec<(usize, Rect, String)> {
    let cards = overviews(sheets);
    if cards.is_empty() {
        return Vec::new();
    }
    // A plant with a column of addresses has a controller itself. What stands below a tag in a third plant, in however short
    // a column, is an address of that one too.
    let (mut controlled, mut below): (BTreeSet<&str>, BTreeMap<&str, BTreeSet<&str>>) = Default::default();
    for c in columns(sheets, heading) {
        let function = sheets[&c.page].function.as_str();
        if c.addresses.len() >= COLUMN {
            controlled.insert(function);
        }
        for a in c.addresses {
            below.entry(a.0).or_default().insert(function);
        }
    }
    let single = |name: &str| -> Option<usize> {
        let mut of = cards.iter().enumerate().filter(|c| c.1.addresses.contains_key(name));
        of.next().filter(|_| of.next().is_none()).map(|c| c.0)
    };
    let drawn: Vec<(usize, Vec<Mark>, Vec<Ways>)> = sheets.iter().filter(|s| !s.1.function.is_empty()).map(|(p, sheet)| {
        let marks = all_marks(sheet, &pages[*p]);
        let addresses = at_marks(sheet, &marks);
        (*p, marks, addresses)
    }).collect();
    // Where the address of a card stands, for one whose symbol was not read.
    let mut places: BTreeMap<&str, Vec<Point>> = BTreeMap::new();
    for (m, found) in drawn.iter().flat_map(|d| d.1.iter().zip(&d.2)) {
        places.entry(m.short).or_default().extend(found.iter().map(|a| a.1));
    }
    let beside = |sheet: &Sheet<'a>, m: &Mark| -> Vec<Found<'a>> {
        let there = |r: Rect| places.get(m.short).is_some_and(|all| all.iter().any(|d| (r[0] - m.frame[0] - d[0]).abs() <= ROW && (r[1] - m.frame[1] - d[1]).abs() <= ROW));
        sheet.page.texts.iter().enumerate().filter(|(_, t)| there(t.bounds())).filter_map(|(i, t)| Some((address(&t.text)?, i))).collect()
    };
    // All of one short tag in a plant.
    let mut parts: BTreeMap<(&str, &str), Vec<Part>> = BTreeMap::new();
    for (p, marks, found) in &drawn {
        let sheet = &sheets[p];
        for (m, found) in marks.iter().zip(found) {
            if known.iter().any(|k| k.0 == *p && k.1 == m.frame) || sheet.leads(m.frame).is_some() {
                continue;
            }
            // The symbol may be read as one of the same tag beside it.
            let addresses: Vec<Found> = if found.is_empty() { beside(sheet, m) } else { found.iter().map(|a| a.0).collect() };
            let of: BTreeSet<Option<usize>> = addresses.iter().map(|a| single(a.0).filter(|c| cards[*c].short == m.short)).collect();
            let card = if of.len() == 1 && m.part() { of.into_iter().next().flatten() } else { None };
            let names: BTreeSet<&str> = m.symbols.iter().flat_map(|s| &s.1.names).map(String::as_str).collect();
            let numbered = card.is_some_and(|c| addresses.iter().any(|a| cards[c].addresses[a.0].is_some_and(|n| names.contains(n))));
            parts.entry((&sheet.function, m.short)).or_default().push(Part { page: *p, frame: m.frame, addresses, numbered, card });
        }
    }
    // The plants that draw a card of this short tag with an address.
    let mut claims: BTreeMap<(&str, &str), BTreeSet<&str>> = BTreeMap::new();
    for ((function, short), all) in &parts {
        for a in all.iter().flat_map(|a| &a.addresses) {
            claims.entry((*short, a.0)).or_default().insert(*function);
        }
    }
    let mut out = Vec::new();
    for ((function, short), all) in parts {
        let Some(card) = all.first().and_then(|a| a.card).map(|c| &cards[c]).filter(|_| all.iter().all(|a| a.card == all[0].card)) else { continue };
        let main = &sheets[&card.page];
        let texts: BTreeSet<(usize, usize)> = all.iter().flat_map(|a| a.addresses.iter().map(|t| (a.page, t.1))).collect();
        let addresses: BTreeSet<&str> = all.iter().flat_map(|a| &a.addresses).map(|a| a.0).collect();
        // No other plant has one of the addresses, and no other card a byte of one that has several.
        let elsewhere = |of: Option<&BTreeSet<&str>>| of.is_some_and(|all| all.iter().any(|f| !f.is_empty() && *f != function && *f != main.function));
        let bytes = |c: &Card<'a>| c.addresses.keys().map(|a| byte(a).0).collect::<BTreeSet<_>>();
        let shared = || bytes(card).len() > 1 && cards.iter().filter(|c| c.short != card.short).any(|c| addresses.iter().any(|a| bytes(c).contains(byte(a).0)));
        if controlled.contains(function) || shared() || addresses.iter().any(|a| elsewhere(below.get(a)) || elsewhere(claims.get(&(short, *a)))) {
            continue;
        }
        // Each address is of one connection.
        let once = addresses.len() == texts.len();
        let written = || sheets.values().flat_map(|s| &s.page.texts).any(|t| of_plant(&t.text, function, short));
        let free = |s: &Sheet| s.leads(card.frame).is_none() && !crate::tags::in_place_box(s.page, middle(card.frame));
        if main.function == function || main.function.is_empty() || main.place.is_empty() || !free(main) || !once || !(addresses.len() > 1 || all.iter().all(|a| a.numbered)) || written() {
            continue;
        }
        out.extend(all.iter().map(|a| (a.page, a.frame, format!("{}{}{short}", main.function, main.place))));
    }
    out
}

/// The text has the plant and the short tag, in whatever form.
fn of_plant(text: &str, function: &str, short: &str) -> bool {
    let has = |part: &str| text.match_indices(part).any(|(k, s)| !text[k + s.len()..].starts_with(|c: char| c.is_alphanumeric()));
    has(function) && has(short)
}

#[cfg(test)]
mod tests;
