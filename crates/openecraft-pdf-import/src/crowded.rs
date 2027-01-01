//! Pages with so many lines over each other that nobody tells conductors apart in them, as a hatch drawn line by line over
//! the whole sheet: each line would have to be compared with all others.

use crate::page::{dist, Page, Point, Segment};
use crate::wires::SKEW;
use std::collections::HashMap;

/// Side of the squares the lines are counted in, in mm.
const SQUARE: f64 = 10.0;
/// Shorter lines are not counted: letters and logos drawn as strokes have thousands of them in one square.
const STROKE: f64 = 2.0;
/// So many pairs of level and upright lines in the same square are too many: only these may be conductors, and a dense circuit
/// has less than a hundredth of them.
const PAIRS: usize = 10_000_000;
/// So many lines on one page are too many.
const LINES: usize = 300_000;

pub fn is_crowded(page: &Page) -> bool {
    let mut count: HashMap<(i32, i32), usize> = HashMap::new();
    let (mut pairs, mut lines) = (0, 0);
    let strokes = page.paths.iter().filter(|p| p.fill.is_none() && p.stroke.is_some()).flat_map(|p| &p.segments);
    for (a, b) in strokes.filter_map(|s| if let Segment::Line(a, b) = s { Some((*a, *b)) } else { None }) {
        lines += 1;
        if (a[0] - b[0]).abs() > SKEW && (a[1] - b[1]).abs() > SKEW || dist(a, b) < STROKE {
            continue;
        }
        let steps = (dist(a, b) / SQUARE).ceil().max(1.0) as usize;
        let square = |p: Point| ((p[0] / SQUARE).floor() as i32, (p[1] / SQUARE).floor() as i32);
        let mut last = None;
        for k in 0..=steps {
            let t = k as f64 / steps as f64;
            let at = square([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
            if last.replace(at) != Some(at) {
                let n = count.entry(at).or_default();
                pairs += *n;
                *n += 1;
            }
        }
        if pairs > PAIRS {
            return true;
        }
    }
    lines > LINES
}

#[cfg(test)]
mod tests;
