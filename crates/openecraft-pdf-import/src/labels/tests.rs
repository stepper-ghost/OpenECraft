use super::*;

fn arrow(texts: &[(&str, f64, f64, f64)], tip: Point, dir: Point) -> Option<(String, Vec<String>)> {
    let texts: Vec<Text> = texts.iter().map(|(s, x, y, size)| Text { text: s.to_string(), at: [*x, *y], width: 0.55 * size * s.len() as f64, size: *size, ..Text::default() }).collect();
    let label = at_arrow(tip, &lines(&texts), &texts, tip, dir)?;
    Some((label.name.unwrap_or_default(), std::iter::once(label.target).chain(label.more).filter(|t| !t.is_empty()).collect()))
}

fn says(name: &str, targets: &[&str]) -> Option<(String, Vec<String>)> {
    Some((name.to_string(), targets.iter().map(|t| t.to_string()).collect()))
}

#[test]
fn the_name_on_the_axis_and_the_reference_below_it_are_those_of_the_arrow() {
    let up = [0.0, -1.0];
    // A name without a sign, its reference without a slash, below the point of an arrow at the lower end of a conductor.
    assert_eq!(arrow(&[("L1", 42.3, 31.2, 3.1), ("4.1", 42.5, 34.0, 2.2)], [44.0, 27.0], up), says("L1", &["4.1"]));
    // Several places, and a sheet put in later.
    assert_eq!(arrow(&[("L1", 42.3, 31.2, 3.1), ("4.1", 42.5, 34.0, 2.2), ("5.a.2", 42.5, 36.5, 2.2)], [44.0, 27.0], up), says("L1", &["4.1", "5.a.2"]));
    // One above and one below the name: not clear which it is.
    assert_eq!(arrow(&[("4.7", 42.5, 28.2, 2.0), ("L1", 42.3, 31.2, 3.1), ("4.1", 42.5, 34.0, 2.2)], [40.0, 30.0], [-1.0, 0.0]), says("L1", &[]));
}

#[test]
fn the_reference_of_the_conductor_beside_is_not_taken() {
    // Two level conductors, their labels right of the points of the arrows, the lower one without a reference.
    let texts = [("L1", 52.0, 50.8, 2.5), ("/4.1", 55.5, 50.8, 2.0), ("L2", 52.0, 53.8, 2.5)];
    let left = [-1.0, 0.0];
    assert_eq!(arrow(&texts, [51.0, 50.0], left), says("L1", &["/4.1"]));
    assert_eq!(arrow(&texts, [51.0, 53.0], left).map(|t| t.1), Some(Vec::new()));
}

#[test]
fn a_reference_names_a_sheet_and_a_column() {
    for s in ["4.1", "/3.a.2", "=K1/2.1", "=K1+S1 / 2.1", "2.0/A", "203.20305"] {
        assert!(sheet_reference(s), "{s}");
    }
    for s in ["L1", "4", "+24/1.5", "K1.4", "2.1/kW", "1.123456", "11-A1"] {
        assert!(!sheet_reference(s), "{s}");
    }
}

#[test]
fn a_reference_may_end_with_the_letter_of_a_row() {
    assert_eq!(before_row(" 2.0/A"), Some(("2.0", "A")));
    assert!(refers("12.3/H") && !refers("2Q1/B") && !refers("1.5/kW"));
    assert!(lettered("+24") && !lettered("+") && !lettered("24"));
}

#[test]
fn the_letter_of_a_row_may_stand_behind_a_colon() {
    assert_eq!([before_row("4.9:A"), before_row("/10.3:I"), before_row("=K1/2.0:B")], [Some(("4.9", "A")), Some(("/10.3", "I")), Some(("=K1/2.0", "B"))]);
    for s in ["X1/2.0:A", "4.9:a", "4.9:12", "K4.9:A", "4:A", "4.9:AB"] {
        assert_eq!(before_row(s), None, "{s}");
    }
    assert!(is_reference("4.9:A") && sheet_reference("/10.3:I") && target_first("4.9:A / L1"));
    assert!(!is_reference("-X1:A") && !sheet_reference("-X1.4:A"));
    assert_eq!(placed("+P1 /1.6:A").as_deref(), Some("+P1/1.6:A"));
    // The reference in front of the name at an arrow into the conductor, and behind it at one out of it.
    assert_eq!(arrow(&[("4.9:A", 40.0, 50.6, 2.2), ("/", 47.0, 50.6, 2.2), ("L1", 49.0, 51.0, 3.1)], [55.0, 50.0], [1.0, 0.0]), says("L1", &["4.9:A"]));
    assert_eq!(arrow(&[("L1", 52.0, 51.0, 3.1), ("/", 56.2, 50.6, 2.2), ("5.0:A", 58.2, 50.6, 2.2)], [51.0, 50.0], [-1.0, 0.0]), says("L1", &["5.0:A"]));
}

