use super::*;
use crate::page::{Bookmark, Path, Point, Segment, Stroke, Text};
use crate::symbols::{recognise, Interruption, Pin};
use crate::wires::{Dir, Net, Wire};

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

/// Branches of one box each between two rails, nothing but texts above, below and left of each box tells what it is.
/// `single`: boxes with one conductor only.
fn branches(count: usize, texts: impl Fn(usize) -> [String; 3], single: usize) -> Page {
    let mut s = Sheet(Page { width: 297.0, height: 200.0, ..Page::default() });
    let column = |k: usize| 40.0 + 30.0 * k as f64;
    for y in [40.0, 120.0] {
        s.line([40.0, y], [column(count - 1), y]);
    }
    for k in 0..count {
        let x = column(k);
        s.line([x, 40.0], [x, 70.0]);
        s.line([x, 80.0], [x, 120.0]);
        s.path(Segment::Rect([x - 5.0, 70.0], [x + 5.0, 80.0]), false);
        for (text, at) in texts(k).iter().zip([[x + 1.0, 69.0], [x + 1.0, 83.0], [x - 14.0, 76.0]]).filter(|t| !t.0.is_empty()) {
            s.text(at, text);
        }
    }
    for k in 0..single {
        let x = 30.0 + 12.0 * k as f64;
        s.path(Segment::Rect([x - 3.0, 140.0], [x + 3.0, 146.0]), false);
        s.line([x, 146.0], [x, 170.0]);
    }
    s.0
}

