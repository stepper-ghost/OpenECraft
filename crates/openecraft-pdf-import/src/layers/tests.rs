use super::*;
use crate::labels::from_line;
use crate::page::{Document, Point};
use crate::symbols::recognise;

const MM: f64 = 72.0 / 25.4;
const HEIGHT: f64 = 297.0;
const NAMES: [&str; 4] = ["WIRES", "SYMS", "LINK", "TAGS"];

fn line(a: Point, b: Point) -> String {
    format!("{:.4} {:.4} m {:.4} {:.4} l S\n", a[0] * MM, (HEIGHT - a[1]) * MM, b[0] * MM, (HEIGHT - b[1]) * MM)
}

fn rect(a: Point, size: Point) -> String {
    format!("{:.4} {:.4} {:.4} {:.4} re S\n", a[0] * MM, (HEIGHT - a[1] - size[1]) * MM, size[0] * MM, size[1] * MM)
}

/// A PDF file of one page with four layers of these names: conductors, a box, a link and a text.
fn read(names: [&str; 4], conductors: &str, link: &str) -> Document {
    let text = format!("BT /F 7 Tf 1 0 0 1 {:.4} {:.4} Tm (K1) Tj ET\n", 300.0 * MM, 50.0 * MM);
    let content = [conductors, &rect([300.0, 200.0], [10.0, 5.0]), link, &text].iter().enumerate().fold("0.7 w\n".to_string(), |s, (k, c)| s + &format!("/OC /L{k} BDC\n{c}EMC\n"));
    let numbers = || 6..6 + names.len();
    let refs: String = numbers().map(|n| format!("{n} 0 R ")).collect();
    let layers: String = numbers().enumerate().map(|(k, n)| format!("/L{k} {n} 0 R ")).collect();
    let mut objects = vec![
        format!("<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [{refs}] /D << /Order [{refs}] >> >> >>"),
        "<< /Type /Pages /Count 1 /Kids [4 0 R] >>".to_string(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_string(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.3} {:.3}] /Resources << /Font << /F 3 0 R >> /Properties << {layers}>> >> /Contents 5 0 R >>", 420.0 * MM, HEIGHT * MM),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
    ];
    objects.extend(names.map(|n| format!("<< /Type /OCG /Name ({n}) >>")));
    let mut out = "%PDF-1.5\n".to_string();
    let mut table = String::new();
    for (k, o) in objects.iter().enumerate() {
        table += &format!("{:010} 00000 n \n", out.len());
        out += &format!("{} 0 obj\n{o}\nendobj\n", k + 1);
    }
    let (n, start) = (objects.len() + 1, out.len());
    out += &format!("xref\n0 {n}\n0000000000 65535 f \n{table}trailer\n<< /Size {n} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n");
    crate::document::read(out.as_bytes()).unwrap()
}

/// The nets at these points, and whether they are taken over.
fn nets(doc: &Document, at: &[Point]) -> Vec<Option<(usize, bool)>> {
    let w = recognise(&doc.pages[0]).wiring;
    let net = |p: &Point| w.wires.iter().position(|l| from_line(*p, l.a, l.b) <= SKEW).map(|k| (w.net_of[k], w.nets[w.net_of[k]].real));
    at.iter().map(net).collect()
}

/// Two conductors with nothing at their ends, and a line from one to the other.
fn linked(names: [&str; 4]) -> Vec<Option<(usize, bool)>> {
    let conductors = line([40.0, 40.0], [200.0, 40.0]) + &line([40.0, 60.0], [200.0, 60.0]);
    nets(&read(names, &conductors, &line([100.0, 40.0], [100.0, 60.0])), &[[60.0, 40.0], [60.0, 60.0], [100.0, 50.0]])
}

