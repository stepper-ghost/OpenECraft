use super::*;
use crate::page::Stroke;

fn line(z: usize, a: Point, b: Point) -> Path {
    Path { segments: vec![Segment::Line(a, b)], stroke: Some(Stroke { color: Default::default(), width: 0.25, dash: Vec::new() }), z, ..Path::default() }
}

fn ring(apart: usize) -> Page {
    let c = [[10.0, 10.0], [40.0, 10.0], [40.0, 30.0], [10.0, 30.0]];
    Page { paths: (0..4).map(|k| line(k * apart, c[k], c[(k + 1) % 4])).collect(), ..Page::default() }
}

#[test]
fn four_lines_around_make_a_box() {
    for apart in [1, 50] {
        let mut page = ring(apart);
        join_boxes(&mut page);
        assert_eq!((page.paths.len(), page.paths[0].segments.len()), (1, 4));
    }
}

#[test]
fn a_ring_of_conductors_is_no_box() {
    let mut page = ring(50);
    page.paths.push(Path { segments: vec![Segment::Circle { c: [20.0, 10.0], r: 0.5 }], fill: Some(Default::default()), z: 300, ..Path::default() });
    join_boxes(&mut page);
    assert_eq!(page.paths.len(), 5);
}

#[test]
fn a_slant_at_a_joint_becomes_its_corner() {
    // A conductor down from a rail, its first piece drawn a second time beside the slant.
    let mut page = Page { paths: vec![line(0, [10.0, 10.0], [60.0, 10.0]), line(1, [30.0, 11.4], [30.0, 40.0]), line(2, [30.0, 11.4], [31.4, 10.0])], ..Page::default() };
    join_nodes(&mut page);
    let lines: Vec<Stretch> = page.paths.iter().flat_map(all_stretches).collect();
    assert!(lines.iter().all(|(a, b)| (a[0] - b[0]).abs() < 0.01 || (a[1] - b[1]).abs() < 0.01), "{lines:?}");
    assert!(lines.iter().any(|(a, b)| dist(*a, [30.0, 10.0]).min(dist(*b, [30.0, 10.0])) < 0.01), "{lines:?}");
}

#[test]
fn only_a_long_line_a_trace_off_its_axis_is_made_square() {
    let of = |b: Point| {
        let mut page = Page { paths: vec![line(0, [10.0, 10.0], b)], ..Page::default() };
        square_up(&mut page);
        page.paths[0].segments.len()
    };
    assert_eq!([of([10.2, 40.0]), of([10.0, 40.0]), of([10.2, 14.0]), of([12.0, 40.0])], [3, 1, 1, 1]);
}
