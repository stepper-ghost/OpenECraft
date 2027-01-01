//! Tags without a sign, as AutoCAD plans write them: `Q101` stands beside its device on any side, mostly at its left.
//! Each tag goes to one device, those nearest to each other first; what is as near to two is left out.

use crate::labels::from_line;
use crate::page::{dist, holds, union, Page, Point, Rect, Segment};
use crate::symbols::{Drawing, Group};
use crate::tags::{between, is_strip, middle, tags_at_right, Block};
use std::collections::{BTreeMap, BTreeSet};

/// Farthest a tag stands from its device.
const REACH: f64 = 15.0;
/// What a tag on another side than the left is counted farther away.
const OTHER_SIDE: f64 = 6.0;
const UNCLEAR: f64 = 1.0;
/// Names of connections stand this close to theirs.
const AT_PIN: f64 = 3.5;
/// The poles of a device: how far apart, and how equal.
const POLES: f64 = 11.0;
const EQUAL: f64 = 0.3;
const SMALL: f64 = 3.5;
/// From this length on a line alone is no part of a device.
const LONG: f64 = 30.0;
/// Parts of a device meet.
const MEET: f64 = 0.05;

fn letters(s: &str) -> &str {
    let s = s.trim_start_matches('-');
    s.trim_end_matches(|c: char| !c.is_ascii_alphabetic()).trim_end_matches(|c: char| c.is_ascii_digit())
}

/// How far the tag is, those at the left before others.
fn cost(tag: Rect, g: Rect) -> f64 {
    let left = tag[0] < g[0] && tag[1] <= g[3] && tag[3] >= g[1];
    between(tag, g) + if left { 0.0 } else { OTHER_SIDE }
}

/// A symbol of nothing but one long straight line, whole or in dashes, as the one along a row of terminals: what meets it
/// are different devices.
fn is_line(page: &Page, g: &Group) -> bool {
    let mut ends = Vec::new();
    for s in g.paths.iter().flat_map(|i| &page.paths[*i].segments) {
        let Segment::Line(a, b) = s else { return false };
        ends.extend([*a, *b]);
    }
    let Some(&first) = ends.first() else { return false };
    let far = |p: Point| ends.iter().copied().max_by(|a, b| dist(*a, p).total_cmp(&dist(*b, p))).unwrap_or(p);
    let a = far(first);
    let b = far(a);
    dist(a, b) >= LONG && ends.iter().all(|p| from_line(*p, a, b) <= MEET)
}

/// `X1` and `X2`, each at a connection of one symbol, name these.
pub fn name_connections(blocks: &[Block], g: &Group) -> Vec<usize> {
    let r = g.frame;
    let at = |b: &Block| g.pins.iter().any(|p| crate::tags::from_frame(p.at, b.frame) <= AT_PIN) || between(b.frame, r) <= 0.0;
    let near: Vec<usize> = (0..blocks.len()).filter(|k| at(&blocks[*k])).collect();
    near.iter().copied().filter(|k| near.iter().any(|o| blocks[*o].text != blocks[*k].text && blocks[*o].text.len() == blocks[*k].text.len() && letters(&blocks[*o].text) == letters(&blocks[*k].text))).collect()
}

