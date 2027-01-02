//! Ends of lines at a symbol that are no connection of it, and lines beside one that are no conductor.

use crate::labels::from_line;
use crate::layers::Role;
use crate::page::{dist, Page, Path, Point, Rect, Segment, Text};
use crate::plan::Plan;
use crate::strokes::axis;
use crate::symbols::{all_stretches, at_dots, is_dashed_outline, is_line, meet, only_line, Drawing, Group, Pin, Stretch};
use crate::tags::{self, Tagged};
use crate::terminals;
use crate::wires::{self, Wire, Wiring, SKEW, TOUCH};
use std::collections::{BTreeMap, HashMap, HashSet};

/// The two connections of a contact are on one axis, and its linkage ends this far from them at least.
const ON_AXIS: f64 = 0.1;
/// The sides of the square that stands for a drive by hand, and how far its axis ends from the dash that goes on to the
/// contact.
const DRIVE: std::ops::RangeInclusive<f64> = 1.0..=6.0;
const COUPLING: f64 = 2.5;
/// The longest line from such a drive down to the trips of its breaker, with what leads from it to them.
const TRIPS: f64 = 20.0;
/// How far from its connection a number stands.
const NUMBER: f64 = 1.5;
/// Farthest the number of a pole stands from its connection.
const NAMED: f64 = 3.0;
/// The contact that hands the supply on through a module: how long its line is, its socket and its knife, how near to the
/// line these are drawn, and how far the body of the module goes on beside the line on both sides.
const THROUGH: std::ops::RangeInclusive<f64> = 4.0..=15.0;
const SOCKET: f64 = 1.0;
const KNIFE: [f64; 2] = [1.5, 0.6];
const AT_ONCE: usize = 8;
const BESIDE: f64 = 3.0;
/// The ends of the core around the conductors of a breaker for residual current are half circles of this size.
const CORE: std::ops::RangeInclusive<f64> = 0.8..=4.0;
/// How much longer one side of such a square may be.
const ALMOST: f64 = 0.25;
/// The form around a drawing: the longer side of a sheet at least, the part of its width or height a frame takes that all
/// of the drawing is in, and the least side of that one.
const SHEET: f64 = 200.0;
const FORM_SIDE: f64 = 0.85;
const FORM_LEAST: f64 = 100.0;
/// How far a frame is within the next one at most, which pieces may draw it side by side, and how often to look for lines
/// that end at the lines found before.
const MARGIN: f64 = 15.0;
const FORM_PIECE: f64 = 20.0;
const FORM_STEPS: usize = 4;
/// More lines than that beside one side of a frame are a pattern.
const FORM_LINES: usize = 20;

/// The frame of the sheet, drawn in one path, is no symbol, whatever line of the form or conductor ends at it.
pub fn leave_sheet_frame(page: &Page, d: &mut Drawing) {
    for g in d.groups.iter_mut().filter(|g| g.paths.len() == 1 && tags::frames_sheet(page, g.frame)) {
        g.pins.clear();
    }
}

/// A module hands the supply on to the next one over a contact of its own: a line from a knife to a socket that runs across
/// its body, all drawn at once. It is no conductor of the plan, and what crosses it or ends at it is not connected to it.
pub fn leave_supply_contacts(page: &mut Page) {
    let all: Vec<Vec<Stretch>> = page.paths.iter().map(all_stretches).collect();
    let middle = |a: f64, b: f64| (a + b) / 2.0;
    let found: Vec<usize> = (0..page.paths.len()).filter(|i| {
        let p = &page.paths[*i];
        let Some((a, b)) = only_line(p).filter(|l| p.fill.is_none() && THROUGH.contains(&dist(l.0, l.1))) else { return false };
        let Some(k) = axis((a, b)) else { return false };
        let near = || (i.saturating_sub(AT_ONCE)..page.paths.len().min(i + AT_ONCE + 1)).filter(|j| j != i).map(|j| &page.paths[j]);
        let socket = |e: Point| near().any(|q| matches!(q.segments[..], [Segment::Arc { c, r, .. }] if r <= SOCKET && (c[1 - k] - e[1 - k]).abs() <= ON_AXIS && (dist(c, e) - r).abs() <= TOUCH));
        let knife = |e: Point| near().filter(|q| q.segments.len() == 4 || matches!(q.segments[..], [Segment::Rect(..)])).filter_map(Path::bounds).any(|r| {
            let size = [r[k + 2] - r[k], r[3 - k] - r[1 - k]];
            size[0] <= KNIFE[0] && size[1] <= KNIFE[1] && size[0] > size[1] && (middle(r[1 - k], r[3 - k]) - e[1 - k]).abs() <= ON_AXIS && (r[k] - e[k]).abs().min((r[k + 2] - e[k]).abs()) <= TOUCH
        });
        if !(socket(a) && knife(b) || socket(b) && knife(a)) {
            return false;
        }
        // Two sides of one outline that the line crosses.
        let (from, to) = (a[k].min(b[k]) + TOUCH, a[k].max(b[k]) - TOUCH);
        let crossed = |l: &&Stretch| (l.0[k] - l.1[k]).abs() <= SKEW && from < l.0[k] && l.0[k] < to && l.0[1 - k].min(l.1[1 - k]) < a[1 - k] - BESIDE && l.0[1 - k].max(l.1[1 - k]) > a[1 - k] + BESIDE;
        all.iter().any(|q| q.len() >= 4 && q.iter().filter(crossed).count() >= 2)
    }).collect();
    for i in found {
        page.paths[i].role = Role::Apart;
    }
}

