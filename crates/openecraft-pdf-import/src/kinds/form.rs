//! Lines at the same place on half of the pages: those of the form, or the conductors of sheets that are drawn alike.
//!
//! The frame, the title block and the rows of column numbers are the form, whatever their lines touch: letters, a logo or
//! boxes like terminals. Elsewhere a line that leads to symbols which show a circuit is a conductor.

use super::{beside, in_line, is_device, is_terminal_name, names_of};
use crate::labels::from_line;
use crate::page::{Page, Point, Rect, Segment};
use crate::strokes::axis;
use crate::symbols::{is_line, Drawing, Group, Interruption, Stretch};
use crate::tags;
use crate::wires::{rectangle, NodeKind, Wiring, TOUCH};
use std::collections::{HashMap, HashSet};

/// The part of the width or height of a sheet a title block or a row of numbers takes at most.
const BLOCK: f64 = 0.35;
/// How far from the edge of a sheet without a frame its title block stands at most.
const MARGIN: f64 = 15.0;
/// So many dots where its lines meet make closed fields a part of the circuit.
const DOTS: usize = 2;

/// Where the form of a page is.
pub struct Area {
    /// What the innermost frame holds: beyond it all is the form.
    inside: Rect,
    blocks: Vec<Rect>,
}

impl Area {
    pub fn holds(&self, r: Rect) -> bool {
        let beyond = (0..2).any(|k| r[k + 2] <= self.inside[k] + TOUCH || r[k] >= self.inside[k + 2] - TOUCH);
        beyond || self.blocks.iter().any(|b| (0..2).all(|k| r[k] >= b[k] - TOUCH && r[k + 2] <= b[k + 2] + TOUCH))
    }
}

/// What the nets of a page lead to.
#[derive(Default)]
pub struct Nets {
    /// They end at a symbol, an arrow or a dot outside the form.
    pub attached: HashSet<usize>,
    /// They are attached and joined, over symbols too, with something only a circuit has: an arrow with a reference or a
    /// name, a dot or a device in line with its conductors that has a name.
    pub conductors: HashSet<usize>,
}

pub fn nets(page: &Page, d: &Drawing) -> Nets {
    let w = &d.wiring;
    let refers = |i: &&Interruption| i.name.is_some() || !i.target.trim_matches([' ', '/']).is_empty();
    let dots: Vec<Point> = w.nodes.iter().filter(|n| n.kind == NodeKind::Dot).map(|n| n.at).collect();
    let area = area(page, &dots, &d.interruptions.iter().filter(refers).map(|i| i.at).collect::<Vec<_>>());
    let of_block: HashSet<usize> = (0..w.nets.len()).filter(|n| {
        let mut wires = w.nets[*n].wires.iter().map(|k| bounds(w.wires[*k].a, w.wires[*k].b)).peekable();
        wires.peek().is_some() && wires.all(|r| area.holds(r))
    }).collect();
    let free = |n: &usize| !of_block.contains(n);
    let mut out = Nets::default();
    let mut joined: Vec<usize> = (0..w.nets.len()).collect();
    let mut shown: HashSet<usize> = HashSet::new();
    let mut shapes: Vec<(usize, Rect)> = Vec::new();
    for (k, g) in d.groups.iter().enumerate().filter(|(_, g)| !tags::frames_sheet(page, g.frame) && !area.holds(g.frame)) {
        let at: Vec<usize> = of(g, w).into_iter().filter(free).collect();
        out.attached.extend(&at);
        for pair in at.windows(2) {
            let (a, b) = (root(&mut joined, pair[0]), root(&mut joined, pair[1]));
            joined[a] = b;
        }
        if !in_line(g, w, |n| free(&n)).is_empty() {
            shapes.push((k, g.frame));
        }
    }
    for i in d.interruptions.iter().filter(|i| free(&i.net)) {
        out.attached.insert(i.net);
        if refers(&i) {
            shown.insert(i.net);
        }
    }
    for n in w.nodes.iter().filter(|n| n.kind == NodeKind::Dot).flat_map(|n| &n.wires).map(|k| w.net_of[*k]).filter(free) {
        out.attached.insert(n);
        shown.insert(n);
    }
    // `=A1` and `+S1` are places, as a title block names them.
    let mut names = names_of(page, |t| !t.trim().starts_with(['=', '+']) && is_device(t));
    names.extend(names_of(page, is_terminal_name));
    for g in beside(&names, &shapes) {
        shown.extend(of(&d.groups[g], w).into_iter().filter(free));
    }
    let shown: HashSet<usize> = shown.into_iter().map(|n| root(&mut joined, n)).collect();
    out.conductors = out.attached.iter().copied().filter(|n| shown.contains(&root(&mut joined, *n))).collect();
    out
}

