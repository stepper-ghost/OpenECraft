//! References that write the column behind a second `/`, as in `=S2/1/4` and `1/4`. The sheets are read with a dot there, as
//! `=S2/1.4` and `/1.4`. A plan does so when several of its whole references lead to a column of a sheet it has; `1/4` by
//! itself may be anything.

use crate::page::{Document, Page};
use crate::references::{columns, completed, number, sheet_places};
use crate::symbols::Drawing;
use std::collections::{BTreeMap, BTreeSet};

/// How many whole references show that a plan writes them so.
const SHOWN: usize = 3;
/// The height of the title block.
const TITLE: f64 = 30.0;

/// `/ =S2/1/4` → what is before the structure, `=S2`, `1`, `4`; the structure is empty in `1/4`, `/1/4` and `/ 1/4`.
fn parts(s: &str) -> Option<[&str; 4]> {
    let s = s.trim_end();
    let (head, column) = s.rsplit_once('/')?;
    let (head, sheet) = head.rsplit_once('/').unwrap_or(("", head));
    let digits = |s: &str| !s.is_empty() && s.len() <= 4 && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(sheet.trim_start()) || !digits(column) || column.len() > 2 {
        return None;
    }
    let structure = head.trim_start_matches(['/', ' ']);
    let whole = structure.is_empty() || structure.len() > 1 && structure.starts_with(['=', '+']) && !structure.contains(|c: char| c.is_whitespace() || c == '/');
    whole.then(|| [&head[..head.len() - structure.len()], structure, sheet.trim_start(), column])
}

/// The document with its references written with a dot; `None` where the plan does not write them with a `/`.
pub fn with_dots(doc: &Document) -> Option<Document> {
    let whole = |p: &Page| p.texts.iter().any(|t| parts(&t.text).is_some_and(|r| !r[1].is_empty()));
    if !doc.pages.iter().any(whole) {
        return None;
    }
    let places = sheet_places(doc);
    let own: BTreeMap<usize, &str> = places.iter().map(|(p, structure, _)| (*p, structure.as_str())).collect();
    let mut sheets: BTreeMap<(&str, &str), BTreeSet<String>> = BTreeMap::new();
    for (p, structure, number) in &places {
        sheets.entry((structure, number)).or_default().extend(columns(&doc.pages[*p]).into_iter().map(|c| c.1));
    }
    // The text with a dot, and whether it names a structure.
    let read = |p: usize, text: &str| -> Option<(String, bool)> {
        let ([before, structure, sheet, column], own) = (parts(text)?, own.get(&p)?);
        let full = completed(structure, own).unwrap_or_else(|| structure.to_string());
        let there = sheets.get(&(full.as_str(), number(sheet).as_str()))?.contains(column);
        let before = if structure.is_empty() { before.trim_end_matches('/') } else { before };
        there.then(|| (format!("{before}{structure}/{sheet}.{column}"), !structure.is_empty()))
    };
    let found: Vec<(usize, usize, String, bool)> = doc.pages.iter().enumerate().flat_map(|(p, page)| {
        let drawn = page.texts.iter().enumerate().filter(|(_, t)| t.at[1] < page.height - TITLE);
        drawn.filter_map(|(k, t)| read(p, &t.text).map(|(s, whole)| (p, k, s, whole))).collect::<Vec<_>>()
    }).collect();
    if found.iter().filter(|f| f.3).count() < SHOWN {
        return None;
    }
    let mut out = doc.clone();
    for (p, k, text, _) in found {
        out.pages[p].texts[k].text = text;
    }
    Some(out)
}

/// What is printed at the ends of conductors whose reference was read from a text with a dot, by what was read.
pub fn printed(doc: &Document, dotted: &Document, drawings: &[Option<Drawing>]) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for ((page, read), d) in doc.pages.iter().zip(&dotted.pages).zip(drawings) {
        for i in d.iter().flat_map(|d| &d.interruptions) {
            let changed = i.texts.iter().filter_map(|k| Some((page.texts.get(*k)?.text.trim(), read.texts.get(*k)?.text.trim()))).filter(|t| t.0 != t.1);
            let shown = changed.fold(i.target.trim().to_string(), |s, (was, is)| s.replacen(is, was, 1));
            if shown != i.target.trim() {
                out.entry(i.target.trim().to_string()).or_insert(shown);
            }
        }
    }
    out
}

/// A name made of such a reference as it is printed; a number behind a `#` tells several of one name apart.
pub fn as_printed(name: &mut String, printed: &BTreeMap<String, String>) {
    let (own, more) = name.split_at(name.rfind('#').unwrap_or(name.len()));
    if let Some(shown) = printed.get(own) {
        *name = format!("{shown}{more}");
    }
}

#[cfg(test)]
mod tests;
