//! Tags without a sign, as AutoCAD plans write them: `Q101` stands beside its device on any side, mostly at its left.
//! Each tag goes to one device, those nearest to each other first; what is as near to two is left out.

use crate::labels::from_line;
use crate::page::{dist, holds, union, Page, Point, Rect, Segment, Text};
use crate::symbols::{Drawing, Group};
use crate::tags::{between, is_strip, level, middle, tags_at_right, told_devices, Block};
use crate::wires::Dir;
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
    let texts: Vec<&Text> = page.texts.iter().filter(|t| level(t)).collect();
    let told: Vec<(&str, Rect)> = told_devices(&texts).into_iter().map(|t| (t.1, t.2)).collect();
    let all = || blocks.iter().map(|b| (b.text.trim_start_matches('-'), b.frame)).chain(told.iter().copied());
    let groups: Vec<usize> = groups.iter().copied().filter(|g| all().filter(|b| holds(frame(*g), middle(b.1), 0.0)).map(|b| b.0).collect::<BTreeSet<_>>().len() < 2).collect();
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
    let mut parts: BTreeMap<usize, Vec<Rect>> = BTreeMap::new();
    for (g, device) in groups.iter().zip(&of) {
        parts.entry(*device).or_default().push(frame(*g));
    }
    let far = |k: usize, device: usize| parts[&device].iter().map(|r| cost(blocks[k].frame, *r)).fold(f64::INFINITY, f64::min);
    let devices: Vec<usize> = parts.keys().copied().collect();
    let whole: BTreeMap<usize, Rect> = parts.iter().filter_map(|(v, r)| Some((*v, r.iter().copied().reduce(union)?))).collect();
    let mut pairs: Vec<(f64, usize, usize)> = Vec::new();
    for k in (0..blocks.len()).filter(|k| names.binary_search(k).is_err()) {
        pairs.extend(devices.iter().map(|v| (far(k, *v), k, *v)).filter(|p| p.0 <= REACH));
    }
    // Where a terminal is drawn right at a device, a tag right at both is that of the terminal if it names a strip, any other
    // that of the device.
    let terminals: BTreeSet<usize> = (0..groups.len()).filter(|i| crate::terminals::is_circle(page, &d.groups[groups[*i]])).map(|i| of[i]).collect();
    let meet = |a: usize, b: usize| parts[&a].iter().any(|r| parts[&b].iter().any(|s| between(*r, *s) <= MEET));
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
    while let Some(&(c, k, v)) = pairs.first() {
        let rival = |p: &&(f64, usize, usize)| p.0 - c < UNCLEAR && (p.2 == v && blocks[p.1].text != blocks[k].text || p.1 == k && p.2 != v && apart(whole[&p.2], whole[&v]).is_none());
        if let Some(&(_, other, device)) = pairs.iter().find(rival) {
            // Neither is clear, nor what either could be of.
            pairs.retain(|p| p.1 != k && p.1 != other && p.2 != v && p.2 != device);
            continue;
        }
        found.insert(v, k);
        pairs.retain(|p| p.1 != k && p.2 != v);
    }
    // The other poles of a device stand beside it in a row; the closest first.
    let poles: Vec<(usize, Vec<(f64, usize)>)> = devices.iter().filter(|v| !found.contains_key(v)).map(|v| (*v, devices.iter().filter(|o| *o != v).filter_map(|o| Some((apart(whole[o], whole[v])?, *o))).collect())).collect();
    loop {
        let near: Vec<(f64, usize, usize)> = poles.iter().filter(|(v, _)| !found.contains_key(v)).flat_map(|(v, others)| others.iter().filter_map(|(far, o)| Some((*far, *v, *found.get(o)?)))).collect();
        let Some(&(far, v, k)) = near.iter().min_by(|a, b| a.0.total_cmp(&b.0)) else { break };
        if near.iter().any(|n| n.1 == v && n.0 - far <= EQUAL && blocks[n.2].text != blocks[k].text) {
            break;
        }
        found.insert(v, k);
    }
    // Where the conductors run level, the three poles of a device stand one below the other.
    let alone: Vec<(usize, usize)> = found.iter().map(|(v, k)| (*v, *k)).collect();
    for (v, k) in alone {
        let Some(stack) = stack(d, groups, &of, &devices, v).filter(|s| s.iter().filter(|o| found.contains_key(*o)).count() == 1) else { continue };
        let poles = stack.map(|o| pole(d, groups, &of, o));
        if is_one(page, &poles) && !has_own_tag(page, &poles, stack.iter().position(|o| *o == v).unwrap_or(0), &blocks[k]) {
            found.extend(stack.map(|o| (o, k)));
        }
    }
    (0..groups.len()).filter_map(|i| Some((groups[i], *found.get(&of[i])?))).collect()
}

/// The frame of a device and where the conductors at its left and its right end, in the order of these.
type Pole = (Rect, [Point; 2]);

