//! Lines that rule a sheet or a body: what hangs on the frame of the sheet, as its ticks, the title block and tables,
//! and what parts a box. Many programs draw them as wide as conductors. Each of them ends on another one, a conductor
//! sooner or later at something else. The outline of a device stands between the circles of its connections in pieces.

use crate::labels::from_line;
use crate::page::{bounds, dist, within, Page, Path, Point, Rect, Segment};
use crate::symbols::{terminal_circle, Cells, Stretch};
use crate::wires::TOUCH;
use std::collections::{BTreeMap, HashMap, HashSet};

/// Part of the page the frame of the sheet takes at least, both ways.
const SHARE: f64 = 0.6;
/// A smaller one, on a page with room around it, is drawn twice: its shorter side, and the way between the two.
const SHEET: f64 = 150.0;
const NESTED: std::ops::RangeInclusive<f64> = -1.0..=20.0;
/// Four lines that make a frame meet at its corners.
const MEET: f64 = 0.3;
/// Or a quarter of a circle of this radius at most joins two of them.
const ROUNDED: f64 = 15.0;
/// The sides of a frame that goes on beyond its corners: how far the upper three are from the edges of the sheet.
const RIM: f64 = 5.0;
/// A line of a table drawn by hand, a little askew: how far off its axis at most for its length. It is as long as a box
/// with partitions.
const ASKEW: f64 = 0.02;
/// More lines as long as the sheet are a hatch, more in one path a picture.
const LONG_LINES: usize = 400;
const PATH_LINES: usize = 200;
/// How far a line of a form is off its axis.
const LEVEL: f64 = 0.05;
/// The longer and the shorter side of a box with partitions.
const BOX_LONG: f64 = 40.0;
const BOX_SHORT: f64 = 5.0;
const BOX_SLACK: f64 = 0.1;
/// An end of a conductor meets another one.
const REACH: f64 = 0.35;
/// A line that goes around a device from one of its connections to the other: how many corners no conductor makes there,
/// those of a box open at the connections alone, and the widest opening, also as a part of the side it is in.
const DETOUR: usize = 6;
const BOX_CORNERS: usize = 4;
const OPENING: f64 = 8.0;
const OPENING_SHARE: f64 = 0.4;
/// The outline of a device with circles on it: how many at least, its shortest side, both for a part of it that goes
/// around corners too, how far its lines stop before a circle and before each other, and how far they are apart at its
/// corners.
const CIRCLES: usize = 3;
const OUTLINE: f64 = 10.0;
const CIRCLES_AROUND: usize = 2;
const OUTLINE_AROUND: f64 = 5.0;
const AT_CIRCLE: f64 = 0.55;
const AT_LINE: f64 = 0.2;
const AT_CORNER: f64 = 0.35;
/// How far the middle of a circle is off the line, and more pairs of long lines than any plan has.
const OFF: f64 = 0.1;
/// The open cup of a plug in the outline of a device: its radius, how far its middle is off the line, and how many radii it
/// is at least from the next one; the arcs of a winding touch each other.
const CUP: std::ops::RangeInclusive<f64> = 0.3..=1.25;
const CUP_OFF: f64 = 0.35;
const CUPS_APART: f64 = 3.0;
const PAIRS: usize = 4_000_000;
/// How many lines hang on each other at most.
const ROUNDS: usize = 40;

/// What a line belongs to: a path that is no conductor, or a net.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Of {
    Path(usize),
    Net(usize),
}

/// The lines of a net, and its ends with the lines that hold them.
#[derive(Clone, Debug, Default)]
pub struct Run {
    pub net: usize,
    pub lines: Vec<Stretch>,
    pub ends: Vec<(Point, Vec<(Of, Stretch)>)>,
}

/// A path of nothing but level and vertical lines, and its ends that lie on none of its own lines.
struct Ruled {
    path: usize,
    lines: Vec<Stretch>,
    ends: Vec<Point>,
}

