use super::*;
use crate::page::{Point, Rect};
use crate::symbols::{Group, Pin};

fn pin(at: Point, wire: usize) -> Pin {
    Pin { at, wire: Some(wire), dir: None }
}

fn group(frame: Rect, pins: Vec<Pin>) -> Group {
    Group { frame, paths: vec![0], pins, ..Group::default() }
}

#[test]
fn the_frame_of_the_sheet_is_no_symbol() {
    let page = Page { width: 420.0, height: 297.0, ..Page::default() };
    let left = |frame: Rect| {
        let mut d = Drawing { groups: vec![group(frame, vec![pin([frame[2], 40.0], 0)])], ..Drawing::default() };
        leave_sheet_frame(&page, &mut d);
        d.groups[0].pins.len()
    };
    assert_eq!(left([10.0, 10.0, 410.0, 287.0]), 0);
    // A long module and a box as high as the sheet.
    assert_eq!(left([10.0, 30.0, 410.0, 120.0]), 1);
    assert_eq!(left([100.0, 10.0, 200.0, 287.0]), 1);
}
