use super::*;
use crate::symbols::Group;
use crate::tags::Side;

const WIDTH: f64 = 420.0;

fn text(s: &str, x: f64, y: f64) -> Text {
    Text { text: s.into(), at: [x, y], width: 6.0, size: 2.5, ..Text::default() }
}

/// A sheet with its plant, place and number in the title block, ten columns, and texts.
pub(super) fn page(function: &str, number: &str, texts: &[(&str, f64, f64)]) -> Page {
    let mut all: Vec<Text> = (0..10).map(|k| text(&k.to_string(), 20.0 + 42.0 * f64::from(k), 8.0)).collect();
    all.extend([text(function, 380.0, 284.0), text("+P1", 380.0, 288.0), text(number, 410.0, 294.0)]);
    all.extend(texts.iter().map(|t| text(t.0, t.1, t.2)));
    Page { width: WIDTH, height: 297.0, texts: all, ..Page::default() }
}

/// The tags of boxes 20 mm high above their tags on the first of the sheets, by the place of the tag.
pub(super) fn read(pages: Vec<Page>) -> Vec<String> {
    read_with(pages, |_, _| ())
}

pub(super) fn read_with(pages: Vec<Page>, change: impl Fn(&mut Drawing, &mut BTreeMap<usize, Tagged>)) -> Vec<String> {
    let doc = Document { pages, ..Document::default() };
    let first = &doc.pages[0];
    let function = first.texts.iter().find(|t| t.text.starts_with('=')).map_or("", |t| &t.text);
    let at: Vec<&Text> = first.texts.iter().filter(|t| t.text.starts_with('-')).collect();
    let mut d = Drawing { groups: at.iter().map(|t| Group { frame: [t.at[0], t.at[1] - 30.0, t.at[0] + 30.0, t.at[1] - 5.0], ..Group::default() }).collect(), ..Drawing::default() };
    let mut tags: BTreeMap<usize, Tagged> = at.iter().enumerate().map(|(k, t)| (k, Tagged { tag: format!("{function}+P1{}", t.text), block: Some((t.bounds(), Side::Below)), ..Tagged::default() })).collect();
    change(&mut d, &mut tags);
    let mut shown: Vec<Shown> = doc.pages.iter().map(|_| None).collect();
    shown[0] = Some((&d, &mut tags));
    assign(&doc, &mut shown);
    drop(shown);
    tags.into_values().map(|t| t.tag).collect()
}

#[test]
fn a_part_belongs_to_the_plant_its_reference_leads_to() {
    for to in ["=S2/1/4", "=S2/1.4", "=S2+P1/1/4", "&E1=S2/1/4", "=S2/1.4:B"] {
        let part = page("=S1", "1", &[("-A5", 50.0, 200.0), (to, 50.0, 203.5)]);
        assert_eq!(read(vec![part, page("=S2", "1", &[("-A5", 188.0, 100.0)])]), ["=S2+P1-A5"], "{to}");
    }
    // No such sheet, no such tag on it, another place, two there and none in the column; the reference beside the tag.
    let part = |to: &str, y: f64| page("=S1", "1", &[("-A5", 50.0, 200.0), (to, 50.0, y)]);
    let own = ["=S1+P1-A5"];
    assert_eq!(read(vec![part("=S3/1/4", 203.5), page("=S2", "1", &[("-A5", 188.0, 100.0)])]), own);
    assert_eq!(read(vec![part("=S2/1/4", 203.5), page("=S2", "1", &[("-A6", 188.0, 100.0)])]), own);
    assert_eq!(read(vec![part("=S2+P2/1/4", 203.5), page("=S2", "1", &[("-A5", 188.0, 100.0)])]), own);
    assert_eq!(read(vec![part("=S2/1/4", 203.5), page("=S2", "1", &[("-A5", 20.0, 100.0), ("-A5", 300.0, 100.0)])]), own);
    assert_eq!(read(vec![part("=S2/1/4", 212.0), page("=S2", "1", &[("-A5", 188.0, 100.0)])]), own);
    // What stands there is a part itself.
    assert_eq!(read(vec![part("=S2/1/4", 203.5), page("=S2", "1", &[("-A5", 188.0, 100.0), ("=S3/1/1", 188.0, 103.5)])]), own);
}

