use crate::page::{Page, Path, Point, Rect, Segment, Text};
use crate::symbols::{Drawing, Group, Pin};
use crate::tags::{read, Style};

fn text(s: &str, x: f64, y: f64, angle: f64) -> Text {
    Text { text: s.into(), at: [x, y], width: 1.5 * s.len() as f64, size: 2.5, angle, ..Text::default() }
}

fn frame(r: Rect) -> Path {
    Path { segments: vec![Segment::Rect([r[0], r[1]], [r[2], r[3]])], ..Path::default() }
}

/// The tags of two connections in the box of 60, 100 to 110, 130 and of one right of it.
fn tags(texts: Vec<Text>, more: Vec<Path>) -> Vec<String> {
    let pin = |at: Point| Group { frame: [at[0] - 1.0, at[1], at[0] + 1.0, at[1] + 2.0], pins: vec![Pin { at, wire: None, dir: None }], ..Group::default() };
    let d = Drawing { groups: vec![pin([70.0, 102.0]), pin([90.0, 102.0]), pin([150.0, 102.0])], ..Drawing::default() };
    let paths = std::iter::once(frame([60.0, 100.0, 110.0, 130.0])).chain(more).collect();
    let page = Page { width: 420.0, height: 297.0, texts, paths, ..Page::default() };
    let found = read(&page, &d, Style::Signed);
    (0..3).map(|g| found.get(&g).map_or(String::new(), |t| t.tag.clone())).collect()
}

/// Upright, read from below, from `y` downwards on the page.
fn upright(s: &str, x: f64, y: f64) -> Text {
    text(s, x, y + 1.5 * s.len() as f64, -90.0)
}

#[test]
fn an_upright_tag_at_the_left_of_a_box_is_of_its_connections() {
    let (tag, both) = (|| upright("=S2-A7", 54.0, 100.5), ["=S2-A7", "=S2-A7", ""]);
    assert_eq!(tags(vec![tag()], Vec::new()), both);
    // Its reference between it and the box.
    assert_eq!(tags(vec![tag(), upright("=S2/4/1", 58.0, 100.5)], Vec::new()), both);
}

#[test]
fn an_upright_text_that_may_be_of_something_else_is_no_tag_of_a_box() {
    let tag = || upright("-A7", 54.0, 100.5);
    let none = |texts: Vec<Text>, more: Vec<Path>| assert!(tags(texts, more).iter().all(|t| !t.ends_with("-A7")));
    // Far away, in the middle of the side, beyond a line, and no closed box.
    none(vec![upright("-A7", 40.0, 100.5)], Vec::new());
    none(vec![upright("-A7", 54.0, 112.0)], Vec::new());
    none(vec![tag()], vec![Path { segments: vec![Segment::Line([57.0, 90.0], [57.0, 140.0])], ..Path::default() }]);
    // Another device in the box, one with its tag at the corner, and two upright tags.
    none(vec![tag(), text("-K3", 80.0, 120.0, 0.0)], Vec::new());
    none(vec![tag(), text("-K3", 60.0, 98.0, 0.0)], Vec::new());
    none(vec![tag(), text("-K3", 60.0, 134.0, 0.0)], Vec::new());
    none(vec![tag(), upright("-A8", 58.0, 100.5)], Vec::new());
    // A cable, a strip and a plant.
    for s in ["-W7", "-X7", "=S7", "A7"] {
        assert_eq!(tags(vec![upright(s, 54.0, 100.5)], Vec::new()), ["", "", ""], "{s}");
    }
}
