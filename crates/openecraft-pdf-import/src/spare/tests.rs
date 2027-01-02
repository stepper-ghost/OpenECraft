use super::*;
use crate::page::{Path, Segment};
use crate::symbols::Group;

fn text(text: &str, x: f64, y: f64) -> Text {
    Text { text: text.into(), at: [x, y], size: 2.5, width: 1.5 * text.len() as f64, ..Text::default() }
}

/// What a wired terminal and a free one beside it are called on a page with these texts. With the free one the tags are
/// read in another way, as of a longer row.
fn read(texts: Vec<Text>) -> [Tagged; 2] {
    let page = Page { width: 420.0, height: 297.0, texts, paths: vec![Path { segments: vec![Segment::Circle { c: [60.0, 50.0], r: 1.0 }], ..Path::default() }], ..Page::default() };
    let group = |x: f64, paths: Vec<usize>| Group { frame: [x - 1.0, 49.0, x + 1.0, 55.0], paths, pins: vec![Pin { at: [x, 55.0], wire: None, dir: None }], ..Group::default() };
    let mut d = Drawing { groups: vec![group(53.0, Vec::new()), group(60.0, vec![0])], ..Drawing::default() };
    let mut tags = beside(&page, &mut d, &[1], |d| {
        let of = |tag: &str, number: &str, name: &str| Tagged { tag: tag.into(), number: number.into(), names: vec![name.into()], ..Tagged::default() };
        match d.groups[1].pins.is_empty() {
            true => BTreeMap::from([(0, of("-X1", "3", "T1"))]),
            false => BTreeMap::from([(0, of("-X2", "", "")), (1, of("-X1", "4", "T1"))]),
        }
    });
    assert!(d.groups.iter().all(|g| g.pins.len() == 1));
    [tags.remove(&0).unwrap(), tags.remove(&1).unwrap()]
}

#[test]
fn a_free_terminal_changes_nothing_at_the_others() {
    let [wired, free] = read(vec![text("4", 62.0, 51.0)]);
    assert_eq!((wired.tag.as_str(), wired.number.as_str(), wired.names[0].as_str()), ("-X1", "3", "T1"));
    assert_eq!((free.tag.as_str(), free.number.as_str()), ("-X1", "4"));
    // Its name stands beside it: the one before had taken it for its own.
    let [wired, free] = read(vec![text("T1", 55.5, 51.0)]);
    assert_eq!((wired.names[0].as_str(), free.names[0].as_str()), ("", "T1"));
    // Between two numbers.
    assert_eq!(read(vec![text("3", 57.0, 51.0), text("4", 62.0, 51.0)])[1].number, "");
}
