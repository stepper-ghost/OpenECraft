use super::*;

/// The texts of a page 100 points wide with these fonts, objects from 10 on, and commands.
fn texts(fonts: &str, objects: &[&[u8]], commands: &str) -> Vec<(String, bool)> {
    let mut all: Vec<(usize, Vec<u8>)> = vec![
        (1, b"<< /Type /Catalog /Pages 2 0 R >>".to_vec()),
        (2, b"<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_vec()),
        (3, format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << /Font << {fonts} >> >> /Contents 4 0 R >>").into_bytes()),
        (4, stream(commands.as_bytes())),
    ];
    all.extend(objects.iter().enumerate().map(|(k, o)| (10 + k, o.to_vec())));
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut table = String::new();
    for (n, body) in &all {
        table += &format!("{n} 1\n{:010} 00000 n \n", out.len());
        out.extend(format!("{n} 0 obj\n").into_bytes());
        out.extend(body);
        out.extend(b"\nendobj\n");
    }
    let start = out.len();
    out.extend(format!("xref\n0 1\n0000000000 65535 f \n{table}trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n", 10 + objects.len()).into_bytes());
    crate::document::read(&out).unwrap().pages[0].texts.iter().map(|t| (t.text.clone(), t.sure)).collect()
}

fn stream(data: &[u8]) -> Vec<u8> {
    [format!("<< /Length {} >>\nstream\n", data.len()).as_bytes(), data, b"\nendstream"].concat()
}

/// A character map of codes of one byte or two.
fn to_unicode(codes: &[(&str, &str)]) -> Vec<u8> {
    let rows: String = codes.iter().map(|(c, u)| format!("<{c}> <{u}>\n")).collect();
    stream(format!("begincmap\n{} beginbfchar\n{rows}endbfchar\nendcmap\n", codes.len()).as_bytes())
}

#[test]
fn glyphs_of_central_europe_have_their_characters() {
    for (name, c) in [("Zdot", "Ż"), ("zdot", "ż"), ("Dcroat", "Đ"), ("lcaron", "ľ"), ("Tcommaaccent", "Ţ"), ("scommaaccent", "ș")] {
        assert_eq!(glyph(name).as_deref(), Some(c), "{name}");
    }
}

/// `AD` and a figure for tables in two parts of one drawn font, whose second glyph has this name.
fn drawn(font: &str, figure: &str) -> Vec<(String, bool)> {
    let part = |name: &str, map: usize| {
        format!("<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1000 1000] /FontMatrix [0.001 0 0 0.001 0 0] /FirstChar 1 /LastChar 2 /Widths [500 500] /CharProcs << /g2 12 0 R /{name} 12 0 R >> /Encoding << /Type /Encoding /Differences [1 /g2 /{name}] >> /FontDescriptor 13 0 R /ToUnicode {map} 0 R >>").into_bytes()
    };
    let descriptor = format!("<< /Type /FontDescriptor /FontName /AAAAAA+{font} /Flags 4 >>");
    let objects = [part("g3", 14), part(figure, 15), stream(b"500 0 0 0 1 1 d1"), descriptor.into_bytes(), to_unicode(&[("01", "0041"), ("02", "0044")]), to_unicode(&[("01", "0020"), ("02", "E072")])];
    let objects: Vec<&[u8]> = objects.iter().map(Vec::as_slice).collect();
    texts("/F 10 0 R /G 11 0 R", &objects, "BT /F 10 Tf 10 50 Td <0102> Tj /G 10 Tf <02> Tj ET")
}

#[test]
fn a_figure_for_tables_from_another_part_of_the_font_belongs_to_the_text() {
    assert_eq!(drawn("Inter-Medium", "g552"), [("AD1".to_string(), true)]);
    // Another glyph than the one of that figure, and a font whose private characters are not known.
    assert_eq!(drawn("Inter-Medium", "g553"), [("AD\u{e072}".to_string(), false)]);
    assert_eq!(drawn("Other-Medium", "g552"), [("AD\u{e072}".to_string(), false)]);
}

/// A TrueType font with nothing but its version.
fn named(version: &str) -> Vec<u8> {
    let text: Vec<u8> = version.encode_utf16().flat_map(u16::to_be_bytes).collect();
    let words = |w: &[u16]| w.iter().flat_map(|w| w.to_be_bytes()).collect::<Vec<u8>>();
    let table = [words(&[0, 1, 18, 3, 1, 0x409, 5, text.len() as u16, 0]), text].concat();
    [words(&[1, 0, 1, 16, 0, 0]), b"name".to_vec(), words(&[0, 0, 0, 28, 0, table.len() as u16]), table].concat()
}

#[test]
fn a_raised_colon_is_one_where_the_version_of_the_font_is_known() {
    let of = |font: &str, version: &str| {
        let objects = [
            format!("<< /Type /Font /Subtype /Type0 /BaseFont /{font} /Encoding /Identity-H /DescendantFonts [11 0 R] /ToUnicode 14 0 R >>").into_bytes(),
            format!("<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{font} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /DW 500 /CIDToGIDMap /Identity /FontDescriptor 12 0 R >>").into_bytes(),
            format!("<< /Type /FontDescriptor /FontName /{font} /Flags 4 /FontFile2 13 0 R >>").into_bytes(),
            stream(&named(version)),
            to_unicode(&[("0001", "0058"), ("0002", "0032"), ("0003", "E092"), ("0004", "0033")]),
        ];
        let objects: Vec<&[u8]> = objects.iter().map(Vec::as_slice).collect();
        texts("/F 10 0 R", &objects, "BT /F 10 Tf 10 50 Td <0001000200030004> Tj ET")
    };
    assert_eq!(of("Inter-Bold", "Version 4.000;git-0"), [("X2:3".to_string(), true)]);
    for (font, version) in [("Inter-Bold", "Version 3.019"), ("Other-Bold", "Version 4.000")] {
        assert_eq!(of(font, version), [("X2\u{e092}3".to_string(), false)], "{font} {version}");
    }
}

#[test]
fn letters_with_even_gaps_are_one_word() {
    // Each letter is placed by itself; the width of a letter in this font is 0.5, of a space 0.25.
    let of = |steps: &[(f64, &str)]| {
        let widths = std::iter::once("250").chain(std::iter::repeat_n("500", 94)).collect::<Vec<_>>().join(" ");
        let font = format!("<< /Type /Font /Subtype /TrueType /BaseFont /Arial /FirstChar 32 /LastChar 126 /Widths [{widths}] /Encoding /WinAnsiEncoding >>");
        let letters: String = steps.iter().map(|(x, s)| format!("{x} 0 Td ({s}) Tj ")).collect();
        texts("/F 10 0 R", &[font.as_bytes()], &format!("BT /F 10 Tf 0 50 Td {letters}ET")).remove(0).0
    };
    assert_eq!(of(&[(5.0, "-"), (6.6, "7"), (6.8, "K"), (6.5, "2")]), "-7K2");
    // The space the file writes stays.
    assert_eq!(of(&[(5.0, "K"), (6.6, "2"), (6.6, " "), (2.5, "o"), (6.6, "n")]), "K2 on");
    // Gaps as wide as a space, one gap among close letters, and two letters alone.
    assert_eq!(of(&[(5.0, "1"), (7.6, "2"), (7.6, "3")]), "1 2 3");
    assert_eq!(of(&[(5.0, "K"), (5.0, "1"), (7.0, "K"), (5.0, "2")]), "K1 K2");
    assert_eq!(of(&[(5.0, "A"), (7.0, "B")]), "A B");
}

#[test]
fn a_text_does_not_go_on_in_another_typeface() {
    let of = |second: &str| texts(&format!("/F1 << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> /F2 << /Type /Font /Subtype /Type1 /BaseFont /{second} >>"), &[], "BT /F1 10 Tf 10 50 Td (AB) Tj /F2 10 Tf (CD) Tj ET").into_iter().map(|t| t.0).collect::<Vec<_>>();
    assert_eq!(of("Helvetica"), ["ABCD"]);
    assert_eq!(of("Helvetica-Bold"), ["AB", "CD"]);
}

#[test]
fn codes_beyond_all_others_do_no_harm() {
    let font = "/F << /Type /Font /Subtype /Type1 /BaseFont /X /FirstChar 4294967295 /Widths [500 500 500] >> /G << /Type /Font /Subtype /Type0 /BaseFont /Y /Encoding 10 0 R /DescendantFonts [<< /DW 500 /W [4294967295 [1 2 3] 0 4294967295 7] >>] >>";
    let map = stream(b"begincodespacerange <0000> <ffff> endcodespacerange begincidrange <0000> <ffff> 4294967295 endcidrange");
    assert_eq!(texts(font, &[&map], "BT /F 9 Tf 50 50 Td (abc) Tj /G 9 Tf 50 50 Td <00410042> Tj ET").len(), 2);
}
