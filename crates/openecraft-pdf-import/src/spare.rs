//! Terminals of devices that no conductor leads to, told by others on the sheet that are drawn alike.

use crate::page::{dist, Page, Point, Text};
use crate::symbols::{Drawing, Pin};
use crate::tags::{between, free_name, from_frame, is_connector, level, Tagged};
use crate::terminals;
use crate::wires::Dir;
use std::collections::{BTreeMap, BTreeSet, HashSet};

#[cfg(test)]
mod tests;

/// How exactly two of them are alike, and how far something else is from a connection of one.
const ALIKE: f64 = 0.1;
const CLEAR: f64 = 0.3;
/// The name right beside a terminal: how far from it in sizes of its letters, and its most letters.
const BESIDE: f64 = 1.0;
const LETTERS: usize = 6;
/// How much nearer a name is to its terminal than to another one.
const NEARER: f64 = 0.2;
/// A name this near to another connection may have been taken for that of this one.
const OTHERS: f64 = 5.0;
/// The two leads of a ring are not equally long.
const LEADS_APART: f64 = 0.3;

/// Turned by quarters.
fn turned(p: Point, quarters: usize) -> Point {
    (0..quarters).fold(p, |p, _| [-p[1], p[0]])
}

/// A ring with the same leads as one a conductor leads to, perhaps turned, and with a name beside it is a terminal as well.
/// It gets the connections of that one. Where the conductor is in one line with the lead, that one is a ring alone: then the
/// ends of its leads are the connections. They must not join anything. Returns these terminals.
pub fn terminals(page: &Page, d: &mut Drawing) -> Vec<usize> {
    let from = |c: Point, p: Point| [p[0] - c[0], p[1] - c[1]];
    let rings: Vec<(usize, Point, f64, Vec<Point>)> = d.groups.iter().enumerate().filter(|g| !g.1.mark).filter_map(|(g, group)| {
        let (c, r, ends) = terminals::leads(page, group)?;
        Some((g, c, r, ends.into_iter().map(|e| from(c, e)).collect()))
    }).collect();
    let pins = |g: usize| &d.groups[g].pins;
    let wired: Vec<_> = rings.iter().filter(|o| pins(o.0).iter().any(|p| p.wire.is_some())).collect();
    let named = |g: usize| page.texts.iter().any(|t| {
        let name = t.text.trim();
        !t.hidden && (1..=LETTERS).contains(&name.chars().count()) && !name.contains(' ') && between(t.bounds(), d.groups[g].frame) <= BESIDE * t.size
    });
    let taken = |g: usize| d.groups.iter().enumerate().any(|(n, o)| n != g && !o.pins.is_empty() && d.groups[g].paths.iter().any(|p| o.paths.contains(p)));
    let clear = |at: Point| {
        d.groups.iter().flat_map(|g| &g.pins).all(|p| dist(p.at, at) > CLEAR)
            && d.wiring.wires.iter().zip(&d.wiring.net_of).filter(|w| d.wiring.nets[*w.1].real).all(|(w, _)| crate::labels::from_line(at, w.a, w.b) > CLEAR)
    };
    let mut found: Vec<(usize, Point, Vec<Point>)> = Vec::new();
    for (g, c, r, ends) in rings.iter().filter(|o| !o.3.is_empty() && pins(o.0).is_empty()) {
        let same = || wired.iter().filter(|o| (o.2 - r).abs() <= ALIKE);
        let like = |o: &(usize, Point, f64, Vec<Point>)| (0..4).find(|q| o.3.iter().all(|e| ends.iter().any(|f| dist(turned(*e, *q), *f) <= ALIKE)));
        let twin = same().filter(|o| o.3.len() == ends.len()).filter_map(|o| Some((*o, like(o)?))).max_by_key(|(o, q)| (pins(o.0).len(), 4 - q));
        let at = match twin {
            Some((o, q)) => pins(o.0).iter().map(|p| turned(from(o.1, p.at), q)).collect(),
            None if same().any(|o| o.3.is_empty()) => ends.clone(),
            None => continue,
        };
        let at: Vec<Point> = at.into_iter().map(|p| [c[0] + p[0], c[1] + p[1]]).collect();
        if named(*g) && !taken(*g) && at.iter().all(|p| clear(*p) && found.iter().flat_map(|f| &f.2).all(|o| dist(*o, *p) > CLEAR)) {
            found.push((*g, *c, at));
        }
    }
    let free = found.iter().map(|f| f.0).collect();
    for (g, c, at) in found {
        // Away from the ring, as a conductor would lead.
        let dir = |p: Point| match from(c, p) {
            [x, y] if x.abs() > y.abs() => if x > 0.0 { Dir::Right } else { Dir::Left },
            [_, y] => if y > 0.0 { Dir::Down } else { Dir::Up },
        };
        d.groups[g].pins.extend(at.into_iter().map(|at| Pin { at, wire: None, dir: Some(dir(at)) }));
    }
    free
}