#[test]
fn a_sign_with_a_reference_is_the_name_of_a_pole() {
    let at = |sign: &str, more: &[(&str, f64, f64, f64)]| arrow(&[&[(sign, 52.0, 51.0, 3.1)][..], more].concat(), [51.0, 50.0], [-1.0, 0.0]);
    let to = [("/", 54.5, 50.6, 2.2), ("15.0", 56.5, 50.6, 2.2)];
    assert_eq!(at("+", &to), says("+", &["15.0"]));
    assert_eq!(at("-", &to), says("-", &["15.0"]));
    // Alone it tells nothing.
    assert_eq!(at("-", &[]), None);
}

#[test]
fn the_texts_of_an_arrow_into_the_conductor_stand_at_its_tail() {
    // The conductor begins at the tail of the arrow at x = 50, its point is 4 mm farther.
    let read = |all: &[(&str, f64)]| {
        // The name is lower than its reference, as in a larger type.
        let texts: Vec<Text> = all.iter().map(|(s, x)| Text { text: s.to_string(), at: [*x, if *s == "L1" { 51.0 } else { 50.6 }], width: 1.5 * s.len() as f64, size: 2.5, ..Text::default() }).collect();
        at_arrow([50.0, 50.0], &lines(&texts), &texts, [54.0, 50.0], [1.0, 0.0]).map(|l| (l.name.unwrap_or_default(), l.target))
    };
    assert_eq!(read(&[("1.3", 37.0), ("/", 42.2), ("L1", 44.5)]), Some(("L1".to_string(), "1.3".to_string())));
    // Farther than a name stands from its arrow.
    assert_ne!(read(&[("1.3", 34.0), ("/", 39.2), ("L1", 41.5)]), Some(("L1".to_string(), "1.3".to_string())));
}

#[test]
fn a_name_and_a_smaller_reference_off_its_baseline_are_one_text() {
    let t = |text: &str, x: f64, y: f64, width: f64| Text { text: text.into(), at: [x, y], width, size: 2.0, ..Text::default() };
    let lines = lines(&[t("+24VDC", 20.0, 50.41, 8.0), t("/", 28.6, 50.15, 0.6), t("4.0", 29.8, 50.15, 2.0)]);
    assert_eq!(lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["+24VDC / 4.0"]);
    let label = at_end([18.0, 49.7], &lines, [18.0, 49.7]).unwrap();
    assert_eq!((label.name.as_deref(), label.target.as_str()), (Some("+24VDC"), "4.0"));
    assert!(is_structure("+S1") && !is_structure("+24VDC"));
}

#[test]
fn a_sheet_and_a_column_behind_a_word_are_a_reference() {
    let t = |text: &str| Text { text: text.into(), at: [20.0, 50.0], width: 12.0, size: 2.0, ..Text::default() };
    let read = |text: &str| lines(&[t(text)])[0].text.clone();
    assert_eq!([read("VERS 045-2"), read("from 3-12")], ["/045.2", "/3.12"]);
    assert_eq!([read("DE 24-A"), read("TYP 045-2"), read("045-2")], ["DE 24-A", "TYP 045-2", "045-2"]);
}

#[test]
fn a_field_named_by_its_row_and_column_is_a_reference() {
    let t = |text: &str| Text { text: text.into(), at: [20.0, 50.0], width: 12.0, size: 2.0, ..Text::default() };
    let read = |text: &str| lines(&[t(text)])[0].text.clone();
    assert_eq!([read("11-A1"), read("/38.C12")], ["11.1/A", "38.12/C"]);
    assert_eq!([read("1-X123"), read("-A1"), read("11-1A"), read("38.C1")], ["1-X123", "-A1", "11-1A", "38.C1"]);
}

