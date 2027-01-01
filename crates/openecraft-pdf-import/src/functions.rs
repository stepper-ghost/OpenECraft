//! What a symbol is in its device: a coil, a contact or the device itself. The names of its connections and its drawing
//! tell it. A contact needs another symbol of its device it belongs to, and names and drawing that say different kinds
//! make none; only the half circle of a main contact counts whatever the names say.

mod blade;

use crate::page::{Page, Segment};
use crate::symbols::{bars, Group};
use crate::tags::Tagged;
use openecraft_core::symbols::ContactKind;
use openecraft_import::model::Function;
use std::collections::{BTreeMap, HashSet};

/// A blade leaves the direction of the sheet by at least this much, in millimetres, on both axes.
const SLANT: f64 = 0.5;

/// What the names of a symbol say it may be.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Named {
    Coil,
    /// Of the control circuit, by the second digit.
    Contact(ContactKind),
    /// Contacts of the main circuit, those of a contactor or a breaker.
    Poles,
}

fn named(names: &[String]) -> Option<Named> {
    let mut names: Vec<&str> = names.iter().map(|n| n.trim()).collect();
    names.sort_unstable();
    // What else touches the frame of a coil may be taken for a connection.
    if names == ["A1", "A2"] || names == ["", "A1", "A2"] {
        return Some(Named::Coil);
    }
    // `1/L1` and `1` are the same connection of a main circuit.
    let mut numbers: Vec<u32> = names.iter().map(|n| n.split_once('/').map_or(*n, |n| n.0).parse().ok()).collect::<Option<_>>()?;
    numbers.sort_unstable();
    if numbers.iter().all(|n| (1..=6).contains(n)) {
        let pairs = numbers.chunks(2).all(|p| p.len() == 2 && p[0] % 2 == 1 && p[1] == p[0] + 1);
        return (pairs && !numbers.is_empty()).then_some(Named::Poles);
    }
    let place = numbers.first().map(|n| n / 10).filter(|p| *p > 0 && numbers.iter().all(|n| n / 10 == *p))?;
    let digits: Vec<u32> = numbers.iter().map(|n| n % 10).collect();
    match digits[..] {
        [1, 2] => Some(Named::Contact(ContactKind::Nc)),
        [3, 4] => Some(Named::Contact(ContactKind::No)),
        [1, 2, 4] => Some(Named::Contact(ContactKind::Changeover)),
        // Those of an overload relay; elsewhere the digits mean a delay, on or off.
        [5, 6] if place == 9 => Some(Named::Contact(ContactKind::Nc)),
        [7, 8] if place == 9 => Some(Named::Contact(ContactKind::No)),
        _ => None,
    }
}

fn has_blade(page: &Page, g: &Group) -> bool {
    g.paths.iter().flat_map(|k| &page.paths[*k].segments).any(|s| matches!(s, Segment::Line(a, b) if (a[0] - b[0]).abs() >= SLANT && (a[1] - b[1]).abs() >= SLANT))
}

impl Devices {
    pub fn has_coil(&self, tag: &str) -> bool {
        self.coils.contains(tag)
    }
}

/// The devices with a coil, and those with a symbol that is no contact.
#[derive(Default)]
pub struct Devices {
    coils: HashSet<String>,
    whole: HashSet<String>,
    /// Those whose coil is known by its drawing.
    drawn: HashSet<String>,
}

impl Devices {
    pub fn add(&mut self, t: &Tagged) {
        if t.tag.is_empty() {
            return;
        }
        match named(&t.names) {
            Some(Named::Coil) => {
                self.coils.insert(t.tag.clone());
                self.whole.insert(t.tag.clone());
            }
            Some(Named::Contact(_)) => {}
            _ if t.names.iter().any(|n| !n.is_empty()) => {
                self.whole.insert(t.tag.clone());
            }
            _ => {}
        }
    }

    /// Finds the coils that names do not tell, among all symbols with a tag: the only one of its device that looks like
    /// a coil, with a name of one or a contact beside it.
    pub fn add_drawn(&mut self, all: &[(&Page, &Group, &Tagged)]) {
        let mut found: BTreeMap<&str, (usize, bool)> = BTreeMap::new();
        for (page, g, t) in all.iter().filter(|s| !s.2.tag.is_empty()) {
            let of = found.entry(t.tag.as_str()).or_default();
            if coil::may_be(page, g, t) {
                of.0 += 1;
                of.1 |= coil::is_box(page, g) && t.names.iter().any(|n| !n.trim().is_empty());
            } else {
                of.0 += usize::from(named(&t.names) == Some(Named::Coil));
                of.1 |= coil::is_contact(page, g);
            }
        }
        let clear: Vec<&str> = found.into_iter().filter(|(tag, (coils, sure))| *coils == 1 && *sure && !self.coils.contains(*tag)).map(|f| f.0).collect();
        for tag in clear {
            self.drawn.insert(tag.into());
            self.coils.insert(tag.into());
            self.whole.insert(tag.into());
        }
    }

    pub fn function(&self, page: &Page, g: &Group, t: &Tagged) -> Function {
        if self.drawn.contains(&t.tag) && coil::may_be(page, g, t) {
            return Function::Coil;
        }
        // Drawn as two bars, a slash is no blade.
        let of_bars = bars::opens(page, g).map(|opens| if opens { ContactKind::Nc } else { ContactKind::No });
        match named(&t.names) {
            Some(Named::Coil) => Function::Coil,
            Some(Named::Contact(kind)) if of_bars.is_none_or(|k| k == kind) && self.whole.contains(&t.tag) && has_blade(page, g) && blade::contact(page, g).is_none_or(|c| c.kind == kind) => Function::Contact(kind),
            Some(Named::Poles) if of_bars.is_none() && self.coils.contains(&t.tag) && has_blade(page, g) && blade::contact(page, g).is_none_or(|c| c.kind == ContactKind::No) => Function::Contact(ContactKind::MainNo),
            _ if self.coils.contains(&t.tag) && blade::main_contact(page, g) => Function::Contact(ContactKind::MainNo),
            _ if self.coils.contains(&t.tag) => match blade::contact(page, g) {
                Some(c) if blade::names_agree(&t.names, c.kind).unwrap_or(c.alone) => Function::Contact(c.kind),
                Some(_) => Function::Main,
                None => of_bars.filter(|kind| blade::names_agree(&t.names, *kind).unwrap_or(true)).map_or(Function::Main, Function::Contact),
            },
            _ => Function::Main,
        }
    }
}

mod coil;

#[cfg(test)]
mod tests;
