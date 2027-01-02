use super::*;
use crate::page::Text;

fn text(s: &str, x: f64, y: f64) -> Text {
    Text { text: s.into(), at: [x, y], width: 1.2 * s.len() as f64, size: 2.5, ..Text::default() }
}

/// A sheet with ten columns, its plant, place and number in the title block, and texts.
fn sheet(function: &str, number: &str, texts: &[(&str, f64, f64)]) -> Page {
    let mut all: Vec<Text> = (0..10).map(|k| text(&k.to_string(), 20.0 + 42.0 * f64::from(k), 8.0)).collect();
    all.extend([text(function, 380.0, 284.0), text("+P1", 380.0, 288.0), text(number, 410.0, 294.0)]);
    all.extend(texts.iter().map(|t| text(t.0, t.1, t.2)));
    Page { width: 420.0, height: 297.0, texts: all, ..Page::default() }
}

/// The texts of the first sheet that change, as they are read.
fn read(pages: Vec<Page>) -> Option<Vec<String>> {
    let doc = Document { pages, ..Document::default() };
    let to = with_dots(&doc)?;
    Some(doc.pages[0].texts.iter().zip(&to.pages[0].texts).filter(|(a, b)| a.text != b.text).map(|t| t.1.text.clone()).collect())
}

const WHOLE: [(&str, f64, f64); 3] = [("/ =S2/1/0", 390.0, 50.0), ("/ =S2/1/3", 390.0, 60.0), ("=S2+P1/1/4", 390.0, 70.0)];

#[test]
fn a_column_behind_a_second_slash_is_read() {
    let with = |more: &[(&str, f64, f64)]| read(vec![sheet("=S1", "1", &[&WHOLE, more].concat()), sheet("=S2", "1", &[]), sheet("=S1", "2", &[])]);
    let whole = ["/ =S2/1.0", "/ =S2/1.3", "=S2+P1/1.4"];
    assert_eq!(with(&[]).as_deref(), Some(&whole.map(String::from)[..]));
    for from in ["2/6", "/ 2/6", "/2/6"] {
        assert_eq!(with(&[(from, 20.0, 50.0)]).and_then(|f| f.last().cloned()).as_deref(), Some("/2.6"), "{from}");
    }
    // No such sheet or column, a part of the title block, and other texts with a `/`.
    for (s, y) in [("3/6", 50.0), ("2/12", 50.0), ("=S3/1/4", 50.0), ("2/6", 290.0), ("1/2/3", 50.0), ("L1/2/6", 50.0), ("2/A", 50.0), ("=S2/1", 50.0), ("2/", 50.0)] {
        assert_eq!(with(&[(s, 20.0, y)]).map(|f| f.len()), Some(3), "{s}");
    }
}

#[test]
fn other_plans_stay_as_they_are() {
    let others = || [sheet("=S2", "1", &[]), sheet("=S1", "2", &[])];
    let with = |texts: &[(&str, f64, f64)]| read([vec![sheet("=S1", "1", texts)], others().to_vec()].concat());
    // Only two whole references, none, and with a dot.
    assert_eq!(with(&WHOLE[1..]), None);
    assert_eq!(with(&[("2/1", 20.0, 50.0), ("2/2", 20.0, 60.0), ("2/3", 20.0, 70.0), ("2/4", 20.0, 80.0)]), None);
    assert_eq!(with(&[("=S2/1.0", 20.0, 50.0), ("=S2/1.1", 20.0, 60.0), ("=S2/1.2", 20.0, 70.0)]), None);
    // To sheets the plan does not have.
    assert_eq!(with(&[("=S4/1/0", 20.0, 50.0), ("=S4/1/1", 20.0, 60.0), ("=S4/1/2", 20.0, 70.0)]), None);
}
