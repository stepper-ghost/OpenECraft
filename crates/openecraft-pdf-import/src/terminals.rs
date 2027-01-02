//! Tells terminals, whose connections are all one potential, and the connections of overviews that show
//! devices without conductors.

use std::collections::{BTreeMap, BTreeSet};

use crate::labels::from_line;
use crate::page::{dist, union, Page, Path, Point, Rect, Segment};
use crate::symbols::{only_line, Drawing, Group, Pin, Stretch};
use crate::tags::is_strip;
use crate::wires::{rectangle, Union, Wiring, TOUCH};

/// The screw of a terminal: the radius of its circle, the length of its slot in radii, and how far the slot and the
/// conductor are off its middle, in radii.
const SCREW: std::ops::RangeInclusive<f64> = 0.5..=2.5;
const SLOT: std::ops::RangeInclusive<f64> = 0.6..=1.9;
const SCREW_OFF: f64 = 0.25;

/// A line drawn dash by dash: how many dashes at least, the longest of them and the widest gap.
const DASHES: usize = 5;
const DASH: f64 = 4.0;
const DASH_GAP: f64 = 2.0;

/// Largest radius of a terminal, and how exact its parts are.
const RADIUS: f64 = 1.0;
/// The least radius of one, smaller ones are dots.
const LEAST: f64 = 0.4;
/// Half the side of a terminal drawn as a square.
const SQUARE: f64 = 1.5;
const EDGE: f64 = 0.1;
const AXIS: f64 = 0.01;
/// Files round the radius of a circle.
const ROUNDED: f64 = 0.01;
const RING: f64 = 0.05;
const BEFORE: f64 = 0.35;
const MIDDLE: f64 = 0.15;
/// How far the circle of a connection is from the edge of its device.
const ON_SIDE: f64 = 0.3;
/// The half circle of a socket: how wide it is, and how much its depth differs from half of that.
const SOCKET: std::ops::RangeInclusive<f64> = 1.0..=4.0;
const SOCKET_DEPTH: f64 = 0.15;
/// The bar of a plug: how long it is at most, how much longer than wide at least, and how far before its socket it ends.
const BAR: f64 = 4.0;
const BAR_RATIO: f64 = 1.2;
const BAR_GAP: f64 = 0.5;
/// The longest line from a contact of a plug to its connection.
const LEAD: f64 = 5.002;
/// A connection without a conductor: a short line with a circle at its end.
const MARK: std::ops::RangeInclusive<f64> = 1.5..=5.0;
const MARK_RADIUS: f64 = 1.5;
const MARK_TOUCH: f64 = 0.15;
const MARKS: usize = 2;

type Line = (Point, Point);
/// Its middle and radius.
type Circle = (Point, f64);

/// A circle made of arcs or curves whose ends are all as far from their middle.
fn ring(segments: &[Segment]) -> Option<(Point, f64)> {
    if segments.len() < 2 || !segments.iter().all(|s| matches!(s, Segment::Arc { .. } | Segment::Bezier(_))) {
        return None;
    }
    let ends: Vec<Point> = segments.iter().filter_map(Segment::ends).flat_map(|(a, b)| [a, b]).collect();
    // The ends may lie on one side of the circle.
    let b = segments.iter().map(Segment::bounds).reduce(union)?;
    let c = [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0];
    let r = ends.iter().map(|p| dist(*p, c)).sum::<f64>() / ends.len() as f64;
    (r > 0.0 && ends.iter().all(|p| (dist(*p, c) - r).abs() <= RING)).then_some((c, r))
}

