use super::*;
use crate::page::Text;
use crate::symbols::{Group, Pin};
use crate::tags::{read, Style};

fn text(s: &str, x: f64, y: f64) -> Text {
    Text { text: s.into(), at: [x, y], width: 1.1 * s.len() as f64, size: 2.0, ..Text::default() }
}

fn lines(all: &[[f64; 4]]) -> Vec<Path> {
    all.iter().map(|l| Path { segments: vec![Segment::Line([l[0], l[1]], [l[2], l[3]])], ..Path::default() }).collect()
}

/// A card of 40 mm at `x` with its connection, the address and a field for `name` between lines, and room for more below.
fn card_at(x: f64, name: &str) -> (Vec<Path>, Vec<Text>, Group) {
    let (r, y) = (x + 40.0, [100.0, 108.0, 112.0, 116.0, 130.0]);
    let mut all: Vec<[f64; 4]> = y.iter().map(|y| [x, *y, r, *y]).collect();
    all.extend([[x, y[0], x, y[4]], [r, y[0], r, y[4]]]);
    let pin = Group { frame: [x + 7.0, 102.0, x + 9.0, 104.0], pins: vec![Pin { at: [x + 8.0, 102.0], wire: None, dir: None }], ..Group::default() };
    (lines(&all), vec![text("E4.2", x + 15.0, 111.0), text(name, x + 8.0, 115.0)], pin)
}

/// The tags of the connections of cards side by side with `=S1+P1-B3` and `=S1+P1-B4` in them, the first one with `tag` at
/// `at` from its left side.
fn tags(tag: &str, at: [f64; 2], more: impl Fn(&mut Page, &mut Drawing), alone_too: &[&str]) -> Vec<String> {
    let (mut page, mut d) = (Page { width: 420.0, height: 297.0, ..Page::default() }, Drawing::default());
    for (k, name) in ["=S1+P1-B3", "=S1+P1-B4"].iter().enumerate() {
        let (paths, texts, pin) = card_at(100.0 + 50.0 * k as f64, name);
        page.paths.extend(paths);
        page.texts.extend(texts);
        d.groups.push(pin);
    }
    page.texts.push(text(tag, 100.0 + at[0], at[1]));
    more(&mut page, &mut d);
    let other = Page { width: 420.0, height: 297.0, texts: alone_too.iter().map(|s| text(s, 50.0, 50.0)).collect(), ..Page::default() };
    let doc = Document { pages: vec![page, other], ..Document::default() };
    let page = without(&doc.pages[0], &d, &alone(&doc)).unwrap_or_else(|| doc.pages[0].clone());
    let found = read(&page, &d, Style::Signed);
    (0..d.groups.len()).map(|g| found.get(&g).map_or(String::new(), |t| t.tag.clone())).collect()
}

const BOTH: [&str; 2] = ["-B3", "-B4"];

#[test]
fn the_device_a_card_leads_to_is_not_its_tag() {
    let found = tags("-A4", [0.0, 132.6], |_, _| (), &BOTH);
    assert_eq!(found[0], "-A4");
    // The one beside it has no tag of its own.
    assert!(["", "-A4"].contains(&found[1].as_str()), "{found:?}");
    assert_eq!(tags("=S2-A4", [0.0, 132.6], |_, _| (), &BOTH)[0], "=S2-A4");
}

#[test]
fn a_tag_with_a_plant_stays_where_it_may_be_that_of_the_box() {
    let gone = |tag: &str, at: [f64; 2], more: &dyn Fn(&mut Page, &mut Drawing), others: &[&str]| {
        let mut page = Page { width: 420.0, height: 297.0, ..Page::default() };
        let (paths, texts, pin) = card_at(100.0, "=S1+P1-B3");
        (page.paths, page.texts) = (paths, texts);
        page.texts.push(text(tag, 100.0 + at[0], at[1]));
        // The lines of the field may be symbols without connections.
        let border = Group { frame: [100.0, 112.0, 140.0, 112.0], ..Group::default() };
        let mut d = Drawing { groups: vec![pin, border], ..Drawing::default() };
        more(&mut page, &mut d);
        let other = Page { width: 420.0, height: 297.0, texts: others.iter().map(|s| text(s, 50.0, 50.0)).collect(), ..Page::default() };
        let doc = Document { pages: vec![page, other], ..Document::default() };
        without(&doc.pages[0], &d, &alone(&doc)).is_some()
    };
    let corner = [0.0, 132.6];
    assert!(gone("-A4", corner, &|_, _| (), &["-B3"]));
    // No device of that name elsewhere, or only with its plant.
    assert!(!gone("-A4", corner, &|_, _| (), &[]));
    assert!(!gone("-A4", corner, &|_, _| (), &["=S1+P1-B3", "-B33"]));
    // At the corner stands the same device, a strip, a cable, another text or nothing near.
    for tag in ["-B3", "-X4", "-W4", "Type 4"] {
        assert!(!gone(tag, corner, &|_, _| (), &["-B3"]), "{tag}");
    }
    assert!(!gone("-A4", [20.0, 132.6], &|_, _| (), &["-B3"]));
    assert!(!gone("-A4", [0.0, 145.0], &|_, _| (), &["-B3"]));
    // Something is drawn in the field: the text may be its tag.
    let in_field = |_: &mut Page, d: &mut Drawing| d.groups.push(Group { frame: [105.0, 113.0, 107.0, 115.0], pins: vec![Pin { at: [106.0, 113.0], wire: None, dir: None }], ..Group::default() });
    assert!(!gone("-A4", corner, &in_field, &["-B3"]));
    // The field is the head of the box, and the text stands in no field.
    let head = |p: &mut Page, _: &mut Drawing| {
        for s in p.paths.iter_mut().flat_map(|q| &mut q.segments) {
            if let Segment::Line(a, b) = s {
                (a[1], b[1]) = (a[1].max(112.0), b[1].max(112.0));
            }
        }
    };
    assert!(!gone("-A4", corner, &head, &["-B3"]));
    assert!(!gone("-A4", corner, &|p, _| p.paths.retain(|q| q.bounds().is_none_or(|b| b[1] != b[3] || b[1] < 101.0 || b[1] > 129.0)), &["-B3"]));
}
