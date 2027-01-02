//! Sheets named after a terminal strip that show what is connected there, conductor by conductor: they are circuits. Whether a
//! page is one is told by its conductors, as its name is that of a list of terminals as well. Cables are often drawn as one line
//! with all their cores: what gathers several terminals this way would join them, it is no conductor.

use crate::page::{dist, Page, Point, Rect, Text};
use crate::symbols::Drawing;
use crate::wires::cores_of_type;
use std::collections::{BTreeMap, BTreeSet};

/// So many conductors at least lead to other symbols, and so many of them for each net that is none.
const LEADING: usize = 3;
const FOR_EACH: usize = 5;
/// Connections of a strip stand in one line, so many at least, of so many nets.
const IN_ROW: usize = 4;
const OF_NETS: usize = 3;
/// Ends are at one place, and connections on one line, in mm.
const SAME: f64 = 0.6;
/// A symbol is no line: so wide at least. What a conductor leads to stands so far from the strip, and a bridge between its
/// terminals runs this near to it at most.
const WIDE: f64 = 1.5;
const AWAY: f64 = 10.0;
const BRIDGE: f64 = 20.0;
/// An end goes back towards the strip by more than this.
const BACK: f64 = 1.0;

/// A core goes on behind the line of its cable within this. The type of a cable stands so near along its line, for this share
/// of its length at least.
const BEHIND: f64 = 60.0;
const BESIDE: f64 = 2.5;
const ALONG: f64 = 0.8;

/// A connection: its place, the axis of its conductor and the way it leaves, and the symbols there.
struct End {
    at: Point,
    axis: usize,
    way: i8,
    groups: Vec<usize>,
}

