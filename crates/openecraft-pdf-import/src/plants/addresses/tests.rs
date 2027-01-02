use super::super::tests::{named, page, read, read_with};
use super::*;
use crate::page::Page;

/// A card with its tag and eight addresses, each with the number of its connection.
fn overview(function: &str, tag: &str, byte: &str) -> Page {
    let names: Vec<(String, String)> = (0..8).map(|k| (format!("{byte}.{k}"), (k + 1).to_string())).collect();
    let mut texts = vec![(tag, 37.0, 29.0)];
    for (k, (a, n)) in names.iter().enumerate() {
        texts.extend([(a.as_str(), 88.0, 82.0 + 8.0 * k as f64), (n.as_str(), 98.0, 80.0 + 8.0 * k as f64)]);
    }
    page(function, "7", &texts)
}

/// Cards of `=S1` with the tag `-A3`, each with its address in its box.
fn cards(addresses: &[&str]) -> Vec<(&'static str, f64, f64)> {
    (0..addresses.len()).map(|k| ("-A3", 50.0 + 100.0 * k as f64, 200.0)).collect()
}

fn sheet(addresses: &[&str], more: &[(&str, f64, f64)]) -> Page {
    let at: Vec<(&str, f64, f64)> = addresses.iter().enumerate().filter(|a| !a.1.is_empty()).map(|(k, a)| (*a, 60.0 + 100.0 * k as f64, 185.0)).collect();
    page("=S1", "1", &[&cards(addresses)[..], &at, more].concat())
}

const OWN: &str = "=S1+P1-A3";
const OTHER: &str = "=S2+P1-A3";

#[test]
fn an_address_has_a_byte_and_a_bit() {
    assert!(["E2.0", "A20.7", "I0.0", "Q0.1", "%I0.0", "%IX0.1"].iter().all(|s| address(s).is_some()));
    assert!(["E2.8", "E2", "M2.0", "2.0", "E2.0.1", "EA2.0", "E.0", "E2.10", "=E2.0", "-A2.0"].iter().all(|s| address(s).is_none()));
}

#[test]
fn cards_with_the_addresses_of_one_in_another_plant_are_that_card() {
    let main = || overview("=S2", "-A3", "E2");
    assert_eq!(read(vec![sheet(&["E2.0", "E2.1"], &[]), main()]), [OTHER; 2]);
    // On two sheets of the plant, the second one without a symbol.
    assert_eq!(read(vec![sheet(&["E2.0"], &[]), sheet(&["E2.5"], &[]), main()]), [OTHER]);
    // One address is a proof with the number of its connection only.
    assert_eq!(read(vec![sheet(&["E2.4"], &[]), main()]), [OWN]);
    assert_eq!(read_with(vec![sheet(&["E2.4"], &[]), main()], named(&[&["5"]])), [OTHER]);
    assert_eq!(read_with(vec![sheet(&["E2.4"], &[]), main()], named(&[&["4"]])), [OWN]);
}

#[test]
fn a_card_of_the_plant_itself_stays() {
    let main = || overview("=S2", "-A3", "E2");
    let two = || sheet(&["E2.0", "E2.1"], &[]);
    // One address of no card or of another one, one without an address, one address twice.
    for third in ["E5.0", "E4.0", "", "E2.1"] {
        assert_eq!(read(vec![sheet(&["E2.0", "E2.1", third], &[]), main(), overview("=S2", "-A4", "E4")]), [OWN; 3], "{third}");
    }
    // Two controllers with the same addresses, the plant's own overview, and one of another name.
    assert_eq!(read(vec![two(), main(), overview("=S3", "-A3", "E2")]), [OWN; 2]);
    assert_eq!(read(vec![two(), main(), overview("=S1", "-A3", "E2")]), [OWN; 2]);
    assert_eq!(read(vec![two(), overview("=S1", "-A3", "E2")]), [OWN; 2]);
    assert_eq!(read(vec![two(), overview("=S2", "-A4", "E2")]), [OWN; 2]);
    // The plant has a device of that name on another sheet, or a text says so.
    assert_eq!(read(vec![two(), main(), page("=S1", "2", &[("-A3", 50.0, 90.0)])]), [OWN; 2]);
    for text in ["=S1-A3", "=S1+P1 -A3", "&E1=S1+P1-A3:7", "+P1=S1-A3", "=S1-A2,-A3"] {
        assert_eq!(read(vec![two(), main(), page("=S4", "1", &[(text, 50.0, 90.0)])]), [OWN; 2], "{text}");
    }
    assert_eq!(read(vec![two(), main(), page("=S4", "1", &[("=S11-A3", 50.0, 90.0), ("=S1-A31", 50.0, 120.0)])]), [OTHER; 2]);
    // A coil.
    assert_eq!(read_with(vec![two(), main()], named(&[&["A1", "A2"], &[]])), [OWN; 2]);
}

#[test]
fn an_overview_has_its_tag_above_a_column_of_addresses() {
    let two = || sheet(&["E2.0", "E2.1"], &[]);
    let changed = |change: &dyn Fn(&mut Page)| {
        let mut main = overview("=S2", "-A3", "E2");
        change(&mut main);
        read(vec![two(), main])
    };
    assert_eq!(changed(&|_| ()), [OTHER; 2]);
    // Three addresses, a second tag beside the column, the tag at the right of it, and a reference to a third plant.
    assert_eq!(changed(&|p| p.texts.retain(|t| !["E2.3", "E2.4", "E2.5", "E2.6", "E2.7"].contains(&t.text.as_str()))), [OWN; 2]);
    let add = |p: &mut Page, s: &str, x: f64, y: f64| p.texts.push(Text { text: s.into(), at: [x, y], width: 6.0, size: 2.5, ..Text::default() });
    assert_eq!(changed(&|p| add(p, "-A9", 60.0, 100.0)), [OWN; 2]);
    assert_eq!(changed(&|p| p.texts.iter_mut().filter(|t| t.text == "-A3").for_each(|t| t.at[0] = 120.0)), [OWN; 2]);
    assert_eq!(changed(&|p| add(p, "=S3/1/1", 37.0, 32.5)), [OWN; 2]);
    // A second card at the right of the first one.
    assert_eq!(changed(&|p| add(p, "-A4", 231.0, 29.0)), [OTHER; 2]);
}