#[test]
fn the_reference_may_stand_above_the_tag_of_a_box() {
    let main = || page("=S2", "1", &[("-A5", 188.0, 100.0)]);
    assert_eq!(read(vec![page("=S1", "1", &[("-A5", 50.0, 200.0), ("=S2/1/4", 50.0, 196.5)]), main()]), ["=S2+P1-A5"]);
    // Between two tags it is that of the upper one; the one below the tag says more, and one farther up nothing.
    assert_eq!(read(vec![page("=S1", "1", &[("-A6", 50.0, 193.0), ("=S2/1/4", 50.0, 196.5), ("-A5", 50.0, 200.0)]), main()])[1], "=S1+P1-A5");
    assert_eq!(read(vec![page("=S1", "1", &[("=S2/1/4", 50.0, 196.5), ("-A5", 50.0, 200.0), ("/2/4", 50.0, 203.5)]), main()]), ["=S1+P1-A5"]);
    assert_eq!(read(vec![page("=S1", "1", &[("=S2/1/4", 50.0, 190.0), ("-A5", 50.0, 200.0)]), main()]), ["=S1+P1-A5"]);
}

#[test]
fn a_reference_within_the_plant_leaves_the_tag() {
    let first = page("=S1", "1", &[("-K1", 50.0, 200.0), ("/2/4", 50.0, 203.5)]);
    let others = [page("=S1", "2", &[("-K1", 188.0, 100.0)]), page("=S2", "2", &[("-K1", 188.0, 100.0)])];
    assert_eq!(read([vec![first], others.to_vec()].concat()), ["=S1+P1-K1"]);
}

#[test]
fn two_devices_of_one_short_tag_stay_apart() {
    // Each on the sheet of its plant; a part of the other one on the first sheet.
    let second = || page("=S2", "1", &[("-K1", 188.0, 100.0)]);
    let first = page("=S1", "1", &[("-K1", 50.0, 120.0), ("-K1", 150.0, 200.0), ("=S2/1/4", 150.0, 203.5)]);
    assert_eq!(read(vec![first, second()]), ["=S1+P1-K1", "=S2+P1-K1"]);
    // In one row, but the plant has a device of that name on another sheet.
    let first = page("=S1", "1", &[("-K1", 50.0, 200.0), ("-K1", 150.0, 200.0), ("=S2/1/4", 150.0, 203.5)]);
    assert_eq!(read(vec![first, second(), page("=S1", "2", &[("-K1", 50.0, 90.0)])]), ["=S1+P1-K1", "=S2+P1-K1"]);
}

#[test]
fn a_card_in_the_row_of_a_part_is_one_more_of_it() {
    let main = || page("=S2", "1", &[("-A5", 188.0, 100.0), ("-A5", 300.0, 100.0)]);
    let cards = |more: &[(&str, f64, f64)]| page("=S1", "1", &[&[("-A5", 50.0, 200.0), ("=S2/1/4", 50.0, 203.5), ("-A5", 150.0, 200.0)], more].concat());
    assert_eq!(read(vec![cards(&[]), main()]), ["=S2+P1-A5", "=S2+P1-A5"]);
    // References of the tag that differ: one within the plant, one to another plant.
    assert_eq!(read(vec![cards(&[("-A5", 250.0, 200.0), ("/1/2", 250.0, 203.5)]), main()]), ["=S2+P1-A5", "=S1+P1-A5", "=S1+P1-A5"]);
    let other = page("=S3", "1", &[("-A5", 20.0, 100.0)]);
    assert_eq!(read(vec![cards(&[("-A5", 250.0, 200.0), ("=S3/1/0", 250.0, 203.5)]), main(), other]), ["=S2+P1-A5", "=S1+P1-A5", "=S3+P1-A5"]);
}