/// The lines of the form around the drawing conduct nothing: its frames, one in the other, the marks of the columns and rows
/// between them or from them to the edge of the sheet, and the fields of a title block there. They lie on a frame or beyond
/// the innermost one and end at each other or at the edge. A line that ends open there stays what it is. In the pen of the
/// conductors they still count for its width: where each conductor leads from one symbol to the next one, no others meet.
pub fn leave_form(page: &mut Page) {
    let Some((frames, inside)) = form(page) else { return };
    let widths = wires::widths(&page.paths.iter().enumerate().collect::<Vec<_>>(), &page.symbol_widths);
    // By their axis and the millimetre they lie in, each once.
    let mut lines: HashMap<(usize, i64), Vec<Stretch>> = HashMap::new();
    let mut known: HashSet<[u64; 4]> = HashSet::new();
    let mut add = |lines: &mut HashMap<(usize, i64), Vec<Stretch>>, l: Stretch| {
        let Some(k) = axis(l) else { return };
        if known.insert([l.0[0], l.0[1], l.1[0], l.1[1]].map(f64::to_bits)) {
            lines.entry((k, l.0[1 - k].floor() as i64)).or_default().push(l);
        }
    };
    frames.iter().chain(&[[0.0, 0.0, page.width, page.height]]).flat_map(|r| sides(*r)).for_each(|l| add(&mut lines, l));
    let beyond = |(a, b): &Stretch| !(0..2).all(|k| a[k].max(b[k]) > inside[k] + TOUCH && a[k].min(b[k]) < inside[k + 2] - TOUCH);
    let upright = |p: &Path| -> Option<Vec<Stretch>> {
        let lines: Vec<Stretch> = match p.segments[..] {
            [Segment::Rect(..)] => sides(p.bounds()?).to_vec(),
            _ => p.segments.iter().map(is_line).collect::<Option<_>>()?,
        };
        (!lines.is_empty() && lines.iter().all(|l| axis(*l).is_some() && beyond(l))).then_some(lines)
    };
    let mut rest: Vec<(usize, Vec<Stretch>)> = page.paths.iter().enumerate().filter(|(_, p)| p.fill.is_none() && p.stroke.is_some() && p.role == Role::Open).filter_map(|(i, p)| Some((i, upright(p)?))).collect();
    for _ in 0..FORM_STEPS {
        let near = |p: Point| (0..2).flat_map(move |k| (-1..=1).map(move |d| (k, p[1 - k].floor() as i64 + d)));
        let on = |p: &Point| near(*p).filter_map(|c| lines.get(&c)).flatten().any(|(a, b)| from_line(*p, *a, *b) <= TOUCH);
        let (found, open): (Vec<_>, Vec<_>) = rest.into_iter().partition(|(_, l)| l.iter().all(|(a, b)| on(a) && on(b)));
        rest = open;
        if found.is_empty() {
            break;
        }
        for (i, l) in found {
            page.paths[i].role = Role::Apart;
            page.paths[i].form = true;
            l.into_iter().for_each(|l| add(&mut lines, l));
        }
        page.counted_widths = widths.iter().copied().collect();
    }
}

fn sides(r: Rect) -> [Stretch; 4] {
    let c = [[r[0], r[1]], [r[2], r[1]], [r[2], r[3]], [r[0], r[3]]];
    [(c[0], c[1]), (c[1], c[2]), (c[3], c[2]), (c[0], c[3])]
}

