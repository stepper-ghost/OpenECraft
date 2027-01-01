use super::*;
use crate::page::Stroke;

fn path(segments: Vec<Segment>) -> Path {
    Path { segments, stroke: Some(Stroke { color: Default::default(), width: 0.25, dash: Vec::new() }), ..Path::default() }
}

fn line(a: Point, b: Point) -> Path {
    path(vec![Segment::Line(a, b)])
}

fn joined(paths: Vec<Path>) -> Page {
    let mut page = Page { paths, width: 420.0, height: 297.0, ..Page::default() };
    join(&mut page);
    page
}

/// Conductor, leg, blade, bar, leg and conductor from the bottom up.
fn closed_contact() -> Vec<Path> {
    vec![line([50.0, 75.0], [50.0, 60.0]), line([50.0, 60.0], [50.0, 55.0]), line([50.0, 55.0], [52.5, 49.4]), line([50.0, 50.0], [52.9, 50.0]), line([50.0, 45.0], [50.0, 50.0]), line([50.0, 45.0], [50.0, 35.0])]
}

#[test]
fn a_contact_takes_its_legs_and_the_bar_and_leaves_the_conductors() {
    let page = joined(closed_contact());
    assert_eq!(page.paths.iter().map(|p| p.segments.len()).collect::<Vec<_>>(), [1, 4, 1]);
}

#[test]
fn what_actuates_a_contact_is_a_part_of_it() {
    let mut all = closed_contact();
    all.extend([line([47.5, 52.5], [50.0, 52.5]), line([45.0, 52.5], [46.5, 52.5])]);
    all.push(path(vec![Segment::Line([42.0, 50.5], [45.0, 52.5]), Segment::Line([45.0, 52.5], [42.0, 54.5]), Segment::Line([42.0, 54.5], [42.0, 50.5])]));
    let page = joined(all);
    assert_eq!(page.paths.iter().map(|p| p.segments.len()).collect::<Vec<_>>(), [1, 9, 1]);
}

#[test]
fn a_line_that_couples_two_contacts_belongs_to_none() {
    let mut all = closed_contact();
    all.extend([line([47.5, 52.5], [49.0, 52.5]), line([49.8, 52.5], [51.4, 52.5]), line([52.4, 52.5], [54.0, 52.5])]);
    let page = joined(all);
    assert_eq!(page.paths.len(), 6);
}

#[test]
fn a_leg_at_a_joint_may_be_a_conductor() {
    let mut all = closed_contact();
    all.push(line([50.0, 60.0], [70.0, 60.0]));
    all.push(line([50.0, 45.0], [70.0, 45.0]));
    let before = all.len();
    assert_eq!(joined(all).paths.len(), before);
}

#[test]
fn a_line_through_the_gap_shows_there_is_none() {
    let mut all = closed_contact();
    all.push(line([50.0, 50.0], [50.0, 55.0]));
    let before = all.len();
    assert_eq!(joined(all).paths.len(), before);
}

#[test]
fn slanted_ends_of_conductors_belong_to_the_motor() {
    let circle = path(vec![Segment::Circle { c: [100.0, 100.0], r: 5.0 }]);
    let edge = 5.0 * std::f64::consts::FRAC_1_SQRT_2;
    let slant = line([100.0 - edge, 100.0 - edge], [94.0, 94.0]);
    let conductor = || line([94.0, 94.0], [94.0, 60.0]);
    let page = joined(vec![circle.clone(), slant.clone(), conductor()]);
    assert_eq!(page.paths.iter().map(|p| p.segments.len()).collect::<Vec<_>>(), [2, 1]);
    // Without a conductor it is a drawing.
    assert_eq!(joined(vec![circle, slant]).paths.len(), 2);
}

/// The leg of an earth down to its bars of these lengths, a millimetre apart.
fn bars(long: &[f64]) -> Vec<Path> {
    let mut all = vec![line([50.0, 40.0], [50.0, 60.0])];
    all.extend(long.iter().enumerate().map(|(k, l)| line([50.0 - l / 2.0, 60.0 + k as f64], [50.0 + l / 2.0, 60.0 + k as f64])));
    all
}

