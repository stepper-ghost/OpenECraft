//! Where a plan writes the tags of one kind of symbol. A row of coils has each tag at the same place, at the right of
//! its own coil, and there it may be as near to the next one: the distance does not tell whose it is, the place does.

use crate::bare::name_connections;
use crate::page::Rect;
use crate::symbols::{Drawing, Group};
use crate::tags::{between, middle, Block};
use crate::wires::Wiring;
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// Farthest a tag stands from its symbol.
const REACH: f64 = 12.0;
/// How exactly symbols are alike, and the places of their tags.
const EVEN: f64 = 0.3;
/// A symbol of another kind is nearer to the tag.
const NEARER: f64 = 0.5;
/// How many show a place, and how many of ten symbols of the kind; of two both.
const SHOWN: usize = 3;
const SHARE: usize = 6;
/// A text this close beside a conductor may be its number, and this far from the end of it at most.
const BESIDE: f64 = 2.0;
const PAST: f64 = 1.0;

/// The same size.
pub fn alike(a: Rect, b: Rect) -> bool {
    (0..2).all(|k| (a[k + 2] - a[k] - b[k + 2] + b[k]).abs() <= EVEN)
}

/// The conductor of the wire `of`, or one it is joined with, runs beside the text along the axis `k`.
fn runs_beside(w: &Wiring, of: usize, t: Rect, k: usize) -> bool {
    w.wires.iter().zip(&w.net_of).filter(|(_, net)| **net == w.net_of[of]).any(|(o, _)| {
        let level = (o.a[1 - k] - o.b[1 - k]).abs() < 0.1 && t[1 - k] - BESIDE <= o.a[1 - k] && o.a[1 - k] <= t[3 - k] + BESIDE;
        level && o.a[k].min(o.b[k]) - PAST <= t[k + 2] && t[k] <= o.a[k].max(o.b[k]) + PAST
    })
}

/// The text stands where a conductor goes on from the symbol: beside it, or anywhere there when it is the only one. The
/// short line to the drive of a contact ends before the tag of the device.
fn beyond(t: Rect, g: &Group, w: &Wiring) -> bool {
    g.pins.iter().filter_map(|p| Some((p, p.dir?.vector()))).any(|(pin, v)| {
        let (p, k) = (pin.at, usize::from(v[0] == 0.0));
        let beside = || t[1 - k] - BESIDE <= p[1 - k] && p[1 - k] <= t[3 - k] + BESIDE && pin.wire.is_none_or(|o| runs_beside(w, o, t, k));
        (middle(t)[k] - p[k]) * v[k] > 0.0 && (g.pins.len() == 1 || beside())
    })
}

/// The tag of a cable or the name of a protective conductor.
fn of_conductor(tag: &str) -> bool {
    let s = tag.rsplit_once('-').map_or(tag, |t| t.1);
    s.trim_start_matches(|c: char| c.is_ascii_digit()).starts_with('W') || s.strip_prefix("PE").is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()))
}

/// The left end, the middle and the right end of a text and its height, from the upper left corner of the symbol.
fn place(t: Rect, g: Rect) -> ([f64; 3], f64) {
    ([t[0], middle(t)[0], t[2]].map(|x| x - g[0]), middle(t)[1] - g[1])
}

/// A symbol, a block near it and the place of the block.
type Near = (usize, usize, [f64; 3], f64);

/// What each place gives: the symbols with one tag there, each tag once.
fn given(near: &[Near]) -> Vec<BTreeMap<usize, usize>> {
    let mut found = Vec::new();
    // Most texts of a place find the same ones there.
    let mut known: HashSet<Vec<usize>> = HashSet::new();
    for (_, _, x, y) in near {
        for (m, x) in x.iter().enumerate() {
            let at: Vec<usize> = (0..near.len()).filter(|i| (near[*i].2[m] - x).abs() <= EVEN && (near[*i].3 - y).abs() <= EVEN).collect();
            if known.contains(&at) {
                continue;
            }
            let mut here: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
            for i in &at {
                here.entry(near[*i].0).or_default().push(near[*i].1);
            }
            known.insert(at);
            let one: BTreeMap<usize, usize> = here.into_iter().filter(|h| h.1.len() == 1).map(|(g, k)| (g, k[0])).collect();
            if one.values().collect::<BTreeSet<_>>().len() == one.len() {
                found.push(one);
            }
        }
    }
    found
}