/// The nets that are whole cables or join what the print does not join, if the conductors of the page lead from a strip to other symbols.
pub(super) fn leading(page: &Page, d: &Drawing) -> Option<BTreeSet<usize>> {
    let w = &d.wiring;
    let types: Vec<Rect> = page.texts.iter().filter(|t| cores_of_type(&t.text).is_some_and(|n| n > 1)).map(Text::bounds).collect();
    let (mut whole, mut cut) = (BTreeSet::new(), Vec::new());
    let mut ends: BTreeMap<usize, Vec<End>> = BTreeMap::new();
    let wide = |r: &Rect| (r[2] - r[0]).min(r[3] - r[1]) >= WIDE;
    for (g, group) in d.groups.iter().enumerate().filter(|g| wide(&g.1.frame)) {
        for pin in &group.pins {
            let (Some(wire), Some(dir)) = (pin.wire, pin.dir) else { continue };
            let net = w.net_of[wire];
            if !w.nets[net].real {
                continue;
            }
            let all = ends.entry(net).or_default();
            if let Some(e) = all.iter_mut().find(|e| dist(e.at, pin.at) < SAME) {
                e.groups.push(g);
            } else {
                let v = dir.vector();
                let axis = usize::from(v[0] == 0.0);
                all.push(End { at: pin.at, axis, way: v[axis] as i8, groups: vec![g] });
            }
        }
    }
    // The sides of strips: connections that leave the same way from one line.
    let mut sides: Vec<(usize, i8, f64, Vec<usize>)> = Vec::new();
    for (net, e) in ends.iter().flat_map(|(n, all)| all.iter().map(move |e| (*n, e))) {
        match sides.iter_mut().find(|s| s.0 == e.axis && s.1 == e.way && (s.2 - e.at[e.axis]).abs() < SAME) {
            Some(s) => s.3.push(net),
            None => sides.push((e.axis, e.way, e.at[e.axis], vec![net])),
        }
    }
    sides.retain(|s| s.3.len() >= IN_ROW && s.3.iter().collect::<BTreeSet<_>>().len() >= OF_NETS);
    let at_side = |e: &End| sides.iter().any(|s| s.0 == e.axis && s.1 == e.way && (s.2 - e.at[e.axis]).abs() < SAME);
    let (mut leading, mut none) = (0, BTreeSet::new());
    for (n, net) in w.nets.iter().enumerate().filter(|n| n.1.real) {
        let all = ends.get(&n).map_or(&[][..], |e| e);
        let free = free_ends(d, &net.wires, all);
        if net.wires.iter().any(|k| types.iter().any(|t| runs_along(w.wires[*k].a, w.wires[*k].b, t))) {
            whole.insert(n);
            continue;
        }
        // Side by side they are cores at the line of their cable, or the connections of a symbol at its edge.
        let level = |a: &(Point, Point)| (0..2).find(|k| (a.0[*k] - a.1[*k]).abs() > SAME).map(|k| (k, a.0[k] > a.1[k]));
        if free.iter().enumerate().any(|(k, a)| level(a).is_some() && free[..k].iter().any(|b| level(a) == level(b))) {
            none.insert(n);
            continue;
        }
        let on: Vec<&End> = all.iter().filter(|e| at_side(e)).collect();
        if let (Some((end, from)), 1) = (free.first(), free.len()) {
            if let Some((axis, forth)) = level(&(*end, *from)) {
                let strip = on.iter().any(|e| e.axis == axis && (e.way > 0) == forth);
                let device = !all.is_empty() || d.interruptions.iter().any(|i| i.net == n);
                cut.push((*end, axis, forth, strip, device));
            }
        }
        let Some(first) = on.first() else { continue };
        // Terminals of two levels stand in two lines.
        let most = on.iter().map(|a| on.iter().filter(|b| (b.axis, b.way) == (a.axis, a.way)).count()).max().unwrap_or(0);
        let goes_on = d.interruptions.iter().any(|i| i.net == n && dist(i.at, first.at) >= AWAY);
        if most >= 2 {
            // A bridge joins terminals and leads nowhere else.
            let near = |p: Point| (p[first.axis] - first.at[first.axis]).abs() <= BRIDGE;
            if all.len() > most || !free.is_empty() || goes_on || !net.wires.iter().all(|k| near(w.wires[*k].a) && near(w.wires[*k].b)) {
                none.insert(n);
            }
        } else if free.iter().any(|(end, from)| (end[first.axis] - first.at[first.axis]).abs() < (from[first.axis] - first.at[first.axis]).abs() - BACK) {
            none.insert(n);
        } else if goes_on || all.iter().any(|e| dist(e.at, first.at) >= AWAY && !e.groups.iter().any(|g| first.groups.contains(g))) {
            leading += 1;
        }
    }
    // A core that ends at the line of its cable goes on behind it at the same place.
    leading += cut.iter().filter(|(end, axis, forth, strip, _)| {
        let goes_on = |at: &Point| (at[1 - axis] - end[1 - axis]).abs() < SAME && (SAME..=BEHIND).contains(&if *forth { at[*axis] - end[*axis] } else { end[*axis] - at[*axis] });
        *strip && cut.iter().any(|c| c.1 == *axis && c.2 != *forth && c.4 && (*forth || !c.3) && goes_on(&c.0))
    }).count();
    (leading >= LEADING && leading >= FOR_EACH * none.len()).then(|| none.into_iter().chain(whole).collect())
}

/// The text stands along this line.
fn runs_along(a: Point, b: Point, t: &Rect) -> bool {
    let k = usize::from((a[0] - b[0]).abs() < (a[1] - b[1]).abs());
    let (from, to) = (a[k].min(b[k]), a[k].max(b[k]));
    to.min(t[k + 2]) - from.max(t[k]) >= ALONG * (t[k + 2] - t[k]) && (a[1 - k] - t[3 - k]).max(t[1 - k] - a[1 - k]) <= BESIDE
}

/// Ends of its lines that touch nothing, and the other end of each of these lines.
fn free_ends(d: &Drawing, wires: &[usize], ends: &[End]) -> Vec<(Point, Point)> {
    let w = &d.wiring.wires;
    let on = |p: Point, k: usize| (0..2).all(|i| p[i] >= w[k].a[i].min(w[k].b[i]) - SAME / 2.0 && p[i] <= w[k].a[i].max(w[k].b[i]) + SAME / 2.0);
    let both = wires.iter().flat_map(|k| [(*k, w[*k].a, w[*k].b), (*k, w[*k].b, w[*k].a)]);
    both.filter(|(k, p, _)| !ends.iter().any(|e| dist(e.at, *p) < SAME) && !wires.iter().any(|o| o != k && on(*p, *o))).map(|(_, p, from)| (p, from)).collect()
}
