use super::*;
use crate::page::{Stroke, Text};

fn line(z: usize, a: Point, b: Point) -> Path {
    Path { segments: vec![Segment::Line(a, b)], stroke: Some(Stroke { color: Default::default(), width: 0.25, dash: Vec::new() }), z, ..Path::default() }
}

fn text(s: &str, at: Point) -> Text {
    Text { text: s.into(), at, size: 2.0, width: 1.2 * s.len() as f64, sure: true, ..Text::default() }
}

fn turned(p: Point) -> Point {
    [p[1], p[0]]
}

/// These lines, from path 0 on, and texts beside a row of conductors that meet.
fn sheet(lines: &[(usize, Point, Point)], texts: Vec<Text>) -> Page {
    let mut paths: Vec<Path> = lines.iter().map(|l| line(l.0, l.1, l.2)).collect();
    paths.extend((0..4).map(|k| line(1000 + 30 * k, [130.0 + 10.0 * k as f64, 75.0], [130.0 + 10.0 * k as f64, 95.0])));
    paths.push(line(1200, [130.0, 75.0], [160.0, 75.0]));
    Page { width: 200.0, height: 100.0, paths, texts, ..Page::default() }
}

/// Two bars at x = 50 and 52 across the conductors at y = 30, which are the paths 2 and 3.
const BARS: [(usize, Point, Point); 4] = [(300, [50.0, 28.0], [50.0, 32.0]), (301, [52.0, 28.0], [52.0, 32.0]), (0, [10.0, 30.0], [50.0, 30.0]), (100, [52.0, 30.0], [90.0, 30.0])];

type Found = (Option<(Vec<usize>, Vec<Point>, usize)>, bool);

/// Of the symbol with the bars its paths, the places of its connections and how many nets are at them; and whether a bar is
/// a conductor.
fn found(page: &Page) -> Found {
    let d = recognise(page);
    let g = d.groups.iter().find(|g| g.paths.contains(&0) && g.paths.contains(&1)).map(|g| {
        let mut at: Vec<Point> = g.pins.iter().map(|p| p.at).collect();
        at.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let nets: BTreeSet<usize> = g.pins.iter().filter_map(|p| p.wire).map(|k| d.wiring.net_of[k]).filter(|n| d.wiring.nets[*n].real).collect();
        let mut paths = g.paths.clone();
        paths.sort_unstable();
        (paths, at, nets.len())
    });
    (g, d.wiring.wires.iter().any(|w| !w.graphic && w.paths.iter().any(|p| *p < 2)))
}

/// All symbols with their connections, and the conductors with their nets.
fn all(page: &Page) -> String {
    let d = recognise(page);
    let groups: Vec<_> = d.groups.iter().map(|g| (&g.paths, g.pins.iter().map(|p| (p.at, p.wire)).collect::<Vec<_>>())).collect();
    let wires: Vec<_> = d.wiring.wires.iter().zip(&d.wiring.net_of).map(|(w, n)| (w.a, w.b, w.graphic, &w.paths, n)).collect();
    format!("{groups:?} {wires:?}")
}

#[test]
fn bars_right_at_their_conductors_are_a_contact() {
    let contact = |paths: &[usize]| (Some((paths.to_vec(), vec![[50.0, 30.0], [52.0, 30.0]], 2)), false);
    for name in ["CR1", "1CR", "-K1", "=A+B-K12", "CR1-1"] {
        assert_eq!(found(&sheet(&BARS, vec![text(name, [49.0, 26.0])])), contact(&[0, 1]), "{name}");
    }
    // The name below, and the conductors drawn right before and after the bars.
    let mut near = BARS;
    (near[2].0, near[3].0) = (299, 302);
    assert_eq!(found(&sheet(&near, vec![text("CR1", [49.0, 36.0])])), contact(&[0, 1]));
    // A slash through them, from bar to bar and beyond them.
    for (a, b) in [([50.0, 32.0], [52.0, 28.0]), ([49.0, 33.0], [53.0, 27.0])] {
        let page = sheet(&[&BARS[..], &[(302, a, b)]].concat(), vec![text("CR1", [49.0, 26.0])]);
        assert_eq!(found(&page), contact(&[0, 1, 4]));
        let d = recognise(&page);
        assert_eq!(opens(&page, d.groups.iter().find(|g| g.paths.contains(&0)).unwrap()), Some(true));
    }
}

