//! Tags that no device has yet: at the right of a symbol or off its corner, farther away than where most plans write them.

use crate::page::{within, Page, Point, Rect, Segment};
use crate::symbols::{Drawing, Stretch};
use crate::tags::{bare_tag, between, is_connector, is_strip, level, long_edges, middle, Block, Tagged};
use crate::terminals;
use std::collections::{BTreeMap, BTreeSet};

/// Farthest the tag is from its symbol, and how much farther the next symbol and the next tag.
const FAR: f64 = 15.0;
const CLEAR: f64 = 2.0;
/// Farthest off the upper left corner, where the tag may as well be that of what is at its right.
const CORNER: f64 = 4.0;
/// So many more tags in a column with no symbol near are a legend.
const LEGEND: usize = 2;
/// How much nearer to its symbol a tag is than one that is farther from there than from the symbol without.
const SETTLED: f64 = 4.0;
/// Farthest a leader line ends from its text.
const LEADER: f64 = 1.5;
/// A symbol with one connection of this size at most is an earth or a mark, and a larger one where it hangs by its middle.
const EARTH: f64 = 8.0;
const LARGE_EARTH: f64 = 10.0;
/// The poles of a device: how even they stand and how far apart.
const EVEN: f64 = 0.3;
const POLES: f64 = 10.0;
/// Farthest off a corner both ways.
const SLANT: f64 = 5.0;
/// A line this close to the edge of a symbol belongs to it.
const EDGE: f64 = 0.5;

/// The tags of devices that no symbol has, by their place in the list, and the symbol without one that is clearly the
/// nearest, with the other poles of the device. Each is the nearest of the other, and no line of a box is between them.
/// A symbol whose own tag is nearer to it asks for no other one.
pub fn find(page: &Page, d: &Drawing, groups: &[usize], blocks: &[Block], tagged: &BTreeMap<usize, Tagged>) -> Vec<(usize, Vec<usize>)> {
    let frame = |g: usize| d.groups[g].frame;
    let size = |r: Rect| (r[2] - r[0]).max(r[3] - r[1]);
    let hangs = |g: usize| d.groups[g].pins.iter().any(|p| (0..2).any(|k| (p.at[k] - middle(frame(g))[k]).abs() <= EVEN));
    let device = |g: usize| (d.groups[g].pins.len() > 1 || size(frame(g)) > if hangs(g) { LARGE_EARTH } else { EARTH }) && !terminals::is_circle(page, &d.groups[g]);
    let devices: Vec<usize> = groups.iter().copied().filter(|g| device(*g)).collect();
    let free = |g: usize| tagged.get(&g).is_none_or(|t| t.tag.is_empty() && !t.plug_unclear);
    let mut lines = None;
    let mut out = Vec::new();
    for (k, b) in blocks.iter().enumerate().filter(|(_, b)| !b.text.is_empty() && !b.terminal && !is_strip(&b.text) && !is_cable(&b.text)) {
        if tagged.values().any(|t| t.block.is_some_and(|o| o.0 == b.frame)) {
            continue;
        }
        // The same text once more is another part of the device; more often it names terminals.
        let again = tagged.values().any(|t| t.tag.ends_with(&b.text));
        let height = |r: Rect| r[3] - r[1];
        let alike = blocks.iter().filter(|o| o.text == b.text && (height(o.frame) - height(b.frame)).abs() < EVEN).count();
        if alike > 1 + usize::from(again) || stacked(b, blocks) {
            continue;
        }
        let away = |g: usize| between(b.frame, frame(g));
        let first = devices.iter().filter(|g| free(**g)).map(|g| away(*g)).min_by(f64::total_cmp);
        let settled = |g: usize| {
            let own = tagged.get(&g).filter(|t| !t.tag.is_empty()).and_then(|t| t.block).map(|o| between(o.0, frame(g)));
            own.zip(first).is_some_and(|(own, first)| if first <= away(g) { own < away(g) - 0.1 } else { own + SETTLED <= away(g) })
        };
        let Some((far, g)) = devices.iter().filter(|g| !settled(**g)).map(|g| (away(*g), *g)).min_by(|a, b| a.0.total_cmp(&b.0)).filter(|n| n.0 <= FAR && free(n.1)) else { continue };
        let r = frame(g);
        let pole = |o: usize| free(o) && [1, 3].iter().all(|k| (frame(o)[*k] - r[*k]).abs() <= EVEN);
        let spent = |o: &Block| tagged.iter().any(|(k, t)| t.block.is_some_and(|p| p.0 == o.frame) && between(o.frame, frame(*k)) < between(o.frame, r) - 0.1);
        let rival = devices.iter().any(|o| away(*o) < far + CLEAR && !pole(*o) && !settled(*o)) || blocks.iter().any(|o| o.text != b.text && !is_strip(&o.text) && between(o.frame, r) < far + CLEAR && !spent(o));
        let corner = b.frame[2] < r[0] && b.frame[3] < r[1] && far > CORNER;
        // Slanting away it is as likely the tag of something that is no symbol here.
        let off = (0..2).map(|k| (b.frame[k] - r[k + 2]).max(r[k] - b.frame[k + 2])).fold(f64::INFINITY, f64::min);
        // `KA4` beside a symbol in a plan that writes `3FU2`.
        let other_style = page.texts.iter().any(|t| {
            let (s, f) = (t.text.trim(), t.bounds());
            level(t) && bare_tag(s) && !is_connector(s) && between(f, r) > 0.0 && between(f, r) < far + CLEAR && blocks.iter().all(|o| between(o.frame, f) > 0.0)
        });
        let unused = |o: &Block| tagged.values().all(|t| t.block.is_none_or(|p| p.0 != o.frame)) && devices.iter().all(|g| between(o.frame, frame(*g)) > FAR);
        let legend = || blocks.iter().filter(|o| (o.frame[0] - b.frame[0]).abs() < EVEN && o.frame != b.frame && unused(o)).count() >= LEGEND;
        if rival || corner || other_style || legend() || off > SLANT || at_an_end(d, b.frame) || at_a_leader(page, b.frame) || parted(lines.get_or_insert_with(|| box_lines(page, d)), b.frame, r) {
            continue;
        }
        let mut row: Vec<usize> = devices.iter().copied().filter(|o| pole(*o)).collect();
        row.sort_by(|a, b| frame(*a)[0].total_cmp(&frame(*b)[0]));
        let symbols = row.chunk_by(|a, b| frame(*b)[0] - frame(*a)[2] <= POLES).find(|p| p.contains(&g)).map(<[usize]>::to_vec).unwrap_or_default();
        out.push((k, symbols));
    }
    out
}

