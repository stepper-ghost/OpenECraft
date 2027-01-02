use super::*;
use crate::page::{Path, Segment, Stroke, Text};
use crate::references::{join_with, Doubt};
use crate::symbols::recognise;

fn run(z: usize, points: &[Point]) -> Path {
    let stroke = Some(Stroke { color: Default::default(), width: 0.25, dash: Vec::new() });
    Path { segments: points.windows(2).map(|q| Segment::Line(q[0], q[1])).collect(), stroke, z, ..Path::default() }
}

/// An arrow: its height, its name, whether it leaves.
type Mark<'a> = (f64, &'a str, bool);

/// A sheet with a conductor of 40 mm to each arrow, from a bar on its left side; the arrow has a line of 2 mm.
fn sheet(marks: &[Mark]) -> Page {
    let (mut paths, mut texts) = (Vec::new(), Vec::new());
    for (n, (y, name, leaves)) in marks.iter().enumerate() {
        let z = 1000 * n;
        paths.push(run(z, &[[20.0, *y], [60.0, *y]]));
        paths.push(run(z + 50, &[[20.0, *y], [20.0, y + 15.0]]));
        // The point is at the far side of the one that leaves.
        let (foot, tip) = if *leaves { (62.0, 65.0) } else { (65.0, 62.0) };
        paths.push(run(z + 500, &[[foot, y - 0.8], [foot, y + 0.8], [tip, *y], [foot, y - 0.8]]));
        paths.push(run(z + 501, &[[60.0, *y], [62.0, *y]]));
        texts.push(Text { text: name.to_string(), at: [30.0, y - 0.8], width: 1.2 * name.len() as f64, size: 2.0, sure: true, ..Text::default() });
    }
    Page { width: 200.0, height: 150.0, paths, texts, ..Page::default() }
}

/// What the arrows of these sheets are joined as, in order, and how many are told as open.
fn named_as(pages: Vec<Page>) -> (Vec<String>, usize) {
    let doc = Document { pages, ..Document::default() };
    let mut drawings: Vec<Option<Drawing>> = doc.pages.iter().map(|p| (!p.scan).then(|| recognise(p))).collect();
    let kinds = vec![Kind::Circuit; doc.pages.len()];
    let found = add(&doc, &mut drawings, &kinds);
    let joined = join_with(&doc, &drawings, &kinds, &found);
    let mut names: Vec<_> = joined.names.into_iter().collect();
    names.sort();
    (names.into_iter().map(|n| n.1).collect(), joined.doubts.iter().filter(|d| d.0 == Doubt::NameOnly).count())
}

#[test]
fn two_arrows_of_one_name_are_joined() {
    let (names, open) = named_as(vec![sheet(&[(30.0, "Motor on", true), (60.0, "Brake", true)]), sheet(&[(90.0, "Motor on", false)])]);
    assert_eq!((names, open), (vec!["Motor on".to_string(); 2], 1));
}

#[test]
fn arrows_of_one_name_stay_open_when_it_is_not_clear() {
    let out = (30.0, "Motor on", true);
    let into = (90.0, "Motor on", false);
    let open = |pages: Vec<Page>| named_as(pages);
    // A third one, both leave, both on one sheet, no other one.
    assert_eq!(open(vec![sheet(&[out]), sheet(&[into]), sheet(&[into])]), (Vec::new(), 3));
    assert_eq!(open(vec![sheet(&[out]), sheet(&[out])]), (Vec::new(), 2));
    assert_eq!(open(vec![sheet(&[out, into]), sheet(&[])]), (Vec::new(), 2));
    assert_eq!(open(vec![sheet(&[out]), sheet(&[(90.0, "Motor off", false)])]), (Vec::new(), 2));
    // A sheet that is a picture may have another one.
    assert_eq!(open(vec![sheet(&[out]), sheet(&[into]), Page { scan: true, ..sheet(&[]) }]), (Vec::new(), 2));
}

#[test]
fn a_text_nearer_to_another_conductor_is_not_the_name() {
    let mut page = sheet(&[(30.0, "Motor on", true)]);
    page.paths.push(run(5000, &[[15.0, 27.2], [60.0, 27.2]]));
    page.paths.push(run(5500, &[[11.0, 25.0], [15.0, 25.0], [15.0, 28.8], [11.0, 28.8], [11.0, 25.0]]));
    assert!(named_as(vec![page, sheet(&[(90.0, "Motor on", false)])]).0.is_empty());
}