/// The frames of the form from the outermost one inwards, and the innermost one. One takes most of the sheet; on a sheet
/// that is used in part nothing lies beyond it.
fn form(page: &Page) -> Option<(Vec<Rect>, Rect)> {
    if page.width.max(page.height) < SHEET {
        return None;
    }
    let drawn = || page.paths.iter().filter(|p| p.fill.is_none() && p.stroke.is_some());
    let long = |r: &Rect| [r[2] - r[0], r[3] - r[1]];
    let rings: Vec<Rect> = drawn().filter_map(|p| if matches!(p.segments[..], [Segment::Rect(..)]) { p.bounds() } else { wires::rectangle(p) }).collect();
    let mut all: Vec<Rect> = rings.iter().copied().filter(|r| tags::frames_sheet(page, *r)).collect();
    if all.is_empty() {
        let large = |r: &Rect| {
            let [w, h] = long(r);
            (w >= FORM_SIDE * page.width || h >= FORM_SIDE * page.height) && w.min(h) >= FORM_LEAST
        };
        let holds_all = |r: &Rect| page.paths.iter().filter_map(Path::bounds).chain(page.texts.iter().map(Text::bounds)).all(|b| meet(b, *r));
        all = rings.into_iter().filter(|r| large(r) && holds_all(r)).collect();
    }
    let area = |r: &Rect| long(r)[0] * long(r)[1];
    all.sort_by(|a, b| area(b).total_cmp(&area(a)));
    let close = |r: &Rect, outer: &Rect| (0..4).all(|k| (r[k] - outer[k]).abs() <= MARGIN);
    let mut frames = vec![*all.first()?];
    for r in &all[1..] {
        if close(r, &frames[frames.len() - 1]) {
            frames.push(*r);
        }
    }
    // One whose sides are lines of their own, also in pieces.
    let outer = frames[frames.len() - 1];
    let mut rows: [BTreeMap<i64, Vec<(f64, f64)>>; 2] = Default::default();
    for (a, b) in drawn().flat_map(|p| p.segments.iter().filter_map(is_line)).filter(|l| dist(l.0, l.1) >= FORM_PIECE) {
        if let Some(k) = axis((a, b)) {
            rows[k].entry((a[1 - k] * 10.0).round() as i64).or_default().push((a[k].min(b[k]), a[k].max(b[k])));
        }
    }
    // The place, the start and the end of the long lines beside a side of the outer one.
    let beside = |side: usize| -> Vec<(f64, f64, f64)> {
        let k = 1 - side % 2;
        let mut out = Vec::new();
        for (at, row) in &rows[k] {
            let at = *at as f64 / 10.0;
            if (at - outer[side]).abs() > MARGIN {
                continue;
            }
            let mut row = row.clone();
            row.sort_by(|a, b| a.0.total_cmp(&b.0));
            let (mut from, mut to) = row[0];
            for (a, b) in row.into_iter().skip(1).chain([(f64::INFINITY, f64::INFINITY)]) {
                if a <= to + TOUCH {
                    to = to.max(b);
                    continue;
                }
                if to - from >= FORM_SIDE * (outer[k + 2] - outer[k]) {
                    out.push((at, from, to));
                }
                (from, to) = (a, b);
            }
        }
        if out.len() <= FORM_LINES { out } else { Vec::new() }
    };
    let [left, top, right, bottom] = [0, 1, 2, 3].map(beside);
    let reaches = |l: &(f64, f64, f64), a: f64, b: f64| l.1 <= a + 2.0 * TOUCH && l.2 >= b - 2.0 * TOUCH;
    for l in &left {
        for r in &right {
            for t in top.iter().filter(|t| reaches(t, l.0, r.0)) {
                frames.extend(bottom.iter().filter(|b| reaches(b, l.0, r.0) && reaches(l, t.0, b.0) && reaches(r, t.0, b.0)).map(|b| [l.0, t.0, r.0, b.0]));
            }
        }
    }
    let inside = frames.iter().copied().min_by(|a, b| area(a).total_cmp(&area(b)))?;
    Some((frames, inside))
}

/// The axis of a drive by hand is no conductor but a part of the device: it goes through the middle of the square of the
/// drive, has nothing but a handle at its outer end and is in line with a dash of a contact it leads to. Whatever else is
/// at it, a connection, a further conductor, a number or an arrow, it stays a conductor, as one that ends open beside a
/// device does.
pub fn leave_drives(page: &Page, d: &mut Drawing, style: tags::Style) {
    let w = &d.wiring;
    let held: HashSet<usize> = d.groups.iter().flat_map(|g| &g.pins).filter_map(|p| p.wire).map(|k| w.net_of[k]).chain(d.interruptions.iter().map(|i| i.net)).collect();
    let squares: Vec<Rect> = page.paths.iter().filter_map(square).collect();
    let texts: HashSet<usize> = w.unnumbered.iter().map(|u| u.0).collect();
    let axes: Vec<usize> = (0..w.nets.len()).filter(|n| {
        let wires = &w.nets[*n].wires;
        let bare = |k: &usize| w.wires[*k].number.is_none() && !texts.contains(k);
        w.nets[*n].real && !held.contains(n) && wires.iter().all(bare) && wires.iter().any(|k| is_drive(page, w, &d.groups, &squares, *k, wires))
    }).collect();
    let trips: Vec<(usize, usize)> = (0..w.nets.len()).filter(|n| w.nets[*n].real && !d.interruptions.iter().any(|i| i.net == *n)).filter_map(|n| Some((n, trips_of(w, &d.groups, &squares, n)?))).collect();
    for (n, g) in trips {
        // Of two lines to the trips one may be no conductor already.
        let w = &d.wiring;
        let coupled = |l: &Wire| w.nets[n].wires.iter().map(|k| &w.wires[*k]).any(|o| from_line(l.a, o.a, o.b).min(from_line(l.b, o.a, o.b)) <= TOUCH);
        d.groups[g].pins.retain(|p| p.wire.is_none_or(|k| w.net_of[k] != n && (w.nets[w.net_of[k]].real || !coupled(&w.wires[k]))));
        leave(&mut d.wiring, n);
    }
    for n in axes {
        leave(&mut d.wiring, n);
    }
    let w = &d.wiring;
    let inside: Vec<usize> = (0..w.nets.len()).filter(|n| w.nets[*n].real && !d.interruptions.iter().any(|i| i.net == *n)).filter(|n| {
        let wires: Vec<&Wire> = w.nets[*n].wires.iter().map(|k| &w.wires[*k]).collect();
        let at: Vec<(usize, Point)> = d.groups.iter().enumerate().flat_map(|(g, o)| o.pins.iter().filter(|p| p.wire.is_some_and(|k| w.net_of[k] == *n)).map(move |p| (g, p.at))).collect();
        let [a, b] = at[..] else { return false };
        let bare = wires.iter().all(|l| l.number.is_none()) && wires.iter().map(|l| dist(l.a, l.b)).sum::<f64>() <= TRIPS;
        bare && a.0 != b.0 && (is_core(page, &d.groups, a, b) || is_core(page, &d.groups, b, a) || is_valve(page, &d.groups, &wires, a, b))
    }).collect();
    for n in inside {
        let net_of = &d.wiring.net_of;
        d.groups.iter_mut().for_each(|g| g.pins.retain(|p| p.wire.is_none_or(|k| net_of[k] != n)));
        leave(&mut d.wiring, n);
    }
    leave_couplings(page, d, &squares);
    join_poles(page, d, style);
}