/// The nets among `runs` that are lines of a form or part a box. `used`: paths of conductors. `others`: the ends of the
/// nets that are none of the runs.
pub fn lines(page: &Page, used: &HashSet<usize>, runs: &[Run], others: &[Point]) -> HashSet<usize> {
    if runs.is_empty() {
        return HashSet::new();
    }
    let drawn: Vec<(usize, Vec<Stretch>)> = page.paths.iter().enumerate().filter_map(|(i, p)| Some((i, level_lines(p)?))).collect();
    let squared = squared(page, &drawn);
    let whole = squared.as_ref().unwrap_or(&drawn);
    let frame = frames(page, whole);
    let start: Vec<Stretch> = whole.iter().filter(|(i, _)| frame.contains(i)).flat_map(|(_, l)| l.iter().copied()).collect();
    // What runs along the frame is a part of it, whatever is at its ends.
    let in_frame = |l: &Stretch| dist(l.0, l.1) > MEET && start.iter().any(|f| lies_along(l, f));
    let sheet: HashSet<usize> = runs.iter().filter(|r| r.lines.iter().any(in_frame)).map(|r| r.net).collect();
    let free: Vec<Ruled> = drawn.iter().filter(|(i, _)| !frame.contains(i) && !used.contains(i)).filter_map(|(i, l)| ruled(*i, l)).collect();
    let all: Vec<usize> = (0..runs.len()).collect();
    let (more, ends) = grow(start.clone(), &free.iter().collect::<Vec<_>>(), runs, &all);
    let form: HashSet<usize> = frame.union(&more).copied().collect();
    let mut out: HashSet<usize> = hanging(runs, &all, &ends, &form, &sheet, &in_frame, true).into_iter().map(|k| runs[k].net).collect();
    out.extend(sheet.iter().copied());
    out.extend(heads(page, used, runs));
    for (i, l) in drawn.iter().filter(|(i, _)| !form.contains(i) && !used.contains(i) && page.paths[*i].stroke.as_ref().is_some_and(|s| s.dash.is_empty())) {
        let Some(r) = closed(l).filter(|r| (r[2] - r[0]).max(r[3] - r[1]) > BOX_LONG && (r[2] - r[0]).min(r[3] - r[1]) > BOX_SHORT) else { continue };
        let inside = |lines: &[Stretch]| bounds(lines.iter().flat_map(|l| [l.0, l.1])).is_some_and(|b| within(b, r, BOX_SLACK));
        let (inner, outer): (Vec<usize>, Vec<usize>) = all.iter().partition(|k| inside(&runs[**k].lines));
        // What goes on beyond the edge is a conductor through it.
        let edge = |p: Point| l.iter().any(|(a, b)| from_line(p, *a, *b) <= TOUCH);
        let beyond: Vec<Point> = others.iter().copied().chain(outer.iter().flat_map(|k| runs[*k].ends.iter().map(|e| e.0))).filter(|p| within([p[0], p[1], p[0], p[1]], r, 1.0)).collect();
        let inner: Vec<usize> = inner.into_iter().filter(|k| !out.contains(&runs[*k].net) && !runs[*k].ends.iter().any(|e| edge(e.0) && beyond.iter().any(|p| dist(*p, e.0) <= REACH))).collect();
        if inner.is_empty() {
            continue;
        }
        let parts: Vec<&Ruled> = free.iter().filter(|f| f.path != *i && inside(&f.lines)).collect();
        let (mut ids, ends) = grow(l.clone(), &parts, runs, &inner);
        ids.insert(*i);
        out.extend(hanging(runs, &inner, &ends, &ids, &sheet, &in_frame, false).into_iter().map(|k| runs[k].net));
    }
    out
}

