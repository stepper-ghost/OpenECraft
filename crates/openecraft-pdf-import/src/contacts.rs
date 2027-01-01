//! Contacts and motors that are drawn with the lines of their conductors: the blade of a contact with its legs, the bar
//! at which one opened by actuation rests, and what actuates it become one path, as do a motor and the slanted ends of
//! its conductors. No conductor leads into the open gap of a contact. The bars of an earth become one path as well, and so
//! do those of a capacitor with its leads.

use crate::page::{dist, union, Page, Path, Point, Rect, Segment};
use crate::strokes::axis;
use crate::symbols::{is_line, Cells, Stretch};
use crate::wires::TOUCH;

/// The gap of a contact, how far its blade ends beside its axis and from the other leg along it.
const GAP: std::ops::RangeInclusive<f64> = 2.0..=7.0;
const BESIDE: std::ops::RangeInclusive<f64> = 0.8..=4.5;
const TIP: f64 = 1.0;
/// The legs, and the bar at which a contact rests.
const LEG: std::ops::RangeInclusive<f64> = 1.35..=5.002;
const BAR: std::ops::RangeInclusive<f64> = 1.0..=4.5;
/// The line of an actuation: the gaps between its dashes, how far it reaches and the size of what is at its end.
const DASH_GAP: f64 = 1.7;
const ACTUATED: f64 = 12.0;
const ACTUATOR: f64 = 6.5;
/// The free throw of a changeover contact: how far its bar ends beside the blade, and how much it and its leg differ from
/// those at which the blade rests.
const FREE: std::ops::RangeInclusive<f64> = 1.2..=5.0;
const ALIKE: f64 = 0.15;
/// A motor, how far lines end from its edge, and the slanted ones together.
const MOTOR: std::ops::RangeInclusive<f64> = 2.0..=10.0;
const EDGE: f64 = 0.35;
const SLANTS: usize = 2;
const SLANT: f64 = 10.0;

/// The bars of an earth: how long the first one is, how many there are, how far one is from the next, how much shorter
/// it is at least, and how much the gaps differ.
const FIRST_BAR: std::ops::RangeInclusive<f64> = 1.5..=12.0;
const BARS: std::ops::RangeInclusive<usize> = 3..=6;
const BAR_GAP: std::ops::RangeInclusive<f64> = 0.3..=3.0;
const SHORTER: f64 = 0.9;
const EVEN: f64 = 0.25;

/// The bars of a capacitor: how long they are and how far apart.
const PLATE: std::ops::RangeInclusive<f64> = 2.0..=5.002;
const PLATE_GAP: std::ops::RangeInclusive<f64> = 0.8..=3.0;
/// Its bars and its leads.
const PLATE_LINES: usize = 4;

/// A line of a path: its path and segment.
#[derive(Clone, Copy)]
struct Piece {
    path: usize,
    segment: usize,
    line: Stretch,
}