#[test]
fn a_reference_in_the_line_of_an_open_end_stands_for_an_arrow() {
    let texts = |all: &[(&str, f64, f64, f64)]| -> Vec<Text> { all.iter().map(|(s, x, y, angle)| Text { text: s.to_string(), at: [*x, *y], width: 0.6 * 2.5 * s.len() as f64, size: 2.5, angle: *angle, sure: true, ..Text::default() }).collect() };
    let read = |all: &[(&str, f64, f64, f64)], p: Point, dir: Point| {
        let texts = texts(all);
        beyond_end(p, &lines(&texts), &texts, dir).map(|l| (l.target, l.name.unwrap_or_default()))
    };
    let (right, left) = ([1.0, 0.0], [-1.0, 0.0]);
    let says = |t: &str, n: &str| Some((t.to_string(), n.to_string()));
    // The conductor begins at (20, 50) and leads to the right, its name is above it; the reference is 6 mm long.
    assert_eq!(read(&[("/1.8", 12.6, 51.25, 0.0), ("L41", 21.0, 49.2, 0.0)], [20.0, 50.0], right), says("/1.8", "L41"));
    // It ends at (80, 50) and comes from the left.
    assert_eq!(read(&[("/2.1", 81.4, 51.25, 0.0)], [80.0, 50.0], left).map(|l| l.0), Some("/2.1".to_string()));
    // Off the line, too far away, on the conductor itself, no reference, and one that is written across.
    for other in [("/1.8", 12.6, 49.2, 0.0), ("/1.8", 9.0, 51.25, 0.0), ("/1.8", 21.0, 51.25, 0.0), ("L18", 12.6, 51.25, 0.0), ("1.8", 12.6, 51.25, 0.0), ("/1.8", 19.0, 53.0, -90.0)] {
        assert_eq!(read(&[other], [20.0, 50.0], right), None, "{other:?}");
    }
    // Two of them: not clear which is meant.
    assert_eq!(read(&[("/1.8", 12.6, 51.25, 0.0), ("/1.9", 12.6, 51.3, 0.0)], [20.0, 50.0], right), None);
}

#[test]
fn names_on_conductors_close_under_each_other_are_not_those_of_the_next_one() {
    // The names stand on their conductors, the references in line with them beyond the arrows.
    let right = [("L1", 45.5, 49.5, 2.5), ("L2", 45.5, 52.0, 2.5), ("L3", 45.5, 54.5, 2.5), ("2.1", 51.5, 50.75, 2.5), ("4.1", 51.5, 53.25, 2.5), ("4.2", 51.5, 55.75, 2.5)];
    for (k, (name, to)) in [("L1", "2.1"), ("L2", "4.1"), ("L3", "4.2")].into_iter().enumerate() {
        assert_eq!(arrow(&right, [50.0, 50.0 + 2.5 * k as f64], [-1.0, 0.0]), says(name, &[to]));
    }
    let left = [("L1", 50.5, 49.5, 2.5), ("L2", 50.5, 52.0, 2.5), ("1.8", 43.3, 50.75, 2.5), ("1.7", 43.3, 53.25, 2.5)];
    assert_eq!([50.0, 52.5].map(|y| arrow(&left, [50.0, y], [1.0, 0.0])), [says("L1", &["1.8"]), says("L2", &["1.7"])]);
}

#[test]
fn a_line_of_a_ladder_diagram_stands_at_the_end_of_a_conductor() {
    assert_eq!(["to 1105", "From 200019", "to 5", "to the left", "from 10-2", "vers 1105"].map(ladder_line), [Some((1105, true)), Some((200019, false)), None, None, None, None]);
    let text = |text: &str, at: Point, angle: f64| Text { text: text.to_string(), at, width: 8.0, size: 2.0, angle, ..Text::default() };
    let texts = [text("to 1105", [31.5, 29.5], 0.0), text("+24VDC", [31.5, 32.0], 0.0), text("18AWG", [30.5, 36.0], 270.0), text("to 1230", [60.0, 29.5], 0.0)];
    let label = |broken: bool| at_ladder_line([30.0, 30.0], &lines(&texts), &texts, broken).map(|(l, leaves)| (l.target, l.name, leaves));
    assert_eq!(label(true), Some(("to 1105".to_string(), Some("+24VDC".to_string()), true)));
    // Without a mark it stands right at the end.
    assert_eq!(label(false), None);
}

