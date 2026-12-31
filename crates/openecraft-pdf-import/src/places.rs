//! Where a plan writes the tags of one kind of symbol. A row of coils has each tag at the same place, at the right of
//! its own coil, and there it may be as near to the next one: the distance does not tell whose it is, the place does.

use crate::bare::name_connections;
use crate::page::Rect;
use crate::symbols::{Drawing, Group};
use crate::tags::{between, middle, Block};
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
/// A text this close beside a conductor may be its number.
const BESIDE: f64 = 2.0;

/// The same size.
pub fn alike(a: Rect, b: Rect) -> bool {
    (0..2).all(|k| (a[k + 2] - a[k] - b[k + 2] + b[k]).abs() <= EVEN)
}

/// The text stands where a conductor goes on from the symbol: beside it, or anywhere there when it is the only one.
fn beyond(t: Rect, g: &Group) -> bool {
    g.pins.iter().filter_map(|p| Some((p.at, p.dir?.vector()))).any(|(p, v)| {
        let k = usize::from(v[0] == 0.0);
        (middle(t)[k] - p[k]) * v[k] > 0.0 && (g.pins.len() == 1 || t[1 - k] - BESIDE <= p[1 - k] && p[1 - k] <= t[3 - k] + BESIDE)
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
        let mut near: Vec<(usize, usize, [f64; 3], f64)> = Vec::new();
        for &k in &tags {
            let t = blocks[k].frame;
            let other = groups.iter().filter(|g| !kind.contains(g)).map(|g| between(t, frame(*g))).fold(f64::INFINITY, f64::min);
            for &g in kind {
                let far = between(t, frame(g));
                if far <= REACH && other >= far - NEARER && !beyond(t, &d.groups[g]) {
                    let (x, y) = place(t, frame(g));
                    near.push((g, k, x, y));
                }
            }
        }
        // What each place gives: the symbols with one tag there, each tag once.
        let mut found: Vec<BTreeMap<usize, usize>> = Vec::new();
        for (_, _, x, y) in &near {
            for (m, x) in x.iter().enumerate() {
                let mut here: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
                for n in near.iter().filter(|n| (n.2[m] - x).abs() <= EVEN && (n.3 - y).abs() <= EVEN) {
                    here.entry(n.0).or_default().push(n.1);
                }
                let one: BTreeMap<usize, usize> = here.into_iter().filter(|h| h.1.len() == 1).map(|(g, k)| (g, k[0])).collect();
                if one.values().collect::<BTreeSet<_>>().len() == one.len() {
                    found.push(one);
                }
            }
        }
        let Some(most) = found.iter().map(BTreeMap::len).max() else { continue };
        let Some(best) = found.iter().find(|f| f.len() == most) else { continue };
        let texts: BTreeSet<&str> = best.values().map(|k| blocks[*k].text.as_str()).collect();
        let shown = most >= SHOWN && most * 10 >= kind.len() * SHARE || most == 2 && kind.len() == 2 && best.values().all(|k| *k < sure);
        let differs = |f: &BTreeMap<usize, usize>| best.iter().any(|(g, k)| f.get(g).is_some_and(|o| o != k));
        if shown && texts.len() == most && !found.iter().any(|f| f.len() == most && differs(f)) {
            out.extend(best);
        }
    }
    out
}