fn pole(d: &Drawing, groups: &[usize], of: &[usize], v: usize) -> Option<Pole> {
    let parts: Vec<&Group> = (0..groups.len()).filter(|i| of[*i] == v).map(|i| &d.groups[groups[i]]).collect();
    let pins: Vec<&crate::symbols::Pin> = parts.iter().flat_map(|g| &g.pins).collect();
    let [_, _] = pins[..] else { return None };
    let to = |dir: Dir| pins.iter().find(|p| p.dir == Some(dir)).map(|p| p.at);
    Some((parts.iter().map(|g| g.frame).reduce(union)?, [to(Dir::Left)?, to(Dir::Right)?]))
}

/// The three devices of the same shape in level conductors that stand below each other in equal steps, `v` among them. With
/// more or fewer they are contacts of different devices, as in the rungs of a ladder.
fn stack(d: &Drawing, groups: &[usize], of: &[usize], devices: &[usize], v: usize) -> Option<[usize; 3]> {
    let r = pole(d, groups, of, v)?.0;
    if r[2] - r[0] <= SMALL && r[3] - r[1] <= SMALL {
        return None;
    }
    let like = |s: &Rect| [0, 2].iter().all(|k| (r[*k] - s[*k]).abs() <= EQUAL) && (r[3] - r[1] - s[3] + s[1]).abs() <= EQUAL && (s[1] - r[1]).abs() <= 2.0 * POLES + EQUAL;
    let mut all: Vec<(f64, usize)> = devices.iter().filter_map(|o| Some((pole(d, groups, of, *o)?.0, *o))).filter(|o| like(&o.0)).map(|o| (o.0[1], o.1)).collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let [a, b, c] = all[..] else { return None };
    let (up, down) = (b.0 - a.0, c.0 - b.0);
    (up <= POLES && (up - down).abs() <= EQUAL).then_some([a.1, b.1, c.1])
}

/// The names of the connections of a main circuit, those of the supply and those of the load.
const MAIN: [[&str; 3]; 8] = [["1", "3", "5"], ["L1", "L2", "L3"], ["1/L1", "3/L2", "5/L3"], ["1L1", "3L2", "5L3"], ["2", "4", "6"], ["T1", "T2", "T3"], ["2/T1", "4/T2", "6/T3"], ["2T1", "4T2", "6T3"]];

/// The drawing shows that the three are one device: a dashed line goes through them, or the names of their connections run
/// on over all of them on both sides.
fn is_one(page: &Page, poles: &[Option<Pole>; 3]) -> bool {
    let [Some(a), Some(b), Some(c)] = poles else { return false };
    let lines = page.paths.iter().filter(|p| p.stroke.as_ref().is_some_and(|s| !s.dash.is_empty())).flat_map(|p| &p.segments);
    let through = |s: &Segment| {
        let Segment::Line(p, q) = s else { return false };
        let (top, bottom) = (p[1].min(q[1]), p[1].max(q[1]));
        (p[0] - q[0]).abs() <= MEET && a.0[0] < p[0] && p[0] < a.0[2] && top <= middle(a.0)[1] && bottom >= middle(c.0)[1]
    };
    let side = |k: usize| {
        let row = |names: &[&str; 3]| [a, b, c].iter().zip(names).all(|(pole, name)| page.texts.iter().any(|t| t.text.trim() == *name && crate::tags::from_frame(pole.1[k], t.bounds()) <= AT_PIN));
        MAIN.iter().position(row).map(|n| n < MAIN.len() / 2)
    };
    lines.into_iter().any(through) || matches!((side(0), side(1)), (Some(x), Some(y)) if x != y)
}

/// A text in the form of another tag stands nearer to one of the other two than to the one with the tag.
fn has_own_tag(page: &Page, poles: &[Option<Pole>; 3], tagged: usize, tag: &Block) -> bool {
    let form = |s: &str| {
        let s = s.trim_start_matches('-');
        let class = letters(s);
        (1..=4).contains(&class.len()) && s.len() > class.len() && s[class.len()..].starts_with(|c: char| c.is_ascii_digit()) && !MAIN.iter().flatten().any(|n| *n == s)
    };
    let frames: Vec<Rect> = poles.iter().flatten().map(|p| p.0).collect();
    page.texts.iter().filter(|t| form(t.text.trim()) && t.text.trim().trim_start_matches('-') != tag.text.trim_start_matches('-')).map(|t| t.bounds()).any(|r| {
        let far = |k: usize| between(r, frames[k]);
        (0..frames.len()).any(|k| k != tagged && far(k) <= REACH && far(k) < far(tagged))
    })
}

/// How far two devices of the same shape stand side by side, as poles are drawn.
fn apart(r: Rect, s: Rect) -> Option<f64> {
    let equal = [1, 3].iter().all(|k| (r[*k] - s[*k]).abs() <= EQUAL) && (r[2] - r[0] - s[2] + s[0]).abs() <= EQUAL;
    // Terminals have a tag each.
    let terminal = r[2] - r[0] <= SMALL && r[3] - r[1] <= SMALL;
    let far = (r[0] - s[0]).abs();
    (equal && !terminal && far <= POLES).then_some(far)
}

#[cfg(test)]
mod tests;