pub fn join(page: &mut Page) {
    let lines: Vec<Piece> = page.paths.iter().enumerate().filter(|(_, p)| plain(p)).flat_map(|(i, p)| p.segments.iter().enumerate().filter_map(move |(s, l)| Some(Piece { path: i, segment: s, line: is_line(l)? }))).collect();
    let cells = Cells::new(lines.iter().map(|l| l.line));
    let mut taken = vec![Vec::new(); page.paths.len()];
    let mut joined: Vec<(usize, Vec<Segment>)> = Vec::new();
    for l in lines.iter().filter(|l| axis(l.line).is_none() && page.paths[l.path].segments.len() == 1) {
        if let Some(parts) = contact(page, &lines, &cells, l) {
            joined.push((l.path, move_to(page, &mut taken, &parts)));
        }
    }
    for l in lines.iter().filter(|l| axis(l.line).is_none()) {
        if let Some(parts) = free_throw(page, &lines, &cells, l) {
            joined.push((l.path, move_to(page, &mut taken, &parts)));
        }
    }
    for i in 0..page.paths.len() {
        let [Segment::Circle { c, r }] = page.paths[i].segments[..] else { continue };
        if plain(&page.paths[i]) && MOTOR.contains(&r) {
            let parts: Vec<Vec<usize>> = slants(&lines, c, r);
            joined.push((i, move_to(page, &mut taken, &parts.concat().iter().map(|k| (lines[*k].path, Some(lines[*k].segment))).collect::<Vec<_>>())));
        }
    }
    for l in &lines {
        // What a contact or a motor has is no bar.
        let free = |i: usize| taken[i].is_empty() && joined.iter().all(|j| j.0 != i);
        if let Some(bars) = earth(page, &lines, &cells, l).filter(|b| free(l.path) && b.iter().all(|i| free(*i))) {
            joined.push((l.path, move_to(page, &mut taken, &bars.into_iter().map(|i| (i, None)).collect::<Vec<_>>())));
        }
    }
    for l in &lines {
        let free = |i: usize| taken[i].is_empty() && joined.iter().all(|j| j.0 != i);
        if let Some(parts) = capacitor(page, &lines, &cells, l).filter(|b| free(l.path) && b.iter().all(|i| free(*i))) {
            joined.push((l.path, move_to(page, &mut taken, &parts.map(|i| (i, None)))));
        }
    }
    for (i, segments) in joined {
        page.paths[i].segments.extend(segments);
    }
    for (p, gone) in page.paths.iter_mut().zip(taken) {
        let mut k = 0..;
        p.segments.retain(|_| !k.next().is_some_and(|k| gone.contains(&k)));
    }
    page.paths.retain(|p| !p.segments.is_empty());
}

fn plain(p: &Path) -> bool {
    p.fill.is_none() && p.stroke.is_some()
}

/// The segments of these parts, a path as a whole without one; none twice.
fn move_to(page: &Page, taken: &mut [Vec<usize>], parts: &[(usize, Option<usize>)]) -> Vec<Segment> {
    let mut out = Vec::new();
    for &(i, segment) in parts {
        for k in segment.map_or(0..page.paths[i].segments.len(), |s| s..s + 1) {
            if !taken[i].contains(&k) {
                taken[i].push(k);
                out.push(page.paths[i].segments[k].clone());
            }
        }
    }
    out
}

fn ends(l: Stretch) -> [(Point, Point); 2] {
    [(l.0, l.1), (l.1, l.0)]
}

/// The other bars of an earth whose first one this is: each shorter than the last, all on the axis of the only line that
/// ends at the middle of the first one, and on the other side of it.
fn earth(page: &Page, lines: &[Piece], cells: &Cells, first: &Piece) -> Option<Vec<usize>> {
    let long = |l: &Piece| dist(l.line.0, l.line.1);
    let middle = |l: &Piece| [(l.line.0[0] + l.line.1[0]) / 2.0, (l.line.0[1] + l.line.1[1]) / 2.0];
    let own = |l: &Piece| page.paths[l.path].segments.len() == 1 && page.paths[l.path].stroke.as_ref().is_some_and(|s| s.dash.is_empty());
    let width = |l: &Piece| page.paths[l.path].stroke.as_ref().map(|s| s.width);
    let m = axis(first.line).filter(|_| own(first) && FIRST_BAR.contains(&long(first)))?;
    let (k, at) = (1 - m, middle(first));
    let mut there = cells.at(at).map(|i| &lines[i]).filter(|l| (l.path, l.segment) != (first.path, first.segment) && crate::labels::from_line(at, l.line.0, l.line.1) <= TOUCH);
    let leg = there.next().filter(|l| there.next().is_none() && axis(l.line) == Some(k))?;
    let far = ends(leg.line).into_iter().find(|e| dist(e.0, at) <= TOUCH)?.1;
    let way = (at[k] - far[k]).signum();
    let (mut bars, mut last, mut gap) = (Vec::new(), first, None);
    while bars.len() < *BARS.end() {
        let from = middle(last)[k];
        // The squares of the lines are two millimetres wide.
        let near = [0.3, 1.5, 3.0].into_iter().flat_map(|t| {
            let mut q = at;
            q[k] = from + t * way;
            cells.at(q)
        });
        let next = near.map(|i| &lines[i]).filter(|l| {
            let c = middle(l);
            axis(l.line) == Some(m) && own(l) && width(l) == width(first) && BAR_GAP.contains(&((c[k] - from) * way)) && (c[m] - at[m]).abs() <= TOUCH && long(l) <= SHORTER * long(last)
        }).min_by(|a, b| ((middle(a)[k] - from) * way).total_cmp(&((middle(b)[k] - from) * way)));
        let Some(next) = next else { break };
        let step = (middle(next)[k] - from).abs();
        if (step - *gap.get_or_insert(step)).abs() > EVEN * step {
            break;
        }
        bars.push(next.path);
        last = next;
    }
    BARS.contains(&(bars.len() + 1)).then_some(bars)
}

