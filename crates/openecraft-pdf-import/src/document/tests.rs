use super::*;
use openecraft_base::timing;
use std::time::{Duration, Instant};

/// A PDF file of numbered objects, without a table of their places.
fn pdf(objects: &[(usize, String)]) -> Vec<u8> {
    let body: String = objects.iter().map(|(n, o)| format!("{n} 0 obj\n{o}\nendobj\n")).collect();
    format!("%PDF-1.4\n{body}trailer\n<< /Root 1 0 R >>\n%%EOF\n").into_bytes()
}

fn stream(dict: &str, data: &str) -> String {
    format!("<< /Length {} {dict} >>\nstream\n{data}\nendstream", data.len())
}

/// A file with one page; `root` and `page`: what their dictionaries have besides, `own`: what the page draws by name.
fn page(root: &str, page: &str, own: &str, content: &str, objects: &[(usize, String)]) -> Vec<u8> {
    let mut all = vec![
        (1, format!("<< /Type /Catalog /Pages 2 0 R {root} >>")),
        (2, "<< /Type /Pages /Count 1 /Kids [4 0 R] /MediaBox [0 0 1000 800] >>".into()),
        (3, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into()),
        (4, format!("<< /Type /Page /Parent 2 0 R {page} /Resources << /Font << /F 3 0 R >> /XObject << {own} >> >> /Contents 5 0 R >>")),
        (5, stream("", content)),
    ];
    all.extend_from_slice(objects);
    pdf(&all)
}

/// The whole import.
fn import(bytes: &[u8]) -> Document {
    let doc = read(bytes).unwrap();
    openecraft_import::output::project(&crate::source::source(&doc, "")).unwrap();
    doc
}

const DRAWN: &str = "100 100 m 400 100 l S 100 100 m 100 400 l S 50 50 90 40 re S BT /F 9 Tf 120 120 Td (-K1) Tj ET 3 Tr BT /F 9 Tf 1 0 0 1 200 120 Tm (/1.2) Tj ET\n";

#[test]
fn numbers_without_sense_do_no_harm() {
    for v in ["nan", "inf", "-inf", "1e999", "1e300", "-1e300", "1e15", "-1e9", "4294967296", "99999999999999999999", "0"] {
        let content = [
            format!("{v} w [{v} 3] 0 d {DRAWN}"),
            format!("q {v} 0 0 {v} 0 0 cm {DRAWN} Q q 1 0 0 1 {v} 5 cm {DRAWN} Q {DRAWN}"),
            format!("3 Tr BT /F {v} Tf 9 9 Td (-K1) Tj ET BT /F 9 Tf 1 0 0 1 5 {v} Tm (-K1) Tj 1 {v} 0 1 5 5 Tm (-K1) Tj {v} Tc (-K1) Tj ET {DRAWN}"),
            format!("{v} 5 m 9 9 l S 5 5 {v} {v} re S 1 1 m 5 {v} 9 9 {v} 1 c S 5 5 {v} 9 re f {DRAWN}"),
        ];
        for c in &content {
            import(&page("", "", "", c, &[]));
        }
        let doc = import(&page(&format!("/PageLabels << /Nums [0 << /S /D /St {v} >>] >>"), &format!("/MediaBox [0 {v} {v} 800] /Rotate {v} /Annots [<< /Subtype /Link /Rect [{v} 1 1 {v}] /Dest [4 0 R /XYZ {v} 1] >>]"), "", DRAWN, &[(9, format!("<< /Length {v} >>\nstream\nendstream"))]));
        let sheet = &doc.pages[0];
        assert!(sheet.width <= LARGEST * MM + 1.0 && sheet.height <= LARGEST * MM + 1.0, "{v}: {} {}", sheet.width, sheet.height);
    }
}

#[test]
fn a_page_tree_without_end_does_not_overflow() {
    // Each node has one child, far more than the stack holds.
    let nodes: Vec<(usize, String)> = (2..60_000).map(|k| (k, format!("<< /Kids [{} 0 R] >>", k + 1))).chain([(1, "<< /Type /Catalog /Pages 2 0 R >>".into())]).collect();
    assert!(read(&pdf(&nodes)).is_err());
    // A tree of names that holds itself is read once.
    let doc = import(&page("/Names << /EmbeddedFiles 7 0 R >>", "", "", DRAWN, &[(7, "<< /Kids [7 0 R 7 0 R] /Names [(x) 8 0 R] >>".into()), (8, "<< /F (x) /EF << /F 9 0 R >> >>".into()), (9, stream("", "x"))]));
    assert_eq!(doc.attachments.len(), 1);
}