#[test]
fn cards_of_one_device_on_two_sheets_say_together_whose_they_are() {
    // On each of two sheets of `=S1` a card with a reference and one without; the tags of the first sheet.
    let of = |more: Vec<Page>, names: [&str; 4]| {
        let cards = |number: &str| page("=S1", number, &[("-A5", 50.0, 200.0), ("=S2/1/4", 50.0, 203.5), ("-A5", 150.0, 200.0)]);
        let doc = Document { pages: [vec![cards("1"), cards("2"), page("=S2", "1", &[("-A5", 188.0, 100.0)])], more].concat(), ..Document::default() };
        let at = |p: usize| doc.pages[p].texts.iter().filter(|t| t.text.starts_with('-')).collect::<Vec<_>>();
        let mut all: Vec<(Drawing, BTreeMap<usize, Tagged>)> = (0..2).map(|p| {
            let groups = at(p).iter().map(|t| Group { frame: [t.at[0], t.at[1] - 30.0, t.at[0] + 30.0, t.at[1] - 5.0], ..Group::default() }).collect();
            let tags = at(p).iter().enumerate().map(|(k, t)| (k, Tagged { tag: "=S1+P1-A5".into(), block: Some((t.bounds(), Side::Below)), names: vec![names[2 * p + k].into()], ..Tagged::default() })).collect();
            (Drawing { groups, ..Drawing::default() }, tags)
        }).collect();
        let mut shown: Vec<Shown> = all.iter_mut().map(|(d, t)| Some((&*d, t))).collect();
        shown.extend((2..doc.pages.len()).map(|_| None));
        assign(&doc, &mut shown);
        drop(shown);
        all.iter().flat_map(|a| a.1.values().map(|t| t.tag.clone())).collect::<Vec<_>>()
    };
    let (own, other) = ("=S1+P1-A5", "=S2+P1-A5");
    assert_eq!(of(Vec::new(), ["1", "2", "3", "4"]), [other; 4]);
    // The plant has one of its own on a third sheet, or a connection is shown on both.
    assert_eq!(of(vec![page("=S1", "3", &[("-A5", 50.0, 90.0)])], ["1", "2", "3", "4"]), [other, own, other, own]);
    assert_eq!(of(Vec::new(), ["1", "2", "3", "2"]), [other, own, other, own]);
}

/// The names of the connections of each symbol.
pub(super) fn named(names: &'static [&[&str]]) -> impl Fn(&mut Drawing, &mut BTreeMap<usize, Tagged>) {
    move |_, tags| tags.values_mut().zip(names).for_each(|(t, n)| t.names = n.iter().map(|n| n.to_string()).collect())
}

#[test]
fn a_contact_of_the_plant_beside_one_of_another_plant_keeps_its_tag() {
    let main = || page("=S2", "1", &[("-K1", 188.0, 100.0)]);
    let contacts = |more: &[(&str, f64, f64)]| page("=S1", "1", &[&[("-K1", 50.0, 200.0), ("-K1", 150.0, 200.0), ("=S2/1/4", 150.0, 203.5)], more].concat());
    let own = ["=S1+P1-K1", "=S2+P1-K1"];
    // The coil on the same sheet, and the tag with its plant on any sheet, also in another place of the plant.
    let coil = read_with(vec![contacts(&[("-K1", 250.0, 90.0)]), main()], named(&[&["13", "14"], &["23", "24"], &["A1", "A2"]]));
    assert_eq!(coil, ["=S1+P1-K1", "=S2+P1-K1", "=S1+P1-K1"]);
    for tag in ["=S1+P1-K1", "=S1+P9-K1", "=S1-K1"] {
        assert_eq!(read(vec![contacts(&[(tag, 250.0, 90.0)]), main()]), own, "{tag}");
        assert_eq!(read(vec![contacts(&[]), main(), page("=S4", "1", &[(tag, 50.0, 90.0)])]), own, "{tag}");
    }
    assert_eq!(read(vec![contacts(&[]), main(), page("=S4", "1", &[("=S11-K1", 50.0, 90.0)])]), ["=S2+P1-K1", "=S2+P1-K1"]);
    // Two contacts of one name are of two devices.
    assert_eq!(read_with(vec![contacts(&[]), main()], named(&[&["13", "14"], &["13", "14"]])), own);
}

#[test]
fn terminals_in_the_row_of_a_part_keep_their_tags() {
    let first = page("=S1", "1", &[("-X1", 50.0, 200.0), ("-X1", 150.0, 200.0), ("=S2/1/4", 150.0, 203.5)]);
    assert_eq!(read(vec![first, page("=S2", "1", &[("-X1", 188.0, 100.0)])]), ["=S1+P1-X1", "=S2+P1-X1"]);
}

