//! Ends of lines at a symbol that are no connection of it, and lines beside one that are no conductor.

use crate::page::{dist, Page, Path, Point, Rect, Segment};
use crate::plan::Plan;
use crate::symbols::{is_line, Drawing, Group, Pin};
use crate::tags::{self, Tagged};
use crate::wires::{Wire, Wiring, SKEW, TOUCH};
use std::collections::{BTreeMap, HashSet};

/// The two connections of a contact are on one axis, and its linkage ends this far from them at least.
const ON_AXIS: f64 = 0.1;
/// The sides of the square that stands for a drive by hand, and how far its axis ends from the dash that goes on to the
/// contact.
const DRIVE: std::ops::RangeInclusive<f64> = 1.0..=6.0;
const COUPLING: f64 = 2.5;

/// The frame of the sheet, drawn in one path, is no symbol, whatever line of the form or conductor ends at it.
pub fn leave_sheet_frame(page: &Page, d: &mut Drawing) {
    for g in d.groups.iter_mut().filter(|g| g.paths.len() == 1 && tags::frames_sheet(page, g.frame)) {
        g.pins.clear();
    }
}

/// The axis of a drive by hand is no conductor but a part of the device: it goes through the middle of the square of the
/// drive, has nothing but a handle at its outer end and is in line with a dash of a contact it leads to. Whatever else is
/// at it, a connection, a further conductor, a number or an arrow, it stays a conductor, as one that ends open beside a
/// device does.
pub fn leave_drives(page: &Page, d: &mut Drawing) {
    let w = &d.wiring;
    let held: HashSet<usize> = d.groups.iter().flat_map(|g| &g.pins).filter_map(|p| p.wire).map(|k| w.net_of[k]).chain(d.interruptions.iter().map(|i| i.net)).collect();
    let squares: Vec<Rect> = page.paths.iter().filter_map(square).collect();
    let texts: HashSet<usize> = w.unnumbered.iter().map(|u| u.0).collect();
    let axes: Vec<usize> = (0..w.nets.len()).filter(|n| {
        let wires = &w.nets[*n].wires;
        let bare = |k: &usize| w.wires[*k].number.is_none() && !texts.contains(k);
        w.nets[*n].real && !held.contains(n) && wires.iter().all(bare) && wires.iter().any(|k| is_drive(page, w, &d.groups, &squares, *k, wires))
    }).collect();
    for n in axes {
        d.wiring.nets[n].real = false;
        for k in d.wiring.nets[n].wires.clone() {
            d.wiring.wires[k].graphic = true;
        }
    }
}

/// The square of a drive by hand, drawn in one path.
fn square(p: &Path) -> Option<Rect> {
    let r = p.bounds()?;
    let closed = match &p.segments[..] {
        [Segment::Rect(..)] => true,
        [a, b, c, d] => {
            let sides: Vec<_> = [a, b, c, d].into_iter().filter_map(is_line).collect();
            let level = |s: &(Point, Point)| (s.0[0] - s.1[0]).abs() <= SKEW || (s.0[1] - s.1[1]).abs() <= SKEW;
            sides.len() == 4 && sides.iter().all(level) && (0..4).all(|k| dist(sides[k].1, sides[(k + 1) % 4].0) <= TOUCH)
        }
        _ => false,
    };
    (closed && DRIVE.contains(&(r[2] - r[0])) && DRIVE.contains(&(r[3] - r[1]))).then_some(r)
}

/// The wire `axis` goes from the handle, all there is of its net besides, through the middle of a square towards the way
/// between two connections of a symbol, and a dash of this symbol goes on in line with it.
fn is_drive(page: &Page, w: &Wiring, groups: &[Group], squares: &[Rect], axis: usize, net: &[usize]) -> bool {
    let Wire { a, b, .. } = &w.wires[axis];
    // Along the axis and across it.
    let Some(k) = (0..2).find(|k| (a[1 - k] - b[1 - k]).abs() <= SKEW) else { return false };
    let at = a[1 - k];
    let from = |outer: &Point, inner: &Point| {
        let way = (inner[k] - outer[k]).signum();
        let ahead = |v: f64| (v - inner[k]) * way;
        let handle = |n: &usize| *n == axis || {
            let l = &w.wires[*n];
            (l.a[k] - l.b[k]).abs() <= SKEW && dist(l.a, l.b) <= *DRIVE.end() && (dist(l.a, *outer) <= TOUCH || dist(l.b, *outer) <= TOUCH)
        };
        let through = |r: &Rect| {
            let (low, high) = (outer[k].min(inner[k]), outer[k].max(inner[k]));
            low < r[k] - TOUCH && r[k + 2] + TOUCH < high && ((r[1 - k] + r[3 - k]) / 2.0 - at).abs() <= TOUCH
        };
        let leads_to = |g: &Group| {
            let across = |p: &Pin, q: &Pin| (p.at[k] - q.at[k]).abs() <= ON_AXIS && ahead(p.at[k]) > 0.0 && (p.at[1 - k] - at) * (q.at[1 - k] - at) < 0.0;
            let contact = |end: f64| g.pins.iter().enumerate().any(|(i, p)| g.pins[i + 1..].iter().any(|q| across(p, q) && ahead(end) <= ahead(p.at[k]) + ON_AXIS));
            let dash = |s: &Segment| is_line(s).is_some_and(|(p, q)| {
                let (near, end) = if ahead(p[k]) < ahead(q[k]) { (p[k], q[k]) } else { (q[k], p[k]) };
                (p[1 - k] - at).abs() <= ON_AXIS && (q[1 - k] - at).abs() <= ON_AXIS && (0.0..=COUPLING).contains(&ahead(near)) && contact(end)
            });
            !(g.frame[k]..=g.frame[k + 2]).contains(&outer[k]) && g.paths.iter().filter_map(|p| page.paths.get(*p)).flat_map(|p| &p.segments).any(dash)
        };
        net.iter().all(handle) && squares.iter().any(through) && groups.iter().any(leads_to)
    };
    from(a, b) || from(b, a)
}