/// The middle and half the side of a small square; conductors end in the middle of its sides.
fn square(segments: &[Segment]) -> Option<Circle> {
    let b = segments.iter().map(Segment::bounds).reduce(union)?;
    let (w, h) = (b[2] - b[0], b[3] - b[1]);
    let sides = match segments {
        [Segment::Rect(..)] => true,
        [a, .., d] => segments.len() == 4 && segments.iter().all(|s| matches!(s, Segment::Line(a, b) if axis(&(*a, *b)).is_some() && dist(*a, *b) > EDGE)) && a.ends()?.0 == d.ends()?.1,
        _ => false,
    };
    (sides && w > 0.0 && w <= 2.0 * SQUARE && (w - h).abs() <= EDGE).then_some(([(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0], w / 2.0))
}

/// The middle and the radius or half the side of what a terminal is drawn as: a small ring or square alone in its path.
pub fn mark(p: &Path) -> Option<Circle> {
    let found = match p.segments[..] {
        _ if p.fill.is_some() || p.stroke.is_none() => None,
        [Segment::Circle { c, r }] => Some((c, r)),
        _ => ring(&p.segments).or_else(|| square(&p.segments)),
    };
    found.filter(|c| (LEAST..=SQUARE).contains(&c.1))
}

/// The line leads from the side of one mark to that of another one as large, in the row of their middles.
pub fn joins_marks((a, b): Line, from: Circle, to: Circle) -> bool {
    let at = |p: Point, c: Circle, other: Circle| {
        let way = [(other.0[0] - c.0[0]).signum(), (other.0[1] - c.0[1]).signum()];
        axis(&(a, b)).is_some_and(|k| (p[1 - k] - c.0[1 - k]).abs() <= EDGE && (p[k] - c.0[k] - way[k] * c.1).abs() <= EDGE)
    };
    (from.1 - to.1).abs() <= RING && (at(a, from, to) && at(b, to, from) || at(b, from, to) && at(a, to, from))
}

/// A row of terminals joined by lines may be drawn in pieces, each a symbol of its own. Where the line of one leads on to the
/// first terminal of the next one both have a connection.
pub fn rows_in_pieces(page: &Page, d: &Drawing) -> Vec<(usize, Pin)> {
    let all: Vec<(usize, Circle)> = d.groups.iter().enumerate().flat_map(|(g, o)| o.paths.iter().filter_map(move |i| Some((g, mark(&page.paths[*i])?)))).collect();
    let mut row: Vec<usize> = vec![0; d.groups.len()];
    all.iter().for_each(|m| row[m.0] += 1);
    let mut out = Vec::new();
    for g in (0..d.groups.len()).filter(|g| row[*g] > 1 && is_circle(page, &d.groups[*g])) {
        let own: Vec<Circle> = all.iter().filter(|m| m.0 == g).map(|m| m.1).collect();
        for l in d.groups[g].paths.iter().map(|i| &page.paths[*i]).filter(|p| p.stroke.as_ref().is_some_and(|s| s.dash.is_empty())).filter_map(only_line) {
            let next = |m: &&(usize, Circle)| m.0 != g && own.iter().any(|o| joins_marks(l, *o, m.1)) && is_circle(page, &d.groups[m.0]);
            // What leads past others on its way may only show what belongs together.
            if all.iter().any(|m| from_line(m.1.0, l.0, l.1) <= EDGE) {
                continue;
            }
            for (o, c) in all.iter().filter(next) {
                let at = if (dist(l.0, c.0) - c.1).abs() <= EDGE { l.0 } else { l.1 };
                out.extend([g, *o].map(|g| (g, Pin { at, wire: None, dir: None })));
            }
        }
    }
    out
}

/// Dashed lines through the middles of terminals whose conductors lead across them: they show what belongs together and
/// are no conductors. One through terminals that nothing else leads to is a conductor with these on it, and so is one from
/// the end of a conductor to that of another.
pub fn dashed_over(page: &Page) -> BTreeSet<usize> {
    let dashed = |p: &Path| p.stroke.as_ref().is_some_and(|s| !s.dash.is_empty());
    let marks: Vec<Circle> = page.paths.iter().filter_map(mark).collect();
    if marks.is_empty() {
        return BTreeSet::new();
    }
    let mut long: Vec<(Vec<usize>, Line)> = page.paths.iter().enumerate().filter(|p| dashed(p.1)).filter_map(|(i, p)| Some((vec![i], only_line(p).filter(|l| axis(l).is_some())?))).collect();
    // Dash by dash only where one of them lies in the ring: two lines that end at its sides are two conductors.
    let inside = |d: &Line| marks.iter().any(|c| from_line(c.0, d.0, d.1) < c.1 - EDGE);
    long.extend(dash_by_dash(page).into_iter().filter(|(_, _, dashes)| dashes.iter().any(inside)).map(|(ids, l, _)| (ids, l)));
    let solid: Vec<(usize, Line)> = page.paths.iter().enumerate().filter(|p| p.1.stroke.is_some() && !dashed(p.1)).filter_map(|(i, p)| Some((i, only_line(p)?))).collect();
    let across = |l: &Line, c: &Circle| solid.iter().any(|(_, s)| axis(s).is_some() && axis(s) != axis(l) && [s.0, s.1].iter().any(|p| (dist(*p, c.0) - c.1).abs() <= EDGE));
    long.into_iter()
        .filter(|(_, l)| marks.iter().any(|c| from_line(c.0, l.0, l.1) <= EDGE && [l.0, l.1].iter().all(|p| dist(*p, c.0) > c.1 + EDGE) && across(l, c)))
        .filter(|(own, l)| ![l.0, l.1].iter().all(|p| solid.iter().any(|(i, s)| !own.contains(i) && [s.0, s.1].iter().any(|q| dist(*p, *q) <= EDGE))))
        .flat_map(|l| l.0)
        .collect()
}

/// Lines drawn dash by dash, each dash a path of its own: the paths, the line over all of them and the dashes.
fn dash_by_dash(page: &Page) -> Vec<(Vec<usize>, Line, Vec<Line>)> {
    let mut rows: BTreeMap<_, Vec<(f64, f64, usize, Line)>> = BTreeMap::new();
    for (i, p) in page.paths.iter().enumerate() {
        let Some((l, s)) = only_line(p).zip(p.stroke.as_ref().filter(|s| s.dash.is_empty())) else { continue };
        if let Some(k) = axis(&l).filter(|_| dist(l.0, l.1) <= DASH) {
            let l = if l.0[k] <= l.1[k] { l } else { (l.1, l.0) };
            rows.entry((k, (l.0[1 - k] / AXIS).round() as i64, (s.width * 100.0).round() as i64, s.color)).or_default().push((l.0[k], l.1[k], i, l));
        }
    }
    let mut out = Vec::new();
    for mut row in rows.into_values() {
        row.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut from = 0;
        for to in 1..=row.len() {
            // The first and the last one may be cut off.
            let length = |k: usize| row[k].1 - row[k].0;
            let gap = |k: usize| row[k].0 - row[k - 1].1;
            let whole = if from + 1 < to { from + 1 } else { from };
            let goes_on = to < row.len() && (TOUCH..=DASH_GAP).contains(&gap(to)) && (to == from + 1 || (gap(to) - gap(from + 1)).abs() <= EDGE && (length(to - 1) - length(whole)).abs() <= EDGE && length(to) <= length(whole) + EDGE);
            if !goes_on {
                if to - from >= DASHES {
                    let part = &row[from..to];
                    out.push((part.iter().map(|d| d.2).collect(), (part[0].3 .0, part[part.len() - 1].3 .1), part.iter().map(|d| d.3).collect()));
                }
                from = to;
            }
        }
    }
    out
}

fn box_of(a: Point, b: Point) -> Rect {
    [a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1])]
}