/// The other bar of a capacitor and its two leads. They are four lines drawn one after the other, each lead from the middle
/// of its bar away from the other one. The conductors of a contact in a ladder plan and the end bars of two rails are
/// longer than a lead, or drawn elsewhere.
fn capacitor(page: &Page, lines: &[Piece], cells: &Cells, first: &Piece) -> Option<[usize; 3]> {
    let long = |l: &Piece| dist(l.line.0, l.line.1);
    let middle = |l: &Piece| [(l.line.0[0] + l.line.1[0]) / 2.0, (l.line.0[1] + l.line.1[1]) / 2.0];
    let own = |l: &Piece| page.paths[l.path].segments.len() == 1 && page.paths[l.path].stroke.as_ref().is_some_and(|s| s.dash.is_empty()) && page.paths[l.path].stroke == page.paths[first.path].stroke;
    let m = axis(first.line).filter(|_| own(first) && PLATE.contains(&long(first)))?;
    let (k, at) = (1 - m, middle(first));
    let near = first.path.saturating_sub(PLATE_LINES - 1)..first.path + PLATE_LINES;
    let like = |l: &&Piece| l.path > first.path && near.contains(&l.path) && axis(l.line) == Some(m) && own(l) && (long(l) - long(first)).abs() <= TOUCH;
    let mut across = lines.iter().filter(like).filter(|l| (middle(l)[m] - at[m]).abs() <= TOUCH && PLATE_GAP.contains(&(middle(l)[k] - at[k]).abs()) && (middle(l)[k] - at[k]).abs() < long(first));
    let other = across.next().filter(|_| across.next().is_none())?;
    // All that is at the middle of a bar.
    let lead = |bar: &Piece, from: &Piece| {
        let p = middle(bar);
        let mut there = cells.at(p).map(|i| &lines[i]).filter(|l| l.path != bar.path && crate::labels::from_line(p, l.line.0, l.line.1) <= TOUCH);
        let l = there.next().filter(|l| there.next().is_none() && own(l) && axis(l.line) == Some(k) && LEG.contains(&long(l)))?;
        let far = ends(l.line).into_iter().find(|e| dist(e.0, p) <= TOUCH)?.1;
        ((far[k] - p[k]) * (p[k] - middle(from)[k]) > 0.0).then_some(l.path)
    };
    let parts = [other.path, lead(first, other)?, lead(other, first)?];
    let all = parts.into_iter().chain([first.path]);
    (all.clone().max()? - all.min()? == PLATE_LINES - 1).then_some(parts)
}

