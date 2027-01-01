use super::*;
use crate::symbols::Pin;

fn found(frames: &[Rect], tags: &[(&str, Rect)]) -> Vec<(usize, String)> {
    let groups: Vec<Group> = frames.iter().map(|f| Group { frame: *f, pins: vec![Pin { at: [f[0], f[1]], wire: None, dir: None }, Pin { at: [f[0], f[3]], wire: None, dir: None }], ..Group::default() }).collect();
    let d = Drawing { groups, ..Drawing::default() };
    let blocks: Vec<Block> = tags.iter().map(|(t, r)| Block { text: t.to_string(), frame: *r, terminal: false }).collect();
    assign(&Page::default(), &d, &(0..frames.len()).collect::<Vec<_>>(), &blocks).into_iter().map(|(g, b)| (g, blocks[b].text.clone())).collect()
}

fn named(list: &[(usize, &str)]) -> Vec<(usize, String)> {
    list.iter().map(|(g, t)| (*g, t.to_string())).collect()
}

#[test]
fn a_tag_belongs_to_the_device_at_its_right() {
    let devices = [[50.0, 50.0, 60.0, 65.0], [80.0, 50.0, 90.0, 65.0]];
    // The second tag is as near to the first device.
    assert_eq!(found(&devices, &[("Q1", [42.0, 55.0, 47.0, 58.0]), ("Q2", [66.0, 55.0, 74.0, 58.0])]), named(&[(0, "Q1"), (1, "Q2")]));
}

#[test]
fn the_poles_beside_a_device_have_its_tag() {
    let poles = [[50.0, 50.0, 53.0, 65.0], [60.0, 50.0, 63.0, 65.0], [70.0, 50.0, 73.0, 65.0]];
    assert_eq!(found(&poles, &[("K1", [42.0, 55.0, 47.0, 58.0])]), named(&[(0, "K1"), (1, "K1"), (2, "K1")]));
}

#[test]
fn a_frame_around_several_devices_is_none() {
    let all = [[10.0, 10.0, 200.0, 200.0], [50.0, 50.0, 60.0, 65.0], [100.0, 50.0, 110.0, 65.0]];
    assert_eq!(found(&all, &[("Q1", [42.0, 55.0, 47.0, 58.0]), ("Q2", [92.0, 55.0, 97.0, 58.0])]), named(&[(1, "Q1"), (2, "Q2")]));
}

#[test]
fn what_two_tags_are_as_near_to_has_none() {
    assert_eq!(found(&[[50.0, 50.0, 60.0, 65.0]], &[("Q1", [42.0, 51.0, 47.0, 54.0]), ("Q2", [42.0, 60.0, 47.0, 63.0])]), []);
}

#[test]
fn names_of_connections_are_no_tags() {
    let r = [50.0, 50.0, 60.0, 65.0];
    assert_eq!(found(&[r], &[("X1", [46.0, 48.0, 49.0, 51.0]), ("X2", [46.0, 64.0, 49.0, 67.0]), ("P2", [38.0, 56.0, 43.0, 59.0])]), named(&[(0, "P2")]));
}

#[test]
fn a_row_of_devices_with_their_tags_at_the_right_keeps_each_its_own() {
    // The tags are 3 mm from their own device and 2 mm from the next one.
    let row = [[40.0, 50.0, 45.0, 65.0], [55.0, 50.0, 60.0, 65.0], [70.0, 50.0, 75.0, 65.0]];
    let tags = [("S6", [48.0, 55.0, 53.0, 58.0]), ("S7", [63.0, 55.0, 68.0, 58.0]), ("S8", [78.0, 55.0, 83.0, 58.0])];
    assert_eq!(found(&row, &tags), named(&[(0, "S6"), (1, "S7"), (2, "S8")]));
    // With one more at the left of the first, they are those of the devices at their right.
    assert_eq!(found(&row, &[("S5", [33.0, 55.0, 38.0, 58.0]), tags[0], tags[1]]), named(&[(0, "S5"), (1, "S6"), (2, "S7")]));
}