#[test]
fn the_bars_of_an_earth_are_one_path_and_its_leg_stays() {
    let page = joined(bars(&[5.0, 3.0, 1.0]));
    assert_eq!(page.paths.iter().map(|p| p.segments.len()).collect::<Vec<_>>(), [1, 3]);
    assert!(is_earth(&page.paths[1]) && !is_earth(&page.paths[0]));
    // The cells of a battery, two bars, bars with a line on across the first one, and one that ends beside the middle.
    let through = [bars(&[5.0, 3.0, 1.0]), vec![line([50.0, 60.0], [50.0, 70.0])]].concat();
    let mut beside = bars(&[5.0, 3.0, 1.0]);
    beside[0] = line([51.0, 40.0], [51.0, 60.0]);
    for all in [bars(&[5.0, 2.0, 5.0, 2.0]), bars(&[5.0, 3.0]), through, beside] {
        let before = all.len();
        assert_eq!(joined(all).paths.len(), before);
    }
}

/// A changeover contact whose free throw is drawn apart, `beside` the axis of its foot, and the conductor from it.
fn changeover(beside: f64, more: Option<Path>) -> Vec<Path> {
    let x = 50.0 + beside;
    let blade = path(vec![Segment::Line([51.1, 46.8], [50.0, 50.0]), Segment::Line([50.0, 50.0], [50.0, 51.4]), Segment::Line([50.0, 47.2], [51.4, 47.2])]);
    [line([50.0, 51.4], [50.0, 80.0]), blade, line([50.0, 47.2], [50.0, 45.8]), line([x, 47.2], [x - 1.4, 47.2]), line([x, 47.2], [x, 45.8]), line([x, 45.8], [x, 20.0])].into_iter().chain(more).collect()
}

#[test]
fn the_free_throw_of_a_changeover_contact_is_a_part_of_it() {
    let count = |p: Vec<Path>| joined(p).paths.iter().map(|p| p.segments.len()).collect::<Vec<_>>();
    assert_eq!(count(changeover(5.6, None)), [1, 5, 1, 1]);
    // Too far away, or something else goes on from its open end.
    assert_eq!(count(changeover(9.0, None)), [1, 3, 1, 1, 1, 1]);
    assert_eq!(count(changeover(5.6, Some(line([54.2, 47.2], [54.2, 60.0])))), [1, 3, 1, 1, 1, 1, 1]);
}

/// A capacitor drawn as its leads and its bars, `gap` apart, between two conductors.
fn capacitor_of(lead: f64, gap: f64, bars: [f64; 2]) -> Vec<Path> {
    let (up, down) = (60.0, 60.0 + gap);
    let bar = |y: f64, long: f64| line([50.0 - long / 2.0, y], [50.0 + long / 2.0, y]);
    vec![line([50.0, up - lead], [50.0, up]), line([50.0, down], [50.0, down + lead]), bar(up, bars[0]), bar(down, bars[1]), line([50.0, 20.0], [50.0, up - lead]), line([50.0, down + lead], [50.0, 100.0])]
}

#[test]
fn the_bars_and_leads_of_a_capacitor_are_one_path() {
    let count = |p: Vec<Path>| joined(p).paths.iter().map(|p| p.segments.len()).collect::<Vec<_>>();
    let page = joined(capacitor_of(4.5, 1.6, [4.2, 4.2]));
    assert_eq!(page.paths.iter().map(|p| p.segments.len()).collect::<Vec<_>>(), [4, 1, 1]);
    assert!(is_capacitor(&page.paths[0]) && !is_capacitor(&page.paths[1]));
    let apart = [1; 6].to_vec();
    // Conductors that lead right up to the bars, unequal bars as of a battery, and bars far apart.
    assert_eq!(count(capacitor_of(12.0, 1.6, [4.2, 4.2])), apart);
    assert_eq!(count(capacitor_of(4.5, 1.6, [4.2, 2.0])), apart);
    assert_eq!(count(capacitor_of(4.5, 3.5, [4.2, 4.2])), apart);
    // Something else goes on from the middle of a bar, and lines that were not drawn together.
    let more = [capacitor_of(4.5, 1.6, [4.2, 4.2]), vec![line([50.0, 60.0], [50.0, 61.6])]].concat();
    assert_eq!(count(more), [1; 7]);
    let mut late = capacitor_of(4.5, 1.6, [4.2, 4.2]);
    let bar = late.remove(3);
    late.push(bar);
    assert_eq!(count(late), apart);
}