/// The blocks of the symbols with connections, by the index of the symbol.
pub fn assign(page: &Page, d: &Drawing, groups: &[usize], blocks: &[Block]) -> BTreeMap<usize, usize> {
    let frame = |g: usize| d.groups[g].frame;
    // The frame of a sheet or an area with several devices is none.
    let groups: Vec<usize> = groups.iter().copied().filter(|g| blocks.iter().filter(|b| holds(frame(*g), middle(b.frame), 0.0)).map(|b| &b.text).collect::<BTreeSet<_>>().len() < 2).collect();
    let groups: Vec<usize> = groups.into_iter().filter(|g| !is_line(page, &d.groups[*g])).collect();
    let groups = &groups[..];
    let mut names: Vec<usize> = groups.iter().flat_map(|g| name_connections(blocks, &d.groups[*g])).collect();
    names.sort_unstable();
    // Parts that meet are one device.
    let mut of: Vec<usize> = (0..groups.len()).collect();
    for i in 0..groups.len() {
        for j in 0..i {
            if of[i] != of[j] && between(frame(groups[i]), frame(groups[j])) <= MEET && !crate::terminals::is_circle(page, &d.groups[groups[i]]) && !crate::terminals::is_circle(page, &d.groups[groups[j]]) {
                let (from, to) = (of[i], of[j]);
                of.iter_mut().filter(|o| **o == from).for_each(|o| *o = to);
            }
        }
    }
    let far = |k: usize, device: usize| (0..groups.len()).filter(|i| of[*i] == device).map(|i| cost(blocks[k].frame, frame(groups[i]))).fold(f64::INFINITY, f64::min);
    let mut devices = of.clone();
    devices.sort_unstable();
    devices.dedup();
    let mut pairs: Vec<(f64, usize, usize)> = Vec::new();
    for k in (0..blocks.len()).filter(|k| names.binary_search(k).is_err()) {
        pairs.extend(devices.iter().map(|v| (far(k, *v), k, *v)).filter(|p| p.0 <= REACH));
    }
    // Where a terminal is drawn right at a device, a tag right at both is that of the terminal if it names a strip, any other
    // that of the device.
    let terminals: BTreeSet<usize> = (0..groups.len()).filter(|i| crate::terminals::is_circle(page, &d.groups[groups[*i]])).map(|i| of[i]).collect();
    let meet = |a: usize, b: usize| (0..groups.len()).filter(|i| of[*i] == a).any(|i| (0..groups.len()).filter(|j| of[*j] == b).any(|j| between(frame(groups[i]), frame(groups[j])) <= MEET));
    let fits = |p: &(f64, usize, usize)| terminals.contains(&p.2) == is_strip(&blocks[p.1].text);
    let others: Vec<bool> = pairs.iter().map(|p| p.0 <= AT_PIN && !fits(p) && pairs.iter().any(|q| q.1 == p.1 && q.2 != p.2 && (q.0 - p.0).abs() < UNCLEAR && fits(q) && meet(p.2, q.2))).collect();
    let mut other = others.into_iter();
    pairs.retain(|_| !other.next().unwrap_or(false));
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut found: BTreeMap<usize, usize> = BTreeMap::new();
    let symbols: Vec<(usize, Rect)> = groups.iter().enumerate().map(|(i, g)| (i, frame(*g))).collect();
    for (i, k) in tags_at_right(&symbols, blocks) {
        if names.binary_search(&k).is_err() && !found.contains_key(&of[i]) && !found.values().any(|b| *b == k) {
            found.insert(of[i], k);
            pairs.retain(|p| p.1 != k && p.2 != of[i]);
        }
    }
    let mut frames = BTreeMap::new();
    for (i, &v) in of.iter().enumerate() {
        let r = frame(groups[i]);
        frames.entry(v).and_modify(|f| *f = union(*f, r)).or_insert(r);
    }
    for (k, v) in translated(&pairs, blocks, &frames) {
        found.insert(v, k);
        pairs.retain(|p| p.1 != k && p.2 != v);
    }
    while let Some(&(c, k, v)) = pairs.first() {
        let rival = |p: &&(f64, usize, usize)| p.0 - c < UNCLEAR && (p.2 == v && blocks[p.1].text != blocks[k].text || p.1 == k && p.2 != v && apart(d, groups, &of, p.2, v).is_none());
        if let Some(&(_, other, device)) = pairs.iter().find(rival) {
            // Neither is clear, nor what either could be of.
            pairs.retain(|p| p.1 != k && p.1 != other && p.2 != v && p.2 != device);
            continue;
        }
        found.insert(v, k);
        pairs.retain(|p| p.1 != k && p.2 != v);
    }
    // The other poles of a device stand beside it in a row; the closest first.
    loop {
        let mut near: Vec<(f64, usize, usize)> = devices.iter().filter(|v| !found.contains_key(v)).flat_map(|v| found.iter().filter_map(|(o, k)| Some((apart(d, groups, &of, *o, *v)?, *v, *k))).collect::<Vec<_>>()).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let Some(&(far, v, k)) = near.first() else { break };
        if near.iter().any(|n| n.1 == v && n.0 - far <= EQUAL && blocks[n.2].text != blocks[k].text) {
            break;
        }
        found.insert(v, k);
    }
    (0..groups.len()).filter_map(|i| Some((groups[i], *found.get(&of[i])?))).collect()
}

/// Two neighbours may have their labels on the right, with the first label
/// closer to the second device. Prefer the one-to-one translation of both
/// labels only when each has just one such match and the devices agree.
fn translated(pairs: &[(f64, usize, usize)], blocks: &[Block], devices: &BTreeMap<usize, Rect>) -> Vec<(usize, usize)> {
    let aligned = |k: usize, v: usize| {
        let (r, b) = (devices[&v], blocks[k].frame);
        b[0] >= r[2] && b[1] <= r[3] && b[3] >= r[1] && !is_strip(&blocks[k].text)
    };
    let mut matched = Vec::new();
    for &(_, k, v) in pairs.iter().filter(|p| aligned(p.1, p.2)) {
        let (r, b) = (devices[&v], blocks[k].frame);
        let same = |&(_, j, u): &(f64, usize, usize)| {
            let (s, a) = (devices[&u], blocks[j].frame);
            j != k && u != v && blocks[k].text != blocks[j].text && letters(&blocks[k].text) == letters(&blocks[j].text)
                && aligned(j, u) && crate::places::alike(r, s) && (r[1] - s[1]).abs() <= EQUAL
                && (a[0] - b[0] - s[2] + r[2]).abs() <= EQUAL && (a[1] - b[1]).abs() <= EQUAL && (a[3] - b[3]).abs() <= EQUAL
        };
        if pairs.iter().any(same) {
            matched.push((k, v));
        }
    }
    matched.iter().copied().filter(|(k, v)| matched.iter().filter(|p| p.0 == *k || p.1 == *v).count() == 1).collect()
}

/// How far two devices of the same shape stand side by side, as poles are drawn.
fn apart(d: &Drawing, groups: &[usize], of: &[usize], a: usize, b: usize) -> Option<f64> {
    let whole = |v: usize| (0..groups.len()).filter(|i| of[*i] == v).map(|i| d.groups[groups[i]].frame).reduce(union);
    let (r, s) = (whole(a)?, whole(b)?);
    let equal = [1, 3].iter().all(|k| (r[*k] - s[*k]).abs() <= EQUAL) && (r[2] - r[0] - s[2] + s[0]).abs() <= EQUAL;
    // Terminals have a tag each.
    let terminal = r[2] - r[0] <= SMALL && r[3] - r[1] <= SMALL;
    let far = (r[0] - s[0]).abs();
    (equal && !terminal && far <= POLES).then_some(far)
}

#[cfg(test)]
mod tests;
