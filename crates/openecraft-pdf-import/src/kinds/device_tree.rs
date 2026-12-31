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