/// A sheet of a plant and a place, as its title block names them.
fn of(structure: [&str; 2], number: &str, page: Page) -> Page {
    let height = page.height;
    let text = |s: &str, x: f64, up: f64| Text { text: s.into(), at: [x, height - up], width: 1.2 * s.len() as f64, size: 2.0, sure: true, ..Text::default() };
    let mut texts = page.texts;
    texts.extend([text(structure[0], 170.0, 15.0), text(structure[1], 170.0, 11.0), text(number, 190.0, 5.0)]);
    Page { texts, ..page }
}

#[test]
fn a_name_joins_no_sheets_of_different_plants_or_places() {
    let (out, into) = ([(30.0, "Motor on", true)], [(90.0, "Motor on", false)]);
    let joined = |a: [&str; 2], b: [&str; 2]| named_as(vec![of(a, "1", sheet(&out)), of(b, "2", sheet(&into))]);
    assert_eq!(joined(["=S1", "+P1"], ["=S1", "+P1"]), (vec!["Motor on".to_string(); 2], 0));
    for other in [["=S2", "+P1"], ["=S1", "+P2"]] {
        assert_eq!(joined(["=S1", "+P1"], other), (Vec::new(), 2), "{other:?}");
    }
    // The plan has plants, and nobody knows of which these two are.
    let unknown = vec![sheet(&out), sheet(&into), of(["=S1", "+P1"], "1", sheet(&[]))];
    assert_eq!(named_as(unknown), (Vec::new(), 2));
}

#[test]
fn the_name_of_a_potential_joins_nothing() {
    for name in ["L1", "24V", "PE", "N", "L+", "5L4+", "9M2", "2L-", "0V", "GND", "-L1", "24 VDC", "M"] {
        assert_eq!(named_as(vec![sheet(&[(30.0, name, true)]), sheet(&[(90.0, name, false)])]), (Vec::new(), 2), "{name}");
    }
    // A signal may begin as one.
    for name in ["Lamp", "M1 on", "Pump", "No_1"] {
        assert_eq!(named_as(vec![sheet(&[(30.0, name, true)]), sheet(&[(90.0, name, false)])]).0.len(), 2, "{name}");
    }
}

#[test]
fn an_arrow_with_a_text_beyond_it_stays_open() {
    // A reference that is not understood, beyond the one that leaves, and beyond the one that comes.
    let with = |first: Option<Point>, second: Option<Point>| {
        let mut pages = vec![sheet(&[(30.0, "Motor on", true)]), sheet(&[(90.0, "Motor on", false)])];
        for (page, at) in pages.iter_mut().zip([first, second]) {
            page.texts.extend(at.map(|at| Text { text: "s. Bl. B7".into(), at, width: 10.0, size: 2.0, sure: true, ..Text::default() }));
        }
        named_as(pages)
    };
    assert_eq!(with(Some([67.0, 30.8]), None), (Vec::new(), 2));
    assert_eq!(with(None, Some([67.0, 90.8])), (Vec::new(), 2));
    // Above it, and far away.
    assert_eq!(with(Some([67.0, 20.0]), Some([95.0, 90.8])).0.len(), 2);
}

#[test]
fn the_kind_of_a_wire_is_no_name() {
    for name in ["rd 2,5", "BK 1.5mm²", "14 AWG", "bk/vio 1,0", "GNYE", "3G1.5 BU"] {
        assert_eq!(named_as(vec![sheet(&[(30.0, name, true)]), sheet(&[(90.0, name, false)])]), (Vec::new(), 2), "{name}");
    }
    assert_eq!(named_as(vec![sheet(&[(30.0, "Lamp rd", true)]), sheet(&[(90.0, "Lamp rd", false)])]).0.len(), 2);
}

