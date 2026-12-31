//! The layers of AutoCAD Electrical: it draws conductors, symbols and texts on layers with fixed names, which a PDF file
//! may keep. They tell conductors apart from what only looks like one.

use crate::page::{dist, Page, Path, Segment};
use crate::wires::{self, SKEW, TOUCH};
use std::collections::{BTreeMap, BTreeSet};

/// What the layer of a path or text says about it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Role {
    /// Nothing: its shape alone counts.
    #[default]
    Open,
    /// It is a conductor; without a layer for it when what is at its ends shows it.
    Conductor,
    /// Neither a conductor nor a part of a symbol: a mechanical link, a text drawn in lines, the title block.
    Apart,
}

/// Names hardly anybody else gives a layer, and how many of them a drawing uses at least.
const OWN: [&str; 13] = ["SYMS", "TERMS", "TAGS", "LINK", "LOCBOX", "WIRENO", "WIREREF", "WIREREF_DEST", "WIRECOPY", "WIREFIXED", "XREF", "XREFCHILD", "DESCCHILD"];
const OWN_LEAST: usize = 3;
const NUMBERS: [&str; 5] = ["WIRENO", "WIRECOPY", "WIREFIXED", "WIREREF", "WIREREF_DEST"];
/// Parts of symbols are drawn on `MISC`, and anything on `0` and `SYMS`: they tell nothing.
const APART: [&str; 9] = ["LINK", "LOCBOX", "TAGS", "TERMS", "DESC", "DESCCHILD", "XREF", "XREFCHILD", "LOC"];
/// The types of wires have a color and a size in their name: `RED_2.5mm^2`, `10AWG_BLK`.
const COLORS: [&str; 39] = [
    "BK", "BLK", "BLACK", "BU", "BLU", "BLUE", "BN", "BRN", "BROWN", "GN", "GRN", "GREEN", "GY", "GRY", "GREY", "GRAY", "OG", "ORG", "ORANGE", "PK", "PNK", "PINK", "PUR", "PURPLE", "VT", "VIO", "VIOLET", "RD", "RED", "TAN", "WH", "WHT", "WHITE", "YE", "YEL", "YELLOW", "GNYE", "GRN/YEL", "GN/YE",
];
/// One closed outline or text at most for so many lines of conductors.
const OTHERS: usize = 10;

/// The name of the layer in capitals, without that of the file it was taken from.
fn name(group: &str) -> Option<String> {
    let name = group.strip_prefix("oc:")?;
    Some(name.rsplit('|').next()?.trim().to_uppercase())
}

fn of_conductors(name: &str) -> bool {
    let parts = || name.split(['_', '-', ' ']);
    name == "WIRES" || parts().any(|p| COLORS.contains(&p)) && parts().any(|p| p.starts_with(|c: char| c.is_ascii_digit()))
}

fn is_apart(name: &str) -> bool {
    APART.contains(&name) || NUMBERS.contains(&name) || name.starts_with("TITLE")
}

/// What is on a layer: upright lines, slants, and what a conductor is not.
#[derive(Default)]
struct Content {
    lines: usize,
    slants: usize,
    others: usize,
}

impl Content {
    fn add(&mut self, p: &Path) {
        if closed(p) || p.fill.is_some() && !wires::is_dot(p) {
            self.others += 1;
            return;
        }
        for s in &p.segments {
            match s {
                Segment::Line(a, b) if dist(*a, *b) <= SKEW => {}
                Segment::Line(..) if wires::upright(std::slice::from_ref(s)) => self.lines += 1,
                Segment::Line(..) => self.slants += 1,
                Segment::Arc { .. } | Segment::Bezier(_) => {}
                _ => self.others += 1,
            }
        }
    }

    fn conductors(&self) -> bool {
        self.lines > 0 && self.slants <= self.lines && self.others * OTHERS <= self.lines
    }
}

fn closed(p: &Path) -> bool {
    let ends = |s: Option<&Segment>| s.and_then(Segment::ends);
    p.segments.len() >= 3 && ends(p.segments.first()).zip(ends(p.segments.last())).is_some_and(|(a, b)| dist(a.0, b.1) <= TOUCH)
}

/// An open run of lines, or the arc by which a conductor passes another one.
fn is_stroke(p: &Path) -> bool {
    let line = |s: &Segment| matches!(s, Segment::Line(..));
    let arc = |s: &Segment| matches!(s, Segment::Arc { .. } | Segment::Bezier(_));
    p.fill.is_none() && p.stroke.is_some() && !closed(p) && (p.segments.iter().all(line) || p.segments.iter().all(arc))
}

/// Gives the paths and texts of all sheets the role of their layer. Nothing has one when the names are not those of the
/// program, and a layer of conductors has none when something else is drawn on it.
pub fn settle(pages: &mut [Page]) {
    let mut used: BTreeSet<String> = BTreeSet::new();
    let mut content: BTreeMap<String, Content> = BTreeMap::new();
    for page in pages.iter() {
        for (name, p) in page.paths.iter().filter_map(|p| Some((name(&p.group)?, p))) {
            if of_conductors(&name) {
                content.entry(name.clone()).or_default().add(p);
            }
            used.insert(name);
        }
        for name in page.texts.iter().filter_map(|t| name(&t.group)) {
            if of_conductors(&name) {
                content.entry(name.clone()).or_default().others += 1;
            }
            used.insert(name);
        }
    }
    if used.iter().filter(|n| OWN.contains(&n.as_str())).count() < OWN_LEAST {
        return;
    }
    for page in pages {
        for p in &mut page.paths {
            let Some(name) = name(&p.group) else { continue };
            if is_apart(&name) {
                p.role = Role::Apart;
            } else if is_stroke(p) && content.get(&name).is_some_and(Content::conductors) {
                p.role = Role::Conductor;
            }
        }
        for t in &mut page.texts {
            // The numbers of the wires are what is looked for.
            if name(&t.group).is_some_and(|n| is_apart(&n) && !NUMBERS.contains(&n.as_str())) {
                t.role = Role::Apart;
            }
        }
    }
}

#[cfg(test)]
mod tests;