/// The line that couples the poles of a device or leads to its button is no conductor: where it ends beside the way through
/// a contact, between its two connections, there is none. The button at its other end is no symbol of its own then.
pub fn uncouple(d: &mut Drawing, plan: &mut Plan, tags: &mut BTreeMap<usize, Tagged>) {
    let w = &d.wiring;
    let mut linkages: HashSet<usize> = HashSet::new();
    for (g, group) in d.groups.iter_mut().enumerate().filter(|g| plan.symbols[g.0]) {
        let side = beside(w, &group.pins, tags.get(&g).map_or(&[][..], |t| &t.names[..]));
        if side.is_empty() {
            continue;
        }
        linkages.extend(side.iter().filter_map(|i| group.pins[*i].wire).map(|k| w.net_of[k]));
        // What is left keeps its order.
        let stays: Vec<Option<usize>> = (0..group.pins.len()).map(|i| (!side.contains(&i)).then(|| i - side.iter().filter(|s| **s < i).count())).collect();
        let mut k = 0usize..;
        group.pins.retain(|_| k.next().is_some_and(|i| stays[i].is_some()));
        if let Some(t) = tags.get_mut(&g) {
            let mut k = 0usize..;
            t.names.retain(|_| k.next().is_some_and(|i| stays.get(i).is_some_and(Option::is_some)));
            t.unclear = std::mem::take(&mut t.unclear).into_iter().filter_map(|(i, n)| Some((stays.get(i).copied()??, n))).collect();
            t.second = std::mem::take(&mut t.second).into_iter().filter_map(|(i, n)| Some((stays.get(i).copied()??, n))).collect();
        }
    }
    let wired: HashSet<String> = tags.iter().filter(|(g, t)| !t.tag.is_empty() && plan.symbols[**g] && d.groups[**g].pins.iter().any(|p| conducts(w, p))).map(|t| t.1.tag.clone()).collect();
    for (g, group) in d.groups.iter().enumerate().filter(|g| !g.1.pins.is_empty()) {
        let at_linkage = |p: &Pin| !conducts(w, p) && p.wire.is_some_and(|k| linkages.contains(&w.net_of[k]));
        let button = tags.get(&g).is_some_and(|t| wired.contains(&t.tag) && t.names.iter().all(String::is_empty));
        if plan.symbols[g] && button && group.pins.iter().all(at_linkage) {
            plan.symbols[g] = false;
            tags.remove(&g);
        }
    }
}

fn conducts(w: &Wiring, p: &Pin) -> bool {
    p.wire.is_some_and(|k| w.nets[w.net_of[k]].real)
}

/// The connections without a name of a symbol in the way of one conductor at which a line that is none comes from the side.
/// Nothing when one of the others may be a connection.
fn beside(w: &Wiring, pins: &[Pin], names: &[String]) -> Vec<usize> {
    let (through, side): (Vec<usize>, Vec<usize>) = (0..pins.len()).partition(|i| conducts(w, &pins[*i]));
    let [a, b] = through[..] else { return Vec::new() };
    let (a, b) = (pins[a].at, pins[b].at);
    let Some(k) = (0..2).find(|k| (a[1 - k] - b[1 - k]).abs() <= ON_AXIS) else { return Vec::new() };
    let (from, to) = (a[k].min(b[k]) + ON_AXIS, a[k].max(b[k]) - ON_AXIS);
    let from_side = |i: &usize| {
        let across = pins[*i].wire.is_some_and(|n| (w.wires[n].a[k] - w.wires[n].b[k]).abs() <= SKEW);
        across && from < pins[*i].at[k] && pins[*i].at[k] < to && names.get(*i).is_none_or(|n| n.is_empty())
    };
    if side.iter().all(from_side) { side } else { Vec::new() }
}

#[cfg(test)]
mod tests;
