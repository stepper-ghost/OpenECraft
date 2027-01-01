use super::*;
use crate::page::Bookmark;

/// The names two sheets give their ends: for each its place, its name, its references and whether its arrow leaves.
type Mark<'a> = (Point, &'a str, &'a [&'a str], bool);

fn joined(titles: [&str; 2], ends: [&[Mark]; 2]) -> Vec<Option<String>> {
    let names = both(titles, ends).names;
    ends.iter().enumerate().flat_map(|(p, all)| (0..all.len()).map(move |k| (p, k))).map(|k| names.get(&k).cloned()).collect()
}

fn both(titles: [&str; 2], ends: [&[Mark]; 2]) -> Joined {
    with_links(titles, ends, [&[], &[]])
}

/// The links of a sheet by the places they lie on, with the part of the other sheet they show.
type Shown<'a> = &'a [(Point, Rect)];

fn with_links(titles: [&str; 2], ends: [&[Mark]; 2], links: [Shown; 2]) -> Joined {
    let bookmarks = titles.iter().enumerate().map(|(k, t)| Bookmark { title: t.to_string(), page: Some(k), level: 0 }).collect();
    let page = || Page { width: 420.0, height: 297.0, texts: (0..10).map(|k| Text { text: k.to_string(), at: [20.0 + 40.0 * f64::from(k), 5.0], width: 1.0, size: 2.0, ..Text::default() }).collect(), ..Page::default() };
    let mut doc = Document { pages: vec![page(), page()], bookmarks, ..Document::default() };
    for (k, all) in links.into_iter().enumerate() {
        doc.pages[k].links = all.iter().map(|([x, y], frame)| Link { bounds: [x - 2.0, y - 2.0, x + 2.0, y + 2.0], page: Some(1 - k), frame: Some(*frame), ..Link::default() }).collect();
    }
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
fn a_reference_may_name_the_row_behind_a_colon() {
    assert_eq!(target("=K1/2.0:B", ""), Some(Place { structure: "=K1".into(), sheet: "2".into(), column: "0".into(), row: "B".into() }));
    assert_eq!(target("/ 10.3:I", "=S1").map(|p| (p.structure, p.row)), Some(("=S1".to_string(), "I".to_string())));
    let sheets = ["=A+P/1 Supply", "=A+P/2 Drive"];
    assert_eq!(joined(sheets, [&[([380.0, 50.0], "L1", &["2.0:A"], true)], &[([20.0, 50.0], "L1", &["1.9:A"], false)]]), vec![Some("L1".to_string()); 2]);
}

#[test]
fn the_poles_of_several_circuits_are_not_one_conductor() {
    let sheets = ["=A+P/1 Supply", "=A+P/2 Drive"];
    let ends: [&[Mark]; 2] = [&[([380.0, 50.0], "+", &["2.0"], true), ([380.0, 60.0], "-", &["2.0"], true), ([180.0, 50.0], "+", &["2.4"], true)], &[([20.0, 50.0], "+", &["1.9"], false), ([20.0, 60.0], "-", &["1.9"], false), ([180.0, 50.0], "+", &["1.4"], false)]];
    let [a, b, c] = ["+", "-", "+#2"].map(|n| Some(n.to_string()));
    assert_eq!(joined(sheets, ends), [a.clone(), b.clone(), c.clone(), a, b, c]);
    // One that leads elsewhere is not asked about with those of other circuits.
    let open = both(sheets, [&[([380.0, 50.0], "+", &["7.0"], true)], &[([20.0, 50.0], "+", &["8.9"], false)]]).open;
    assert!(open.is_empty());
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
fn a_text_may_hold_the_word_and_the_number_of_a_sheet() {
    for (text, n) in [("Bl. 1 v. 5", "1"), ("Folio: 8 / 98", "8"), ("Original: Bl. 02 von 9", "2"), ("Seite 7/46", "7"), ("Sheet : 3", "3")] {
        assert_eq!(worded(text).map(|w| w.1), Some(n.to_string()), "{text}");
    }
    for text in ["Folios : 23", "Page", "Sheet metal 3", "Blatt 3 Antrieb", "Sheet 1 2 3"] {
        assert_eq!(worded(text), None, "{text}");
    }
    let structure = |texts: &[&str]| named_structure(&Page { width: 297.0, height: 210.0, texts: texts.iter().map(|s| Text { text: s.to_string(), at: [200.0, 200.0], ..Text::default() }).collect(), ..Page::default() });
    assert_eq!(structure(&["Plant =: =F1.E0", "Place +: +C1"]), Some("=F1.E0".to_string()));
    assert_eq!(structure(&["=F1", "=F2"]), None);
}

#[test]
fn a_name_may_stand_in_front_of_its_reference() {
    assert_eq!(named("2L/3.2"), Some(("2L", "3.2")));
    assert_eq!(named("PE1/=F1.E0/1.2"), Some(("PE1", "=F1.E0/1.2")));
    for s in ["/3.2", "3.2/A", "=F1/3.2", "+P1/1.6", "4/3.2", "2L/A", "8/3D-F7"] {
        assert_eq!(named(s), None, "{s}");
    }
    // Of two ends with the same text on one sheet nothing tells which is meant.
    let sheets = ["=A/1 Supply", "=A/2 Drive"];
    let (a, b) = (([380.0, 50.0], "2L/2.0"), ([20.0, 50.0], "2L/1.9"));
    let with = |texts: &[(usize, &str)]| {
        let mut doc = Document { bookmarks: sheets.iter().enumerate().map(|(k, t)| Bookmark { title: t.to_string(), page: Some(k), level: 0 }).collect(), ..Document::default() };
        for k in 0..2 {
            let own = texts.iter().filter(|t| t.0 == k).enumerate().map(|(n, t)| Text { text: t.1.to_string(), at: [200.0, 100.0 + 10.0 * n as f64], width: 8.0, size: 2.0, ..Text::default() });
            let head = (0..10).map(|k| Text { text: k.to_string(), at: [20.0 + 40.0 * f64::from(k), 5.0], width: 1.0, size: 2.0, ..Text::default() });
            doc.pages.push(Page { width: 420.0, height: 297.0, texts: head.chain(own).collect(), ..Page::default() });
        }
        // Both arrows point away from the conductor.
        let end = |(at, to): (Point, &str)| Some(Drawing { interruptions: vec![Interruption { at, target: to.to_string(), more: Vec::new(), name: None, net: 0, leaves: true, path: 0, texts: Vec::new() }], ..Drawing::default() });
        join(&doc, &[end(a), end(b)], &[Kind::Circuit, Kind::Circuit]).names.into_values().collect::<Vec<_>>()
    };
    assert_eq!(with(&[(0, "2L/2.0"), (1, "2L/1.9")]), ["2L", "2L"]);
    assert!(with(&[(0, "2L/2.0"), (0, "2L/2.0"), (1, "2L/1.9")]).is_empty());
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

/// The frame of 140 mm around a place.
fn around(p: Point) -> Rect {
    [p[0] - 70.0, p[1] - 70.0, p[0] + 70.0, p[1] + 70.0]
}

#[test]
fn a_frame_moved_from_the_edge_of_the_sheet_still_shows_its_place() {
    let sheets = ["=A+P/1 Supply", "=A+P/2 Drive"];
    let (a, b) = ([380.0, 50.0], [20.0, 50.0]);
    let found = |there: Rect, back: Rect| with_links(sheets, [&[(a, "L1", &["2.0"], true)], &[(b, "L1", &["1.9"], false)]], [&[(a, there)], &[(b, back)]]).names.len();
    assert_eq!(found(around(b), around(a)), 2);
    // Moved to the left edge, moved to the right one, cut at both, and the whole sheet.
    assert_eq!(found([0.0, -20.0, 140.0, 120.0], around(a)), 2);
    assert_eq!(found(around(b), [280.0, -20.0, 420.0, 120.0]), 2);
    assert_eq!(found([0.0, 0.0, 90.0, 120.0], [310.0, 0.0, 420.0, 120.0]), 2);
    assert_eq!(found([0.0, 0.0, 420.0, 297.0], around(a)), 2);
    // Not at an edge, another height, and the half of the sheet the place is not in.
    assert_eq!(found([5.0, -20.0, 145.0, 120.0], around(a)), 0);
    assert_eq!(found([0.0, 0.0, 140.0, 60.0], around(a)), 0);
    assert_eq!(found(around(b), [0.0, -20.0, 140.0, 120.0]), 0);
}

#[test]
fn ends_whose_links_show_each_other_are_joined() {
    // Sheets without numbers, and two conductors that cross between them.
    let sheets = ["Supply", "Drive"];
    let (a, b, c, d) = ([380.0, 30.0], [380.0, 38.0], [100.0, 30.0], [100.0, 38.0]);
    let left: &[Mark] = &[(a, "", &["2.0"], true), (b, "", &["2.0"], true)];
    let right: &[Mark] = &[(c, "", &["1.9"], false), (d, "", &["1.9"], false)];
    let names = |links: [Shown; 2]| with_links(sheets, [left, right], links).names;
    let found = names([&[(a, around(d)), (b, around(c))], &[(c, around(b)), (d, around(a))]]);
    assert_eq!(found.len(), 4);
    assert_eq!((&found[&(0, 0)], &found[&(0, 1)]), (&found[&(1, 1)], &found[&(1, 0)]));
    assert_ne!(found[&(0, 0)], found[&(0, 1)]);
    // Without links, with links of one side only, with links that do not agree, and with a frame that shows both ends.
    assert!(names([&[], &[]]).is_empty());
    assert!(names([&[(a, around(d)), (b, around(c))], &[]]).is_empty());
    assert!(names([&[(a, around(d))], &[(d, around(b))]]).is_empty());
    assert!(names([&[(a, [0.0, 0.0, 420.0, 297.0])], &[(d, around(a))]]).is_empty());
}

#[test]
fn links_do_not_join_ends_of_different_names() {
    let (a, b) = ([380.0, 50.0], [100.0, 50.0]);
    let found = |one: &str, other: &str| with_links(["Supply", "Drive"], [&[(a, one, &["2.2"], true)], &[(b, other, &["1.9"], false)]], [&[(a, around(b))], &[(b, around(a))]]).names;
    assert_eq!(found("24 V", "24V").len(), 2);
    assert_eq!(found("L1", "").values().map(String::as_str).collect::<Vec<_>>(), ["L1", "L1"]);
    assert!(found("L1", "L2").is_empty());
    assert!(found("-24V", "24V").is_empty());
}

#[test]
fn links_do_not_prove_the_numbers_of_sheets() {
    // Three pairs by links, and one of references that fit if the order of the pages were the numbers of the sheets.
    let (a, b) = (|k: usize| [380.0, 45.0 + 20.0 * k as f64], |k: usize| [100.0, 45.0 + 20.0 * k as f64]);
    let left: Vec<Mark> = (0..4).map(|k| (a(k), ["L1", "L2", "L3", "N"][k], if k < 3 { &["7.2"][..] } else { &["2.2"] }, true)).collect();
    let right: Vec<Mark> = (0..4).map(|k| (b(k), ["L1", "L2", "L3", "N"][k], if k < 3 { &["6.9"][..] } else { &["1.9"] }, false)).collect();
    let (there, back): (Vec<_>, Vec<_>) = (0..3).map(|k| ((a(k), around(b(k))), (b(k), around(a(k))))).unzip();
    let names = with_links(["Supply", "Drive"], [&left, &right], [&there, &back]).names;
    assert_eq!(names.keys().copied().collect::<Vec<_>>(), [(0, 0), (0, 1), (0, 2), (1, 0), (1, 1), (1, 2)]);
}

#[test]
fn the_link_of_an_end_may_lie_on_its_text() {
    let text = |at: Point| Text { text: "2.0".into(), at, width: 6.0, size: 2.5, ..Text::default() };
    let link = |x: f64, page: usize| Link { bounds: [x - 1.0, 45.0, x + 7.0, 52.0], page: Some(page), ..Link::default() };
    let page = |links: Vec<Link>| Page { texts: vec![text([110.0, 50.0]), text([130.0, 50.0])], links, ..Page::default() };
    let of = Interruption { at: [100.0, 50.0], target: "2.0".into(), more: Vec::new(), name: None, net: 0, leaves: true, path: 0, texts: vec![0, 1] };
    let found = |links: Vec<Link>| link_of(&page(links), &of).and_then(|l| l.page);
    assert_eq!(found(vec![link(110.0, 1)]), Some(1));
    assert_eq!(found(vec![link(110.0, 1), link(130.0, 1)]), Some(1));
    assert_eq!(found(vec![link(110.0, 1), link(130.0, 2)]), None);
    // That over the arrow counts first.
    assert_eq!(found(vec![link(110.0, 1), link(130.0, 2), link(97.0, 3)]), Some(3));
}

/// Two sheets with columns and rows and ends without a name: for each the place of the end, how far its arrow goes on
/// from there, its reference, and whether it leaves. Which ends are joined.
fn nameless(ends: [&[(Point, f64, &str, bool)]; 2], more: &[&str]) -> Vec<Vec<(usize, usize)>> {
    let mut by: BTreeMap<String, Vec<(usize, usize)>> = BTreeMap::new();
    for (end, name) in without_names(ends, more).names {
        by.entry(name).or_default().push(end);
    }
    by.into_values().collect()
}

/// All that is found out about these ends.
fn without_names(ends: [&[(Point, f64, &str, bool)]; 2], more: &[&str]) -> Joined {
    let text = |s: &str, at: Point| Text { text: s.to_string(), at, width: 1.0, size: 2.0, ..Text::default() };
    let mut doc = Document { bookmarks: (0..2).map(|k| Bookmark { title: format!("=A+P/{} Drive", k + 1), page: Some(k), level: 0 }).collect(), ..Document::default() };
    let mut drawings = Vec::new();
    for all in ends {
        let mut page = Page { width: 420.0, height: 297.0, ..Page::default() };
        page.texts.extend((0..10).map(|k| text(&k.to_string(), [20.0 + 40.0 * f64::from(k), 5.0])));
        page.texts.extend(["A", "B", "C", "D"].iter().enumerate().map(|(k, s)| text(s, [5.0, 41.0 + 40.0 * k as f64])));
        page.texts.extend(all.iter().map(|e| e.2).chain(more.iter().copied()).enumerate().map(|(k, s)| text(s, [200.0, 200.0 + 5.0 * k as f64])));
        page.paths = all.iter().map(|(at, arrow, ..)| crate::page::Path { segments: vec![crate::page::Segment::Line(*at, [at[0] + arrow, at[1]])], ..Default::default() }).collect();
        doc.pages.push(page);
        drawings.push(Some(Drawing { interruptions: all.iter().enumerate().map(|(k, (at, _, to, leaves))| Interruption { at: *at, target: to.to_string(), more: Vec::new(), name: None, net: k, leaves: *leaves, path: k, texts: Vec::new() }).collect(), ..Drawing::default() }));
    }
    join(&doc, &drawings, &[Kind::Circuit, Kind::Circuit])
}

#[test]
fn ends_without_a_name_are_told_apart_by_the_place_of_the_other_end() {
    // The first two leave to the same field and come from different rows.
    let (a, b) = (([375.0, 50.0], 4.0, "2.0/A", true), ([375.0, 70.0], 4.0, "2.0/A", true));
    let (c, d) = (([22.0, 40.0], -4.0, "1.9/A", false), ([22.0, 50.0], -4.0, "1.9/B", false));
    let mut found = nameless([&[a, b], &[c, d]], &[]);
    found.sort();
    assert_eq!(found, [[(0, 0), (1, 0)], [(0, 1), (1, 1)]]);
    // Both come from one row: nothing tells which is which.
    assert!(nameless([&[a, b], &[c, ([22.0, 50.0], -4.0, "1.9/A", false)]], &[]).len() < 2);
    assert!(nameless([&[a, ([375.0, 45.0], 4.0, "2.0/A", true)], &[c, ([22.0, 50.0], -4.0, "1.9/A", false)]], &[]).is_empty());
    // The same reference once more at something that is no recognised end.
    assert!(nameless([&[a], &[c]], &["2.0/A"]).is_empty());
}

#[test]
fn a_reference_may_name_the_place_of_the_arrow() {
    // The line between the columns 0 and 1 is at x = 40.5, that between 8 and 9 at x = 360.5.
    let ends = |arrow: f64| nameless([&[([358.0, 50.0], arrow, "2.0/A", true)], &[([43.0, 40.0], -arrow, "1.9/A", false)]], &[]);
    assert_eq!(ends(4.0), [[(0, 0), (1, 0)]]);
    assert!(ends(1.0).is_empty());
}

#[test]
fn ends_without_name_and_row_are_joined_when_they_are_the_only_ones() {
    let (a, b) = (([375.0, 50.0], 4.0, "/2.0", true), ([375.0, 70.0], 4.0, "/2.0", true));
    let (c, d) = (([22.0, 50.0], -4.0, "/1.9", false), ([22.0, 60.0], -4.0, "/1.9", false));
    // Two on each sheet: the one height they share may be that of different conductors.
    assert!(nameless([&[a, b], &[c, d]], &[]).is_empty());
    assert!(nameless([&[a, b], &[c, ([22.0, 70.0], -4.0, "/1.9", false)]], &[]).is_empty());
    assert_eq!(nameless([&[b], &[d]], &[]), [[(0, 0), (1, 0)]]);
    // The same reference once more at something that is no recognised end.
    assert!(nameless([&[b], &[d]], &["/2.0"]).is_empty());
    // Only one of the two refers to the other.
    assert!(nameless([&[b], &[([22.0, 70.0], -4.0, "/1.4", false)]], &[]).is_empty());
}

#[test]
fn ends_without_a_name_that_fit_several_are_told_with_all_they_may_go_on_at() {
    let bundles = |ends: [&[(Point, f64, &str, bool)]; 2], more: &[&str]| without_names(ends, more).bundles.into_iter().map(|b| (b.name, b.ends, b.to)).collect::<Vec<_>>();
    let out = |y: f64, to: &'static str| ([375.0, y], 4.0, to, true);
    let back = |x: f64, y: f64, to: &'static str| ([x, y], -4.0, to, false);
    // Two that go to one column and two that go to another one: each two have the same choice.
    let left = [out(50.0, "/2.0"), out(70.0, "/2.0"), out(100.0, "/2.3"), out(120.0, "/2.3")];
    let right = [back(22.0, 50.0, "/1.9"), back(22.0, 60.0, "/1.9"), back(142.0, 50.0, "/1.9"), back(142.0, 70.0, "/1.9")];
    let found = bundles([&left, &right], &[]);
    assert_eq!(found, [("/1.9".to_string(), vec![(0, 0), (0, 1)], vec![(1, 0), (1, 1)]), ("/1.9".to_string(), vec![(0, 2), (0, 3)], vec![(1, 2), (1, 3)])]);
    // Both ends come from the row of the first conductor.
    let found = bundles([&[out(50.0, "2.0/A"), out(70.0, "2.0/A")], &[back(22.0, 40.0, "1.9/A"), back(22.0, 50.0, "1.9/A")]], &[]);
    assert_eq!(found, [("1.9/A".to_string(), vec![(0, 0)], vec![(1, 0), (1, 1)])]);
    let found = bundles([&[out(40.0, "2.0/A"), out(50.0, "2.0/A")], &[back(22.0, 40.0, "1.9/A"), back(22.0, 50.0, "1.9/A")]], &[]);
    assert_eq!(found, [("1.9/A".to_string(), vec![(0, 0), (0, 1)], vec![(1, 0), (1, 1)])]);
    // Two for one place.
    assert_eq!(bundles([&left[..2], &right[..1]], &[])[0].2, [(1, 0)]);
    // One that is joined, one whose reference stands at an end that was not recognised too, and references that lead
    // elsewhere or the same way.
    assert!(bundles([&left[..1], &right[..1]], &[]).is_empty());
    let other = without_names([&left[..1], &right[..1]], &["/2.0"]);
    assert!(other.names.is_empty() && other.bundles.is_empty());
    assert_eq!(other.nameless, [(0, 0), (1, 0)]);
    assert!(bundles([&left[..2], &[back(22.0, 50.0, "/1.4"), back(22.0, 60.0, "/1.4")]], &[]).is_empty());
    assert!(bundles([&left[..2], &[([22.0, 50.0], -4.0, "/1.9", true), ([22.0, 60.0], -4.0, "/1.9", true)]], &[]).is_empty());
}

/// Two sheets of a ladder diagram whose lines are counted from 1101 and from `second`, 10 mm apart, with the ends of
/// conductors on them: the line where each stands, its name, the line it names and whether it leads there.
fn on_lines(second: u32, ends: [&[(f64, &str, &str)]; 2]) -> Vec<Option<String>> {
    let sheet = |first: u32| Page { width: 420.0, height: 297.0, texts: (0..20).map(|k| Text { text: (first + k).to_string(), at: [10.0, 21.0 + 10.0 * f64::from(k)], width: 8.0, size: 2.0, ..Text::default() }).collect(), ..Page::default() };
    let firsts = [1101, second];
    let doc = Document { pages: firsts.map(sheet).to_vec(), ..Document::default() };
    let drawings: Vec<Option<Drawing>> = ends.iter().zip(firsts).map(|(all, first)| {
        let interruptions = all.iter().enumerate().map(|(net, (line, name, to))| Interruption { at: [200.0, 20.0 + 10.0 * (line - f64::from(first))], target: to.to_string(), more: Vec::new(), name: Some(name.to_string()).filter(|n| !n.is_empty()), net, leaves: to.starts_with("to"), path: 0, texts: Vec::new() }).collect();
        Some(Drawing { interruptions, ..Drawing::default() })
    }).collect();
    let names = join(&doc, &drawings, &[Kind::Circuit, Kind::Circuit]).names;
    ends.iter().enumerate().flat_map(|(p, all)| (0..all.len()).map(move |k| (p, k))).map(|k| names.get(&k).cloned()).collect()
}

#[test]
fn conductors_of_a_ladder_diagram_go_on_at_the_lines_they_name() {
    let v24 = || Some("+24VDC".to_string());
    assert_eq!(on_lines(1201, [&[(1119.6, "+24VDC", "to 1201")], &[(1200.6, "+24VDC", "from 1120")]]), [v24(), v24()]);
    // Two potentials that go on at the same line.
    let both = on_lines(1201, [&[(1105.0, "+24VDC", "to 1201"), (1105.0, "0V", "to 1201")], &[(1201.0, "0V", "from 1105"), (1201.0, "+24VDC", "from 1105")]]);
    assert_eq!(both, [v24(), Some("0V".to_string()), Some("0V".to_string()), v24()]);
}

#[test]
fn an_end_whose_line_does_not_lead_back_stays_open() {
    let none = || vec![None, None];
    // Another line, another name, both lead away, lines counted twice.
    assert_eq!(on_lines(1201, [&[(1105.0, "0V", "to 1201")], &[(1201.0, "0V", "from 1109")]]), none());
    assert_eq!(on_lines(1201, [&[(1105.0, "0V", "to 1201")], &[(1201.0, "+24VDC", "from 1105")]]), none());
    assert_eq!(on_lines(1201, [&[(1105.0, "0V", "to 1201")], &[(1201.0, "0V", "to 1105")]]), none());
    assert_eq!(on_lines(1101, [&[(1105.0, "0V", "to 1108")], &[(1108.0, "0V", "from 1105")]]), none());
    // Two ends that fit without names.
    assert_eq!(on_lines(1201, [&[(1105.0, "", "to 1201")], &[(1201.0, "", "from 1105"), (1201.0, "", "from 1105")]]), [None, None, None]);
}

#[test]
fn a_link_counts_more_than_the_line_a_text_names() {
    // By its text the end goes on at line 1201, by its link at line 1210, where another end refers back as well.
    let sheet = |first: u32| Page { width: 420.0, height: 297.0, texts: (0..20).map(|k| Text { text: (first + k).to_string(), at: [10.0, 21.0 + 10.0 * f64::from(k)], width: 8.0, size: 2.0, ..Text::default() }).collect(), ..Page::default() };
    let (from, by_text, by_link) = ([200.0, 60.0], [200.0, 20.0], [200.0, 110.0]);
    let names = |linked: bool| {
        let mut doc = Document { pages: vec![sheet(1101), sheet(1201)], ..Document::default() };
        if linked {
            let link = |[x, y]: Point, page: usize, to: Point| Link { bounds: [x - 2.0, y - 2.0, x + 2.0, y + 2.0], page: Some(page), frame: Some(around(to)), ..Link::default() };
            doc.pages[0].links = vec![link(from, 1, by_link)];
            doc.pages[1].links = vec![link(by_link, 0, from)];
        }
        let end = |at: Point, net: usize, target: &str| Interruption { at, target: target.into(), more: Vec::new(), name: None, net, leaves: target.starts_with("to"), path: 0, texts: Vec::new() };
        let drawings = [Some(Drawing { interruptions: vec![end(from, 0, "to 1201")], ..Drawing::default() }), Some(Drawing { interruptions: vec![end(by_text, 0, "from 1105"), end(by_link, 1, "from 1105")], ..Drawing::default() })];
        join(&doc, &drawings, &[Kind::Circuit, Kind::Circuit]).names.into_keys().collect::<BTreeSet<_>>()
    };
    assert_eq!(names(false), BTreeSet::from([(0, 0), (1, 0)]));
    assert_eq!(names(true), BTreeSet::from([(0, 0), (1, 1)]));
}

#[test]
fn the_number_behind_a_word_is_that_of_the_sheet_wherever_it_stands() {
    // No bookmark; the numbers stand at another place on each sheet and are not the order of the pages.
    let names = |titles: [&str; 2]| {
        let page = |k: usize| {
            let head = (0..10).map(|k| Text { text: k.to_string(), at: [20.0 + 40.0 * f64::from(k), 5.0], width: 1.0, size: 2.0, ..Text::default() });
            let title = Text { text: titles[k].into(), at: [300.0 + 40.0 * k as f64, 285.0 - 6.0 * k as f64], width: 10.0, size: 2.0, ..Text::default() };
            Page { width: 420.0, height: 297.0, texts: head.chain([title]).collect(), ..Page::default() }
        };
        let doc = Document { pages: vec![page(0), page(1)], ..Document::default() };
        let ends = |x: f64, to: &str, leaves: bool| Some(Drawing { interruptions: ["L1", "L2", "L3"].iter().enumerate().map(|(net, name)| Interruption { at: [x, 50.0 + 20.0 * net as f64], target: to.into(), more: Vec::new(), name: Some(name.to_string()), net, leaves, path: 0, texts: Vec::new() }).collect(), ..Drawing::default() });
        join(&doc, &[ends(380.0, "9.0", true), ends(20.0, "7.9", false)], &[Kind::Circuit, Kind::Circuit]).names.len()
    };
    assert_eq!(names(["Sheet 7", "Sheet 9"]), 6);
    assert_eq!(names(["Sheet 7", "Sheet 8"]), 0);
}

#[test]
fn a_link_that_leads_elsewhere_speaks_against_an_end() {
    let of = Interruption { at: [200.0, 60.0], target: "/2.5".into(), more: Vec::new(), name: None, net: 0, leaves: true, path: 0, texts: Vec::new() };
    let there = Interruption { at: [100.0, 80.0], ..of.clone() };
    let place = || Place { structure: String::new(), sheet: "2".into(), column: "5".into(), row: String::new() };
    let end = |page: usize, of, to: &[usize]| End { page, index: 0, of, inside: None, far: [0.0; 2], to: to.iter().map(|p| (*p, place())).collect() };
    let leads = |page: usize, frame: Option<Rect>, to: &[usize]| {
        let link = Link { bounds: [198.0, 58.0, 202.0, 62.0], page: Some(page), frame, ..Link::default() };
        let sheet = || Page { width: 420.0, height: 297.0, ..Page::default() };
        let doc = Document { pages: vec![Page { links: vec![link], ..sheet() }, sheet(), sheet(), sheet()], ..Document::default() };
        !against(&doc, &end(0, &of, to), &end(1, &there, &[0]))
    };
    assert!(leads(1, None, &[1]) && !leads(2, None, &[1]));
    // The link of an end with two references is that of one of them, whichever.
    assert!(leads(2, None, &[1, 2]) && !leads(3, None, &[1, 2]));
}