/// Whether the greater part of a line lies on another one and the rest goes on in the same direction.
fn lies_along(l: &Stretch, of: &Stretch) -> bool {
    let (long, whole) = (dist(l.0, l.1), dist(of.0, of.1));
    if whole <= MEET {
        return false;
    }
    let way = [(of.1[0] - of.0[0]) / whole, (of.1[1] - of.0[1]) / whole];
    let from = |p: Point| [p[0] - of.0[0], p[1] - of.0[1]];
    let beside = |p: Point| (from(p)[0] * way[1] - from(p)[1] * way[0]).abs();
    let ahead = |p: Point| from(p)[0] * way[0] + from(p)[1] * way[1];
    let (a, b) = (ahead(l.0), ahead(l.1));
    beside(l.0) <= TOUCH && beside(l.1) <= TOUCH && a.max(b).min(whole) - a.min(b).max(0.0) > long / 2.0
}

/// Takes what ends on the lines with all its ends, then what ends on that: the paths, and for each end of each of the
/// runs `of` whether it lies on such a line.
fn grow(start: Vec<Stretch>, free: &[&Ruled], runs: &[Run], of: &[usize]) -> (HashSet<usize>, Vec<Vec<bool>>) {
    let mut taken = HashSet::new();
    let mut open: Vec<(&Ruled, Vec<Point>)> = free.iter().map(|f| (*f, f.ends.clone())).collect();
    let mut on: Vec<Vec<bool>> = of.iter().map(|k| vec![false; runs[*k].ends.len()]).collect();
    let mut last = start;
    for _ in 0..ROUNDS {
        if last.is_empty() {
            break;
        }
        let cells = Cells::new(last.iter().copied());
        let holds = |p: Point| cells.at(p).any(|k| from_line(p, last[k].0, last[k].1) <= TOUCH);
        for (k, flags) in of.iter().zip(&mut on) {
            for (e, flag) in runs[*k].ends.iter().zip(flags.iter_mut()) {
                *flag = *flag || holds(e.0);
            }
        }
        open.iter_mut().for_each(|(_, ends)| ends.retain(|p| !holds(*p)));
        let (held, rest): (Vec<_>, Vec<_>) = open.into_iter().partition(|(_, ends)| ends.is_empty());
        open = rest;
        taken.extend(held.iter().map(|(f, _)| f.path));
        last = held.iter().flat_map(|(f, _)| f.lines.iter().copied()).collect();
    }
    (taken, on)
}

/// The nets that join a table with its head, a long line drawn a little askew: each a single straight way from one end of
/// it to lines of other paths. No conductor is drawn like the head, so it is no symbol between the two either.
fn heads(page: &Page, used: &HashSet<usize>, runs: &[Run]) -> Vec<usize> {
    let mut out = Vec::new();
    for (i, p) in page.paths.iter().enumerate().filter(|(i, p)| !used.contains(i) && p.fill.is_none() && p.stroke.as_ref().is_some_and(|s| s.dash.is_empty())) {
        let [Segment::Line(a, b)] = p.segments[..] else { continue };
        let (off, long) = ((a[0] - b[0]).abs().min((a[1] - b[1]).abs()), dist(a, b));
        if long < BOX_LONG || off <= LEVEL || off > ASKEW * long {
            continue;
        }
        let level = (a[1] - b[1]).abs() <= off;
        // From the head to the table, across from the head.
        let side = |end: Point| {
            let mut there = runs.iter().filter(|r| r.ends.iter().any(|e| dist(e.0, end) <= TOUCH));
            let (one, None) = (there.next()?, there.next()) else { return None };
            let k = usize::from(!level);
            let straight = one.lines.iter().all(|l| [l.0, l.1].iter().all(|q| (q[k] - end[k]).abs() <= TOUCH));
            let [from, to] = &one.ends[..] else { return None };
            let far = if dist(from.0, end) <= TOUCH { to } else { from };
            let on_table = !far.1.is_empty() && far.1.iter().all(|(what, _)| matches!(what, Of::Path(j) if *j != i));
            (straight && on_table && dist(far.0, end) > TOUCH).then_some(one.net)
        };
        if let (Some(m), Some(n)) = (side(a), side(b)) {
            out.extend([m, n]);
        }
    }
    out
}