/// Another tag right above or below it in the same column: both name what is there, and nothing tells which is which.
fn stacked(b: &Block, blocks: &[Block]) -> bool {
    let (f, height) = (b.frame, b.frame[3] - b.frame[1]);
    blocks.iter().any(|o| {
        let gap = (o.frame[1] - f[3]).max(f[1] - o.frame[3]);
        !o.text.is_empty() && o.text != b.text && !is_strip(&o.text) && gap > -EVEN && gap < height / 2.0 && o.frame[0] < f[2] && o.frame[2] > f[0]
    })
}

/// A conductor ends at the text and at no symbol: the text says where it goes.
fn at_an_end(d: &Drawing, tag: Rect) -> bool {
    let same = |a: Point, b: Point| (a[0] - b[0]).abs() + (a[1] - b[1]).abs() < EVEN;
    let beside = |p: Point| (p[1] - middle(tag)[1]).abs() <= 1.0 && between([p[0], p[1], p[0], p[1]], tag) <= 3.0;
    let ends = || d.wiring.wires.iter().flat_map(|w| [w.a, w.b]);
    ends().filter(|p| beside(*p)).any(|p| ends().filter(|o| same(*o, p)).count() == 1 && !d.groups.iter().any(|g| g.pins.iter().any(|q| same(q.at, p))))
}

/// A slanting line ends at the text: it leads to what the text is of.
fn at_a_leader(page: &Page, tag: Rect) -> bool {
    let near = |p: Point| between([p[0], p[1], p[0], p[1]], tag) < LEADER;
    page.paths.iter().flat_map(|p| &p.segments).any(|s| matches!(s, Segment::Line(a, b) if (a[0] - b[0]).abs() > 3.0 && (a[1] - b[1]).abs() > 1.0 && (near(*a) || near(*b))))
}

/// `-W406`, `-AG1W21`: what the class W is in stands beside conductors, not at a symbol.
pub fn is_cable(tag: &str) -> bool {
    let own = tag.rsplit_once('-').map_or(tag, |t| t.1);
    own.starts_with('W') || own.as_bytes().windows(2).any(|w| w[0].is_ascii_digit() && w[1] == b'W')
}

/// The long lines of a page that are no conductors, whole and dashed.
fn box_lines(page: &Page, d: &Drawing) -> Vec<Stretch> {
    let w = &d.wiring;
    let conductors: BTreeSet<usize> = w.wires.iter().enumerate().filter(|(k, _)| w.nets[w.net_of[*k]].real).flat_map(|l| l.1.paths.iter().copied()).collect();
    let [level, steep] = long_edges(page.paths.iter().enumerate().filter(|(i, _)| !conductors.contains(i)).map(|p| p.1));
    level.into_iter().map(|[a, b, y]| ([a, y], [b, y])).chain(steep.into_iter().map(|[a, b, x]| ([x, a], [x, b]))).collect()
}

/// A line that is none of the symbol goes through the tag or between both.
fn parted(lines: &[Stretch], tag: Rect, r: Rect) -> bool {
    let from = middle(tag);
    let to: Point = [from[0].clamp(r[0], r[2]), from[1].clamp(r[1], r[3])];
    lines.iter().any(|(a, b)| {
        // Along the line and across it.
        let k = usize::from(a[0] == b[0]);
        let (o, at) = (1 - k, a[1 - k]);
        let through = tag[o] + EVEN < at && at < tag[o + 2] - EVEN && a[k] < tag[k + 2] && b[k] > tag[k];
        let own = within([a[0], a[1], b[0], b[1]], r, EDGE);
        let way = (at - from[o]) / (to[o] - from[o]);
        let crossed = way > 0.0 && way < 1.0 && (at - to[o]).abs() > EDGE && (a[k]..=b[k]).contains(&(from[k] + way * (to[k] - from[k])));
        !own && (through || crossed)
    })
}

#[cfg(test)]
mod tests;
