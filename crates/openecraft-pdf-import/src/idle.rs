//! Ends of lines at a symbol that are no connection of it.

use crate::page::Page;
use crate::plan::Plan;
use crate::symbols::{Drawing, Pin};
use crate::tags::{self, Tagged};
use crate::wires::{Wiring, SKEW};
use std::collections::{BTreeMap, HashSet};

/// The two connections of a contact are on one axis, and its linkage ends this far from them at least.
const ON_AXIS: f64 = 0.1;

/// The frame of the sheet, drawn in one path, is no symbol, whatever line of the form or conductor ends at it.
pub fn leave_sheet_frame(page: &Page, d: &mut Drawing) {
    for g in d.groups.iter_mut().filter(|g| g.paths.len() == 1 && tags::frames_sheet(page, g.frame)) {
        g.pins.clear();
    }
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
