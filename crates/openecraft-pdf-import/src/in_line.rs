//! Tags between symbols in one line. Each is as near to the symbol before it as to the one after it, and the nearest may be
//! the wrong one for the whole row. The ends of the row tell it: where the last symbol has a tag behind it and the first
//! one none before it, each tag is that of the symbol before it.

use crate::page::{dist, holds, Page, Point, Rect, Segment};
use crate::symbols::Drawing;
use crate::tags::{between, from_frame, is_strip, middle, squarely, Block, TITLE_BLOCK};
use std::collections::{BTreeMap, BTreeSet};

/// Farthest a tag stands from its symbol, and how far beside the row.
const REACH: f64 = 15.0;
const ASIDE: f64 = 12.0;
/// Symbols of a row: how much they differ along it and across it, and how far they are beside the line.
const WIDER: f64 = 1.0;
const HIGHER: f64 = 2.0;
const SHIFT: f64 = 1.5;
/// Texts in one line, and texts of one size.
const EVEN: f64 = 0.3;
const SIZE: f64 = 0.1;
/// How much the distances to the tags of a row differ, snapped to a grid or not.
const SPREAD: f64 = 6.0;
/// A symbol that is not of the row is nearer to the tag.
const NEARER: f64 = 0.5;
/// A tag at the end of the row may stand a little higher or lower than the others.
const END: f64 = 2.0;
/// Names of connections stand this close to theirs, those of conductors this close beside them.
const AT_PIN: f64 = 3.5;
const BESIDE: f64 = 2.0;
/// Terminals are read elsewhere; an arrow is no device, and a contact of a plug as thin as this is only a part of one.
const SMALL: f64 = 6.0;
const THIN: f64 = 2.0;
const PLUG: f64 = 4.0;
/// How far the places of tags differ that are at one, and how many show it.
const PLACE: f64 = 1.0;
const SHOWN: usize = 3;
const CORNER: f64 = 0.1;
/// A text above or below the row by more than this stands over its symbol in part, or the symbol is only a part of what the
/// text is beside.
const LEVEL: f64 = 1.0;

/// A text that may be a tag; without a block where it was read as none.
struct Label {
    frame: Rect,
    block: Option<usize>,
    text: String,
}

impl Label {
    fn high(&self) -> f64 {
        self.frame[3] - self.frame[1]
    }

    /// Of one size, and both tags or both none.
    fn like(&self, o: &Label) -> bool {
        self.block.is_some() == o.block.is_some() && (self.high() - o.high()).abs() <= SIZE
    }
}

/// Letters and a number, as in tags.
fn looks(s: &str) -> bool {
    let s = s.strip_prefix('-').unwrap_or(s);
    let rest = s.trim_start_matches(|c: char| c.is_ascii_uppercase());
    (1..=4).contains(&(s.len() - rest.len())) && rest.starts_with(|c: char| c.is_ascii_digit()) && rest.bytes().all(|b| b.is_ascii_alphanumeric())
}

fn local(tag: &str) -> &str {
    tag.rsplit_once('-').map_or(tag, |t| t.1)
}

/// A triangle at the end of a conductor, or the contact of a plug at the edge of its device.
fn is_end(page: &Page, d: &Drawing, g: usize) -> bool {
    let r = d.groups[g].frame;
    if d.groups[g].pins.len() == 1 && (r[2] - r[0]).min(r[3] - r[1]) <= THIN && (r[2] - r[0]).max(r[3] - r[1]) <= PLUG {
        return true;
    }
    let mut corners: Vec<Point> = Vec::new();
    for s in d.groups[g].paths.iter().flat_map(|i| &page.paths[*i].segments) {
        let Segment::Line(a, b) = s else { return false };
        for p in [*a, *b] {
            if corners.iter().all(|c| dist(*c, p) > CORNER) {
                corners.push(p);
            }
        }
    }
    d.groups[g].pins.len() == 1 && corners.len() == 3
}