/// A dashed line from the square of a drive to the trips of its breaker falls into nets of a dash or two, some of them no
/// conductors already. From the square, which a line goes through the middle of, dashes lead on in line with its middle and
/// from there squarely to one side of the breaker. What ends there on them alone is no connection.
fn leave_couplings(page: &Page, d: &mut Drawing, squares: &[Rect]) {
    let solid = |p: &&Path| p.stroke.as_ref().is_some_and(|s| s.dash.is_empty());
    let lines: Vec<(Stretch, usize)> = page.paths.iter().filter(solid).flat_map(|p| &p.segments).filter_map(is_line).filter(|l| dist(l.0, l.1) <= TRIPS).filter_map(|l| Some((l, axis(l)?))).collect();
    // How far lines at `at` across `k` go on from `start`, each close behind the one before.
    let reach = |k: usize, at: f64, start: f64, way: f64| {
        let mut on: Vec<(f64, f64)> = lines.iter().filter(|(l, j)| *j == k && (l.0[1 - k] - at).abs() <= ON_AXIS).map(|(l, _)| ((l.0[k] - start) * way, (l.1[k] - start) * way)).map(|(a, b)| (a.min(b), a.max(b))).filter(|l| l.1 > TOUCH).collect();
        on.sort_by(|a, b| a.0.total_cmp(&b.0));
        on.into_iter().fold(0.0_f64, |to, l| if l.0 <= to + COUPLING + TOUCH { to.max(l.1) } else { to })
    };
    // The connection of a card that a square terminal leads to has a number, a trip has none.
    let numbered = |p: Point| page.texts.iter().any(|t| (1..=3).contains(&t.text.trim().len()) && t.text.trim().bytes().all(|b| b.is_ascii_digit()) && tags::from_frame(p, t.bounds()) <= NUMBER);
    let mut left: HashSet<usize> = HashSet::new();
    for r in squares {
        let c = [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0];
        let through = |(l, k): &(Stretch, usize)| {
            let (k, half) = (*k, 0.35 * (r[k + 2] - r[*k]));
            (l.0[1 - k] - c[1 - k]).abs() <= TOUCH && l.0[k].min(l.1[k]) <= c[k] - half && l.0[k].max(l.1[k]) >= c[k] + half
        };
        // A drive is nearly square and no device: no conductor leads to a connection at it.
        let sides = [r[2] - r[0], r[3] - r[1]];
        let connected = || d.groups.iter().filter(|g| g.paths.iter().any(|i| square(&page.paths[*i]) == Some(*r))).flat_map(|g| &g.pins).filter(|p| conducts(&d.wiring, p)).count() > 1;
        if (sides[0] - sides[1]).abs() > ALMOST * sides[0].max(sides[1]) || !lines.iter().any(through) || connected() {
            continue;
        }
        for (k, way) in [(0, 1.0), (0, -1.0), (1, 1.0), (1, -1.0)] {
            let edge = if way > 0.0 { r[k + 2] } else { r[k] };
            let far = reach(k, c[1 - k], edge, way);
            if !(TOUCH..=TRIPS).contains(&far) {
                continue;
            }
            for (g, group) in d.groups.iter().enumerate() {
                let w = &d.wiring;
                let trips: Vec<(Point, usize)> = group.pins.iter().filter_map(|p| Some((p.at, w.net_of[p.wire?]))).filter(|(p, _)| {
                    let (along, across) = ((p[k] - edge) * way, p[1 - k] - c[1 - k]);
                    (0.0..=far + TOUCH).contains(&along) && across.abs() > TOUCH && across.abs() <= TRIPS && reach(1 - k, p[k], c[1 - k], across.signum()) >= across.abs() - TOUCH
                }).collect();
                let Some(side) = trips.first().map(|t| t.0[1 - k]) else { continue };
                let real = group.pins.iter().filter(|p| conducts(w, p) && p.wire.is_some_and(|n| trips.iter().all(|t| t.1 != w.net_of[n]))).count();
                if real < 2 || trips.iter().any(|t| numbered(t.0)) || trips.iter().any(|t| (t.0[1 - k] - side).abs() > ON_AXIS) {
                    continue;
                }
                let on = |p: Point| {
                    let at_axis = (p[1 - k] - c[1 - k]).abs() <= TOUCH;
                    at_axis || trips.iter().any(|t| (p[k] - t.0[k]).abs() <= TOUCH && (p[1 - k] - c[1 - k]) * (p[1 - k] - side) <= TOUCH)
                };
                // Besides the breaker only the drive itself and its dashes may be at such a net.
                let own = |h: usize| h == g || d.groups[h].paths.iter().any(|i| square(&page.paths[*i]) == Some(*r)) || d.groups[h].paths.iter().all(|i| page.paths[*i].segments.iter().filter_map(is_line).all(|l| on(l.0) && on(l.1)));
                let bare = |n: &usize| {
                    w.nets[*n].wires.iter().map(|i| &w.wires[*i]).all(|l| l.number.is_none() && on(l.a) && on(l.b))
                        && !d.interruptions.iter().any(|i| i.net == *n)
                        && d.groups.iter().enumerate().all(|(h, o)| own(h) || o.pins.iter().all(|p| p.wire.is_none_or(|i| w.net_of[i] != *n)))
                };
                left.extend(trips.iter().map(|t| t.1).filter(bare));
            }
        }
    }
    for n in left {
        let net_of = &d.wiring.net_of;
        d.groups.iter_mut().for_each(|g| g.pins.retain(|p| p.wire.is_none_or(|k| net_of[k] != n)));
        leave(&mut d.wiring, n);
    }
}