#[test]
fn a_coil_and_the_reference_of_a_conductor_change_nothing() {
    let pages = || vec![page("=S1", "1", &[("-K1", 50.0, 200.0), ("=S2/1/4:B", 50.0, 203.5)]), page("=S2", "1", &[("-K1", 188.0, 100.0)])];
    assert_eq!(read(pages()), ["=S2+P1-K1"]);
    assert_eq!(read_with(pages(), named(&[&["A1", "A2"]])), ["=S1+P1-K1"]);
    let arrow = crate::symbols::Interruption { at: [50.0, 203.0], target: "=S2/1/4:B".into(), more: Vec::new(), name: None, net: 0, leaves: true, path: 0, texts: vec![14] };
    assert_eq!(pages()[0].texts[14].text, "=S2/1/4:B");
    assert_eq!(read_with(pages(), |d, _| d.interruptions = vec![arrow.clone()]), ["=S1+P1-K1"]);
}

#[test]
fn what_a_reference_leaves_out_is_that_of_its_sheet() {
    let first = || page("=S1", "1", &[("-A5", 50.0, 200.0), ("=S2/1/4", 50.0, 203.5)]);
    let moved = |function: &str, place: &str| {
        let mut p = page(function, "1", &[("-A5", 188.0, 100.0)]);
        p.texts.iter_mut().filter(|t| t.text == "+P1").for_each(|t| t.text = place.into());
        p
    };
    assert_eq!(read(vec![first(), moved("=S2", "+P9")]), ["=S1+P1-A5"]);
    assert_eq!(read(vec![first(), moved("Drive", "+P1")]), ["=S1+P1-A5"]);
    // The only one on a sheet without numbers of columns; with them it has to stand in the column.
    let mut bare = page("=S2", "1", &[("-A5", 20.0, 100.0)]);
    assert_eq!(read(vec![first(), bare.clone()]), ["=S1+P1-A5"]);
    bare.texts.drain(..10);
    assert_eq!(read(vec![first(), bare]), ["=S2+P1-A5"]);
}

#[test]
fn a_main_function_in_the_frame_of_another_place_is_not_named_by_its_sheet() {
    let first = page("=S1", "1", &[("-A5", 50.0, 200.0), ("=S2/1/4", 50.0, 203.5)]);
    let mut main = page("=S2", "1", &[("-A5", 188.0, 100.0), ("+P7", 142.0, 61.0)]);
    assert_eq!(read(vec![first.clone(), main.clone()]), ["=S2+P1-A5"]);
    let c = [[150.0, 60.0], [250.0, 60.0], [250.0, 160.0], [150.0, 160.0]];
    main.paths = (0..4).map(|k| crate::page::Path { segments: vec![crate::page::Segment::Line(c[k], c[(k + 1) % 4])], ..Default::default() }).collect();
    assert_eq!(read(vec![first, main]), ["=S1+P1-A5"]);
}

#[test]
fn cards_of_one_type_in_a_row_are_one_device() {
    // The part with the reference has no symbol that was read, and the boxes differ in height.
    let first = |more: &[(&str, f64, f64)]| page("=S1", "1", &[&[("-A6", 50.0, 200.0), ("=S2/1/4", 50.0, 203.5), ("-A6", 150.0, 200.0), ("-A6", 250.0, 200.0), ("DI 16X24V", 51.0, 192.0)], more].concat());
    let main = || page("=S2", "1", &[("-A6", 188.0, 100.0)]);
    let lower = |d: &mut Drawing, _: &mut BTreeMap<usize, Tagged>| (1..3).for_each(|k| d.groups[k].frame[1] += 3.0 * k as f64);
    let types = [("DI 16X24V", 151.0, 192.0), ("DI 16X24V", 251.0, 192.0)];
    assert_eq!(read_with(vec![first(&types), main()], lower), ["=S2+P1-A6"; 3]);
    // Of another type, or without one; the one beside it is a device of the plant then.
    for other in [&[][..], &types[..1], &[types[0], ("DO 16X24V", 251.0, 192.0)]] {
        assert_eq!(read_with(vec![first(other), main()], lower), ["=S2+P1-A6", "=S1+P1-A6", "=S1+P1-A6"], "{other:?}");
    }
}