/// A motor has no tag of a switch, and a coil with `A1` and `A2` none of a motor, a fuse or a button.
fn fits(page: &Page, d: &Drawing, g: usize, l: &Label) -> bool {
    let (r, pins) = (d.groups[g].frame, &d.groups[g].pins);
    let class = local(&l.text).trim_start_matches(|c: char| c.is_ascii_digit());
    let class = &class[..class.len() - class.trim_start_matches(|c: char| c.is_ascii_uppercase()).len()];
    let has = |s: &str, at: &dyn Fn(Rect) -> bool| page.texts.iter().any(|t| t.text.trim() == s && at(t.bounds()));
    let motor = || has("M", &|t| holds(r, middle(t), 0.0));
    let named = |s: &str| has(s, &|t| pins.iter().any(|p| from_frame(p.at, t) <= AT_PIN));
    match class {
        "K" | "KM" | "Q" | "F" | "S" | "H" => !(motor() || class.starts_with(['F', 'S', 'H']) && named("A1") && named("A2")),
        "M" => !(named("A1") && named("A2")),
        _ => true,
    }
}

/// Each end of the symbol has a name as `L1` and `T1`.
fn names_connection(page: &Page, d: &Drawing, groups: &[usize], l: &Label) -> bool {
    let short = |s: &str| matches!(s.as_bytes(), [a, b] if a.is_ascii_uppercase() && b.is_ascii_digit());
    let own = local(&l.text);
    short(own)
        && groups.iter().map(|g| &d.groups[*g].pins).any(|pins| {
            let other = |p: Point| page.texts.iter().any(|t| short(t.text.trim()) && t.text.trim() != own && from_frame(p, t.bounds()) <= AT_PIN);
            pins.iter().enumerate().any(|(i, p)| from_frame(p.at, l.frame) <= AT_PIN && pins.iter().enumerate().any(|(j, q)| i != j && other(q.at)))
        })
}

/// A conductor runs along the text.
fn of_conductor(d: &Drawing, l: &Label) -> bool {
    let r = l.frame;
    let cable = local(&l.text).trim_start_matches(|c: char| c.is_ascii_digit()).starts_with('W');
    cable || d.wiring.wires.iter().any(|w| (w.a[1] - w.b[1]).abs() < 0.1 && w.a[1] >= r[1] - BESIDE && w.a[1] <= r[3] + BESIDE && r[2].min(w.a[0].max(w.b[0])) - r[0].max(w.a[0].min(w.b[0])) >= 0.5 * (r[2] - r[0]))
}

fn labels(page: &Page, d: &Drawing, groups: &[usize], blocks: &[Block]) -> Vec<Label> {
    let all = blocks.iter().enumerate().map(|(k, b)| Label { frame: b.frame, block: (!b.text.is_empty()).then_some(k), text: b.text.clone() });
    let none = page.texts.iter().filter(|t| squarely(t) && t.at[1] < page.height - TITLE_BLOCK && looks(t.text.trim()) && !blocks.iter().any(|b| between(b.frame, t.bounds()) <= 0.0));
    let none = none.map(|t| Label { frame: t.bounds(), block: None, text: t.text.trim().to_string() });
    all.chain(none).filter(|l| !is_strip(&l.text) && !is_strip(&format!("-{}", l.text)) && !of_conductor(d, l) && !names_connection(page, d, groups, l)).collect()
}

