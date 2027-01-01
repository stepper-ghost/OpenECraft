use super::*;
use crate::symbols::Pin;

/// Coils with a word at the right of each, and contacts with one.
fn sheet(coils: &[&str], contacts: &[&str]) -> (Page, Drawing) {
    let text = |s: &str, x: f64, y: f64| Text { text: s.into(), at: [x, y], width: 1.5 * s.len() as f64, size: 2.5, ..Text::default() };
    let (mut page, mut d) = (Page { width: 420.0, height: 297.0, ..Page::default() }, Drawing::default());
    for (y, words, coil) in [(100.0, coils, true), (50.0, contacts, false)] {
        for (k, word) in words.iter().enumerate() {
            let x = 40.0 + 30.0 * k as f64;
            let pin = |y: f64| Pin { at: [x, y], wire: None, dir: None };
            d.groups.push(Group { frame: [x - 2.0, y, x + 2.0, y + 5.0], paths: Vec::new(), pins: vec![pin(y), pin(y + 5.0)], mark: false });
            page.texts.push(text(word, x + 5.0, y + 3.0));
            if coil {
                page.texts.extend([text("A1", x + 0.5, y - 0.5), text("A2", x + 0.5, y + 7.5)]);
            }
        }
    }
    (page, d)
}

fn of(coils: &[&str], contacts: &[&str]) -> Vec<String> {
    let (page, d) = sheet(coils, contacts);
    names([(&page, &d)].into_iter()).into_iter().collect()
}

#[test]
fn words_at_a_coil_and_its_contacts_are_names() {
    assert_eq!(of(&["up", "down", "run", "horn"], &["run", "up", "up", "down", "lamp"]), ["down", "run", "up"]);
}

#[test]
fn a_word_below_a_tag_tells_what_the_device_is_for() {
    let with = |up: f64, tag: &str, size: f64| {
        let (mut page, d) = sheet(&["up", "down", "run", "tank"], &["run", "up", "down", "tank"]);
        let at = page.texts.iter().find(|t| t.text == "tank").unwrap().at;
        page.texts.push(Text { text: tag.into(), at: [at[0], at[1] - up], width: 6.0, size, ..Text::default() });
        names([(&page, &d)].into_iter()).contains("tank")
    };
    assert!(!with(2.6, "KA1", 2.5) && !with(2.6, "-KA1", 2.5));
    // Farther up, a number of a conductor, and the small name of a connection.
    assert!(with(12.0, "KA1", 2.5) && with(2.6, "14", 2.5) && with(2.6, "T3", 1.0));
}

#[test]
fn a_word_beside_a_coil_with_a_tag_is_none() {
    let with = |texts: [&str; 3], up: f64| {
        let (mut page, d) = sheet(&["pump", "fan", "heater"], &["pump", "fan", "heater"]);
        page.texts.extend((0..3).map(|k| Text { text: texts[k].into(), at: [35.0 + 30.0 * k as f64, 100.0 - up], width: 4.0, size: 2.5, ..Text::default() }));
        names([(&page, &d)].into_iter()).len()
    };
    assert_eq!((with(["K1", "K2", "K3"], 1.0), with(["-K1", "-K2", "-K3"], 1.0)), (0, 0));
    // Too far away, and numbers of conductors.
    assert_eq!((with(["K1", "K2", "K3"], 12.0), with(["101", "102", "103"], 1.0)), (3, 3));
}

#[test]
fn words_that_tell_a_kind_are_none() {
    // Not exactly the same word, or none at a contact.
    assert!(of(&["up", "down", "run"], &["Up", "downs", "run"]).is_empty());
    // The same at several coils, the kind of a contact, and fewer than a plan that names so has.
    assert!(of(&["relay", "relay", "relay"], &["relay", "relay"]).is_empty());
    assert!(of(&["NO", "NC", "up"], &["NO", "NC", "up"]).is_empty());
    assert!(of(&["up", "down"], &["up", "down"]).is_empty());
}