/// The runs `of` that end on the lines of the paths `ids`, on the nets `sheet`, on nets that run along the frame
/// (`in_frame`) or on each other and are held by nothing else. `open`: an end without anything there does not matter.
fn hanging(runs: &[Run], of: &[usize], on: &[Vec<bool>], ids: &HashSet<usize>, sheet: &HashSet<usize>, in_frame: &dyn Fn(&Stretch) -> bool, open: bool) -> Vec<usize> {
    let mut out: Vec<(usize, &Vec<bool>)> = of.iter().copied().zip(on).filter(|(_, on)| on.contains(&true)).collect();
    loop {
        let nets: HashSet<usize> = out.iter().map(|(k, _)| runs[*k].net).collect();
        let foreign = |p: Point, on: bool, (what, l): &(Of, Stretch)| match what {
            Of::Path(i) if ids.contains(i) => false,
            Of::Net(n) if nets.contains(n) || sheet.contains(n) || in_frame(l) => false,
            // Something beside the line of the form does not hold what ends there.
            _ => !on || from_line(p, l.0, l.1) <= TOUCH,
        };
        let before = out.len();
        out.retain(|(k, on)| runs[*k].ends.iter().zip(on.iter()).all(|((p, held), on)| (open || *on || !held.is_empty()) && !held.iter().any(|h| foreign(*p, *on, h))));
        if out.len() == before {
            return out.into_iter().map(|(k, _)| k).collect();
        }
    }
}

/// The lines of a path without a fill that has only level and vertical ones.
fn level_lines(p: &Path) -> Option<Vec<Stretch>> {
    if p.fill.is_some() || p.segments.is_empty() || p.segments.len() > PATH_LINES {
        return None;
    }
    if let [Segment::Rect(a, b)] = p.segments[..] {
        let c = [a, [b[0], a[1]], b, [a[0], b[1]]];
        return Some((0..4).map(|k| (c[k], c[(k + 1) % 4])).collect());
    }
    p.segments.iter().map(|s| match s {
        Segment::Line(a, b) if (a[0] - b[0]).abs() <= LEVEL || (a[1] - b[1]).abs() <= LEVEL => Some((*a, *b)),
        _ => None,
    }).collect()
}

fn ruled(path: usize, lines: &[Stretch]) -> Option<Ruled> {
    let own = |k: usize, p: Point| lines.iter().enumerate().any(|(m, l)| m != k && from_line(p, l.0, l.1) <= TOUCH);
    let ends: Vec<Point> = lines.iter().enumerate().flat_map(|(k, l)| [l.0, l.1].into_iter().filter(move |p| !own(k, *p))).collect();
    (!ends.is_empty()).then(|| Ruled { path, lines: lines.to_vec(), ends })
}

/// The rectangle that four lines, or five with the first one drawn on, make.
fn closed(lines: &[Stretch]) -> Option<Rect> {
    if !(4..=5).contains(&lines.len()) {
        return None;
    }
    let r = bounds(lines.iter().flat_map(|l| [l.0, l.1]))?;
    let lies = |l: &Stretch, side: usize| (l.0[side % 2] - r[side]).abs() <= TOUCH && (l.1[side % 2] - r[side]).abs() <= TOUCH;
    let whole = |side: usize| {
        let across = 1 - side % 2;
        lines.iter().any(|l| lies(l, side) && (l.0[across] - l.1[across]).abs() > 0.9 * (r[across + 2] - r[across]))
    };
    (lines.iter().all(|l| (0..4).any(|s| lies(l, s))) && (0..4).all(whole)).then_some(r)
}