/// The symbols alike in a line along the axis `k`, in their order. Contacts at rest and others are not quite of one size, nor
/// those drawn with and without the terminals at their ends: one left out would break the row.
fn rows(d: &Drawing, groups: &[usize], k: usize) -> Vec<Vec<usize>> {
    let (frame, o) = (|g: usize| d.groups[g].frame, 1 - k);
    let differ = |a: Rect, b: Rect, k: usize| (a[k + 2] - a[k] - b[k + 2] + b[k]).abs();
    let alike = |a: Rect, b: Rect| differ(a, b, k) <= WIDER && differ(a, b, o) <= HIGHER && (middle(a)[o] - middle(b)[o]).abs() <= SHIFT;
    let mut out: Vec<Vec<usize>> = Vec::new();
    for &g in groups {
        let (with, others): (Vec<_>, Vec<_>) = out.into_iter().partition(|r| r.iter().any(|m| alike(frame(*m), frame(g))));
        out = others;
        out.push(with.into_iter().flatten().chain([g]).collect());
    }
    out.retain_mut(|r| {
        r.sort_by(|a, b| frame(*a)[k].total_cmp(&frame(*b)[k]));
        r.len() > 1 && r.windows(2).all(|w| frame(w[1])[k] >= frame(w[0])[k + 2] - 0.1)
    });
    out
}

/// A row of symbols along the axis `k`.
struct Row<'a> {
    page: &'a Page,
    d: &'a Drawing,
    groups: &'a [usize],
    row: &'a [usize],
    k: usize,
}

/// A tag for a symbol, and the symbol at the other side of the tag, which it is not of.
pub struct Given {
    pub group: usize,
    pub block: usize,
    pub not: Option<usize>,
}