/// The tags of a drawing with these terminals. All other symbols keep what they have without them, as one more in a row may
/// change whose a tag is. Only a name that stands beside one of the terminals is no longer that of a connection near to it.
pub fn beside(page: &Page, d: &mut Drawing, free: &[usize], read: impl Fn(&Drawing) -> BTreeMap<usize, Tagged>) -> BTreeMap<usize, Tagged> {
    if free.is_empty() {
        return read(d);
    }
    let mut all = read(d);
    let pins: Vec<Vec<Pin>> = free.iter().map(|g| std::mem::take(&mut d.groups[*g].pins)).collect();
    let mut tags = read(d);
    for (g, pins) in free.iter().zip(pins) {
        d.groups[*g].pins = pins;
        tags.remove(g);
    }
    for (g, mut t) in free.iter().filter_map(|g| Some((*g, all.remove(g)?))) {
        let frame = d.groups[g].frame;
        let here: Vec<&Text> = page.texts.iter().filter(|x| !x.hidden && between(x.bounds(), frame) <= BESIDE * x.size).collect();
        for x in here.iter().filter(|x| t.names.iter().any(|n| n == x.text.trim())) {
            for (o, other) in tags.iter_mut().filter(|o| !free.contains(o.0)) {
                for (_, n) in d.groups[*o].pins.iter().zip(&mut other.names).filter(|(q, n)| n.as_str() == x.text.trim() && from_frame(q.at, x.bounds()) <= OTHERS) {
                    n.clear();
                }
            }
        }
        // With the number of the next one as near it is not clear which is its own.
        let numbers: BTreeSet<&str> = here.iter().map(|x| x.text.trim()).filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())).collect();
        if numbers.len() > 1 {
            t.number.clear();
        }
        tags.insert(g, t);
    }
    tags
}

/// The names of such terminals. They stand beside the ring, not at the end of its lead, and are no names of other symbols.
/// With a lead at either side of the ring it is that of the longer one, which leads out of the device.
pub fn names(page: &Page, d: &Drawing, groups: &[usize], names: &mut BTreeMap<(usize, usize), String>) {
    let rings: Vec<(usize, Point, f64)> = d.groups.iter().enumerate().filter_map(|(g, group)| terminals::leads(page, group).map(|(c, r, _)| (g, c, r))).collect();
    let texts: Vec<&Text> = page.texts.iter().filter(|t| !t.hidden && level(t) && t.text.trim().chars().count() <= LETTERS && free_name(t.text.trim()) && !is_connector(t.text.trim())).collect();
    let groups: HashSet<usize> = groups.iter().copied().collect();
    for &(g, c, r) in rings.iter().filter(|o| groups.contains(&o.0) && d.groups[o.0].pins.iter().all(|p| p.wire.is_none())) {
        let pins = &d.groups[g].pins;
        let far = |i: usize| dist(pins[i].at, c);
        let outer = match pins.len() {
            1 => 0,
            2 if (far(0) - far(1)).abs() > LEADS_APART => usize::from(far(1) > far(0)),
            _ => continue,
        };
        let away = |t: &Text, c: Point, r: f64| from_frame(c, t.bounds()) - r;
        let mut near: Vec<(f64, &Text)> = texts.iter().map(|t| (away(t, c, r), *t)).filter(|t| t.0 <= BESIDE * t.1.size).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (own, t) = match near[..] {
            [t] => t,
            [t, u, ..] if u.0 - t.0 > NEARER => t,
            _ => continue,
        };
        if rings.iter().any(|o| o.0 != g && dist(o.1, c) > ALIKE && away(t, o.1, o.2) - own <= NEARER) {
            continue;
        }
        let name = t.text.trim();
        names.insert((g, outer), name.to_string());
    }
}