fn connections(a: &str, b: &str) -> impl Fn(usize) -> [String; 3] {
    let texts = [a.to_string(), b.to_string(), String::new()];
    move |_| texts.clone()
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
fn a_circle_a_line_is_drawn_over_shows_no_device() {
    let group = |wires: &[Option<usize>]| Group { pins: wires.iter().map(|w| crate::symbols::Pin { at: [0.0; 2], wire: *w, dir: None }).collect(), ..Group::default() };
    let w = Wiring { net_of: vec![0, 0, 1], ..Wiring::default() };
    assert!(on_one_net(&group(&[Some(0), Some(0)]), &w) && on_one_net(&group(&[Some(0), Some(1)]), &w));
    assert!(!on_one_net(&group(&[Some(0), Some(2)]), &w) && !on_one_net(&group(&[Some(0)]), &w) && !on_one_net(&group(&[None, None]), &w));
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
fn many_ruled_lists_beside_few_circuits_do_not_make_the_rest_circuits() {
    let ruled = |k: usize| {
        let mut s = Sheet(Page { width: 297.0, height: 200.0, ..Page::default() });
        s.path(Segment::Rect([30.0, 50.0], [230.0, 150.0]), false);
        // Elsewhere on each page, or it would be the form of all.
        let x = 60.0 + 4.0 * k as f64;
        s.line([x, 50.0], [x, 150.0]);
        for y in [65.0, 85.0, 105.0] {
            s.line([x, y], [230.0, y]);
        }
        s.0
    };
    let first = |lists: usize| {
        let wired = || sheet(&["-F1", "-K1", "-F2", "-K2", "", "", "", ""], "24VDC", BOX, NEAR, true);
        let pages = [vec![wired(), wired(), sheet(&[""; 6], "24VDC", BOX, NEAR, false)], (0..lists).map(ruled).collect()].concat();
        kinds(pages, Vec::new())[..3].to_vec()
    };
    assert_eq!(first(2), [Kind::Circuit; 3]);
    assert_eq!(first(12), [Kind::Unclear, Kind::Unclear, Kind::Other]);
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
fn devices_that_show_what_they_are_make_a_circuit_alone() {
    let named = |k: usize| ["13".to_string(), "14".to_string(), format!("-K{}", 101 + k)];
    assert_eq!(kind(branches(4, named, 0)), Kind::Circuit);
    assert_eq!(kind(branches(4, connections("A1", "A2"), 0)), Kind::Circuit);
    assert_eq!(kind(branches(4, |k| [String::new(), String::new(), format!("-X1:{}", k + 1)], 0)), Kind::Circuit);
}

#[test]
fn few_or_plain_shapes_in_line_make_no_circuit() {
    assert_eq!(kind(branches(3, connections("A1", "A2"), 0)), Kind::Other);
    // Numbers of parts at both sides of shapes, as on the drawing of a machine.
    assert_eq!(kind(branches(4, connections("13", "14"), 0)), Kind::Other);
    assert_eq!(kind(branches(4, connections("", ""), 0)), Kind::Other);
    // Any numbers are no names of the connections of one device.
    assert_eq!(kind(branches(4, connections("13", "24"), 0)), Kind::Other);
    // Most shapes of the page have a conductor on one side only.
    assert_eq!(kind(branches(4, connections("A1", "A2"), 18)), Kind::Other);
}

#[test]
fn motors_fed_from_terminals_make_a_circuit_alone() {
    let motors_in = |names: [&str; 3], terminals: bool, last: f64| {
        let mut s = Sheet(Page { width: 297.0, height: 200.0, ..Page::default() });
        for (k, tag) in ["-M1", "-M2"].iter().enumerate() {
            let x = 60.0 + 60.0 * k as f64;
            for (i, name) in names.iter().enumerate() {
                let x = x + 5.0 * i as f64;
                if terminals {
                    s.path(Segment::Circle { c: [x, 40.0], r: 0.7 }, false);
                    s.line([x, 37.0], [x, 39.3]);
                    s.line([x, 40.7], [x, 43.0]);
                    s.line([x, 43.0], [x, 90.0 - last]);
                    if last > 0.0 {
                        s.line([x, 90.0 - last], [x, 90.0]);
                    }
                } else {
                    s.line([x, 40.0], [x, 90.0]);
                }
                s.text([x + 0.7, 88.0], name);
            }
            if !terminals {
                s.line([x, 40.0], [x + 10.0, 40.0]);
            }
            s.path(Segment::Rect([x - 2.0, 90.0], [x + 12.0, 100.0]), false);
            s.text([x - 8.0, 96.0], tag);
        }
        kind(s.0)
    };
    let motors = |names, terminals| motors_in(names, terminals, 0.0);
    assert_eq!(motors(["U", "V", "W"], true), Kind::Circuit);
    // The last bit of each conductor is a line of its own, and the names stand at its beginning.
    assert_eq!(motors_in(["U", "V", "W"], true, 0.8), Kind::Circuit);
    assert_eq!(motors(["1", "2", "3"], true), Kind::Other);
    // The cores of a cable come from one line.
    assert_eq!(motors(["U", "V", "W"], false), Kind::Other);
}

#[test]
fn few_named_devices_need_two_potentials_at_conductors() {
    let with = |potentials: &[(Point, &str)]| {
        let mut s = Sheet(sheet(&["-F1", "-K1", "-F2", "-K2", "-F3", ""], "", BOX, NEAR, false));
        s.text([100.0, 190.0], "-K9");
        for (at, text) in potentials {
            s.text(*at, text);
        }
        kind(s.0)
    };
    assert_eq!(with(&[([42.0, 39.0], "24VDC"), ([42.0, 159.0], "0V")]), Kind::Circuit);
    assert_eq!(with(&[([42.0, 39.0], "24VDC")]), Kind::Other);
}

#[test]
fn the_blade_of_a_contact_lies_in_the_gap() {
    let blade = |lines: &[(Point, Point)]| {
        let mut s = Sheet::default();
        for (a, b) in lines {
            s.line(*a, *b);
        }
        let group = Group { paths: (0..lines.len()).collect(), ..Group::default() };
        has_blade(&s.0, &group, &InLine { ends: [[50.0, 20.0], [50.0, 30.0]], along: 1 })
    };
    assert!(blade(&[([50.0, 30.0], [46.0, 21.0])]));
    // A line beside the conductors, a level one, one beyond the gap and a hatch.
    assert!(!blade(&[([60.0, 30.0], [56.0, 21.0])]));
    assert!(!blade(&[([50.0, 30.0], [50.0, 20.0])]));
    assert!(!blade(&[([50.0, 40.0], [46.0, 31.0])]));
    assert!(!blade(&[([50.0, 30.0], [46.0, 21.0]); 3]));
    // Three poles of a breaker, each with a cross on its fixed leg. Without the legs these are any slanted lines.
    let poles = |legs: bool| -> Vec<(Point, Point)> {
        let pole = |x: f64| [([x, 30.0], [x - 4.0, 21.0]), ([x - 0.7, 21.3], [x + 0.7, 22.7]), ([x + 0.7, 21.3], [x - 0.7, 22.7]), ([x, 20.0], [x, 22.0])];
        [50.0, 60.0, 70.0].into_iter().flat_map(|x| pole(x).into_iter().take(if legs { 4 } else { 3 })).collect()
    };
    assert!(blade(&poles(true)));
    assert!(!blade(&poles(false)));
}

#[test]
fn a_page_whose_title_names_a_report_is_no_circuit() {
    let with = |at: Point, size: f64, text: &str| {
        let mut page = sheet(&NAMED, "24VDC", BOX, NEAR, false);
        page.texts.push(Text { text: text.into(), at, size, width: 0.5 * size * text.len() as f64, sure: true, ..Text::default() });
        page
    };
    // Beside a page that shows the circuit.
    let kind = |page: Page| kinds(vec![page, sheet(&NAMED, "24VDC", BOX, NEAR, false)], Vec::new())[0];
    // In the title block or as the heading.
    assert_eq!(kind(with([120.0, 190.0], 2.5, "Terminal diagram -X1")), Kind::Unclear);
    assert_eq!(kind(with([10.0, 12.0], 5.0, "Klemmenplan")), Kind::Unclear);
    assert_eq!(kind(with([120.0, 190.0], 2.5, "Terminal voltage")), Kind::Circuit);
    assert_eq!(kind(with([120.0, 190.0], 2.5, "Contents and overview")), Kind::Unclear);
    // Views of the devices in the cabinet.
    for title in ["SUBPANEL LAYOUT", "PLC RACK LAYOUT", "Panel door layout"] {
        assert_eq!(kind(with([120.0, 190.0], 2.5, title)), Kind::Unclear, "{title}");
    }
    assert_eq!(kind(with([120.0, 190.0], 2.5, "PLC rack 1 inputs")), Kind::Circuit);
    // The page before or after this one, named at the edge.
    assert_eq!(kind(with([5.0, 190.0], 2.5, "Terminal diagram -X1")), Kind::Circuit);
    // A text of the drawing.
    assert_eq!(kind(with([120.0, 100.0], 2.5, "Terminal diagram")), Kind::Circuit);
    // Alone it repeats nothing.
    assert_eq!(kinds(vec![with([10.0, 12.0], 5.0, "Klemmenplan")], Vec::new()), [Kind::Circuit]);
    let bookmark = |title: &str| vec![Bookmark { title: title.into(), page: Some(0), level: 0 }];
    assert_eq!(kinds(vec![with([120.0, 190.0], 2.5, "Pump"), sheet(&NAMED, "24VDC", BOX, NEAR, false)], bookmark("12 Diagrama de bornes +-X2")), [Kind::Unclear, Kind::Circuit]);
    assert_eq!(kinds(vec![with([120.0, 190.0], 2.5, "Pump")], bookmark("12 Pump")), [Kind::Circuit]);
    // A name in the form of every page is no title.
    let page = || with([120.0, 190.0], 2.5, "Parts list");
    assert_eq!(kinds(vec![page(), page()], Vec::new()), [Kind::Circuit, Kind::Circuit]);
}

#[test]
fn a_first_page_and_a_layout_are_no_circuit_alone_either() {
    // A circuit only beside another one.
    let page = |titles: &[(f64, &str)]| {
        let mut page = sheet(&NAMED[..4], "24VDC", BOX, NEAR, false);
        page.texts.extend(titles.iter().map(|(x, t)| Text { text: (*t).into(), at: [*x, 190.0], size: 4.0, width: 2.0 * t.len() as f64, sure: true, ..Text::default() }));
        page
    };
    let circuit = || sheet(&NAMED, "24VDC", BOX, NEAR, false);
    let beside = |titles: &[(f64, &str)]| kinds(vec![page(titles), circuit(), circuit()], Vec::new())[0];
    for title in ["Titelblatt", "Montageplatte +A1", "PB1 Panel Front View", "Cabinet layout"] {
        assert_ne!(beside(&[(120.0, title)]), Kind::Circuit, "{title}");
    }
    assert_eq!(beside(&[(120.0, "Pump")]), Kind::Circuit);
    // A sheet that shows by itself what it is stays one: the plate may be where a conductor is earthed.
    let mut earthed = circuit();
    earthed.texts.push(Text { text: "Montageplatte".into(), at: [120.0, 190.0], size: 2.5, width: 16.0, sure: true, ..Text::default() });
    assert_eq!(kinds(vec![earthed], Vec::new()), [Kind::Circuit]);
}

#[test]
fn a_strip_with_cables_to_boxes_in_the_field_is_a_circuit() {
    // Its title is written in two pieces, as some programs do.
    let mut s = Sheet(Page { width: 297.0, height: 200.0, ..Page::default() });
    for (k, x) in [40.0, 60.0, 80.0, 100.0, 120.0].into_iter().enumerate() {
        s.path(Segment::Rect([x - 3.0, 50.0], [x + 3.0, 62.0]), false);
        s.text([x - 1.0, 57.0], &(k + 1).to_string());
        let y = 90.0 + 6.0 * k as f64;
        s.line([x, 62.0], [x, y]);
        s.line([x, y], [200.0, y]);
        s.path(Segment::Rect([200.0, y - 3.0], [214.0, y + 3.0]), false);
        s.text([203.0, y + 1.0], "D-IO");
    }
    for (x, t, width) in [(120.0, "TB1 T", 10.0), (129.4, "erminal Bord", 24.0)] {
        s.0.texts.push(Text { text: t.into(), at: [x, 190.0], size: 4.0, width, sure: true, ..Text::default() });
    }
    let circuit = || sheet(&["-F1", "-K1", "-F2", "-K2", "-F3", "-K3", "-F4", "-K4"], "24VDC", BOX, NEAR, true);
    assert_eq!(kinds(vec![s.0, circuit(), circuit()], Vec::new()), [Kind::Circuit; 3]);
}

/// A strip of terminals. The conductors of the first `devices` lead to a device each, of the others `pairs` times two to one
/// line that leads on, as the cable they are in.
fn strip(title: [&str; 2], devices: usize, pairs: usize) -> Page {
    let mut s = Sheet(Page { width: 297.0, height: 200.0, ..Page::default() });
    let column = |k: usize| 40.0 + 20.0 * k as f64;
    for k in 0..devices + 2 * pairs {
        let x = column(k);
        s.path(Segment::Rect([x - 3.0, 50.0], [x + 3.0, 62.0]), false);
        s.text([x - 1.0, 57.0], &(k + 1).to_string());
        s.line([x, 62.0], [x, 90.0]);
    }
    for k in 0..devices {
        let x = column(k);
        s.path(Segment::Rect([x - 5.0, 90.0], [x + 5.0, 96.0]), false);
        s.text([x - 4.0, 94.0], &format!("-B{}", k + 1));
    }
    for k in 0..pairs {
        let (a, b) = (column(devices + 2 * k), column(devices + 2 * k + 1));
        s.line([a, 90.0], [b, 90.0]);
        s.line([(a + b) / 2.0, 90.0], [(a + b) / 2.0, 130.0]);
        s.path(Segment::Rect([(a + b) / 2.0 - 5.0, 130.0], [(a + b) / 2.0 + 5.0, 136.0]), false);
    }
    s.text([30.0, 38.0], "24VDC");
    for (text, at) in title.into_iter().zip([[20.0, 10.0], [120.0, 190.0]]).filter(|t| !t.0.is_empty()) {
        s.0.texts.push(Text { text: text.into(), at, size: 4.0, width: 30.0, sure: true, ..Text::default() });
    }
    s.0
}

#[test]
fn a_sheet_named_after_a_strip_is_told_by_what_its_conductors_lead_to() {
    let circuit = || sheet(&["-F1", "-K1", "-F2", "-K2", "-F3", "-K3", "-F4", "-K4"], "24VDC", BOX, NEAR, true);
    let of = |page: Page| kinds(vec![page, circuit(), circuit()], Vec::new())[0];
    assert_eq!(of(strip(["", "Bornier X1"], 6, 1)), Kind::Circuit);
    // Cores that run into one line would be joined.
    assert_ne!(of(strip(["", "Bornier X1"], 2, 2)), Kind::Circuit);
    // Forms of a program have their name as a heading, other lists have another name.
    assert_ne!(of(strip(["Klemmenplan", "Bornier X1"], 6, 1)), Kind::Circuit);
    assert_ne!(of(strip(["", "Terminal diagram X1"], 6, 1)), Kind::Circuit);
}

#[test]
fn cores_that_go_on_behind_their_cable_lead_to_what_is_there() {
    let circuit = || sheet(&["-F1", "-K1", "-F2", "-K2", "-F3", "-K3", "-F4", "-K4"], "24VDC", BOX, NEAR, true);
    // Each core ends at the line of its cable and begins again below it, `aside` of its place.
    let of = |aside: f64| {
        let mut s = Sheet(Page { width: 297.0, height: 200.0, ..Page::default() });
        for k in 0..8 {
            let x = 40.0 + 10.0 * f64::from(k);
            s.path(Segment::Rect([x - 3.0, 50.0], [x + 3.0, 62.0]), false);
            s.text([x - 1.0, 57.0], &(k + 1).to_string());
            s.line([x, 62.0], [x, 74.0]);
            let y = 110.0 + 3.0 * f64::from(k);
            s.line([x + aside, 94.0], [x + aside, y]);
            s.line([x + aside, y], [150.0 + 12.0 * f64::from(k), y]);
            s.line([150.0 + 12.0 * f64::from(k), y], [150.0 + 12.0 * f64::from(k), 150.0]);
            s.path(Segment::Rect([145.0 + 12.0 * f64::from(k), 150.0], [155.0 + 12.0 * f64::from(k), 156.0]), false);
        }
        s.text([30.0, 38.0], "24VDC");
        s.text([120.0, 190.0], "Bornier X1");
        kinds(vec![s.0, circuit(), circuit()], Vec::new())[0]
    };
    assert_eq!(of(0.0), Kind::Circuit);
    assert_ne!(of(4.0), Kind::Circuit);
}

#[test]
fn what_gathers_terminals_of_a_strip_is_no_conductor() {
    let circuit = || sheet(&["-F1", "-K1", "-F2", "-K2", "-F3", "-K3", "-F4", "-K4"], "24VDC", BOX, NEAR, true);
    let pages = vec![strip(["", "Bornier X1"], 6, 1), circuit(), circuit()];
    let mut drawings: Vec<_> = pages.iter().map(|p| Some(recognise(p))).collect();
    let real = |d: &[Option<Drawing>]| d[0].as_ref().unwrap().wiring.nets.iter().filter(|n| n.real).count();
    let before = real(&drawings);
    assert_eq!(decide(&Document { pages, ..Document::default() }, &mut drawings)[0], Kind::Circuit);
    assert_eq!([before, real(&drawings)], [7, 6]);
}

#[test]
fn doors_make_a_floor_plan() {
    let plan = |leaf: f64, doors: usize| {
        let mut s = Sheet(sheet(&NAMED[..4], "24VDC", BOX, NEAR, false));
        for x in (0..doors).map(|k| 200.0 + 20.0 * k as f64) {
            s.path(Segment::Arc { c: [x, 30.0], a: [x + 8.0, 30.0], b: [x, 38.0], r: 8.0, start: 0.0, end: 90.0 }, false);
            s.line([x, 30.0], [x, 30.0 + leaf]);
        }
        kinds(vec![s.0, sheet(&NAMED, "24VDC", BOX, NEAR, false)], Vec::new())[0]
    };
    assert_eq!([plan(8.0, 2), plan(8.0, 1), plan(5.0, 2)], [Kind::Unclear, Kind::Circuit, Kind::Circuit]);
    // Circles in quarters, and the corners of round boxes where a conductor begins.
    let arc = |x: f64, from: f64| {
        let at = |w: f64| [x + 8.0 * w.to_radians().cos(), 30.0 + 8.0 * w.to_radians().sin()];
        Segment::Arc { c: [x, 30.0], a: at(from), b: at(from + 90.0), r: 8.0, start: from, end: from + 90.0 }
    };
    let (mut quarters, mut corners) = (Sheet::default(), Sheet::default());
    for x in [210.0, 250.0] {
        quarters.path(arc(x, 0.0), false);
        quarters.path(arc(x, 180.0), false);
        corners.path(arc(x, 0.0), false);
        let corner = corners.0.paths.last_mut().unwrap();
        corner.segments.extend([Segment::Line([x, 38.0], [x - 20.0, 38.0]), Segment::Line([x + 8.0, 30.0], [x + 8.0, 10.0])]);
        for s in [&mut quarters, &mut corners] {
            s.line([x, 30.0], [x + 8.0, 30.0]);
            s.line([x, 30.0], [x - 8.0, 30.0]);
        }
    }
    assert_eq!([doors(&quarters.0), doors(&corners.0)], [0, 0]);
}

#[test]
fn a_page_without_a_connection_and_a_corner_is_no_circuit() {
    // Nets of their own, each of the lines given, and the connections of one symbol.
    let drawn = |lines: &[&[[Point; 2]]], pins: &[(Point, usize)]| {
        let mut d = Drawing::default();
        for (n, net) in lines.iter().enumerate() {
            let first = d.wiring.wires.len();
            for [a, b] in net.iter() {
                d.wiring.wires.push(Wire { a: *a, b: *b, width: Default::default(), color: Default::default(), dashed: false, paths: Vec::new(), number: None, texts: Vec::new(), graphic: false });
                d.wiring.net_of.push(n);
            }
            d.wiring.nets.push(Net { wires: (first..d.wiring.wires.len()).collect(), ends: Vec::new(), real: true });
        }
        d.groups.push(Group { pins: pins.iter().map(|(at, k)| Pin { at: *at, wire: Some(*k), dir: None }).collect(), ..Group::default() });
        joins_nothing(&d, |_| true)
    };
    let side = |x: f64| [[x, 10.0], [x, 30.0]];
    assert!(drawn(&[&[side(10.0), side(20.0)], &[side(40.0)], &[side(60.0)]], &[]));
    // One that turns, or one that ends at a symbol, as on the sheet of a card.
    assert!(!drawn(&[&[side(10.0), [[10.0, 30.0], [20.0, 30.0]]], &[side(40.0)], &[side(60.0)]], &[]));
    assert!(!drawn(&[&[side(10.0)], &[side(40.0)], &[side(60.0)]], &[([10.0, 10.0], 0)]));
}

#[test]
fn the_ladder_program_of_a_controller_is_no_circuit() {
    // The circuit with these texts instead of the names of its devices, and a heading above it.
    let kind = |names: [&str; 6], heading: &str| {
        let of = |names: [&str; 6]| sheet(&[&names[..], &["", ""]].concat(), "24VDC", BOX, NEAR, true);
        let mut page = of(names);
        page.texts.push(Text { text: heading.into(), at: [20.0, 12.0], size: 2.5, width: 20.0, sure: true, ..Text::default() });
        kinds(vec![page, of(NAMED), of(NAMED)], Vec::new())[0]
    };
    for names in [["I0.0", "Q0.1", "M1.2", "I0.3", "M1.2", "Q4.0"], ["%IX0.0", "%QX0.1", "%MW12", "%I3", "%M5", "%Q0.1"], ["P00001", "P0002A", "M00001", "C0000", "F00000", "M00001"], ["I:1/0", "O:2/3", "B3:0/1", "I:1/2", "I:1/0", "O:2/4"]] {
        assert_eq!(kind(names, "NETWORK 3 Start of the pump"), Kind::Other, "{names:?}");
        assert_eq!(kind(names, "Inputs"), Kind::Circuit, "{names:?}");
    }
    // Relays in a ladder with numbers of its rungs, and the devices at the addresses of a controller.
    assert_eq!(kind(["CR1", "CR12", "PB3", "TR101", "M1", "SOL4"], "Rung 12"), Kind::Circuit);
    assert_eq!(kind(["I0.0", "I0.1", "Q0.1", "I0.3", "-K1", "-K2"], "Network 1"), Kind::Circuit);
    // Like an address up to a last sign that takes more than one byte.
    assert_eq!(kind(["A01²", "P000µ", "M00Ä", "C000·", "F00²", "K1"], "Network 1"), Kind::Circuit);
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
    assert!(is_terminal_name("-X3:22") && is_terminal_name("X3.22"));
    assert!(!is_terminal_name("-X3") && !is_terminal_name("1.5") && !is_terminal_name("Q1:A"));
    assert!(belong_together("A2", "A1") && belong_together("95", "96") && belong_together("11", "14"));
    assert!(!belong_together("3", "4") && !belong_together("13", "24") && !belong_together("12", "14") && !belong_together("01", "02"));
    assert!(!is_device("24VDC") && !is_device("K") && !is_device("Q1a") && !is_device("M8x20"));
}

/// The bookmarks of a device tree: devices with `places` in the view of the circuit and in a layout, by page.
fn tree_of(circuit: &[(usize, usize)], layout: &[(usize, usize)]) -> Vec<Bookmark> {
    let bookmark = |title: String, page: Option<usize>, level: usize| Bookmark { title, page, level };
    let mut out = vec![bookmark("Devices".into(), None, 0)];
    for (view, names, places) in [("Mehrpolig", "1;2", circuit), ("Schaltschrank", "", layout)] {
        for (page, count) in places {
            for k in 0..*count {
                out.push(bookmark(format!("-K{page}{k}"), None, 1));
                out.push(bookmark(view.into(), None, 2));
                out.push(bookmark(format!("{names}    =S1+A1/{}.{k}:B", page + 1), Some(*page), 3));
            }
        }
    }
    out
}

#[test]
fn the_places_of_devices_in_the_bookmarks_tell_the_circuits() {
    // The second page does not show it itself, the third one looks like a circuit but has only a layout.
    let page = |potential: &str, names: &[&str]| sheet(names, potential, BOX, NEAR, false);
    let pages = || vec![page("24VDC", &NAMED), page("", &[""; 6]), page("24VDC", &NAMED), list()];
    assert_eq!(kinds(pages(), Vec::new()), [Kind::Circuit, Kind::Other, Kind::Circuit, Kind::Other]);
    let tree = tree_of(&[(0, 20), (1, 5)], &[(2, 6)]);
    assert_eq!(kinds(pages(), tree), [Kind::Circuit, Kind::Circuit, Kind::Unclear, Kind::Other]);
    // Too few devices for a tree that tells about all sheets.
    let tree = tree_of(&[(0, 6), (1, 5)], &[(2, 6)]);
    assert_eq!(kinds(pages(), tree), [Kind::Circuit, Kind::Other, Kind::Circuit, Kind::Other]);
    // A page that is hardly in it.
    let tree = tree_of(&[(0, 20), (1, 2)], &[]);
    assert_eq!(kinds(pages(), tree)[1], Kind::Other);
}

#[test]
fn the_tree_lists_devices_with_their_connections_by_page_and_column() {
    let bookmark = |title: &str, page: Option<usize>, level: usize| Bookmark { title: title.into(), page, level };
    let mut bookmarks = tree_of(&[(0, 20)], &[(2, 6)]);
    bookmarks.extend([bookmark("-A1", None, 1), bookmark("-X2", None, 2), bookmark("Mehrpolig", None, 3), bookmark("7    =S1+A1/3.12:C", Some(2), 4), bookmark("/3.4", Some(2), 4)]);
    let listed = device_tree::listed(&Document { bookmarks, ..Document::default() });
    assert_eq!(listed.iter().map(|l| (*l.0, l.1.len())).collect::<Vec<_>>(), [(0, 20), (2, 2)]);
    assert_eq!(listed[&0][5], device_tree::Listed { tag: "-K05".into(), names: vec!["1".into(), "2".into()], column: "5".into() });
    assert_eq!(listed[&2], [device_tree::Listed { tag: "-A1-X2".into(), names: vec!["7".into()], column: "12".into() }, device_tree::Listed { tag: "-A1-X2".into(), names: Vec::new(), column: "4".into() }]);
    // Too few places are no tree.
    assert!(device_tree::listed(&Document { bookmarks: tree_of(&[(0, 6)], &[]), ..Document::default() }).is_empty());
}

#[test]
fn places_in_the_bookmarks_are_told_from_titles() {
    let place = device_tree::place;
    assert_eq!(["1;2    =S1+A1/7.3:C", "/7.3", "    /12.1:B", "A1    =A/B/5.1:C"].map(place), [Some(true), Some(false), Some(false), Some(true)]);
    assert_eq!(["7 Drive 1/2", "24V / 5.2 A", "-K1", "Multi-line", "Page 1/2.3 of 5"].map(place), [None; 5]);
}

/// A drawing with boxes that have connections at these places, one list for each, and conductors between these points.
fn drawn(boxes: &[&[(Point, usize)]], conductors: &[[Point; 2]]) -> Drawing {
    let wire = |[a, b]: &[Point; 2]| Wire { a: *a, b: *b, width: Default::default(), color: Default::default(), dashed: false, paths: Vec::new(), number: None, texts: Vec::new(), graphic: false };
    let wiring = Wiring {
        wires: conductors.iter().map(wire).collect(),
        nets: (0..conductors.len()).map(|k| Net { wires: vec![k], ends: Vec::new(), real: true }).collect(),
        net_of: (0..conductors.len()).collect(),
        ..Wiring::default()
    };
    let group = |pins: &&[(Point, usize)]| Group { pins: pins.iter().map(|(at, k)| Pin { at: *at, wire: Some(*k), dir: None }).collect(), ..Group::default() };
    Drawing { groups: boxes.iter().map(group).collect(), wiring, ..Drawing::default() }
}

#[test]
fn a_page_whose_few_lines_join_nothing_is_no_circuit_among_circuits() {
    let third = |d: Drawing| {
        let wired = || sheet(&["-F1", "-K1", "-F2", "-K2", "", "", "", ""], "24VDC", BOX, NEAR, true);
        let pages = vec![wired(), wired(), Page { width: 297.0, height: 200.0, ..Page::default() }];
        let mut drawings = vec![Some(recognise(&pages[0])), Some(recognise(&pages[1])), Some(d)];
        decide(&Document { pages, ..Document::default() }, &mut drawings)[2]
    };
    let (a, b) = ([211.0, 55.0], [211.0, 77.0]);
    // A line of a picture at one box or at pieces that meet there; one from box to box is a conductor.
    assert_eq!(third(drawn(&[&[(a, 0)]], &[[a, b]])), Kind::Other);
    assert_eq!(third(drawn(&[&[(a, 0)], &[(a, 0)]], &[[a, b]])), Kind::Other);
    assert_eq!(third(drawn(&[&[(a, 0)], &[(b, 0)]], &[[a, b]])), Kind::Circuit);
    // Lines that all go from a box back to it, and the open conductors of a strip.
    let lines: Vec<[Point; 2]> = (0..3).map(|k| [[211.0 + 9.0 * f64::from(k), 55.0], [211.0 + 9.0 * f64::from(k), 77.0]]).collect();
    let back: Vec<(Point, usize)> = lines.iter().enumerate().flat_map(|(k, l)| [(l[0], k), (l[1], k)]).collect();
    let open: Vec<(Point, usize)> = lines.iter().enumerate().map(|(k, l)| (l[0], k)).collect();
    assert_eq!(third(drawn(&[&back], &lines)), Kind::Other);
    assert_eq!(third(drawn(&[&open], &lines)), Kind::Circuit);
    // One that goes on elsewhere.
    let mut leaves = drawn(&[&[(a, 0)]], &[[a, b]]);
    leaves.interruptions.push(Interruption { at: b, target: String::new(), more: Vec::new(), name: None, net: 0, leaves: true, path: 0, texts: Vec::new() });
    assert_eq!(third(leaves), Kind::Circuit);
}

#[test]
fn the_only_line_of_a_table_at_the_name_of_a_potential_makes_no_circuit() {
    let third = |lines: &[[Point; 2]]| {
        let wired = || sheet(&["-F1", "-K1", "-F2", "-K2", "", "", "", ""], "24VDC", BOX, NEAR, true);
        let mut table = Sheet(Page { width: 297.0, height: 200.0, ..Page::default() });
        table.text([20.0, 55.5], "24VDC");
        let pages = vec![wired(), wired(), table.0];
        let mut drawings = vec![Some(recognise(&pages[0])), Some(recognise(&pages[1])), Some(drawn(&[], lines))];
        decide(&Document { pages, ..Document::default() }, &mut drawings)[2]
    };
    let line = |y: f64| [[27.0, y], [90.0, y]];
    assert_eq!(third(&[line(55.0)]), Kind::Other);
    assert_eq!(third(&[line(55.0), line(75.0)]), Kind::Circuit);
}

/// Four contacts in branches of their own, drawn upwards from a leg at y = 54 with the tip `aside` of the axis. Closed at
/// rest, the other conductor comes over a hook to the tip, else it ends at a shape of its own above. `more`: what else is
/// drawn at each contact.
fn contacts(aside: f64, at_rest: bool, more: &[(Point, Point)]) -> usize {
    let (mut s, mut d) = (Sheet::default(), Drawing::default());
    for k in 0..4 {
        let x = 40.0 + 30.0 * f64::from(k);
        let first = s.0.paths.len();
        s.line([x, 54.0], [x, 50.0]);
        s.line([x, 50.0], [x + aside, 42.0]);
        for (a, b) in more {
            s.line([x + a[0], a[1]], [x + b[0], b[1]]);
        }
        let pin = |at: Point, wire: usize, dir: Dir| Pin { at, wire: Some(wire), dir: Some(dir) };
        let net = d.wiring.net_of.len();
        d.wiring.net_of.extend([net, net + 1]);
        let mut pins = vec![pin([x, 54.0], net, Dir::Down)];
        if at_rest {
            pins.push(pin([x + aside, 42.0], net + 1, Dir::Left));
        } else {
            d.groups.push(Group { frame: [x - 1.0, 40.0, x + 1.0, 42.0], pins: vec![pin([x, 40.0], net + 1, Dir::Up)], ..Group::default() });
        }
        d.groups.push(Group { frame: [x, 42.0, x + 2.0, 54.0], paths: (first..s.0.paths.len()).collect(), pins, mark: false });
    }
    let (shown, enough) = electrical(&s.0, &d, |_| true);
    if enough { shown } else { 0 }
}

#[test]
fn contacts_are_told_by_their_blade_when_their_sides_are_apart() {
    assert_eq!(contacts(1.5, false, &[]), 4);
    assert_eq!(contacts(1.5, true, &[]), 4);
    // Another slanted line from the root, as a valve has it, one on from the tip, and a tip as good as on the axis.
    assert_eq!(contacts(1.5, false, &[([0.0, 50.0], [-1.5, 42.0])]), 0);
    assert_eq!(contacts(1.5, false, &[([1.5, 42.0], [-1.5, 42.0])]), 0);
    assert_eq!(contacts(0.3, true, &[]), 0);
}

#[test]
fn a_page_with_lines_from_symbol_to_symbol_that_is_no_circuit_is_worth_a_question() {
    let maybe = |page: Page| {
        let mut drawings = vec![Some(recognise(&page))];
        let kind = decide(&Document { pages: vec![page], ..Document::default() }, &mut drawings)[0];
        (kind, drawings.remove(0).map_or(0, |d| d.maybe.len()))
    };
    // Two rails and a line between the two boxes of each branch.
    assert_eq!(maybe(sheet(&["X1", "X2", "X3", "X4", "X5", "X6"], "", BOX, NEAR, false)), (Kind::Other, 5));
    assert_eq!(maybe(sheet(&NAMED, "24VDC", BOX, NEAR, false)), (Kind::Circuit, 0));
    assert_eq!(maybe(list()).1, 0);
}

#[test]
fn a_few_named_devices_make_a_circuit_beside_another_one() {
    let circuit = || sheet(&NAMED, "24VDC", BOX, NEAR, false);
    let few = |names: [&str; 3], potential: &str| sheet(&[names[0], names[1], names[2], "", "", ""], potential, BOX, NEAR, false);
    let beside = |page: Page| kinds(vec![circuit(), page], Vec::new())[1];
    assert_eq!(beside(few(["-B7", "-B8", "-B9"], "24VDC")), Kind::Circuit);
    // Two of them, without a potential, and no circuit beside it.
    assert_eq!(beside(few(["-B7", "-B8", ""], "24VDC")), Kind::Other);
    assert_eq!(beside(few(["-B7", "-B8", "-B9"], "")), Kind::Other);
    assert_eq!(kinds(vec![few(["-B7", "-B8", "-B9"], "24VDC"), list()], Vec::new())[0], Kind::Other);
}

#[test]
fn a_ring_around_a_conductor_is_no_terminal_in_it() {
    let count = |nets: [usize; 2]| {
        let mut s = Sheet::default();
        s.path(Segment::Circle { c: [40.0, 70.0], r: 0.7 }, false);
        let pins = [69.3, 70.7].iter().enumerate().map(|(k, y)| Pin { at: [40.0, *y], wire: Some(k), dir: None }).collect();
        let groups = vec![Group { paths: vec![0], pins, ..Group::default() }];
        devices(&s.0, &Drawing { groups, wiring: Wiring { net_of: nets.to_vec(), ..Wiring::default() }, ..Drawing::default() })
    };
    assert_eq!((count([0, 1]), count([0, 0])), (1, 0));
}

#[test]
fn a_single_sheet_with_two_coils_needs_one_crossing() {
    // From the first branch a conductor leads over the second one to a box without a name.
    let page = |names: [&str; 2], potential: &str| {
        let mut s = Sheet(branches(2, connections(names[0], names[1]), 0));
        s.line([40.0, 100.0], [90.0, 100.0]);
        s.path(Segment::Rect([90.0, 95.0], [100.0, 105.0]), false);
        if !potential.is_empty() {
            s.text([20.0, 38.0], potential);
        }
        s.0
    };
    assert_eq!(kind(page(["A1", "A2"], "24VDC")), Kind::Circuit);
    assert_eq!(kind(page(["A1", "A2"], "")), Kind::Unclear);
    assert_eq!(kind(page(["3", "4"], "24VDC")), Kind::Unclear);
    // Beside another page it does not stand alone.
    assert_eq!(kinds(vec![page(["A1", "A2"], "24VDC"), list()], Vec::new())[0], Kind::Other);
}

#[test]
fn a_sheet_with_coils_is_a_circuit_only_with_all_its_signs() {
    let circuit = |change: fn(&mut Signs)| {
        let mut s = Signs { wires: 5, crossings: 0, dots: 1, tables: 0, references: 0, names: None, devices: 2, coils: 0, named_devices: 0, electrical: 0, shown: 0, motors: 0, potentials: 0, potential: true, ruled: false, idle: false, joined_contacts: 0 };
        change(&mut s);
        s.circuit_by_coils()
    };
    assert!(circuit(|_| {}) && circuit(|s| (s.crossings, s.dots) = (1, 0)));
    assert!(circuit(|s| (s.dots, s.coils) = (0, ELECTRICAL)) && !circuit(|s| (s.dots, s.coils) = (0, ELECTRICAL - 1)));
    assert!(!circuit(|s| s.dots = 0) && !circuit(|s| s.devices = 1) && !circuit(|s| s.potential = false));
    assert!(!circuit(|s| s.tables = TABLES) && !circuit(|s| s.wires = 0));
}

#[test]
fn lines_that_cross_make_no_circuit_where_nothing_is_electrical() {
    // Walls or ducts that cross, with a name in each room, and one more text.
    let plan = |more: &str| {
        let mut s = Sheet(Page { width: 297.0, height: 200.0, ..Page::default() });
        for k in 0..12 {
            s.text([55.0 + 52.0 * f64::from(k % 4), 50.0 + 33.0 * f64::from(k / 4)], &format!("R{k}"));
        }
        s.text([20.0, 185.0], more);
        let mut d = drawn(&[], &[[[30.0, 40.0], [240.0, 40.0]], [[30.0, 90.0], [240.0, 90.0]], [[47.0, 25.0], [47.0, 158.0]], [[99.0, 25.0], [99.0, 158.0]]]);
        d.wiring.crossings = vec![([47.0, 40.0], vec![0, 2]), ([99.0, 40.0], vec![0, 3]), ([47.0, 90.0], vec![1, 2]), ([99.0, 90.0], vec![1, 3])];
        decide(&Document { pages: vec![s.0], ..Document::default() }, &mut [Some(d)])[0]
    };
    assert_eq!((plan("Ground floor"), plan("24VDC")), (Kind::Unclear, Kind::Circuit));
    // Arrows on pipes of a plan without a name of any device.
    let s = |names, references| Signs { names: Some(names), references, wires: 9, crossings: 9, ..Signs::default() }.is_electrical();
    assert_eq!((s(0, 2), s(3, 2), s(3, 0)), (false, true, false));
    // Any one of these shows it.
    let none = Signs { names: Some(12), wires: 9, crossings: 9, ..Signs::default() };
    for shows in [Signs { names: None, ..none }, Signs { devices: 1, ..none }, Signs { named_devices: 1, ..none }, Signs { motors: 1, ..none }, Signs { shown: ELECTRICAL, ..none }, Signs { dots: DOTS, ..none }] {
        assert!(shows.is_electrical());
    }
    assert!(!none.is_electrical() && !Signs { shown: ELECTRICAL - 1, dots: DOTS - 1, ..none }.is_electrical());
}

#[test]
fn a_page_without_conductors_does_not_show_what_the_lines_of_another_one_are() {
    // A plan whose lines cross, beside a page with a voltage in a text.
    let plan = |wired: bool| {
        let page = |texts: &[&str]| {
            let mut s = Sheet(Page { width: 297.0, height: 200.0, ..Page::default() });
            for (k, text) in texts.iter().enumerate() {
                s.text([20.0 + 20.0 * (k % 12) as f64, 170.0 + 5.0 * (k / 12) as f64], text);
            }
            s.0
        };
        let crossed = || {
            let mut d = drawn(&[], &[[[30.0, 40.0], [240.0, 40.0]], [[30.0, 90.0], [240.0, 90.0]], [[47.0, 25.0], [47.0, 158.0]], [[99.0, 25.0], [99.0, 158.0]]]);
            d.wiring.crossings = vec![([47.0, 40.0], vec![0, 2]), ([99.0, 40.0], vec![0, 3]), ([47.0, 90.0], vec![1, 2]), ([99.0, 90.0], vec![1, 3])];
            d
        };
        let rooms: Vec<String> = (0..14).map(|k| format!("R{k}")).collect();
        let rooms: Vec<&str> = rooms.iter().map(String::as_str).collect();
        let other = if wired { crossed() } else { Drawing::default() };
        decide(&Document { pages: vec![page(&rooms), page(&[&rooms[..], &["24VDC"]].concat())], ..Document::default() }, &mut [Some(crossed()), Some(other)])[0]
    };
    assert_eq!((plan(true), plan(false)), (Kind::Circuit, Kind::Unclear));
}

#[test]
fn lines_of_a_drawing_still_say_what_the_page_is() {
    let page = Page { width: 297.0, height: 200.0, ..Page::default() };
    let mut d = drawn(&[], &[[[50.0, 20.0], [50.0, 80.0]], [[49.0, 40.0], [51.0, 40.0]]]);
    d.wiring.crossings = vec![([50.0, 40.0], vec![0, 1])];
    d.wiring.nets[1].real = false;
    let signs = |d: &Drawing| (Signs::of(&page, d, &HashSet::new()).crossings, Signs::of(&page, d, &HashSet::new()).wires);
    assert_eq!(signs(&d), (0, 1));
    d.drawn = vec![1];
    assert_eq!(signs(&d), (1, 2));
    // One of the form on every page says nothing.
    assert_eq!(Signs::of(&page, &d, &HashSet::from([1])).crossings, 0);
}

/// Conductors that meet and lead to nothing; they tell how wide a conductor is.
fn meeting(s: &mut Sheet) {
    for k in 0..4 {
        s.line([200.0 + 10.0 * f64::from(k), 120.0], [200.0 + 10.0 * f64::from(k), 160.0]);
    }
    s.line([200.0, 160.0], [230.0, 160.0]);
}

/// Five conductors, each between two boxes of its own, with a name on it; `color` of the conductor and of its name.
fn coloured(name: impl Fn(usize) -> String, color: [Rgb; 2]) -> Page {
    let mut s = Sheet(Page { width: 297.0, height: 200.0, ..Page::default() });
    for k in 0..5 {
        let y = 30.0 + 20.0 * k as f64;
        s.path(Segment::Rect([30.0, y - 5.0], [50.0, y + 5.0]), false);
        s.path(Segment::Rect([110.0, y - 5.0], [130.0, y + 5.0]), false);
        s.line([50.0, y], [110.0, y]);
        s.0.paths.last_mut().unwrap().stroke.as_mut().unwrap().color = color[0];
        s.text([70.0, y - 0.6], &name(k));
        s.0.texts.last_mut().unwrap().color = color[1];
    }
    meeting(&mut s);
    s.0
}

#[test]
fn conductors_with_a_name_each_in_their_own_colour_make_a_circuit() {
    const RED: Rgb = [200, 20, 20];
    let kind = |name: &dyn Fn(usize) -> String, color| kinds(vec![coloured(name, color)], Vec::new());
    let own = |k: usize| format!("W{k}");
    assert_eq!(kind(&own, [RED, RED]), [Kind::Circuit]);
    // In black, in another colour, with the same name at all, and with numbers only, as of a chart.
    for (name, color) in [(&own as &dyn Fn(usize) -> String, [[0; 3]; 2]), (&own, [RED, [20, 20, 200]]), (&|_| "W1".to_string(), [RED, RED]), (&|k| (10 * k).to_string(), [RED, RED])] {
        assert_ne!(kind(name, color), [Kind::Circuit], "{}", name(1));
    }
}

#[test]
fn conductors_between_crossed_squares_with_names_make_a_circuit() {
    let page = |crossed: bool, named: bool| {
        let mut s = Sheet(Page { width: 297.0, height: 200.0, ..Page::default() });
        for k in 0..5 {
            let y = 30.0 + 20.0 * f64::from(k);
            for (n, x) in [47.0, 110.0].into_iter().enumerate() {
                s.path(Segment::Rect([x, y - 1.5], [x + 3.0, y + 1.5]), false);
                if crossed {
                    s.line([x, y - 1.5], [x + 3.0, y + 1.5]);
                    s.line([x, y + 1.5], [x + 3.0, y - 1.5]);
                }
                if named {
                    s.text([x, y - 2.5], &format!("X{k}{n}"));
                }
            }
            s.line([50.0, y], [110.0, y]);
        }
        meeting(&mut s);
        kinds(vec![s.0], Vec::new())
    };
    assert_eq!(page(true, true), [Kind::Circuit]);
    assert_ne!(page(false, true), [Kind::Circuit]);
    assert_ne!(page(true, false), [Kind::Circuit]);
}

#[test]
fn a_list_with_its_name_upright_beside_the_table_is_no_circuit() {
    let third = |name: &str, angle: f64| {
        let wired = || sheet(&["-F1", "-K1", "-K2", "-K3", "-X1", "-H1", "", ""], "24VDC", BOX, NEAR, true);
        let mut page = wired();
        page.texts.push(Text { text: name.into(), at: [15.0, 90.0], size: 3.0, width: 40.0, angle, sure: true, ..Text::default() });
        kinds(vec![page, wired(), wired()], Vec::new())[0]
    };
    for angle in [90.0, -90.0] {
        assert_eq!(third("Lista Collegamento", angle), Kind::Unclear);
        // The name of a strip stands so in a circuit.
        assert_eq!(third("Terminal strip", angle), Kind::Circuit);
    }
}

#[test]
fn two_contacts_at_a_card_make_a_sheet_beside_circuits_one() {
    // A card below and a supply above, and contacts between them, as many as there are columns.
    let switches = |columns: &[f64], name: &str, cards: bool, width: f64| {
        // Three branches without a name make the lines conductors.
        let mut s = Sheet(Page { width, ..sheet(&[""; 6], "", BOX, NEAR, false) });
        for &x in columns {
            s.line([x, 45.0], [x, 70.0]);
            s.line([x - 2.5, 71.5], [x, 76.0]);
            let blade = s.0.paths.len() - 1;
            s.0.paths[blade].segments.extend([Segment::Line([x, 76.0], [x, 78.0]), Segment::Line([x, 70.0], [x, 72.0])]);
            s.line([x, 78.0], [x, 130.0]);
            if cards {
                s.path(Segment::Rect([x - 6.0, 35.0], [x + 6.0, 45.0]), false);
                s.path(Segment::Rect([x - 6.0, 130.0], [x + 6.0, 140.0]), false);
            }
            s.text([x - 14.0, 75.0], name);
        }
        for k in 0..10 {
            s.text([20.0 + 20.0 * f64::from(k), 180.0], "text");
        }
        let circuit = || sheet(&NAMED, "24VDC", BOX, NEAR, false);
        kinds(vec![circuit(), circuit(), s.0], Vec::new())
    };
    let wide = 297.0;
    assert_eq!(switches(&[170.0, 220.0], "-S1", true, wide), [Kind::Circuit; 3]);
    // One contact, no name of a device, conductors that lead to nothing, and a sheet of another size.
    for page in [switches(&[170.0], "-S1", true, wide), switches(&[170.0, 220.0], "switch", true, wide), switches(&[170.0, 220.0], "-S1", false, wide), switches(&[170.0, 220.0], "-S1", true, 420.0)] {
        assert_ne!(page[2], Kind::Circuit);
    }
}

#[test]
fn slants_at_the_joints_of_conductors_count_as_dots() {
    let page = |joints: usize| {
        let mut p = sheet(&[""; 10], "24VDC", BOX, NEAR, false);
        p.joints = [80.0, 120.0, 160.0].into_iter().take(joints).map(|x| [x, 40.0]).collect();
        p
    };
    assert_eq!(kind(page(3)), Kind::Circuit);
    assert_ne!(kind(page(2)), Kind::Circuit);
    // Where no conductors meet they say nothing.
    let mut far = page(0);
    far.joints = vec![[10.0, 10.0], [20.0, 10.0], [30.0, 10.0]];
    assert_ne!(kind(far), Kind::Circuit);
}

/// Lines that meet, by which the pen of the conductors is told. They lead nowhere.
fn comb(s: &mut Sheet) {
    for k in 0..4 {
        s.line([200.0 + 10.0 * f64::from(k), 140.0], [200.0 + 10.0 * f64::from(k), 190.0]);
    }
    s.line([200.0, 140.0], [230.0, 140.0]);
}

#[test]
fn conductors_from_number_to_number_make_a_circuit_beside_another_one() {
    let page = |texts: &[[&str; 2]]| {
        let mut s = Sheet(Page { width: 297.0, height: 200.0, ..Page::default() });
        comb(&mut s);
        for (k, names) in texts.iter().enumerate() {
            let x = 40.0 + 30.0 * k as f64;
            s.path(Segment::Rect([x - 5.0, 40.0], [x + 5.0, 50.0]), false);
            s.line([x, 50.0], [x, 110.0]);
            s.path(Segment::Rect([x - 5.0, 110.0], [x + 5.0, 120.0]), false);
            s.text([x + 1.0, 49.0], names[0]);
            s.text([x + 1.0, 113.0], names[1]);
        }
        s.0
    };
    let beside = |p: Page| kinds(vec![sheet(&NAMED, "24VDC", BOX, NEAR, false), p], Vec::new())[1];
    let four = [["1", "13"], ["2", "14"], ["2A", "X1"], ["9", "21"]];
    assert_eq!(beside(page(&four)), Kind::Circuit);
    // Three of them, words at one end, and no circuit beside it.
    assert_eq!(beside(page(&four[..3])), Kind::Other);
    assert_eq!(beside(page(&[["1", "in"], ["2", "out"], ["3", "on"], ["4", "off"]])), Kind::Other);
    // With the type of a cable along each, one line stands for all its cores.
    let mut cables = page(&four);
    for k in 0..4 {
        cables.texts.push(Text { text: "3x1.5mm²".into(), at: [42.0 + 30.0 * f64::from(k), 80.0], width: 10.0, size: 2.0, sure: true, ..Text::default() });
    }
    assert_eq!(beside(cables), Kind::Other);
    // A table with the connections the terminals lead to.
    let strip = |places: usize| {
        let mut s = Sheet(page(&four));
        for y in [150.0, 160.0, 170.0, 180.0] {
            s.line([20.0, y], [150.0, y]);
        }
        for k in 0..=8 {
            s.line([20.0 + 16.25 * f64::from(k), 150.0], [20.0 + 16.25 * f64::from(k), 180.0]);
        }
        (0..places).for_each(|k| s.text([22.0 + 16.25 * k as f64, 158.0], &format!("K{}:2{k}", k + 1)));
        s.0
    };
    assert_eq!(beside(strip(8)), Kind::Other);
    assert_eq!(kinds(vec![page(&four), list()], Vec::new())[0], Kind::Other);
}

#[test]
fn a_page_whose_conductors_go_on_elsewhere_is_a_circuit_where_others_are() {
    let page = |ends: usize, potential: &str| {
        let mut s = Sheet(Page { width: 297.0, height: 200.0, ..Page::default() });
        comb(&mut s);
        for k in 0..ends {
            let y = 40.0 + 20.0 * k as f64;
            s.text([53.0, y + 1.0], "/2.1");
            s.line([60.0, y], [120.0, y]);
            s.path(Segment::Rect([120.0, y - 5.0], [130.0, y + 5.0]), false);
        }
        s.text([20.0, 20.0], potential);
        s.0
    };
    let circuit = || sheet(&["-F1", "-K1", "-F2", "-K2", "-F3", "-K3", "-F4", "-K4"], "24VDC", BOX, NEAR, true);
    let mark = |level: usize, page: usize| Bookmark { title: format!("{page}"), page: Some(page), level };
    let marks = || vec![mark(0, 0), mark(1, 1), mark(0, 2)];
    let with = |p: Page| kinds(vec![circuit(), circuit(), p], marks())[2];
    assert_eq!(with(page(4, "24VDC")), Kind::Circuit);
    assert_ne!(with(page(3, "24VDC")), Kind::Circuit);
    assert_ne!(with(page(4, "part")), Kind::Circuit);
    assert_ne!(kinds(vec![list(), list(), page(4, "24VDC")], marks())[2], Kind::Circuit);
}
