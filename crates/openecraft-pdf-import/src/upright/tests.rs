use super::*;
use crate::page::{Path, Segment, Text};
use crate::symbols::{Group, Pin};

fn symbol(frame: Rect) -> Group {
    let pin = |y: f64| Pin { at: [(frame[0] + frame[2]) / 2.0, y], wire: None, dir: None };
    Group { frame, pins: vec![pin(frame[1]), pin(frame[3])], ..Group::default() }
}

/// An upright text whose right edge is at x, from y upwards.
fn text(s: &str, x: f64, y: f64, width: f64) -> Text {
    Text { text: s.into(), at: [x, y], width, size: 2.5, angle: 270.0, ..Text::default() }
}

fn found(groups: Vec<Group>, texts: Vec<Text>, blocks: &[Block], have: &[(usize, Tagged)]) -> Vec<(String, usize)> {
    let circle = Path { segments: vec![Segment::Circle { c: [100.0, 81.0], r: 1.0 }], ..Path::default() };
    let page = Page { width: 420.0, height: 297.0, texts, paths: vec![circle], ..Page::default() };
    let all: Vec<usize> = (0..groups.len()).collect();
    find(&page, &Drawing { groups, ..Drawing::default() }, &all, blocks, &have.iter().cloned().collect()).into_iter().map(|f| (f.0, f.2)).collect()
}

const MODULE: Rect = [100.0, 80.0, 104.0, 95.0];

#[test]
fn a_tag_along_the_side_of_an_upright_symbol_is_its_own() {
    let next = [100.0, 105.0, 104.0, 120.0];
    let texts = vec![text("=A1-G1.1", 99.0, 95.0, 14.0), text("=A1-G1.2", 99.0, 120.0, 14.0)];
    assert_eq!(found(vec![symbol(MODULE), symbol(next)], texts, &[], &[]), [("=A1-G1.1".to_string(), 0), ("=A1-G1.2".to_string(), 1)]);
}

#[test]
fn any_other_upright_text_is_no_tag() {
    let of = |t: Text| found(vec![symbol(MODULE)], vec![t], &[], &[]).len();
    assert_eq!(of(text("-G1", 99.0, 90.0, 6.0)), 1);
    // A strip, a cable, a signal without a number, above the symbol, and much longer than it.
    for t in [text("-X1", 99.0, 90.0, 6.0), text("-W1", 99.0, 90.0, 6.0), text("-POT", 99.0, 90.0, 6.0), text("-G1", 99.0, 78.0, 6.0), text("-G1", 99.0, 100.0, 24.0)] {
        assert_eq!(of(t.clone()), 0, "{}", t.text);
    }
    // In the symbol it names a part or a connection.
    assert_eq!(found(vec![symbol([100.0, 80.0, 130.0, 120.0])], vec![text("-S2", 110.0, 90.0, 6.0)], &[], &[]).len(), 0);
}

#[test]
fn a_terminal_or_a_symbol_with_a_tag_or_another_one_near_gets_none() {
    let t = || vec![text("-G1", 99.0, 90.0, 6.0)];
    let level = Block { text: "-K1".into(), frame: [105.0, 84.0, 111.0, 86.4], terminal: false };
    assert!(found(vec![symbol(MODULE)], t(), &[level], &[]).is_empty());
    assert!(found(vec![symbol(MODULE), symbol([92.0, 80.0, 96.0, 95.0])], t(), &[], &[]).is_empty());
    assert!(found(vec![symbol(MODULE)], t(), &[], &[(0, Tagged { tag: "-G7".into(), ..Tagged::default() })]).is_empty());
    let ring = Group { paths: vec![0], ..symbol([99.0, 80.0, 101.0, 82.0]) };
    assert!(found(vec![ring], vec![text("-G1", 98.5, 82.0, 2.0)], &[], &[]).is_empty());
}

#[test]
fn a_wide_box_has_an_upright_tag_at_its_left_alone() {
    let frame = [100.0, 80.0, 130.0, 104.0];
    let of = |t: Text, closed: bool| {
        let c = [[100.0, 80.0], [130.0, 80.0], [130.0, 104.0], [100.0, 104.0]];
        let sides = (0..if closed { 4 } else { 3 }).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect();
        let page = Page { width: 420.0, height: 297.0, texts: vec![t], paths: vec![Path { segments: sides, ..Path::default() }], ..Page::default() };
        let group = Group { paths: vec![0], ..symbol(frame) };
        find(&page, &Drawing { groups: vec![group], ..Drawing::default() }, &[0], &[], &BTreeMap::new()).len()
    };
    assert_eq!(of(text("-R1", 98.0, 92.0, 6.0), true), 1);
    // At its right, over its upper edge, a strip, and at a symbol that is no box.
    for (t, closed) in [(text("-R1", 133.5, 92.0, 6.0), true), (text("-R1", 98.0, 84.0, 6.0), true), (text("-X1", 98.0, 92.0, 6.0), true), (text("-R1", 98.0, 92.0, 6.0), false)] {
        assert_eq!(of(t.clone(), closed), 0, "{}", t.text);
    }
}