/// The texts of a row of symbols, by their index, where one place gives each symbol a text of its own, leaves none of the
/// texts near them over, and is the only one to do so. It may be beside the conductors.
pub fn one_each(d: &Drawing, row: &[usize], texts: &[Rect]) -> BTreeMap<usize, usize> {
    let mut near: Vec<Near> = Vec::new();
    for &g in row {
        let frame = d.groups[g].frame;
        near.extend(texts.iter().enumerate().filter(|t| between(*t.1, frame) <= REACH).map(|(k, t)| {
            let (x, y) = place(*t, frame);
            (g, k, x, y)
        }));
    }
    let used: BTreeSet<usize> = near.iter().map(|n| n.1).collect();
    let mut found: Vec<BTreeMap<usize, usize>> = given(&near).into_iter().filter(|f| f.len() == row.len()).collect();
    found.pop().filter(|one| used.len() == row.len() && found.iter().all(|f| f == one)).unwrap_or_default()
}

/// The blocks of the symbols, by their index, where symbols of one size have different tags at one place and no other
/// place would give as many of them a tag. From `sure` on the blocks may be no tags: two do not show a place.
pub fn assign(d: &Drawing, groups: &[usize], blocks: &[Block], sure: usize) -> BTreeMap<usize, usize> {
    let frame = |g: usize| d.groups[g].frame;
    let names: HashSet<usize> = groups.iter().flat_map(|g| name_connections(blocks, &d.groups[*g])).collect();
    let tags: Vec<usize> = (0..blocks.len()).filter(|k| !names.contains(k) && !blocks[*k].text.is_empty() && !of_conductor(&blocks[*k].text)).collect();
    let mut kinds: Vec<Vec<usize>> = Vec::new();
    for &g in groups {
        match kinds.iter_mut().find(|k| alike(frame(k[0]), frame(g)) && d.groups[k[0]].pins.len() == d.groups[g].pins.len()) {
            Some(k) => k.push(g),
            None => kinds.push(vec![g]),
        }
    }
    let mut out = BTreeMap::new();
    for kind in kinds.iter().filter(|k| k.len() > 1) {
        let (mut near, mut numbers): (Vec<Near>, Vec<Near>) = Default::default();
        for &k in &tags {
            let t = blocks[k].frame;
            let here: Vec<(usize, f64)> = kind.iter().map(|g| (*g, between(t, frame(*g)))).filter(|g| g.1 <= REACH).collect();
            let Some(most) = here.iter().map(|g| g.1).reduce(f64::max) else { continue };
            let other = groups.iter().map(|g| (between(t, frame(*g)), g)).filter(|(far, g)| *far < most - NEARER && !kind.contains(g)).map(|g| g.0).fold(f64::INFINITY, f64::min);
            for (g, far) in here {
                if other >= far - NEARER {
                    let (x, y) = place(t, frame(g));
                    let list = if beyond(t, &d.groups[g], &d.wiring) { &mut numbers } else { &mut near };
                    list.push((g, k, x, y));
                }
            }
        }
        let found = given(&near);
        let Some(most) = found.iter().map(BTreeMap::len).max() else { continue };
        let Some(best) = found.iter().find(|f| f.len() == most) else { continue };
        let texts: BTreeSet<&str> = best.values().map(|k| blocks[*k].text.as_str()).collect();
        let shown = most >= SHOWN && most * 10 >= kind.len() * SHARE || most == 2 && kind.len() == 2 && best.values().all(|k| *k < sure);
        let differs = |f: &BTreeMap<usize, usize>| best.iter().any(|(g, k)| f.get(g).is_some_and(|o| o != k));
        // What may be the numbers of conductors, nearer to as many symbols: it may as well be their tags, and these those of
        // the next symbols.
        let far = |f: &BTreeMap<usize, usize>| f.iter().map(|(g, k)| between(blocks[*k].frame, frame(*g))).sum::<f64>() / f.len() as f64;
        let nearer = || given(&numbers).iter().any(|f| f.len() >= most && differs(f) && far(f) < far(best));
        if shown && texts.len() == most && !found.iter().any(|f| f.len() == most && differs(f)) && !nearer() {
            out.extend(best);
        }
    }
    out
}

#[cfg(test)]
mod tests;