impl Row<'_> {
    fn frame(&self, i: usize) -> Rect {
        self.d.groups[self.row[i]].frame
    }

    /// How far the text is above or below the row, or at the sides of a column.
    fn aside(&self, r: Rect) -> f64 {
        let (f, o) = (self.frame(0), 1 - self.k);
        (r[o] - f[o + 2]).max(f[o] - r[o + 2]).max(0.0)
    }

    /// Another symbol is nearer to the text than those of the row.
    fn of_others(&self, r: Rect) -> bool {
        let near = (0..self.row.len()).map(|i| between(r, self.frame(i))).fold(f64::INFINITY, f64::min);
        near > REACH || self.groups.iter().filter(|g| !self.row.contains(g)).any(|g| between(r, self.d.groups[*g].frame) < near - NEARER)
    }

    /// How many symbols are before the text.
    fn gap(&self, r: Rect) -> usize {
        (0..self.row.len()).filter(|i| middle(self.frame(*i))[self.k] < middle(r)[self.k]).count()
    }

    /// The line of texts closest to the row, by the gaps they stand in.
    fn line<'b>(&self, all: &'b [Label]) -> Option<BTreeMap<usize, &'b Label>> {
        let o = 1 - self.k;
        let near: Vec<&Label> = all.iter().filter(|l| self.aside(l.frame) <= ASIDE && !self.of_others(l.frame)).collect();
        let first = near.iter().min_by(|a, b| self.aside(a.frame).total_cmp(&self.aside(b.frame)))?;
        let closest = self.aside(first.frame);
        let mut lines: Vec<Vec<&Label>> = Vec::new();
        for l in near.into_iter().filter(|l| self.aside(l.frame) <= closest + EVEN) {
            match lines.iter_mut().find(|n| n[0].like(l) && (middle(n[0].frame)[o] - middle(l.frame)[o]).abs() <= EVEN) {
                Some(n) => n.push(l),
                None => lines.push(vec![l]),
            }
        }
        // Two lines as close to the row: which are the tags is not known.
        lines.retain(|n| n.len() > 1);
        let [line] = &lines[..] else { return None };
        let at: BTreeMap<usize, &Label> = line.iter().map(|l| (self.gap(l.frame), *l)).collect();
        let different = line.iter().map(|l| &l.text).collect::<BTreeSet<_>>().len() == line.len();
        (at.len() == line.len() && different).then_some(at)
    }

    /// The text beyond the first or the last symbol that is no other's, not quite in line with those of the row.
    fn end<'b>(&self, all: &'b [Label], like: &Label, last: bool) -> Option<&'b Label> {
        let i = if last { self.row.len() - 1 } else { 0 };
        let beyond = |r: Rect| self.gap(r) == if last { self.row.len() } else { 0 };
        all.iter().filter(|l| l.like(like) && self.aside(l.frame) <= END && beyond(l.frame) && !self.of_others(l.frame)).min_by(|a, b| between(a.frame, self.frame(i)).total_cmp(&between(b.frame, self.frame(i))))
    }

    /// A text beyond the end of the row in line with its tags, also one that is no tag as it is written.
    fn more(&self, like: &Label, last: bool) -> bool {
        let (o, n) = (1 - self.k, if last { self.row.len() } else { 0 });
        let name = |s: &str| s.len() > 1 && !s.starts_with('(') && s.contains(|c: char| c.is_ascii_alphabetic());
        let in_line = |r: Rect| (r[3] - r[1] - like.high()).abs() <= SIZE && (middle(r)[o] - middle(like.frame)[o]).abs() <= EVEN;
        self.page.texts.iter().filter(|t| name(t.text.trim())).map(|t| t.bounds()).any(|r| in_line(r) && self.gap(r) == n && !self.of_others(r))
    }

    /// The texts stand at the height of the symbols, or each partly over its own; no other symbol is between them, and in a
    /// column none is at the height of the next one alone.
    fn beside(&self, at: &BTreeMap<usize, &Label>, after: bool) -> bool {
        let (k, o) = (self.k, 1 - self.k);
        let over = |a: Rect, b: Rect, k: usize| a[k + 2].min(b[k + 2]) - a[k].max(b[k]);
        at.iter().all(|(i, l)| {
            let (own, other) = if after { (i - 1, *i) } else { (*i, i.wrapping_sub(1)) };
            let (r, t) = (self.frame(own), l.frame);
            let between = if after { [r[k + 2], t[k]] } else { [t[k + 2], r[k]] };
            let parted = |g: &&usize| {
                let f = self.d.groups[**g].frame;
                let c = middle(f)[k];
                !self.row.contains(g) && between[0] <= c && c <= between[1] && over(f, r, o) >= 0.5 * (f[o + 2] - f[o]).min(r[o + 2] - r[o])
            };
            let next = || k == 1 && other < self.row.len() && over(self.frame(other), t, k) > 0.0 && over(r, t, k) <= 0.0;
            (self.aside(t) <= LEVEL || over(t, r, k) >= LEVEL) && !self.groups.iter().any(|g| parted(&g)) && !next()
        })
    }

    /// Where each text is above, below or in a symbol, or at the height of one of a column: the tags of these, if they are
    /// several and all at one place.
    fn over(&self, at: &BTreeMap<usize, &Label>) -> Option<Vec<Given>> {
        let (k, n) = (self.k, self.row.len());
        let off = |i: usize, l: &Label| middle(l.frame)[k] - middle(self.frame(i))[k];
        let nearest = |l: &Label| (0..n).min_by(|a, b| off(*a, l).abs().total_cmp(&off(*b, l).abs())).unwrap_or(0);
        let own: Vec<(usize, &Label)> = at.values().map(|l| (nearest(l), *l)).collect();
        if own.iter().any(|(i, l)| off(*i, l).abs() > ((self.frame(*i)[k + 2] - self.frame(*i)[k]) / 2.0).max(1.0)) {
            return None;
        }
        let spread = |of: &dyn Fn(usize, &Label) -> f64| {
            let (least, most) = own.iter().map(|(i, l)| of(*i, l)).fold((f64::INFINITY, f64::NEG_INFINITY), |m, v| (m.0.min(v), m.1.max(v)));
            most - least
        };
        let even = spread(&off).min(spread(&|i, l| l.frame[k] - self.frame(i)[k])) <= PLACE;
        let once = own.iter().map(|o| o.0).collect::<BTreeSet<_>>().len() == own.len();
        // A box with the name of the device a conductor leads to, and the contacts in a device.
        let named = own.iter().any(|(i, l)| {
            let (r, t) = (self.frame(*i), l.frame);
            self.d.groups[self.row[*i]].pins.len() == 1 && (size(r) <= SMALL || (0..2).all(|k| (r[k]..=r[k + 2]).contains(&middle(t)[k])))
        });
        let clear = own.len() >= SHOWN && even && once && !named;
        Some(if clear { own.iter().filter_map(|(i, l)| Some(Given { group: self.row[*i], block: l.block?, not: None })).collect() } else { Vec::new() })
    }

    fn read(&self, all: &[Label]) -> Vec<Given> {
        let given = self.sided(all);
        let fit = |g: &Given| all.iter().filter(|l| l.block == Some(g.block)).all(|l| fits(self.page, self.d, g.group, l));
        if given.iter().all(fit) { given } else { Vec::new() }
    }

    /// The tags at one side of the symbols.
    fn sided(&self, all: &[Label]) -> Vec<Given> {
        let (n, k) = (self.row.len(), self.k);
        let Some(mut at) = self.line(all) else { return Vec::new() };
        let inner: Vec<&Label> = at.iter().filter(|a| (1..n).contains(a.0)).map(|a| *a.1).collect();
        let Some(&like) = inner.first().filter(|l| l.block.is_some()) else { return Vec::new() };
        if let Some(own) = self.over(&at) {
            return own;
        }
        if !at.contains_key(&0) && !at.contains_key(&n) && inner.len() > 1 {
            match (self.end(all, like, false), self.end(all, like, true)) {
                (Some(l), None) => at.insert(0, l),
                (None, Some(l)) => at.insert(n, l),
                _ => None,
            };
        }
        let after = match (at.contains_key(&0), at.contains_key(&n)) {
            (false, true) => true,
            (true, false) => false,
            _ => return Vec::new(),
        };
        let far = at.iter().map(|(i, l)| if after { l.frame[k] - self.frame(i - 1)[k] } else { self.frame(*i)[k] - l.frame[if k == 0 { 2 } else { 1 }] });
        let (least, most) = far.fold((f64::INFINITY, f64::NEG_INFINITY), |m, v| (m.0.min(v), m.1.max(v)));
        if most - least > SPREAD || self.more(like, !after) || !self.beside(&at, after) {
            return Vec::new();
        }
        let given = at.iter().filter_map(|(i, l)| {
            let (own, other) = if after { (i - 1, *i) } else { (*i, i.wrapping_sub(1)) };
            Some(Given { group: self.row[own], block: l.block?, not: self.row.get(other).copied() })
        });
        given.collect()
    }
}