/// The contacts of a breaker stand on its trips, each above the connection below them, without a conductor between: they
/// are one symbol with the trips. Two at least stand there side by side. With tags of their own they are other devices, unless
/// the numbers of their connections say that they are one: the contactor right above its overload relay, relays above a card.
fn join_poles(page: &Page, d: &mut Drawing, style: tags::Style) {
    // Where the slanted line of a contact with one connection ends in line with it, and along what.
    let foot = |g: &Group| -> Option<(Point, Point, usize)> {
        let [pin] = &g.pins[..] else { return None };
        let lines: Vec<Stretch> = g.paths.iter().flat_map(|i| &page.paths[*i].segments).map(is_line).collect::<Option<_>>()?;
        let slanted: Vec<&Stretch> = lines.iter().filter(|l| axis(**l).is_none()).collect();
        let [l] = slanted[..] else { return None };
        conducts(&d.wiring, pin).then_some(())?;
        (0..2).find_map(|k| [l.0, l.1].into_iter().find(|q| (q[1 - k] - pin.at[1 - k]).abs() <= ON_AXIS && (q[k] - pin.at[k]).abs() > TOUCH).map(|q| (pin.at, q, k)))
    };
    let feet: Vec<(usize, (Point, Point, usize))> = d.groups.iter().enumerate().filter(|g| !g.1.mark).filter_map(|(h, g)| Some((h, foot(g)?))).collect();
    let mut joined: Vec<(usize, Vec<usize>)> = Vec::new();
    for (b, group) in d.groups.iter().enumerate().filter(|g| !g.1.mark && g.1.pins.len() >= 2) {
        let f = group.frame;
        let stands = |(at, foot, k): &(Point, Point, usize)| {
            let k = *k;
            let way = (foot[k] - at[k]).signum();
            let inside = (0..2).all(|j| (f[j] - TOUCH..=f[j + 2] + TOUCH).contains(&foot[j]));
            let line: Vec<f64> = group.pins.iter().filter(|p| (p.at[1 - k] - at[1 - k]).abs() <= ON_AXIS && conducts(&d.wiring, p)).map(|p| (p.at[k] - foot[k]) * way).collect();
            let free = d.wiring.wires.iter().enumerate().all(|(n, l)| !d.wiring.nets[d.wiring.net_of[n]].real || from_line(*foot, l.a, l.b) > TOUCH);
            inside && free && !line.is_empty() && line.iter().all(|v| (TOUCH..=TRIPS).contains(v))
        };
        let on: Vec<&(usize, (Point, Point, usize))> = feet.iter().filter(|p| p.0 != b && stands(&p.1)).collect();
        let Some((_, first)) = on.first() else { continue };
        let level = |p: &(Point, Point, usize)| p.2 == first.2 && (p.1[p.2] - first.1[p.2]).abs() <= ON_AXIS && (p.0[p.2] - first.0[p.2]).abs() <= ON_AXIS;
        if on.len() >= 2 && on.iter().all(|p| level(&p.1)) && joined.iter().all(|j| on.iter().all(|p| !j.1.contains(&p.0))) {
            joined.push((b, on.iter().map(|p| p.0).collect()));
        }
    }
    if joined.is_empty() {
        return;
    }
    let tagged = tags::read(page, d, style);
    let near = |g: &usize| tagged.get(g).filter(|t| !t.tag.is_empty() && t.block.is_some_and(|b| tags::between(b.0, d.groups[*g].frame) <= TRIPS)).map(|t| t.tag.as_str());
    // The nearest text of one digit, by its place in the list, and the digit.
    let digit = |p: Point| {
        let all = page.texts.iter().enumerate().filter_map(|(i, t)| Some((tags::from_frame(p, t.bounds()), i, t.text.trim().parse::<u8>().ok().filter(|n| *n < 10)?)));
        all.filter(|t| t.0 <= NAMED).min_by(|a, b| a.0.total_cmp(&b.0)).map(|t| (t.1, t.2))
    };
    // `1`, `3`, `5` at the contacts and `2`, `4`, `6` at the box, with none where they meet: the connections of one device.
    let pairs = |b: usize, poles: &[usize]| {
        let named = poles.iter().filter_map(|h| feet.iter().find(|f| f.0 == *h)).filter_map(|(_, (at, foot, k))| {
            let trip = d.groups[b].pins.iter().find(|p| (p.at[1 - k] - at[1 - k]).abs() <= ON_AXIS && conducts(&d.wiring, p))?;
            let (own, other) = (digit(*at)?, digit(trip.at)?);
            Some(own.1.min(other.1) % 2 == 1 && own.1.abs_diff(other.1) == 1 && digit(*foot).is_none_or(|n| n.0 == own.0))
        }).collect::<Vec<bool>>();
        named.len() >= 2 && named.iter().all(|n| *n)
    };
    joined.retain(|(b, poles)| pairs(*b, poles) || poles.iter().chain([b]).filter_map(near).collect::<HashSet<_>>().len() <= 1);
    for (b, poles) in joined {
        for h in poles {
            let Group { frame, paths, pins, .. } = d.groups[h].clone();
            (d.groups[h].paths, d.groups[h].pins) = (Vec::new(), Vec::new());
            let to = &mut d.groups[b];
            to.paths.extend(paths);
            to.pins.extend(pins);
            to.frame = [to.frame[0].min(frame[0]), to.frame[1].min(frame[1]), to.frame[2].max(frame[2]), to.frame[3].max(frame[3])];
        }
    }
}