/// The same lines drawn on to the corners that quarters of circles round off, and those of paths with such corners. None
/// without one of them.
fn squared(page: &Page, drawn: &[(usize, Vec<Stretch>)]) -> Option<Vec<(usize, Vec<Stretch>)>> {
    let near = |a: f64, b: f64| (a - b).abs() <= LEVEL;
    // Where the arc ends, and the corner.
    let corner = |s: &Segment| {
        let Segment::Arc { c, a, b, r, .. } = s else { return None };
        let at = if near(c[0], a[0]) && near(c[1], b[1]) { [b[0], a[1]] } else if near(c[1], a[1]) && near(c[0], b[0]) { [a[0], b[1]] } else { return None };
        (*r <= ROUNDED && dist(*a, *b) > MEET && dist(*a, *b) < 1.5 * r).then_some([(*a, at), (*b, at)])
    };
    let stroked = || page.paths.iter().enumerate().filter(|(_, p)| p.fill.is_none() && p.stroke.is_some());
    let corners: Vec<(Point, Point)> = stroked().flat_map(|(_, p)| p.segments.iter().filter_map(corner)).flatten().collect();
    if corners.is_empty() {
        return None;
    }
    let round = stroked().filter(|(_, p)| p.segments.len() <= 2 * 4 + 1).filter_map(|(i, p)| {
        let (arcs, lines): (Vec<&Segment>, Vec<&Segment>) = p.segments.iter().partition(|s| corner(s).is_some());
        let lines: Option<Vec<Stretch>> = lines.into_iter().map(|s| Segment::ends(s).filter(|(a, b)| near(a[0], b[0]) || near(a[1], b[1]))).collect();
        lines.filter(|_| !arcs.is_empty()).map(|l| (i, l))
    });
    let drawn_on = |(a, b): &Stretch| {
        let k = usize::from(near(a[0], b[0]));
        if dist(*a, *b) < BOX_LONG {
            return (*a, *b);
        }
        let to = |p: Point, from: Point| corners.iter().find(|(e, c)| dist(*e, p) <= MEET && (c[1 - k] - p[1 - k]).abs() <= MEET && (c[k] - p[k]) * (p[k] - from[k]) > 0.0).map_or(p, |c| c.1);
        (to(*a, *b), to(*b, *a))
    };
    Some(drawn.iter().cloned().chain(round).map(|(i, l)| (i, l.iter().map(drawn_on).collect())).collect())
}

/// The paths that are the frame of a sheet: one around most of the page, or two in each other, or four lines from
/// corner to corner. Without one, four lines at the edge of the sheet that go on beyond their corners, down to the end of
/// a title block without a line at its foot.
fn frames(page: &Page, drawn: &[(usize, Vec<Stretch>)]) -> HashSet<usize> {
    let wide = [SHARE * page.width, SHARE * page.height];
    let boxes: Vec<(usize, Rect)> = drawn.iter().filter_map(|(i, l)| Some((*i, closed(l)?))).collect();
    let sheets: Vec<&(usize, Rect)> = boxes.iter().filter(|(_, r)| (r[2] - r[0]).min(r[3] - r[1]) >= SHEET).collect();
    let around = |a: Rect, b: Rect| [b[0] - a[0], b[1] - a[1], a[2] - b[2], a[3] - b[3]].iter().all(|m| NESTED.contains(m));
    let mut out: HashSet<usize> = boxes.iter().filter(|(_, r)| r[2] - r[0] >= wide[0] && r[3] - r[1] >= wide[1]).map(|b| b.0).collect();
    out.extend(sheets.iter().filter(|(i, r)| sheets.iter().any(|(j, q)| i != j && (around(*r, *q) || around(*q, *r)))).map(|b| b.0));
    // Lines as long as the sheet, by their axis: from, to, where and of which path.
    let along = |k: usize| -> Vec<(f64, f64, f64, usize)> {
        let level = |l: &&Stretch| (l.0[1 - k] - l.1[1 - k]).abs() <= LEVEL && (l.0[k] - l.1[k]).abs() >= wide[k];
        drawn.iter().filter(|(i, _)| !out.contains(i)).flat_map(|(i, l)| l.iter().filter(level).map(move |l| (l.0[k].min(l.1[k]), l.0[k].max(l.1[k]), l.0[1 - k], *i))).collect()
    };
    let (level, upright) = (along(0), along(1));
    if level.len() > LONG_LINES || upright.len() > LONG_LINES {
        return out;
    }
    let near = |a: f64, b: f64| (a - b).abs() <= MEET;
    for top in &level {
        let from_top = |x: f64| upright.iter().filter(move |u| near(u.2, x) && near(u.0, top.2));
        for left in from_top(top.0) {
            for right in from_top(top.1) {
                for foot in level.iter().filter(|f| near(f.0, top.0) && near(f.1, top.1) && near(f.2, left.1) && near(f.2, right.1)) {
                    out.extend([top.3, left.3, right.3, foot.3]);
                }
            }
        }
    }
    if !out.is_empty() {
        return out;
    }
    // A level line and an upright one that meet or cross.
    let meet = |l: &(f64, f64, f64, usize), u: &(f64, f64, f64, usize)| l.0 - MEET <= u.2 && u.2 <= l.1 + MEET && u.0 - MEET <= l.2 && l.2 <= u.1 + MEET;
    for top in level.iter().filter(|t| t.2 <= RIM) {
        for left in upright.iter().filter(|u| u.2 <= RIM && meet(top, u)) {
            for right in upright.iter().filter(|u| u.2 >= page.width - RIM && meet(top, u)) {
                for foot in level.iter().filter(|f| f.2 - top.2 >= wide[1] && meet(f, left) && meet(f, right)) {
                    out.extend([top.3, left.3, right.3, foot.3]);
                }
            }
        }
    }
    out
}