#[test]
fn an_upright_contact_has_its_name_beside_it() {
    let upright = BARS.map(|(z, a, b)| (z, turned(a), turned(b)));
    let at = |p: Point| found(&sheet(&upright, vec![text("CR1", p)])).0.map(|g| (g.1, g.2));
    assert_eq!(at([34.0, 52.0]), Some((vec![[30.0, 50.0], [30.0, 52.0]], 2)));
    // Above it is the conductor.
    assert_eq!(at([29.0, 47.0]), None);
}

#[test]
fn a_contact_with_one_side_open_has_two_connections() {
    let page = sheet(&BARS[..3], vec![text("CR1", [49.0, 26.0])]);
    assert_eq!(found(&page), (Some((vec![0, 1], vec![[50.0, 30.0], [52.0, 30.0]], 1)), false));
}

#[test]
fn bars_without_the_name_of_a_contact_stay_what_they_are() {
    // A capacitor, one with its value, the ends of two rails, terminals, a name of the next row.
    assert_eq!(found(&sheet(&BARS, Vec::new())).0, None);
    let none = all(&sheet(&BARS, Vec::new()));
    for names in [&["C1"][..], &["CR1", "C1"], &["10uF"], &["CR1", "4.7nF"], &["L1"], &["PE"], &["24V"], &["X1"], &["-X1"], &["M"], &["12"]] {
        let texts = names.iter().enumerate().map(|(k, n)| text(n, [49.0, 26.0 + 10.0 * k as f64])).collect();
        assert_eq!(all(&sheet(&BARS, texts)), none, "{names:?}");
    }
    assert_eq!(all(&sheet(&BARS, vec![text("CR1", [49.0, 18.0])])), none);
    assert_eq!(all(&sheet(&BARS, vec![text("CR1", [60.0, 26.0])])), none);
}

#[test]
fn lines_that_are_held_elsewhere_are_no_contact() {
    let named = || vec![text("K1", [49.0, 26.0])];
    // The name changes nothing.
    let same = |lines: &[&[(usize, Point, Point)]]| all(&sheet(&lines.concat(), named())) == all(&sheet(&lines.concat(), Vec::new()));
    assert!(!same(&[&BARS]));
    // The double line of a table or a box, one side of it, a line in the gap, the next cell of a battery.
    assert!(same(&[&BARS, &[(302, [40.0, 28.0], [60.0, 28.0]), (303, [40.0, 32.0], [60.0, 32.0])]]));
    assert!(same(&[&BARS, &[(302, [50.0, 28.0], [52.0, 28.0])]]));
    assert!(same(&[&BARS, &[(302, [51.0, 29.0], [51.0, 31.0])]]));
    assert!(same(&[&BARS[..3], &[(302, [53.5, 28.0], [53.5, 32.0])]]));
    // A conductor that runs through both, one off the middle, none at all.
    for conductors in [&[(0, [10.0, 30.0], [90.0, 30.0])][..], &[(0, [10.0, 31.0], [50.0, 31.0]), (100, [52.0, 31.0], [90.0, 31.0])], &[]] {
        assert!(same(&[&BARS[..2], conductors]), "{conductors:?}");
    }
    // Two terminals side by side.
    let mut page = sheet(&[(0, [10.0, 30.0], [49.2, 30.0]), (100, [52.8, 30.0], [90.0, 30.0])], named());
    page.paths.extend([(300, 50.0), (301, 52.0)].map(|(z, x)| Path { segments: vec![Segment::Circle { c: [x, 30.0], r: 0.8 }], ..line(z, [0.0; 2], [0.0; 2]) }));
    let nameless = Page { texts: Vec::new(), ..page.clone() };
    assert_eq!(all(&page), all(&nameless));
}

#[test]
fn only_devices_with_contacts_have_such_names() {
    for s in ["CR1", "1CR", "12CR-3", "K1", "-K12", "KM3", "=A+B-S1", "SB2", "1M", "M1", "LS4", "1OL", "K1/3", "CR1.2"] {
        assert!(names_contact(s), "{s}");
    }
    for s in ["C1", "CR", "M", "L1", "X1", "R1", "10", "10uF", "24V", "PE", "KEY1", "K1A", "", "-", "START", "K123456"] {
        assert!(!names_contact(s), "{s}");
    }
    for s in ["C1", "-C12", "CAP3", "10uF", "4.7 nF", "100µF"] {
        assert!(names_capacitor(s), "{s}");
    }
    for s in ["CR1", "1C", "OF", "uF", "C", "CC1"] {
        assert!(!names_capacitor(s), "{s}");
    }
}