/// The bars and leads of a capacitor in one path, as [`join`] makes it.
pub fn is_capacitor(p: &Path) -> bool {
    let Some(lines) = p.segments.iter().map(is_line).collect::<Option<Vec<Stretch>>>() else { return false };
    let [a, b, c, d] = lines[..] else { return false };
    let Some(m) = axis(a).filter(|m| axis(b) == Some(*m)) else { return false };
    let middle = |l: Stretch| [(l.0[0] + l.1[0]) / 2.0, (l.0[1] + l.1[1]) / 2.0];
    let from = |bar: Stretch, l: Stretch| axis(l) == Some(1 - m) && ends(l).iter().any(|e| dist(e.0, middle(bar)) <= TOUCH);
    PLATE.contains(&dist(a.0, a.1)) && PLATE_GAP.contains(&(a.0[1 - m] - b.0[1 - m]).abs()) && from(a, c) && from(b, d)
}

/// The bars of an earth in one path, as [`join`] makes it.
pub fn is_earth(p: &Path) -> bool {
    let Some(lines) = p.segments.iter().map(is_line).collect::<Option<Vec<Stretch>>>().filter(|l| BARS.contains(&l.len())) else { return false };
    let Some(m) = axis(lines[0]) else { return false };
    let middle = |l: &Stretch| (l.0[m] + l.1[m]) / 2.0;
    let falling = lines.windows(2).all(|w| axis(w[1]) == Some(m) && dist(w[1].0, w[1].1) <= SHORTER * dist(w[0].0, w[0].1) && BAR_GAP.contains(&(w[0].0[1 - m] - w[1].0[1 - m]).abs()));
    plain(p) && falling && lines.iter().all(|l| (middle(l) - middle(&lines[0])).abs() <= TOUCH)
}

/// The parts of the contact whose blade this is.
fn contact(page: &Page, lines: &[Piece], cells: &Cells, blade: &Piece) -> Option<Vec<(usize, Option<usize>)>> {
    let part = |l: &Piece| (l.path, Some(l.segment));
    // A leg at `p` that leads away in the direction `sign` along the axis `k`.
    let leg = |p: Point, k: usize, sign: f64| {
        let mut it = cells.at(p).map(|i| &lines[i]).filter(|l| axis(l.line) == Some(k)).filter(|l| ends(l.line).iter().any(|(a, b)| dist(*a, p) <= TOUCH && (b[k] - a[k]) * sign > 0.0));
        it.next().filter(|_| it.next().is_none())
    };
    for (foot, tip) in ends(blade.line) {
        for k in 0..2 {
            let (m, ahead) = (1 - k, (tip[k] - foot[k]).signum());
            if !BESIDE.contains(&(tip[m] - foot[m]).abs()) {
                continue;
            }
            let Some(near) = leg(foot, k, -ahead) else { continue };
            // The other leg begins on the axis of the first, close to where the blade ends.
            let far = lines.iter().filter(|l| axis(l.line) == Some(k)).flat_map(|l| ends(l.line).map(|e| (l, e))).find(|(_, (a, b))| (a[m] - foot[m]).abs() <= TOUCH && GAP.contains(&((a[k] - foot[k]) * ahead)) && (a[k] - tip[k]).abs() <= TIP && (b[k] - a[k]) * ahead > 0.0);
            let Some((far, (end, _))) = far else { continue };
            // A line drawn twice, or another leg at the blade as that of a changeover contact, is left to the order of the
            // paths.
            let at_tip = |a: Point, b: Point| (b[k] - a[k]) * ahead > 0.0 && (dist(a, end) <= TOUCH || (a[k] - end[k]).abs() <= TIP && BESIDE.contains(&((a[m] - foot[m]) * (tip[m] - foot[m]).signum())));
            if lines.iter().filter(|l| axis(l.line) == Some(k)).filter(|l| ends(l.line).iter().any(|(a, b)| at_tip(*a, *b))).count() > 1 {
                continue;
            }
            // Whatever runs along the axis in the gap shows it is none.
            if lines.iter().filter(|l| axis(l.line) == Some(k)).any(|l| (l.line.0[m] - foot[m]).abs() <= TOUCH && l.line.0[k].min(l.line.1[k]) < foot[k].max(end[k]) - TOUCH && l.line.0[k].max(l.line.1[k]) > foot[k].min(end[k]) + TOUCH) {
                continue;
            }
            // A leg that a conductor alone goes on from; at a joint the line may be one itself.
            let own = |l: &&Piece, at: Point| {
                let outer = if dist(l.line.0, at) <= TOUCH { l.line.1 } else { l.line.0 };
                let mut next = cells.at(outer).map(|i| &lines[i]).filter(|o| (o.path, o.segment) != (l.path, l.segment) && crate::labels::from_line(outer, o.line.0, o.line.1) <= TOUCH);
                let only = next.next().filter(|_| next.next().is_none());
                LEG.contains(&dist(l.line.0, l.line.1)) && only.is_some_and(|o| axis(o.line) == Some(k) && ends(o.line).iter().any(|e| dist(e.0, outer) <= TOUCH) && dist(o.line.0, o.line.1) > dist(l.line.0, l.line.1))
            };
            let mut out: Vec<(usize, Option<usize>)> = [(near, foot), (far, end)].into_iter().filter(|(l, at)| own(l, *at)).map(|l| part(l.0)).collect();
            if out.is_empty() {
                return None;
            }
            let bars = lines.iter().filter(|l| axis(l.line) == Some(m) && BAR.contains(&dist(l.line.0, l.line.1)));
            out.extend(bars.filter(|l| ends(l.line).iter().any(|(a, b)| dist(*a, end) <= TOUCH && (b[m] - a[m]) * (tip[m] - foot[m]) > 0.0)).map(part));
            out.extend(actuation(page, lines, blade, (foot, end), k));
            return Some(out);
        }
    }
    None
}