/// What each of the arrows at `at` has for a reference in the end, first nearest one each.
fn shared_out(at: &[Point], texts: &[(&str, Point)], angle: f64) -> Vec<String> {
    let texts: Vec<Text> = texts.iter().map(|(s, at)| Text { text: s.to_string(), at: *at, width: 1.2 * s.len() as f64, size: 2.4, angle, ..Text::default() }).collect();
    let lines = lines(&texts);
    let labels: Vec<Label> = at.iter().map(|p| at_end(*p, &lines, *p).unwrap()).collect();
    let ends: Vec<Labelled> = labels.iter().zip(at).enumerate().map(|(net, (l, at))| Labelled { at: *at, target: &l.target, ids: &l.ids, net }).collect();
    let mut out: Vec<String> = labels.iter().map(|l| l.target.clone()).collect();
    for (k, old, new) in own_references(&ends, &lines) {
        assert_eq!(old.text, out[k]);
        out[k] = new.map(|t| t.text.clone()).unwrap_or_default();
    }
    out
}

#[test]
fn arrows_below_each_other_have_each_its_own_reference() {
    let at = [[60.0, 33.0], [60.0, 38.3], [60.0, 43.6]];
    // Each below its arrow, nearer to the next one; the last one farther off.
    let below = [("A1/=C1/1.7", [50.0, 36.2]), ("A2/=C1/1.7", [50.0, 41.5]), ("A3/=C1/1.7", [50.0, 48.4])];
    assert_eq!(shared_out(&at, &below, 0.0), ["A1/=C1/1.7", "A2/=C1/1.7", "A3/=C1/1.7"]);
    // Upright ones beside each other.
    let up = [[93.0, 60.0], [97.7, 60.0]];
    assert_eq!(shared_out(&up, &[("9/12", [95.8, 53.0]), ("9/13", [100.5, 53.0])], -90.0), ["9/12", "9/13"]);
    // One reference for all of them stays that of all.
    assert_eq!(shared_out(&at[..2], &below[..1], 0.0), ["A1/=C1/1.7", "A1/=C1/1.7"]);
}

#[test]
fn a_reference_in_the_line_of_an_arrow_is_not_that_of_the_one_beside() {
    let at = [[60.0, 33.0], [60.0, 37.0], [60.0, 41.0]];
    let texts = [("=K1/1.1", [64.0, 34.2]), ("=K2/2.1", [64.0, 42.2])];
    // The one in the middle has none.
    assert_eq!(shared_out(&at, &texts, 0.0), ["=K1/1.1", "", "=K2/2.1"]);
    // It stands farther away than a reference elsewhere.
    let far = [("=K1/1.1", [64.0, 34.2]), ("=K3/3.1", [70.0, 38.2]), ("=K2/2.1", [64.0, 42.2])];
    assert_eq!(shared_out(&at, &far, 0.0), ["=K1/1.1", "=K3/3.1", "=K2/2.1"]);
}

#[test]
fn a_field_in_brackets_and_the_name_are_those_of_the_conductor_in_their_row() {
    // Conductors close under each other, each with an arrow; the field stands before the name or behind it.
    let text = |s: &str, x: f64, y: f64, width: f64| Text { text: s.to_string(), at: [x, y], width, size: 2.6, sure: true, ..Text::default() };
    let right = [text("START / (2C)", 103.0, 51.0, 18.0), text("0V_IO / (4C)", 103.0, 56.3, 17.0)];
    let says = |texts: &[Text], p: Point, tip: Point, dir: Point| at_arrow(p, &lines(texts), texts, tip, dir).map(|l| (l.name.unwrap_or_default(), l.target, l.ids.len()));
    let (into, back) = ([-1.0, 0.0], [1.0, 0.0]);
    assert_eq!(says(&right, [100.0, 50.0], [98.0, 50.0], into), Some(("START".to_string(), "(2C)".to_string(), 1)));
    assert_eq!(says(&right, [100.0, 55.3], [98.0, 55.3], into), Some(("0V_IO".to_string(), "(4C)".to_string(), 1)));
    // In three pieces to the left of the conductor.
    let left = [text("(8F)", 20.0, 51.0, 5.0), text("/", 25.6, 51.0, 1.0), text("0V_IO", 27.2, 51.0, 9.0), text("(5E)", 20.0, 45.7, 5.0), text("/", 25.6, 45.7, 1.0), text("RUN", 27.2, 45.7, 9.0)];
    assert_eq!(says(&left, [39.5, 50.0], [41.5, 50.0], back), Some(("0V_IO".to_string(), "(8F)".to_string(), 3)));
    assert_eq!(says(&left, [39.5, 44.7], [41.5, 44.7], back), Some(("RUN".to_string(), "(5E)".to_string(), 3)));
    // An end without a text of its own does not take the one of the next conductor.
    assert_eq!(says(&right, [100.0, 60.6], [98.0, 60.6], into), None);
}

