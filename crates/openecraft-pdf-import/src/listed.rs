//! What the device tree in the bookmarks says about the texts of a sheet. It names the devices and connections drawn in
//! each column, but not where in it. So it only tells what a text there is; a device that is not written is not added.

use crate::kinds::device_tree::Listed;
use crate::page::{dist, Page, Point, Rect, Text};
use crate::references::{columns, in_field};
use crate::symbols::Drawing;
use crate::tags::{from_frame, is_connector, is_strip, level, middle, squarely, whole_tag, Tagged};
use crate::terminals;
use std::collections::{BTreeMap, HashMap, HashSet};

/// How far the name of a connection is from it, and the number of a terminal from the middle of its circle.
const AT_PIN: f64 = 3.0;
const AT_CIRCLE: f64 = 5.0;
/// How much farther any other text or connection is than the one meant.
const CLEARLY: f64 = 0.5;
/// Connections this close are one place.
const ONE_PLACE: f64 = 0.05;

/// A connection, or a terminal as a whole.
struct Spot<'a> {
    at: Point,
    group: usize,
    pin: Option<usize>,
    tag: &'a str,
    name: &'a str,
}

/// `-K1` of `=A1+S1-K1`
fn device(tag: &str) -> &str {
    tag.find('-').map_or("", |k| &tag[k..])
}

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

    /// Gives connections and terminals without a name the text that stands clearly at them and at no other one, when the
    /// tree lists it for their device in this column. A name the device has on the sheet already is no second one.
    pub fn complete(&self, page: &Page, d: &Drawing, tags: &mut BTreeMap<usize, Tagged>) {
        let last = |name: &str| name.rfind(':').map_or(0, |k| k + 1);
        let mut spots: Vec<Spot> = Vec::new();
        for (group, g) in d.groups.iter().enumerate().filter(|g| !g.1.pins.is_empty()) {
            let t = tags.get(&group);
            let tag = t.map_or("", |t| device(&t.tag));
            let named = t.is_some_and(|t| t.names.iter().any(|n| !n.is_empty()));
            if let Some(at) = terminals::circle(page, g).filter(|_| !named) {
                spots.push(Spot { at, group, pin: None, tag, name: t.map_or("", |t| t.number.as_str()) });
                continue;
            }
            let name = |i: usize| t.and_then(|t| t.names.get(i)).map_or("", |n| &n[last(n)..]);
            spots.extend(g.pins.iter().enumerate().map(|(i, p)| Spot { at: p.at, group, pin: Some(i), tag, name: name(i) }));
        }
        let listed: HashSet<&str> = self.listed.iter().flat_map(|l| &l.names).map(String::as_str).collect();
        let texts: Vec<(&str, Rect)> = page.texts.iter().filter(|t| squarely(t)).map(|t| (t.text.trim(), t.bounds())).filter(|t| listed.contains(t.0)).collect();
        let mut found: Vec<(&Spot, &str)> = Vec::new();
        for s in spots.iter().filter(|s| s.name.is_empty() && !s.tag.is_empty()) {
            let own: HashSet<&str> = self.listed.iter().filter(|l| l.tag == s.tag && self.holds(l, s.at[0])).flat_map(|l| &l.names).map(String::as_str).collect();
            let reach = if s.pin.is_some() { AT_PIN } else { AT_CIRCLE };
            let mut near: Vec<(f64, &(&str, Rect))> = texts.iter().filter(|t| own.contains(t.0)).map(|t| (from_frame(s.at, t.1), t)).filter(|n| n.0 <= reach).collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            let Some((far, t)) = near.first() else { continue };
            let other_text = near.iter().any(|n| n.1 .0 != t.0 && n.0 - far < CLEARLY);
            let other_spot = spots.iter().any(|o| dist(o.at, s.at) > ONE_PLACE && from_frame(o.at, t.1) - far < CLEARLY);
            if !other_text && !other_spot {
                found.push((s, t.0));
            }
        }
        let mut count: HashMap<(&str, &str), usize> = HashMap::new();
        for (tag, name) in found.iter().map(|(s, name)| (s.tag, *name)).chain(spots.iter().map(|s| (s.tag, s.name))) {
            *count.entry((tag, name)).or_default() += 1;
        }
        let new: Vec<(usize, Option<usize>, String)> = found.iter().filter(|(s, name)| count[&(s.tag, *name)] == 1).map(|(s, name)| (s.group, s.pin, name.to_string())).collect();
        for (group, pin, name) in new {
            let pins = d.groups[group].pins.len();
            let Some(t) = tags.get_mut(&group) else { continue };
            match pin {
                None if is_strip(&t.tag) => {
                    t.number = name;
                    t.labelled = false;
                }
                None if pins > 1 => {}
                _ => {
                    let i = pin.unwrap_or(0);
                    t.names.resize(pins, String::new());
                    t.names[i] = name;
                    t.unclear.retain(|u| u.0 != i);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
