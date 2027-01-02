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
