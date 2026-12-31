//! What the lines join that are drawn freely between two places.
//!
//! The program of the source connects such a line only where its end is exactly on a connection point. One that ends a
//! little beside it looks the same on the sheet: here each end goes to the point it is drawn to.

#[cfg(test)]
mod tests;

use super::{sheets, End, Role, Sheet, JOINT, LINE, NEAR, WAYS};
use crate::eod::Table;
use crate::project::Project;
use crate::symbols::Libraries;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// How far from its connection point a line may end: symbols and branches draw up to three millimetres up to there.
const REACH: f64 = 3.0 + NEAR;
/// How far beside the line this point may be.
const BESIDE: f64 = 0.5;
/// Of two points an end may be meant for the nearer one is taken only if the other one is farther by this.
const CLEAR: f64 = 0.5;
/// How far a line may run past the connection point it ends beside: into the circle of a terminal.
const PAST: f64 = 0.7;
/// How far a branch may be from the line it is on.
const ON_LINE: f64 = 0.3;

/// A place a line leads to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Place {
    /// A connection point, by its number on the sheet.
    Pin(usize),
    /// A corner or branch: all its points are one.
    Joint(usize),
    /// The end of a line that leads to nothing, by its number on the sheet.
    Open(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Node {
    /// The connection point here, if it is one.
    pub end: Option<End>,
    pub at: (f64, f64),
}

/// Lines that hang together, with the corners, branches and connection points they lead to.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Network {
    pub page: u32,
    pub nodes: Vec<Node>,
    pub edges: Vec<(usize, usize)>,
    /// Ends of lines that lead to nothing.
    pub open: usize,
}

pub(crate) fn networks(project: &Project, instances: &Table, libraries: &Libraries) -> Vec<Network> {
    sheets(project, instances, libraries).into_iter().flat_map(|(page, sheet)| sheet.networks(page)).collect()
}