/// From the trip of a breaker for residual current, a square with nothing else at it, to the core around its conductors: a
/// half circle inside the breaker.
fn is_core(page: &Page, groups: &[Group], trip: (usize, Point), core: (usize, Point)) -> bool {
    let (small, breaker) = (&groups[trip.0], &groups[core.0]);
    let (f, p) = (breaker.frame, core.1);
    let on_side = |r: Rect| (0..2).any(|k| ((trip.1[k] - r[k]).abs() <= TOUCH || (trip.1[k] - r[k + 2]).abs() <= TOUCH) && (r[1 - k]..=r[3 - k]).contains(&trip.1[1 - k]));
    let round = |s: &Segment| matches!(s, Segment::Arc { c, r, .. } if CORE.contains(r) && (0..2).any(|k| (p[1 - k] - c[1 - k]).abs() <= TOUCH && ((p[k] - c[k]).abs() - r).abs() <= TOUCH));
    small.pins.len() == 1
        && small.paths.iter().filter_map(|i| square(&page.paths[*i])).any(on_side)
        && breaker.pins.len() > 4
        && (0..2).all(|k| p[k] > f[k] + TOUCH && p[k] < f[k + 2] - TOUCH)
        && breaker.paths.iter().any(|i| page.paths[*i].segments.iter().any(round))
}

/// The dashed line from one coil to the other of the same valve, through the middle of the sign of a valve. Each coil has its
/// connections on both sides of it.
fn is_valve(page: &Page, groups: &[Group], wires: &[&Wire], a: (usize, Point), b: (usize, Point)) -> bool {
    let Some(k) = (0..2).find(|k| wires.iter().all(|l| (l.a[1 - k] - a.1[1 - k]).abs() <= TOUCH && (l.b[1 - k] - a.1[1 - k]).abs() <= TOUCH)) else { return false };
    let coil = |(g, at): (usize, Point)| {
        let others: Vec<Point> = groups[g].pins.iter().map(|p| p.at).filter(|p| dist(*p, at) > TOUCH).collect();
        matches!(others[..], [p, q] if (p[k] - q[k]).abs() <= TOUCH && (p[1 - k] - at[1 - k]) * (q[1 - k] - at[1 - k]) < 0.0)
    };
    let (from, to) = (a.1[k].min(b.1[k]), a.1[k].max(b.1[k]));
    let sign = |p: &Path| {
        let lines: Vec<Stretch> = p.segments.iter().filter_map(is_line).collect();
        let slanted: Vec<Stretch> = lines.iter().copied().filter(|l| axis(*l).is_none()).collect();
        let ([l, m], 4, 4) = (&slanted[..], lines.len(), p.segments.len()) else { return false };
        let middle = |l: &Stretch| [(l.0[0] + l.1[0]) / 2.0, (l.0[1] + l.1[1]) / 2.0];
        let c = middle(l);
        dist(c, middle(m)) <= TOUCH && (c[1 - k] - a.1[1 - k]).abs() <= TOUCH && from < c[k] && c[k] < to
    };
    wires.iter().all(|l| l.dashed) && coil(a) && coil(b) && page.paths.iter().any(sign)
}

fn leave(w: &mut Wiring, net: usize) {
    w.nets[net].real = false;
    for k in w.nets[net].wires.clone() {
        w.wires[k].graphic = true;
    }
}

