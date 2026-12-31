//! What the device tree in the bookmarks says about the texts of a sheet. It names the devices and connections drawn in
//! each column, but not where in it. So it only tells what a text there is; a device that is not written is not added.

use crate::kinds::device_tree::Listed;
use crate::page::{Page, Text};
use crate::references::{columns, in_field};
use crate::tags::{is_connector, level, middle, whole_tag};
use std::collections::HashSet;

/// The devices the tree lists on a sheet, and the middles of its columns with their numbers.
pub(crate) struct Here<'a> {
    listed: &'a [Listed],
    marks: Vec<(f64, String)>,
}

fn bare(column: &str) -> String {
    let s = column.trim_start_matches('0');
    if s.is_empty() { "0" } else { s }.to_string()
}

impl<'a> Here<'a> {
    /// Nothing for a sheet whose columns have no numbers.
    pub fn of(page: &Page, listed: &'a [Listed]) -> Option<Here<'a>> {
        let marks: Vec<(f64, String)> = columns(page).into_iter().map(|(at, n)| (at, bare(&n))).collect();
        (!listed.is_empty() && !marks.is_empty()).then_some(Here { listed, marks })
    }

    /// The place `x` is in the column of the device.
    fn holds(&self, l: &Listed, x: f64) -> bool {
        in_field(&self.marks, x, &bare(&l.column))
    }

    /// Or in the one before it: a tag stands at the left of its device.
    fn before(&self, l: &Listed, x: f64) -> bool {
        self.marks.windows(2).any(|w| w[1].1 == bare(&l.column) && in_field(&self.marks, x, &w[0].1))
    }

    /// The page with the sign at the tags it writes without one: `120F1` where the tree lists `-120F1`. A text that may be
    /// the name of a connection stays, and one the sheet writes with its sign too. `None` without such a tag.
    pub fn with_signs(&self, page: &Page) -> Option<Page> {
        let names: HashSet<&str> = self.listed.iter().flat_map(|l| &l.names).map(String::as_str).collect();
        let signed: HashSet<&str> = page.texts.iter().map(|t| t.text.trim()).filter(|s| whole_tag(s)).filter_map(|s| s.rsplit_once('-')).map(|p| p.1).collect();
        let is_tag = |t: &Text| {
            let s = t.text.trim();
            let of = |l: &&Listed| l.tag.rsplit_once('-').is_some_and(|(device, own)| own == s && (device.is_empty() || is_connector(s) && !s.contains('.')));
            let x = middle(t.bounds())[0];
            s.contains(|c: char| c.is_ascii_digit()) && s.contains(|c: char| c.is_ascii_alphabetic()) && !names.contains(s) && !signed.contains(s) && whole_tag(&format!("-{s}")) && self.listed.iter().filter(of).any(|l| self.holds(l, x) || self.before(l, x))
        };
        let found: Vec<usize> = page.texts.iter().enumerate().filter(|(_, t)| level(t) && is_tag(t)).map(|t| t.0).collect();
        if found.is_empty() {
            return None;
        }
        let mut out = page.clone();
        for k in found {
            out.texts[k].text = format!("-{}", page.texts[k].text.trim());
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests;