/// The row lies in a side of a box: these are the connections of a device, and the lines between them its outline. Busbars
/// drawn as a closed rectangle have the dot of a conductor on them.
fn in_box_edge(page: &Page, row: &[Circle]) -> bool {
    let k = usize::from((row[0].0[0] - row[1].0[0]).abs() <= EDGE);
    let (at, low, high) = (row[0].0[1 - k], row.iter().map(|c| c.0[k]).fold(f64::MAX, f64::min), row.iter().map(|c| c.0[k]).fold(f64::MIN, f64::max));
    let lines: Vec<Line> = page.paths.iter().filter(|p| p.stroke.as_ref().is_some_and(|s| s.dash.is_empty())).filter_map(only_line).collect();
    let from = |p: Point| lines.iter().filter_map(move |l| if dist(l.0, p) <= EDGE { Some(l.1) } else { (dist(l.1, p) <= EDGE).then_some(l.0) });
    let corner = |p: f64, q: f64| if k == 0 { [p, q] } else { [q, p] };
    // The line from the outer ring to a corner, and where the side leads from there.
    let sides = |end: f64, out: f64| {
        let r = row[0].1;
        from(corner(end + out * r, at)).filter(|c| (c[1 - k] - at).abs() <= EDGE && (c[k] - end) * out > r + EDGE).flat_map(|c| from(c).filter(move |f| (f[k] - c[k]).abs() <= EDGE && (f[1 - k] - at).abs() > EDGE)).collect::<Vec<Point>>()
    };
    let (left, right) = (sides(low, -1.0), sides(high, 1.0));
    let dot = |r: Rect| page.paths.iter().filter(|p| crate::wires::is_dot(p)).filter_map(Path::bounds).map(crate::tags::middle).any(|c| (0..2).any(|k| ((c[k] - r[k]).abs() <= EDGE || (c[k] - r[k + 2]).abs() <= EDGE) && (r[1 - k] - EDGE..=r[3 - k] + EDGE).contains(&c[1 - k])));
    left.iter().any(|l| right.iter().any(|r| (l[1 - k] - r[1 - k]).abs() <= EDGE && from(*l).any(|p| dist(p, *r) <= EDGE) && !dot(box_of(*l, corner(r[k], at)))))
}

/// The symbols drawn as the terminals `strips` to which a jumper leads from one of these, one after the other. Without a
/// tag of their own they are terminals all the same, and what ends at them is one potential.
pub fn jumpered(page: &Page, d: &Drawing, strips: Vec<usize>, free: &[usize]) -> BTreeSet<usize> {
    // Those that follow each other in the drawing may be one symbol with the line between them.
    let drawn = |g: usize| -> Vec<Circle> { Some(g).filter(|g| is_circle(page, &d.groups[*g])).map(|g| d.groups[g].paths.iter().filter_map(|i| mark(&page.paths[*i])).collect()).unwrap_or_default() };
    // The pieces of one row have a connection at one place, see `rows_in_pieces`.
    let loose: Vec<(usize, Point)> = d.groups.iter().enumerate().flat_map(|(g, o)| o.pins.iter().filter(|p| p.wire.is_none()).map(move |p| (g, p.at))).collect();
    let met = |g: usize, c: Circle| loose.iter().any(|(k, at)| *k == g && loose.iter().any(|(o, p)| *o != g && p == at && d.groups[*o].paths.iter().any(|i| mark(&page.paths[*i]) == Some(c))));
    let mut others: Vec<(usize, Vec<Circle>)> = free.iter().map(|g| (*g, drawn(*g))).filter(|o| !o.1.is_empty()).collect();
    let mut open: Vec<Circle> = strips.into_iter().flat_map(drawn).collect();
    let mut found = BTreeSet::new();
    while let Some(c) = open.pop().filter(|_| !others.is_empty()) {
        others.retain(|(g, all)| {
            let joined = d.wiring.wires.iter().any(|w| !w.graphic && all.iter().any(|o| joins_marks((w.a, w.b), c, *o))) || met(*g, c);
            if joined {
                found.insert(*g);
                open.extend(all);
            }
            !joined
        });
    }
    found
}

/// The axis along which a line runs: 0 level, 1 upright.
fn axis(l: &Line) -> Option<usize> {
    (0..2).find(|k| (l.0[1 - k] - l.1[1 - k]).abs() <= AXIS)
}

/// The line lies on another one, longer than itself.
fn covered(l: &Line, by: &Line) -> bool {
    let Some(k) = axis(l).filter(|k| axis(by) == Some(*k)) else { return false };
    (l.0[1 - k] - by.0[1 - k]).abs() <= AXIS && by.0[k].min(by.1[k]) - AXIS <= l.0[k].min(l.1[k]) && l.0[k].max(l.1[k]) <= by.0[k].max(by.1[k]) + AXIS && dist(by.0, by.1) > dist(l.0, l.1) + AXIS
}

/// The symbol is a terminal: nothing but circles of one small size and upright or level lines from
/// their edges, all of it joined, with the connections at the circles or the lines. With two
/// connections it may be where a device is connected; then only a tag of a terminal or plug says so, or `leads_through`.
pub fn is_terminal(page: &Page, g: &Group, tag: &str) -> bool {
    let boxed = || g.paths.iter().any(|i| square(&page.paths[*i].segments).is_some());
    g.pins.len() >= 2 && (is_strip(tag) || g.pins.len() > 2 && !boxed()) && is_circle(page, g)
}

/// The connections of a terminal where a dashed line ends in the middle of its circle, across the conductor that leads
/// through it. Such a line shows which terminals belong together: with it, all their conductors would be one.
pub fn dashes_across(page: &Page, g: &Group, w: &Wiring) -> Vec<usize> {
    let Some((circles, _)) = parts(page, g) else { return Vec::new() };
    let way = |i: usize| g.pins[i].wire.and_then(|k| axis(&(w.wires[k].a, w.wires[k].b)));
    (0..g.pins.len())
        .filter(|i| {
            let (at, Some(k)) = (g.pins[*i].at, way(*i)) else { return false };
            let others: Vec<Point> = (0..g.pins.len()).filter(|j| j != i && way(*j) == Some(1 - k)).map(|j| g.pins[j].at).collect();
            // Connections on both sides of it, in one row with the middle.
            let through = [-1.0, 1.0].iter().all(|s| others.iter().any(|p| (p[k] - at[k]).abs() <= MIDDLE && (p[1 - k] - at[1 - k]) * s > MIDDLE));
            through && g.pins[*i].wire.is_some_and(|k| w.wires[k].dashed) && circles.iter().any(|c| dist(c.0, at) <= MIDDLE)
        })
        .collect()
}

