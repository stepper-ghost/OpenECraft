//! The device tree some CAD programs write into the bookmarks: under each device the views it is drawn in, and under these
//! a bookmark for each place, `13;14    =S1+A1/7.3:C`: the names of the connections drawn there, the page and its column.
//! The circuit is the view with the most connections, whatever it is called in the language of the document; others are
//! overviews and layouts.

use crate::page::Document;
use std::collections::BTreeMap;

/// Places with connections a tree has at least, and those on a page that make it a sheet of the circuit.
const TREE: usize = 20;
pub(super) const ON_SHEET: usize = 4;
/// What stands between the names of the connections and the place.
const APART: &str = "    ";

/// How many places with connections each page has in the view of the circuit; with none where a device without named
/// connections is drawn. `None`: the bookmarks have no such tree.
pub(super) fn connections(doc: &Document) -> Option<BTreeMap<usize, usize>> {
    let mut views: BTreeMap<&str, BTreeMap<usize, usize>> = BTreeMap::new();
    let mut above: Vec<(usize, &str)> = Vec::new();
    for (k, b) in doc.bookmarks.iter().enumerate() {
        above.retain(|a| a.0 < b.level);
        let last = doc.bookmarks.get(k + 1).is_none_or(|n| n.level <= b.level);
        if let (true, true, Some(view), Some(page), Some(named)) = (last, above.len() >= 2, above.last(), b.page, place(&b.title)) {
            *views.entry(view.1).or_default().entry(page).or_default() += usize::from(named);
        }
        above.push((b.level, b.title.trim()));
    }
    let size = |v: &BTreeMap<usize, usize>| v.values().sum::<usize>();
    views.into_values().max_by_key(size).filter(|v| size(v) >= TREE)
}

/// A device with some of its connections at a place of the circuit.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Listed {
    /// With its sign and those of the devices it is a part of: `-K1`, `-A1-X2`.
    pub tag: String,
    pub names: Vec<String>,
    pub column: String,
}

/// The devices the tree lists on each page in the view of the circuit; nothing without a tree.
pub(crate) fn listed(doc: &Document) -> BTreeMap<usize, Vec<Listed>> {
    let mut views: BTreeMap<&str, (usize, BTreeMap<usize, Vec<Listed>>)> = BTreeMap::new();
    let mut above: Vec<(usize, &str)> = Vec::new();
    for (k, b) in doc.bookmarks.iter().enumerate() {
        above.retain(|a| a.0 < b.level);
        let last = doc.bookmarks.get(k + 1).is_none_or(|n| n.level <= b.level);
        if let (true, Some(((_, view), path)), Some(page), Some(named)) = (last, above.split_last(), b.page, place(&b.title)) {
            let parts = path.iter().rev().take_while(|p| p.1.starts_with('-') && p.1.len() > 1).count();
            let tag: String = path[path.len() - parts..].iter().map(|p| p.1).collect();
            let title = b.title.trim_end();
            let names = title.rsplit_once(APART).map_or("", |t| t.0).split(';').map(str::trim).filter(|n| !n.is_empty()).map(str::to_string).collect();
            let column = title.rsplit_once('.').map_or("", |t| t.1);
            let column = column.split_once(':').map_or(column, |c| c.0).to_string();
            let of = views.entry(*view).or_default();
            of.0 += usize::from(named);
            if parts > 0 {
                of.1.entry(page).or_default().push(Listed { tag, names, column });
            }
        }
        above.push((b.level, b.title.trim()));
    }
    views.into_values().max_by_key(|v| v.0).filter(|v| v.0 >= TREE).map(|v| v.1).unwrap_or_default()
}

/// Whether the title of a bookmark is a place, and has names of connections before it.
pub(super) fn place(title: &str) -> Option<bool> {
    let title = title.trim_end();
    let (names, at) = title.rsplit_once(APART).unwrap_or(("", title));
    let at = at.trim_start();
    let (_, sheet) = at.rsplit_once('/')?;
    let (page, column) = sheet.rsplit_once('.')?;
    let column = column.split_once(':').map_or(column, |c| c.0);
    let is_place = !page.is_empty() && !column.is_empty() && column.bytes().all(|c| c.is_ascii_digit()) && !at.contains(char::is_whitespace);
    is_place.then(|| !names.trim().is_empty())
}