fn size(r: Rect) -> f64 {
    (r[2] - r[0]).max(r[3] - r[1])
}

/// The symbols that may have a tag of their own, and all without the frame of a sheet.
fn devices(page: &Page, d: &Drawing, groups: &[usize]) -> (Vec<usize>, Vec<usize>) {
    let near: Vec<usize> = groups.iter().copied().filter(|g| size(d.groups[*g].frame) < 0.5 * page.width.max(page.height)).collect();
    let terminal = |g: usize| size(d.groups[g].frame) <= SMALL && crate::terminals::is_circle(page, &d.groups[g]);
    (near.iter().copied().filter(|g| !terminal(*g) && !is_end(page, d, *g)).collect(), near)
}

/// The tags of the symbols in lines where only one side explains them all.
pub fn assign(page: &Page, d: &Drawing, groups: &[usize], blocks: &[Block]) -> Vec<Given> {
    let (devices, near) = devices(page, d, groups);
    let all = labels(page, d, &devices, blocks);
    let mut out: Vec<Given> = Vec::new();
    for k in [0, 1] {
        for row in rows(d, &devices, k) {
            out.extend(Row { page, d, groups: &near, row: &row, k }.read(&all));
        }
    }
    // What two lines read differently is not clear.
    let unclear: Vec<bool> = out.iter().map(|a| out.iter().any(|b| a.group == b.group && a.block != b.block || a.block == b.block && (b.not == Some(a.group) || a.not == Some(b.group)))).collect();
    let mut unclear = unclear.into_iter();
    out.retain(|_| !unclear.next().unwrap_or(false));
    out
}

#[cfg(test)]
mod tests;