/// The bar and the leg of the free throw of a changeover contact with this blade: the mirror image of those at which the
/// blade rests, at the same height and drawn apart from it.
fn free_throw(page: &Page, lines: &[Piece], cells: &Cells, blade: &Piece) -> Option<Vec<(usize, Option<usize>)>> {
    let long = |l: &Piece| dist(l.line.0, l.line.1);
    let width = |l: &Piece| page.paths[l.path].stroke.as_ref().map(|s| s.width);
    // The only line from `p` along the axis `k` in the direction `sign`.
    let from = |p: Point, k: usize, sign: f64| {
        let mut it = cells.at(p).map(|i| &lines[i]).filter(|l| axis(l.line) == Some(k) && ends(l.line).iter().any(|(a, b)| dist(*a, p) <= TOUCH && (b[k] - a[k]) * sign > 0.0));
        it.next().filter(|_| it.next().is_none())
    };
    for (foot, tip) in ends(blade.line) {
        for k in 0..2 {
            let m = 1 - k;
            let (run, side) = (tip[k] - foot[k], tip[m] - foot[m]);
            if !GAP.contains(&run.abs()) || !BESIDE.contains(&side.abs()) || run.abs() <= side.abs() || from(foot, k, -run.signum()).is_none() {
                continue;
            }
            // The bar at which the blade rests, from the axis of its foot, and the leg behind it.
            let rests = lines.iter().filter(|l| axis(l.line) == Some(m) && BAR.contains(&long(l))).find_map(|l| {
                let (a, b) = ends(l.line).into_iter().find(|(a, b)| (a[m] - foot[m]).abs() <= TOUCH && (b[m] - a[m]) * side > 0.0)?;
                let at = (a[k] - tip[k]).abs() <= TIP && crate::labels::from_line(b, foot, tip) <= TIP;
                let leg = from(a, k, run.signum()).filter(|leg| at && LEG.contains(&long(leg)))?;
                Some((l, a, leg))
            });
            let Some((bar, corner, leg)) = rests else { continue };
            let mut free = lines.iter().filter(|l| axis(l.line) == Some(m) && l.path != blade.path && (long(l) - long(bar)).abs() <= ALIKE && width(l) == width(bar)).filter_map(|l| {
                let (outer, inner) = ends(l.line).into_iter().find(|(a, b)| (a[m] - b[m]) * side > 0.0)?;
                let there = (outer[k] - corner[k]).abs() <= TOUCH && FREE.contains(&((inner[m] - tip[m]) * side.signum()));
                let other = from(outer, k, run.signum()).filter(|o| there && o.path != blade.path && (long(o) - long(leg)).abs() <= ALIKE && width(o) == width(leg))?;
                // Its end towards the blade is open, else it is a conductor.
                let open = !cells.at(inner).map(|i| &lines[i]).any(|o| (o.path, o.segment) != (l.path, l.segment) && crate::labels::from_line(inner, o.line.0, o.line.1) <= TOUCH);
                open.then_some([l, other])
            });
            if let Some(parts) = free.next().filter(|_| free.next().is_none()) {
                return Some(parts.iter().map(|l| (l.path, Some(l.segment))).collect());
            }
        }
    }
    None
}

