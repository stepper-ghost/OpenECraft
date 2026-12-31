//! What devices are drawn of, as strokes in millimetres.

use openecraft_core::geom::P;
use openecraft_core::model::{Shape, ShapeKind};
use openecraft_import::model::{Definition, Graphic};

pub type Spot = [f64; 2];
pub type Stroke = [Spot; 2];
/// Left, top, right and bottom.
pub type Frame = [f64; 4];

/// Two drawings are the same up to this.
const SAME: f64 = 0.4;
/// The strokes of a circle.
const ROUND: usize = 24;

pub fn spot(q: P) -> Spot {
    [f64::from(q.x), f64::from(q.y)]
}

pub fn dist(a: Spot, b: Spot) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn chain(points: &[Spot], closed: bool) -> Vec<Stroke> {
    let mut out: Vec<Stroke> = points.windows(2).map(|w| [w[0], w[1]]).collect();
    if let (true, [first, .., last]) = (closed, points) {
        out.push([*last, *first]);
    }
    out
}

/// An arc of `sweep` degrees around `c` from the angle `from` on.
fn arc(c: Spot, r: f64, from: f64, sweep: f64) -> Vec<Stroke> {
    let points: Vec<Spot> = (0..=ROUND).map(|k| {
        let (sin, cos) = (from - (sweep * k as f64 / ROUND as f64).to_radians()).sin_cos();
        [c[0] + r * cos, c[1] + r * sin]
    }).collect();
    chain(&points, false)
}

/// The strokes of a symbol placed at `at`.
pub fn of_symbol(d: &Definition, at: Spot) -> Vec<Stroke> {
    let on = |q: &(f64, f64)| [at[0] + q.0, at[1] + q.1];
    d.graphics.iter().flat_map(|g| match g {
        Graphic::Path { points, closed, .. } => chain(&points.iter().map(on).collect::<Vec<_>>(), *closed),
        Graphic::Circle { center, radius, .. } => arc(on(center), *radius, 0.0, 360.0),
        _ => Vec::new(),
    }).collect()
}

/// The strokes of a shape of the page.
pub fn of_shape(s: &Shape) -> Vec<Stroke> {
    let (a, b) = (spot(s.a), spot(s.b));
    match s.kind {
        ShapeKind::Line => vec![[a, b]],
        ShapeKind::Circle => arc(a, dist(a, b), 0.0, 360.0),
        ShapeKind::Arc => arc(a, dist(a, b), (b[1] - a[1]).atan2(b[0] - a[0]), f64::from(s.sweep)),
        ShapeKind::Polyline | ShapeKind::Polygon => chain(&s.pts.iter().map(|q| spot(*q)).collect::<Vec<_>>(), s.kind == ShapeKind::Polygon),
        _ => chain(&[a, [b[0], a[1]], b, [a[0], b[1]]], true),
    }
}

pub fn frame(spots: impl Iterator<Item = Spot>) -> Frame {
    spots.fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |f, q| [f[0].min(q[0]), f[1].min(q[1]), f[2].max(q[0]), f[3].max(q[1])])
}

pub fn around(frames: impl Iterator<Item = Frame>) -> Frame {
    frame(frames.flat_map(|f| [[f[0], f[1]], [f[2], f[3]]]))
}

pub fn grown(f: Frame, by: f64) -> Frame {
    [f[0] - by, f[1] - by, f[2] + by, f[3] + by]
}

pub fn overlap(a: Frame, b: Frame) -> bool {
    a[0] <= b[2] && b[0] <= a[2] && a[1] <= b[3] && b[1] <= a[3]
}

pub fn within(a: Frame, b: Frame) -> bool {
    a[0] >= b[0] && a[1] >= b[1] && a[2] <= b[2] && a[3] <= b[3]
}

/// The space between two frames, across and down; 0 where they lie side by side.
pub fn gap(a: Frame, b: Frame) -> [f64; 2] {
    [(a[0] - b[2]).max(b[0] - a[2]).max(0.0), (a[1] - b[3]).max(b[1] - a[3]).max(0.0)]
}

/// The distance of a spot from a stroke.
pub fn off(q: Spot, [a, b]: Stroke) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let long = dx * dx + dy * dy;
    let t = if long > 0.0 { (((q[0] - a[0]) * dx + (q[1] - a[1]) * dy) / long).clamp(0.0, 1.0) } else { 0.0 };
    dist(q, [a[0] + t * dx, a[1] + t * dy])
}