#[test]
fn the_types_of_wires_are_told_by_their_names() {
    for n in ["WIRES", "RED_2.5MM^2", "10AWG_BLK", "WIRES_14AWG_BLK", "YEL_14_THHN", "RED_8.0 MM"] {
        assert!(of_conductors(n), "{n}");
    }
    for n in ["SYMS", "RED", "0", "LAYER_1", "TEXT_2", "TITLE", "BLOCK_10"] {
        assert!(!of_conductors(n), "{n}");
    }
    assert_eq!(["oc:plan|Wires", "oc:0", "x1/A@5", ""].map(name), [Some("WIRES".to_string()), Some("0".to_string()), None, None]);
}

#[test]
fn a_link_joins_no_conductors() {
    let [Some(a), Some(b), None] = linked(NAMES)[..] else { panic!("the link is a conductor") };
    assert_ne!(a.0, b.0);
    // On their own layer they need nothing at their ends.
    assert!(a.1 && b.1);
}

#[test]
fn layers_with_other_names_tell_nothing() {
    for names in [["Lines", "Boxes", "More", "Text"], ["WIRES", "SYMS", "More", "Text"]] {
        let [Some(a), Some(b), Some(c)] = linked(names)[..] else { panic!("a line is missing") };
        assert!(a == b && b == c && !a.1);
    }
}

#[test]
fn a_layer_with_more_than_conductors_tells_nothing() {
    let conductors = line([40.0, 40.0], [200.0, 40.0]);
    let role = |more: &str| read(NAMES, &(conductors.clone() + more), &line([10.0, 90.0], [10.0, 95.0])).pages[0].paths[0].role;
    assert_eq!(role(""), Role::Conductor);
    assert_eq!(role(&rect([40.0, 100.0], [30.0, 20.0])), Role::Open);
}

#[test]
fn a_text_of_a_symbol_is_no_number_of_a_wire() {
    let number = |layer: &str| {
        let doc = read(["WIRES", "SYMS", "LINK", layer], &line([290.0, 248.0], [330.0, 248.0]), &line([10.0, 90.0], [10.0, 95.0]));
        recognise(&doc.pages[0]).wiring.wires.iter().find_map(|w| w.number.clone())
    };
    assert_eq!(number("WIRENO"), Some("K1".to_string()));
    assert_eq!(number("TERMS"), None);
}

#[test]
fn a_slant_and_a_small_arc_on_the_layer_of_the_conductors_lead_on() {
    let at = |x: f64, y: f64| format!("{:.4} {:.4} ", x * MM, (HEIGHT - y) * MM);
    // Half a circle to the right around the place where the two conductors cross.
    let (r, k) = (0.2, 0.5523 * 0.2);
    let hop = [at(100.0, 60.0 - r), "m ".into(), at(100.0 + k, 60.0 - r), at(100.0 + r, 60.0 - k), at(100.0 + r, 60.0), "c ".into(), at(100.0 + r, 60.0 + k), at(100.0 + k, 60.0 + r), at(100.0, 60.0 + r), "c S\n".into()].concat();
    let mut conductors = line([40.0, 60.0], [200.0, 60.0]) + &line([60.0, 60.0], [60.0, 110.0]) + &line([180.0, 60.0], [180.0, 110.0]);
    conductors += &(line([100.0, 10.0], [100.0, 60.0 - r]) + &hop + &line([100.0, 60.0 + r], [100.0, 110.0]));
    conductors += &(line([150.0, 60.0], [140.0, 70.0]) + &line([140.0, 70.0], [140.0, 120.0]));
    let of = |names: [&str; 4]| nets(&read(names, &conductors, &line([10.0, 90.0], [10.0, 95.0])), &[[50.0, 60.0], [140.0, 90.0], [100.0, 30.0], [100.0, 90.0]]).into_iter().map(|n| n.unwrap().0).collect::<Vec<_>>();
    let on = of(NAMES);
    assert!(on[0] == on[1] && on[2] == on[3] && on[0] != on[2]);
    let off = of(["Lines", "Boxes", "More", "Text"]);
    assert!(off[0] != off[1] && off[2] != off[3]);
}