fn distance(a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// How far along the line from `a` to `b` the point is, and how far beside it.
fn beside(q: (f64, f64), a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    let length = distance(a, b).max(f64::MIN_POSITIVE);
    let (ux, uy) = ((b.0 - a.0) / length, (b.1 - a.1) / length);
    let (x, y) = (q.0 - a.0, q.1 - a.1);
    (x * ux + y * uy, (x * uy - y * ux).abs())
}

impl Sheet {
    fn is_joint(&self, object: usize) -> bool {
        let o = &self.objects[object];
        // Which points of a symbol with more of them are one, nothing says.
        o.role == Role::Through && o.class != LINE && o.points.len() <= 4
    }

    /// The place a point that is not one of a line belongs to.
    fn place_of(&self, point: usize) -> Place {
        let p = &self.points[point];
        if self.is_joint(p.object) {
            return Place::Joint(p.object);
        }
        // Points of an object at one place are one.
        let same = self.objects[p.object].points.iter().find(|&&q| distance(self.points[q].at, p.at) <= NEAR);
        Place::Pin(same.copied().unwrap_or(point))
    }

    /// Whether a line from `a` to `b` that ends beside the connection point can be drawn to it: the point is at its end
    /// and turned to it.
    fn fits(&self, point: usize, a: (f64, f64), b: (f64, f64)) -> bool {
        let (p, length) = (&self.points[point], distance(a, b).max(f64::MIN_POSITIVE));
        let towards = |w: &(i64, i64, f64, f64)| ((b.0 - a.0) * w.2 + (b.1 - a.1) * w.3) / length > 0.9;
        let controller = self.objects[p.object].controller;
        let turned = WAYS.iter().any(|w| p.direction & (w.0 | if controller { w.1 } else { 0 }) != 0 && towards(w));
        let ((x, y), (ux, uy)) = ((p.at.0 - a.0, p.at.1 - a.1), ((b.0 - a.0) / length, (b.1 - a.1) / length));
        // It may also end in the symbol, nearer to this point than to the opposite one.
        let opposite = self.objects[p.object].points.iter().filter(|&&q| q != point).map(|&q| beside(self.points[q].at, p.at, a));
        let inside = opposite.filter(|q| q.1 <= BESIDE && q.0 > 0.0).map(|q| q.0 / 2.0 - CLEAR).fold(PAST, f64::max);
        turned && x * ux + y * uy <= inside
    }

    /// The places the end `from` of a line may be meant for with their distance, the nearest first.
    fn meant(&self, from: usize, other: usize) -> Vec<(f64, Place)> {
        let (a, b) = (self.points[from].at, self.points[other].at);
        let mut out: BTreeMap<Place, f64> = BTreeMap::new();
        let points = self.points.iter().enumerate().filter(|(_, p)| !matches!(self.objects[p.object], ref o if o.class == LINE || o.role == Role::Break));
        for (i, p) in points {
            let place = self.place_of(i);
            let middle = if let Place::Joint(o) = place { self.objects[o].at } else { p.at };
            let d = distance(a, p.at).min(distance(a, middle));
            if d <= REACH && beside(middle, a, b).1 <= BESIDE {
                out.entry(place).and_modify(|e| *e = e.min(d)).or_insert(d);
            }
        }
        let mut out: Vec<(f64, Place)> = out.into_iter().map(|(p, d)| (d, p)).collect();
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out
    }

    /// Where both ends of a line lead.
    fn ends(&self, [a, b]: [usize; 2]) -> [Place; 2] {
        let meant = [self.meant(a, b), self.meant(b, a)];
        let at = [self.points[a].at, self.points[b].at];
        let exact = |i: usize| meant[i].first().filter(|m| m.0 <= NEAR).map(|m| m.1);
        let clear = |i: usize, not: Option<Place>| {
            let mut all = meant[i].iter().filter(|m| Some(m.1) != not);
            let first = all.next()?;
            let fits = if let Place::Pin(p) = first.1 { self.fits(p, at[i], at[1 - i]) } else { true };
            (fits && all.next().is_none_or(|second| second.0 - first.0 >= CLEAR)).then_some(first.1)
        };
        let length = distance(at[0], at[1]);
        // Something unknown on the line may be what it leads to.
        let unknown = self.unknown.iter().any(|&q| {
            let (along, aside) = beside(q, at[0], at[1]);
            aside <= REACH && (-REACH..=length + REACH).contains(&along)
        });
        // The program of the source goes on from both ends of a slanted line: its way is the one of a connection.
        let goes_on = |p: usize| WAYS.into_iter().any(|w| self.points[p].direction & w.0 != 0 && matches!(self.partner(p, w), Some(Ok(_))));
        let slanted = (at[0].0 - at[1].0).abs().min((at[0].1 - at[1].1).abs()) > BESIDE;
        let on_way = slanted && (exact(0).is_none() || exact(1).is_none()) && goes_on(a) && goes_on(b);
        let from = exact(0).or_else(|| clear(0, exact(1)));
        let to = exact(1).or_else(|| clear(1, from));
        // A stroke between two points that is not longer than the gaps beside it leads to neither.
        let stroke = exact(0).is_none() && exact(1).is_none() && matches!((from, to), (Some(Place::Pin(_)), Some(Place::Pin(_)))) && length <= 2.0 * REACH;
        let [from, to] = if unknown || stroke || on_way { [None, None] } else { [from, to] };
        // Ends of several lines at one place are one.
        let open = |i: usize| {
            let at = self.points[i].at;
            let same = self.points.iter().position(|p| self.objects[p.object].class == LINE && distance(p.at, at) <= NEAR);
            Place::Open(same.unwrap_or(i))
        };
        [from.unwrap_or_else(|| open(a)), to.unwrap_or_else(|| open(b))]
    }

    fn networks(&self, page: u32) -> Vec<Network> {
        let mut edges: BTreeSet<(Place, Place)> = BTreeSet::new();
        let mut open: HashMap<Place, usize> = HashMap::new();
        let mut join = |a: Place, b: Place| {
            if a != b {
                edges.insert((a.min(b), a.max(b)));
            }
        };
        let mut starts = Vec::new();
        for o in self.objects.iter().filter(|o| o.class == LINE) {
            let &[a, b] = &o.points[..] else { continue };
            let ends = self.ends([a, b]);
            let (from, to) = (self.points[a].at, self.points[b].at);
            let length = distance(from, to);
            // Branches on the line divide it.
            let mut on: Vec<(f64, Place)> = self.objects.iter().enumerate().filter(|(i, j)| j.class == JOINT && j.points.len() > 2 && !ends.contains(&Place::Joint(*i))).filter_map(|(i, j)| {
                let (along, aside) = beside(j.at, from, to);
                (aside <= ON_LINE && along > 0.0 && along < length).then_some((along, Place::Joint(i)))
            }).collect();
            on.sort_by(|a, b| a.0.total_cmp(&b.0));
            let way: Vec<Place> = [ends[0]].into_iter().chain(on.into_iter().map(|p| p.1)).chain([ends[1]]).collect();
            way.windows(2).for_each(|p| join(p[0], p[1]));
            starts.push(ends[0]);
            for e in ends.into_iter().filter(|e| matches!(e, Place::Open(_))) {
                *open.entry(e).or_default() += 1;
            }
        }
        if starts.is_empty() {
            return Vec::new();
        }
        // Corners and branches are also connected without a line.
        for (i, p) in self.points.iter().enumerate().filter(|(_, p)| self.is_joint(p.object)) {
            for way in WAYS.into_iter().filter(|w| p.direction & w.0 != 0) {
                if let Some(Ok(j)) = self.partner(i, way) {
                    if self.objects[self.points[j].object].class != LINE {
                        join(self.place_of(i), self.place_of(j));
                    }
                }
            }
        }
        let mut next: BTreeMap<Place, Vec<Place>> = BTreeMap::new();
        for &(a, b) in &edges {
            next.entry(a).or_default().push(b);
            next.entry(b).or_default().push(a);
        }
        let mut seen: BTreeSet<Place> = BTreeSet::new();
        let mut out = Vec::new();
        for start in starts {
            if !next.contains_key(&start) || !seen.insert(start) {
                continue;
            }
            let mut places = vec![start];
            let mut i = 0;
            while i < places.len() {
                places.extend(next[&places[i]].iter().filter(|&&p| seen.insert(p)));
                i += 1;
            }
            let number: HashMap<Place, usize> = places.iter().enumerate().map(|(i, &p)| (p, i)).collect();
            out.push(Network {
                page,
                nodes: places.iter().map(|&p| self.node(p)).collect(),
                edges: edges.iter().filter_map(|(a, b)| Some((*number.get(a)?, *number.get(b)?))).collect(),
                open: places.iter().filter(|p| open.get(p) == Some(&1)).count(),
            });
        }
        out
    }

    fn node(&self, p: Place) -> Node {
        match p {
            Place::Pin(i) => Node { end: Some(self.end(i)), at: self.points[i].at },
            Place::Joint(o) => Node { end: None, at: self.objects[o].at },
            Place::Open(i) => Node { end: None, at: self.points[i].at },
        }
    }
}
