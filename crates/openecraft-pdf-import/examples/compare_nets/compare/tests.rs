use super::*;
use openecraft_import::model::{Connection, Definition, Page, Pin, Placement, Wire};

/// Devices of two points above each other at these places, and wires.
fn plan(devices: &[(&str, f64, f64)], wires: &[&[Point]], scale: f64, offset: Point) -> Source {
    let to = |p: Point| (p.0 * scale + offset.0, p.1 * scale + offset.1);
    let pin = |y: f64| Pin { at: (0.0, y * scale), ..Pin::default() };
    let device = Definition { key: "device".into(), pins: vec![pin(0.0), pin(10.0)], ..Definition::default() };
    let placements = devices.iter().enumerate().map(|(i, (tag, x, y))| Placement { id: format!("d{i}"), definition: "device".into(), at: to((*x, *y)), tag: tag.to_string(), pin_names: vec!["1".into(), "2".into()], ..Placement::default() }).collect();
    let wires = wires.iter().map(|w| Wire { points: w.iter().map(|p| to(*p)).collect(), ..Wire::default() }).collect();
    Source { format: "test".into(), definitions: [("device".to_string(), device)].into(), pages: vec![Page { name: "1".into(), placements, wires, ..Page::default() }], ..Source::default() }
}

const DEVICES: [(&str, f64, f64); 4] = [("K1", 20.0, 40.0), ("K2", 60.0, 40.0), ("K3", 110.0, 40.0), ("K4", 20.0, 90.0)];
/// K1 to K3 on one rail, K4 below K1.
const RAIL: [&[Point]; 5] = [&[(20.0, 20.0), (60.0, 20.0)], &[(60.0, 20.0), (110.0, 20.0)], &[(20.0, 20.0), (20.0, 40.0)], &[(60.0, 20.0), (60.0, 40.0)], &[(110.0, 20.0), (110.0, 40.0)]];
const BELOW: &[Point] = &[(20.0, 50.0), (20.0, 90.0)];