/// Whether a net is a single way that begins and ends as the outline of a body does: with more corners than a conductor
/// has, or around a box that is open only between its two ends. A conductor that bridges a device leaves it to one side,
/// or goes around what is wider than this opening.
pub fn goes_around(run: &Run) -> bool {
    let [(start, _), (end, _)] = &run.ends[..] else { return false };
    let mut left: Vec<Stretch> = run.lines.clone();
    let mut way = vec![*start];
    while !left.is_empty() {
        let at = way[way.len() - 1];
        let mut next = (0..left.len()).filter(|k| dist(left[*k].0, at).min(dist(left[*k].1, at)) <= TOUCH);
        let (Some(k), None) = (next.next(), next.next()) else { return false };
        let (a, b) = left.swap_remove(k);
        way.push(if dist(a, at) <= dist(b, at) { b } else { a });
    }
    if dist(way[way.len() - 1], *end) > TOUCH {
        return false;
    }
    let upright = |a: Point, b: Point| (a[0] - b[0]).abs() < (a[1] - b[1]).abs();
    let corners: Vec<Point> = way.windows(3).filter(|w| upright(w[0], w[1]) != upright(w[1], w[2])).map(|w| w[1]).collect();
    if corners.len() != BOX_CORNERS {
        return corners.len() >= DETOUR;
    }
    let (first, last) = (corners[0], corners[BOX_CORNERS - 1]);
    (0..2).any(|k| {
        let (gap, side) = (end[k] - start[k], (last[k] - first[k]).abs());
        let in_line = [*end, first, last].iter().all(|p| (p[1 - k] - start[1 - k]).abs() <= TOUCH);
        in_line && (first[k] - start[k]) * gap < 0.0 && (last[k] - end[k]) * gap > 0.0 && gap.abs() <= OPENING.min(OPENING_SHARE * side)
    })
}

/// Lines and circles in a row without a gap: where the row is, from where to where, and its circles.
struct Row {
    at: f64,
    from: f64,
    to: f64,
    circles: Vec<usize>,
}

/// What parts the outline of a device at a connection, a circle or a cup: how far its middle may be off a line along either
/// axis, if it parts such a line at all.
struct Mark {
    at: Point,
    r: f64,
    off: [Option<f64>; 2],
}