#[test]
fn a_picture_is_unpacked_once() {
    let picture = |data: &str| (7, stream("/Subtype /Image /Width 2000 /Height 2000 /BitsPerComponent 1 /ImageMask true", data));
    let drawn = "q 50 0 0 50 9 9 cm /I Do Q ".repeat(300);
    let started = Instant::now();
    let doc = read(&page("", "", "/I 7 0 R", &drawn, &[picture(&"a".repeat(500_000))])).unwrap();
    assert!(started.elapsed() < timing::limit(Duration::from_secs(10)), "{:?}", started.elapsed());
    assert!(doc.pages[0].pictures.len() == 300 && doc.pages[0].pictures.iter().all(|p| p.format == "png"));
    // Only its size says that it is large.
    let doc = read(&page("", "", "/I 7 0 R", &drawn, &[picture("a")])).unwrap();
    assert!(doc.pages[0].pictures.iter().all(|p| p.data.is_empty()) && doc.notes.iter().any(|n| n.text.contains("most of it is missing")));
}

#[test]
fn forms_that_draw_others_many_times_come_to_an_end() {
    // Ten times ten times ten … texts.
    let forms: Vec<(usize, String)> = (10..30).map(|k| (k, stream(&format!("/Subtype /Form /Resources << /Font << /F 3 0 R >> /XObject << /A {} 0 R >> >>", k + 1), &("/A Do ".repeat(10) + "BT /F 7 Tf 100 100 Td (A) Tj ET")))).collect();
    let started = Instant::now();
    let doc = import(&page("", "", "/A 10 0 R", "/A Do", &forms));
    assert!(started.elapsed() < timing::limit(Duration::from_secs(20)), "{:?}", started.elapsed());
    assert!(doc.notes.iter().any(|n| n.text.starts_with("The page has too many drawing commands")));
}

#[test]
fn a_page_full_of_lines_over_each_other_stays_a_drawing() {
    let lines: String = (0..12_000).map(|k| format!("{} 10 m {} 700 l S\n", f64::from(k) * 0.08, f64::from(k) * 0.08)).collect();
    let started = Instant::now();
    let doc = import(&page("", "", "", &(lines + DRAWN), &[]));
    assert!(started.elapsed() < timing::limit(Duration::from_secs(10)), "{:?}", started.elapsed());
    assert!(doc.pages[0].crowded && doc.pages[0].paths.len() > 12_000 && doc.notes.iter().any(|n| n.text.ends_with("it is taken over as a drawing")));
}

#[test]
fn what_is_drawn_thousands_of_times_is_read_in_time() {
    let text = |k: i32, s: &str| format!("BT /F 4 Tf 1 0 0 1 {} {} Tm ({s}) Tj ET\n", 20 + k * 37 % 950, 20 + k * 53 % 740);
    let names: String = (0..20_000).map(|k| text(k, &format!("-K{}", k % 3000))).collect();
    let values: String = (0..20_000).map(|k| text(k, &format!("1.{}", k % 9)) + &text(k * 7, "A")).collect();
    // A hundred lines at each edge, each as long as the sheet.
    let edges: String = (0..100).map(|k| 5.0 + f64::from(k) / 8.0).map(|v| format!("3 {v} m 997 {v} l S 3 {0} m 997 {0} l S {v} 3 m {v} 797 l S {1} 3 m {1} 797 l S\n", 800.0 - v, 1000.0 - v)).collect();
    for (what, content) in [("names", names), ("values", values), ("edges", edges)] {
        let started = Instant::now();
        let doc = read(&page("", "", "", &(content + DRAWN), &[])).unwrap();
        let (src, doubts) = crate::source::with_doubts(&doc, "");
        let mut prj = openecraft_import::output::project(&src).unwrap().0;
        crate::assemblies::keep(&mut prj, &src);
        crate::questions::add(&mut prj, &src, &doubts);
        assert!(started.elapsed() < timing::limit(Duration::from_secs(5)), "{what}: {:?}", started.elapsed());
    }
}