#[test]
fn only_a_column_and_a_row_in_brackets_are_a_field() {
    assert_eq!(with_field("START / (2C)"), Some(("START", "(2C)")));
    assert_eq!(with_field("(12F) / 24V_IO"), Some(("24V_IO", "(12F)")));
    // A voltage, a size, two fields, no name, no `/` between the two.
    for s in ["X1 / (10V2)", "X1 / (2,5)", "(2C) / (4C)", "(2C) / 12", "START (2C)", "VR (10V)", "A / B / (2C)", "X1 / (123A)"] {
        assert_eq!(with_field(s), None, "{s}");
    }
}

/// Which of the arrows lose or change the reference they were given: each arrow with its net and that reference, and the
/// texts with their angles.
fn changed(arrows: &[(Point, usize, usize)], texts: &[(&str, Point, f64)]) -> Vec<(usize, Option<String>)> {
    let texts: Vec<Text> = texts.iter().map(|(s, at, angle)| Text { text: s.to_string(), at: *at, width: 1.2 * s.len() as f64, size: 2.4, angle: *angle, ..Text::default() }).collect();
    let lines = lines(&texts);
    let ends: Vec<Labelled> = arrows.iter().map(|(at, net, t)| {
        let given = lines.iter().find(|l| l.ids == [*t]).unwrap();
        Labelled { at: *at, target: &given.text, ids: &given.ids, net: *net }
    }).collect();
    own_references(&ends, &lines).into_iter().map(|(k, _, new)| (k, new.map(|t| t.text.clone()))).collect()
}

#[test]
fn only_arrows_of_several_nets_in_one_row_share_out_their_references() {
    let (a, b) = ([60.0, 33.0], [60.0, 37.0]);
    let first = ("=K1/1.1", [64.0, 34.2], 0.0);
    assert_eq!(changed(&[(a, 0, 0), (b, 1, 0)], &[first]), [(1, None)]);
    // Two ends of one net, and one that stands in another row.
    assert!(changed(&[(a, 0, 0), (b, 0, 0)], &[first]).is_empty());
    assert!(changed(&[(a, 0, 0), ([65.0, 37.0], 1, 0)], &[first]).is_empty());
    // Two references of the same wording are two.
    assert!(changed(&[(a, 0, 0), ([60.0, 41.0], 1, 1)], &[first, ("=K1/1.1", [64.0, 42.2], 0.0)]).is_empty());
}

#[test]
fn an_arrow_gets_no_text_that_is_not_for_it() {
    let arrows = [([60.0, 33.0], 0, 0), ([60.0, 37.0], 1, 0)];
    let first = ("=K1/1.1", [64.0, 34.2], 0.0);
    assert_eq!(changed(&arrows, &[first, ("=K3/3.1", [64.0, 38.2], 0.0)]), [(1, Some("=K3/3.1".to_string()))]);
    // A name, an upright reference, and that of an arrow elsewhere.
    assert_eq!(changed(&arrows, &[first, ("MOTOR", [64.0, 38.2], 0.0)]), [(1, None)]);
    assert_eq!(changed(&arrows, &[first, ("=K3/3.1", [64.0, 38.2], 90.0)]), [(1, None)]);
    let elsewhere = [&arrows[..], &[([80.0, 37.0], 2, 1)]].concat();
    assert_eq!(changed(&elsewhere, &[first, ("=K3/3.1", [70.0, 38.2], 0.0)]), [(1, None)]);
}

#[test]
fn references_below_their_arrows_are_shared_out_only_when_all_stand_off_alike() {
    let arrows = [([60.0, 33.0], 0, 0), ([60.0, 38.3], 1, 0)];
    let with = |y: f64| changed(&arrows, &[("A1/=C1/1.7", [50.0, 36.2], 0.0), ("A2/=C1/1.7", [50.0, y], 0.0)]);
    assert_eq!(with(41.5), [(1, Some("A2/=C1/1.7".to_string()))]);
    assert!(with(45.8).is_empty());
}