fn wires(more: &[&'static [Point]]) -> Vec<&'static [Point]> {
    RAIL.into_iter().chain(more.iter().copied()).collect()
}

#[test]
fn a_print_in_another_scale_is_the_same() {
    let r = compare(&plan(&DEVICES, &wires(&[BELOW]), 1.0, (0.0, 0.0)), &plan(&DEVICES, &wires(&[BELOW]), 0.7, (3.0, -2.0))).unwrap();
    assert!((r.fit.scale - 0.7).abs() < 1e-6 && dist(r.fit.offset, (3.0, -2.0)) < 1e-3, "{:?}", r.fit);
    assert_eq!((r.sheets, r.plan, r.points, r.found, r.unknown), (Count { right: 3, missing: 0, wrong: 0 }, r.sheets, 8, 8, 0));
    assert_eq!((r.tags.right, r.pins.right), (4, 8));
}

#[test]
fn a_wire_that_is_only_drawn_is_a_missing_connection() {
    let mut got = plan(&DEVICES, &wires(&[]), 1.0, (0.0, 0.0));
    got.pages[0].shapes.push(openecraft_import::model::Shape { kind: "Line".into(), points: BELOW.to_vec(), ..Default::default() });
    let r = compare(&plan(&DEVICES, &wires(&[BELOW]), 1.0, (0.0, 0.0)), &got).unwrap();
    assert_eq!(r.sheets, Count { right: 2, missing: 1, wrong: 0 });
    // One device less: its points are connected with nothing.
    let r = compare(&plan(&DEVICES, &wires(&[BELOW]), 1.0, (0.0, 0.0)), &plan(&DEVICES[..3], &wires(&[BELOW]), 1.0, (0.0, 0.0))).unwrap();
    assert_eq!((r.sheets, r.found, r.wire_only, r.tags.missing), (Count { right: 2, missing: 1, wrong: 0 }, 6, 1, 1));
}

#[test]
fn a_wire_between_two_nets_is_wrong() {
    let across: &[Point] = &[(60.0, 50.0), (20.0, 50.0)];
    let r = compare(&plan(&DEVICES, &wires(&[BELOW]), 1.0, (0.0, 0.0)), &plan(&DEVICES, &wires(&[BELOW, across]), 1.0, (0.0, 0.0))).unwrap();
    assert_eq!(r.sheets, Count { right: 3, missing: 0, wrong: 1 });
    assert!(r.list.iter().any(|l| l.starts_with("WRONG   page 1") && l.contains("K2:2")), "{:?}", r.list);
}

#[test]
fn a_wrong_connection_within_a_symbol_is_told_apart() {
    let solution = plan(&DEVICES, &wires(&[BELOW]), 1.0, (0.0, 0.0));
    let found = |more: &'static [Point]| {
        let r = compare(&solution, &plan(&DEVICES, &wires(&[BELOW, more]), 1.0, (0.0, 0.0))).unwrap();
        (r.sheets, r.within_symbol)
    };
    // From one point of K2 to the other, and from K2 to K1.
    assert_eq!(found(&[(60.0, 40.0), (60.0, 50.0)]), (Count { right: 3, missing: 0, wrong: 1 }, 1));
    assert_eq!(found(&[(60.0, 50.0), (20.0, 50.0)]), (Count { right: 3, missing: 0, wrong: 1 }, 0));
}

#[test]
fn a_connection_the_import_has_without_a_wire_counts() {
    let solution = plan(&DEVICES, &wires(&[BELOW]), 1.0, (0.0, 0.0));
    let got = |format: &str, a: (&str, usize), b: (&str, usize)| {
        let mut got = Source { format: format.into(), ..plan(&DEVICES, &wires(&[]), 1.0, (0.0, 0.0)) };
        got.connections.push(Connection { id: "c".into(), a: (a.0.into(), a.1), b: (b.0.into(), b.1), ..Connection::default() });
        let r = compare(&solution, &got).unwrap();
        assert_eq!((r.without_wire, r.points, r.found), (1, 8, 8));
        (r.sheets, r.plan)
    };
    let (all, one_less, wrong) = (Count { right: 3, missing: 0, wrong: 0 }, Count { right: 2, missing: 1, wrong: 0 }, Count { right: 2, missing: 1, wrong: 1 });
    assert_eq!(got("pdf", ("d0", 1), ("d3", 0)), (all, all));
    assert_eq!(got("pdf", ("d0", 1), ("d1", 1)), (wrong, wrong));
    // The table of a file that has wires says nothing about its drawing.
    assert_eq!(got("test", ("d0", 1), ("d3", 0)), (one_less, one_less));
}

#[test]
fn an_invented_device_is_unknown() {
    let more = [&DEVICES[..], &[("K9", 85.0, 20.0)]].concat();
    let r = compare(&plan(&DEVICES, &wires(&[BELOW]), 1.0, (0.0, 0.0)), &plan(&more, &wires(&[BELOW]), 1.0, (0.0, 0.0))).unwrap();
    assert_eq!((r.sheets.wrong, r.unknown), (0, 2));
}

#[test]
fn a_wrong_name_is_told_apart_from_none() {
    let mut got = plan(&DEVICES, &wires(&[BELOW]), 1.0, (0.0, 0.0));
    got.pages[0].placements[0].tag = "-K1".into();
    got.pages[0].placements[1].tag.clear();
    got.pages[0].placements[2].tag = "K7".into();
    let r = compare(&plan(&DEVICES, &wires(&[BELOW]), 1.0, (0.0, 0.0)), &got).unwrap();
    assert_eq!(r.tags, Count { right: 2, missing: 1, wrong: 1 });
}

#[test]
fn another_drawing_is_not_compared() {
    let mut solution = plan(&DEVICES, &wires(&[BELOW]), 1.0, (0.0, 0.0));
    let mut got = solution.clone();
    solution.pages.push(solution.pages[0].clone());
    got.pages.push(Page { name: "2".into(), ..Page::default() });
    let r = compare(&solution, &got).unwrap();
    assert!(r.pages[0].count.is_some() && r.pages[1].count.is_none());
    // A print without a line of the solution.
    assert!(compare(&solution, &plan(&DEVICES, &[], 1.0, (0.0, 0.0))).is_err());
}

#[test]
fn a_print_may_have_another_order_and_leave_pages_out() {
    let more: &[Point] = &[(75.0, 100.0), (150.0, 100.0)];
    let (first, second) = (plan(&DEVICES, &wires(&[BELOW]), 1.0, (0.0, 0.0)), plan(&DEVICES[..3], &wires(&[more]), 1.0, (0.0, 0.0)));
    let (mut solution, mut got) = (first.clone(), second.clone());
    solution.pages.extend(second.pages.clone());
    got.pages.extend(first.pages.clone());
    let count = |s: &Source, g: &Source| compare(s, g).unwrap().pages.iter().map(|p| p.count).collect::<Vec<_>>();
    assert_eq!(count(&solution, &got), [Some(Count { right: 3, missing: 0, wrong: 0 }), Some(Count { right: 2, missing: 0, wrong: 0 })]);
    assert_eq!(count(&solution, &first), [Some(Count { right: 3, missing: 0, wrong: 0 }), None]);
}

#[test]
fn a_table_of_connections_is_laid_on_the_print_by_its_points() {
    let mut solution = plan(&DEVICES, &[], 1.0, (0.0, 0.0));
    let end = |id: usize, pin: usize| (format!("d{id}"), pin);
    solution.connections = [(end(0, 0), end(1, 0)), (end(1, 0), end(2, 0)), (end(0, 1), end(3, 0))].into_iter().map(|(a, b)| Connection { a, b, ..Connection::default() }).collect();
    let open: [&[Point]; 2] = [&[(60.0, 50.0), (60.0, 80.0)], &[(110.0, 50.0), (110.0, 80.0)]];
    let r = compare(&solution, &plan(&DEVICES, &wires(&[BELOW, open[0], open[1]]), 0.7, (3.0, -2.0))).unwrap();
    assert!((r.fit.scale - 0.7).abs() < 0.002, "{:?}", r.fit);
    assert_eq!((r.sheets, r.found), (Count { right: 3, missing: 0, wrong: 0 }, 8));
}

#[test]
fn a_wrong_wire_is_found_without_a_device_at_it() {
    // The rail and the wire below are joined, and no device of the import shows it.
    let across: &[Point] = &[(60.0, 40.0), (75.0, 40.0), (75.0, 90.0), (20.0, 90.0)];
    let r = compare(&plan(&DEVICES, &wires(&[BELOW]), 1.0, (0.0, 0.0)), &plan(&[], &wires(&[BELOW, across]), 1.0, (0.0, 0.0))).unwrap();
    assert_eq!((r.sheets, r.plan.wrong), (Count { right: 0, missing: 3, wrong: 1 }, 1));
    assert_eq!((r.wires, r.wires_found, r.wires_unknown), (6, 6, 3));
}

#[test]
fn a_crossing_is_no_connection() {
    let level: &[Point] = &[(5.0, 70.0), (50.0, 70.0)];
    let both = plan(&DEVICES, &wires(&[BELOW, level]), 1.0, (0.0, 0.0));
    let r = compare(&both, &both).unwrap();
    assert_eq!((r.sheets, r.wires_unknown), (Count { right: 3, missing: 0, wrong: 0 }, 0));
}

#[test]
fn a_connection_at_the_other_end_of_a_short_line_is_the_same() {
    let mut out = DEVICES;
    out[3].2 = 87.0;
    let short: &[Point] = &[(20.0, 50.0), (20.0, 87.0)];
    let r = compare(&plan(&out, &wires(&[short]), 1.0, (0.0, 0.0)), &plan(&DEVICES, &wires(&[BELOW]), 1.0, (0.0, 0.0))).unwrap();
    assert_eq!(r.sheets, Count { right: 3, missing: 0, wrong: 0 });
    // Not where no wire of the import leads there.
    let r = compare(&plan(&out, &wires(&[short]), 1.0, (0.0, 0.0)), &plan(&DEVICES, &wires(&[&[(20.0, 50.0), (20.0, 80.0)]]), 1.0, (0.0, 0.0))).unwrap();
    assert_eq!(r.sheets, Count { right: 2, missing: 1, wrong: 0 });
}

#[test]
fn a_connection_of_another_symbol_on_the_wire_is_not_the_same() {
    let body = |y: f64| Graphic::Path { points: vec![(-2.0, y), (2.0, y)], closed: false, filled: false, dashed: false, width: 0.25, color: None };
    let mut out = DEVICES;
    out[3].2 = 87.0;
    let short: &[Point] = &[(20.0, 50.0), (20.0, 87.0)];
    let of = |more: Option<Graphic>| {
        let mut solution = plan(&out, &wires(&[short]), 1.0, (0.0, 0.0));
        solution.definitions.get_mut("device").unwrap().graphics = [body(0.0), body(10.0)].into_iter().chain(more).collect();
        compare(&solution, &plan(&DEVICES, &wires(&[BELOW]), 1.0, (0.0, 0.0))).unwrap().sheets
    };
    // The symbol has no line from its connection to that of the import; with one they are the same.
    assert_eq!(of(None), Count { right: 2, missing: 1, wrong: 0 });
    let leg = Graphic::Path { points: vec![(0.0, 0.0), (0.0, 10.0)], closed: false, filled: false, dashed: false, width: 0.25, color: None };
    assert_eq!(of(Some(leg)), Count { right: 3, missing: 0, wrong: 0 });
}

#[test]
fn a_dash_in_the_function_of_a_page_is_not_that_of_the_tag() {
    let named = |tags: [&str; 4], function: &str| {
        let mut p = plan(&DEVICES, &wires(&[BELOW]), 1.0, (0.0, 0.0));
        p.pages[0].function = function.into();
        p.pages[0].placements.iter_mut().zip(tags).for_each(|(q, t)| q.tag = t.into());
        p
    };
    let solution = named(["=Supply A-B-F1", "=Supply A-B-F2", "=Supply A-B-F3", "=Supply A-B-F4"], "Supply A-B");
    let r = compare(&solution, &named(["-F1", "F2", "-F9", ""], "")).unwrap();
    assert_eq!(r.tags, Count { right: 2, missing: 1, wrong: 1 });
}

#[test]
fn a_device_of_another_place_is_not_the_same() {
    let other = |got: &str| elsewhere("=S1+A1-K1", "-K1", got);
    assert!(other("=S1+A2-K1") && other("+A2-K1") && other("=S2-K1") && other("+5V-K1"));
    // The same, what the sheet leaves out, and a tag that differs otherwise.
    assert!(!other("=S1+A1-K1") && !other("-K1") && !other("K1") && !other("+A1-K1") && !other("=S1-K1") && !other("+A2-K2"));
    assert!(!elsewhere("-K1", "-K1", "+A2-K1"));
    let named = |tags: [&str; 4]| {
        let mut p = plan(&DEVICES, &wires(&[BELOW]), 1.0, (0.0, 0.0));
        (p.pages[0].function, p.pages[0].location) = ("S1".into(), "A1".into());
        p.pages[0].placements.iter_mut().zip(tags).for_each(|(q, t)| q.tag = t.into());
        p
    };
    let solution = named(["=S1+A1-K1", "=S1+A1-K2", "=S1+A1-K3", "=S1+A1-K4"]);
    let r = compare(&solution, &named(["=S1+A1-K1", "-K2", "+A1-K3", "=S1+A2-K4"])).unwrap();
    assert_eq!(r.tags, Count { right: 3, missing: 0, wrong: 1 });
}

#[test]
fn a_terminal_drawn_as_a_device_has_a_strip_and_a_number() {
    let mut solution = plan(&DEVICES, &wires(&[BELOW]), 1.0, (0.0, 0.0));
    let mut got = solution.clone();
    for (k, (tag, strip, number)) in [("-X1:7", "-X1", "7"), ("-X1:8", "-X1", ""), ("-9", "-X2", "9")].into_iter().enumerate() {
        solution.pages[0].placements[k].tag = tag.into();
        got.pages[0].placements[k].tag = strip.into();
        got.pages[0].placements[k].label = number.into();
    }
    let r = compare(&solution, &got).unwrap();
    assert_eq!((r.tags, r.strips), (Count { right: 1, missing: 0, wrong: 0 }, Count { right: 2, missing: 0, wrong: 0 }));
    assert_eq!(r.numbers, Count { right: 2, missing: 1, wrong: 0 });
}

#[test]
fn where_a_conductor_goes_on_is_no_device() {
    assert!(is_reference("-1L/2.2") && is_reference("=A1-GND/=B1/1.4"));
    assert!(!is_reference("-K1") && !is_reference("-F1/F2") && !is_reference("-7H2/C.1"));
}

#[test]
fn wires_drawn_another_way_are_compared_by_their_points() {
    let rail: [&[Point]; 6] = [&[(20.0, 32.0), (60.0, 32.0)], &[(60.0, 32.0), (110.0, 32.0)], &[(20.0, 32.0), (20.0, 40.0)], &[(60.0, 32.0), (60.0, 40.0)], &[(110.0, 32.0), (110.0, 40.0)], BELOW];
    let open: [&[Point]; 2] = [&[(60.0, 50.0), (60.0, 80.0)], &[(110.0, 50.0), (110.0, 80.0)]];
    let r = compare(&plan(&DEVICES, &rail, 1.0, (0.0, 0.0)), &plan(&DEVICES, &wires(&[BELOW, open[0], open[1]]), 1.0, (0.0, 0.0))).unwrap();
    assert_eq!((r.sheets, r.found), (Count { right: 3, missing: 0, wrong: 0 }, 8));
}

/// K1 with a wire up to `y` and an interruption at `end`.
fn with_end(y: f64, end: Point, label: &str) -> Source {
    let up: &[Point] = &[(20.0, 40.0), (20.0, y)];
    let mut out = plan(&DEVICES, &[&wires(&[BELOW])[..], &[up]].concat(), 1.0, (0.0, 0.0));
    out.definitions.insert("end".into(), Definition { key: "end".into(), function: Function::Interruption, pins: vec![Pin::default()], ..Definition::default() });
    out.pages[0].placements.push(Placement { id: "end".into(), definition: "end".into(), at: end, label: label.into(), ..Placement::default() });
    out
}

#[test]
fn a_name_with_the_number_of_its_net_is_the_printed_one() {
    let of = |expected: &str, found: &str| compare(&with_end(10.0, (20.0, 10.0), expected), &with_end(10.0, (20.0, 10.0), found)).unwrap().interruptions;
    assert_eq!(of("-24V", "24V#2"), Count { right: 1, missing: 0, wrong: 0 });
    assert_eq!(of("L#2", "L#2"), Count { right: 1, missing: 0, wrong: 0 });
    for found in ["0V#2", "24V#a", "24V2"] {
        assert_eq!(of("24V", found), Count { right: 0, missing: 0, wrong: 1 }, "{found}");
    }
    // Without a name in the solution there is nothing to compare.
    assert_eq!(of("?421", "24V"), Count::default());
}

#[test]
fn an_interruption_may_stand_in_its_arrow() {
    let of = |end: Point| compare(&with_end(9.0, (20.0, 9.0), "24V"), &with_end(10.0, end, "24V")).unwrap().interruptions;
    assert_eq!(of((20.0, 10.0)).right, 1);
    // Beside the conductor, and too far away.
    assert_eq!(compare(&with_end(10.0, (21.0, 10.0), "24V"), &with_end(10.0, (20.0, 10.0), "24V")).unwrap().interruptions.right, 0);
    assert_eq!(compare(&with_end(8.0, (20.0, 8.0), "24V"), &with_end(10.0, (20.0, 10.0), "24V")).unwrap().interruptions.right, 0);
}

#[test]
fn names_the_solution_does_not_have_are_not_missing() {
    let mut solution = plan(&DEVICES, &wires(&[BELOW]), 1.0, (0.0, 0.0));
    solution.pages[0].placements[0].pin_names = vec!["?1".into(), "XA:?2".into()];
    solution.pages[0].placements[1].pin_names = vec!["?A".into(), "2".into()];
    let got = plan(&DEVICES, &wires(&[BELOW]), 1.0, (0.0, 0.0));
    let r = compare(&solution, &got).unwrap();
    assert_eq!(r.pins, Count { right: 5, missing: 0, wrong: 1 });
    // A terminal without a strip in both; one the import invents is wrong.
    let strips = |found: &str| {
        let (mut solution, mut got) = (solution.clone(), got.clone());
        for (src, tag) in [(&mut solution, ""), (&mut got, found)] {
            src.definitions.insert("terminal".into(), Definition { key: "terminal".into(), function: Function::Terminal, ..src.definitions["device"].clone() });
            let q = &mut src.pages[0].placements[0];
            (q.definition, q.tag, q.label) = ("terminal".into(), tag.into(), "1".into());
        }
        compare(&solution, &got).unwrap().strips
    };
    assert_eq!([strips(""), strips("-X1")], [Count::default(), Count { right: 0, missing: 0, wrong: 1 }]);
}

#[test]
fn the_number_of_a_terminal_is_compared_without_its_strip() {
    let numbers = |expected: &str, found: &str| {
        let mut srcs = [expected, found].map(|label| {
            let mut src = plan(&DEVICES, &wires(&[BELOW]), 1.0, (0.0, 0.0));
            src.definitions.insert("terminal".into(), Definition { key: "terminal".into(), function: Function::Terminal, ..src.definitions["device"].clone() });
            let q = &mut src.pages[0].placements[0];
            (q.definition, q.tag, q.label) = ("terminal".into(), "-X2".into(), label.into());
            src
        }).into_iter();
        compare(&srcs.next().unwrap(), &srcs.next().unwrap()).unwrap().numbers
    };
    let (right, wrong) = (Count { right: 1, missing: 0, wrong: 0 }, Count { right: 0, missing: 0, wrong: 1 });
    assert_eq!([numbers("+S1-X2:30", "30"), numbers("-X2:30", "31"), numbers("7", "7"), numbers("7", "8")], [right, wrong, right, wrong]);
    // Without a number in the solution there is nothing to compare.
    assert_eq!([numbers("?7", ""), numbers("?7", "7")], [Count::default(), Count::default()]);
}

#[test]
fn a_print_is_laid_by_whole_lines_and_not_by_the_most_frequent_offset() {
    // Three lines one below the other; the print has four more of the same length, all 5 mm further to the right, one of
    // them beside the second line: there both offsets lay lines on each other.
    let level = |y: f64, x: f64| (true, y, x, x + 10.0);
    let upright = (false, 60.0, 0.0, 50.0);
    let solution = [level(0.0, 20.0), level(20.0, 20.0), level(40.0, 20.0), upright];
    let print = [&solution[..], &[20.0, 80.0, 90.0, 100.0].map(|y| level(y, 25.0))].concat();
    let found = fits(&[(&solution[..], &print[..])])[0];
    assert!((found.scale - 1.0).abs() < 1e-6 && found.offset.0.abs() < 1e-6 && found.offset.1.abs() < 1e-6, "{} {:?}", found.scale, found.offset);
}

#[test]
fn points_nothing_is_connected_with_need_no_line() {
    // As the free side of a terminal: no line of the print ends at the lower points of K2, K3 and K4.
    let mut solution = plan(&DEVICES, &[], 1.0, (0.0, 0.0));
    let end = |id: usize, pin: usize| (format!("d{id}"), pin);
    solution.connections = [(end(0, 0), end(1, 0)), (end(1, 0), end(2, 0)), (end(0, 1), end(3, 0))].into_iter().map(|(a, b)| Connection { a, b, ..Connection::default() }).collect();
    let r = compare(&solution, &plan(&DEVICES, &wires(&[BELOW]), 1.0, (0.0, 0.0))).unwrap();
    assert_eq!((r.pages[0].count.is_some(), r.sheets), (true, Count { right: 3, missing: 0, wrong: 0 }));
    // Connected points need one: the two level lines of the rail are at three of the five at most.
    let r = compare(&solution, &plan(&DEVICES, &RAIL[..2], 1.0, (0.0, 0.0)));
    assert!(r.is_err() || r.is_ok_and(|r| r.pages[0].count.is_none()));
}

type Rows = (Vec<(&'static str, f64, f64)>, Vec<Vec<Point>>);

/// Sixteen devices in rows that are 5 mm apart, their conductors as the print has them.
fn rows() -> Rows {
    let devices: Vec<(&str, f64, f64)> = (0..16).map(|k| ("", 20.0 + 13.0 * f64::from(k % 4) + 3.0 * f64::from(k / 4), 20.0 + 31.0 * f64::from(k / 4) + 5.0 * f64::from(k % 3))).collect();
    // Each lower point with the upper one of a device in the next row, no two in one line, and open ends above and below.
    let mut wires: Vec<Vec<Point>> = (0..12).map(|k| {
        let ((_, x, y), (_, u, v)) = (devices[k], devices[if k % 4 < 3 { k + 5 } else { k + 1 }]);
        let level = v - 4.0 - 1.5 * (k % 4) as f64;
        vec![(x, y + 10.0), (x, level), (u, level), (u, v)]
    }).collect();
    wires.extend(devices[..4].iter().map(|d| vec![(d.1, d.2), (d.1, d.2 - 12.0)]));
    wires.extend(devices[12..].iter().map(|d| vec![(d.1, d.2 + 10.0), (d.1, d.2 + 22.0)]));
    (devices, wires)
}

fn plan_of(devices: &[(&str, f64, f64)], wires: &[Vec<Point>], scale: f64, offset: Point) -> Source {
    plan(devices, &wires.iter().map(|w| &w[..]).collect::<Vec<_>>(), scale, offset)
}

#[test]
fn a_fit_a_step_beside_goes_to_the_place_of_the_connection_points() {
    let (devices, wires) = rows();
    let points: Vec<Point> = devices.iter().flat_map(|d| [(d.1, d.2), (d.1, d.2 + 10.0)]).collect();
    let print: Vec<Line> = wires.iter().flat_map(|w| w.windows(2).map(|w| (w[0], w[1]))).collect();
    let ends = Places::of(&print);
    let right = Fit { scale: 1.0, offset: (0.0, 0.0) };
    for offset in [(0.0, 5.0), (0.0, -5.0), (3.0, 0.0)] {
        let found = stepped(Fit { offset, ..right }, &[(&points[..], &ends)]);
        assert!(dist(found.offset, (0.0, 0.0)) < 0.01 && (found.scale - 1.0).abs() < 1e-3, "{found:?}");
    }
    // The right one stays, and so does one no other is clearly better than.
    assert_eq!(stepped(right, &[(&points[..], &ends)]), right);
    let beside = Fit { offset: (0.0, 5.0), ..right };
    assert_eq!(stepped(beside, &[(&points[..6], &ends)]), beside);
}

#[test]
fn a_page_may_have_a_scale_of_its_own() {
    let (devices, wires) = rows();
    let (mut solution, mut got) = (plan_of(&devices, &wires, 1.0, (0.0, 0.0)), plan_of(&devices, &wires, 0.7, (3.0, -2.0)));
    let add = |to: &mut Source, scale: f64, offset: Point| {
        let mut p = plan_of(&devices, &wires, scale, offset);
        // Of a name of its own, or both pages get the points of one of them.
        let device = p.definitions.remove("device").unwrap();
        to.definitions.insert("other".into(), Definition { key: "other".into(), ..device });
        p.pages[0].placements.iter_mut().enumerate().for_each(|(k, q)| (q.id, q.definition) = (format!("e{k}"), "other".into()));
        to.pages.append(&mut p.pages);
    };
    add(&mut solution, 1.0, (0.0, 0.0));
    add(&mut got, 0.9, (7.0, 5.0));
    let r = compare(&solution, &got).unwrap();
    assert_eq!(r.pages.iter().map(|p| p.count.map(|c| (c.right, c.missing, c.wrong))).collect::<Vec<_>>(), [Some((12, 0, 0)); 2]);
}

#[test]
fn a_way_the_print_does_not_have_shows_no_wrong_connection() {
    // The file of the solution has no ways: its reader draws K1 to K4 straight and K2 to K3 at y = 60. On the print the
    // first conductor runs there.
    let own: &[Point] = &[(60.0, 50.0), (60.0, 60.0), (110.0, 60.0), (110.0, 50.0)];
    let first: &[Point] = &[(20.0, 50.0), (20.0, 55.0), (65.0, 55.0), (65.0, 60.0), (105.0, 60.0), (105.0, 85.0), (20.0, 85.0), (20.0, 90.0)];
    let second: &[Point] = &[(60.0, 50.0), (60.0, 120.0), (110.0, 120.0), (110.0, 50.0)];
    let r = compare(&plan(&DEVICES, &wires(&[BELOW, own]), 1.0, (0.0, 0.0)), &plan(&DEVICES, &wires(&[first, second]), 1.0, (0.0, 0.0))).unwrap();
    assert_eq!(r.sheets, Count { right: 4, missing: 0, wrong: 0 });
}

#[test]
fn a_fit_that_lays_all_on_one_place_is_none() {
    // The lengths give a scale of 1, the places do not agree: only the beginnings of two lines lie at one end of the print.
    let solution = [(true, 0.0, 0.0, 10.0), (true, 29.7, 0.0, 41.0), (true, 30.3, 0.0, 37.0), (false, 50.0, 0.0, 20.0)];
    let print = [(true, 30.0, 0.0, 10.0), (false, 90.0, 0.0, 20.0)];
    let found = fits(&[(&solution[..], &print[..])]);
    assert!(found.iter().all(|f| (SCALES.0..=SCALES.1).contains(&f.scale)), "{found:?}");
}

/// The devices, the wires and the other lines of a page.
type Sheet<'a> = (&'a [(&'a str, f64, f64)], &'a [Vec<Point>], Vec<openecraft_import::model::Shape>);

#[test]
fn pages_paired_a_step_beside_are_told_apart_again_in_the_right_place() {
    // Devices above each other with a straight way between them, which the reader of the solution made up.
    let pairs = |tops: &[Point]| -> Rows { (tops.iter().flat_map(|t| [("", t.0, t.1), ("", t.0, t.1 + 40.0)]).collect(), tops.iter().map(|t| vec![(t.0, t.1 + 10.0), (t.0, t.1 + 40.0)]).collect()) };
    // The print has other lines 5 mm beside these ways, most of them a little longer: too far for their ends to say the scale.
    let beside = |way: &[Point], more: f64| openecraft_import::model::Shape { kind: "Line".into(), points: vec![(way[0].0 + 5.0, way[0].1 - more), (way[1].0 + 5.0, way[1].1 + more)], ..Default::default() };
    let (first, second) = (pairs(&[(30.0, 20.0), (50.0, 20.0)]), pairs(&[(30.0, 110.0), (50.0, 110.0)]));
    // The third page has the most: six such pairs and two devices side by side. Its print shows the ways round something.
    let (mut devices, mut made_up) = pairs(&[20.0, 32.0, 44.0, 56.0, 68.0, 80.0].map(|x| (x, 20.0)));
    let round: Vec<Vec<Point>> = made_up.iter().map(|w| w[0].0).map(|x| vec![(x, 30.0), (x, 33.0), (x + 3.0, 33.0), (x + 3.0, 57.0), (x, 57.0), (x, 60.0)]).chain([vec![(20.0, 100.0), (20.0, 95.0), (60.0, 95.0), (60.0, 100.0)]]).collect();
    devices.extend([("", 20.0, 100.0), ("", 60.0, 100.0)]);
    made_up.push(vec![(20.0, 100.0), (60.0, 100.0)]);
    let of = |pages: [Sheet; 3]| {
        let mut all = pages.into_iter().enumerate().map(|(p, (devices, wires, shapes))| {
            let mut s = plan_of(devices, wires, 1.0, (0.0, 0.0));
            s.pages[0].shapes = shapes;
            s.pages[0].placements.iter_mut().for_each(|q| q.id = format!("p{p}{}", q.id));
            s
        });
        let mut out = all.next().unwrap();
        out.pages.extend(all.flat_map(|s| s.pages));
        out
    };
    let solution = of([(&first.0, &first.1, Vec::new()), (&second.0, &second.1, Vec::new()), (&devices, &made_up, Vec::new())]);
    // The first two pages are in the other order there, each with lines beside the ways of the other one.
    let lines = |ways: &[Vec<Point>]| ways.iter().map(|w| beside(w, 1.5)).collect::<Vec<_>>();
    let own = made_up.iter().enumerate().map(|(k, w)| beside(w, if (1..6).contains(&k) { 1.5 } else { 0.0 })).collect();
    let got = of([(&second.0, &second.1, lines(&first.1)), (&first.0, &first.1, lines(&second.1)), (&devices, &round, own)]);
    let r = compare(&solution, &got).unwrap();
    assert!(dist(r.fit.offset, (0.0, 0.0)) < 0.01, "{:?}", r.fit);
    assert_eq!(r.pages.iter().map(|p| p.count.map(|c| (c.right, c.missing, c.wrong))).collect::<Vec<_>>(), [Some((2, 0, 0)), Some((2, 0, 0)), Some((7, 0, 0))]);
}

#[test]
fn points_stand_at_the_ends_of_wires_and_not_at_those_of_symbols_a_step_beside() {
    let (devices, wires) = rows();
    let points: Vec<Point> = devices.iter().flat_map(|d| [(d.1, d.2), (d.1, d.2 + 10.0)]).collect();
    let mut print: Vec<Line> = points.iter().map(|p| (*p, *p)).collect();
    // The symbols have a line that ends 5 mm below almost each point.
    print.extend(points[2..].iter().map(|p| ((p.0, p.1 + 5.0), (p.0 + 1.3, p.1 + 6.7))));
    let ends_of_wires: Vec<Point> = wires.iter().flat_map(|w| [w[0], w[w.len() - 1]]).collect();
    let right = Fit { scale: 1.0, offset: (0.0, 0.0) };
    let below = Fit { offset: (0.0, 5.0), ..right };
    // By all lines neither place is clearly better.
    assert_eq!(stepped(below, &[(&points[..], &Places::of(&print))]), below);
    let found = stepped(below, &[(&points[..], &Places::with(&print, &ends_of_wires))]);
    assert!(dist(found.offset, right.offset) < 0.01, "{found:?}");
}

/// The pages of all, each symbol with a name of its own.
fn book(pages: &[Source]) -> Source {
    let mut out = pages[0].clone();
    out.pages = pages.iter().flat_map(|s| s.pages.clone()).collect();
    for (p, page) in out.pages.iter_mut().enumerate() {
        page.placements.iter_mut().for_each(|q| q.id = format!("{p}{}", q.id));
    }
    out
}

#[test]
fn pages_drawn_alike_are_told_apart_by_their_tags() {
    let other = [("K5", 20.0, 40.0), ("K6", 60.0, 40.0), ("K7", 110.0, 40.0), ("K8", 20.0, 90.0)];
    let page = |d: &[(&str, f64, f64)]| plan(d, &wires(&[BELOW]), 1.0, (0.0, 0.0));
    // The first page of the solution is not in the print.
    let solution = book(&[plan(&[], &[], 1.0, (0.0, 0.0)), page(&DEVICES), page(&other)]);
    let r = compare(&solution, &book(&[page(&DEVICES), page(&other)])).unwrap();
    assert_eq!((r.tags.right, r.tags.wrong), (8, 0));
}

#[test]
fn pages_are_paired_as_is_best_for_all_of_them() {
    let page = |heights: &[f64]| -> Vec<Line> { heights.iter().map(|h| ((0.0, *h), (20.0, *h))).collect() };
    // All lines of the second page are on the first one of the print too.
    let ours = [page(&[0.0, 5.0, 10.0, 15.0, 20.0]), page(&[50.0, 55.0, 60.0, 65.0, 70.0])];
    let theirs = [page(&[0.0, 5.0, 10.0, 15.0, 50.0, 55.0, 60.0, 65.0, 70.0]), page(&[20.0, 50.0, 55.0, 60.0, 65.0])];
    let fit = Fit { scale: 1.0, offset: (0.0, 0.0) };
    assert_eq!(matching(fit, &ours, &theirs, &[]), [Some((0.8, 0)), Some((0.8, 1))]);
    // In the other order as well: the number says little.
    let turned = [theirs[1].clone(), theirs[0].clone()];
    assert_eq!(matching(fit, &ours, &turned, &[]), [Some((0.8, 1)), Some((0.8, 0))]);
    // A page of its own number that has a little less stays with it, a page without wires has none.
    let twice = [page(&[0.0, 5.0]), page(&[50.0, 55.0])];
    assert_eq!(matching(fit, &[Vec::new(), ours[1].clone()], &[ours[1].clone(), ours[1].clone()], &[]), [None, Some((1.0, 1))]);
    assert_eq!(matching(fit, &twice, &[twice[1].clone(), twice[0].clone()], &[]), [Some((1.0, 1)), Some((1.0, 0))]);
}

#[test]
fn a_page_is_told_by_its_points_on_lines_that_go_on_there() {
    let (devices, ways) = rows();
    let first = || plan_of(&devices, &ways, 1.0, (0.0, 0.0));
    // The reader of the solution made up ways round something; the print has one straight line past the points.
    let columns = [20.0, 35.0, 50.0, 65.0, 80.0, 95.0];
    let pairs: Vec<(&str, f64, f64)> = columns.iter().flat_map(|x| [("", *x, 20.0), ("", *x, 60.0)]).collect();
    let round: Vec<Vec<Point>> = columns.iter().map(|x| vec![(*x, 30.0), (*x, 33.0), (x + 3.0, 33.0), (x + 3.0, 57.0), (*x, 57.0), (*x, 60.0)]).collect();
    let solution = book(&[first(), plan_of(&pairs, &round, 1.0, (0.0, 0.0))]);
    let print = |aside: f64| {
        let lines: Vec<Vec<Point>> = columns.iter().map(|x| vec![(x + aside, 12.0), (x + aside, 77.0)]).collect();
        compare(&solution, &book(&[first(), plan_of(&[], &lines, 1.0, (0.0, 0.0))])).unwrap()
    };
    let r = print(0.0);
    assert_eq!((r.pages[1].count.map(|c| c.right + c.missing), r.pages[1].connections), (Some(6), 6));
    assert_eq!(r.left, Left::default());
    // Beside the points it is another drawing: what is left out is told.
    let r = print(6.0);
    assert!(r.pages[1].count.is_none());
    assert_eq!(r.left, Left { pages: 1, connections: 6, without_wire: 0, of_pdf: vec![(2, 6)] });
}

#[test]
fn points_joined_with_those_the_solution_does_not_have_are_told_apart() {
    let mut out = DEVICES.to_vec();
    out.push(("K9", 60.0, 90.0));
    let more: &[Point] = &[(60.0, 50.0), (60.0, 90.0)];
    let r = compare(&plan(&DEVICES, &wires(&[BELOW]), 1.0, (0.0, 0.0)), &plan(&out, &wires(&[BELOW, more]), 1.0, (0.0, 0.0))).unwrap();
    assert_eq!((r.unknown, r.unknown_joined, r.unknown_with_known, r.sheets.wrong), (2, 1, 1, 0));
}

#[test]
fn a_page_stays_with_its_number_when_another_one_has_hardly_more() {
    let page = |count: usize| -> Vec<Line> { (0..count).map(|h| ((0.0, 5.0 * h as f64), (20.0, 5.0 * h as f64))).collect() };
    let fit = Fit { scale: 1.0, offset: (0.0, 0.0) };
    let ours = [Vec::new(), page(25)];
    assert_eq!(matching(fit, &ours, &[page(25), page(24)], &[]), [None, Some((0.96, 1))]);
    assert_eq!(matching(fit, &ours, &[page(25), page(20)], &[]), [None, Some((1.0, 0))]);
}

#[test]
fn a_page_in_a_scale_of_its_own_is_found_by_its_points() {
    let (devices, ways) = rows();
    let first = || plan_of(&devices, &ways, 1.0, (0.0, 0.0));
    // The reader of the solution made up ways round something; the print has straight lines and is smaller.
    let places: Vec<(f64, f64, f64)> = [20.0, 37.0, 50.0, 69.0, 80.0, 101.0].into_iter().enumerate().map(|(k, x)| (x, 30.0 + k as f64, 60.0 + 2.0 * k as f64)).collect();
    let pairs: Vec<(&str, f64, f64)> = places.iter().flat_map(|(x, a, b)| [("", *x, a - 10.0), ("", *x, *b)]).collect();
    let round: Vec<Vec<Point>> = places.iter().map(|&(x, a, b)| vec![(x, a), (x, a + 3.0), (x + 6.0, a + 3.0), (x + 6.0, b - 3.0), (x, b - 3.0), (x, b)]).collect();
    let solution = book(&[first(), plan_of(&pairs, &round, 1.0, (0.0, 0.0))]);
    let straight: Vec<Vec<Point>> = places.iter().map(|&(x, a, b)| vec![(x, a), (x, b)]).collect();
    let r = compare(&solution, &book(&[first(), plan_of(&[], &straight, 0.7, (7.0, 5.0))])).unwrap();
    assert_eq!(r.pages[1].count.map(|c| c.right + c.missing), Some(6));
    assert_eq!(r.left, Left::default());
}

/// A table of connections alone: each device with the next one.
fn in_a_row(devices: &[(&str, f64, f64)]) -> Source {
    plan(devices, &[], 1.0, (0.0, 0.0))
}

/// A project of these sheets whose connections are a table.
fn with_table(sheets: Vec<Source>) -> Source {
    let mut out = book(&sheets);
    for (p, page) in out.pages.iter_mut().enumerate() {
        page.placements.iter_mut().for_each(|q| q.id = format!("p{p}{}", q.id));
        for (n, pair) in page.placements.windows(2).enumerate() {
            out.connections.push(Connection { id: format!("p{p}c{n}"), a: (pair[0].id.clone(), 1), b: (pair[1].id.clone(), 0), page: page.name.clone(), ..Connection::default() });
        }
    }
    out
}

#[test]
fn a_page_full_of_lines_says_nothing_of_the_scale() {
    // Uneven places on three sheets, and a list in front of them with a line at each step.
    let places = |k: usize| -> Vec<(&'static str, f64, f64)> { (0..9).map(|n| ("K", 20.0 + 37.0 * n as f64 + 1.3 * (n * n % 7) as f64, 40.0 + 11.7 * ((n * (k + 2)) % 9) as f64)).collect() };
    let sheets: Vec<Vec<(&str, f64, f64)>> = (0..3).map(places).collect();
    let solution = with_table(std::iter::once(in_a_row(&[])).chain(sheets.iter().map(|d| in_a_row(d))).collect());
    let print = |d: &Vec<(&'static str, f64, f64)>| {
        let wires: Vec<Vec<Point>> = d.windows(2).map(|w| vec![(w[0].1, w[0].2 + 10.0), (w[1].1, w[0].2 + 10.0), (w[1].1, w[1].2)]).collect();
        plan_of(d, &wires, 1.0, (1.0, 6.0))
    };
    let steps: Vec<Vec<Point>> = (0..90).flat_map(|x| (0..60).map(move |y| vec![(10.0 + 1.2 * f64::from(x), 10.0 + 1.2 * f64::from(y)), (10.9 + 1.2 * f64::from(x), 10.0 + 1.2 * f64::from(y))])).collect();
    let got = book(&std::iter::once(plan_of(&[], &steps, 1.0, (0.0, 0.0))).chain(sheets.iter().map(print)).collect::<Vec<_>>());
    let r = compare(&solution, &got).unwrap();
    assert!((r.fit.scale - 1.0).abs() < 0.003, "{:?}", r.fit);
    assert!(r.pages[1..].iter().all(|p| p.count.is_some()));
}

#[test]
fn an_arrow_without_lines_in_the_import_has_a_cross_at_its_place() {
    let mut got = plan_of(&[("K1", 20.0, 40.0)], &[], 1.0, (0.0, 0.0));
    got.definitions.insert("arrow".into(), Definition { key: "arrow".into(), function: Function::Interruption, pins: vec![Pin::default()], ..Definition::default() });
    got.pages[0].placements.push(Placement { id: "a".into(), definition: "arrow".into(), at: (20.0, 90.0), label: "L1".into(), ..Placement::default() });
    let lines = at_ends(&got, &got.pages[0]);
    // Of the arrow alone, and a point of the solution a little within it lies on one of them, on each side.
    assert_eq!(lines.len(), 2);
    for p in [(20.0, 91.0), (20.0, 89.0), (21.0, 90.0), (19.0, 90.0)] {
        assert!(lines.iter().any(|(a, b)| a.0 <= p.0 && p.0 <= b.0 && a.1 <= p.1 && p.1 <= b.1), "{p:?}");
    }
}