#[test]
fn a_long_line_along_a_row_of_terminals_makes_them_no_device() {
    // Boxes of terminals 20 mm apart on a line a little aslant, and one tag at the first.
    let frames: Vec<Rect> = (0..4).map(|k| 40.0 + 20.0 * f64::from(k)).map(|x| [x, 50.0, x + 4.0, 55.0]).collect();
    let with_line = |to: Point| {
        let page = Page { paths: vec![crate::page::Path { segments: vec![Segment::Line([38.0, 52.0], to)], ..Default::default() }], ..Page::default() };
        let mut groups: Vec<Group> = frames.iter().map(|f| Group { frame: *f, ..Group::default() }).collect();
        groups.push(Group { frame: [38.0, 52.0, to[0], to[1]], paths: vec![0], ..Group::default() });
        let blocks = [Block { text: "Y1".into(), frame: [32.0, 51.0, 36.0, 53.5], terminal: false }];
        let d = Drawing { groups, ..Drawing::default() };
        (is_line(&page, &d.groups[4]), assign(&page, &d, &[0, 1, 2, 3, 4], &blocks).into_keys().collect::<Vec<_>>())
    };
    assert_eq!(with_line([108.0, 53.0]), (true, vec![0]));
    // A short one may be a part of a device.
    assert_eq!(with_line([60.0, 53.0]), (false, vec![0, 1, 4]));
}

#[test]
fn a_tag_between_a_device_and_the_terminal_at_it_is_of_the_one_it_names() {
    // A breaker, and a terminal at its lower connection or some way off; the tag is at the left of both.
    let tagged = |tag: &str, gap: f64, round: bool| {
        let top = 60.0 + gap;
        let ring = if round { Segment::Circle { c: [52.0, top + 0.6], r: 0.6 } } else { Segment::Line([51.4, top], [52.6, top + 1.2]) };
        let stroke = Some(crate::page::Stroke { color: [0; 3], width: 0.25, dash: Vec::new() });
        let page = Page { paths: vec![crate::page::Path { segments: vec![ring], stroke, ..Default::default() }], ..Page::default() };
        let groups = vec![Group { frame: [51.0, 50.0, 63.0, 60.0], ..Group::default() }, Group { frame: [51.4, top, 52.6, top + 1.2], paths: vec![0], ..Group::default() }];
        let blocks = [Block { text: tag.into(), frame: [46.0, 59.0, 49.9, 61.5], terminal: false }];
        assign(&page, &Drawing { groups, ..Drawing::default() }, &[0, 1], &blocks).into_keys().collect::<Vec<_>>()
    };
    assert_eq!(tagged("-F3", 0.0, true), [0]);
    assert_eq!(tagged("-X3", 0.0, true), [1]);
    // Some way off it is as near to both.
    assert!(tagged("-F3", 0.3, true).is_empty() && tagged("-X3", 0.3, true).is_empty());
    // Two devices that meet are one.
    assert_eq!(tagged("-F3", 0.0, false), [0, 1]);
}

#[test]
fn a_name_some_way_off_a_device_and_the_terminal_at_it_is_of_neither() {
    let found = |gap: f64| {
        let stroke = Some(crate::page::Stroke { color: [0; 3], width: 0.25, dash: Vec::new() });
        let page = Page { paths: vec![crate::page::Path { segments: vec![Segment::Circle { c: [52.0, 50.6], r: 0.6 }], stroke, ..Default::default() }], ..Page::default() };
        let groups = vec![Group { frame: [51.0, 50.0, 63.0, 60.0], ..Group::default() }, Group { frame: [51.4, 50.0, 52.6, 51.2], paths: vec![0], ..Group::default() }];
        let blocks = [Block { text: "-F3".into(), frame: [46.0 - gap, 50.0, 50.9 - gap, 52.0], terminal: false }];
        assign(&page, &Drawing { groups, ..Drawing::default() }, &[0, 1], &blocks).into_keys().collect::<Vec<_>>()
    };
    assert_eq!((found(0.0), found(8.0)), (vec![0], vec![]));
}