#[test]
fn an_arrow_with_a_reference_is_never_joined_by_its_name() {
    // The reference stands behind a stroke, in one text with the name or beyond the arrow, in one or two texts.
    let beyond = |texts: &[(&str, f64)]| {
        let mut first = sheet(&[(30.0, "Motor on", true)]);
        first.texts.extend(texts.iter().map(|(s, x)| Text { text: s.to_string(), at: [*x, 30.8], width: 1.2 * s.len() as f64, size: 2.0, sure: true, ..Text::default() }));
        named_as(vec![first, sheet(&[(90.0, "Motor on", false)])]).0
    };
    assert_eq!(beyond(&[]).len(), 2);
    for texts in [&[("Motor on\\10-A1", 66.0)][..], &[("Motor on\\", 66.0), ("10-A1", 77.0)], &[("/2.3", 66.0)], &[("10-A1", 66.0)]] {
        assert!(beyond(texts).is_empty(), "{texts:?}");
    }
    let name = "Motor on\\10-A1";
    assert!(named_as(vec![sheet(&[(30.0, name, true)]), sheet(&[(90.0, "Motor on", false)])]).0.is_empty());
    // It counts as a third one of the name.
    assert!(named_as(vec![sheet(&[(30.0, "Motor on", true)]), sheet(&[(90.0, "Motor on", false)]), sheet(&[(60.0, name, false)])]).0.is_empty());
}

#[test]
fn what_is_joined_by_its_name_alone_is_told_as_unsure() {
    let told = |pages: Vec<Page>| {
        let doc = Document { pages, ..Document::default() };
        let mut drawings: Vec<Option<Drawing>> = doc.pages.iter().map(|p| Some(recognise(p))).collect();
        let kinds = vec![Kind::Circuit; doc.pages.len()];
        let found = add(&doc, &mut drawings, &kinds);
        let joined = join_with(&doc, &drawings, &kinds, &found);
        (joined.by_name.iter().map(|p| p.map(|e| e.0)).collect::<Vec<_>>(), joined.doubts.iter().filter(|d| d.0 == Doubt::ByName).count())
    };
    assert_eq!(told(vec![sheet(&[(30.0, "Motor on", true)]), sheet(&[(90.0, "Motor on", false)])]), (vec![[0, 1]], 1));
    assert_eq!(told(vec![sheet(&[(30.0, "Motor on", true)]), sheet(&[(90.0, "Motor off", false)])]), (Vec::new(), 0));
}

#[test]
fn a_name_on_a_third_sheet_and_what_is_written_about_a_conductor_join_nothing() {
    let pair = |name: &'static str, third: Page| named_as(vec![sheet(&[(30.0, name, true)]), sheet(&[(90.0, name, false)]), third]).0.len();
    // Of an arrow that was not recognised there, and of another name.
    let with = |text: &str| Page { texts: vec![Text { text: text.into(), at: [90.0, 60.0], width: 9.0, size: 2.0, sure: true, ..Text::default() }], ..sheet(&[]) };
    assert_eq!((pair("Motor on", with("Motor on")), pair("Motor on", with("Motor off"))), (0, 2));
    for (name, joined) in [("BK", 0), ("GNYE", 0), ("1.5mm2", 0), ("BK 1,5mm²", 0), ("H07V-K", 0), ("4G1.5", 0), ("-W12", 0), ("24V", 0), ("L1", 0), ("PE", 0), ("Brake", 2)] {
        assert_eq!(pair(name, sheet(&[])), joined, "{name}");
    }
}

#[test]
fn the_letters_of_the_frame_are_no_text_beyond_an_arrow() {
    // The second arrow ends near the left edge of its sheet, beside the letters of the frame.
    let joined = |letters: &str| {
        let mut second = sheet(&[(90.0, "Motor on", false)]);
        for s in &mut second.paths {
            for p in &mut s.segments {
                if let Segment::Line(a, b) = p {
                    (a[0], b[0]) = (80.0 - a[0], 80.0 - b[0]);
                }
            }
        }
        second.texts[0].at[0] = 35.0;
        second.texts.extend(letters.chars().enumerate().map(|(k, c)| Text { text: c.to_string(), at: [5.0, 15.8 + 25.0 * k as f64], width: 2.0, size: 2.0, sure: true, ..Text::default() }));
        named_as(vec![sheet(&[(30.0, "Motor on", true)]), second]).0.len()
    };
    assert_eq!(joined(""), 2);
    assert_eq!(joined("ABCDE"), 2);
    // Without the rows of a frame the letter may belong to the arrow.
    assert_eq!(joined("XBQDZ"), 0);
}
