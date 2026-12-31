//! Lines the source has drawn freely, as wires that join what they are drawn to.

#[cfg(test)]
mod tests;

use super::union::Union;
use super::ways::{key, pieces, point, wires, Drawn, Key, Piece};
use super::Import;
use crate::autoconnect::lines::Network;
use openecraft_import::model::{Connection, LossKind, Node, Shape, Wire};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

/// The longest straight piece at a branch, in hundredths of a millimetre.
const ARM: i64 = 200;

/// The connection points of a network that lines join without another one between them, with the way: nodes from one to
/// the other. The shorter ways first.
fn ways_between(pins: &[bool], edges: &[(usize, usize)]) -> Vec<Vec<usize>> {
    let mut next: Vec<Vec<usize>> = vec![Vec::new(); pins.len()];
    for &(a, b) in edges {
        next[a].push(b);
        next[b].push(a);
    }
    let mut out = Vec::new();
    for start in (0..pins.len()).filter(|&i| pins[i]) {
        let mut before: Vec<Option<usize>> = vec![None; pins.len()];
        let mut open = VecDeque::from([start]);
        while let Some(i) = open.pop_front() {
            if pins[i] && i != start {
                let mut way = vec![i];
                while let Some(b) = before[way[way.len() - 1]] {
                    way.push(b);
                }
                if start < i {
                    way.reverse();
                    out.push(way);
                }
                continue;
            }
            for &j in &next[i] {
                if j != start && before[j].is_none() {
                    before[j] = Some(i);
                    open.push_back(j);
                }
            }
        }
    }
    out.sort_by_key(Vec::len);
    out
}

/// The program needs straight arms at a branch: one that a slanted line leads to gets a short piece along the axis, the
/// rest of the line begins at its end.
fn straight_arms(places: &mut Vec<Key>, edges: &mut Vec<(usize, usize)>, pins: &[bool]) {
    let mut arms = vec![0; places.len()];
    edges.iter().for_each(|&(a, b)| [a, b].into_iter().for_each(|i| arms[i] += 1));
    let is_branch = |i: usize| pins.get(i) == Some(&false) && arms.get(i).is_some_and(|&n| n > 2);
    for (a, b) in std::mem::take(edges) {
        let (from, to) = (places[a], places[b]);
        let (x, y) = (to.0 - from.0, to.1 - from.1);
        if x == 0 || y == 0 {
            edges.push((a, b));
            continue;
        }
        let arm = ARM.min(x.abs().max(y.abs()) / 3);
        let along = |by: i64| if x.abs() > y.abs() { (by * x.signum(), 0) } else { (0, by * y.signum()) };
        let mut way = vec![a];
        for (i, q, by) in [(a, from, arm), (b, to, -arm)] {
            if is_branch(i) {
                let d = along(by);
                places.push((q.0 + d.0, q.1 + d.1));
                way.push(places.len() - 1);
            }
        }
        way.push(b);
        edges.extend(way.windows(2).map(|p| (p[0], p[1])));
    }
}

/// Drawn lines that are wires.
pub(super) struct Lines {
    pub(super) sheet: usize,
    /// One of their connection points.
    pub(super) node: Option<Node>,
    pub(super) pieces: Vec<Piece>,
}

/// Drawn lines that lead to no connection point: wires where the way of a connection goes over them, else only drawn.
pub(super) struct Strokes {
    pub(super) sheet: usize,
    pub(super) pieces: Vec<Piece>,
    pub(super) place: String,
}

/// Whether an end of one of the pieces is on one of the others.
pub(super) fn touch(a: &[Piece], b: &[Piece]) -> bool {
    let on = |q: Key, p: &Piece| q == p.0 || q == p.1 || inside(q, p.0, p.1);
    let one = |a: &[Piece], b: &[Piece]| a.iter().any(|p| b.iter().any(|q| on(p.0, q) || on(p.1, q)));
    one(a, b) || one(b, a)
}

