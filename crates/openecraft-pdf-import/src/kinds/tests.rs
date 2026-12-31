use super::*;
use crate::page::{Bookmark, Path, Point, Segment, Stroke, Text};
use crate::symbols::recognise;

const NAMED: [&str; 6] = ["-F1", "-K1", "-F2", "-K2", "-F3", "-K3"];
/// A box above and below; how far left of it its name starts.
const BOX: [f64; 2] = [10.0, 5.0];
const NEAR: f64 = 5.0;

#[derive(Default)]
struct Sheet(Page);

impl Sheet {
    fn path(&mut self, segment: Segment, filled: bool) {
        let stroke = (!filled).then(|| Stroke { color: Default::default(), width: 0.25, dash: Vec::new() });
        let z = self.0.paths.len() + self.0.texts.len();
        self.0.paths.push(Path { segments: vec![segment], stroke, fill: filled.then(Default::default), z, ..Path::default() });
    }

    fn line(&mut self, a: Point, b: Point) {
        self.path(Segment::Line(a, b), false);
    }

    fn text(&mut self, at: Point, text: &str) {
        let z = self.0.paths.len() + self.0.texts.len();
        self.0.texts.push(Text { text: text.into(), at, size: 2.5, width: 1.25 * text.len() as f64, sure: true, z, ..Text::default() });
    }
}

/// Branches of two boxes each between two rails, the names of the boxes branch by branch. Dots at the rails are drawn
/// when `dots` says so.
fn sheet(names: &[&str], potential: &str, size: [f64; 2], left: f64, dots: bool) -> Page {
    let mut s = Sheet(Page { width: 297.0, height: 200.0, ..Page::default() });
    let columns: Vec<f64> = (0..names.len() / 2).map(|k| 40.0 + 40.0 * k as f64).collect();
    let last = columns[columns.len() - 1];
    let h = size[1] / 2.0;
    for y in [40.0, 160.0] {
        s.line([40.0, y], [last, y]);
    }
    for &x in &columns {
        for (a, b) in [(40.0, 70.0 - h), (70.0 + h, 120.0 - h), (120.0 + h, 160.0)] {
            s.line([x, a], [x, b]);
        }
    }
    for &x in columns.iter().filter(|x| dots && **x > 40.0 && **x < last) {
        for y in [40.0, 160.0] {
            s.path(Segment::Circle { c: [x, y], r: 0.7 }, true);
        }
    }
    for (k, name) in names.iter().enumerate() {
        let (x, y) = (columns[k / 2] - size[0] / 2.0, [70.0, 120.0][k % 2]);
        s.path(Segment::Rect([x, y - h], [x + size[0], y + h]), false);
        if !name.is_empty() {
            s.text([x - left, y + 1.0], name);
        }
    }
    if !potential.is_empty() {
        s.text([20.0, 38.0], potential);
    }
    s.0
}

fn list() -> Page {
    let mut s = Sheet(Page { width: 297.0, height: 200.0, ..Page::default() });
    for k in 0..6 {
        let y = 30.0 + 10.0 * f64::from(k);
        s.line([20.0, y], [200.0, y]);
        s.text([22.0, y + 7.0], "part");
    }
    for x in [20.0, 80.0, 200.0] {
        s.line([x, 30.0], [x, 80.0]);
    }
    s.0
}

fn kinds(pages: Vec<Page>, bookmarks: Vec<Bookmark>) -> Vec<Kind> {
    let mut drawings: Vec<_> = pages.iter().map(|p| Some(recognise(p))).collect();
    decide(&Document { pages, bookmarks, ..Document::default() }, &mut drawings)
}

/// The kind of a document with this page alone.
fn kind(page: Page) -> Kind {
    kinds(vec![page], Vec::new())[0]
}

#[test]
fn named_devices_in_line_with_conductors_make_a_circuit_alone() {
    assert_eq!(kind(sheet(&NAMED, "24VDC", BOX, NEAR, false)), Kind::Circuit);
    assert_eq!(kind(sheet(&NAMED, "L1", BOX, NEAR, false)), Kind::Circuit);
}

#[test]
fn few_names_make_no_circuit_alone() {
    assert_eq!(kind(sheet(&["-F1", "-K1", "-F2", "-K2", "-F3", ""], "24VDC", BOX, NEAR, false)), Kind::Other);
    assert_eq!(kind(sheet(&["-F1"; 6], "24VDC", BOX, NEAR, false)), Kind::Other);
}

#[test]
fn steps_of_a_sequence_name_no_potential() {
    assert_eq!(kind(sheet(&["X1", "X2", "X3", "X4", "X5", "X6"], "", BOX, NEAR, false)), Kind::Other);
}

#[test]
fn bars_and_names_far_away_make_no_circuit() {
    assert_eq!(kind(sheet(&NAMED, "24VDC", [10.0, 1.0], NEAR, false)), Kind::Other);
    assert_eq!(kind(sheet(&NAMED, "24VDC", BOX, 12.0, false)), Kind::Other);
}

#[test]
fn a_circuit_alone_says_nothing_about_other_pages() {
    let pages = vec![sheet(&NAMED, "24VDC", BOX, NEAR, false), sheet(&[""; 6], "24VDC", BOX, NEAR, false)];
    assert_eq!(kinds(pages, Vec::new()), [Kind::Circuit, Kind::Other]);
}

#[test]
fn sections_with_one_wired_page_are_decided_together() {
    let decided = |first: &str, second: &str| {
        let wired = |potential: &str| sheet(&["-F1", "-K1", "-F2", "-K2", "", "", "", ""], potential, BOX, NEAR, true);
        let bookmarks = (0..4).map(|p| Bookmark { title: format!("{p}"), page: Some(p), level: p % 2 }).collect();
        kinds(vec![wired(first), list(), wired(second), list()], bookmarks)
    };
    assert_eq!(decided("24VDC", "0V"), [Kind::Circuit, Kind::Other, Kind::Circuit, Kind::Other]);
    // The program of a controller has dots and names as well.
    assert_eq!(decided("24VDC", ""), [Kind::Unclear, Kind::Other, Kind::Unclear, Kind::Other]);
}

#[test]
fn names_of_devices_and_potentials_are_told_apart() {
    for s in ["24VDC", "+5 V", "132 kV", "0V", "L1", "GND"] {
        assert!(is_potential(s), "{s}");
    }
    for s in ["V", "VAC", "12", "N", "L7", "24 mm", "-K1"] {
        assert!(!is_potential(s), "{s}");
    }
    assert!(is_device("-K1") && is_device("Q101"));
    assert!(!is_device("24VDC") && !is_device("K") && !is_device("Q1a") && !is_device("M8x20"));
}