/// The nets at the connections of a symbol, each once.
fn of(g: &Group, w: &Wiring) -> Vec<usize> {
    let mut seen = HashSet::new();
    g.pins.iter().filter_map(|p| p.wire).map(|k| w.net_of[k]).filter(|n| seen.insert(*n)).collect()
}

fn root(of: &mut [usize], mut n: usize) -> usize {
    while of[n] != n {
        of[n] = of[of[n]];
        n = of[n];
    }
    n
}

fn bounds(a: Point, b: Point) -> Rect {
    [a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1])]
}

/// The title block, the rows of numbers and the like: closed fields along a side of the frame, or of the sheet where it has
/// none, that take a small part of it. Conductors between symbols are closed fields too, but meet in dots or go on
/// elsewhere: `dots` are the places where they meet, `ends` those where they go on.
pub fn area(page: &Page, dots: &[Point], ends: &[Point]) -> Area {
    let mut lines: Vec<Stretch> = Vec::new();
    let mut frame: Option<Rect> = None;
    for p in page.paths.iter().filter(|p| p.fill.is_none() && p.stroke.is_some()) {
        let ring = if matches!(p.segments[..], [Segment::Rect(..)]) { p.bounds() } else { rectangle(p) };
        match ring {
            // The innermost one.
            Some(r) if tags::frames_sheet(page, r) => frame = Some(frame.map_or(r, |f| if r[2] - r[0] < f[2] - f[0] { r } else { f })),
            Some(r) => lines.extend(sides(r)),
            None => lines.extend(p.segments.iter().filter_map(is_line).filter(|l| axis(*l).is_some())),
        }
    }
    let frame = frame.or_else(|| of_lines(page, &lines));
    let edge = frame.unwrap_or([0.0, 0.0, page.width, page.height]);
    let near = if frame.is_some() { TOUCH } else { MARGIN };
    lines.retain(|l| {
        let b = bounds(l.0, l.1);
        // The frame itself joins nothing.
        if (0..2).any(|k| b[k + 2] <= edge[k] + TOUCH || b[k] >= edge[k + 2] - TOUCH) {
            return false;
        }
        (0..4).all(|k| if k < 2 { b[k] >= edge[k] - TOUCH } else { b[k] <= edge[k] + TOUCH }) && (0..2).any(|k| b[k + 2] - b[k] > TOUCH)
    });
    let mut at: HashMap<(usize, i64), Vec<usize>> = HashMap::new();
    for (k, l) in lines.iter().enumerate() {
        if let Some(a) = axis(*l) {
            at.entry((a, l.0[1 - a].floor() as i64)).or_default().push(k);
        }
    }
    let on = |p: Point| -> Vec<usize> {
        let close = (0..2).flat_map(|a| (-1..=1).map(move |d| (a, p[1 - a].floor() as i64 + d)));
        close.filter_map(|c| at.get(&c)).flatten().copied().filter(|k| from_line(p, lines[*k].0, lines[*k].1) <= TOUCH).collect()
    };
    let on_frame = |p: Point| frame.is_some_and(|f| sides(f).iter().any(|(a, b)| from_line(p, *a, *b) <= TOUCH));
    let met: Vec<[Option<Vec<usize>>; 2]> = lines.iter().enumerate().map(|(k, l)| [l.0, l.1].map(|p| (!on_frame(p)).then(|| on(p).into_iter().filter(|o| *o != k).collect()))).collect();
    // What ends open is no side of a field.
    let mut closed = vec![true; lines.len()];
    let mut at_it: Vec<Vec<usize>> = vec![Vec::new(); lines.len()];
    for (k, m) in met.iter().enumerate() {
        m.iter().flatten().flatten().for_each(|o| at_it[*o].push(k));
    }
    let mut look: Vec<usize> = (0..lines.len()).collect();
    while let Some(k) = look.pop() {
        if closed[k] && met[k].iter().flatten().any(|m| !m.iter().any(|o| closed[*o])) {
            closed[k] = false;
            look.extend(&at_it[k]);
        }
    }
    let mut joined: Vec<usize> = (0..lines.len()).collect();
    for k in (0..lines.len()).filter(|k| closed[*k]) {
        for o in met[k].iter().flatten().flatten().filter(|o| closed[**o]) {
            let (a, b) = (root(&mut joined, k), root(&mut joined, *o));
            joined[a] = b;
        }
    }
    let mut fields: HashMap<usize, Rect> = HashMap::new();
    for k in (0..lines.len()).filter(|k| closed[*k]) {
        let b = bounds(lines[k].0, lines[k].1);
        fields.entry(root(&mut joined, k)).and_modify(|r| *r = crate::page::union(*r, b)).or_insert(b);
    }
    let within = |p: Point, r: &Rect| (0..2).all(|k| p[k] >= r[k] - TOUCH && p[k] <= r[k + 2] + TOUCH);
    let blocks = fields.into_values().filter_map(|r| {
        let beside = |k: usize| (r[k] - edge[k]).abs() <= near;
        let small = |k: usize| r[k + 2] - r[k] <= BLOCK * (edge[k + 2] - edge[k]);
        if !(0..4).any(beside) || !(small(0) || small(1)) || ends.iter().any(|p| within(*p, &r)) || dots.iter().filter(|p| within(**p, &r)).count() >= DOTS {
            return None;
        }
        let mut r = r;
        for k in 0..2 {
            // A line from side to side parts the field between it and the frame.
            if small(k) && beside(1 - k) && beside(3 - k) {
                let (before, behind) = (r[k] - edge[k], edge[k + 2] - r[k + 2]);
                if before.min(behind) + r[k + 2] - r[k] <= BLOCK * (edge[k + 2] - edge[k]) {
                    if before < behind { r[k] = edge[k] } else { r[k + 2] = edge[k + 2] }
                }
            }
        }
        Some(r)
    }).collect();
    Area { inside: frame.unwrap_or([f64::NEG_INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::INFINITY]), blocks }
}

/// A frame drawn as four lines of their own.
fn of_lines(page: &Page, lines: &[Stretch]) -> Option<Rect> {
    let long = |k: usize| {
        let size = [page.width, page.height];
        let mut at: Vec<f64> = lines.iter().filter(|l| axis(**l) == Some(k) && (l.0[k] - l.1[k]).abs() >= tags::SHEET_FRAME * size[k]).map(|l| l.0[1 - k]).collect();
        at.sort_by(f64::total_cmp);
        let middle = size[1 - k] / 2.0;
        // Those next to the drawing on both sides of the sheet.
        Some((at.iter().copied().rfind(|v| *v < middle && *v <= (1.0 - tags::SHEET_FRAME) * size[1 - k])?, at.iter().copied().find(|v| *v > middle && *v >= tags::SHEET_FRAME * size[1 - k])?))
    };
    let ((top, bottom), (left, right)) = (long(0)?, long(1)?);
    Some([left, top, right, bottom])
}

fn sides(r: Rect) -> [Stretch; 4] {
    let c = [[r[0], r[1]], [r[2], r[1]], [r[2], r[3]], [r[0], r[3]]];
    [(c[0], c[1]), (c[1], c[2]), (c[3], c[2]), (c[0], c[3])]
}