/// A conductor ends at a terminal of a strip whose other side is not connected. `number`: what is written beside it; the
/// address of a card is no terminal, nor is a circle on the edge of a box, which inverts an input.
pub fn ends_at(page: &Page, g: &Group, tag: &str, number: &str) -> bool {
    g.pins.len() == 1 && is_strip(tag) && !is_address(number) && is_circle(page, g) && !on_edge(page, g)
}

/// The connection of a device at the edge `r` of its box: a circle on the edge, and one line from it to the outside, where
/// the conductor ends.
pub fn on_side_of(page: &Page, g: &Group, r: Rect) -> bool {
    let ([pin], Some((circles, free))) = (&g.pins[..], parts(page, g)) else { return false };
    let ([(c, _)], [(end, start)]) = (&circles[..], &free[..]) else { return false };
    let Some(k) = axis(&(*end, *start)) else { return false };
    let side = if end[k] < start[k] { r[k] } else { r[k + 2] };
    from_line(pin.at, *end, *start) <= BEFORE && (c[k] - side).abs() <= ON_SIDE && r[1 - k] < c[1 - k] && c[1 - k] < r[3 - k]
}

/// The connection of a terminal across from its only conductor: the end of its other line, in one row with the circles
/// and the first one, where nothing else is.
pub fn free_side(page: &Page, d: &Drawing, g: &Group) -> Option<Point> {
    let [pin] = &g.pins[..] else { return None };
    let (circles, free) = parts(page, g)?;
    let (own, (end, start)) = match free[..] {
        [one, other] => match [one, other].map(|(e, o)| from_line(pin.at, e, o) <= BEFORE) {
            [true, false] => (one, other),
            [false, true] => (other, one),
            _ => return None,
        },
        // Its conductor ends at the circle, opposite to the only line. The connection of a device, drawn alike, has its
        // conductor at the line.
        [line] => {
            let ([(c, r)], Some(k)) = (&circles[..], axis(&line)) else { return None };
            let mut rim = *c;
            rim[k] -= r * (line.0[k] - c[k]).signum();
            if dist(pin.at, rim) > MIDDLE {
                return None;
            }
            ((rim, *c), line)
        }
        _ => return None,
    };
    let k = axis(&(end, start)).filter(|k| axis(&own) == Some(*k))?;
    let row = |p: Point| (p[1 - k] - end[1 - k]).abs() <= EDGE;
    let opposite = (end[k] - start[k]) * (own.0[k] - own.1[k]) < 0.0;
    if !opposite || !row(own.0) || !circles.iter().all(|c| row(c.0)) {
        return None;
    }
    unused(page, d, g, end).then_some(end)
}

/// The connections of a terminal with conductors at its other lines: the free ends of those without one, where nothing
/// else is.
pub fn free_stubs(page: &Page, d: &Drawing, g: &Group) -> Vec<Point> {
    let Some((_, free)) = parts(page, g) else { return Vec::new() };
    let mut out: Vec<Point> = Vec::new();
    for (end, start) in free {
        let taken = g.pins.iter().any(|p| from_line(p.at, end, start) <= BEFORE) || out.iter().any(|p| dist(*p, end) <= BEFORE);
        if !taken && dist(end, start) <= LEAD && unused(page, d, g, end) {
            out.push(end);
        }
    }
    out
}

/// No conductor, no connection and no line of anything else is at the end of a line of the symbol.
fn unused(page: &Page, d: &Drawing, g: &Group, end: Point) -> bool {
    let crossed = |s: &Segment| match *s {
        Segment::Line(a, b) => from_line(end, a, b) <= MIDDLE,
        Segment::Rect(a, b) => {
            let c = [a, [b[0], a[1]], b, [a[0], b[1]]];
            (0..4).any(|k| from_line(end, c[k], c[(k + 1) % 4]) <= MIDDLE)
        }
        _ => {
            let b = s.bounds();
            (0..2).all(|k| b[k] - MIDDLE <= end[k] && end[k] <= b[k + 2] + MIDDLE)
        }
    };
    let drawn = || page.paths.iter().enumerate().filter(|(i, p)| p.stroke.is_some() && !g.paths.contains(i)).flat_map(|(_, p)| &p.segments).any(crossed);
    let wired = d.wiring.wires.iter().any(|w| from_line(end, w.a, w.b) <= BEFORE) || d.groups.iter().flat_map(|g| &g.pins).any(|p| dist(p.at, end) <= BEFORE);
    !wired && !drawn()
}

/// `I0.2`, `Q4.0`.
fn is_address(s: &str) -> bool {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let rest = s.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    (1..=2).contains(&(s.len() - rest.len())) && rest.split_once('.').is_some_and(|(byte, bit)| digits(byte) && digits(bit))
}

/// A line of something else runs past a circle of the symbol and touches it.
fn on_edge(page: &Page, g: &Group) -> bool {
    let Some((circles, _)) = parts(page, g) else { return false };
    let touches = |a: Point, b: Point| circles.iter().any(|&(c, r)| {
        let d = from_line(c, a, b);
        dist(a, b) >= 2.0 * r && (d - r).abs() <= MIDDLE && dist(c, a) > d + EDGE && dist(c, b) > d + EDGE
    });
    page.paths.iter().enumerate().filter(|(i, _)| !g.paths.contains(i)).flat_map(|(_, p)| &p.segments).any(|s| match *s {
        Segment::Line(a, b) => touches(a, b),
        Segment::Rect(a, b) => {
            let c = [a, [b[0], a[1]], b, [a[0], b[1]]];
            (0..4).any(|k| touches(c[k], c[(k + 1) % 4]))
        }
        _ => false,
    })
}