fn cross([a, b]: Stroke, [c, d]: Stroke) -> bool {
    let side = |p: Spot, q: Spot, r: Spot| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
    side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
}

/// Some strokes of both come as near as `by` to each other.
pub fn meet(a: &[Stroke], b: &[Stroke], by: f64) -> bool {
    a.iter().any(|x| {
        let room = grown(frame(x.iter().copied()), by);
        b.iter().any(|y| overlap(room, frame(y.iter().copied())) && (off(x[0], *y) <= by || off(x[1], *y) <= by || off(y[0], *x) <= by || off(y[1], *x) <= by || cross(*x, *y)))
    })
}

/// A connection in a drawing: its place, the function of its symbol and the kind of its name.
#[derive(Clone)]
pub struct Lead {
    pub at: Spot,
    pub function: String,
    pub name: String,
}

/// A drawing, wherever it stands on whatever page.
pub struct Look {
    size: Spot,
    leads: Vec<Lead>,
    strokes: Vec<Stroke>,
}

/// `13` and `23` are both the first connection of a make contact; other names stand for themselves.
pub fn pattern(name: &str) -> String {
    let name = name.trim();
    match name.chars().last() {
        Some(last) if name.len() > 1 && name.bytes().all(|b| b.is_ascii_digit()) => format!(".{last}"),
        _ => name.into(),
    }
}

impl Look {
    pub fn new(leads: Vec<Lead>, strokes: Vec<Stroke>) -> Look {
        let f = frame(leads.iter().map(|l| l.at).chain(strokes.iter().flatten().copied()));
        let on = |q: Spot| [q[0] - f[0], q[1] - f[1]];
        Look {
            size: [f[2] - f[0], f[3] - f[1]],
            leads: leads.into_iter().map(|l| Lead { at: on(l.at), ..l }).collect(),
            strokes: strokes.into_iter().map(|s| s.map(on)).collect(),
        }
    }

    /// The same functions and names at the same places, drawn the same way. A name that is missing fits every one.
    pub fn alike(&self, o: &Look) -> bool {
        if (0..2).any(|k| (self.size[k] - o.size[k]).abs() > SAME) || self.leads.len() != o.leads.len() {
            return false;
        }
        let mut left: Vec<&Lead> = o.leads.iter().collect();
        for l in &self.leads {
            let fits = |m: &&Lead| dist(l.at, m.at) <= SAME && l.function == m.function && (l.name.is_empty() || m.name.is_empty() || l.name == m.name);
            let Some(k) = left.iter().position(fits) else { return false };
            left.swap_remove(k);
        }
        let covers = |a: &Look, b: &Look| b.strokes.iter().all(|s| {
            let steps = dist(s[0], s[1]).ceil().max(1.0) as usize;
            (0..=steps).all(|k| {
                let t = k as f64 / steps as f64;
                let q = [s[0][0] + t * (s[1][0] - s[0][0]), s[0][1] + t * (s[1][1] - s[0][1])];
                a.strokes.iter().any(|r| off(q, *r) <= SAME)
            })
        });
        covers(self, o) && covers(o, self)
    }

    /// A number of the drawing that is the same in another plan of the same program: nothing of the page, the tag or the
    /// order of the drawing is in it, and the measures are coarse.
    pub fn print(&self) -> u32 {
        // Away from the halves and quarters of a millimetre many symbols are drawn in.
        let coarse = |v: f64, step: f64| (v / step + 0.137).round() as i64;
        let mut leads: Vec<String> = self.leads.iter().map(|l| format!("{},{},{},{}", coarse(l.at[0], 1.0), coarse(l.at[1], 1.0), l.function, l.name)).collect();
        leads.sort();
        let long: f64 = self.strokes.iter().map(|s| dist(s[0], s[1])).sum();
        let middle = |k: usize| self.strokes.iter().map(|s| dist(s[0], s[1]) * (s[0][k] + s[1][k]) / 2.0).sum::<f64>() / long.max(0.01);
        number(&format!("{} {} {} {} {} {leads:?}", coarse(self.size[0], 1.0), coarse(self.size[1], 1.0), coarse(long, 2.0), coarse(middle(0), 0.5), coarse(middle(1), 0.5)))
    }
}

/// FNV-1a, folded.
pub fn number(text: &str) -> u32 {
    let h = text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    (h ^ (h >> 32)) as u32
}