/// The cups of plugs whose mouth is open along an axis: half a circle in one arc or more.
fn cups(page: &Page) -> Vec<Mark> {
    let tenth = |v: f64| (v * 10.0).round() as i64;
    let (mut all, mut by) = (Vec::<(Point, f64, Vec<Point>)>::new(), HashMap::<(i64, i64), Vec<usize>>::new());
    for s in page.paths.iter().filter(|p| p.fill.is_none() && p.stroke.is_some()).flat_map(|p| &p.segments) {
        let Segment::Arc { c, a, b, r, .. } = s else { continue };
        if !CUP.contains(r) {
            continue;
        }
        let (x, y) = (tenth(c[0]), tenth(c[1]));
        let same = (-1..=1).flat_map(|i| (-1..=1).map(move |j| (x + i, y + j))).filter_map(|k| by.get(&k)).flatten().copied().find(|n| dist(all[*n].0, *c) <= LEVEL && (all[*n].1 - r).abs() <= LEVEL);
        match same {
            Some(n) => all[n].2.extend([*a, *b]),
            None => {
                by.entry((x, y)).or_default().push(all.len());
                all.push((*c, *r, vec![*a, *b]));
            }
        }
    }
    let open = |(c, r, ends): &(Point, f64, Vec<Point>), k: usize| {
        let reach = |k: usize| ends.iter().fold((0.0_f64, 0.0_f64), |(low, high), p| (low.min(p[k] - c[k]), high.max(p[k] - c[k])));
        let (along, across) = (reach(k), reach(1 - k));
        -along.0 >= r - OFF && along.1 >= r - OFF && (-across.0).min(across.1) <= OFF
    };
    let cups: Vec<(Point, f64, usize)> = all.iter().flat_map(|a| (0..2).filter(|k| open(a, *k)).map(|k| (a.0, a.1, k))).collect();
    let winding = |(c, r, k): &(Point, f64, usize)| cups.iter().any(|(d, _, j)| j == k && (d[1 - k] - c[1 - k]).abs() <= OFF && (LEVEL..CUPS_APART * r).contains(&(d[*k] - c[*k]).abs()));
    cups.iter().filter(|c| !winding(c)).map(|(at, r, k)| Mark { at: *at, r: *r, off: [0, 1].map(|j| (j == *k).then_some(CUP_OFF)) }).collect()
}

/// The nets among `runs` that lie wholly on the outline of a device, which the circles and cups of its connections part.
pub fn outlines(page: &Page, runs: &[Run]) -> HashSet<usize> {
    let mut circles: Vec<Mark> = page.paths.iter().filter(|p| p.fill.is_none()).filter_map(|p| Some((terminal_circle(p)?, p.bounds()?))).map(|(at, r)| Mark { at, r: (r[2] - r[0]).max(r[3] - r[1]) / 2.0, off: [Some(OFF); 2] }).collect();
    circles.extend(cups(page));
    if circles.len() < CIRCLES_AROUND || runs.is_empty() {
        return HashSet::new();
    }
    let [level, upright] = [0, 1].map(|k| rows(page, &circles, k));
    if level.len() * upright.len() > PAIRS {
        return HashSet::new();
    }
    let near = |a: f64, b: f64| (a - b).abs() <= AT_CORNER;
    let drawn: Vec<Stretch> = page.paths.iter().filter(|p| p.fill.is_none() && p.stroke.is_some()).flat_map(|p| &p.segments).filter_map(|s| if let Segment::Line(a, b) = s { Some((*a, *b)) } else { None }).collect();
    let mut out = HashSet::new();
    for top in &level {
        let from_top = |x: f64| upright.iter().filter(move |u| near(u.at, x) && near(u.from, top.at));
        for left in from_top(top.from) {
            for right in from_top(top.to) {
                for foot in level.iter().filter(|f| near(f.at, left.to) && near(f.at, right.to) && near(f.from, top.from) && near(f.to, top.to)) {
                    let on: HashSet<usize> = [top, left, right, foot].iter().flat_map(|r| r.circles.iter().copied()).collect();
                    if on.len() < CIRCLES_AROUND {
                        continue;
                    }
                    let c = [[top.from, top.at], [top.to, top.at], [top.to, foot.at], [top.from, foot.at]];
                    let edge = |p: Point| (0..4).any(|k| from_line(p, c[k], c[(k + 1) % 4]) <= AT_CORNER);
                    let along = |l: &Stretch| edge(l.0) && edge(l.1) && edge([(l.0[0] + l.1[0]) / 2.0, (l.0[1] + l.1[1]) / 2.0]);
                    // A straight line may be a bridge between terminals in a low box; one around two corners is none, when a
                    // conductor comes to each circle from outside.
                    let device = on.len() >= CIRCLES && (top.to - top.from).min(foot.at - top.at) >= OUTLINE;
                    let outside = |p: Point| p[0] < top.from - AT_CORNER || p[0] > top.to + AT_CORNER || p[1] < top.at - AT_CORNER || p[1] > foot.at + AT_CORNER;
                    let comes = |n: &usize| {
                        let Mark { at: m, r, .. } = circles[*n];
                        drawn.iter().any(|(a, b)| dist(*a, m) <= r + AT_CIRCLE && outside(*b) || dist(*b, m) <= r + AT_CIRCLE && outside(*a))
                    };
                    let around = |r: &Run| c.iter().filter(|p| (0..2).all(|k| r.lines.iter().any(|(a, b)| (a[1 - k] - b[1 - k]).abs() <= LEVEL && dist(*a, **p).min(dist(*b, **p)) <= AT_CORNER))).count() >= 2;
                    let mut whole = runs.iter().filter(|r| !r.lines.is_empty() && r.lines.iter().all(along)).peekable();
                    if whole.peek().is_some() {
                        let apart = device || on.iter().all(comes);
                        out.extend(whole.filter(|r| device || apart && around(r)).map(|r| r.net));
                    }
                }
            }
        }
    }
    out
}

