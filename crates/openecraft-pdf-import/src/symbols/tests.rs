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