/// The line that leads into the gap of a contact from its side, and what is drawn at its other end.
fn actuation(page: &Page, lines: &[Piece], blade: &Piece, gap: Stretch, k: usize) -> Vec<(usize, Option<usize>)> {
    let m = 1 - k;
    let (low, high) = (gap.0[k].min(gap.1[k]) + TOUCH, gap.0[k].max(gap.1[k]) - TOUCH);
    let (b0, b1) = (blade.line.0[m].min(blade.line.1[m]) - TOUCH, blade.line.0[m].max(blade.line.1[m]) + TOUCH);
    let span = |l: &Piece| (l.line.0[m].min(l.line.1[m]), l.line.0[m].max(l.line.1[m]));
    // Where the blade is at the height of a line.
    let at_blade = |v: f64| {
        let (a, b) = blade.line;
        a[m] + (b[m] - a[m]) * (v - a[k]) / (b[k] - a[k])
    };
    let across: Vec<&Piece> = lines.iter().filter(|l| axis(l.line) == Some(m) && (low..=high).contains(&l.line.0[k])).collect();
    for sign in [-1.0, 1.0] {
        // From the blade outwards, dash by dash.
        let Some(first) = across.iter().filter(|l| dist(l.line.0, l.line.1) <= ACTUATED).find(|l| {
            let ((from, to), own) = (span(l), at_blade(l.line.0[k]));
            // A dash may be shorter than the blade is wide and end on it.
            let ends_on = if sign < 0.0 { (to - own).abs() <= TOUCH } else { (from - own).abs() <= TOUCH };
            ends_on || if sign < 0.0 { from < b0 && (b0..=b1 + ACTUATOR).contains(&to) } else { to > b1 && (b0 - ACTUATOR..=b1).contains(&from) }
        }) else { continue };
        let mut chain = vec![*first];
        while let Some(last) = chain.last().map(|l| if sign < 0.0 { span(l).0 } else { span(l).1 }) {
            let next = across.iter().find(|l| {
                let (from, to) = span(l);
                let gap = if sign < 0.0 { last - to } else { from - last };
                (l.line.0[k] - first.line.0[k]).abs() <= TOUCH && (-TOUCH..=DASH_GAP).contains(&gap) && !chain.iter().any(|c| c.path == l.path && c.segment == l.segment)
            });
            match next {
                Some(l) if chain.len() < 12 => chain.push(l),
                _ => break,
            }
        }
        let Some(last) = chain.last() else { continue };
        let (from, to) = span(last);
        let mut end = [0.0; 2];
        end[m] = if sign < 0.0 { from } else { to };
        end[k] = last.line.0[k];
        if (end[m] - gap.0[m]).abs() > ACTUATED + ACTUATOR {
            continue;
        }
        // One that goes on beyond the blade couples it with others.
        let (first_from, first_to) = span(first);
        let beyond = |l: &&&Piece| (l.line.0[k] - first.line.0[k]).abs() <= TOUCH && if sign < 0.0 { (TOUCH..=DASH_GAP).contains(&(span(l).0 - first_to)) } else { (TOUCH..=DASH_GAP).contains(&(first_from - span(l).1)) };
        if across.iter().any(|l| beyond(&l)) {
            continue;
        }
        let Some(shape) = at_end(page, end, &chain) else { continue };
        // A latch drawn in a gap of the line.
        let latch = page.paths.iter().enumerate().filter(|(i, p)| plain(p) && !shape.contains(i) && !chain.iter().any(|l| l.path == *i)).filter(|(_, p)| {
            let ends: Vec<Point> = p.segments.iter().filter_map(Segment::ends).flat_map(|e| [e.0, e.1]).collect();
            let on = |p: &Point| chain.iter().any(|l| dist(l.line.0, *p).min(dist(l.line.1, *p)) <= TOUCH);
            p.segments.len() > 1 && p.bounds().is_some_and(|r| r[2] - r[0] <= DASH_GAP + TOUCH && r[3] - r[1] <= DASH_GAP + TOUCH) && ends.iter().filter(|p| on(p)).count() >= 2
        });
        return chain.iter().map(|l| (l.path, Some(l.segment))).chain(latch.map(|(i, _)| (i, None))).chain(shape.iter().map(|i| (*i, None))).collect();
    }
    Vec::new()
}

