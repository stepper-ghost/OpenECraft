use super::*;
use crate::page::Bookmark;

/// The names two sheets give their ends: for each its place, its name, its references and whether its arrow leaves.
type Mark<'a> = (Point, &'a str, &'a [&'a str], bool);

fn joined(titles: [&str; 2], ends: [&[Mark]; 2]) -> Vec<Option<String>> {
    let names = both(titles, ends).names;
    ends.iter().enumerate().flat_map(|(p, all)| (0..all.len()).map(move |k| (p, k))).map(|k| names.get(&k).cloned()).collect()
}

fn both(titles: [&str; 2], ends: [&[Mark]; 2]) -> Joined {
    let bookmarks = titles.iter().enumerate().map(|(k, t)| Bookmark { title: t.to_string(), page: Some(k), level: 0 }).collect();
    let page = || Page { width: 420.0, height: 297.0, texts: (0..10).map(|k| Text { text: k.to_string(), at: [20.0 + 40.0 * f64::from(k), 5.0], width: 1.0, size: 2.0, ..Text::default() }).collect(), ..Page::default() };
    let doc = Document { pages: vec![page(), page()], bookmarks, ..Document::default() };
    let drawings: Vec<Option<Drawing>> = ends.iter().map(|all| {
        let interruptions = all.iter().enumerate().map(|(net, (at, name, to, leaves))| Interruption { at: *at, target: to.first().map_or(String::new(), |t| t.to_string()), more: to.iter().skip(1).map(|t| t.to_string()).collect(), name: Some(name.to_string()), net, leaves: *leaves, path: 0, texts: Vec::new() }).collect();
        Some(Drawing { interruptions, ..Drawing::default() })
    }).collect();
    join(&doc, &drawings, &[Kind::Circuit, Kind::Circuit])
}

#[test]
fn ends_of_one_name_that_are_not_joined_may_belong_together() {
    let sheets = ["=A+P/1 Supply", "=A+P/2 Drive"];
    let (a, b, c) = ([380.0, 50.0], [20.0, 50.0], [20.0, 90.0]);
    let open = |a: &[Mark], b: &[Mark]| both(sheets, [a, b]).open.into_iter().map(|o| (o.name, o.ends)).collect::<Vec<_>>();
    // Two that fit, and a reference that leads elsewhere.
    assert_eq!(open(&[(a, "-L1", &["2.0"], true)], &[(b, "-L1", &["1.9"], false), (c, "-L1", &["1.9"], false)]), [("-L1".to_string(), vec![(0, 0), (1, 0), (1, 1)])]);
    assert_eq!(open(&[(a, "-L1", &["2.0"], true)], &[(b, "-L1", &["1.3"], false)]), [("-L1".to_string(), vec![(0, 0), (1, 0)])]);
    // Joined already, of another name, and without one.
    assert!(open(&[(a, "-L1", &["2.0"], true)], &[(b, "-L1", &["1.9"], false)]).is_empty());
    assert!(open(&[(a, "-L1", &["2.0"], true)], &[(b, "-L2", &["1.9"], false)]).is_empty());
    assert!(open(&[(a, "", &["2.0"], true)], &[(b, "", &["1.3"], false)]).is_empty());
}

#[test]
fn ends_with_one_name_and_agreeing_references_are_joined() {
    let sheets = ["=A+P/1 Supply", "=A+P/2 Drive"];
    // Column 9 of the first sheet and column 0 of the second one.
    let (a, b) = ([380.0, 50.0], [20.0, 50.0]);
    let l1 = || Some("=A+P-L1".to_string());
    assert_eq!(joined(sheets, [&[(a, "-L1", &["/2.0"], true)], &[(b, "L1", &["1.9"], false)]]), [l1(), l1()]);
    // Both arrows into the conductor.
    assert_eq!(joined(sheets, [&[(a, "-L1", &["2.0"], false)], &[(b, "-L1", &["1.9"], false)]]), [l1(), l1()]);
    // Another name, a voltage with the other sign, a reference elsewhere, two that fit.
    for (name, to, other) in [("-L2", "1.9", 50.0), ("L2", "1.9", 50.0), ("-L1", "1.3", 50.0)] {
        assert_eq!(joined(sheets, [&[(a, "-L1", &["2.0"], true)], &[([20.0, other], name, &[to], false)]]), [None, None]);
    }
    assert_eq!(joined(sheets, [&[(a, "-24V", &["2.0"], true)], &[(b, "24V", &["1.9"], false)]]), [None, None]);
    assert_eq!(joined(sheets, [&[(a, "-L1", &["2.0"], true)], &[(b, "-L1", &["1.9"], false), ([20.0, 90.0], "-L1", &["1.9"], false)]]), [None, None, None]);
}