#[test]
fn a_page_of_thousands_of_poles_gets_its_tags_in_time() {
    // 30 rows of 50 poles, with a tag at the first of each.
    let frames: Vec<Rect> = (0..1500).map(|k| [50.0 + f64::from(k % 50) * 10.0, 50.0 + f64::from(k / 50) * 30.0]).map(|[x, y]| [x, y, x + 4.0, y + 10.0]).collect();
    let names: Vec<String> = (0..30).map(|k| format!("K{k}")).collect();
    let tags: Vec<(&str, Rect)> = names.iter().enumerate().map(|(k, s)| (s.as_str(), 53.0 + k as f64 * 30.0)).map(|(s, y)| (s, [42.0, y, 47.0, y + 3.0])).collect();
    let started = std::time::Instant::now();
    let found = found(&frames, &tags);
    assert!(found.len() == 1500 && found.iter().all(|(g, t)| *t == names[g / 50]), "{} tags", found.len());
    assert!(started.elapsed() < openecraft_base::timing::limit(std::time::Duration::from_secs(3)), "{:?}", started.elapsed());
}

/// Symbols in level conductors at x = 60 to 64 and these heights, each with these names at its left and right end, a dashed
/// line through all of them and the first one's tag above it.
fn stacked(ys: &[f64], names: &[[&str; 2]], link: bool, more: &[(&str, f64, f64)]) -> Vec<(usize, String)> {
    let text = |s: &str, x: f64, y: f64| crate::page::Text { text: s.into(), at: [x, y], width: 1.5, size: 1.3, ..Default::default() };
    let pin = |x: f64, y: f64, dir: Dir| Pin { at: [x, y + 1.0], wire: None, dir: Some(dir) };
    let groups = ys.iter().map(|y| Group { frame: [60.0, *y, 64.0, y + 2.0], pins: vec![pin(60.0, *y, Dir::Left), pin(64.0, *y, Dir::Right)], ..Group::default() }).collect();
    let mut page = Page { texts: more.iter().map(|(s, x, y)| text(s, *x, *y)).collect(), ..Page::default() };
    page.texts.extend(ys.iter().zip(names).flat_map(|(y, n)| [text(n[0], 58.0, y + 0.5), text(n[1], 64.5, y + 0.5)]));
    if link {
        let stroke = Some(crate::page::Stroke { color: [0; 3], width: 0.25, dash: vec![1.0, 1.0] });
        page.paths.push(crate::page::Path { segments: vec![Segment::Line([62.0, ys[0]], [62.0, ys[ys.len() - 1] + 2.0])], stroke, ..Default::default() });
    }
    let blocks = [Block { text: "-K3".into(), frame: [61.0, ys[0] - 2.5, 63.0, ys[0] - 1.2], terminal: false }];
    let found = assign(&page, &Drawing { groups, ..Drawing::default() }, &(0..ys.len()).collect::<Vec<_>>(), &blocks);
    found.into_iter().map(|(g, b)| (g, blocks[b].text.clone())).collect()
}

const POLE_NAMES: [[&str; 2]; 3] = [["1", "2"], ["3", "4"], ["5", "6"]];

#[test]
fn three_poles_below_each_other_have_one_tag_where_the_drawing_shows_it() {
    let all = named(&[(0, "-K3"), (1, "-K3"), (2, "-K3")]);
    assert_eq!(stacked(&[24.0, 28.0, 32.0], &POLE_NAMES, false, &[]), all);
    assert_eq!(stacked(&[24.0, 28.0, 32.0], &[], true, &[]), all);
}

#[test]
fn symbols_below_each_other_are_else_devices_of_their_own() {
    let first = named(&[(0, "-K3")]);
    // Nothing shows that they are one; the same names at each; names at one side alone.
    assert_eq!(stacked(&[24.0, 28.0, 32.0], &[], false, &[]), first);
    assert_eq!(stacked(&[24.0, 28.0, 32.0], &[["1", "2"]; 3], false, &[]), first);
    assert_eq!(stacked(&[24.0, 28.0, 32.0], &[["1", ""], ["3", ""], ["5", ""]], false, &[]), first);
    // A text at the second one that may be its tag, though its class is not known.
    assert_eq!(stacked(&[24.0, 28.0, 32.0], &POLE_NAMES, true, &[("CR7", 66.5, 29.5)]), first);
    // The rungs of a ladder, and steps that are not equal.
    assert_eq!(stacked(&[24.0, 28.0, 32.0, 36.0], &POLE_NAMES, true, &[]), first);
    assert_eq!(stacked(&[24.0, 28.0, 35.0], &POLE_NAMES, true, &[]), first);
}
