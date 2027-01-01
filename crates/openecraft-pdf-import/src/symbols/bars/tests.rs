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

#[test]
fn a_slash_goes_through_the_middle_from_one_bar_to_the_other() {
    let gap = [50.0, 28.0, 52.0, 32.0];
    let is = |a: Point, b: Point| is_slash((a, b), gap, 1);
    assert!(is([50.0, 32.0], [52.0, 28.0]) && is([50.0, 28.0], [52.0, 32.0]) && is([48.5, 33.0], [53.5, 27.0]));
    // Off the middle to the side and upwards, too steep, too flat and too long.
    assert!(!is([50.8, 32.0], [52.8, 28.0]) && !is([50.0, 31.0], [52.0, 27.0]));
    assert!(!is([50.6, 32.0], [51.4, 28.0]) && !is([50.0, 30.4], [52.0, 29.6]));
    assert!(!is([46.0, 34.0], [56.0, 26.0]));
}

#[test]
fn a_value_is_digits_before_the_farad() {
    assert!(names_capacitor("2,2 uF") && !names_capacitor("1K2NF") && !names_capacitor("3RD MF"));
}

/// The bars with these changes of the page, named as a contact: whether they are one.
fn named_contact(change: impl Fn(&mut Page)) -> bool {
    let mut page = sheet(&BARS, vec![text("CR1", [49.0, 26.0])]);
    change(&mut page);
    let g = found(&page).0;
    g.is_some_and(|g| g.1 == [[50.0, 30.0], [52.0, 30.0]] && g.2 == 2)
}

#[test]
fn the_bars_of_a_contact_are_two_open_lines_of_one_pen() {
    assert!(named_contact(|_| {}));
    // Dashed, filled, apart from the drawing, and one in another width.
    assert!(!named_contact(|p| (0..2).for_each(|k| p.paths[k].stroke.as_mut().unwrap().dash = vec![1.0, 1.0])));
    assert!(!named_contact(|p| (0..2).for_each(|k| p.paths[k].fill = Some([0; 3]))));
    assert!(!named_contact(|p| (0..2).for_each(|k| p.paths[k].role = Role::Apart)));
    assert!(!named_contact(|p| p.paths[1].stroke.as_mut().unwrap().width = 0.7));
}

#[test]
fn the_name_of_a_contact_can_be_seen_and_stands_at_its_bars() {
    assert!(!named_contact(|p| p.texts[0].hidden = true));
    assert!(!named_contact(|p| p.texts[0].role = Role::Apart));
    assert!(!named_contact(|p| p.texts[0].at[0] = 40.0));
    // That of a capacitor that cannot be seen says nothing.
    assert!(named_contact(|p| p.texts.push(Text { hidden: true, ..text("C1", [49.0, 36.0]) })));
}

#[test]
fn bars_with_something_between_or_behind_them_are_no_contact() {
    let with = |l: (usize, Point, Point)| named_contact(|p| p.paths.push(line(l.0, l.1, l.2)));
    // A short line and a letter in the gap, which may be hidden, and two slashes.
    assert!(!with((400, [51.0, 29.5], [51.0, 30.5])));
    assert!(!named_contact(|p| p.texts.push(Text { width: 0.6, ..text("+", [50.7, 31.0]) })));
    assert!(named_contact(|p| p.texts.push(Text { width: 0.6, hidden: true, ..text("+", [50.7, 31.0]) })));
    assert!(!named_contact(|p| p.paths.extend([line(400, [50.0, 32.0], [52.0, 28.0]), line(440, [50.0, 28.0], [52.0, 32.0])])));
    // A third bar as long as both, and a longer plate behind a free bar.
    assert!(!with((302, [54.0, 28.0], [54.0, 32.0])));
    let free = |l: Option<(Point, Point)>| {
        let lines = [&BARS[..3], &l.map(|l| (302, l.0, l.1)).into_iter().collect::<Vec<_>>()].concat();
        found(&sheet(&lines, vec![text("CR1", [49.0, 26.0])])).0.is_some()
    };
    assert!(free(None) && !free(Some(([53.5, 26.5], [53.5, 33.5]))));
}

#[test]
fn a_leg_of_a_contact_is_short_open_and_level_with_it() {
    // At the left bar a line in a width of its own, and the conductor from its end on.
    let leg = |from: Point, filled: bool| named_bars(|p| {
        p.paths[2] = line(0, [10.0, 30.0], from);
        let mut l = line(302, from, [50.0, 30.0]);
        l.stroke.as_mut().unwrap().width = 0.7;
        l.fill = filled.then_some([0; 3]);
        p.paths.push(l);
    });
    assert!(leg([46.0, 30.0], false));
    assert!(!leg([43.0, 30.0], false) && !leg([46.0, 30.0], true) && !leg([46.0, 28.0], false));
    // The conductor ends at the bar from the other side, through it.
    assert!(!named_bars(|p| p.paths[2] = line(0, [50.0, 30.0], [51.0, 30.0])));
}

/// The same, with any two connections.
fn named_bars(change: impl Fn(&mut Page)) -> bool {
    let mut page = sheet(&BARS, vec![text("CR1", [49.0, 26.0])]);
    change(&mut page);
    found(&page).0.is_some_and(|g| g.1.len() == 2)
}

#[test]
fn a_contact_opens_by_its_own_slash_only() {
    let own = |lines: &[(usize, Point, Point)], paths: &[usize], pins: usize| {
        let paths_of = lines.iter().map(|l| line(l.0, l.1, l.2)).collect();
        let pins = [[50.0, 30.0], [52.0, 30.0], [51.0, 28.0]][..pins].iter().map(|at| Pin { at: *at, wire: None, dir: None }).collect();
        opens(&Page { paths: paths_of, ..Page::default() }, &Group { paths: paths.to_vec(), pins, ..Group::default() })
    };
    let slash = (302, [50.0, 32.0], [52.0, 28.0]);
    let all = |l| [&BARS[..2], &[l]].concat();
    assert_eq!((own(&BARS[..2], &[0, 1], 2), own(&all(slash), &[0, 1], 2)), (Some(false), Some(true)));
    // A slant elsewhere on the sheet, and one between the bars that is no slash.
    assert_eq!(own(&all((302, [80.0, 32.0], [82.0, 28.0])), &[0, 1], 2), Some(false));
    assert_eq!(own(&all((302, [46.0, 34.0], [56.0, 26.0])), &[0, 1], 2), None);
    // A third connection, a line beside the axis, one that does not reach the bars, and a third bar.
    assert_eq!(own(&BARS[..2], &[0, 1], 3), None);
    assert_eq!(own(&all((302, [46.0, 31.0], [50.0, 31.0])), &[0, 1, 2], 2), None);
    assert_eq!(own(&all((302, [44.0, 30.0], [48.0, 30.0])), &[0, 1, 2], 2), None);
    assert_eq!(own(&all((302, [54.0, 28.0], [54.0, 32.0])), &[0, 1, 2], 2), None);
    assert_eq!(own(&all((302, [46.0, 30.0], [50.0, 30.0])), &[0, 1, 2], 2), Some(false));
}