#[test]
fn an_end_goes_on_to_all_its_references() {
    let (a, b, c) = ([380.0, 50.0], [20.0, 50.0], [180.0, 50.0]);
    let found = joined(["=A+P/1 Supply", "=A+P/2 Drive"], [&[(a, "L1", &["2.0", "2.4"], true)], &[(b, "L1", &["1.9"], false), (c, "L1", &["1.9"], false)]]);
    assert_eq!(found, vec![Some("L1".to_string()); 3]);
}

#[test]
fn a_reference_may_leave_out_the_part_of_its_own_sheet() {
    let ends: [&[Mark]; 2] = [&[([380.0, 50.0], "-L1", &["+Q/1.0"], true)], &[([20.0, 50.0], "-L1", &["+P/1.9"], false)]];
    assert_eq!(joined(["=A+P/1", "=A+Q/1"], ends), vec![Some("=A+P-L1".to_string()); 2]);
    assert_eq!(joined(["=A+P/1", "=B+Q/1"], ends), [None, None]);
    assert_eq!([completed("+Q", "=A+P").as_deref(), completed("=B", "=A+P").as_deref(), completed("=B+Q", "=A+P").as_deref()], [Some("=A+Q"), Some("=B+P"), None]);
}

#[test]
fn references_name_a_sheet_and_a_column() {
    let to = |r: &str, own: &str| target(r, own).map(|p| format!("{}|{}|{}{}", p.structure, p.sheet, p.column, p.row));
    assert_eq!(to("/2.2", "=S1").as_deref(), Some("=S1|2|2"));
    assert_eq!(to("=.7/06.0", "=S1.1").as_deref(), Some("=S1.7|6|0"));
    assert_eq!(to("+P1/1.6", "").as_deref(), Some("+P1|1|6"));
    assert_eq!(to("3.0", "").as_deref(), Some("|3|0"));
    assert_eq!(to("2.0/A", "").as_deref(), Some("|2|0A"));
    assert_eq!(to("/ 1.2.8", "").as_deref(), Some("|1.2|8"));
    assert_eq!(to("3.a.4", "").as_deref(), Some("|3.a|4"));
    assert_eq!(to("L1", ""), None);
    assert_eq!(to("L1.4", ""), None);
}

#[test]
fn a_title_block_with_cells_names_structure_and_sheet() {
    let block = |cells: &[(f64, f64, &str)]| {
        let texts = cells.iter().map(|(x, y, s)| Text { text: s.to_string(), at: [*x, *y], width: 1.5, size: 1.6, ..Text::default() }).collect();
        structure_block(&Page { width: 297.0, height: 210.0, texts, ..Page::default() })
    };
    let cells = [(262.3, 200.8, "="), (264.5, 200.8, "CC"), (262.3, 203.7, "+"), (264.5, 203.7, "EAA"), (283.5, 206.5, "Page"), (295.4, 206.5, "1.2"), (283.5, 209.3, "Page"), (291.2, 209.3, "8 /"), (293.5, 209.3, "11")];
    assert_eq!(block(&cells), Some(("=CC+EAA".into(), "1.2".into())));
    // Two numbers that stand alone: neither is taken.
    assert_eq!(block(&[&cells[..], &[(280.0, 212.5, "4")]].concat()), None);
}

#[test]
fn bookmarks_name_sheets() {
    assert_eq!(structured("=S1.1&EFS/1 Drive"), Some(("=S1.1".into(), "1".into())));
    assert_eq!(structured("=S1+A/12"), Some(("=S1+A".into(), "12".into())));
    assert_eq!(structured("=S1 drive/2"), None);
    assert_eq!(structured("=S1/2a"), None);
    assert_eq!(structured("=S1/13.a"), Some(("=S1".into(), "13.a".into())));
    assert_eq!(structured("=S1/2.1 Drive"), Some(("=S1".into(), "2.1".into())));
    assert_eq!(structured("=S1/2.1"), Some(("=S1".into(), "2".into())));
}

#[test]
fn a_place_on_the_line_between_two_fields_is_in_both() {
    let marks: Vec<(f64, String)> = (0..4).map(|k| (10.0 + 20.0 * f64::from(k), k.to_string())).collect();
    assert!(in_field(&marks, 20.0, "0") && in_field(&marks, 20.0, "1") && !in_field(&marks, 20.0, "2"));
    assert!(in_field(&marks, 28.0, "1") && !in_field(&marks, 28.0, "0"));
}