/// The breaker that a net couples with its drive by hand: a line from the square of the drive, through its middle and open
/// right behind it, with lines from it to one side of the breaker, which has its connections elsewhere. It would be a
/// connection of the breaker otherwise.
fn trips_of(w: &Wiring, groups: &[Group], squares: &[Rect], n: usize) -> Option<usize> {
    let wires: Vec<&Wire> = w.nets[n].wires.iter().map(|k| &w.wires[*k]).collect();
    if wires.iter().any(|l| l.number.is_some()) || wires.iter().map(|l| dist(l.a, l.b)).sum::<f64>() > TRIPS {
        return None;
    }
    let at: Vec<(usize, Point)> = groups.iter().enumerate().flat_map(|(g, o)| o.pins.iter().filter(|p| p.wire.is_some_and(|k| w.net_of[k] == n)).map(move |p| (g, p.at))).collect();
    let (g, first) = *at.first()?;
    if at.iter().any(|p| p.0 != g) || groups[g].pins.len() < at.len() + 2 {
        return None;
    }
    let coupled = |r: &Rect| (0..2).any(|k| {
        let middle = (r[1 - k] + r[3 - k]) / 2.0;
        let on = |p: Point| (p[1 - k] - middle).abs() <= TOUCH;
        // Along the line, or from it straight to the side of the breaker.
        let fits = |l: &&Wire| on(l.a) && on(l.b) || (l.a[k] - l.b[k]).abs() <= SKEW && (on(l.a) || on(l.b)) && at.iter().any(|(_, p)| dist(*p, l.a).min(dist(*p, l.b)) <= TOUCH);
        let ends: Vec<f64> = wires.iter().flat_map(|l| [l.a, l.b]).map(|p| p[k]).collect();
        let (low, high) = (ends.iter().copied().fold(f64::MAX, f64::min), ends.iter().copied().fold(f64::MIN, f64::max));
        let before = (0.0..=COUPLING).contains(&(r[k] - low)) && at.iter().all(|(_, p)| p[k] > r[k + 2]);
        let behind = (0.0..=COUPLING).contains(&(high - r[k + 2])) && at.iter().all(|(_, p)| p[k] < r[k]);
        at.iter().all(|(_, p)| (p[1 - k] - first[1 - k]).abs() <= ON_AXIS && !on(*p)) && wires.iter().all(fits) && (before || behind)
    });
    squares.iter().any(coupled).then_some(g)
}

/// The square of a drive by hand, drawn in one path.
fn square(p: &Path) -> Option<Rect> {
    let r = p.bounds()?;
    let closed = match &p.segments[..] {
        [Segment::Rect(..)] => true,
        [a, b, c, d] => {
            let sides: Vec<_> = [a, b, c, d].into_iter().filter_map(is_line).collect();
            let level = |s: &(Point, Point)| (s.0[0] - s.1[0]).abs() <= SKEW || (s.0[1] - s.1[1]).abs() <= SKEW;
            sides.len() == 4 && sides.iter().all(level) && (0..4).all(|k| dist(sides[k].1, sides[(k + 1) % 4].0) <= TOUCH)
        }
        _ => false,
    };
    (closed && DRIVE.contains(&(r[2] - r[0])) && DRIVE.contains(&(r[3] - r[1]))).then_some(r)
}

/// The wire `axis` goes from the handle, all there is of its net besides, through the middle of a square towards the way
/// between two connections of a symbol, and a dash of this symbol goes on in line with it.
fn is_drive(page: &Page, w: &Wiring, groups: &[Group], squares: &[Rect], axis: usize, net: &[usize]) -> bool {
    let Wire { a, b, .. } = &w.wires[axis];
    // Along the axis and across it.
    let Some(k) = (0..2).find(|k| (a[1 - k] - b[1 - k]).abs() <= SKEW) else { return false };
    let at = a[1 - k];
    let from = |outer: &Point, inner: &Point| {
        let way = (inner[k] - outer[k]).signum();
        let ahead = |v: f64| (v - inner[k]) * way;
        let handle = |n: &usize| *n == axis || {
            let l = &w.wires[*n];
            (l.a[k] - l.b[k]).abs() <= SKEW && dist(l.a, l.b) <= *DRIVE.end() && (dist(l.a, *outer) <= TOUCH || dist(l.b, *outer) <= TOUCH)
        };
        let through = |r: &Rect| {
            let (low, high) = (outer[k].min(inner[k]), outer[k].max(inner[k]));
            low < r[k] - TOUCH && r[k + 2] + TOUCH < high && ((r[1 - k] + r[3 - k]) / 2.0 - at).abs() <= TOUCH
        };
        let leads_to = |g: &Group| {
            let across = |p: &Pin, q: &Pin| (p.at[k] - q.at[k]).abs() <= ON_AXIS && ahead(p.at[k]) > 0.0 && (p.at[1 - k] - at) * (q.at[1 - k] - at) < 0.0;
            let contact = |end: f64| g.pins.iter().enumerate().any(|(i, p)| g.pins[i + 1..].iter().any(|q| across(p, q) && ahead(end) <= ahead(p.at[k]) + ON_AXIS));
            let dash = |s: &Segment| is_line(s).is_some_and(|(p, q)| {
                let (near, end) = if ahead(p[k]) < ahead(q[k]) { (p[k], q[k]) } else { (q[k], p[k]) };
                (p[1 - k] - at).abs() <= ON_AXIS && (q[1 - k] - at).abs() <= ON_AXIS && (0.0..=COUPLING).contains(&ahead(near)) && contact(end)
            });
            !(g.frame[k]..=g.frame[k + 2]).contains(&outer[k]) && g.paths.iter().filter_map(|p| page.paths.get(*p)).flat_map(|p| &p.segments).any(dash)
        };
        net.iter().all(handle) && squares.iter().any(through) && groups.iter().any(leads_to)
    };
    from(a, b) || from(b, a)
}