/// A conductor goes in at one side of the only circle of a symbol and out across from it: whatever its tag, a terminal
/// or a point of connection. The two sides of a device would have circles of their own, a letter in it or names.
pub fn leads_through(page: &Page, g: &Group, names: &[String]) -> bool {
    let [a, b] = &g.pins[..] else { return false };
    let (Some(one), Some(other)) = (a.dir, b.dir) else { return false };
    if one != other.back() || a.wire == b.wire || g.paths.iter().any(|i| square(&page.paths[*i].segments).is_some()) {
        return false;
    }
    let Some((circles, _)) = parts(page, g) else { return false };
    let [(c, r)] = circles[..] else { return false };
    let d = one.vector();
    let ahead = |p: Point| (p[0] - c[0]) * d[0] + (p[1] - c[1]) * d[1];
    let aside = |p: Point| ((p[0] - c[0]) * d[1] - (p[1] - c[1]) * d[0]).abs();
    // One of the conductors may be drawn on to the middle of the circle.
    let (from, to) = (ahead(a.at), -ahead(b.at));
    let beyond = |v: f64| v >= r - EDGE;
    let middle = |v: f64| v.abs() <= MIDDLE;
    let in_line = [a, b].iter().all(|p| aside(p.at) <= EDGE) && (beyond(from) && (beyond(to) || middle(to)) || middle(from) && beyond(to));
    let named: std::collections::BTreeSet<&str> = names.iter().map(|n| n.trim()).filter(|n| !n.is_empty()).collect();
    let letter = || page.texts.iter().filter(|t| !t.text.trim().is_empty()).any(|t| {
        let b = t.bounds();
        dist([(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0], c) <= r
    });
    in_line && named.len() < 2 && is_circle(page, g) && !letter()
}

/// Conductors at both ends of a row of rings that lines join, each ring with a stub to the side: a terminal with several
/// places, whatever its tag. The two rings of a contact have no stubs.
pub fn leads_along(page: &Page, g: &Group, names: &[String]) -> bool {
    let [a, b] = &g.pins[..] else { return false };
    let (Some(one), Some(other)) = (a.dir, b.dir) else { return false };
    if one != other.back() || a.wire == b.wire || g.paths.iter().any(|i| square(&page.paths[*i].segments).is_some()) {
        return false;
    }
    let Some((circles, free)) = parts(page, g).filter(|p| p.0.len() > 1) else { return false };
    let k = usize::from(one.vector()[0].abs() < 0.5);
    let in_row = |p: Point| (p[1 - k] - circles[0].0[1 - k]).abs() <= EDGE;
    let stub = |(c, r): &Circle| free.iter().any(|l| axis(l) == Some(1 - k) && (l.0[k] - c[k]).abs() <= EDGE && dist(l.1, *c) <= r + BEFORE);
    let ends = |p: Point, q: Point| circles.iter().all(|(c, r)| p[k] <= c[k] - r + EDGE && q[k] >= c[k] + r - EDGE);
    let named: BTreeSet<&str> = names.iter().map(|n| n.trim()).filter(|n| !n.is_empty()).collect();
    named.len() < 2 && is_circle(page, g) && in_row(a.at) && in_row(b.at) && circles.iter().all(|c| in_row(c.0) && stub(c)) && (ends(a.at, b.at) || ends(b.at, a.at))
}

/// One conductor is drawn on over the only circle of a symbol, from one of its two connections to the other.
pub fn runs_through(page: &Page, g: &Group, w: &Wiring) -> bool {
    let [a, b] = &g.pins[..] else { return false };
    let (Some(wire), Some(c)) = (a.wire.filter(|k| b.wire == Some(*k)).map(|k| &w.wires[k]), circle(page, g)) else { return false };
    // The connections lie on the wire on both sides of the middle, not at its ends around the circle.
    let sides = (a.at[0] - c[0]) * (b.at[0] - c[0]) + (a.at[1] - c[1]) * (b.at[1] - c[1]);
    sides < 0.0 && [a.at, b.at, c].iter().all(|p| from_line(*p, wire.a, wire.b) <= MIDDLE)
}

/// It is drawn as a terminal, which a connection of a device may be too.
pub fn is_circle(page: &Page, g: &Group) -> bool {
    circle(page, g).is_some()
}

/// Several terminals of a row with the lines from one to the next, one symbol.
pub fn is_row(page: &Page, g: &Group) -> bool {
    g.paths.iter().filter(|i| mark(&page.paths[**i]).is_some()).count() > 1 && is_circle(page, g)
}

/// The middle of the circles of a terminal.
pub fn circle(page: &Page, g: &Group) -> Option<Point> {
    let (circles, free) = parts(page, g)?;
    // On a line, or in its line a little before its end.
    let at_line = |p: Point| free.iter().any(|&(e, o)| {
        let k = usize::from((e[0] - o[0]).abs() <= AXIS);
        from_line(p, e, o) <= EDGE || (p[1 - k] - e[1 - k]).abs() <= AXIS * 10.0 && (0.0..=BEFORE).contains(&((p[k] - o[k]).abs() - (e[k] - o[k]).abs()))
    });
    let n = circles.len() as f64;
    let middle = [circles.iter().map(|c| c.0[0]).sum::<f64>() / n, circles.iter().map(|c| c.0[1]).sum::<f64>() / n];
    g.pins.iter().all(|p| circles.iter().any(|(c, r)| (dist(p.at, *c) - r).abs() <= EDGE || dist(p.at, *c) <= MIDDLE) || at_line(p.at)).then_some(middle)
}

/// The circles of a terminal and its lines, their free ends first. A slanted line through the middle of a circle and beyond
/// it on both sides is the sign of a terminal that can be opened; each has one at most.
fn parts(page: &Page, g: &Group) -> Option<(Vec<Circle>, Vec<Line>)> {
    let (mut circles, mut lines, mut slants) = (Vec::new(), Vec::new(), Vec::new());
    for p in g.paths.iter().map(|i| &page.paths[*i]) {
        if let Some(r) = ring(&p.segments).or_else(|| square(&p.segments)) {
            circles.push(r);
            continue;
        }
        for s in &p.segments {
            match s {
                Segment::Circle { c, r } => circles.push((*c, *r)),
                Segment::Line(a, b) if axis(&(*a, *b)).is_some() => lines.push((*a, *b)),
                Segment::Line(a, b) => slants.push((*a, *b)),
                _ => return None,
            }
        }
    }
    if !slants.is_empty() {
        let across = |(a, b): &Line| circles.iter().position(|c| dist([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0], c.0) <= EDGE && dist(*a, *b) > 2.0 * (c.1 + EDGE));
        let of: BTreeSet<usize> = slants.iter().filter_map(across).collect();
        if of.len() < slants.len() || g.paths.iter().any(|i| square(&page.paths[*i].segments).is_some()) {
            return None;
        }
    }
    let first = circles.first().map(|c| c.1).filter(|r| *r <= SQUARE)?;
    if first > RADIUS + ROUNDED && g.paths.iter().all(|i| square(&page.paths[*i].segments).is_none()) {
        return None;
    }
    let extent = circles.iter().fold((first, first), |e, c| (e.0.min(c.1), e.1.max(c.1)));
    if extent.1 - extent.0 > RING || circles.len() > 1 && in_box_edge(page, &circles) {
        return None;
    }
    let longest: Vec<Line> = lines.iter().filter(|l| !lines.iter().any(|m| covered(l, m))).copied().collect();
    // Some programs end the lines at the outside of the stroke of the circle.
    let pen = g.paths.iter().filter_map(|i| page.paths[*i].stroke.as_ref()).map(|s| s.width).fold(0.0, f64::max);
    let reach = EDGE.max((pen / 2.0 + RING).min(first / 2.0));
    let edge = |p: Point| circles.iter().position(|(c, r)| (dist(p, *c) - r).abs() <= reach);
    let mut same = Union::new(circles.len());
    let mut free = Vec::new();
    // A line from one to the next joins them also where a longer one lies over it.
    for (i, j) in lines.iter().filter_map(|l| Some((edge(l.0)?, edge(l.1)?))) {
        same.join(i, j);
    }
    for &(a, b) in &longest {
        match (edge(a), edge(b)) {
            (Some(_), Some(_)) => {}
            (Some(_), None) => free.push((b, a)),
            (None, Some(_)) => free.push((a, b)),
            (None, None) => return None,
        }
    }
    if (1..circles.len()).any(|i| same.find(i) != same.find(0)) {
        return None;
    }
    Some((circles, free))
}

/// The middle and the radius of a terminal with one ring, and where its leads end.
pub fn leads(page: &Page, g: &Group) -> Option<(Point, f64, Vec<Point>)> {
    let (circles, free) = parts(page, g)?;
    let [(c, r)] = circles[..] else { return None };
    Some((c, r, free.into_iter().map(|l| l.0).collect()))
}

/// A spare terminal still shows both short leads on either side of the ring.
pub fn spare(page: &Page, g: &Group) -> Option<[Point; 2]> {
    let (circles, free) = parts(page, g)?;
    let ([(c, _)], [(a, _), (b, _)]) = (circles.as_slice(), free.as_slice()) else { return None };
    axis(&(*a, *b))?;
    (from_line(*c, *a, *b) <= EDGE && (dist(*a, *c) - dist(*b, *c)).abs() <= EDGE).then_some([*a, *b])
}

/// A socket beside its mating plug has an outward stub centred on one side of a box.
/// Read its printed end, and the gap left unprinted at the wired end of the pair.
pub fn mate(page: &Page, d: &Drawing, g: &Group) -> Option<(Point, f64)> {
    let paths = || g.paths.iter().map(|k| &page.paths[*k]);
    let mut lines = paths().filter_map(only_line);
    let (a, b) = lines.next()?;
    let k = axis(&(a, b))?;
    // A driver may paint the very same socket twice.
    if lines.any(|l| l != (a, b) && l != (b, a)) {
        return None;
    }
    let body = paths().filter(|p| only_line(p).is_none()).filter_map(Path::bounds).reduce(union)?;
    let center = crate::tags::middle(body);
    let (tip, base) = if dist(a, center) > dist(b, center) { (a, b) } else { (b, a) };
    let sign = (tip[k] - base[k]).signum();
    let side = if sign > 0.0 { 2 } else { 0 };
    if (base[k] - body[k + side]).abs() > EDGE || (base[1 - k] - center[1 - k]).abs() > EDGE {
        return None;
    }
    let mut plugs = d.groups.iter().filter_map(|plug| {
        let [pin] = plug.pins.as_slice() else { return None };
        let r = plug.frame;
        let space = sign * (body[k + 2 - side] - r[k + side]);
        let gap = sign * (r[k + 2 - side] - pin.at[k]);
        (pin.wire.is_some() && (pin.at[1 - k] - tip[1 - k]).abs() <= EDGE
            && (0.0..=body[k + 2] - body[k]).contains(&space) && (0.0..=dist(base, tip)).contains(&gap)).then_some(gap)
    });
    let gap = plugs.next()?;
    let mut at = tip;
    at[k] += sign * gap;
    plugs.next().is_none().then_some((at, gap))
}

/// The half circle a contact of a plug goes into.
struct Socket {
    frame: Rect,
    /// The axis along which it is open: 0 level, 1 upright.
    axis: usize,
    /// Which way its bottom lies from the opening, 1 or -1.
    way: f64,
}

fn socket(p: &Path) -> Option<Socket> {
    if p.fill.is_some() || p.segments.is_empty() || !p.segments.iter().all(|s| matches!(s, Segment::Arc { .. } | Segment::Bezier(_))) {
        return None;
    }
    let frame = p.bounds()?;
    let ends: Vec<Point> = p.segments.iter().filter_map(Segment::ends).flat_map(|(a, b)| [a, b]).collect();
    let free: Vec<Point> = ends.iter().enumerate().filter(|(i, a)| !ends.iter().enumerate().any(|(j, b)| *i != j && dist(**a, *b) <= AXIS)).map(|e| *e.1).collect();
    let [a, b] = free[..] else { return None };
    let axis = (0..2).find(|k| (a[*k] - b[*k]).abs() <= EDGE)?;
    let (wide, deep) = (frame[3 - axis] - frame[1 - axis], frame[axis + 2] - frame[axis]);
    let whole = (dist(a, b) - wide).abs() <= EDGE && SOCKET.contains(&wide) && (deep - wide / 2.0).abs() <= SOCKET_DEPTH * wide;
    let way = if (a[axis] - frame[axis]).abs() <= EDGE { 1.0 } else { -1.0 };
    whole.then_some(Socket { frame, axis, way })
}

pub fn is_socket(p: &Path) -> bool {
    socket(p).is_some()
}

/// A conductor that ends at `p` and leaves it towards `dir` ends in the opening of the half circle: on its axis, coming
/// from the open side. One of the lines around it leads on from its bottom, so that it is no arc of something else.
pub fn in_socket(path: &Path, p: Point, dir: crate::wires::Dir, lines: &[Stretch]) -> bool {
    let Some(Socket { frame, axis: k, way }) = socket(path) else { return false };
    let middle = (frame[1 - k] + frame[3 - k]) / 2.0;
    let mouth = if way > 0.0 { frame[k] } else { frame[k + 2] };
    let (deep, bottom) = (|q: Point| (q[k] - mouth) * way, frame[k + 2] - frame[k]);
    let on = |q: Point| (q[1 - k] - middle).abs() <= EDGE;
    let leg = |a: Point, b: Point| on(a) && on(b) && (deep(a) - bottom).abs() <= TOUCH && deep(b) > bottom + TOUCH;
    on(p) && dir.vector()[k] * way < 0.0 && (-BEFORE..=bottom).contains(&deep(p)) && lines.iter().any(|(a, b)| leg(*a, *b) || leg(*b, *a))
}

/// The conductor that leads away from `p` ends at a screw: inside its circle, towards the middle, where the slot is drawn,
/// one line through the middle that does not reach the circle. `slots`: the lines drawn alone.
pub fn at_screw(middle: Point, radius: f64, p: Point, dir: crate::wires::Dir, slots: &[Stretch]) -> bool {
    let v = dir.vector();
    let to = [middle[0] - p[0], middle[1] - p[1]];
    let ends = (to[0] * v[1] - to[1] * v[0]).abs() <= SCREW_OFF * radius && to[0] * v[0] + to[1] * v[1] < 0.0 && dist(p, middle) <= radius;
    let through = |(a, b): Stretch| dist([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0], middle) <= SCREW_OFF * radius && SLOT.contains(&(dist(a, b) / radius));
    ends && SCREW.contains(&radius) && slots.iter().filter(|s| dist(s.0, middle) <= radius).count() == 1 && slots.iter().any(|s| through(*s))
}

/// These paths are a contact of a plug in its socket and nothing else: a filled bar with its tip in the opening of a
/// half circle, and the lines from both to their connections, all of it on one axis.
pub fn is_mated(page: &Page, ids: &[usize]) -> bool {
    let paths: Vec<&Path> = ids.iter().map(|i| &page.paths[*i]).collect();
    let sockets: Vec<Socket> = paths.iter().filter_map(|p| socket(p)).collect();
    let [Socket { frame, axis: k, way }] = sockets[..] else { return false };
    let area = |p: &Path| rectangle(p).or_else(|| if let [Segment::Rect(..)] = p.segments[..] { p.bounds() } else { None });
    let bars: Vec<Rect> = paths.iter().filter(|p| p.fill.is_some()).filter_map(|p| area(p)).collect();
    let [bar] = bars[..] else { return false };
    // From the opening of the socket towards its bottom.
    let mouth = if way > 0.0 { frame[k] } else { frame[k + 2] };
    let deep = |v: f64| (v - mouth) * way;
    let (tail, tip) = (deep(bar[k]).min(deep(bar[k + 2])), deep(bar[k]).max(deep(bar[k + 2])));
    let bottom = frame[k + 2] - frame[k];
    let (long, across) = (tip - tail, bar[3 - k] - bar[1 - k]);
    let middle = (frame[1 - k] + frame[3 - k]) / 2.0;
    let fits = across > 0.0 && across < frame[3 - k] - frame[1 - k] && long >= BAR_RATIO * across && long <= BAR && tail < 0.0 && (-BAR_GAP..=bottom).contains(&tip);
    if !fits || ((bar[1 - k] + bar[3 - k]) / 2.0 - middle).abs() > EDGE {
        return false;
    }
    let lead = |p: &Path| only_line(p).is_some_and(|(a, b)| {
        let (from, to) = (deep(a[k]).min(deep(b[k])), deep(a[k]).max(deep(b[k])));
        [a, b].iter().all(|p| (p[1 - k] - middle).abs() <= EDGE) && to - from <= LEAD && ((to - tail).abs() <= TOUCH || (from - bottom).abs() <= TOUCH)
    });
    let outline = |p: &Path| area(p).is_some_and(|r| (0..4).all(|n| (r[n] - bar[n]).abs() <= EDGE));
    paths.iter().all(|p| socket(p).is_some() || outline(p) || p.fill.is_none() && lead(p))
}

/// A plug in its socket with one conductor on each side: both are one potential.
pub fn joins_plug(page: &Page, g: &Group) -> bool {
    let [a, b] = &g.pins[..] else { return false };
    let (Some(one), Some(other)) = (a.dir, b.dir) else { return false };
    one == other.back() && is_mated(page, &g.paths)
}

/// A contact of a plug drawn as a filled bar with a ring behind it, a conductor on each side of both: one potential. The
/// bar, the ring and the lines at them lie on one axis without a gap, and there is nothing else.
pub fn joins_pin(page: &Page, g: &Group, names: &[String]) -> bool {
    let [a, b] = &g.pins[..] else { return false };
    let (Some(one), Some(other)) = (a.dir, b.dir) else { return false };
    if one != other.back() || a.wire == b.wire || distinct(names) > 1 {
        return false;
    }
    let paths: Vec<&Path> = g.paths.iter().map(|i| &page.paths[*i]).collect();
    let circle = |p: &Path| match p.segments[..] {
        _ if p.fill.is_some() => None,
        [Segment::Circle { c, r }] => Some((c, r)),
        _ => ring(&p.segments),
    };
    let area = |p: &Path| rectangle(p).or_else(|| if let [Segment::Rect(..)] = p.segments[..] { p.bounds() } else { None });
    let circles: Vec<Circle> = paths.iter().filter_map(|p| circle(p)).collect();
    let bars: Vec<Rect> = paths.iter().filter(|p| p.fill.is_some()).filter_map(|p| area(p)).collect();
    let ([(c, r)], [bar]) = (&circles[..], &bars[..]) else { return false };
    let k = usize::from(one.vector()[0].abs() < 0.5);
    let way = ((bar[k] + bar[k + 2]) / 2.0 - c[k]).signum();
    // From the middle of the ring towards the bar.
    let ahead = |v: f64| (v - c[k]) * way;
    let on = |p: Point| (p[1 - k] - c[1 - k]).abs() <= EDGE;
    let (near, far) = (ahead(bar[k]).min(ahead(bar[k + 2])), ahead(bar[k]).max(ahead(bar[k + 2])));
    let (long, across) = (far - near, bar[3 - k] - bar[1 - k]);
    let shaped = (LEAST..=RADIUS + ROUNDED).contains(r) && across > 0.0 && across < 2.0 * r && long >= BAR_RATIO * across && long <= BAR;
    if !shaped || near < r - EDGE || ((bar[1 - k] + bar[3 - k]) / 2.0 - c[1 - k]).abs() > EDGE {
        return false;
    }
    let (mut joined, mut alone) = (near - r <= EDGE, true);
    for p in paths.iter().filter(|p| circle(p).is_none() && p.fill.is_none()) {
        if area(p).is_some_and(|q| (0..4).all(|n| (q[n] - bar[n]).abs() <= EDGE)) {
            continue;
        }
        let Some((u, v)) = only_line(p).filter(|l| on(l.0) && on(l.1)) else { return false };
        let (from, to) = (ahead(u[k]).min(ahead(v[k])), ahead(u[k]).max(ahead(v[k])));
        let between = (from - r).abs() <= EDGE && (to - near).abs() <= EDGE;
        joined |= between;
        alone &= between || to - from <= LEAD && ((from - far).abs() <= EDGE || (to + r).abs() <= EDGE);
    }
    let behind = |p: &Pin| ahead(p.at[k]) <= EDGE - r;
    let before = |p: &Pin| ahead(p.at[k]) >= far - EDGE;
    joined && alone && on(a.at) && on(b.at) && (behind(a) && before(b) || behind(b) && before(a))
}

/// How many different names there are.
fn distinct(names: &[String]) -> usize {
    names.iter().map(|n| n.trim()).filter(|n| !n.is_empty()).collect::<BTreeSet<_>>().len()
}

/// The connections of a sheet without conductors, as overviews of cards show them: each a symbol with
/// one connection at the free end of its line.
pub fn marks(page: &Page) -> Vec<Group> {
    let circles: Vec<(usize, Point, f64)> = page.paths.iter().enumerate().filter_map(|(i, p)| match p.segments[..] {
        [Segment::Circle { c, r }] if r > 0.0 && r <= MARK_RADIUS => Some((i, c, r)),
        _ => None,
    }).collect();
    let mut taken = std::collections::HashSet::new();
    let mut out = Vec::new();
    for (i, p) in page.paths.iter().enumerate() {
        let [Segment::Line(a, b)] = p.segments[..] else { continue };
        let long = dist(a, b);
        if circles.is_empty() || !MARK.contains(&long) || (a[0] - b[0]).abs() >= 0.01 && (a[1] - b[1]).abs() >= 0.01 {
            continue;
        }
        for (end, free) in [(a, b), (b, a)] {
            let d = [(end[0] - free[0]) / long, (end[1] - free[1]) / long];
            let mut hit = circles.iter().filter(|(_, c, r)| dist(*c, [end[0] + d[0] * r, end[1] + d[1] * r]) <= MARK_TOUCH);
            let (Some(&(k, c, r)), None) = (hit.next(), hit.next()) else { continue };
            if taken.insert(k) {
                let frame = [free[0].min(c[0] - r), free[1].min(c[1] - r), free[0].max(c[0] + r), free[1].max(c[1] + r)];
                out.push(Group { frame, paths: vec![i, k], pins: vec![Pin { at: free, wire: None, dir: None }], mark: true });
                break;
            }
        }
    }
    if out.len() < MARKS {
        out.clear();
    }
    out
}

#[cfg(test)]
mod tests;