#[test]
fn a_field_in_brackets_beside_the_row_of_a_conductor_is_near_its_end() {
    let says = |x: f64, y: f64, angle: f64| {
        let text = Text { text: "START / (2C)".into(), at: [x, y], width: 18.0, size: 2.6, angle, ..Text::default() };
        at_end([100.0, 50.0], &lines(&[text]), [98.0, 50.0]).is_some()
    };
    assert!(says(106.0, 51.0, 0.0) && says(101.0, 53.5, 0.0));
    assert!(!says(103.0, 56.0, 0.0) && !says(106.0, 51.0, 90.0));
}

#[test]
fn a_label_may_have_its_reference_first_or_none() {
    let says = |s: &str| {
        let text = Text { text: s.into(), at: [103.0, 51.0], width: 14.0, size: 2.6, ..Text::default() };
        at_end([100.0, 50.0], &lines(&[text]), [98.0, 50.0]).map(|l| (l.target, l.name.unwrap_or_default()))
    };
    assert_eq!(says("2.1 / -L0:2B"), Some(("2.1".to_string(), "-L0:2B".to_string())));
    assert_eq!(says("-N1 /"), Some((String::new(), "-N1".to_string())));
}

#[test]
fn a_bracket_without_a_column_and_a_name_with_more_parts_are_no_field() {
    for s in ["X1 / (AC)", "A/B / (2C)", "X(1) / (2C)"] {
        assert_eq!(with_field(s), None, "{s}");
    }
}

#[test]
fn a_reference_far_along_the_row_of_an_arrow_is_not_its_own() {
    let with = |x: f64| changed(&[([60.0, 33.0], 0, 0), ([60.0, 37.0], 1, 0)], &[("=K1/1.1", [64.0, 34.2], 0.0), ("=K3/3.1", [x, 38.2], 0.0)]);
    assert_eq!((with(74.0), with(77.0)), (vec![(1, Some("=K3/3.1".to_string()))], vec![(1, None)]));
}

#[test]
fn only_the_references_written_as_those_of_a_row_are_shared_out_in_it() {
    let arrows = [([60.0, 33.0], 0, 0), ([60.0, 38.3], 1, 0)];
    let texts = [("A1/=C1/1.7", [50.0, 36.2], 0.0), ("A2/=C1/1.7", [50.0, 41.5], 0.0), ("=K3/3.1", [66.0, 42.0], 90.0)];
    let second = [(1, Some("A2/=C1/1.7".to_string()))];
    assert_eq!(changed(&arrows, &texts[..2]), second);
    // An upright one beside them, with and without its arrow.
    assert_eq!(changed(&arrows, &texts), second);
    assert_eq!(changed(&[&arrows[..], &[([60.0, 43.6], 2, 2)]].concat(), &texts), second);
    // An arrow in line with its own reference above them.
    let above = [([60.0, 25.0], 2, 2), arrows[0], arrows[1]];
    assert_eq!(changed(&above, &[texts[0], texts[1], ("=K3/3.1", [62.0, 26.2], 0.0)]), [(2, Some("A2/=C1/1.7".to_string()))]);
}

#[test]
fn a_reference_given_to_an_arrow_of_another_row_as_well_stays_with_all() {
    assert!(changed(&[([60.0, 33.0], 0, 0), ([60.0, 37.0], 1, 0), ([66.0, 37.0], 2, 0)], &[("=K1/1.1", [64.0, 34.2], 0.0)]).is_empty());
}

#[test]
fn turned_references_over_each_other_are_kept() {
    let t = |text: &str, y: f64| Text { text: text.into(), at: [50.0, y], width: 1.6, size: 2.0, angle: 90.0, ..Text::default() };
    // Each follows the other, as both ways are tried.
    assert_eq!(lines(&[t("/1", 50.0), t("/2", 52.0)]).iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["/1 /2"]);
}

#[test]
fn thousands_of_texts_are_joined_in_time() {
    let t = |text: &str, x: f64, y: f64, angle: f64| Text { text: text.into(), at: [x, y], width: 1.6, size: 2.0, angle, ..Text::default() };
    let level = (0..30_000).map(|_| t("A", 50.0, 50.0, 0.0));
    let turned = (0..10_000).map(|k| t("/1", 50.0 + f64::from(k % 100), 50.0 + f64::from(k / 100), 90.0));
    let texts: Vec<Text> = level.chain(turned).collect();
    let started = std::time::Instant::now();
    let mut ids: Vec<usize> = lines(&texts).into_iter().flat_map(|l| l.ids).collect();
    ids.sort_unstable();
    assert!(ids.iter().copied().eq(0..40_000), "{} texts", ids.len());
    assert!(started.elapsed() < openecraft_base::timing::limit(std::time::Duration::from_secs(5)), "{:?}", started.elapsed());
}