/// Whether a place is inside of the straight piece between two others, not at its ends.
pub(super) fn inside(q: Key, a: Key, b: Key) -> bool {
    let [ax, ay, bx, by, x, y] = [a.0, a.1, b.0, b.1, q.0, q.1].map(|v| v as f64);
    let length = (bx - ax).hypot(by - ay);
    let along = ((x - ax) * (bx - ax) + (y - ay) * (by - ay)) / length.max(1.0);
    q != a && q != b && along > 0.0 && along < length && ((x - ax) * (by - ay) - (y - ay) * (bx - ax)).abs() / length.max(1.0) <= 2.0
}

impl Import<'_> {
    /// The place of each connection point on the sheets.
    pub(super) fn pin_places(&self) -> HashMap<Node, (usize, Key)> {
        let mut at = HashMap::new();
        for (sheet, page) in self.out.pages.iter().enumerate() {
            for q in &page.placements {
                for (i, pin) in self.out.definitions.get(&q.definition).iter().flat_map(|d| d.pins.iter().enumerate()) {
                    at.entry((q.id.clone(), i)).or_insert((sheet, key((q.at.0 + pin.at.0, q.at.1 + pin.at.1))));
                }
            }
        }
        at
    }

    pub(super) fn drawn_lines(&mut self, networks: &[Network]) {
        if networks.is_empty() {
            return;
        }
        let at = self.pin_places();
        let mut joined: Union<Node> = Union::default();
        self.out.connections.iter().for_each(|c| joined.join(&c.a, &c.b));
        self.out.same_net.iter().for_each(|g| g.iter().skip(1).for_each(|n| joined.join(&g[0], n)));
        let mut number = 0;
        for n in networks {
            let (Some(&sheet), Some(scale)) = (self.sheets.get(&n.page), self.project.pages.get(n.page).map(|p| p.scale)) else { continue };
            let mut nodes: Vec<Option<Node>> = n.nodes.iter().map(|m| self.node(m.end?).filter(|p| at.get(p).is_some_and(|p| p.0 == sheet))).collect();
            let mut places: Vec<Key> = n.nodes.iter().zip(&nodes).map(|(m, node)| match node {
                Some(node) => at[node].1,
                None => key(self.on_sheet((m.at.0 / scale, m.at.1 / scale), Some(n.page))),
            }).collect();
            let mut edges = n.edges.clone();
            straight_arms(&mut places, &mut edges, &nodes.iter().map(Option::is_some).collect::<Vec<bool>>());
            nodes.resize(places.len(), None);
            let of_sheet = self.sheet_name(Some(n.page));
            // A connection point on the way that the line does not lead to would be joined.
            let foreign = at.iter().find(|(p, q)| q.0 == sheet && !nodes.iter().flatten().any(|m| m == *p) && edges.iter().any(|&(a, b)| inside(q.1, places[a], places[b])));
            let foreign = foreign.map(|(p, _)| p.clone());
            let all: Vec<Piece> = edges.iter().flat_map(|&(a, b)| pieces(&[places[a], places[b]]).collect::<Vec<Piece>>()).collect();
            // Lines that touch without a branch are not connected, and wires would be.
            let mut touches = false;
            for l in self.lines.iter().filter(|l| l.sheet == sheet && touch(&l.pieces, &all)) {
                let root = l.node.as_ref().map(|m| joined.root(m));
                touches |= !nodes.iter().flatten().any(|m| Some(joined.root(m)) == root);
            }
            // Nor is it known what a symbol joins that is no connection point here.
            let through = (0..n.nodes.len()).any(|i| n.nodes[i].end.is_some() && nodes[i].is_none() && edges.iter().filter(|e| e.0 == i || e.1 == i).count() > 1);
            let uncertain = foreign.is_some() || touches || through;
            if uncertain {
                self.draw_only(sheet, &all);
                let place = foreign.map_or_else(|| of_sheet.clone(), |p| format!("{} ({of_sheet})", self.node_name(&p)));
                self.find(LossKind::Missing, "drawn lines whose connections are not certain, drawn only", place);
                continue;
            }
            if nodes.iter().all(Option::is_none) {
                self.strokes.push(Strokes { sheet, pieces: all, place: of_sheet });
                continue;
            }
            self.lines.push(Lines { sheet, node: nodes.iter().flatten().next().cloned(), pieces: all });
            let pins: Vec<bool> = nodes.iter().map(Option::is_some).collect();
            let mut ways: Vec<Drawn> = Vec::new();
            let mut new: Vec<String> = Vec::new();
            for way in ways_between(&pins, &edges) {
                let (Some(a), Some(b)) = (&nodes[way[0]], &nodes[way[way.len() - 1]]) else { continue };
                let place = || way.iter().map(|&i| places[i]).collect::<Vec<Key>>();
                let known = self.out.connections.iter().position(|c| c.draw && !c.drawn && ((&c.a, &c.b) == (a, b) || (&c.a, &c.b) == (b, a)));
                if let Some(connection) = known {
                    ways.push(Drawn { connection, net: 0, way: place() });
                    self.out.connections[connection].drawn = true;
                } else if joined.root(a) != joined.root(b) {
                    joined.join(a, b);
                    number += 1;
                    new.push(format!("{} – {} ({of_sheet})", self.node_name(a), self.node_name(b)));
                    ways.push(Drawn { connection: self.out.connections.len(), net: 0, way: place() });
                    self.out.connections.push(Connection { id: format!("L{number}"), a: a.clone(), b: b.clone(), page: of_sheet.clone(), draw: true, drawn: true, ..Default::default() });
                }
            }
            for place in new {
                self.find(LossKind::Different, "connection of a drawn line, not connected in the source", place);
            }
            self.find_some(LossKind::Note, "end of a drawn line that leads to nothing", n.open, of_sheet.clone());
            let on: HashSet<Key> = places.iter().zip(&pins).filter(|p| *p.1).map(|p| *p.0).collect();
            let (mut drawn, _) = wires(&ways, &self.out.connections, &on);
            // What no connection goes over is a wire too.
            let done: HashSet<(Key, Key)> = ways.iter().flat_map(|w| w.way.windows(2)).flat_map(|p| [(p[0], p[1]), (p[1], p[0])]).collect();
            let mut arms: BTreeMap<Key, BTreeSet<Key>> = BTreeMap::new();
            for (a, b) in edges.iter().map(|&(a, b)| (places[a], places[b])).filter(|(a, b)| a != b) {
                arms.entry(a).or_default().insert(b);
                arms.entry(b).or_default().insert(a);
                if !done.contains(&(a, b)) {
                    drawn.push(Wire { id: format!("L{}:{}:{}:{}:{}", n.page, a.0, a.1, b.0, b.1), points: vec![point(a), point(b)], ..Default::default() });
                }
            }
            let page = &mut self.out.pages[sheet];
            page.wires.extend(drawn);
            page.junctions.extend(arms.iter().filter(|(q, to)| to.len() > 2 && !on.contains(q)).map(|(&q, _)| point(q)));
        }
    }

    /// Draws the lines no wire goes over.
    pub(super) fn remaining_strokes(&mut self, wired: &HashSet<(usize, Piece)>) {
        for mut s in std::mem::take(&mut self.strokes) {
            s.pieces.retain(|&p| !wired.contains(&(s.sheet, p)));
            if !s.pieces.is_empty() {
                self.draw_only(s.sheet, &s.pieces);
                self.find(LossKind::Note, "drawn lines that lead to no connection point, drawn only", s.place);
            }
        }
    }

    fn draw_only(&mut self, sheet: usize, lines: &[Piece]) {
        let lines = lines.iter().map(|p| Shape { kind: "Line".into(), points: vec![point(p.0), point(p.1)], ..Default::default() });
        self.out.pages[sheet].shapes.extend(lines);
    }

    /// A connection point as a report names it.
    fn node_name(&self, (id, pin): &Node) -> String {
        let number = |letter: char| id.strip_prefix(letter).and_then(|n| n.parse::<u32>().ok());
        if let Some(f) = number('F').and_then(|i| self.project.functions.get(i)) {
            let name = if f.terminal.name.is_empty() { f.pins.get(*pin).map(String::as_str).unwrap_or_default() } else { &f.terminal.name };
            return if name.is_empty() { f.tag.clone() } else { format!("{}:{name}", f.tag) };
        }
        number('I').and_then(|i| self.project.interruptions.get(i)).map_or_else(|| id.clone(), |p| p.tag.clone())
    }
}
