//! Which body each label of a row names. Labels that stand between two bodies can be those of the one before them or of
//! the one behind; the repeated distance confirms both. So the row is read as a whole: a reading that leaves over the
//! label at an end of the row is wrong where the other one does not.

use crate::page::{dist, Point, Rect, Text};
use crate::places::alike;
use crate::symbols::Drawing;
use crate::tags::{between, from_frame, middle};

/// So many labels at the same distance from like bodies are a row.
const ROW: usize = 3;
/// Labels further apart than this share of the distance between two bodies are not of the same row.
const APART: f64 = 1.5;
/// How much nearer, in mm, a label is to its body than to any other.
const CLEARLY: f64 = 0.5;
/// So many times further away is any other body than the one a label is taken for.
const FARTHER: f64 = 3.0;
/// How far a label reaches to a body it may compete for, in mm.
const REACH: f64 = 5.0;

/// So many labels elsewhere on the sheet tell which reading of a row is the right one.
const TELL: usize = 2;
/// What is so many times as large as a body is an outline around the row.
const LARGER: f64 = 3.0;

/// The same symbol drawn twice.
pub fn one_place(d: &Drawing, a: usize, b: usize) -> bool {
    let (r, s) = (d.groups[a].frame, d.groups[b].frame);
    a == b || alike(r, s) && dist(middle(r), middle(s)) <= CLEARLY / 2.0
}

pub struct Label<'a> {
    pub text: &'a str,
    pub frame: Rect,
    /// The middles of the edges where it begins and where it ends.
    ends: [Point; 2],
    angle: f64,
}

impl<'a> Label<'a> {
    pub fn of(t: &'a Text) -> Self {
        let frame = t.bounds();
        let k = usize::from(t.angle.round().rem_euclid(180.0) == 90.0);
        let mut ends = [middle(frame); 2];
        ends[0][k] = t.at[k];
        ends[1][k] = frame[k] + frame[k + 2] - t.at[k];
        Label { text: t.text.trim(), frame, ends, angle: t.angle.round() }
    }

    pub fn level(text: &'a str, frame: Rect) -> Self {
        let y = middle(frame)[1];
        Label { text, frame, ends: [[frame[0], y], [frame[2], y]], angle: 0.0 }
    }
}

/// A label with a body, and how far it begins (0) or ends (1) from the middle of that.
struct Pair {
    label: usize,
    body: usize,
    end: usize,
    offset: Point,
}

pub struct Row<'a> {
    pub d: &'a Drawing,
    pub bodies: &'a [usize],
    pub labels: &'a [Label<'a>],
    /// How much the distances in a row differ, in mm.
    pub even: f64,
}