/// The line that couples the poles of a device or leads to its button is no conductor: where it ends beside the way through
/// a contact, between its two connections, there is none. The button at its other end is no symbol of its own then.
pub fn uncouple(d: &mut Drawing, plan: &mut Plan, tags: &mut BTreeMap<usize, Tagged>) {
    let w = &d.wiring;
    let mut linkages: HashSet<usize> = HashSet::new();
    for (g, group) in d.groups.iter_mut().enumerate().filter(|g| plan.symbols[g.0]) {
        let side = beside(w, &group.pins, tags.get(&g).map_or(&[][..], |t| &t.names[..]));
        if side.is_empty() {
            continue;
        }
        linkages.extend(side.iter().filter_map(|i| group.pins[*i].wire).map(|k| w.net_of[k]));
        // What is left keeps its order.
        let stays: Vec<Option<usize>> = (0..group.pins.len()).map(|i| (!side.contains(&i)).then(|| i - side.iter().filter(|s| **s < i).count())).collect();
        let mut k = 0usize..;
        group.pins.retain(|_| k.next().is_some_and(|i| stays[i].is_some()));
        if let Some(t) = tags.get_mut(&g) {
            let mut k = 0usize..;
            t.names.retain(|_| k.next().is_some_and(|i| stays.get(i).is_some_and(Option::is_some)));
            t.unclear = std::mem::take(&mut t.unclear).into_iter().filter_map(|(i, n)| Some((stays.get(i).copied()??, n))).collect();
            t.second = std::mem::take(&mut t.second).into_iter().filter_map(|(i, n)| Some((stays.get(i).copied()??, n))).collect();
        }
    }
    let wired: HashSet<String> = tags.iter().filter(|(g, t)| !t.tag.is_empty() && plan.symbols[**g] && d.groups[**g].pins.iter().any(|p| conducts(w, p))).map(|t| t.1.tag.clone()).collect();
    for (g, group) in d.groups.iter().enumerate().filter(|g| !g.1.pins.is_empty()) {
        let at_linkage = |p: &Pin| !conducts(w, p) && p.wire.is_some_and(|k| linkages.contains(&w.net_of[k]));
        let button = tags.get(&g).is_some_and(|t| wired.contains(&t.tag) && t.names.iter().all(String::is_empty));
        if plan.symbols[g] && button && group.pins.iter().all(at_linkage) {
            plan.symbols[g] = false;
            tags.remove(&g);
        }
    }
}

/// The ring at which a conductor ends at the dashed outline of a device shows the connection of the device: it is no symbol
/// of its own, unless it has a name or a tag of its own, as a terminal there. An outline without a tag at which conductors
/// end in dots only is none: a place may be drawn so.
pub fn leave_rings(page: &Page, d: &Drawing, plan: &mut Plan, tags: &mut BTreeMap<usize, Tagged>) {
    let dashed = |g: &Group| matches!(g.paths[..], [i] if is_dashed_outline(&page.paths[i]));
    let devices: Vec<(&str, &Group)> = d.groups.iter().enumerate().filter(|(g, o)| plan.symbols[*g] && !o.pins.is_empty() && dashed(o)).filter_map(|(g, o)| Some((tags.get(&g).map(|t| &t.tag[..]).filter(|t| !t.is_empty())?, o))).collect();
    let bare = |t: &Tagged, tag: &str| (t.tag.is_empty() || t.tag == tag) && t.number.is_empty() && !t.labelled && t.names.iter().all(String::is_empty);
    let rings: Vec<usize> = d.groups.iter().enumerate().filter(|(g, o)| plan.symbols[*g] && !o.mark && !dashed(o)).filter_map(|(g, o)| {
        let [p] = &o.pins[..] else { return None };
        let at = |q: &Pin| q.wire.is_some() && q.wire == p.wire && dist(q.at, p.at) <= ON_AXIS;
        let same = devices.iter().any(|(tag, device)| device.pins.iter().any(at) && tags.get(&g).is_none_or(|t| bare(t, tag)));
        (same && terminals::is_circle(page, o)).then_some(g)
    }).collect();
    let dots = |g: usize, o: &Group| dashed(o) && !o.pins.is_empty() && tags.get(&g).is_none_or(|t| t.tag.is_empty()) && at_dots(&d.wiring, page, &o.paths, o.frame).len() == o.pins.len();
    let places: Vec<usize> = d.groups.iter().enumerate().filter(|(g, o)| plan.symbols[*g] && dots(*g, o)).map(|g| g.0).collect();
    for g in rings.into_iter().chain(places) {
        plan.symbols[g] = false;
        tags.remove(&g);
    }
}

fn conducts(w: &Wiring, p: &Pin) -> bool {
    p.wire.is_some_and(|k| w.nets[w.net_of[k]].real)
}

/// The connections without a name of a symbol in the way of one conductor at which a line that is none comes from the side.
/// Nothing when one of the others may be a connection.
fn beside(w: &Wiring, pins: &[Pin], names: &[String]) -> Vec<usize> {
    let (through, side): (Vec<usize>, Vec<usize>) = (0..pins.len()).partition(|i| conducts(w, &pins[*i]));
    let [a, b] = through[..] else { return Vec::new() };
    let (a, b) = (pins[a].at, pins[b].at);
    let Some(k) = (0..2).find(|k| (a[1 - k] - b[1 - k]).abs() <= ON_AXIS) else { return Vec::new() };
    let (from, to) = (a[k].min(b[k]) + ON_AXIS, a[k].max(b[k]) - ON_AXIS);
    let from_side = |i: &usize| {
        let across = pins[*i].wire.is_some_and(|n| (w.wires[n].a[k] - w.wires[n].b[k]).abs() <= SKEW);
        across && from < pins[*i].at[k] && pins[*i].at[k] < to && names.get(*i).is_none_or(|n| n.is_empty())
    };
    if side.iter().all(from_side) { side } else { Vec::new() }
}

#[cfg(test)]
mod tests;