/// The rows along an axis that are long enough for the side of a device.
fn rows(page: &Page, circles: &[Mark], k: usize) -> Vec<Row> {
    let tenth = |v: f64| (v * 10.0).round() as i64;
    let mut by: BTreeMap<i64, Vec<(f64, f64, Option<usize>)>> = BTreeMap::new();
    for s in page.paths.iter().filter(|p| p.fill.is_none() && p.stroke.is_some()).flat_map(|p| &p.segments) {
        let lines = match s {
            Segment::Line(a, b) => vec![(*a, *b)],
            Segment::Rect(a, b) => vec![(*a, [b[0], a[1]]), ([b[0], a[1]], *b), (*b, [a[0], b[1]]), ([a[0], b[1]], *a)],
            _ => continue,
        };
        for (a, b) in lines.into_iter().filter(|(a, b)| (a[1 - k] - b[1 - k]).abs() <= LEVEL && dist(*a, *b) > MEET) {
            by.entry(tenth(a[1 - k])).or_default().push((a[k].min(b[k]), a[k].max(b[k]), None));
        }
    }
    for (n, Mark { at: c, r, off }) in circles.iter().enumerate() {
        let Some(off) = off[k] else { continue };
        for at in tenth(c[1 - k] - off)..=tenth(c[1 - k] + off) {
            if let Some(row) = by.get_mut(&at).filter(|_| (c[1 - k] - at as f64 / 10.0).abs() <= off) {
                row.push((c[k] - r, c[k] + r, Some(n)));
            }
        }
    }
    let mut out: Vec<Row> = Vec::new();
    for (at, mut pieces) in by {
        pieces.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let at = at as f64 / 10.0;
        let first = out.len();
        // Whether the row ends at a circle so far.
        let mut round = false;
        for (from, to, circle) in pieces {
            let gap = if round || circle.is_some() { AT_CIRCLE } else { AT_LINE };
            match out[first..].last_mut().filter(|r| from - r.to <= gap) {
                Some(row) => {
                    if to >= row.to {
                        row.to = to;
                        round = circle.is_some();
                    }
                    row.circles.extend(circle);
                }
                None => {
                    out.push(Row { at, from, to, circles: circle.into_iter().collect() });
                    round = circle.is_some();
                }
            }
        }
    }
    out.retain(|r| r.to - r.from >= OUTLINE_AROUND);
    out
}

#[cfg(test)]
mod tests;
