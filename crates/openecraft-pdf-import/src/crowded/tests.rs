use super::*;
use crate::page::{Path, Stroke};

fn page(lines: impl Iterator<Item = (Point, Point)>) -> Page {
    let stroke = Stroke { color: [0; 3], width: 0.25, dash: Vec::new() };
    Page { width: 420.0, height: 297.0, paths: lines.map(|(a, b)| Path { segments: vec![Segment::Line(a, b)], stroke: Some(stroke.clone()), ..Path::default() }).collect(), ..Page::default() }
}

#[test]
fn only_lines_over_each_other_crowd_a_page() {
    // 20,000 short slants of a hatch, and 2000 conductors over the whole sheet.
    let slants = (0..20_000).map(|k| [10.0 + f64::from(k % 200) * 2.0, 10.0 + f64::from(k / 200) * 1.8]);
    assert!(!is_crowded(&page(slants.map(|[x, y]| ([x, y], [x + 1.0, y + 1.0])))));
    let rows = |n: i32| (0..n).map(move |k| ([10.0, 10.0 + 250.0 * f64::from(k) / f64::from(n)], [400.0, 10.0 + 250.0 * f64::from(k) / f64::from(n)]));
    assert!(!is_crowded(&page(rows(2000))));
    assert!(is_crowded(&page(rows(15_000))));
    // The same line again and again.
    assert!(is_crowded(&page((0..5000).map(|_| ([10.0, 10.0], [60.0, 10.0])))));
    // A logo drawn as strokes, all in the same square.
    assert!(!is_crowded(&page((0..20_000).map(|k| [11.0 + f64::from(k % 100) * 0.05, 11.0 + f64::from(k / 100) * 0.03]).map(|[x, y]| ([x, y], [x + 0.5, y])))));
    // The same short line again and again.
    assert!(is_crowded(&page((0..20_000).map(|_| ([10.5, 10.5], [11.5, 10.5])))));
}