/// The small shape at the end of the line of an actuation; none where more than that hangs on it.
fn at_end(page: &Page, end: Point, chain: &[&Piece]) -> Option<Vec<usize>> {
    let small = |r: Rect| r[2] - r[0] <= ACTUATOR && r[3] - r[1] <= ACTUATOR;
    let close = |a: Rect, b: Rect| a[0] <= b[2] + TOUCH && b[0] <= a[2] + TOUCH && a[1] <= b[3] + TOUCH && b[1] <= a[3] + TOUCH;
    let mut hull = [end[0], end[1], end[0], end[1]];
    let mut out: Vec<usize> = Vec::new();
    while let Some((i, r)) = page.paths.iter().enumerate().filter(|(i, _)| !out.contains(i) && !chain.iter().any(|l| l.path == *i)).filter_map(|(i, p)| Some((i, p.bounds()?))).find(|(_, r)| close(*r, hull)) {
        let whole = union(hull, r);
        if !small(whole) || !plain(&page.paths[i]) {
            return None;
        }
        hull = whole;
        out.push(i);
    }
    (!out.is_empty()).then_some(out)
}

/// The slanted lines from the edge of a motor to the ends of its conductors, and the short upright ones between them.
fn slants(lines: &[Piece], c: Point, r: f64) -> Vec<Vec<usize>> {
    let mut out = Vec::new();
    for (k, l) in lines.iter().enumerate().filter(|(_, l)| axis(l.line).is_none() && dist(l.line.0, l.line.1) <= SLANT) {
        let Some((_, mut at)) = ends(l.line).into_iter().find(|(a, b)| (dist(*a, c) - r).abs() <= EDGE && dist(*b, c) > r + EDGE) else { continue };
        let mut chain = vec![k];
        // One more slanted line may follow before the conductor.
        let goes_on = |at: Point, slanted: bool, chain: &[usize]| lines.iter().enumerate().find(|(j, l)| !chain.contains(j) && axis(l.line).is_none() == slanted && dist(l.line.0, l.line.1) <= if slanted { SLANT } else { f64::INFINITY } && ends(l.line).iter().any(|e| dist(e.0, at) <= TOUCH)).map(|(j, l)| (j, ends(l.line).into_iter().find(|e| dist(e.0, at) <= TOUCH).map_or(at, |e| e.1)));
        while let Some((j, next)) = goes_on(at, true, &chain).filter(|_| chain.len() < SLANTS) {
            chain.push(j);
            at = next;
        }
        if goes_on(at, false, &chain).is_some() {
            out.push(chain);
        }
    }
    out
}

#[cfg(test)]
mod tests;