impl Row<'_> {
    fn frame(&self, body: usize) -> Rect {
        self.d.groups[body].frame
    }

    /// Of a symbol drawn twice the first.
    fn first(&self, body: usize) -> usize {
        self.bodies.iter().copied().find(|g| one_place(self.d, *g, body)).unwrap_or(body)
    }

    /// The body of each label, if that is certain. `near`: whether the label can be that of a body at all. `same`: whether
    /// two labels with their bodies can be of one row.
    pub fn read(&self, near: impl Fn(Rect, Rect) -> bool, same: impl Fn((&str, Rect), (&str, Rect)) -> bool) -> Vec<Option<usize>> {
        let mut pairs: Vec<Pair> = Vec::new();
        for (label, l) in self.labels.iter().enumerate() {
            for &body in self.bodies.iter().filter(|g| near(l.frame, self.frame(**g))) {
                let body = self.first(body);
                if pairs.iter().any(|p| p.label == label && p.body == body) {
                    continue;
                }
                let m = middle(self.frame(body));
                pairs.extend((0..2).map(|end| Pair { label, body, end, offset: [l.ends[end][0] - m[0], l.ends[end][1] - m[1]] }));
            }
        }
        let confirmed = |p: &&Pair| {
            let (l, r) = (&self.labels[p.label], self.frame(p.body));
            pairs.iter().filter(|q| {
                let (m, s) = (&self.labels[q.label], self.frame(q.body));
                p.end == q.end && l.angle == m.angle && dist(p.offset, q.offset) <= self.even && alike(r, s) && same((l.text, r), (m.text, s))
            }).count() >= ROW
        };
        let sure: Vec<&Pair> = pairs.iter().filter(confirmed).collect();
        // What the row proves wrong for one label is wrong for one without a body of its own too.
        let wrong: Vec<(&Pair, Vec<usize>)> = sure.iter().filter_map(|q| sure.iter().find(|p| p.label == q.label && p.body != q.body && self.proved(p, q)).map(|p| (*q, self.row(p, q)))).collect();
        let sure: Vec<&Pair> = sure.into_iter().filter(|p| !wrong.iter().any(|(q, row)| p.end == q.end && dist(p.offset, q.offset) <= self.even && row.contains(&p.label))).collect();
        let mut found: Vec<Option<usize>> = (0..self.labels.len()).map(|i| {
            let of: Vec<&Pair> = sure.iter().copied().filter(|p| p.label == i).collect();
            of.iter().find(|p| of.iter().all(|q| p.body == q.body || self.better(p, q))).map(|p| p.body)
        }).collect();
        // A body with two labels, or with one beside it that belongs nowhere else, has none.
        let rivals: Vec<Option<usize>> = found.iter().zip(self.labels).map(|(f, l)| {
            let distance = |g: &usize| from_frame(l.ends[0], self.frame(*g));
            f.or_else(|| self.bodies.iter().map(|g| self.first(*g)).filter(|g| distance(g) <= REACH).min_by(|a, b| distance(a).total_cmp(&distance(b))))
        }).collect();
        for f in &mut found {
            *f = f.filter(|g| rivals.iter().filter(|r| **r == Some(*g)).count() == 1);
        }
        found
    }

    fn better(&self, p: &Pair, q: &Pair) -> bool {
        let (a, b) = (self.proved(p, q), self.proved(q, p));
        if a || b {
            return a && !b;
        }
        // Without a proof it is the body the label stands clear of and by far the nearest to. A label that reaches into the
        // next body is not that one's, and one over a whole body tells nothing.
        // The labels of one row all tell the same.
        let (r, s) = (self.frame(p.body), self.frame(q.body));
        let k = usize::from((middle(r)[1] - middle(s)[1]).abs() > (middle(r)[0] - middle(s)[0]).abs());
        let row = self.row(p, q);
        row.iter().all(|i| {
            let l = self.labels[*i].frame;
            let moved = |b: Rect, of: &Pair| {
                let (to, from) = (self.labels[*i].ends[of.end], self.labels[of.label].ends[of.end]);
                let by = [to[0] - from[0], to[1] - from[1]];
                [b[0] + by[0], b[1] + by[1], b[2] + by[0], b[3] + by[1]]
            };
            let (r, s) = (moved(r, p), moved(s, q));
            let covered = |b: Rect| l[k] <= b[k] && b[k + 2] <= l[k + 2];
            let (near, far) = (between(l, r), between(l, s));
            !covered(r) && !covered(s) && near > 0.0 && (far == 0.0 || near * FARTHER <= far && near + CLEARLY <= far)
        })
    }

    /// The reading leaves the label without a body. An outline around the row is none.
    fn left_over(&self, r: &Pair, i: usize) -> bool {
        let at = self.labels[i].ends[r.end];
        let at = [at[0] - r.offset[0], at[1] - r.offset[1]];
        let size = |f: Rect| (f[2] - f[0]).max(f[3] - f[1]);
        let most = LARGER * size(self.frame(r.body));
        self.d.groups.iter().filter(|g| size(g.frame) <= most).all(|g| from_frame(at, g.frame) > CLEARLY)
    }

    /// The reading `q` leaves over a label at an end of the row, `p` does not; or labels elsewhere on the sheet tell it, that
    /// have a body only as `p` reads them, and none has one only as `q` does.
    fn proved(&self, p: &Pair, q: &Pair) -> bool {
        let row = self.row(p, q);
        let by_row = |p: &Pair, q: &Pair| {
            let ends = [row[0], row[row.len() - 1]];
            row.len() >= ROW && ends.iter().all(|i| !self.left_over(p, *i)) && ends.iter().any(|i| self.left_over(q, *i))
        };
        let only = |p: &Pair, q: &Pair| {
            let angle = self.labels[p.label].angle;
            (0..self.labels.len()).filter(|i| self.labels[*i].angle == angle && !self.left_over(p, *i) && self.left_over(q, *i)).count()
        };
        by_row(p, q) || !by_row(q, p) && only(p, q) >= TELL && only(q, p) == 0
    }

    /// The labels of the row in which the two bodies follow each other, in order.
    fn row(&self, p: &Pair, q: &Pair) -> Vec<usize> {
        let (a, b) = (middle(self.frame(p.body)), middle(self.frame(q.body)));
        let k = usize::from((a[1] - b[1]).abs() > (a[0] - b[0]).abs());
        let pitch = (a[k] - b[k]).abs();
        let own = &self.labels[p.label];
        let in_row = |l: &Label| l.angle == own.angle && (0..2).any(|e| (l.ends[e][1 - k] - own.ends[e][1 - k]).abs() <= self.even);
        let mut row: Vec<usize> = (0..self.labels.len()).filter(|i| in_row(&self.labels[*i])).collect();
        let at = |i: usize| self.labels[i].ends[0][k];
        row.sort_by(|a, b| at(*a).total_cmp(&at(*b)));
        let part = row.chunk_by(|a, b| at(*b) - at(*a) <= APART * pitch).find(|c| c.contains(&p.label));
        part.map(<[usize]>::to_vec).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests;