#[test]
fn a_reference_at_the_same_place_beside_each_arrow_belongs_to_it() {
    // Arrows below each other, every reference 4.8 below its arrow, but each nearer to the next arrow where one follows.
    let arrows = [[60.0, 30.0], [60.0, 35.7], [60.0, 46.3], [60.0, 54.2]];
    let text = |s: &str, y: f64| Text { text: s.to_string(), at: [56.0, y], width: 20.0, size: 2.4, ..Text::default() };
    let all = [text("A/=C1/1.1", 34.8), text("B/=C1/1.2", 40.5), text("C/=C1/1.3", 51.1), text("D/=C1/1.4", 59.0), text("E/=C1/1.5", 43.7)];
    let given = |texts: &[Text], had: &[usize]| {
        let lines = lines(texts);
        let of = |t: usize| lines.iter().find(|l| l.ids == [t]).unwrap();
        let ends: Vec<Labelled> = had.iter().enumerate().map(|(k, t)| Labelled { at: arrows[k], target: &of(*t).text, ids: &of(*t).ids, net: k }).collect();
        steady_references(&ends, &lines).into_iter().map(|(k, old, new)| (k, old.ids[0], new.map(|t| t.ids[0]))).collect::<Vec<_>>()
    };
    // The third took the one between, the fourth that of the third; its own is left over.
    assert_eq!(given(&all, &[0, 1, 4, 2]), [(2, 4, Some(2)), (3, 2, Some(3))]);
    // With its own at each nothing changes, and with nothing left over neither.
    assert!(given(&all, &[0, 1, 2, 3]).is_empty());
    assert!(given(&all[..3], &[0, 1, 2]).is_empty());
    // Two arrows alone with a text at the same place may be chance.
    assert!(given(&all[2..4], &[0, 0]).is_empty());
}

#[test]
fn a_column_behind_a_slash_is_read_as_one_behind_a_point() {
    let read = |texts: &[(&str, f64, f64)]| {
        let texts: Vec<Text> = texts.iter().map(|(s, x, w)| Text { text: s.to_string(), at: [*x, 20.0], width: *w, size: 2.5, ..Text::default() }).collect();
        with_points(&texts).iter().map(|t| t.text.clone()).collect::<Vec<_>>()
    };
    assert_eq!(read(&[("=K1/2/1", 10.0, 8.0), ("/ 4/7", 40.0, 5.0), ("/ =K1+S1/2/1", 70.0, 9.0)]), ["=K1/2.1", "/ 4.7", "/ =K1+S1/2.1"]);
    assert_eq!(read(&[("3/7", 10.0, 4.0), ("/", 14.7, 1.0), ("2L1", 16.4, 6.0)]), ["3.7", "/", "2L1"]);
    // Alone it may be anything, and the slash of another text tells nothing.
    assert_eq!(read(&[("3/7", 10.0, 4.0), ("/", 24.0, 1.0)]), ["3/7", "/"]);
    for s in ["=K1/2", "+24/1/5", "/K1/2", "L1/2/3", "/1/234567", "1/2/3"] {
        assert_eq!(read(&[(s, 10.0, 8.0)]), [s]);
    }
}

#[test]
fn the_name_at_the_tail_of_an_arrow_into_the_conductor_is_its_name() {
    // The conductor begins at (37, 30) within the arrow, whose point is at (39, 30).
    let found = |tip: f64, x: f64| {
        let text = [Text { text: "2L1".into(), at: [x, 31.3], width: 8.0, size: 3.7, ..Text::default() }];
        at_arrow([37.0, 30.0], &[], &text, [tip, 30.0], [1.0, 0.0]).and_then(|l| l.name)
    };
    assert_eq!(found(39.0, 25.9), Some("2L1".into()));
    // Far from the arrow, or from one that leads out of it.
    assert_eq!(found(39.0, 22.0), None);
    assert_eq!(found(37.0, 23.9), None);
}