#[test]
fn symbols_read_at_the_tag_beside_their_own_change_nothing() {
    // The second symbol is taken for one of the first tag, the third tag is right.
    let shift = |_: &mut crate::symbols::Drawing, tags: &mut BTreeMap<usize, crate::tags::Tagged>| {
        let first = tags[&0].block;
        tags.entry(1).or_default().block = first;
    };
    let main = overview("=S2", "-A3", "E2");
    assert_eq!(read_with(vec![sheet(&["E2.0", "E2.1", "E2.2"], &[]), main], shift), [OTHER; 3]);
}

/// A sheet with `tag` and these addresses one below the other.
fn column(function: &str, tag: &str, addresses: &[&str]) -> Page {
    let mut texts = vec![(tag, 37.0, 29.0)];
    texts.extend(addresses.iter().enumerate().map(|(k, a)| (*a, 88.0, 82.0 + 8.0 * k as f64)));
    page(function, "7", &texts)
}

#[test]
fn an_address_below_a_tag_of_a_third_plant_is_of_two_controllers() {
    let all = |third: Page| read(vec![sheet(&["E2.0", "E2.1"], &[]), overview("=S2", "-A3", "E2"), third]);
    // A short card, the same under another tag, and one without its sign.
    for tag in ["-A3", "-A9", "A3"] {
        assert_eq!(all(column("=S3", tag, &["E2.0", "E2.1", "E2.2"])), [OWN; 2], "{tag}");
        assert_eq!(all(column("=S3", tag, &["E2.1"])), [OWN; 2], "{tag}");
    }
    // Other addresses, a list with a tag in each row, and the plant of the overview once more.
    assert_eq!(all(column("=S3", "-A3", &["E6.0", "E6.1", "E6.2"])), [OTHER; 2]);
    assert_eq!(all(page("=S3", "7", &[("-A3", 37.0, 29.0), ("-A3", 37.0, 82.0), ("E2.0", 88.0, 82.0)])), [OTHER; 2]);
    assert_eq!(all(column("=S2", "-K9", &["E2.0"])), [OTHER; 2]);
}

#[test]
fn two_plants_that_draw_one_address_have_a_controller_each() {
    let drawn = |function: &str, addresses: &[&str]| {
        let mut p = sheet(addresses, &[]);
        p.texts.iter_mut().filter(|t| t.text == "=S1").for_each(|t| t.text = function.into());
        p
    };
    let main = || overview("=S2", "-A3", "E2");
    assert_eq!(read(vec![drawn("=S1", &["E2.0", "E2.1"]), drawn("=S3", &["E2.0", "E2.5"]), main()]), [OWN; 2]);
    assert_eq!(read(vec![drawn("=S1", &["E2.0", "E2.1"]), drawn("=S3", &["E2.4", "E2.5"]), main()]), [OTHER; 2]);
    assert_eq!(read_with(vec![drawn("=S1", &["E2.4"]), drawn("=S3", &["E2.4"]), main()], named(&[&["5"]])), [OWN]);
}

#[test]
fn a_plant_with_an_overview_keeps_its_cards() {
    let all = |own: Page| read(vec![sheet(&["E2.0", "E2.1"], &[]), overview("=S2", "-A3", "E2"), own]);
    assert_eq!(all(overview("=S1", "-A4", "E4")), [OWN; 2]);
    assert_eq!(all(overview("=S1", "A3", "E2")), [OWN; 2]);
    assert_eq!(all(overview("=S1", "A4", "E4")), [OWN; 2]);
    assert_eq!(all(overview("=S3", "-A4", "E4")), [OTHER; 2]);
}

#[test]
fn a_card_has_addresses_without_a_gap_and_bytes_of_its_own() {
    let bits = |bytes: &[&str]| -> Vec<String> { bytes.iter().flat_map(|b| (0..8).map(move |k| format!("{b}.{k}"))).collect() };
    let all = |addresses: &[String], more: Vec<Page>| {
        let of: Vec<&str> = addresses.iter().map(String::as_str).collect();
        read([vec![sheet(&["E2.0", "E2.1"], &[]), column("=S2", "-A3", &of)], more].concat())
    };
    assert_eq!(all(&bits(&["E2", "E3"]), Vec::new()), [OTHER; 2]);
    assert_eq!(all(&bits(&["E2", "A2"]), Vec::new()), [OTHER; 2]);
    assert_eq!(all(&bits(&["E2", "E7"]), Vec::new()), [OWN; 2]);
    // The byte stands at another card as well; two halves of a byte are two cards.
    assert_eq!(all(&bits(&["E2", "E3"]), vec![column("=S2", "-A8", &["E2.4", "E2.5", "E2.6", "E2.7"])]), [OWN; 2]);
    assert_eq!(all(&bits(&["E2"])[..4], vec![column("=S2", "-A8", &["E2.4", "E2.5", "E2.6", "E2.7"])]), [OTHER; 2]);
}
