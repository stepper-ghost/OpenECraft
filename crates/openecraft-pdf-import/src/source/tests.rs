use crate::*;
use openecraft_core::netlist::Netlist;
use openecraft_core::symbols::ContactKind;
use openecraft_import::model::Function;

const MM: f64 = 72.0 / 25.4;
const HEIGHT: f64 = 297.0;
const COLUMNS: u32 = 45;

/// The drawing of a page, in millimetres from its upper left corner.
#[derive(Default)]
struct Sheet(String);

impl Sheet {
    fn line(&mut self, a: (f64, f64), b: (f64, f64)) -> &mut Self {
        self.0 += &format!("{:.4} {:.4} m {:.4} {:.4} l S\n", a.0 * MM, (HEIGHT - a.1) * MM, b.0 * MM, (HEIGHT - b.1) * MM);
        self
    }

    fn rect(&mut self, a: (f64, f64), size: (f64, f64)) -> &mut Self {
        self.0 += &format!("{:.4} {:.4} {:.4} {:.4} re S\n", a.0 * MM, (HEIGHT - a.1 - size.1) * MM, size.0 * MM, size.1 * MM);
        self
    }

    fn text(&mut self, at: (f64, f64), text: &str) -> &mut Self {
        self.0 += &format!("BT /F 7 Tf 1 0 0 1 {:.4} {:.4} Tm ({text}) Tj ET\n", at.0 * MM, (HEIGHT - at.1) * MM);
        self
    }

    /// A device with a connection above and below, as wide as a coil.
    fn device(&mut self, x: f64, y: f64, tag: &str, names: [&str; 2]) -> &mut Self {
        self.rect((x - 5.0, y - 2.5), (10.0, 5.0)).line((x, y - 5.0), (x, y - 2.5)).line((x, y + 2.5), (x, y + 5.0));
        self.text((x - 14.0, y + 1.0), tag).text((x + 1.0, y - 3.2), names[0]).text((x + 1.0, y + 4.8), names[1])
    }
}

/// What a printer driver writes: each line a path of its own, conductors right after the symbols they lead to.
impl Sheet {
    fn sides(&mut self, a: (f64, f64), size: (f64, f64)) -> &mut Self {
        let b = (a.0 + size.0, a.1 + size.1);
        self.line(a, (b.0, a.1)).line((b.0, a.1), b).line(b, (a.0, b.1)).line((a.0, b.1), a)
    }

    fn circle(&mut self, c: (f64, f64), r: f64, paint: &str) -> &mut Self {
        let k = 0.5523 * r;
        let p = |x: f64, y: f64| format!("{:.4} {:.4} ", (c.0 + x) * MM, (HEIGHT - c.1 - y) * MM);
        self.0 += &format!("{}m ", p(r, 0.0));
        for [a, b, e] in [[(r, k), (k, r), (0.0, r)], [(-k, r), (-r, k), (-r, 0.0)], [(-r, -k), (-k, -r), (0.0, -r)], [(k, -r), (r, -k), (r, 0.0)]] {
            self.0 += &format!("{}{}{}c ", p(a.0, a.1), p(b.0, b.1), p(e.0, e.1));
        }
        self.0 += paint;
        self.0.push('\n');
        self
    }

    fn dot(&mut self, c: (f64, f64)) -> &mut Self {
        self.circle(c, 0.7, "f").circle(c, 0.7, "S")
    }

    /// An arrow to the right at the end of a conductor, with its name and reference.
    fn goes_on(&mut self, tip: (f64, f64), name: &str, to: &str) -> &mut Self {
        let left = tip.0 < 100.0;
        self.line(tip, (tip.0 - 1.6, tip.1 - 0.9)).line(tip, (tip.0 - 1.6, tip.1 + 0.9));
        self.text((if left { tip.0 + 1.0 } else { tip.0 - 6.0 }, tip.1 - 0.6), name).text((if left { tip.0 - 11.0 } else { tip.0 + 2.0 }, tip.1 + 0.8), to)
    }

    /// The conductors to a coil at `y` from above and on to the rail below it.
    fn coil(&mut self, x: f64, y: f64, tag: &str, from: f64) -> &mut Self {
        self.sides((x - 5.0, y - 2.5), (10.0, 5.0)).line((x, y - 5.0), (x, y - 2.5)).line((x, y + 2.5), (x, y + 5.0));
        self.line((x, from), (x, y - 5.0)).line((x, y + 5.0), (x, RAIL)).dot((x, RAIL));
        self.text((x - 18.0, y + 1.0), tag).text((x + 0.5, y - 3.2), "A1").text((x + 0.5, y + 4.8), "A2")
    }

    /// A number at one place of the title block, the numbers of the columns and the letters of the rows.
    fn numbered(&mut self, sheet: usize) -> &mut Self {
        self.text((380.0, 280.0), &sheet.to_string()).text((400.0, 280.0), "3");
        for k in 0..10 {
            self.text((20.0 + 42.0 * f64::from(k), 18.0), &k.to_string());
        }
        for (k, c) in ('A'..='H').enumerate() {
            self.text((7.0, 41.0 + 30.0 * k as f64), &c.to_string());
        }
        self
    }
}

const RAIL: f64 = 160.0;

/// Two sheets joined by three signals. `back`: the sheet to which the second one refers.
fn printed(back: usize) -> [Sheet; 2] {
    let (mut a, mut b) = (Sheet::default(), Sheet::default());
    a.numbered(1);
    a.sides((79.0, 52.5), (2.0, 5.0)).line((80.0, 50.0), (80.0, 60.0)).line((80.0, 40.0), (80.0, 50.0)).line((80.0, 60.0), (80.0, 83.3)).dot((80.0, 40.0));
    a.text((66.0, 56.0), "1F1/B").text((80.5, 51.8), "1").text((80.5, 60.5), "2");
    a.circle((80.0, 85.0), 0.5, "S").line((80.0, 83.3), (80.0, 84.5)).line((80.0, 85.5), (80.0, 86.7));
    a.text((70.0, 86.0), "XM1").text((81.0, 84.0), "7");
    a.coil(80.0, 120.0, "1K1/D", 86.7);
    a.line((140.0, 60.0), (140.0, 61.8)).line((140.0, 65.3), (140.0, 67.1)).line((140.0, 65.3), (137.6, 61.2)).line((140.0, 40.0), (140.0, 60.0)).line((140.0, 67.1), (140.0, 70.0)).dot((140.0, 40.0));
    a.text((122.0, 65.0), "1S3/B").text((140.5, 60.5), "13").text((140.5, 69.0), "14");
    a.coil(200.0, 120.0, "1K4/D", 40.0).dot((200.0, 40.0)).coil(240.0, 120.0, "1K5/D", 40.0).dot((240.0, 40.0));
    a.line((80.0, 40.0), (395.0, 40.0)).line((140.0, 70.0), (395.0, 70.0)).line((80.0, RAIL), (395.0, RAIL));
    b.numbered(2);
    b.coil(50.0, 120.0, "2K0/D", 40.0).dot((50.0, 40.0)).coil(80.0, 120.0, "2K1/D", 40.0).coil(140.0, 120.0, "2K3/D", 70.0);
    b.line((25.0, 40.0), (80.0, 40.0)).line((25.0, 70.0), (140.0, 70.0)).line((25.0, RAIL), (140.0, RAIL));
    for (y, name, row) in [(40.0, "+24", 'A'), (70.0, "S1", 'B'), (RAIL, "0V", 'E')] {
        a.goes_on((395.0, y), name, &format!("2.0/{row}"));
        b.goes_on((25.0, y), name, &format!("{back}.9/{row}"));
    }
    [a, b]
}

/// A PDF file of these pages, with an attached file.
fn file(pages: &[Sheet], attached: Option<(&str, &[u8])>) -> Vec<u8> {
    let kids: String = (0..pages.len()).map(|k| format!("{} 0 R ", 10 + 2 * k)).collect();
    let names = attached.map_or(String::new(), |(name, _)| format!("/Names << /EmbeddedFiles << /Names [({name}) << /Type /Filespec /F ({name}) /EF << /F 4 0 R >> >>] >> >>"));
    let mut objects: Vec<(usize, Vec<u8>)> = vec![
        (1, format!("<< /Type /Catalog /Pages 2 0 R {names} >>").into_bytes()),
        (2, format!("<< /Type /Pages /Count {} /Kids [{kids}] >>", pages.len()).into_bytes()),
        (3, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec()),
    ];
    let stream = |data: &[u8]| [format!("<< /Length {} >>\nstream\n", data.len()).as_bytes(), data, b"\nendstream"].concat();
    if let Some((_, data)) = attached {
        objects.push((4, stream(data)));
    }
    for (k, p) in pages.iter().enumerate() {
        objects.push((10 + 2 * k, format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.3} {:.3}] /Resources << /Font << /F 3 0 R >> >> /Contents {} 0 R >>", 420.0 * MM, HEIGHT * MM, 11 + 2 * k).into_bytes()));
        objects.push((11 + 2 * k, stream(format!("0.7 w\n{}", p.0).as_bytes())));
    }
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut table = String::new();
    for (n, body) in &objects {
        table += &format!("{n} 1\n{:010} 00000 n \n", out.len());
        out.extend(format!("{n} 0 obj\n").into_bytes());
        out.extend(body);
        out.extend(b"\nendobj\n");
    }
    let start = out.len();
    out.extend(format!("xref\n0 1\n0000000000 65535 f \n{table}trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n", 12 + 2 * pages.len()).into_bytes());
    out
}

/// Branches of two devices each between two rails; the wires come first in the file. The wire of the last branch
/// crosses the others.
fn sheet(crossing: bool) -> Sheet {
    let mut s = Sheet::default();
    s.line((40.0, 40.0), (200.0, 40.0)).line((40.0, 160.0), (200.0, 160.0));
    for x in [80.0, 140.0] {
        s.line((x, 40.0), (x, 65.0)).line((x, 75.0), (x, 115.0)).line((x, 125.0), (x, 160.0));
    }
    if crossing {
        s.line((60.0, 40.0), (60.0, 65.0)).line((60.0, 75.0), (60.0, 95.0)).line((60.0, 95.0), (170.0, 95.0)).line((170.0, 95.0), (170.0, 115.0)).line((170.0, 125.0), (170.0, 160.0));
    }
    // The columns of the sheet: what is drawn far apart in the file is not one symbol.
    for k in 0..COLUMNS {
        let x = 10.0 + 9.0 * f64::from(k);
        s.line((x, 0.0), (x, 4.0));
    }
    for (x, a, b) in [(80.0, "-F1", "-K1"), (140.0, "-F2", "-K2")] {
        s.device(x, 70.0, a, ["1", "2"]).device(x, 120.0, b, ["A1", "A2"]);
    }
    if crossing {
        s.device(60.0, 70.0, "-F3", ["1", "2"]).device(170.0, 120.0, "-H1", ["A1", "A2"]);
    }
    s
}

fn circuit() -> Sheet {
    sheet(true)
}

/// The connections of each net, by device and name.
fn nets(src: &Source) -> Vec<Vec<String>> {
    let project = openecraft_import::output::project(src).unwrap().0;
    let mut out: Vec<Vec<String>> = Netlist::build(&project, true).nets.iter().map(|n| {
        let mut pins: Vec<String> = n.pins.iter().map(|p| {
            let s = &src.pages[p.page].placements[p.sym];
            format!("{}:{}", s.tag, s.pin_names.get(p.pin).cloned().unwrap_or_default())
        }).collect();
        pins.sort();
        pins
    }).filter(|n| n.len() > 1).collect();
    out.sort();
    out
}

#[test]
fn a_printed_circuit_is_one_again() {
    let src = read(&file(&[circuit()], None), "Demo").unwrap();
    let page = &src.pages[0];
    assert_eq!((src.format.as_str(), page.kind.as_str()), ("pdf", Some("Schematic")));
    let mut tags: Vec<&str> = page.placements.iter().map(|p| p.tag.as_str()).collect();
    tags.sort();
    assert_eq!(tags, ["-F1", "-F2", "-F3", "-H1", "-K1", "-K2"]);
    // Six devices of one look have one symbol for each kind.
    assert_eq!(src.definitions.values().map(|d| d.function).collect::<Vec<_>>(), [Function::Main, Function::Coil]);
    assert_eq!(nets(&src), [vec!["-F1:1", "-F2:1", "-F3:1"], vec!["-F1:2", "-K1:A1"], vec!["-F2:2", "-K2:A1"], vec!["-F3:2", "-H1:A1"], vec!["-H1:A2", "-K1:A2", "-K2:A2"]]);
    // What became a wire or symbol is not drawn a second time.
    assert_eq!(page.shapes.len(), COLUMNS as usize);
    assert!(page.texts.iter().any(|t| t.text == "-F1"));
}

#[test]
fn a_conductor_drawn_as_two_that_touch_through_their_caps_is_one() {
    let mut whole = Sheet::default();
    whole.line((170.0, 95.0), (170.0, 115.0));
    let mut parts = Sheet::default();
    parts.line((170.0, 95.0), (170.0, 105.0)).line((170.0, 105.24), (170.0, 115.0));
    let circuit = circuit().0;
    assert!(circuit.contains(&whole.0));
    let drawn = |caps: &str| nets(&read(&file(&[Sheet(format!("{caps} J\n{}", circuit.replace(&whole.0, &parts.0)))], None), "Demo").unwrap());
    let joined = vec!["-F3:2".to_string(), "-H1:A1".to_string()];
    // Round and square caps reach over the gap, lines that end with their last point leave it open.
    for (caps, together) in [("0", false), ("1", true), ("2", true)] {
        assert_eq!(drawn(caps).contains(&joined), together, "{caps}");
    }
}

/// Two conductors on top of each other for a while, each drawn as one path from above one device to above another, and
/// these devices: one at each of these places.
fn on_top(devices: &[(f64, &str)]) -> Source {
    let way = |points: [(f64, f64); 4]| {
        let places: Vec<String> = points.iter().map(|p| format!("{:.4} {:.4}", p.0 * MM, (HEIGHT - p.1) * MM)).collect();
        format!("{} m {} l {} l {} l S\n", places[0], places[1], places[2], places[3])
    };
    let both: String = [230.0, 260.0].into_iter().map(|x| way([(x, 95.0), (x, 80.0), (x + 80.0, 80.0), (x + 80.0, 95.0)])).collect();
    let mut s = Sheet(both);
    for (x, _) in devices {
        s.line((*x, 105.0), (*x, 160.0));
    }
    s.line((200.0, 160.0), (340.0, 160.0));
    s.0 += &circuit().0;
    for (x, tag) in devices {
        s.device(*x, 100.0, tag, ["1", "2"]);
    }
    read(&file(&[s], None), "Demo").unwrap()
}

/// The connections of each net of the project that are on a symbol of the sheet; the interruptions the project adds are none.
fn nets_of_symbols(src: &Source) -> Vec<Vec<String>> {
    let project = openecraft_import::output::project(src).unwrap().0;
    let name = |p: &openecraft_core::netlist::PinRef| src.pages[p.page].placements.get(p.sym).map(|s| format!("{}:{}", s.tag, s.pin_names.get(p.pin).cloned().unwrap_or_default()));
    let mut out: Vec<Vec<String>> = Netlist::build(&project, true).nets.iter().map(|n| {
        let mut pins: Vec<String> = n.pins.iter().filter_map(name).collect();
        pins.sort();
        pins
    }).filter(|n| n.len() > 1).collect();
    out.sort();
    out
}

#[test]
fn conductors_on_top_of_each_other_are_two_nets_of_the_project() {
    let src = on_top(&[(230.0, "-M1"), (260.0, "-M2"), (310.0, "-M3"), (340.0, "-M4")]);
    let nets = nets_of_symbols(&src);
    let of = |pin: &str| nets.iter().find(|n| n.iter().any(|p| p == pin)).cloned().unwrap_or_default();
    assert_eq!(of("-M1:1"), ["-M1:1", "-M3:1"]);
    assert_eq!(of("-M2:1"), ["-M2:1", "-M4:1"]);
    // The other sides and the circuit beside it are as they were.
    assert_eq!(of("-M1:2"), ["-H1:A2", "-K1:A2", "-K2:A2", "-M1:2", "-M2:2", "-M3:2", "-M4:2"]);
    assert_eq!(of("-F1:2"), ["-F1:2", "-K1:A1"]);
    // No wire goes along there, where it would join both: the lines stay those of the print.
    assert_eq!(src.connections.len(), 2);
    assert!(src.connections.iter().all(|c| !c.draw) && !src.pages[0].wires.iter().any(|w| w.points.iter().any(|p| p.1 == 80.0)));
    assert_eq!(src.losses.iter().filter(|l| l.text.starts_with("net that lies on")).map(|l| l.count).sum::<usize>(), 2);
    assert!(!src.losses.iter().any(|l| l.text.starts_with("net drawn only")));
}

#[test]
fn a_line_without_devices_on_top_of_a_conductor_connects_nothing() {
    let src = on_top(&[(230.0, "-M1"), (310.0, "-M3")]);
    let nets = nets_of_symbols(&src);
    assert!(nets.contains(&vec!["-M1:1".to_string(), "-M3:1".to_string()]), "{nets:?}");
    assert!(nets.iter().filter(|n| n.iter().any(|p| p.ends_with("M1:1"))).count() == 1 && src.connections.len() <= 1);
    // Without any device at them there is no connection at all.
    assert!(on_top(&[]).connections.is_empty());
}

#[test]
fn the_name_of_a_connection_is_no_number_of_its_wire() {
    // A device with a conductor from the left to its connection, and the texts along that.
    let read = |texts: &[((f64, f64), &str)]| {
        let mut s = circuit();
        s.line((200.0, 40.0), (200.0, 80.0)).line((200.0, 80.0), (232.5, 80.0)).line((247.5, 80.0), (270.0, 80.0)).line((270.0, 80.0), (270.0, 160.0)).line((200.0, 160.0), (270.0, 160.0));
        s.rect((235.0, 77.0), (10.0, 6.0)).line((232.5, 80.0), (235.0, 80.0)).line((245.0, 80.0), (247.5, 80.0)).text((237.0, 75.0), "-K7");
        for (at, text) in texts {
            s.text(*at, text);
        }
        let src = read(&file(&[s], None), "").unwrap();
        let mut numbers: Vec<String> = src.pages[0].wires.iter().map(|w| w.number.clone()).filter(|n| !n.is_empty()).collect();
        numbers.sort();
        let mut names = src.pages[0].placements.iter().find(|p| p.tag == "-K7").map(|p| p.pin_names.clone()).unwrap();
        names.sort();
        (numbers, names)
    };
    let names = [((228.0, 79.0), "A1"), ((248.5, 79.0), "A2")];
    let own = vec!["A1".to_string(), "A2".to_string()];
    assert_eq!(read(&names), (Vec::new(), own.clone()));
    // What stands on a wire itself is its number, also when it is the name of a connection too.
    assert_eq!(read(&[names[0], names[1], ((210.0, 159.0), "118")]), (vec!["118".to_string()], own.clone()));
    assert_eq!(read(&[names[0], names[1], ((205.0, 79.0), "A1")]), (vec!["A1".to_string()], own));
    // Numbers of wires at a box are read as the names of its connections too: they stay.
    let numbers = vec!["101".to_string(), "102".to_string()];
    assert_eq!(read(&[((228.0, 79.0), "101"), ((248.5, 79.0), "102")]), (numbers.clone(), numbers));
}

#[test]
fn a_contact_belongs_to_the_coil_of_its_tag() {
    let contact = |tag: &str| {
        let mut s = circuit();
        s.line((230.0, 60.0), (230.0, 61.8)).line((230.0, 65.3), (230.0, 67.1)).line((230.0, 65.3), (227.6, 61.2)).line((200.0, 40.0), (230.0, 40.0)).line((230.0, 40.0), (230.0, 60.0)).line((230.0, 67.1), (230.0, 160.0)).line((200.0, 160.0), (230.0, 160.0));
        s.text((214.0, 65.0), tag).text((230.5, 60.5), "13").text((230.5, 69.0), "14");
        let src = read(&file(&[s], None), "").unwrap();
        let p = src.pages[0].placements.iter().find(|p| p.at.0 > 220.0).unwrap();
        (p.tag.clone(), src.definitions[&p.definition].function)
    };
    assert_eq!(contact("-K1"), ("-K1".into(), Function::Contact(ContactKind::No)));
    assert_eq!(contact("-S1"), ("-S1".into(), Function::Main));
}

#[test]
fn two_bars_between_conductors_are_a_contact_of_the_coil() {
    // `--| |--` below its name, the conductors right up to the bars, one printed with a slash.
    let row = |name: &str, slash: bool| {
        let mut s = circuit();
        s.line((200.0, 40.0), (220.0, 40.0)).line((220.0, 40.0), (220.0, 100.0)).line((220.0, 100.0), (240.0, 100.0));
        s.line((240.0, 98.0), (240.0, 102.0)).line((242.0, 98.0), (242.0, 102.0));
        if slash {
            s.line((239.0, 103.0), (243.0, 97.0));
        }
        s.line((242.0, 100.0), (260.0, 100.0)).line((260.0, 100.0), (260.0, 160.0)).line((200.0, 160.0), (260.0, 160.0)).text((238.0, 95.0), name);
        read(&file(&[s], None), "").unwrap()
    };
    let contact = |name: &str, slash: bool| {
        let src = row(name, slash);
        let p = src.pages[0].placements.iter().find(|p| p.at.0 > 220.0)?;
        // Its connections are in the nets of the two rails.
        let joined = nets(&src).iter().filter(|n| n.contains(&format!("{name}:"))).count();
        Some((p.tag.clone(), src.definitions[&p.definition].function, joined))
    };
    assert_eq!(contact("-K1", false), Some(("-K1".into(), Function::Contact(ContactKind::No), 2)));
    assert_eq!(contact("-K1", true), Some(("-K1".into(), Function::Contact(ContactKind::Nc), 2)));
    // A capacitor stays a drawing.
    assert_eq!(contact("-C1", false), None);
}

#[test]
fn a_circle_is_the_coil_of_the_contacts_with_its_tag() {
    // A rung between two rails: a contact of two bars, and a coil as a circle with the conductors right up to it.
    let rung = |contact: &str, coil: &str, inside: &str| {
        let mut s = circuit();
        s.line((200.0, 40.0), (200.0, 160.0)).line((290.0, 40.0), (290.0, 160.0));
        s.line((200.0, 100.0), (220.0, 100.0)).line((220.0, 98.0), (220.0, 102.0)).line((222.0, 98.0), (222.0, 102.0)).line((222.0, 100.0), (256.0, 100.0));
        s.circle((260.0, 100.0), 4.0, "S").line((264.0, 100.0), (290.0, 100.0)).text((218.0, 95.0), contact).text((257.0, 94.0), coil);
        if !inside.is_empty() {
            s.text((259.0, 101.0), inside);
        }
        let src = read(&file(&[s], None), "").unwrap();
        let mut found: Vec<_> = src.pages[0].placements.iter().filter(|p| p.at.0 > 205.0).map(|p| (p.tag.clone(), src.definitions[&p.definition].function)).collect();
        found.sort_by_key(|f| format!("{f:?}"));
        found
    };
    let no = Function::Contact(ContactKind::No);
    assert_eq!(rung("-K7", "-K7", ""), [("-K7".to_string(), Function::Coil), ("-K7".to_string(), no)]);
    // The coil of another device, and a motor.
    assert_eq!(rung("-K7", "-K8", ""), [("-K7".to_string(), Function::Main), ("-K8".to_string(), Function::Main)]);
    assert_eq!(rung("-M7", "-M7", "M").iter().filter(|f| f.1 == Function::Coil).count(), 0);
}

#[test]
fn a_changeover_contact_is_connected_at_the_throw_drawn_apart_from_it() {
    let mut s = circuit();
    let (x, y) = (230.0, 80.0);
    // The blade, its foot and the throw it rests at in one path; the other one is a path for each line.
    for (a, b) in [((x, y), (x + 1.06, y - 3.18)), ((x, y), (x, y + 1.44)), ((x, y - 2.84), (x + 1.4, y - 2.84)), ((x, y - 2.84), (x, y - 4.23))] {
        s.0 += &format!("{:.4} {:.4} m {:.4} {:.4} l ", a.0 * MM, (HEIGHT - a.1) * MM, b.0 * MM, (HEIGHT - b.1) * MM);
    }
    s.0 += "S\n";
    s.line((x + 4.23, y - 2.84), (x + 5.63, y - 2.84)).line((x + 5.63, y - 2.84), (x + 5.63, y - 4.23));
    s.line((x, y + 1.44), (x, 160.0)).line((200.0, 160.0), (x, 160.0)).line((x + 5.63, 40.0), (x + 5.63, y - 4.23)).line((200.0, 40.0), (x + 5.63, 40.0));
    s.text((x - 3.0, y - 3.2), "12").text((x - 3.0, y + 2.2), "11").text((x + 6.2, y - 3.2), "14").text((x - 12.0, y - 0.5), "-K1");
    let nets = nets(&read(&file(&[s], None), "").unwrap());
    let with = |name: &str| nets.iter().find(|n| n.contains(&name.to_string())).unwrap();
    assert!(with("-K1:14").contains(&"-F1:1".to_string()));
    assert!(!with("-K1:11").contains(&"-K1:14".to_string()));
}

#[test]
fn what_is_drawn_in_the_box_of_a_device_is_a_part_of_it() {
    let mut s = circuit();
    s.sides((220.0, 90.0), (60.0, 30.0)).text((214.0, 93.0), "-T1");
    for (x, name) in [(235.0, "L1"), (255.0, "N")] {
        s.line((x, 40.0), (x, 90.0)).line((x, 90.0), (x, 94.3)).circle((x, 95.0), 0.7, "S").text((x + 1.5, 95.8), name);
    }
    s.line((200.0, 40.0), (255.0, 40.0));
    let src = read(&file(&[s], None), "").unwrap();
    let net = nets(&src).into_iter().find(|n| n.contains(&"-T1:L1".to_string())).unwrap();
    assert_eq!(net, ["-F1:1", "-F2:1", "-F3:1", "-T1:L1", "-T1:N"]);
}

#[test]
fn a_dashed_box_with_terminals_on_its_outline_is_a_device() {
    // `paint`: rings or dots on the outline; `number`: a name of its own beside the lower one.
    let with = |paint: &str, tag: &str, number: &str| {
        let mut s = circuit();
        s.line((200.0, 40.0), (235.0, 40.0)).line((200.0, 160.0), (235.0, 160.0));
        s.0 += "[4 2] 0 d\n";
        s.rect((220.0, 80.0), (30.0, 24.0));
        s.0 += "[] 0 d\n";
        s.line((235.0, 40.0), (235.0, 80.0)).line((235.0, 104.0), (235.0, 160.0)).circle((235.0, 80.0), 0.7, paint).circle((235.0, 104.0), 0.7, paint);
        s.text((232.0, 93.0), tag).text((237.0, 107.0), number);
        shown(s)
    };
    for paint in ["S", "f"] {
        let (symbols, nets) = with(paint, "-B1", "");
        // One symbol with two connections; the rings are none of their own.
        assert_eq!(symbols.iter().filter(|s| s.0 == "-B1").collect::<Vec<_>>(), [&("-B1".to_string(), 2)], "{paint}");
        assert!(symbols.iter().all(|s| !s.0.is_empty()), "{paint} {symbols:?}");
        for other in ["-F1:1", "-K1:A2"] {
            assert!(nets.iter().any(|n| n.iter().filter(|p| *p == "-B1:").count() == 1 && n.iter().any(|p| p == other)), "{paint} {other} {nets:?}");
        }
    }
    assert!(with("S", "-B1", "-X1:4").0.iter().any(|s| s.0.starts_with("-X1")));
    // Dots alone show no device: it may be the outline of a place.
    assert_eq!(with("f", "", "").0.len(), shown(circuit()).0.len());
}

#[test]
fn references_alone_show_a_circuit() {
    let mut s = sheet(false);
    s.numbered(1);
    assert!(read(&file(&[s], None), "").unwrap().pages[0].wires.is_empty());
    let mut s = sheet(false);
    s.numbered(1).line((200.0, 40.0), (395.0, 40.0)).line((200.0, 160.0), (395.0, 160.0)).goes_on((395.0, 40.0), "+24", "2.0/A").goes_on((395.0, 160.0), "0V", "2.0/E");
    assert!(!read(&file(&[s], None), "").unwrap().pages[0].wires.is_empty());
}

#[test]
fn a_page_that_does_not_show_what_it_is_stays_a_drawing() {
    // No wires cross: it may as well be a table or a view.
    let src = read(&file(&[sheet(false)], None), "").unwrap();
    assert!(src.pages[0].wires.is_empty() && src.pages[0].placements.is_empty());
}

/// Two sheets whose conductors go on in triangles without a name, each `(y, reference on the first, on the second)`.
fn unnamed(rows: &[(f64, &str, &str)]) -> [Sheet; 2] {
    between([1, 2], 14.0, rows)
}

/// Two sheets of these numbers, the references on the second one from `left` on.
fn between(numbers: [usize; 2], left: f64, rows: &[(f64, &str, &str)]) -> [Sheet; 2] {
    let (mut a, mut b) = (Sheet::default(), Sheet::default());
    a.numbered(numbers[0]).coil(80.0, 120.0, "-K1", 40.0).coil(140.0, 120.0, "-K2", 70.0).coil(200.0, 120.0, "-K3", 100.0).line((80.0, RAIL), (200.0, RAIL));
    b.numbered(numbers[1]).coil(140.0, 120.0, "-K4", 40.0).coil(200.0, 120.0, "-K5", 70.0).coil(260.0, 120.0, "-K6", 100.0).line((140.0, RAIL), (260.0, RAIL));
    let head = |s: &mut Sheet, x: f64, y: f64| {
        let p = |x: f64, y: f64| format!("{:.4} {:.4}", x * MM, (HEIGHT - y) * MM);
        s.0 += &format!("{} m {} l {} l h S\n", p(x, y - 1.1), p(x, y + 1.1), p(x + 3.0, y));
    };
    for (k, &(y, there, back)) in rows.iter().enumerate() {
        let x = 60.0 * k as f64;
        a.line((80.0 + x, y), (394.7, y));
        head(&mut a, 396.0, y);
        a.line((396.0, y), (395.0, y)).text((400.0, y + 0.8), there);
        b.line((25.3, y), (140.0 + x, y));
        head(&mut b, 21.0, y);
        b.line((24.0, y), (25.0, y)).text((left, y + 0.8), back);
    }
    [a, b]
}

#[test]
fn ends_without_a_name_are_joined_when_only_they_can_be_meant() {
    let joined = |rows: &[(f64, &str, &str)]| -> Vec<Vec<String>> {
        let src = read(&file(&unnamed(rows), None), "").unwrap();
        src.pages.iter().map(|p| p.placements.iter().filter(|q| q.definition == crate::source::INTERRUPTION).map(|q| q.label.clone()).filter(|l| !l.is_empty()).collect()).collect()
    };
    let sure = [(40.0, "2-A0", "1-A9"), (70.0, "2-B0", "1-B9"), (100.0, "2-C0", "1-C9")];
    let found = joined(&sure);
    assert_eq!((found[0].len(), found[0].iter().collect::<std::collections::BTreeSet<_>>().len()), (3, 3));
    assert_eq!(found[0].iter().collect::<std::collections::BTreeSet<_>>(), found[1].iter().collect());
    // References without a row, though at the same heights.
    assert!(joined(&[(40.0, "/2.0", "/1.9"), (70.0, "/2.0", "/1.9"), (100.0, "/2.0", "/1.9")]).concat().is_empty());
    // Three that refer to one field: which goes on where is not drawn.
    assert!(joined(&[(40.0, "2-A0", "1-A9"), (45.0, "2-A0", "1-A9"), (50.0, "2-A0", "1-A9")]).concat().is_empty());
    // One leads elsewhere, the two others are too few to tell the numbers of the sheets.
    assert!(joined(&[sure[0], sure[1], (100.0, "2-C0", "1-D9")]).concat().is_empty());
}

#[test]
fn pages_read_at_once_stay_in_their_order() {
    // The fifth has too many lines over each other.
    let sheets: Vec<Sheet> = (0..12).map(|k| {
        let mut s = circuit();
        s.text((300.0, 50.0 + 9.0 * f64::from(k)), &format!("sheet {k}"));
        for _ in 0..if k == 4 { 5000 } else { 0 } {
            s.line((250.0, 200.0), (255.0, 200.0));
        }
        s
    }).collect();
    let doc = document::read(&file(&sheets, None)).unwrap();
    let src = read(&file(&sheets, None), "").unwrap();
    for (k, page) in src.pages.iter().enumerate() {
        assert!(page.texts.iter().any(|t| t.text == format!("sheet {k}")), "{k}");
        assert_eq!((page.wires.is_empty(), doc.pages[k].crowded), (k == 4, k == 4), "{k}");
    }
    assert_eq!(doc.notes.iter().map(|n| n.page).collect::<Vec<_>>(), [Some(4)]);
}

#[test]
fn sheets_with_one_number_are_told_apart_by_the_structure() {
    // The name of the conductor and its reference are one text.
    let rows = [(50.0, "L1/=F2/1.0", "L1/=F1/1.9"), (80.0, "L2/=F2/1.0", "L2/=F1/1.9"), (105.0, "L3/=F2/1.0", "L3/=F1/1.9")];
    let joined = |structures: [&str; 2]| -> Vec<Vec<String>> {
        let mut sheets = between([1, 1], 6.5, &rows);
        for (s, name) in sheets.iter_mut().zip(structures) {
            s.text((300.0, 285.0), &format!("Plant =: {name}"));
        }
        let src = read(&file(&sheets, None), "").unwrap();
        src.pages.iter().map(|p| p.placements.iter().filter(|q| q.definition == crate::source::INTERRUPTION).map(|q| q.label.clone()).filter(|l| !l.is_empty()).collect()).collect()
    };
    let found = joined(["=F1", "=F2"]);
    for page in &found {
        assert_eq!(page.iter().map(String::as_str).collect::<std::collections::BTreeSet<_>>().into_iter().collect::<Vec<_>>(), ["L1", "L2", "L3"]);
    }
    // Both sheets of one structure: the number names two.
    assert!(joined(["=F1", "=F1"]).concat().is_empty());
}

#[test]
fn a_reference_with_the_column_behind_a_second_slash_joins_sheets() {
    let joined = |there: &str, back: &str| -> Vec<Vec<String>> {
        let rows = [(50.0, "L1"), (80.0, "L2"), (105.0, "L3")];
        let mut sheets = between([1, 1], 17.4, &rows.map(|(y, name)| (y, name, name)));
        for (y, _) in rows {
            sheets[0].text((403.5, y + 0.8), there);
            sheets[1].text((6.5, y + 0.8), back);
        }
        for (s, function) in sheets.iter_mut().zip(["=F1", "=F2"]) {
            s.text((370.0, 284.0), function).text((370.0, 288.0), "+P1").text((410.0, 294.0), "1");
        }
        let src = read(&file(&sheets, None), "").unwrap();
        src.pages.iter().map(|p| p.placements.iter().filter(|q| q.definition == crate::source::INTERRUPTION).map(|q| q.label.clone()).filter(|l| !l.is_empty()).collect::<std::collections::BTreeSet<_>>().into_iter().collect()).collect()
    };
    let found = joined("/ =F2/1/0", "=F1/1/9");
    assert_eq!(found.iter().map(Vec::len).collect::<Vec<_>>(), [3, 3], "{found:?}");
    assert_eq!(found[0], found[1]);
    assert!(found[0].iter().zip(["L1", "L2", "L3"]).all(|(f, n)| f.ends_with(n)), "{found:?}");
    // Each leads elsewhere.
    assert!(joined("/ =F2/1/5", "=F1/1/9").concat().is_empty());
}

#[test]
fn a_reference_with_slashes_is_shown_as_it_is_printed() {
    let rows = [(50.0, "L1"), (80.0, "L2"), (105.0, "")];
    let mut sheets = between([1, 1], 17.4, &rows.map(|(y, name)| (y, name, name)));
    // The conductor without a name is joined as its reference stands once on each sheet; those of the others lead elsewhere.
    for (y, name) in rows {
        let [there, back] = if name.is_empty() { ["=F2/1/0", "=F1/1/9"] } else { ["=F2/1/5", "=F1/1/5"] };
        sheets[0].text((403.5, y + 0.8), there);
        sheets[1].text((6.5, y + 0.8), back);
    }
    for (s, function) in sheets.iter_mut().zip(["=F1", "=F2"]) {
        s.text((370.0, 284.0), function).text((370.0, 288.0), "+P1").text((410.0, 294.0), "1");
    }
    let src = read(&file(&sheets, None), "").unwrap();
    // It has the name of its reference.
    let labels = |p: &openecraft_import::model::Page| p.placements.iter().filter(|q| q.definition == crate::source::INTERRUPTION).map(|q| q.label.clone()).filter(|l| !l.is_empty()).collect::<std::collections::BTreeSet<_>>();
    let found = labels(&src.pages[0]);
    assert_eq!(found.iter().collect::<Vec<_>>(), ["=F1/1/9"]);
    assert_eq!(found, labels(&src.pages[1]));
    let shown = src.pages.iter().flat_map(|p| p.texts.iter().map(|t| t.text.clone()).chain(p.placements.iter().flat_map(|q| [q.label.clone(), q.tag.clone()])));
    assert!(shown.into_iter().all(|t| !t.contains("1.")), "{found:?}");
}

#[test]
fn a_tab_in_the_characters_of_a_font_is_a_space() {
    let mut s = circuit();
    s.text((220.0, 100.0), "Sheet 1 of 2");
    // The font names its characters itself, in the only stream beside those of the pages.
    let map: &[u8] = b"begincmap 1 begincodespacerange <00> <FF> endcodespacerange 1 beginbfchar <20> <0009> endbfchar endcmap";
    let mut pdf = file(&[s], Some(("map", map)));
    let (old, new) = (b"/Encoding /WinAnsiEncoding", b"/ToUnicode 4 0 R          ");
    let at = pdf.windows(old.len()).position(|w| w == old).unwrap();
    pdf[at..at + old.len()].copy_from_slice(new);
    let doc = document::read(&pdf).unwrap();
    let texts: Vec<&str> = doc.pages[0].texts.iter().map(|t| t.text.as_str()).filter(|t| t.contains("Sheet")).collect();
    assert_eq!(texts, ["Sheet 1 of 2"]);
}

#[test]
fn the_body_of_an_arrow_at_the_end_of_a_wire_tells_its_way() {
    // The rail goes on to the right from the foot of an arrow and comes in from the left at the point of another one.
    let mut s = circuit();
    s.0 += "0 g\n";
    for x in [200.0, 38.0] {
        s.0 += &format!("{:.4} {:.4} m {:.4} {:.4} l {:.4} {:.4} l h f\n", x * MM, (HEIGHT - 39.0) * MM, (x + 2.0) * MM, (HEIGHT - 40.0) * MM, x * MM, (HEIGHT - 41.0) * MM);
    }
    s.text((204.0, 40.8), "VERS 2-1").text((26.0, 40.8), "DE 3-9");
    let doc = document::read(&file(&[s], None)).unwrap();
    let mut found: Vec<_> = symbols::recognise(&doc.pages[0]).interruptions.into_iter().map(|i| (i.target, i.leaves)).collect();
    found.sort();
    assert_eq!(found, [("/2.1".to_string(), true), ("/3.9".to_string(), false)]);
}

#[test]
fn crossing_lines_without_names_of_devices_are_no_circuit() {
    // The numbers of parts and dimensions, as on the drawing of a machine.
    let plain = |s: Sheet| {
        let tags = [("(-F1)", "(12)"), ("(-F2)", "(13)"), ("(-F3)", "(14)"), ("(-K1)", "(21)"), ("(-K2)", "(22)"), ("(-H1)", "(35.5)"), ("(A1)", "(7)"), ("(A2)", "(8)")];
        Sheet(tags.iter().fold(s.0, |s, (from, to)| s.replace(from, to)))
    };
    let wires = |sheets: &[Sheet]| -> Vec<usize> { read(&file(sheets, None), "").unwrap().pages.iter().map(|p| p.wires.len()).collect() };
    assert!(wires(&[circuit(), circuit()]).iter().all(|n| *n > 0));
    assert_eq!(wires(&[plain(circuit()), plain(circuit())]), [0, 0]);
    // The names on the other sheets tell what the section is.
    assert!(wires(&[circuit(), circuit(), plain(circuit())]).iter().all(|n| *n > 0));
}

#[test]
fn coils_show_a_circuit_whose_names_are_drawn_as_lines() {
    let nameless = |keep: bool| {
        let tags = [("(-F1)", "(12)"), ("(-F2)", "(13)"), ("(-F3)", "(14)"), ("(-K1)", "(21)"), ("(-K2)", "(22)"), ("(-H1)", "(35.5)"), ("(A1)", "(7)"), ("(A2)", "(8)")];
        Sheet(tags[..if keep { 6 } else { 8 }].iter().fold(circuit().0, |s, (from, to)| s.replace(from, to)))
    };
    let wired = |sheets: &[Sheet]| read(&file(sheets, None), "").unwrap().pages.iter().filter(|p| !p.wires.is_empty()).count();
    assert_eq!(wired(&[nameless(true), nameless(true), nameless(false)]), 3);
    // One sheet alone may have such texts by chance.
    assert_eq!(wired(&[nameless(true), nameless(false), nameless(false)]), 0);
}

#[test]
fn symbols_a_trace_apart_share_one_definition() {
    // The second is drawn as programs round it, the third is a bigger one.
    let mut s = Sheet::default();
    s.numbered(1).coil(80.0, 120.0, "-K1", 60.0).coil(140.03, 120.0, "-K2", 60.0).coil(200.0, 120.0, "-K3", 60.0).line((80.0, 60.0), (200.0, 60.0)).line((80.0, RAIL), (200.0, RAIL));
    let moved = |from: (f64, f64), to: (f64, f64)| [from, to].map(|p| format!("{:.4} {:.4}", p.0 * MM, (HEIGHT - p.1) * MM));
    let copies = |by: f64| {
        // The lower side of the box of the second coil.
        let [old, new] = moved((135.03, 122.5), (135.03, 122.5 + by));
        let [old2, new2] = moved((145.03, 122.5), (145.03, 122.5 + by));
        let src = read(&file(&[Sheet(s.0.replace(&old, &new).replace(&old2, &new2))], None), "").unwrap();
        let used: std::collections::BTreeSet<String> = src.pages[0].placements.iter().filter(|p| !p.tag.is_empty()).map(|p| p.definition.clone()).collect();
        used.len()
    };
    assert_eq!([copies(0.0), copies(0.04), copies(0.4)], [1, 1, 2]);
}

#[test]
fn a_page_without_a_circuit_is_a_drawing() {
    let mut s = Sheet::default();
    for k in 0..8 {
        s.line((20.0, 20.0 + 10.0 * f64::from(k)), (200.0, 20.0 + 10.0 * f64::from(k))).text((22.0, 26.0 + 10.0 * f64::from(k)), &format!("Line {k}"));
    }
    for x in [20.0, 80.0, 200.0] {
        s.line((x, 20.0), (x, 90.0));
    }
    let src = read(&file(&[s], None), "").unwrap();
    let page = &src.pages[0];
    assert!(page.wires.is_empty() && page.placements.is_empty(), "{} wires", page.wires.len());
    assert_eq!((page.shapes.len(), page.texts.len()), (11, 8));
}

#[test]
fn the_wires_of_pages_without_a_circuit_are_counted_by_page() {
    // Lines of the width of conductors that meet, but neither cross nor lead to another sheet.
    let mut s = Sheet::default();
    s.line((20.0, 20.0), (200.0, 20.0)).line((60.0, 20.0), (60.0, 80.0)).line((120.0, 20.0), (120.0, 80.0));
    s.rect((55.0, 80.0), (10.0, 5.0)).rect((115.0, 80.0), (10.0, 5.0));
    let mut other = Sheet::default();
    other.text((20.0, 20.0), "Contents");
    let doc = document::read(&file(&[circuit(), s, other], None)).unwrap();
    let mut drawings: Vec<_> = doc.pages.iter().map(|p| Some(symbols::recognise(p))).collect();
    let found = drawings[1].as_ref().unwrap().wiring.nets.iter().filter(|n| n.real).map(|n| n.wires.len()).sum::<usize>();
    assert!(found > 0);
    assert_eq!(kinds::decide(&doc, &mut drawings)[1], kinds::Kind::Other);
    let src = source::source(&doc, "");
    let told: Vec<_> = src.losses.iter().filter(|l| l.text.starts_with("wires drawn only")).map(|l| (l.text.as_str(), l.count)).collect();
    assert_eq!(told, [(format!("wires drawn only, as their page shows no circuit, by page: 2 ({found})").as_str(), found)]);
}

#[test]
fn what_all_pages_show_is_their_frame() {
    let sheets: Vec<Sheet> = (1..=3).map(|k| {
        let mut s = circuit();
        s.rect((5.0, 5.0), (410.0, 287.0)).text((300.0, 280.0), "Pumping station").text((380.0, 280.0), &format!("Sheet {k}"));
        s
    }).collect();
    let src = read(&file(&sheets, None), "").unwrap();
    let frame = &src.frames[&src.pages[0].frame];
    assert!(src.pages.iter().all(|p| p.frame == frame.name && !p.texts.iter().any(|t| t.text.contains("Sheet") || t.text.contains("Pumping"))));
    let texts: Vec<&str> = frame.texts.iter().map(|t| t.text.as_str()).collect();
    assert!(texts.contains(&"Pumping station") && !texts.iter().any(|t| t.contains("Sheet")), "{texts:?}");
}

#[test]
fn an_attached_file_is_found() {
    let doc = document::read(&file(&[circuit()], Some(("plan.qet", b"<project/>")))).unwrap();
    assert_eq!((doc.attachments.len(), doc.attachments[0].name.as_str(), doc.attachments[0].data.as_slice()), (1, "plan.qet", b"<project/>".as_slice()));
}

#[test]
fn no_file_makes_it_fail() {
    let good = file(&[circuit()], None);
    assert!(read(b"", "").is_err() && read(b"%PDF-1.4", "").is_err());
    for cut in (0..good.len()).step_by(97) {
        let _ = read(&good[..cut], "");
        let mut changed = good.clone();
        changed[cut] ^= 0x15;
        let _ = read(&changed, "");
    }
    assert_eq!(read(&good, "").unwrap().pages[0].placements.iter().filter(|p| p.definition != "pdf.interruption").count(), 6);
    assert!(read(&good, "").unwrap().definitions.values().all(|d| matches!(d.function, Function::Main | Function::Coil)));
}

#[test]
fn a_circuit_from_a_printer_is_one_again() {
    let src = read(&file(&printed(1), None), "").unwrap();
    let terminal = src.pages[0].placements.iter().find(|p| p.tag == "XM1").unwrap();
    assert_eq!(terminal.label, "7");
    let devices: Vec<Vec<String>> = nets(&src).into_iter().map(|n| n.into_iter().filter(|p| p != ":").collect()).collect();
    // The fuse and the contact do not connect their ends, the terminal does.
    assert_eq!(devices, [
        vec!["1F1/B:1", "1K4/D:A1", "1K5/D:A1", "1S3/B:13", "2K0/D:A1", "2K1/D:A1"],
        vec!["1F1/B:2", "1K1/D:A1", "XM1:", "XM1:"],
        vec!["1K1/D:A2", "1K4/D:A2", "1K5/D:A2", "2K0/D:A2", "2K1/D:A2", "2K3/D:A2"],
        vec!["1S3/B:14", "2K3/D:A1"],
    ]);
}

#[test]
fn sheets_are_joined_only_by_references_that_agree() {
    let named = |back| read(&file(&printed(back), None), "").unwrap().pages.iter().flat_map(|p| &p.placements).filter(|p| p.definition == "pdf.interruption" && !p.label.is_empty()).count();
    assert_eq!((named(1), named(5)), (6, 0));
}

#[test]
fn name_and_reference_of_an_end_run_back_along_its_conductor() {
    use openecraft_core::symbols::Anchor;
    let src = read(&file(&printed(1), None), "").unwrap();
    for (page, back) in src.pages.iter().zip([Anchor::Right, Anchor::Left]) {
        let ends: Vec<_> = page.placements.iter().filter(|p| p.definition == "pdf.interruption").collect();
        assert_eq!(ends.len(), 3);
        for p in ends {
            let (label, xref) = (p.text_places["label"], p.text_places["xref"]);
            assert!(label.1 < 0.0 && xref.1 > 0.0 && label.2 == Some(back) && xref.2 == Some(back), "{label:?} {xref:?}");
        }
    }
}

#[test]
fn the_texts_of_an_end_of_a_vertical_conductor_stand_on_the_two_sides_of_it() {
    use openecraft_core::symbols::Anchor;
    let (end, below, above) = ((50, 50), (50, 80), (50, 20));
    for (to, down) in [(below, true), (above, false)] {
        let texts = super::texts_beside(end, to);
        let (name, reference) = (texts["label"], texts["xref"]);
        assert!(name.0 < 0.0 && name.2 == Some(Anchor::Right) && reference.0 > 0.0 && reference.2 == Some(Anchor::Left));
        assert!((name.1 > 0.0) == down && (reference.1 > 0.0) == down);
    }
}

#[test]
fn a_file_cut_off_says_which_pages_are_missing() {
    let told = |bytes: &[u8]| {
        let losses = read(bytes, "").unwrap().losses;
        let missing = losses.iter().filter(|l| l.text.starts_with("page missing")).map(|l| l.place.clone()).collect::<Vec<_>>();
        (missing, losses.iter().any(|l| l.text.starts_with("The end of the file is missing")))
    };
    let whole = file(&printed(1), None);
    assert_eq!(told(&whole), (vec![], false));
    assert_eq!(told(&whole[..whole.len() / 2]), (vec!["2".to_string()], true));
    // Within the drawing of the last page.
    assert_eq!(told(&whole[..whole.len() * 3 / 4]), (vec![], true));
}

/// A PDF text of 20 points in Helvetica has capitals of 0.718 × 20 points.
#[test]
fn the_sizes_of_the_texts_are_the_heights_of_their_capitals() {
    let mut s = circuit();
    s.0 += "BT /F 20 Tf 1 0 0 1 800 700 Tm (HEIGHT) Tj ET\n";
    let (project, _) = asked(&[s]);
    let size = project.pages[0].texts.iter().find(|t| t.text == "HEIGHT").unwrap().size;
    assert!((f64::from(size) - 0.718 * 20.0 / MM).abs() < 0.01, "{size}");
    assert!(openecraft_core::text_sizes::is_iso(&project));
}

#[test]
fn letters_placed_one_by_one_are_one_text_in_spite_of_the_letter_spacing() {
    // Each place is the end of the letter before it: the spacing is not counted. The widths are those of Helvetica.
    let mut s = Sheet::default();
    s.0 += "BT /F 7 Tf 2 Tc 1 0 0 1 100 100 Tm (-) Tj 2.331 0 Td (K) Tj 4.669 0 Td (1) Tj ET\n";
    // Written at once the spacing is between the letters, and a text far behind stays one of its own.
    s.0 += "BT /F 7 Tf 2 Tc 1 0 0 1 100 200 Tm (-K2) Tj 40 0 Td (13) Tj ET\n";
    let doc = document::read(&file(&[s], None)).unwrap();
    let texts: Vec<&str> = doc.pages[0].texts.iter().map(|t| t.text.as_str()).collect();
    assert_eq!(texts, ["-K1", "-K2", "13"]);
    // The spacing behind the last letter is no part of its width.
    assert!((doc.pages[0].texts[0].width * MM - 10.892).abs() < 0.01, "{}", doc.pages[0].texts[0].width);
}

#[test]
fn letters_placed_one_by_one_end_where_the_next_text_stands_apart() {
    // The 3 stands behind the letter spacing that the letters before it do not count.
    let mut s = Sheet::default();
    s.0 += "BT /F 7 Tf 3 Tc 1 0 0 1 100 100 Tm (-) Tj 2.331 0 Td (K) Tj 4.669 0 Td (1) Tj 6.892 0 Td (3) Tj ET\n";
    // Written at once they are one text.
    s.0 += "BT /F 7 Tf 3 Tc 1 0 0 1 100 200 Tm (-) Tj 2.331 0 Td (K) Tj 4.669 0 Td (12) Tj ET\n";
    let doc = document::read(&file(&[s], None)).unwrap();
    let texts: Vec<&str> = doc.pages[0].texts.iter().map(|t| t.text.as_str()).collect();
    assert_eq!(texts, ["-K1", "3", "-K12"]);
}

#[test]
fn a_row_of_devices_with_their_tags_at_the_right_keeps_each_its_own() {
    let mut s = circuit();
    s.line((200.0, 40.0), (290.0, 40.0)).line((200.0, 160.0), (290.0, 160.0));
    for (x, tag) in [(230.0, "-S1"), (260.0, "-S2"), (290.0, "-S3")] {
        s.line((x, 40.0), (x, 65.0)).line((x, 75.0), (x, 160.0)).device(x, 70.0, "", ["13", "14"]).text((x + 6.5, 71.0), tag);
    }
    let src = read(&file(&[s], None), "").unwrap();
    let mut row: Vec<(f64, &str)> = src.pages[0].placements.iter().filter(|p| p.at.0 > 220.0).map(|p| (p.at.0, p.tag.as_str())).collect();
    row.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert_eq!(row.into_iter().map(|p| p.1).collect::<Vec<_>>(), ["-S1", "-S2", "-S3"]);
}

/// The questions of the project a PDF of these pages becomes, and what the import tells of them.
fn asked(pages: &[Sheet]) -> (openecraft_core::model::Project, Vec<String>) {
    let (src, doubts) = crate::source::with_doubts(&document::read(&file(pages, None)).unwrap(), "");
    let mut project = openecraft_import::output::project(&src).unwrap().0;
    let told = crate::questions::add(&mut project, &src, &doubts);
    (project, told)
}

#[test]
fn a_page_that_stays_a_drawing_asks_nothing() {
    // One line from symbol to symbol, as a view of a machine has it.
    let mut s = Sheet::default();
    s.line((40.0, 40.0), (200.0, 40.0)).line((40.0, 160.0), (200.0, 160.0));
    s.line((80.0, 40.0), (80.0, 65.0)).line((80.0, 75.0), (80.0, 115.0)).line((80.0, 125.0), (80.0, 160.0));
    s.device(80.0, 70.0, "-F1", ["1", "2"]).device(80.0, 120.0, "-K1", ["A1", "A2"]);
    let (project, told) = asked(&[s]);
    assert_eq!(project.pages[0].wires.len(), 0);
    assert!(project.review.comments.is_empty() && told.is_empty(), "{told:?}");
}

#[test]
fn a_drawing_with_several_lines_from_symbol_to_symbol_is_asked_about_once_and_gets_no_wires() {
    let (project, _) = asked(&[sheet(false)]);
    assert_eq!((project.pages[0].wires.len(), project.review.comments.len()), (0, 1));
    assert!(project.review.comments[0].question.is_none());
}

#[test]
fn ends_without_a_proved_partner_are_asked_about() {
    use openecraft_core::review::QuestionKind;
    let ends = |back: usize| -> Vec<Vec<usize>> {
        let (project, _) = asked(&printed(back));
        let on = |id: &u64| project.pages.iter().position(|p| p.symbols.iter().any(|s| s.id == *id)).unwrap();
        project.review.comments.iter().filter_map(|c| c.question.as_ref()).filter(|q| q.kind == QuestionKind::Continuation).map(|q| q.items.iter().map(on).collect()).collect()
    };
    assert!(ends(1).is_empty());
    assert_eq!(ends(5), vec![vec![0, 1]; 3]);
}

#[test]
fn conductors_of_a_bundle_without_names_are_asked_about_together() {
    use openecraft_core::review::QuestionKind;
    // Three whose rows tell which goes on where, and two that refer to one column: one height is no proof.
    let mut sheets = unnamed(&[(40.0, "2-A0", "1-A9"), (70.0, "2-B0", "1-B9"), (100.0, "2-C0", "1-C9"), (50.0, "/2.0", "/1.9"), (60.0, "/2.0", "/1.9")]);
    sheets[0].coil(260.0, 120.0, "-K7", 50.0).coil(320.0, 120.0, "-K8", 60.0).line((200.0, RAIL), (320.0, RAIL));
    sheets[1].coil(320.0, 120.0, "-K9", 50.0).coil(380.0, 120.0, "-K10", 60.0).line((260.0, RAIL), (380.0, RAIL));
    let (project, _) = asked(&sheets);
    let found: Vec<_> = project.review.comments.iter().filter_map(|c| c.question.as_ref()).filter(|q| q.kind == QuestionKind::Bundle).collect();
    let [q] = found[..] else { panic!("{} questions", found.len()) };
    let on = |id: &u64| project.pages.iter().enumerate().find_map(|(k, p)| p.symbols.iter().find(|s| s.id == *id).map(|s| (k, s.label.is_empty()))).unwrap();
    assert_eq!((q.asked, q.items.iter().map(on).collect::<Vec<_>>()), (2, vec![(0, true), (0, true), (1, true), (1, true)]));
}

#[test]
fn a_terminal_joins_its_two_sides_whatever_its_tag() {
    // A branch more, over a terminal; the same place with two circles is a contact and stays open.
    let net = |contact: bool| {
        let mut s = circuit();
        let below = if contact { 66.0 } else { 62.0 };
        s.line((200.0, 40.0), (230.0, 40.0)).line((230.0, 40.0), (230.0, 58.0)).line((230.0, below), (230.0, 115.0)).line((230.0, 125.0), (230.0, 160.0)).line((200.0, 160.0), (230.0, 160.0));
        s.device(230.0, 120.0, "-K4", ["A1", "A2"]);
        s.circle((230.0, 60.0), 0.9, "S").line((230.0, 58.0), (230.0, 59.1)).line((230.0, below), (230.0, below - 1.1));
        if contact {
            s.circle((230.0, 64.0), 0.9, "S").line((231.2, 59.0), (231.2, 65.0));
        }
        s.text((214.0, 60.8), "-TB1");
        let src = read(&file(&[s], None), "").unwrap();
        nets(&src).into_iter().find(|n| n.contains(&"-F1:1".to_string())).unwrap()
    };
    assert!(net(false).contains(&"-K4:A1".to_string()));
    assert!(!net(true).contains(&"-K4:A1".to_string()));
}

#[test]
fn a_line_that_ends_far_off_the_sheet_changes_nothing() {
    let read = |s: Sheet| nets(&read(&file(&[s], None), "Demo").unwrap());
    let mut far = circuit();
    // Longer than all memory has room for, looked up square by square.
    far.line((300.0, 200.0), (3.5e9, 200.0)).line((310.0, 210.0), (310.0, 3.5e9));
    assert_eq!(read(far), read(circuit()));
}

#[test]
fn the_coil_leads_its_device_whatever_sheet_comes_first() {
    // The first sheet shows another part of -K1, the second one its coil.
    let (mut first, mut second) = (circuit(), circuit());
    first.0 = first.0.replace("(-K1)", "(-K5)").replace("(-K2)", "(-K6)").replace("(-F1)", "(-K1)");
    second.0 = second.0.replace("(-F", "(-G").replace("(-H1)", "(-H2)");
    let src = read(&file(&[first, second], None), "").unwrap();
    let of = |tag: &str| -> Vec<(Function, bool)> {
        src.pages.iter().flat_map(|p| &p.placements).filter(|p| p.tag == tag).map(|p| (src.definitions[&p.definition].function, p.auxiliary)).collect()
    };
    assert_eq!(of("-K1"), [(Function::Main, true), (Function::Coil, false)]);
    // Devices without a coil are led by their first symbol as before.
    assert_eq!(of("-F2"), [(Function::Main, false)]);
    assert_eq!(of("-K2"), [(Function::Coil, false)]);
}

/// The three main contacts of the contactor `tag` from `x` on, each between the rails.
fn poles(x: f64, tag: &str) -> Sheet {
    let mut s = circuit();
    s.line((200.0, 40.0), (x + 20.0, 40.0)).line((200.0, 160.0), (x + 20.0, 160.0));
    for (x, names) in [(x, ["1", "2"]), (x + 10.0, ["3", "4"]), (x + 20.0, ["5", "6"])] {
        contact(&mut s, x, tag, names);
    }
    s
}

fn contact(s: &mut Sheet, x: f64, tag: &str, names: [&str; 2]) {
    s.line((x, 60.0), (x, 61.8)).line((x, 65.3), (x, 67.1)).line((x, 65.3), (x - 2.4, 61.2)).line((x, 40.0), (x, 60.0)).line((x, 67.1), (x, 160.0));
    s.text((x + 0.5, 60.5), names[0]).text((x + 0.5, 69.0), names[1]).text((x - 9.0, 65.0), tag);
}

/// The finished project with its macros.
fn finished(s: Sheet) -> openecraft_core::model::Project {
    let src = read(&file(&[s], None), "Demo").unwrap();
    let mut prj = openecraft_import::output::project(&src).unwrap().0;
    crate::assemblies::keep(&mut prj, &src);
    prj
}

#[test]
fn the_symbols_of_a_device_beside_each_other_are_a_macro() {
    use std::collections::{BTreeMap, BTreeSet};
    let mut prj = finished(poles(230.0, "-K1"));
    let macros = &prj.component_classes;
    // What is wired to each other alone are two devices: no macro of both.
    assert!(macros.iter().all(|m| m.clip.symbols.iter().map(|s| &s.tag).collect::<BTreeSet<_>>().len() == 1));
    let m = macros.iter().find(|m| m.clip.symbols.len() == 3).unwrap();
    assert!(m.clip.symbols.iter().all(|s| s.tag == "-K1"));
    assert_eq!(m.clip.symbols.iter().flat_map(|s| s.pins.clone()).collect::<BTreeSet<_>>().len(), 6);
    assert!(m.clip.wires.is_empty() && m.clip.texts.is_empty());
    // The coil is another macro, and both say so.
    let coil = macros.iter().find(|c| c.clip.symbols[0].pins == ["A1", "A2"]).unwrap();
    assert!(m.description.contains(&coil.name) && coil.description.contains(&m.name), "{} / {}", m.description, coil.description);
    assert!(macros.iter().any(|f| f.description == "F ×3"));

    // Another plan, tag and place, the same name; nothing of the tag stays.
    let other = finished(poles(263.7, "-K2"));
    let same = other.component_classes.iter().find(|o| o.name == m.name).unwrap();
    assert!(same.clip.symbols.iter().all(|s| s.tag == "-K1"));

    // Placed, it is one new device.
    let m = (**m).clone();
    let ids = openecraft_core::macro_boxes::place(&mut prj, 0, &m, &BTreeMap::new(), openecraft_core::geom::p(300.0, 200.0)).unwrap();
    let tags: BTreeSet<&str> = prj.pages[0].symbols.iter().filter(|s| ids.contains(&s.id)).map(|s| s.tag.as_str()).collect();
    assert!(tags.len() == 1 && !tags.contains("-K1") && !tags.contains("-K2"), "{tags:?}");
}

/// A breaker with its trips and a line that ends in front of its contact, with a bar at the other end; with `drive` it goes
/// through the square of a drive by hand.
fn breaker(drive: bool) -> Sheet {
    let mut s = circuit();
    s.line((200.0, 40.0), (230.0, 40.0)).line((200.0, 160.0), (230.0, 160.0)).line((230.0, 40.0), (230.0, 60.0)).line((230.0, 71.4), (230.0, 160.0));
    s.sides((227.2, 64.6), (5.6, 2.8)).line((228.2, 61.1), (230.0, 64.3)).line((230.0, 60.0), (230.0, 61.4)).line((224.4, 66.0), (225.1, 66.0));
    s.line((211.0, 62.1), (211.0, 63.5)).line((230.0, 70.2), (230.0, 71.4));
    if drive {
        s.sides((223.0, 61.4), (2.8, 2.8));
    }
    s.line((230.0, 65.4), (231.4, 65.4)).line((225.8, 68.8), (227.2, 68.8)).line((224.4, 68.8), (225.1, 68.8)).line((224.4, 60.7), (224.4, 65.0));
    s.sides((227.2, 67.4), (5.6, 2.8)).line((211.0, 62.8), (227.2, 62.8)).line((228.6, 62.8), (229.2, 62.8));
    s.line((224.4, 65.7), (224.4, 67.1)).line((230.0, 64.3), (230.0, 65.4)).line((224.4, 67.8), (224.4, 68.8)).line((231.4, 65.4), (231.4, 66.6));
    s.line((230.0, 66.6), (231.4, 66.6)).line((225.8, 66.0), (227.2, 66.0)).line((230.0, 66.6), (230.0, 67.4));
    s.text((230.5, 60.6), "1").text((230.5, 73.0), "2").text((212.0, 66.0), "-Q7");
    s
}

#[test]
fn the_axis_of_a_drive_by_hand_is_a_part_of_its_breaker_and_no_conductor() {
    let found = |drive: bool| {
        let src = read(&file(&[breaker(drive)], None), "").unwrap();
        let wire = src.pages[0].wires.iter().any(|w| w.points.iter().any(|q| (q.0 - 211.0).abs() < 0.1 && (q.1 - 62.8).abs() < 0.1));
        let connected = nets(&src).into_iter().any(|n| n.contains(&"-Q7:1".to_string()) && n.contains(&"-F1:1".to_string()));
        let macros = finished(breaker(drive)).component_classes.iter().filter(|m| m.clip.symbols.iter().any(|s| s.tag.starts_with("-Q"))).count();
        (wire, connected, macros)
    };
    assert_eq!(found(true), (false, true, 1));
    // A conductor that ends open beside a breaker stays one.
    assert_eq!(found(false), (true, true, 1));
}

#[test]
fn a_lone_auxiliary_contact_is_no_macro() {
    let with = |tag: &str| {
        let mut s = circuit();
        s.line((200.0, 40.0), (230.0, 40.0)).line((200.0, 160.0), (230.0, 160.0));
        contact(&mut s, 230.0, tag, ["13", "14"]);
        finished(s).component_classes.iter().filter(|m| m.clip.symbols.iter().any(|s| s.pins == ["13", "14"])).count()
    };
    assert_eq!((with("-K1"), with("-S1")), (0, 1));
}

#[test]
fn cores_from_which_two_cables_may_lead_on_stay_one_potential() {
    // Four conductors from the right into one line, from which one or two lead on to the left, each with a type along it.
    let together = |cables: &[(f64, f64)]| {
        let mut s = circuit();
        s.line((140.0, 190.0), (140.0, 211.0));
        for (k, (x, y)) in [(250.0, 190.0), (230.0, 197.0), (210.0, 204.0), (190.0, 211.0)].into_iter().enumerate() {
            s.line((140.0, y), (x, y)).line((x, y), (x, 235.0)).device(x, 240.0, &format!("-R1{k}"), ["1", "2"]);
        }
        for (k, &(x, y)) in cables.iter().enumerate() {
            s.line((x, y), (140.0, y)).line((x, y), (x, 235.0)).device(x, 240.0, &format!("-R2{k}"), ["1", "2"]).text((110.0, y - 0.8), "4G1.5");
        }
        let nets = nets(&read(&file(&[s], None), "").unwrap());
        nets.into_iter().filter(|n| n.iter().any(|p| p.starts_with("-R"))).collect::<Vec<_>>()
    };
    assert_eq!(together(&[(60.0, 190.0), (100.0, 211.0)]), [["-R10:1", "-R11:1", "-R12:1", "-R13:1", "-R20:1", "-R21:1"]]);
    // With one of them it is the cable, and its cores stay apart.
    assert!(together(&[(60.0, 190.0)]).is_empty());
}

/// The symbols of a page with their connections, and the connections of each net.
fn shown(s: Sheet) -> (Vec<(String, usize)>, Vec<Vec<String>>) {
    let src = read(&file(&[s], None), "").unwrap();
    (src.pages[0].placements.iter().map(|p| (p.tag.clone(), src.definitions[&p.definition].pins.len())).collect(), nets(&src))
}

#[test]
fn lines_that_end_at_the_frame_of_the_sheet_are_not_joined_by_it() {
    let with = |frame: bool| {
        let mut s = circuit();
        s.line((200.0, 40.0), (410.0, 40.0)).line((200.0, 160.0), (410.0, 160.0));
        if frame {
            s.rect((10.0, 10.0), (400.0, 277.0));
        }
        shown(s)
    };
    assert_eq!(with(true), with(false));
}

#[test]
fn a_linkage_drawn_to_the_blade_is_no_connection_of_the_contact() {
    let mut s = circuit();
    s.line((200.0, 40.0), (230.0, 40.0)).line((200.0, 160.0), (230.0, 160.0));
    contact(&mut s, 230.0, "-S1", ["13", "14"]);
    // An upright bar at the blade, drawn right after it, and much later a dashed line from there to the box of the button.
    let blade = format!("{:.4} {:.4} m {:.4} {:.4} l S\n", 230.0 * MM, (HEIGHT - 65.3) * MM, 227.6 * MM, (HEIGHT - 61.2) * MM);
    let bar = format!("{:.4} {:.4} m {:.4} {:.4} l S\n", 228.4 * MM, (HEIGHT - 63.8) * MM, 228.4 * MM, (HEIGHT - 62.6) * MM);
    assert!(s.0.contains(&blade));
    s.0 = s.0.replace(&blade, &format!("{blade}{bar}"));
    let far = |s: &mut Sheet, y: f64| {
        for x in (0..40).map(|k| 300.0 + f64::from(k)) {
            s.line((x, y), (x, y + 1.0));
        }
    };
    far(&mut s, 200.0);
    s.rect((210.0, 61.4), (3.0, 3.6));
    far(&mut s, 210.0);
    s.0 += "[4 2] 0 d\n";
    s.line((213.0, 63.2), (228.4, 63.2));
    s.0 += "[] 0 d\n";
    let contacts: Vec<_> = shown(s).0.into_iter().filter(|p| p.0 == "-S1").collect();
    assert_eq!(contacts, [("-S1".to_owned(), 2)]);
}

#[test]
fn a_conductor_drawn_through_a_circle_goes_on_there() {
    let mut s = circuit();
    s.line((200.0, 40.0), (230.0, 40.0)).line((230.0, 40.0), (230.0, 115.0)).line((230.0, 125.0), (230.0, 160.0)).line((200.0, 160.0), (230.0, 160.0));
    s.device(230.0, 120.0, "-K4", ["A1", "A2"]).circle((230.0, 60.0), 0.9, "S").text((214.0, 60.8), "-S5");
    let src = read(&file(&[s], None), "").unwrap();
    let bridges: Vec<_> = src.pages[0].placements.iter().filter(|p| p.tag == "-S5").map(|p| src.definitions[&p.definition].bridges.clone()).collect();
    assert_eq!(bridges, [[(0, 1)]]);
}

#[test]
fn the_device_tree_adds_no_sign_in_a_plan_that_names_devices_by_the_sheet() {
    use crate::page::Bookmark;
    let mut doc = crate::document::read(&file(&printed(1), None)).unwrap();
    for k in 0..24 {
        for (level, title) in ["-XM1".to_string(), "Mehrpolig".into(), format!("7    =S1+A1/1.{}:B", 1 + k / 8)].into_iter().enumerate() {
            doc.bookmarks.push(Bookmark { title, page: Some(0), level });
        }
    }
    let src = crate::source::with_doubts(&doc, "").0;
    let tags: Vec<&str> = src.pages[0].placements.iter().map(|p| p.tag.as_str()).collect();
    assert!(tags.contains(&"XM1") && !tags.contains(&"-XM1"), "{tags:?}");
}

#[test]
fn a_terminal_keeps_its_number_where_ends_name_it_as_their_target() {
    use crate::symbols::{Drawing, Group, Pin};
    use crate::tags::Tagged;
    // Places on a sheet each, with so many connections, all written `-X1:7`.
    let numbers = |connections: &[usize]| -> Vec<String> {
        let mut sheets: Vec<_> = connections.iter().map(|n| {
            let pins = (0..*n).map(|k| Pin { at: [50.0, 50.0 + k as f64], wire: None, dir: None }).collect();
            let drawing = Drawing { groups: vec![Group { pins, ..Group::default() }], ..Drawing::default() };
            let plan = crate::plan::Plan { symbols: vec![true], ..crate::plan::Plan::default() };
            let tagged = Tagged { tag: "-X1".into(), number: "7".into(), ..Tagged::default() };
            Some(super::Sheet { drawing, plan, tags: std::collections::BTreeMap::from([(0, tagged)]), free: Vec::new() })
        }).collect();
        let mut report = super::Report { names: vec![String::new(); sheets.len()], losses: Vec::new() };
        super::clear_conflicts(&mut sheets, &Default::default(), &mut report);
        sheets.iter().flatten().map(|s| s.tags[&0].number.clone()).collect()
    };
    assert_eq!(numbers(&[2, 1]), ["7", ""]);
    assert_eq!(numbers(&[1, 2, 1]), ["", "7", ""]);
    // Two terminals of one number, and nothing but ends: none is the right one.
    assert_eq!(numbers(&[2, 1, 2]), ["", "", ""]);
    assert_eq!(numbers(&[1, 1]), ["", ""]);
}

#[test]
fn a_connection_in_two_nets_keeps_its_name_on_two_sheets_or_where_joined_ends_prove_one_net() {
    use crate::symbols::{Drawing, Group, Interruption, Pin};
    use crate::tags::Tagged;
    // A device twice with its connection `7`, each in a net that goes on at an arrow. `pages`: the sheet of each.
    let kept = |tag: &str, pages: [usize; 2], ends: [&str; 2]| {
        let mut sheets: Vec<_> = (0..2).map(|page| {
            let here = || (0..2).filter(|k| pages[*k] == page);
            let group = |net: usize| Group { pins: vec![Pin { at: [50.0, 50.0], wire: Some(net), dir: None }], ..Group::default() };
            let arrow = |net: usize| Interruption { at: [50.0, 90.0], target: String::new(), more: Vec::new(), name: None, net, leaves: true, path: 0, texts: Vec::new() };
            let mut drawing = Drawing { groups: (0..here().count()).map(group).collect(), interruptions: (0..here().count()).map(arrow).collect(), ..Drawing::default() };
            drawing.wiring.net_of = vec![0, 1];
            let plan = crate::plan::Plan { symbols: vec![true; 2], ..crate::plan::Plan::default() };
            let tags = (0..here().count()).map(|g| (g, Tagged { tag: tag.into(), names: vec!["7".into()], ..Tagged::default() })).collect();
            Some(super::Sheet { drawing, plan, tags, free: Vec::new() })
        }).collect();
        let place = |k: usize| (pages[k], if pages[0] == pages[1] { k } else { 0 });
        let joined = ends.iter().enumerate().filter(|e| !e.1.is_empty()).map(|(k, name)| (place(k), name.to_string())).collect();
        let mut report = super::Report { names: vec![String::new(); 2], losses: Vec::new() };
        super::clear_conflicts(&mut sheets, &joined, &mut report);
        (sheets.iter().flatten().flat_map(|s| s.tags.values()).filter(|t| !t.names[0].is_empty()).count(), report.losses.len())
    };
    // Other nets of the same name, and ends that are not joined.
    for (ends, one) in [(["L1", "L1"], true), (["L1", "L1#2"], false), (["L1", ""], false), (["", ""], false)] {
        let proved = if one { (2, 0) } else { (0, 1) };
        assert_eq!(kept("-A1", [0, 1], ends), (2, 0), "{ends:?}");
        assert_eq!(kept("-A1", [0, 0], ends), proved, "{ends:?}");
        assert_eq!(kept("-X1", [0, 1], ends), proved, "{ends:?}");
    }
}

#[test]
fn a_device_printed_on_two_sheets_with_other_conductors_keeps_its_names_and_joins_nothing() {
    use openecraft_core::symbols::Func;
    let of = |pages: &[Sheet]| {
        let src = read(&file(pages, None), "Demo").unwrap();
        let prj = openecraft_import::output::project(&src).unwrap().0;
        let nets = Netlist::build(&prj, true).nets;
        // Where the connection `1` of `-F1` is: the page and the kind of the function.
        let names: Vec<(usize, bool)> = prj.pages.iter().enumerate().flat_map(|(k, p)| p.symbols.iter().map(move |s| (k, s))).filter(|(_, s)| s.tag == "-F1" && s.pins.iter().any(|p| p == "1")).map(|(k, s)| (k, matches!(s.func(&prj.symbol(&s.sym).unwrap()), Func::Main { .. }))).collect();
        assert!(nets.iter().all(|n| n.pins.iter().all(|p| p.page == n.pins[0].page)));
        (names, src.losses.iter().filter(|l| l.text.starts_with("name of a connection")).count())
    };
    let branch = |tag: &str| {
        let mut s = circuit();
        s.line((200.0, 40.0), (200.0, 65.0)).line((200.0, 75.0), (200.0, 110.0)).line((200.0, 110.0), (230.0, 110.0)).device(200.0, 70.0, tag, ["1", "2"]);
        s
    };
    // `-F1` has one main function, so the check of the project reports the other one.
    assert_eq!(of(&[circuit(), branch("-F4")]), (vec![(0, true), (1, false)], 0));
    // A third one on a sheet: one of its tags is wrong.
    let (names, lost) = of(&[branch("-F1"), circuit()]);
    assert!(lost > 0, "{names:?}");
}

#[test]
fn a_dashed_line_from_terminal_to_terminal_leaves_their_conductors_apart() {
    // Two terminals in branches of their own, with a line from the middle of one to that of the other.
    let bridges = |dash: &str| {
        let mut s = circuit();
        for (x, k) in [(200.0, 4), (230.0, 5)] {
            s.line((x, 30.0), (x, 57.5)).line((x, 62.5), (x, 115.0)).line((x, 125.0), (x, 150.0));
            s.circle((x, 60.0), 0.6, "S").line((x, 57.5), (x, 59.4)).line((x, 60.6), (x, 62.5)).text((x - 9.0, 60.8), &format!("-X1:{k}"));
            s.device(x, 120.0, &format!("-K{k}"), ["A1", "A2"]);
        }
        s.0 += dash;
        s.line((200.0, 60.0), (230.0, 60.0));
        s.0 += "[] 0 d\n";
        let src = read(&file(&[s], None), "").unwrap();
        src.pages[0].placements.iter().filter(|p| p.tag == "-X1").map(|p| src.definitions[&p.definition].bridges.clone()).collect::<Vec<_>>()
    };
    assert_eq!(bridges("[6 3] 0 d\n"), [[(0, 2)], [(0, 2)]]);
    // A solid one is a conductor that joins both.
    assert_eq!(bridges(""), [[(0, 1), (0, 2)], [(0, 1), (0, 2)]]);
}

#[test]
fn rails_that_reach_the_frame_of_the_sheet_join_their_branches() {
    let found = |from: f64, to: f64| {
        let mut s = Sheet::default();
        s.sides((5.0, 5.0), (410.0, 287.0)).sides((10.0, 10.0), (400.0, 277.0));
        for y in [40.0, 160.0] {
            s.line((from, y), (to, y));
        }
        for (k, x) in [(1, 105.0), (2, 155.0), (3, 205.0)] {
            s.line((x, 40.0), (x, 65.0)).line((x, 75.0), (x, 115.0)).line((x, 125.0), (x, 160.0)).dot((x, 40.0)).dot((x, 160.0));
            s.device(x, 70.0, &format!("-F{k}"), ["1", "2"]).device(x, 120.0, &format!("-K{k}"), ["A1", "A2"]);
        }
        s.text((22.0, 38.0), "L1").text((22.0, 158.0), "N").text((40.0, 38.0), "24VDC");
        nets(&read(&file(&[s], None), "").unwrap())
    };
    let whole = found(20.0, 400.0);
    assert!(whole.contains(&vec!["-F1:1".to_string(), "-F2:1".to_string(), "-F3:1".to_string()]));
    assert_eq!(found(10.0, 410.0), whole);
}

/// A sheet with two frames in each other, drawn as one rectangle each or as lines, and two branches between rails.
fn framed(whole: bool, rails: (f64, f64)) -> Sheet {
    let mut s = Sheet::default();
    for (a, size) in [((5.0, 5.0), (410.0, 287.0)), ((10.0, 10.0), (400.0, 277.0))] {
        if whole {
            s.rect(a, size);
        } else {
            s.sides(a, size);
        }
    }
    for y in [40.0, 160.0] {
        s.line((rails.0, y), (rails.1, y));
    }
    for (k, x) in [(1, 65.0), (2, 105.0), (3, 155.0)] {
        s.line((x, 40.0), (x, 65.0)).line((x, 75.0), (x, 115.0)).line((x, 125.0), (x, 160.0)).dot((x, 40.0)).dot((x, 160.0));
        s.device(x, 70.0, &format!("-F{k}"), ["1", "2"]).device(x, 120.0, &format!("-K{k}"), ["A1", "A2"]);
    }
    s.text((22.0, 38.0), "L1").text((22.0, 158.0), "N").text((40.0, 38.0), "24VDC");
    s
}

#[test]
fn a_table_at_the_frame_of_the_sheet_joins_no_conductors_that_touch_it() {
    for whole in [false, true] {
        // A title block, and a parts list at the right side; two conductors end at the upper line of each.
        for (rows, columns, from, to, at) in [([262.0, 270.0, 278.0], [90.0, 180.0, 300.0], 10.0, 287.0, [250.0, 330.0]), ([200.0, 208.0, 216.0], [300.0, 340.0, 370.0], 300.0, 216.0, [320.0, 390.0])] {
            let mut s = framed(whole, (20.0, 230.0));
            for y in rows {
                s.line((from, y), (410.0, y));
            }
            for x in columns {
                s.line((x, rows[0]), (x, to));
            }
            for (k, x) in [(8, at[0]), (9, at[1])] {
                s.device(x, 100.0, &format!("-F{k}"), ["1", "2"]).device(x, 130.0, &format!("-K{k}"), ["A1", "A2"]).line((x, 105.0), (x, 125.0)).line((x, 135.0), (x, rows[0]));
            }
            let nets = nets(&read(&file(&[s], None), "").unwrap());
            assert!(nets.contains(&vec!["-F8:2".to_string(), "-K8:A1".to_string()]), "{nets:?}");
            assert!(!nets.iter().flatten().any(|p| p == "-K8:A2" || p == "-K9:A2"), "{nets:?}");
        }
    }
}

#[test]
fn rails_with_dots_stay_when_a_conductor_leads_from_one_to_the_other() {
    for whole in [false, true] {
        let mut s = framed(whole, (10.0, 410.0));
        s.line((300.0, 40.0), (300.0, 160.0));
        let nets = nets(&read(&file(&[s], None), "").unwrap());
        assert!(nets.contains(&["-F1:1", "-F2:1", "-F3:1", "-K1:A2", "-K2:A2", "-K3:A2"].map(String::from).to_vec()), "{nets:?}");
    }
}

/// Two lines over each other in a row, the upper one to y = 120 and the lower one from `from` on, and what else is drawn:
/// whether they join the devices at their outer ends.
fn in_a_row(from: f64, others: bool, draw: &dyn Fn(&mut Sheet)) -> bool {
    let mut s = framed(true, (20.0, 230.0));
    s.device(300.0, 70.0, "-F8", ["1", "2"]).device(300.0, 170.0, "-K8", ["A1", "A2"]);
    // Alone, or each in one path with a line somewhere else.
    for (k, (a, b)) in [(75.0, 120.0), (from, 165.0)].into_iter().enumerate() {
        let more = if others { format!("{:.4} {:.4} m {:.4} {:.4} l ", 340.0 * MM, (HEIGHT - 90.0 - 30.0 * k as f64) * MM, 340.0 * MM, (HEIGHT - 110.0 - 30.0 * k as f64) * MM) } else { String::new() };
        s.0 += &format!("{:.4} {:.4} m {:.4} {:.4} l {more}S\n", 300.0 * MM, (HEIGHT - a) * MM, 300.0 * MM, (HEIGHT - b) * MM);
    }
    draw(&mut s);
    // A number right at a connection is read as its name.
    nets(&read(&file(&[s], None), "").unwrap()).iter().any(|n| matches!(&n[..], [a, b] if a == "-F8:2" && b.starts_with("-K8:") && b != "-K8:A2"))
}

#[test]
fn lines_over_each_other_that_end_at_something_of_their_own_stay_apart() {
    let arrow = |s: &mut Sheet, y: f64, back: f64| {
        s.line((300.0, y), (299.1, y + back)).line((300.0, y), (300.9, y + back));
    };
    for others in [false, true] {
        for from in [119.0, 117.0, 115.1] {
            assert!(in_a_row(from, others, &|_| {}));
            assert!(!in_a_row(from, others, &|s| {
                arrow(s, 120.0, -1.6);
                arrow(s, from, 1.6);
            }));
            assert!(!in_a_row(from, others, &|s| {
                s.circle((300.0, 120.6), 0.6, "S").circle((300.0, from - 0.6), 0.6, "S");
            }));
            // At one of them alone the other one goes on.
            assert!(in_a_row(from, others, &|s| arrow(s, 120.0, -1.6)));
        }
    }
}

#[test]
fn lines_over_each_other_with_different_numbers_stay_apart() {
    // Along the line, as the numbers of conductors stand.
    let along = |s: &mut Sheet, y: f64, text: &str| s.0 += &format!("BT /F 7 Tf 0 1 -1 0 {:.4} {:.4} Tm ({text}) Tj ET\n", 299.0 * MM, (HEIGHT - y) * MM);
    let numbered = |upper: &str, lower: &str, y: f64| {
        in_a_row(117.0, false, &|s| {
            along(s, 100.0, upper);
            along(s, y, lower);
        })
    };
    assert!(!numbered("101", "102", 145.0) && !numbered("L1", "N", 145.0));
    // The same one, a name of another kind, and one right at the end of the line, where the names of connections stand.
    assert!(numbered("101", "101", 145.0) && numbered("101", "BK", 145.0) && numbered("101", "102", 167.0));
}

#[test]
fn cores_of_two_cables_in_a_row_stay_apart() {
    let cable = |s: &mut Sheet, y: f64, tag: &str| {
        s.line((280.0, y), (320.0, y)).line((299.0, y + 1.0), (301.0, y - 1.0)).text((270.0, y + 1.0), tag);
    };
    for from in [114.0, 110.0, 106.0] {
        assert!(in_a_row(from, false, &|s| cable(s, 120.0, "-W1")) && in_a_row(from, false, &|s| cable(s, from, "-W1")));
        assert!(!in_a_row(from, false, &|s| {
            cable(s, 120.0, "-W1");
            cable(s, from, "-W2");
        }));
        assert!(!in_a_row(from, false, &|_| {}));
    }
    // One cable at the end, another one across both lines.
    assert!(!in_a_row(106.0, false, &|s| {
        cable(s, 120.0, "-W1");
        cable(s, 113.0, "-W2");
    }));
}

#[test]
fn parallel_conductors_between_two_symbols_stay_within_every_frame_and_however_the_boxes_are_drawn() {
    for whole in [false, true] {
        // One box over all the connections, or one for each; the space between the symbols open or closed by lines.
        for (cells, closed, sides) in [(1, true, true), (1, false, true), (4, false, true), (4, true, true), (4, true, false)] {
            let mut s = framed(whole, (20.0, 230.0));
            for (y, tag, names) in [(80.0, "-U8", 94.0), (150.0, "-U9", 153.0)] {
                let wide = 48.0 / f64::from(cells);
                for k in 0..cells {
                    let at = (270.0 + wide * f64::from(k), y);
                    if sides {
                        s.sides(at, (wide, 15.0));
                    } else {
                        s.rect(at, (wide, 15.0));
                    }
                }
                s.text((261.0, y + 8.0), tag);
                for k in 0..4 {
                    s.text((276.5 + 12.0 * f64::from(k), names), &(k + 1).to_string());
                }
            }
            for k in 0..4 {
                s.line((276.0 + 12.0 * f64::from(k), 95.0), (276.0 + 12.0 * f64::from(k), 150.0));
            }
            if closed {
                s.line((270.0, 95.0), (270.0, 150.0)).line((318.0, 95.0), (318.0, 150.0));
            }
            let nets = nets(&read(&file(&[s], None), "").unwrap());
            assert!((1..5).all(|k| nets.contains(&vec![format!("-U8:{k}"), format!("-U9:{k}")])), "{whole} {cells} {closed} {sides}: {nets:?}");
        }
    }
}

#[test]
fn the_start_of_a_compound_tag_identifies_its_contact_even_when_the_end_is_nearer_the_next_one() {
    let mut s = circuit();
    for (i, tag) in ["TB8:41", "TB8:42", "TB8:43", "TB8:44", "TB8:45", "TB8:46"].iter().enumerate() {
        let x = 225.0 + 10.0 * i as f64;
        s.line((x, 30.0), (x, 57.5));
        s.circle((x, 60.0), 0.7, "S").line((x, 57.5), (x, 59.3)).line((x, 60.7), (x, 62.5));
        s.text((x + 2.0, 60.0), tag);
    }
    // A competing tag and a duplicated designation must both stay unresolved.
    s.text((257.0, 62.5), "TB8:47").text((267.0, 60.0), "TB8:46");
    let src = read(&file(&[s], None), "").unwrap();
    let mut contacts: Vec<_> = src.pages[0].placements.iter().filter(|p| p.at.0 > 220.0).collect();
    contacts.sort_by(|a, b| a.at.0.total_cmp(&b.at.0));
    assert_eq!(contacts.iter().map(|p| p.tag.as_str()).collect::<Vec<_>>(), ["-TB8:41", "-TB8:42", "-TB8:43", "", "", ""]);
}

#[test]
fn upright_compound_tags_are_centred_on_the_ink_instead_of_the_baseline() {
    let mut s = circuit();
    for (i, tag) in ["TB2:8", "TB2:9", "TB2:10", "TB2:11"].iter().enumerate() {
        let x = 225.0 + 8.0 * i as f64;
        s.line((x, 30.0), (x, 57.5));
        s.circle((x, 60.0), 0.7, "S").line((x, 57.5), (x, 59.3)).line((x, 60.7), (x, 62.5));
        s.0 += &format!("BT /F 7 Tf 0 1 -1 0 {} {} Tm ({tag}) Tj ET\n", (x + 4.0) * MM, (HEIGHT - 56.0) * MM);
    }
    let src = read(&file(&[s], None), "").unwrap();
    let mut contacts: Vec<_> = src.pages[0].placements.iter().filter(|p| p.at.0 > 220.0).collect();
    contacts.sort_by(|a, b| a.at.0.total_cmp(&b.at.0));
    assert_eq!(contacts.iter().map(|p| p.tag.as_str()).collect::<Vec<_>>(), ["-TB2:8", "-TB2:9", "-TB2:10", "-TB2:11"]);
}

#[test]
fn short_names_at_the_same_corner_as_known_device_tags_are_not_pin_names() {
    let mut s = circuit();
    s.0 = s.0.replace("(-", "(");
    for (i, tag) in ["Q2", "F7", "K7", "U8", "A3", "A4"].iter().enumerate() {
        let x = 212.0 + 34.0 * i as f64;
        let width = 24.0 + i as f64;
        s.rect((x, 80.0), (width, 18.0)).text((x + 2.0, 79.0), tag);
        s.line((x + 12.0, 40.0), (x + 12.0, 80.0)).line((x + 12.0, 98.0), (x + 12.0, 140.0));
    }
    s.line((200.0, 40.0), (400.0, 40.0)).line((212.0, 140.0), (400.0, 140.0));
    s.text((352.0, 79.0), "E2").line((384.0, 40.0), (384.0, 80.0));
    let src = read(&file(&[s], None), "").unwrap();
    let tags: Vec<_> = src.pages[0].placements.iter().map(|p| p.tag.as_str()).collect();
    assert!(tags.contains(&"-Q2") && tags.contains(&"-K7"), "{tags:?}");
    assert!(tags.contains(&"-U8"), "{tags:?}");
    assert!(!tags.contains(&"-A3") && !tags.contains(&"-E2") && !tags.contains(&"-A4"), "{tags:?}");
}

#[test]
fn a_space_between_place_and_device_in_one_text_keeps_both_parts() {
    let mut s = circuit();
    for (x, tag) in [(240.0, "+R2 -Q7"), (290.0, "+24V -Q8"), (340.0, "+R2 -Q9 spare")] {
        s.device(x, 90.0, tag, ["1", "2"]).line((x, 40.0), (x, 85.0)).line((x, 95.0), (x, 160.0));
    }
    s.line((200.0, 40.0), (340.0, 40.0)).line((200.0, 160.0), (340.0, 160.0));
    let src = read(&file(&[s], None), "").unwrap();
    let mut devices: Vec<_> = src.pages[0].placements.iter().filter(|p| p.at.0 > 220.0).collect();
    devices.sort_by(|a, b| a.at.0.total_cmp(&b.at.0));
    assert_eq!(devices.iter().map(|p| p.tag.as_str()).collect::<Vec<_>>(), ["+R2-Q7", "", ""]);
}

/// How many of the lines a sheet has in a frame of its own are as long as `long` and read as conductors.
fn conductors(long: f64, draw: &dyn Fn(&mut Sheet)) -> [usize; 2] {
    [true, false].map(|whole| {
        let mut s = Sheet::default();
        if whole {
            s.rect((10.0, 10.0), (400.0, 277.0));
        } else {
            s.sides((10.0, 10.0), (400.0, 277.0));
        }
        draw(&mut s);
        let doc = crate::document::read(&file(&[s], None)).unwrap();
        let d = crate::symbols::recognise(&doc.pages[0]);
        d.wiring.wires.iter().filter(|w| (w.a[0] - w.b[0]).abs() > long - 0.1 && (w.a[0] - w.b[0]).abs() < long + 0.1).count()
    })
}

#[test]
fn lines_between_the_columns_of_a_terminal_diagram_are_no_conductors() {
    let columns = |boxes: bool, rows: usize| conductors(16.0, &|s| {
        for (x, wide) in [(60.0, 53.0), (129.0, 20.0), (165.0, 53.0)] {
            if boxes {
                for k in 0..rows {
                    s.sides((x, 50.0 + 8.0 * k as f64), (wide, 8.0));
                }
            } else {
                let low = 50.0 + 8.0 * rows as f64;
                s.line((x, 50.0), (x, low)).line((x + wide, 50.0), (x + wide, low));
                for k in 0..=rows {
                    s.line((x, 50.0 + 8.0 * k as f64), (x + wide, 50.0 + 8.0 * k as f64));
                }
            }
        }
        for k in 0..rows {
            let y = 54.0 + 8.0 * k as f64;
            s.line((113.0, y), (129.0, y)).line((149.0, y), (165.0, y)).text((62.0, y + 1.0), &format!("-K{}:A1", k + 1)).text((131.0, y + 1.0), &format!("{}", k + 1));
        }
    });
    assert_eq!([columns(true, 10), columns(false, 10), columns(true, 4)], [[0; 2]; 3]);
}

#[test]
fn lines_across_the_box_of_a_cover_or_a_list_are_no_conductors() {
    let across = |rows: usize, dashed: bool| conductors(375.0, &|s| {
        let high = 30.0 * (rows + 1) as f64;
        s.sides((22.0, 60.0), (375.0, high)).text((30.0, 75.0), "Project").text((30.0, 105.0), "Customer");
        for k in 1..=rows {
            let y = 60.0 + 30.0 * k as f64;
            if dashed {
                for n in 0..125 {
                    s.line((22.0 + 3.0 * n as f64, y), (22.0 + 3.0 * n as f64 + if n == 124 { 3.0 } else { 2.0 }, y));
                }
            } else {
                s.line((22.0, y), (397.0, y));
            }
        }
    });
    assert_eq!([across(2, false), across(5, false), across(5, true)], [[0; 2]; 3]);
}

#[test]
fn separate_cables_to_named_connectors_can_make_a_circuit_without_crossings() {
    for named in [false, true] {
        let mut s = Sheet::default();
        for k in 0..8 {
            let y = 40.0 + f64::from(k) * 15.0;
            s.rect((55.0, y - 2.5), (5.0, 5.0)).rect((120.0, y - 2.5), (5.0, 5.0));
            s.text((120.0, y - 3.0), &format!("-X{}", if named { k } else { 1 }));
        }
        s.line((10.0, 4.0), (410.0, 4.0));
        for k in 0..COLUMNS {
            let x = 10.0 + 9.0 * f64::from(k);
            s.line((x, 0.0), (x, 4.0));
        }
        for k in 0..8 {
            let y = 40.0 + f64::from(k) * 15.0;
            s.line((60.0, y), (120.0, y)).text((80.0, y - 1.0), "24V");
        }
        let src = read(&file(&[s], None), "").unwrap();
        let p = &src.pages[0];
        if named {
            assert_eq!(p.wires.len(), 8);
            assert_eq!(p.placements.iter().filter(|q| q.tag.starts_with("-X")).count(), 8);
        } else {
            assert!(p.wires.is_empty());
        }
    }
}

#[test]
fn a_row_of_spare_contacts_keeps_its_distinct_names_without_wires() {
    let mut s = circuit();
    for i in 0..5 {
        let y = 65.0 + f64::from(i) * 8.0;
        s.line((242.5, y), (244.3, y)).line((245.7, y), (247.5, y)).circle((245.0, y), 0.7, "S");
        s.text((248.8, y + 1.0), &format!("TB2:{}", i + 1));
        if i == 0 {
            s.text((236.0, y + 1.0), "GND");
        }
    }
    let src = read(&file(&[s], None), "").unwrap();
    let mut tags: Vec<_> = src.pages[0].placements.iter().filter(|q| q.at.0 > 230.0).map(|p| p.tag.as_str()).collect();
    tags.sort_unstable();
    assert_eq!(tags, ["-TB2:1", "-TB2:2", "-TB2:3", "-TB2:4", "-TB2:5"]);
    assert!(src.pages[0].wires.iter().all(|w| w.points.iter().all(|p| p.0 < 230.0)));
}

#[test]
fn a_ring_like_a_wired_one_is_a_free_terminal_of_the_device() {
    // A box with rings at its lower side, each with a lead to the edge, and one turned at the right side.
    let rings = |name: &str, radius: f64, wired: bool| {
        let mut s = circuit();
        s.rect((210.0, 80.0), (60.0, 30.0)).text((198.0, 83.0), "-G7");
        for (k, n) in ["1", "2", name].into_iter().enumerate() {
            let x = 220.0 + 15.0 * k as f64;
            let r = if k == 2 { radius } else { 1.0 };
            s.circle((x, 106.0), r, "S").line((x, 106.0 + r), (x, 110.0)).text((x + 1.5, 107.0), n);
            if wired && k < 2 {
                s.line((x, 110.0), (x, 150.0)).rect((x - 2.5, 150.0), (5.0, 5.0));
            }
        }
        s.circle((266.0, 92.0), 1.0, "S").line((267.0, 92.0), (270.0, 92.0)).text((260.5, 93.0), "T1'");
        let src = read(&file(&[s], None), "").unwrap();
        let p = &src.pages[0];
        assert!(p.wires.iter().all(|w| w.points.iter().all(|q| q.0 < 240.0)));
        let mut names: Vec<String> = p.placements.iter().filter(|q| q.at.0 > 205.0 && q.at.1 < 130.0).flat_map(|q| q.pin_names.iter().filter(|n| !n.is_empty()).map(|n| format!("{}:{n}", q.tag))).collect();
        names.sort();
        // The box has the connections of its rings as well.
        names.dedup();
        names
    };
    assert_eq!(rings("3", 1.0, true), ["-G7:1", "-G7:2", "-G7:3", "-G7:T1'"]);
    // The wired one keeps its name.
    assert_eq!(rings("2", 1.0, true), ["-G7:1", "-G7:2", "-G7:T1'"]);
    // Without a name, smaller than the others, and where no ring has a conductor.
    assert_eq!(rings("", 1.0, true), ["-G7:1", "-G7:2", "-G7:T1'"]);
    assert_eq!(rings("3", 0.7, true), ["-G7:1", "-G7:2", "-G7:T1'"]);
    assert!(rings("3", 1.0, false).is_empty());
}

#[test]
fn a_connector_beside_a_wired_plug_has_its_own_free_pin() {
    let mut s = circuit();
    for i in 0..5 {
        let y = 52.0 + f64::from(i) * 18.0;
        s.rect((165.0, y - 2.5), (5.0, 5.0)).line((170.0, y), (209.0, y));
        s.line((210.0, y), (212.0, y)).rect((212.0, y - 2.5), (5.0, 5.0));
        s.rect((220.0, y - 2.5), (5.0, 5.0)).line((225.0, y), (227.0, y));
        if i == 0 {
            s.rect((220.0, y - 2.5), (5.0, 5.0)).line((225.0, y), (227.0, y));
        }
        if i < 4 {
            s.text((221.0, y - 3.0), &format!("-X{}", i + 1));
        }
    }
    let src = read(&file(&[s], None), "").unwrap();
    let p = &src.pages[0];
    assert_eq!(p.placements.iter().filter(|q| q.at.0 >= 220.0 && q.tag.starts_with("-X")).count(), 4);
    assert!(p.wires.iter().all(|w| w.points.iter().all(|p| p.0 < 220.0)));
}

#[test]
fn the_ring_contacts_in_a_named_outline_belong_to_one_device() {
    for ambiguous in [false, true] {
        let mut s = circuit();
        s.line((210.0, 40.0), (330.0, 40.0)).line((210.0, 40.0), (210.0, 65.0)).line((330.0, 40.0), (330.0, 65.0));
        s.text((320.0, 46.0), "IO2");
        if ambiguous {
            s.text((213.0, 46.0), "IO3");
        }
        let mut last = 210.0;
        for i in 0..5 {
            let x = 225.0 + f64::from(i) * 22.0;
            s.line((last, 65.0), (x - 0.7, 65.0)).circle((x, 65.0), 0.7, "S");
            s.text((x - 1.0, 63.0), &format!("0{i}"));
            last = x + 0.7;
        }
        s.line((last, 65.0), (330.0, 65.0));
        for i in 0..4 {
            let x = 225.0 + f64::from(i) * 22.0;
            s.line((x, 65.7), (x, 120.0)).rect((x - 2.5, 120.0), (5.0, 5.0));
        }
        let src = read(&file(&[s], None), "").unwrap();
        let modules: Vec<_> = src.pages[0].placements.iter().filter(|q| q.tag == "-IO2").collect();
        if ambiguous {
            assert!(modules.is_empty());
        } else {
            assert_eq!(modules.len(), 1);
            let def = &src.definitions[&modules[0].definition];
            assert_eq!(def.pins.len(), 5);
            assert!(def.bridges.is_empty());
        }
    }
}

#[test]
fn dotted_designations_follow_the_whole_row_even_when_the_ink_reaches_the_next_body() {
    let mut s = circuit();
    s.0 = s.0.replace("(-", "(");
    for (i, label) in ["R2.1", "R2.2", "R2.3", "R2.4"].iter().enumerate() {
        let x = 225.0 + 8.0 * i as f64;
        s.line((x, 40.0), (x, 80.0)).rect((x - 1.0, 80.0), (2.0, 10.0)).line((x, 90.0), (x, 140.0));
        s.text((x + 2.0, 86.0), label).text((x, 160.0), label);
    }
    s.line((200.0, 40.0), (250.0, 40.0)).line((225.0, 140.0), (250.0, 140.0));
    s.text((251.0, 85.0), "R2.5");
    let src = read(&file(&[s], None), "").unwrap();
    let mut parts: Vec<_> = src.pages[0].placements.iter().filter(|p| p.at.0 > 220.0).collect();
    parts.sort_by(|a, b| a.at.0.total_cmp(&b.at.0));
    assert_eq!(parts.iter().map(|p| p.tag.as_str()).collect::<Vec<_>>(), ["-R2.1", "-R2.2", "-R2.3", ""]);
}

#[test]
fn a_box_caption_can_confirm_an_isolated_short_name_above_it() {
    let mut s = circuit();
    s.0 = s.0.replace("(-", "(");
    for (i, label) in ["A4", "A5"].iter().enumerate() {
        let x = 230.0 + 60.0 * i as f64;
        s.rect((x, 80.0), (50.0, 30.0)).text((x + 5.0, 79.0), label);
        s.text((x + 5.0, 88.0), "A4  Control unit");
        s.line((x + 28.0, 40.0), (x + 28.0, 80.0)).line((x + 28.0, 110.0), (x + 28.0, 140.0));
    }
    s.line((200.0, 40.0), (320.0, 40.0)).line((258.0, 140.0), (320.0, 140.0));
    let src = read(&file(&[s], None), "").unwrap();
    let parts: Vec<_> = src.pages[0].placements.iter().filter(|p| p.at.0 > 220.0).map(|p| p.tag.as_str()).collect();
    assert_eq!(parts, ["-A4", ""]);
}

#[test]
fn one_run_of_equal_width_designations_requires_the_same_pitch_as_the_devices() {
    // Width of R3.1 in the test font at 7 pt.
    for pitch in [2.112 * 7.0 / MM, 10.0] {
        let mut s = circuit();
        s.0 = s.0.replace("(-", "(");
        for i in 0..4 {
            let x = 225.0 + pitch * f64::from(i);
            s.line((x, 40.0), (x, 80.0)).rect((x - 1.0, 80.0), (2.0, 10.0)).line((x, 90.0), (x, 140.0));
        }
        s.line((200.0, 40.0), (260.0, 40.0)).line((225.0, 140.0), (260.0, 140.0));
        s.text((227.0, 86.0), "R3.1R3.2R3.3R3.4");
        let src = read(&file(&[s], None), "").unwrap();
        let tags: Vec<_> = src.pages[0].placements.iter().filter(|p| p.tag.starts_with("-R3.")).collect();
        assert_eq!(tags.len(), if pitch < 6.0 { 4 } else { 0 });
    }
}

/// Where the drawing of `alike` ends and its title block begins.
const BLOCK: f64 = 250.0;

/// What is around the drawing of sheets that are drawn alike.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Form {
    None,
    /// Frames of one rectangle each, or of lines.
    Rects,
    Lines,
    /// With a title block whose lines touch letters, a logo and boxes like terminals.
    Company,
    /// The same without a frame.
    Block,
}

impl Sheet {
    fn form(&mut self, form: Form) -> &mut Self {
        let (outer, inner) = (((5.0, 5.0), (410.0, 287.0)), ((10.0, 10.0), (400.0, 277.0)));
        match form {
            Form::None | Form::Block => {}
            Form::Rects => _ = self.rect(outer.0, outer.1).rect(inner.0, inner.1),
            Form::Lines | Form::Company => _ = self.sides(outer.0, outer.1).sides(inner.0, inner.1),
        }
        if matches!(form, Form::Rects | Form::Lines | Form::Company) {
            for k in 1..10 {
                let x = 10.0 + 40.0 * f64::from(k);
                self.line((x, 5.0), (x, 10.0)).line((x, 287.0), (x, 292.0));
            }
        }
        if matches!(form, Form::Company | Form::Block) {
            self.line((10.0, 262.0), (410.0, 262.0)).line((100.0, 270.0), (410.0, 270.0)).line((100.0, 278.0), (300.0, 278.0));
            for x in [100.0, 180.0, 300.0] {
                self.line((x, 262.0), (x, 287.0));
            }
            if form == Form::Block {
                self.sides((10.0, 262.0), (400.0, 25.0));
            }
            // Boxes and rings in a line, with names like those of devices.
            self.line((300.0, 280.0), (318.0, 280.0)).sides((318.0, 278.0), (4.0, 4.0)).line((322.0, 280.0), (340.0, 280.0)).circle((341.0, 280.0), 1.0, "S").line((342.0, 280.0), (410.0, 280.0));
            self.text((318.0, 277.0), "E1234").text((340.0, 277.5), "X1:4").text((102.0, 268.0), "=A1").text((102.0, 276.0), "+S1");
            // A logo and letters drawn as lines at the lines of the block.
            self.line((20.0, 262.0), (26.0, 275.0)).line((26.0, 275.0), (32.0, 262.0)).line((32.0, 262.0), (32.0, 276.0)).circle((45.0, 268.0), 6.0, "S").line((51.0, 268.0), (100.0, 268.0));
        }
        self
    }
}

/// Sheets that differ in the names of the devices and in the references only. `rails`: their potentials run from one side of
/// the sheet to the other one without arrows.
fn alike(pages: usize, form: Form, rails: bool) -> Vec<Sheet> {
    (1..=pages).map(|k| {
        let mut s = Sheet::default();
        s.form(form);
        for x in [80.0, 140.0] {
            s.coil(x, 120.0, &format!("{k}K{x}/D"), 40.0).dot((x, 40.0));
        }
        s.coil(260.0, 120.0, &format!("{k}K3/D"), 70.0).dot((260.0, 70.0));
        // A contact between the potential and the signal.
        s.line((200.0, 40.0), (200.0, 51.8)).line((200.0, 55.3), (200.0, 70.0)).line((200.0, 55.3), (197.6, 51.2)).dot((200.0, 40.0)).dot((200.0, 70.0));
        s.text((182.0, 55.0), &format!("{k}S3/B")).text((200.5, 50.5), "13").text((200.5, 59.0), "14");
        for (y, name, row) in [(40.0, "+24", 'A'), (70.0, "S1", 'B'), (RAIL, "0V", 'E')] {
            if rails && name != "S1" {
                s.line((10.0, y), (410.0, y)).text((12.0, y - 1.0), name);
                continue;
            }
            s.line((25.0, y), (395.0, y)).goes_on((395.0, y), name, &format!("{}.0/{row}", k + 1)).goes_on((25.0, y), name, &format!("{}.9/{row}", k - 1));
        }
        s
    }).collect()
}

/// The wires of each page in the drawing and in the title block, and the placements in the drawing.
fn counted(src: &Source) -> Vec<(usize, usize, usize)> {
    src.pages.iter().map(|p| {
        let below = p.wires.iter().filter(|w| w.points.iter().all(|q| q.1 > BLOCK)).count();
        (p.wires.len() - below, below, p.placements.iter().filter(|p| p.at.1 < BLOCK).count())
    }).collect()
}

#[test]
fn sheets_drawn_alike_keep_their_conductors_and_leave_their_form() {
    for rails in [false, true] {
        // Too few sheets to tell what repeats.
        let want = counted(&read(&file(&alike(3, Form::None, rails), None), "").unwrap())[1];
        assert!(want.0 >= 14, "{want:?}");
        for form in [Form::None, Form::Rects, Form::Lines, Form::Company, Form::Block] {
            for pages in [5, 10, 40] {
                let src = read(&file(&alike(pages, form, rails), None), "").unwrap();
                let got = counted(&src);
                assert!(got.iter().all(|p| *p == (want.0, 0, want.2)), "{form:?}, {pages} sheets, rails {rails}: {want:?} {got:?}");
                assert!(!src.losses.iter().any(|l| l.text.starts_with("wire drawn only, as it is at the same place")));
            }
        }
    }
}

/// A list with boxes on each sheet beside a circuit that differs.
#[test]
fn a_table_on_each_page_has_no_conductors() {
    let sheets = |table: bool| -> Vec<Sheet> {
        (0..10).map(|k| {
            let (mut s, x) = (Sheet::default(), 20.0 + 9.0 * f64::from(k));
            s.coil(x + 20.0, 120.0, &format!("{k}K1/D"), 40.0).coil(x + 70.0, 120.0, &format!("{k}K2/D"), 40.0).dot((x + 20.0, 40.0)).dot((x + 70.0, 40.0));
            s.line((x, 40.0), (x + 90.0, 40.0)).line((x, RAIL), (x + 90.0, RAIL));
            if table {
                for row in 0..6 {
                    let y = 60.0 + 8.0 * f64::from(row);
                    s.line((250.0, y), (380.0, y));
                    if row < 5 {
                        s.sides((268.0, y + 2.0), (4.0, 4.0)).text((255.0, y + 6.0), &format!("K{row}")).text((290.0, y + 6.0), "Contactor");
                    }
                }
                for x in [250.0, 285.0, 380.0] {
                    s.line((x, 60.0), (x, 100.0));
                }
            }
            s
        }).collect()
    };
    let wires = |table| read(&file(&sheets(table), None), "").unwrap().pages.iter().map(|p| p.wires.len()).collect::<Vec<_>>();
    let plain = wires(false);
    assert!(plain.iter().all(|n| *n > 5));
    assert_eq!(wires(true), plain);
}

/// Boxes without a name joined by lines on each sheet: nothing tells that they are a circuit.
#[test]
fn lines_left_out_as_they_repeat_are_told() {
    let sheets: Vec<Sheet> = (0..10).map(|k| {
        let x = 20.0 + 9.0 * f64::from(k);
        let mut s = Sheet::default();
        s.coil(x + 20.0, 120.0, &format!("{k}K1/D"), 40.0).coil(x + 70.0, 120.0, &format!("{k}K2/D"), 40.0).dot((x + 20.0, 40.0)).dot((x + 70.0, 40.0));
        s.line((x, 40.0), (x + 90.0, 40.0)).line((x, RAIL), (x + 90.0, RAIL));
        s.sides((260.0, 80.0), (10.0, 5.0)).line((270.0, 82.5), (300.0, 82.5)).sides((300.0, 80.0), (10.0, 5.0));
        s
    }).collect();
    let src = read(&file(&sheets, None), "").unwrap();
    let told = src.losses.iter().filter(|l| l.text.starts_with("wire drawn only, as it is at the same place")).map(|l| (l.count, l.place.as_str())).collect::<Vec<_>>();
    assert_eq!(told.len(), 10, "{told:?}");
    assert!(told.iter().all(|t| t.0 == 1));
}

/// The same sheet again and again, on which nothing tells what the boxes are.
#[test]
fn a_sheet_left_out_as_it_repeats_is_told() {
    let sheets: Vec<Sheet> = (0..10).map(|_| {
        let mut s = Sheet::default();
        for k in 0..4 {
            let y = 60.0 + 20.0 * f64::from(k);
            s.sides((60.0, y), (10.0, 5.0)).line((70.0, y + 2.5), (200.0, y + 2.5)).sides((200.0, y), (10.0, 5.0));
        }
        s
    }).collect();
    let src = read(&file(&sheets, None), "").unwrap();
    assert!(src.pages.iter().all(|p| p.wires.is_empty()));
    let told = src.losses.iter().filter(|l| l.text.starts_with("wire drawn only, as it is at the same place")).map(|l| l.count).collect::<Vec<_>>();
    assert_eq!(told, [4; 10]);
}

/// Coils between two rails, the boxes in a pen of `width` and as one path or as four lines. `arrows`: the rails go on at
/// other sheets; else they end at the first and the last coil.
fn coils(k: usize, one: bool, width: f64, arrows: bool) -> Sheet {
    let mut s = Sheet::default();
    for i in 0..5 {
        let x = 80.0 + 40.0 * f64::from(i) + k as f64;
        s.0 += &format!("{width} w\n");
        if one {
            let p = |x: f64, y: f64| format!("{:.4} {:.4}", x * MM, (HEIGHT - y) * MM);
            s.0 += &format!("{} m {} l {} l {} l {} l S\n", p(x - 5.0, 117.5), p(x + 5.0, 117.5), p(x + 5.0, 122.5), p(x - 5.0, 122.5), p(x - 5.0, 117.5));
        } else {
            s.sides((x - 5.0, 117.5), (10.0, 5.0));
        }
        s.0 += "0.7 w\n";
        s.line((x, 40.0), (x, 117.5)).line((x, 122.5), (x, RAIL));
        if arrows || (1..4).contains(&i) {
            s.dot((x, 40.0)).dot((x, RAIL));
        }
        s.text((x - 18.0, 121.0), &format!("{k}K{}/D", i + 1)).text((x + 0.5, 116.8), "A1").text((x + 0.5, 124.8), "A2");
    }
    for (y, name, row) in [(40.0, "+24", 'A'), (RAIL, "0V", 'E')] {
        if arrows {
            s.line((25.0, y), (395.0, y)).goes_on((395.0, y), name, &format!("{}.0/{row}", k + 1)).goes_on((25.0, y), name, &format!("{}.9/{row}", k - 1));
        } else {
            s.line((80.0 + k as f64, y), (240.0 + k as f64, y)).text((82.0 + k as f64, y - 1.0), name);
        }
    }
    s
}

#[test]
fn symbols_in_a_wider_pen_do_not_hide_the_conductors() {
    for (one, arrows) in [(false, false), (false, true), (true, false), (true, true)] {
        for pages in [1, 3, 10] {
            let of = |width: f64| {
                let sheets: Vec<Sheet> = (1..=pages).map(|k| coils(k, one, width, arrows)).collect();
                read(&file(&sheets, None), "").unwrap().pages.iter().map(|p| (p.wires.len(), p.placements.len())).collect::<Vec<_>>()
            };
            let want = of(0.7);
            assert!(want.iter().all(|p| p.0 >= 14 && p.1 >= 5), "{want:?}");
            for width in [0.8, 1.4, 2.0] {
                assert_eq!(of(width), want, "one path {one}, arrows {arrows}, {pages} sheets, {width}");
            }
        }
    }
}

/// Which of these places are on a conductor, on a sheet with a frame of either kind.
fn on_conductors(places: &[crate::page::Point], draw: &dyn Fn(&mut Sheet)) -> [usize; 2] {
    [true, false].map(|whole| {
        let mut s = Sheet::default();
        if whole {
            s.rect((10.0, 10.0), (400.0, 277.0));
        } else {
            s.sides((10.0, 10.0), (400.0, 277.0));
        }
        draw(&mut s);
        let doc = crate::document::read(&file(&[s], None)).unwrap();
        let d = crate::symbols::recognise(&doc.pages[0]);
        places.iter().filter(|p| d.wiring.wires.iter().any(|w| !w.graphic && crate::labels::from_line(**p, w.a, w.b) < 0.1)).count()
    })
}

#[test]
fn six_equal_boxes_of_a_supply_keep_their_conductors() {
    for boxes in [true, false] {
        let y = |k: usize| [197.0, 213.0, 221.0][k % 3];
        let x = |k: usize| 44.0 + 32.0 * k as f64;
        let places: Vec<crate::page::Point> = (0..6).map(|k| [x(k), 180.0]).chain((0..3).map(|k| [300.0, y(k)])).collect();
        let found = on_conductors(&places, &|s| {
            for k in 0..6 {
                if boxes {
                    s.rect((x(k) - 16.0, 143.0), (32.0, 28.0));
                } else {
                    s.sides((x(k) - 16.0, 143.0), (32.0, 28.0));
                }
                s.line((x(k) - 16.0, 150.0), (x(k) + 16.0, 150.0)).circle((x(k), 170.0), 1.0, "S").text((x(k) + 2.0, 168.0), &format!("{}", k + 1));
                s.line((x(k), 171.0), (x(k), y(k)));
            }
            for k in 0..3 {
                s.line((x(k), y(k)), (x(k + 3), y(k))).line((x(k + 3), y(k)), (380.0, y(k))).goes_on((383.0, y(k)), &format!("L{}", k + 1), "/5.1");
            }
        });
        assert_eq!(found, [9; 2], "{boxes}");
    }
}

#[test]
fn a_conductor_drawn_on_along_the_side_of_a_device_joins_no_others() {
    // Three poles in a box, the conductor of the first one goes on in one stroke over its side to `to`.
    let nets = |to: f64, body: &str, outline: &str, line: &str| {
        let mut s = circuit();
        s.0 += outline;
        match body {
            "single lines" => s.sides((240.0, 60.0), (10.0, 24.0)),
            "cells" => s.rect((240.0, 60.0), (10.0, 8.0)).rect((240.0, 68.0), (10.0, 8.0)).rect((240.0, 76.0), (10.0, 8.0)).line((240.0, 68.0), (240.0, 76.0)).line((240.0, 76.0), (240.0, 84.0)),
            _ => s.rect((240.0, 60.0), (10.0, 24.0)),
        };
        s.0 += "[] 0 d\n";
        s.line((240.0, 68.0), (250.0, 68.0)).line((240.0, 76.0), (250.0, 76.0)).text((241.0, 57.0), "-Q7");
        for (k, y) in [64.0, 72.0, 80.0].into_iter().enumerate() {
            let (left, right) = (220.0 - 4.0 * k as f64, 270.0 + 4.0 * k as f64);
            s.line((243.0, y + 2.0), (247.0, y - 2.0)).line((left, y), (left, 110.0)).line((250.0, y), (right, y)).line((right, y), (right, 110.0));
            if k > 0 {
                s.line((left, y), (240.0, y));
            }
        }
        s.0 += line;
        s.0 += &format!("{:.4} {:.4} m {:.4} {:.4} l {:.4} {:.4} l S\n", 220.0 * MM, (HEIGHT - 64.0) * MM, 240.0 * MM, (HEIGHT - 64.0) * MM, 240.0 * MM, (HEIGHT - to) * MM);
        let doc = crate::document::read(&file(&[s], None)).unwrap();
        let w = crate::symbols::recognise(&doc.pages[0]).wiring;
        let net = |y: f64| (0..w.wires.len()).find(|k| crate::labels::from_line([235.0, y], w.wires[*k].a, w.wires[*k].b) < 0.1).map(|k| w.net_of[k]);
        let found: Vec<Option<usize>> = [64.0, 72.0, 80.0].into_iter().map(net).collect();
        assert!(found.iter().all(Option::is_some), "{to} {body} {found:?}");
        found.iter().collect::<std::collections::BTreeSet<_>>().len()
    };
    for body in ["one stroke", "single lines"] {
        assert_eq!(nets(80.4, body, "", ""), 3, "{body}");
    }
    // Each cell of a strip may have a line of its own there.
    assert_eq!(nets(68.0, "cells", "", ""), 3);
    // One that goes on past the device is a conductor they end at.
    assert_eq!(nets(110.0, "one stroke", "", ""), 1);
    // So is one that is seen on the outline: a solid one on dashes, or one of another colour.
    assert_eq!(nets(80.4, "one stroke", "[3 2] 0 d\n", ""), 1);
    assert_eq!(nets(80.4, "one stroke", "", "1 0 0 RG\n"), 1);
}

#[test]
fn conductors_at_the_stroke_that_closes_the_outline_of_a_device_stay_apart() {
    // A device with a round corner and a foot. The lower edge of the foot is a stroke of its own that begins at `left`.
    let nets = |left: f64, dot: bool| {
        let mut s = circuit();
        let at = |(x, y): (f64, f64)| format!("{:.4} {:.4} ", x * MM, (HEIGHT - y) * MM);
        let run = |points: &[(f64, f64)]| points.iter().map(|p| at(*p) + "l ").collect::<String>();
        s.0 += &(at((252.0, 84.0)) + "m " + &run(&[(254.0, 84.0), (254.0, 80.0), (260.0, 80.0), (260.0, 62.0)]));
        s.0 += &(at((260.0, 60.9)) + &at((259.1, 60.0)) + &at((258.0, 60.0)) + "c " + &run(&[(230.0, 60.0), (230.0, 80.0), (236.0, 80.0), (236.0, 83.0)]) + "S\n");
        s.line((233.0, 62.0), (238.0, 67.0)).text((242.0, 66.0), "-A7");
        s.0 += &(at((left, 83.0)) + "m " + &run(&[(left, 84.0), (252.0, 84.0)]) + "S\n");
        for (k, x) in [240.0, 246.0, 250.0].into_iter().enumerate() {
            let y = 100.0 + 4.0 * k as f64;
            s.line((x, 84.0), (x, y)).line((x, y), (290.0, y));
        }
        if dot {
            s.dot((246.0, 84.0));
        }
        let doc = crate::document::read(&file(&[s], None)).unwrap();
        let w = crate::symbols::recognise(&doc.pages[0]).wiring;
        let net = |x: f64| (0..w.wires.len()).find(|k| crate::labels::from_line([x, 90.0], w.wires[*k].a, w.wires[*k].b) < 0.1).map(|k| w.net_of[k]);
        let found: Vec<Option<usize>> = [240.0, 246.0, 250.0].into_iter().map(net).collect();
        assert!(found.iter().all(Option::is_some), "{left} {found:?}");
        found.iter().collect::<std::collections::BTreeSet<_>>().len()
    };
    assert_eq!(nets(236.0, false), 3);
    // One that leads on past the foot, ends before its corner or has a dot is a conductor.
    assert_eq!(nets(226.0, false), 1);
    assert_eq!(nets(239.5, false), 1);
    assert_eq!(nets(236.0, true), 1);
}

#[test]
fn a_box_drawn_row_after_row_does_not_join_its_conductors() {
    // The first and the last row are strokes round a corner, those between have a stroke at each side; or the last row
    // has the closed box of another device below it. `more` is drawn on top.
    let rows = [62.4, 67.2, 72.0, 76.8];
    let nets = |tag: &str, closed: bool, more: &dyn Fn(&mut Sheet)| -> (usize, usize) {
        let mut s = circuit();
        let run = |s: &mut Sheet, points: &[(f64, f64)]| {
            for (k, (x, y)) in points.iter().enumerate() {
                s.0 += &format!("{:.4} {:.4} {} ", x * MM, (HEIGHT - y) * MM, if k == 0 { "m" } else { "l" });
            }
            s.0 += "S\n";
        };
        run(&mut s, &[(244.4, 64.8), (244.4, 60.0), (230.0, 60.0), (230.0, 64.8)]);
        for y in [64.8, 69.6] {
            run(&mut s, &[(244.4, y), (244.4, y + 4.8)]);
            run(&mut s, &[(230.0, y), (230.0, y + 4.8)]);
        }
        if closed {
            s.rect((230.0, 74.4), (14.4, 4.8)).text((232.0, 77.5), "-F8");
        } else {
            run(&mut s, &[(244.4, 74.4), (244.4, 79.2), (230.0, 79.2), (230.0, 74.4)]);
        }
        s.text((232.0, 70.5), tag);
        for y in rows {
            s.line((245.4, y), (244.4, y));
        }
        for y in rows {
            s.line((245.4, y), (290.0, y));
        }
        more(&mut s);
        let doc = crate::document::read(&file(&[s], None)).unwrap();
        let found = crate::symbols::recognise(&doc.pages[0]);
        let loops = found.findings.iter().filter(|f| f.text.contains("loop")).count();
        let w = found.wiring;
        let net = |y: f64| (0..w.wires.len()).find(|k| crate::labels::from_line([270.0, y], w.wires[*k].a, w.wires[*k].b) < 0.1).map(|k| w.net_of[k]);
        let found: Vec<Option<usize>> = rows.into_iter().map(net).collect();
        assert!(found.iter().all(Option::is_some), "{found:?}");
        (found.iter().collect::<std::collections::BTreeSet<_>>().len(), loops)
    };
    // With the names of the connections inside it is a device, without them it may be a loop.
    let named = |s: &mut Sheet| {
        for (k, y) in rows.into_iter().enumerate() {
            s.text((241.5, y + 1.0), &(k + 1).to_string());
        }
    };
    for closed in [false, true] {
        assert_eq!(nets("-K7", closed, &named), (4, 0));
    }
    assert_eq!(nets("-K7", false, &|_| ()), (4, 1));
    // Nothing is named in it, a dot, a conductor on from a corner, and one that leads in: these are conductors.
    let joined = nets("", false, &|_| ()).0;
    assert!(joined < 4);
    for more in [&(|s: &mut Sheet| { s.dot((244.4, 62.4)); }) as &dyn Fn(&mut Sheet), &|s| { s.line((230.0, 60.0), (210.0, 60.0)); }, &|s| { s.line((215.0, 62.0), (238.0, 62.0)); }] {
        assert!(nets("-K7", false, more).0 < 4);
    }
}

#[test]
fn sensors_one_above_the_other_keep_their_leads() {
    let at = |n: usize, k: usize| (150.0 + 60.0 * n as f64, 60.0 + 20.0 * k as f64);
    let all = || (0..3).flat_map(move |n| (0..5).map(move |k| at(n, k)));
    let places: Vec<crate::page::Point> = all().map(|(x, y)| [x - 10.0, y + 10.0]).collect();
    let found = on_conductors(&places, &|s| {
        for (k, (x, y)) in all().enumerate() {
            s.sides((x, y), (10.0, 20.0)).line((x, y + 5.0), (x + 10.0, y + 5.0)).line((x + 2.0, y + 18.0), (x + 8.0, y + 8.0)).text((x + 11.0, y + 8.0), &format!("-B{}", k + 1));
            s.line((x - 20.0, y + 10.0), (x, y + 10.0));
        }
        for n in 0..3 {
            let x = at(n, 0).0 - 20.0;
            s.line((x, 70.0), (x, 150.0)).line((x - 15.0, 110.0), (x, 110.0)).device(x - 15.0, 105.0, &format!("-F{}", n + 1), ["1", "2"]);
        }
    });
    assert_eq!(found, [15; 2]);
}

#[test]
fn a_strip_of_equal_boxes_keeps_the_conductors_at_both_sides() {
    let y = |k: usize| 64.0 + 8.0 * k as f64;
    let places: Vec<crate::page::Point> = (0..10).flat_map(|k| [[190.0, y(k)], [230.0, y(k)]]).collect();
    let found = on_conductors(&places, &|s| {
        s.text((200.0, 57.0), "-X1");
        for k in 0..10 {
            s.sides((200.0, y(k) - 4.0), (20.0, 8.0)).text((208.0, y(k) + 1.0), &format!("{}", k + 1));
            s.line((170.0, y(k)), (200.0, y(k))).line((220.0, y(k)), (250.0, y(k)));
        }
        // All terminals of each side on one potential.
        for (x, out, tag) in [(170.0, 155.0, "-F1"), (250.0, 265.0, "-F2")] {
            s.line((x, y(0)), (x, y(9))).line((x, 100.0), (out, 100.0)).device(out, 95.0, tag, ["1", "2"]);
        }
    });
    assert_eq!(found, [20; 2]);
}

#[test]
fn a_short_jumper_joins_two_terminals_however_far_apart_they_are_drawn() {
    for shape in ["ring", "rectangle", "lines"] {
        for (gap, between, jumper) in [(2.0, 0, true), (3.0, 0, true), (3.0, 40, true), (5.0, 0, true), (3.0, 0, false)] {
            let mut s = framed(true, (20.0, 230.0));
            s.text((285.0, 121.0), "-X5");
            for (k, x) in [300.0, 302.0 + gap].into_iter().enumerate() {
                match shape {
                    "ring" => s.circle((x, 120.0), 1.0, "S"),
                    "rectangle" => s.rect((x - 1.0, 119.0), (2.0, 2.0)),
                    _ => s.sides((x - 1.0, 119.0), (2.0, 2.0)),
                };
                // Each with a conductor to a coil of its own, and other things before the next one.
                let (y, out) = (140.0 + 4.0 * k as f64, 300.0 + 25.0 * k as f64);
                s.text((x - 0.5, 117.5), &format!("{}", k + 1)).line((x, 121.0), (x, y)).line((x, y), (out, y)).line((out, y), (out, 165.0)).device(out, 170.0, &format!("-K{}", k + 7), ["A1", "A2"]);
                for j in 0..between {
                    let at = (20.0 + 3.0 * j as f64, 210.0 + 5.0 * k as f64);
                    s.line(at, (at.0 + 1.0, at.1 + 1.0));
                }
            }
            if jumper {
                s.line((301.0, 120.0), (301.0 + gap, 120.0));
            }
            let prj = asked(&[s]).0;
            let on = |tag: &str| Netlist::build(&prj, true).nets.iter().position(|n| n.pins.iter().any(|p| prj.pages[p.page].symbols[p.sym].tag == tag)).unwrap();
            assert_eq!(on("-K7") == on("-K8"), jumper, "{shape} {gap} {between}");
        }
    }
}

#[test]
fn terminals_that_jumpers_join_to_a_strip_are_one_potential_without_its_name() {
    // One below the other, with the name at the first one only; then the same squares as those of a relay, and two apart.
    for shape in ["ring", "rectangle", "lines"] {
        for (tag, gap, all) in [("-X5", 3.0, true), ("-X5", 5.0, true), ("-K5", 3.0, false)] {
            let mut s = framed(true, (20.0, 230.0));
            let y = |k: usize| 100.0 + (2.0 + gap) * k as f64;
            s.text((288.0, 101.0), tag);
            for k in 0..4 {
                match shape {
                    "ring" => s.circle((300.0, y(k)), 1.0, "S"),
                    "rectangle" => s.rect((299.0, y(k) - 1.0), (2.0, 2.0)),
                    _ => s.sides((299.0, y(k) - 1.0), (2.0, 2.0)),
                };
                let out = 395.0 - 25.0 * k as f64;
                s.text((296.0, y(k) + 1.0), &format!("{}", k + 1)).line((301.0, y(k)), (out, y(k))).line((out, y(k)), (out, 165.0)).device(out, 170.0, &format!("-K{}", k + 6), ["A1", "A2"]);
            }
            // No jumper between the last two.
            for k in 0..2 {
                s.line((300.0, y(k) + 1.0), (300.0, y(k + 1) - 1.0));
            }
            let prj = asked(&[s]).0;
            let nets = Netlist::build(&prj, true).nets;
            let on = |tag: &str| nets.iter().position(|n| n.pins.iter().any(|p| prj.pages[p.page].symbols[p.sym].tag == tag)).unwrap();
            assert_eq!(on("-K6") == on("-K8") && on("-K7") == on("-K8"), all, "{shape} {tag} {gap}");
            assert_ne!(on("-K8"), on("-K9"), "{shape} {tag} {gap}");
        }
    }
}

#[test]
fn a_gap_is_passed_over_only_where_a_conductor_leads_through_it() {
    // Four conductors with a gap in one row, and what stands in the gaps; three true crossings elsewhere on the sheet.
    for (what, whole) in [("conductor", true), ("bar", false), ("long bar", false), ("line", false)] {
        for jumps in [false, true] {
            let mut s = framed(true, (20.0, 230.0));
            let gapped = |s: &mut Sheet, x: f64, y: f64, above: &str, below: &str| {
                s.device(x, y - 30.0, above, ["1", "2"]).device(x, y + 30.0, below, ["1", "2"]).line((x, y - 25.0), (x, y - 1.0)).line((x, y + 1.0), (x, y + 25.0));
            };
            for k in 0..4 {
                let x = 270.0 + 30.0 * k as f64;
                gapped(&mut s, x, 100.0, &format!("-Q{k}"), &format!("-R{k}"));
                match what {
                    "bar" => s.line((x - 1.5, 100.0), (x + 1.5, 100.0)),
                    "long bar" => s.line((x - 6.0, 100.0), (x + 6.0, 100.0)),
                    _ => &mut s,
                };
            }
            if what == "conductor" || what == "line" {
                s.line((255.0, 100.0), (390.0, 100.0));
            }
            if what == "conductor" {
                s.line((255.0, 100.0), (255.0, 185.0)).device(255.0, 190.0, "-S1", ["1", "2"]).line((390.0, 100.0), (390.0, 185.0)).device(390.0, 190.0, "-S2", ["1", "2"]);
            }
            if jumps {
                for k in 0..3 {
                    gapped(&mut s, 60.0 + 30.0 * k as f64, 220.0, &format!("-T{k}"), &format!("-U{k}"));
                }
                s.line((35.0, 220.0), (150.0, 220.0)).line((35.0, 220.0), (35.0, 245.0)).line((150.0, 220.0), (150.0, 245.0)).device(35.0, 250.0, "-V1", ["1", "2"]).device(150.0, 250.0, "-V2", ["1", "2"]);
            }
            let nets = nets(&read(&file(&[s], None), "").unwrap());
            let joined = |a: &str, b: &str, k: usize| nets.contains(&vec![format!("{a}{k}:2"), format!("{b}{k}:1")]);
            assert!((0..4).all(|k| joined("-Q", "-R", k) == whole), "{what} {jumps} {nets:?}");
            assert!((0..3).all(|k| joined("-T", "-U", k) == jumps), "{what} {jumps} {nets:?}");
        }
    }
}

/// Quarter circles of this radius, each with a line from its middle to one end: doors, or switches with the arc of their way.
fn swings(s: &mut Sheet, at: &[(f64, f64)], r: f64) {
    for &(x, y) in at {
        let (p, k) = (|a: f64, b: f64| format!("{:.4} {:.4} ", (x + a) * MM, (HEIGHT - y - b) * MM), 0.5523 * r);
        s.0 += &format!("{}m {}{}{}c S\n", p(0.0, -r), p(k, -r), p(r, -k), p(r, 0.0));
        s.line((x, y), (x, y - r));
    }
}

#[test]
fn a_circuit_with_coils_stays_one_whatever_its_title_says_and_beside_the_arcs_of_switches() {
    let circuit = |s: Sheet| {
        let src = read(&file(&[s], None), "").unwrap();
        src.pages[0].kind == "Schematic" && !src.pages[0].wires.is_empty()
    };
    for title in ["", "Montageplatte", "Montageplatte Heizung", "Mounting plate supply"] {
        for radius in [0.0, 4.0, 8.0] {
            let mut s = framed(true, (20.0, 230.0));
            // Conductors of a cable beside the coils.
            for (k, x) in [290.0, 310.0, 330.0].into_iter().enumerate() {
                s.device(x, 80.0, &format!("-Q{k}"), ["1", "2"]).device(x, 140.0, &format!("-R{k}"), ["1", "2"]).line((x, 85.0), (x, 135.0));
            }
            s.text((250.0, 275.0), title);
            if radius > 0.0 {
                swings(&mut s, &[(200.0, 190.0), (225.0, 190.0)], radius);
            }
            assert!(circuit(s), "{title} {radius}");
        }
    }
    // A floor plan with lines from its lamps to the switches, and a plate with the outlines of its devices.
    for radius in [8.0, 16.0] {
        let mut s = Sheet::default();
        s.rect((10.0, 10.0), (400.0, 277.0)).sides((40.0, 40.0), (300.0, 200.0)).line((140.0, 40.0), (140.0, 240.0)).line((240.0, 40.0), (240.0, 240.0));
        swings(&mut s, &[(60.0, 240.0), (140.0, 120.0), (240.0, 120.0)], radius);
        for (k, x) in [70.0, 170.0, 270.0].into_iter().enumerate() {
            s.circle((x, 80.0), 3.0, "S").text((x + 4.0, 78.0), &format!("E{}", k + 1)).line((x + 3.0, 80.0), (x + 40.0, 80.0)).line((x + 40.0, 80.0), (x + 40.0, 180.0)).circle((x + 40.0, 182.0), 2.0, "S");
        }
        assert!(!circuit(s), "{radius}");
    }
    let mut s = Sheet::default();
    s.rect((10.0, 10.0), (400.0, 277.0)).sides((60.0, 40.0), (280.0, 200.0)).text((250.0, 275.0), "Montageplatte");
    for (row, y) in [60.0, 120.0, 180.0].into_iter().enumerate() {
        s.line((70.0, y + 12.0), (330.0, y + 12.0));
        for k in 0..8 {
            let x = 75.0 + 30.0 * k as f64;
            s.rect((x, y), (22.0, 30.0)).text((x + 4.0, y + 8.0), &format!("-K{}{k}", row + 1));
        }
    }
    assert!(!circuit(s));
}

#[test]
fn a_rail_of_rings_drawn_in_pieces_is_one_potential_only_where_lines_join_them() {
    let (r, step, y) = (0.53, 2.84, 100.0);
    let x = |k: usize| 271.0 + step * k as f64;
    // The potentials of the six devices at the rail: a line missing in the middle, all of them, lines over whole pieces too.
    let rail = |n: usize, piece: usize, joined: &dyn Fn(usize) -> bool, whole: bool| {
        let mut s = framed(true, (20.0, 230.0));
        s.text((245.0, 102.3), "-X7");
        for from in (0..n).step_by(piece) {
            // As a printer writes it: the rings of a piece, what leads down from them, the lines to the next ring.
            let to = (from + piece).min(n);
            for k in from..to {
                s.circle((x(k), y), r, "S");
            }
            for k in from..to {
                s.line((x(k), y + r), (x(k), y + 1.44)).line((x(k), y + 1.44), (x(k), y + 15.0));
            }
            for k in (from..to).filter(|k| k + 1 < n && joined(*k)) {
                s.line((x(k) + r, y), (x(k + 1) - r, y));
            }
            if whole {
                s.line((x(from) + r, y), (x(to - 1) - r, y));
            }
        }
        for (j, k) in [0, 5, 11, n / 2 + 2, n - 4, n - 1].into_iter().enumerate() {
            let (level, out) = (118.0 + 3.0 * j as f64, 262.0 + 24.0 * j as f64);
            s.line((x(k), y + 15.0), (x(k), level)).line((x(k), level), (out, level)).line((out, level), (out, 165.0)).device(out, 170.0, &format!("-R{}", j + 1), ["1", "2"]);
        }
        let prj = openecraft_import::output::project(&read(&file(&[s], None), "").unwrap()).unwrap().0;
        let pins = |n: &openecraft_core::netlist::Net| n.pins.iter().map(|p| (&prj.pages[p.page].symbols[p.sym], p.pin)).filter(|p| p.0.tag.starts_with("-R") && p.1 == 0).map(|p| p.0.tag[2..].to_string()).collect::<String>();
        let mut all: Vec<String> = Netlist::build(&prj, true).nets.iter().map(pins).filter(|p| !p.is_empty()).collect();
        all.sort();
        all
    };
    for (n, piece) in [(24, 8), (32, 4), (32, 8)] {
        for whole in [false, true] {
            assert_eq!(rail(n, piece, &|_| true, whole), ["123456"], "{n} {piece} {whole}");
        }
        assert_eq!(rail(n, piece, &|k| k != n / 2 - 1, false), ["123", "456"], "{n} {piece}");
        assert_eq!(rail(n, piece, &|_| false, false).len(), 6, "{n} {piece}");
    }
}

#[test]
fn a_dashed_line_over_a_strip_joins_nothing_but_one_with_terminals_on_it_is_a_conductor() {
    let (r, y) = (0.53, 100.0);
    let x = |k: usize| 271.0 + 12.0 * k as f64;
    let joined = |s: Sheet| {
        let all = nets(&read(&file(&[s], None), "").unwrap());
        all.iter().filter(|n| n.iter().filter(|p| p.starts_with("-R") || p.starts_with("-Q")).count() > 1).count()
    };
    // From the rim of the first to that of the last, and on past it.
    for to in [x(5) - r, x(5) + 4.0] {
        for both in [false, true] {
            for late in [false, true] {
                let mut s = framed(true, (20.0, 230.0));
                s.text((245.0, 102.3), "-X7");
                let over = |s: &mut Sheet| {
                    s.0 += "[4 2] 0 d\n";
                    s.line((x(0) + r, y), (to, y));
                    s.0 += "[] 0 d\n";
                };
                // A spare one that nothing leads to.
                s.circle((x(2) + 6.0, y), r, "S");
                if !late {
                    over(&mut s);
                }
                for k in 0..6 {
                    s.circle((x(k), y), r, "S").line((x(k), y + r), (x(k), 125.0)).device(x(k), 130.0, &format!("-R{k}"), ["1", "2"]);
                    if both {
                        s.line((x(k), y - r), (x(k), 80.0));
                    }
                }
                if late {
                    over(&mut s);
                }
                assert_eq!(joined(s), 0, "{to} {both} {late}");
            }
        }
    }
    let dashed = |s: &mut Sheet, lines: &[[(f64, f64); 2]]| {
        s.0 += "[4 2] 0 d\n";
        for [a, b] in lines {
            s.line(*a, *b);
        }
        s.0 += "[] 0 d\n";
    };
    // A dashed conductor between two devices with two terminals on it.
    let mut s = framed(true, (20.0, 230.0));
    s.device(300.0, 60.0, "-Q1", ["1", "2"]).device(300.0, 150.0, "-R1", ["1", "2"]).circle((300.0, 90.0), r, "S").circle((300.0, 110.0), r, "S");
    dashed(&mut s, &[[(300.0, 65.0), (300.0, 145.0)]]);
    assert_eq!(joined(s), 1);
    // Dashed conductors from terminal to terminal, two of them in one line.
    let mut s = framed(true, (20.0, 230.0));
    for k in 0..3 {
        let x = 290.0 + 30.0 * k as f64;
        s.circle((x, y), r, "S").line((x, y + r), (x, 125.0)).text((x - 9.0, y - 2.0), &format!("-X1:{}", k + 1)).device(x, 130.0, &format!("-R{k}"), ["1", "2"]);
    }
    dashed(&mut s, &[[(290.0 + r, y), (320.0 - r, y)], [(320.0 + r, y), (350.0 - r, y)]]);
    let all = nets(&read(&file(&[s], None), "").unwrap());
    assert!(all.iter().any(|n| (0..3).all(|k| n.contains(&format!("-R{k}:1")))), "{all:?}");
    // One across the leads of terminals, and a screen around two conductors.
    let mut s = framed(true, (20.0, 230.0));
    for k in 0..3 {
        let x = 290.0 + 30.0 * k as f64;
        s.circle((x, y), r, "S").line((x, y + r), (x, 125.0)).device(x, 130.0, &format!("-R{k}"), ["1", "2"]);
    }
    s.device(265.0, 130.0, "-Q1", ["1", "2"]).device(375.0, 130.0, "-Q2", ["1", "2"]).line((265.0, 110.0), (265.0, 125.0)).line((375.0, 110.0), (375.0, 125.0));
    dashed(&mut s, &[[(265.0, 110.0), (375.0, 110.0)]]);
    let all = nets(&read(&file(&[s], None), "").unwrap());
    assert!(all.contains(&vec!["-Q1:1".to_string(), "-Q2:1".to_string()]), "{all:?}");
    let mut s = framed(true, (20.0, 230.0));
    for (k, x) in [300.0, 320.0].into_iter().enumerate() {
        s.device(x, 60.0, &format!("-Q{k}"), ["1", "2"]).device(x, 150.0, &format!("-R{k}"), ["1", "2"]).line((x, 65.0), (x, 145.0));
    }
    dashed(&mut s, &[[(294.0, 80.0), (326.0, 80.0)], [(326.0, 80.0), (326.0, 130.0)], [(326.0, 130.0), (294.0, 130.0)], [(294.0, 130.0), (294.0, 80.0)]]);
    assert_eq!(joined(s), 2);
}

/// A semicircle made of two quarter-circle curves.
fn half(s: &mut Sheet, c: (f64, f64), r: f64, vertical: bool) {
    let point = |x: f64, y: f64| {
        let (x, y) = if vertical { (y, x) } else { (x, y) };
        format!("{:.4} {:.4}", (c.0 + r * x) * MM, (HEIGHT - c.1 - r * y) * MM)
    };
    let k = 0.5523;
    s.0 += &format!("{} m {} {} {} c {} {} {} c S\n", point(-1.0, 0.0), point(-1.0, k), point(-k, 1.0), point(0.0, 1.0), point(k, 1.0), point(1.0, k), point(1.0, 0.0));
}

fn paired_contacts(left: bool, incomplete: bool, reference: bool) -> Vec<String> {
    let mut s = circuit();
    s.0 = s.0.replace("(-", "(");
    for x in [220.0, 226.0, 252.0, 258.0] {
        s.line((x, 30.0), (x, 80.0)).line((x, 92.0), (x, 145.0));
    }
    for (x, name) in [(220.0, "KM4"), (252.0, "KM5")] {
        s.text((x + 7.0, 80.0), "3").text((x + 7.0, 82.5), "L2");
        for a in [x, x + 6.0] {
            s.0 += &format!("{:.4} {:.4} m {:.4} {:.4} l {:.4} {:.4} l S\n",
                (a - 1.5) * MM, (HEIGHT - 83.0) * MM, a * MM, (HEIGHT - 89.0) * MM, a * MM, (HEIGHT - 92.0) * MM);
        }
        for a in [x, x + 6.0] {
            s.line((a, 80.0), (a, 83.0));
            half(&mut s, (a, 82.4), -0.75, true);
        }
        s.text((x + 1.0, 80.0), "1").text((x + 1.0, 82.5), "L1");
        s.text((x + 1.0, 92.0), "2").text((x + 1.0, 94.5), "T1");
        s.text((x + 7.0, 92.0), "4").text((x + 7.0, 94.5), if incomplete { "T3" } else { "T2" });
        let at = if left { x - 17.0 } else { x + 16.0 };
        s.text((at, 87.0), name);
        if reference {
            s.text((at, 83.0), "(4-C7)");
        }
    }
    let src = read(&file(&[s], None), "").unwrap();
    let mut parts: Vec<_> = src.pages[0].placements.iter().filter(|p| p.at.0 > 210.0).collect();
    parts.sort_by(|a, b| a.at.0.total_cmp(&b.at.0));
    parts.into_iter().map(|p| p.tag.clone()).collect()
}

#[test]
fn the_line_and_load_pairs_identify_both_poles_from_either_side() {
    for left in [false, true] {
        assert_eq!(paired_contacts(left, false, true), ["-KM4", "-KM4", "-KM4", "-KM4", "-KM5", "-KM5", "-KM5", "-KM5"]);
    }
}

#[test]
fn an_unpaired_output_does_not_prove_a_common_contact() {
    for left in [false, true] {
        let without_reference = paired_contacts(left, true, false);
        assert_eq!(without_reference.len(), 8);
        assert_eq!(paired_contacts(left, true, true), without_reference);
    }
}

fn windings(right: bool, core: bool) -> Vec<String> {
    let mut s = circuit();
    s.0 = s.0.replace("(-", "(");
    for x in [220.0, 232.0] {
        s.line((x, 35.0), (x, 80.0)).line((x, 89.0), (x, 135.0));
    }
    for i in 0..4 {
        let x = 221.5 + 3.0 * f64::from(i);
        half(&mut s, (x, 81.5), 1.5, false);
        half(&mut s, (x, 87.5), -1.5, false);
    }
    if core {
        s.0 += "3.5 w\n";
        s.line((220.5, 84.5), (231.5, 84.5));
        s.0 += "0.7 w\n";
    }
    for x in [220.0, 232.0] {
        s.line((x, 80.0), (x, 81.5)).line((x, 87.5), (x, 89.0));
    }
    s.text((if right { 236.0 } else { 210.0 }, 86.9), "TC7");
    let src = read(&file(&[s], None), "").unwrap();
    src.pages[0].placements.iter().filter(|p| p.at.0 > 210.0).map(|p| p.tag.clone()).collect()
}

#[test]
fn the_shared_core_confirms_the_tag_of_both_windings() {
    for right in [true, false] {
        assert_eq!(windings(right, true), ["-TC7", "-TC7"]);
    }
}

#[test]
fn facing_coils_without_a_core_do_not_share_a_tag() {
    for right in [true, false] {
        let names = windings(right, false);
        assert!(names.iter().any(String::is_empty), "{names:?}");
    }
}

#[test]
fn the_function_above_a_repeated_terminal_does_not_name_the_sheet() {
    for x in [220.0, 233.0] {
        let mut s = circuit();
        for y in [235.0, 271.0] {
            s.text((x, y), "=B5").text((x, y + 3.2), "-X9");
        }
        let src = read(&file(&[s], None), "").unwrap();
        assert!(src.pages[0].placements.iter().any(|q| q.tag == "-F1"));
    }
}

#[test]
fn a_separate_title_field_still_gives_the_sheet_its_function() {
    for other in ["-X9", "2"] {
        let mut s = circuit();
        s.text((220.0, 235.0), "=B5").text((220.0, 238.2), "-X9");
        s.text((220.0, 271.0), "=B5").text((240.0, 274.2), other);
        let src = read(&file(&[s], None), "").unwrap();
        assert!(src.pages[0].placements.iter().any(|q| q.tag == "=B5-F1"));
    }
}

fn boxed_tag(inside: bool, mirrored: bool) -> Vec<String> {
    let mut s = circuit();
    for y in [208.0, 266.0] {
        let x = 225.0;
        s.line((x + 10.0, y - 25.0), (x + 10.0, y));
        s.rect((x, y), (20.0, 21.0));
        let at = if !inside && y > 260.0 { x + 24.0 } else if mirrored { x + 10.0 } else { x + 1.0 };
        s.text((at, y + 8.0), "=B5").text((at, y + 11.0), "-A8");
    }
    let src = read(&file(&[s], None), "").unwrap();
    src.pages[0].placements.iter().filter(|p| p.at.0 > 210.0 && p.at.1 > 260.0).map(|p| p.tag.clone()).collect()
}

#[test]
fn the_repeated_designation_is_still_inside_the_box_at_the_foot_of_the_page() {
    for mirrored in [true, false] {
        assert_eq!(boxed_tag(true, mirrored), ["=B5-A8"]);
    }
}

#[test]
fn a_label_outside_the_bottom_box_is_not_its_name() {
    assert_eq!(boxed_tag(false, false), [""]);
}

fn bare() -> Sheet {
    let mut s = circuit();
    s.0 = s.0.replace("(-", "(");
    s
}

/// The tags right of `x`, from left to right and from above.
fn tags_behind(s: Sheet, x: f64) -> Vec<String> {
    first_tags_behind(&[s], x)
}

/// Those of the first sheet.
fn first_tags_behind(sheets: &[Sheet], x: f64) -> Vec<String> {
    let src = read(&file(sheets, None), "").unwrap();
    let mut all: Vec<_> = src.pages[0].placements.iter().filter(|p| p.at.0 > x).collect();
    all.sort_by(|a, b| a.at.0.total_cmp(&b.at.0).then(a.at.1.total_cmp(&b.at.1)));
    all.iter().map(|p| p.tag.clone()).collect()
}

/// Three contacts that stand right above a box with a stroke up at its left, without a conductor between.
fn above_a_box(at: [f64; 3], tags: &[(f64, f64, &str)]) -> Vec<String> {
    let (mut s, mut lines) = (circuit(), Sheet::default());
    for x in at {
        lines.line((x, 40.0), (x, 74.0)).line((x, 87.0), (x, 140.0));
        let y = |y: f64| (HEIGHT - y) * MM;
        s.0 += &format!("{:.4} {:.4} m {:.4} {:.4} l {:.4} {:.4} m {:.4} {:.4} l S\n", x * MM, y(74.0), x * MM, y(75.0), (x - 2.4) * MM, y(75.0), x * MM, y(79.0));
    }
    s.rect((235.0, 80.0), (at[2] - 231.0, 7.0)).line((235.0, 80.0), (235.0, 78.0));
    tags.iter().for_each(|t| _ = s.text((t.0, t.1), t.2));
    lines.line((200.0, 40.0), (at[2], 40.0)).line((220.0, 140.0), (at[2], 140.0));
    s.0 += &lines.0;
    tags_behind(s, 225.0)
}

#[test]
fn contacts_with_another_tag_than_the_box_below_them_are_other_devices() {
    assert_eq!(above_a_box([240.0, 247.0, 254.0], &[(224.0, 77.0, "-Q21")]), ["-Q21"]);
    // A contactor above its overload relay, and relays above a card.
    assert_eq!(above_a_box([240.0, 247.0, 254.0], &[(222.0, 76.0, "-K21"), (222.0, 87.0, "-F21")]), ["-F21", "-K21", "-K21", "-K21"]);
    let relays = above_a_box([240.0, 251.0, 262.0], &[(230.5, 77.0, "-K21"), (241.5, 77.0, "-K22"), (252.5, 77.0, "-K23")]);
    assert_eq!(relays[1..], ["-K21", "-K22", "-K23"]);
}

#[test]
fn a_tag_printed_before_its_contacts_is_not_that_of_the_ones_before() {
    for first in [true, false] {
        let mut s = bare();
        for a in [220.0, 226.0, 244.0, 250.0, 268.0, 274.0] {
            s.line((a, 30.0), (a, 80.0)).line((a, 92.0), (a, 145.0));
        }
        for (x, name) in [(220.0, "KM4"), (244.0, "KM5"), (268.0, "KM6")] {
            let tag = |s: &mut Sheet| _ = s.text((x - 12.0, 87.0), name).text((x - 12.0, 83.0), "(4-C7)");
            if first {
                tag(&mut s);
            }
            for a in [x, x + 6.0] {
                s.0 += &format!("{:.4} {:.4} m {:.4} {:.4} l {:.4} {:.4} l S\n", (a - 1.5) * MM, (HEIGHT - 83.0) * MM, a * MM, (HEIGHT - 89.0) * MM, a * MM, (HEIGHT - 92.0) * MM);
                s.line((a, 80.0), (a, 83.0));
                half(&mut s, (a, 82.4), -0.75, true);
            }
            for (k, (pole, up)) in [("1", "L1"), ("3", "L2"), ("2", "T1"), ("4", "T2")].into_iter().enumerate() {
                let at = (x + 1.0 + 6.0 * (k % 2) as f64, 80.0 + 12.0 * (k / 2) as f64);
                s.text(at, pole).text((at.0, at.1 + 2.5), up);
            }
            if !first {
                tag(&mut s);
            }
        }
        let tags = tags_behind(s, 210.0);
        assert!(tags.len() == 12 && tags.iter().enumerate().all(|(k, t)| *t == format!("-KM{}", 4 + k / 4)), "{first} {tags:?}");
    }
}

#[test]
fn a_line_drawn_dash_by_dash_over_a_strip_joins_nothing_but_one_from_terminal_to_terminal_does() {
    let (r, y) = (0.53, 100.0);
    fn dashes(s: &mut Sheet, from: f64, to: f64, y: f64) {
        let mut x = from;
        while x < to - 0.01 {
            s.line((x, y), ((x + 1.0).min(to), y));
            x += 1.5;
        }
    }
    let read_nets = |s: Sheet| nets(&read(&file(&[s], None), "").unwrap());
    let terminals = |s: &mut Sheet, both: bool| {
        for k in 0..6 {
            let x = 271.0 + 12.0 * k as f64;
            s.circle((x, y), r, "S").line((x, y + r), (x, 125.0)).text((x - 9.0, y - 2.0), &format!("-X1:{}", k + 1)).device(x, 130.0, &format!("-R{k}"), ["1", "2"]);
            if both {
                s.line((x, y - r), (x, 80.0));
            }
        }
    };
    let together = |nets: &[Vec<String>]| nets.iter().map(|n| n.iter().filter(|p| p.starts_with("-R")).count()).max().unwrap();
    // Where the first dash begins decides which rings a dash ends at.
    for (from, to) in [(271.0 + r, 331.0 - r), (271.0 + r, 335.0), (267.0, 335.0), (267.4, 335.0)] {
        for both in [false, true] {
            for late in [false, true] {
                let mut s = framed(true, (20.0, 230.0));
                if !late {
                    dashes(&mut s, from, to, y);
                }
                terminals(&mut s, both);
                if late {
                    dashes(&mut s, from, to, y);
                }
                let all = read_nets(s);
                assert_eq!(together(&all), 1, "{from} {to} {both} {late} {all:?}");
            }
        }
    }
    // A conductor from the side of each terminal to that of the next one, and one across their leads.
    let mut s = framed(true, (20.0, 230.0));
    terminals(&mut s, true);
    for k in 0..5 {
        let x = 271.0 + 12.0 * k as f64;
        dashes(&mut s, x + r, x + 12.0 - r, y);
    }
    assert_eq!(together(&read_nets(s)), 6);
    let mut s = framed(true, (20.0, 230.0));
    terminals(&mut s, false);
    s.device(262.0, 130.0, "-Q1", ["1", "2"]).device(345.0, 130.0, "-Q2", ["1", "2"]).line((262.0, 110.0), (262.0, 125.0)).line((345.0, 110.0), (345.0, 125.0));
    dashes(&mut s, 262.0, 345.0, 110.0);
    let all = read_nets(s);
    assert!(all.contains(&vec!["-Q1:1".to_string(), "-Q2:1".to_string()]) && together(&all) == 1, "{all:?}");
}

#[test]
fn a_bridge_drawn_from_terminal_to_terminal_joins_a_long_row_and_ends_where_the_lines_end() {
    let (r, y) = (0.53, 225.0);
    let x = |k: usize| 60.0 + 6.0 * k as f64;
    // The devices at every second terminal, which are joined with each other; `gap`: the terminal no line leads on from.
    let joined = |shape: &str, count: usize, gap: usize| {
        let mut s = framed(true, (20.0, 230.0));
        s.text((x(0) - 7.0, y + 0.9), "-X1");
        for k in 0..count {
            if shape == "square" {
                s.rect((x(k) - r, y - r), (2.0 * r, 2.0 * r));
            } else {
                s.circle((x(k), y), r, "S");
            }
            if shape == "slash" {
                s.line((x(k) - 1.0, y + 1.0), (x(k) + 1.0, y - 1.0));
            }
            s.text((x(k) + 0.8, y - 1.4), &format!("{}", k + 1));
            if k % 2 == 0 {
                s.line((x(k), y + r), (x(k), 250.0)).device(x(k), 255.0, &format!("-R{k}"), ["1", "2"]);
            }
            if k + 1 < count && k != gap {
                s.line((x(k) + r, y), (x(k + 1) - r, y));
            }
        }
        let all = nets(&read(&file(&[s], None), "").unwrap());
        all.iter().map(|n| n.iter().filter(|p| p.starts_with("-R")).count()).filter(|n| *n > 0).collect::<Vec<_>>()
    };
    for shape in ["ring", "square", "slash"] {
        for count in [4, 6, 12] {
            assert_eq!(joined(shape, count, count), [count / 2], "{shape} {count}");
        }
        assert_eq!(joined(shape, 6, 3), [2, 1], "{shape}");
    }
}

/// A device in line with conductors between two rails.
fn part(s: &mut Sheet, x: f64, width: f64) {
    s.line((x, 40.0), (x, 80.0)).rect((x - width / 2.0, 80.0), (width, 10.0)).line((x, 90.0), (x, 140.0));
}

/// An outline with rings in its lower edge.
fn outline(s: &mut Sheet, rings: usize) {
    s.line((230.0, 60.0), (320.0, 60.0)).line((230.0, 60.0), (230.0, 100.0)).line((320.0, 60.0), (320.0, 100.0));
    let mut last = 230.0;
    for i in 0..rings {
        let x = 245.0 + 25.0 * i as f64;
        s.line((last, 100.0), (x - 0.7, 100.0)).circle((x, 100.0), 0.7, "S");
        last = x + 0.7;
    }
    s.line((last, 100.0), (320.0, 100.0));
}

#[test]
fn a_list_of_plugs_is_no_circuit() {
    for name in ["X", "XA"] {
        // A legend: which plug belongs to which, and somewhere a voltage.
        let mut s = Sheet::default();
        s.line((10.0, 4.0), (410.0, 4.0));
        for k in 0..COLUMNS {
            let x = 10.0 + 9.0 * f64::from(k);
            s.line((x, 0.0), (x, 4.0));
        }
        for k in 0..6 {
            let y = 40.0 + 15.0 * f64::from(k);
            s.circle((57.0, y), 1.5, "S").circle((122.0, y), 1.5, "S").line((58.5, y), (120.5, y)).text((120.0, y - 3.0), &format!("{name}{}", k + 1));
        }
        s.text((60.0, 25.0), "24V");
        let p = &read(&file(&[s], None), "").unwrap().pages[0];
        assert_eq!((p.wires.len(), p.placements.len()), (0, 0), "{name}");
    }
}

#[test]
fn contacts_with_their_names_at_the_left_keep_them() {
    let mut s = circuit();
    for i in 0..4 {
        let x = 240.0 + 12.0 * f64::from(i);
        s.line((x, 30.0), (x, 57.5)).circle((x, 60.0), 0.7, "S").line((x, 57.5), (x, 59.3)).line((x, 60.7), (x, 62.5)).text((x - 9.0, 60.8), &format!("TB8:{}", i + 1));
    }
    let got = tags_behind(s, 225.0);
    // Without a tag is no fault, with that of the next one is.
    assert!(got.iter().zip(1..).all(|(t, k)| t.is_empty() || *t == format!("-TB8:{k}")), "{got:?}");
}

#[test]
fn a_note_about_another_device_is_no_tag() {
    let mut s = circuit();
    s.device(240.0, 90.0, "", ["1", "2"]).line((240.0, 40.0), (240.0, 85.0)).line((240.0, 95.0), (240.0, 160.0)).line((200.0, 40.0), (240.0, 40.0)).line((200.0, 160.0), (240.0, 160.0));
    s.text((247.0, 88.0), "see").text((247.0, 91.0), "+R2 -Q7");
    assert_eq!(tags_behind(s, 225.0), [""]);
}

#[test]
fn the_name_of_a_connection_with_its_meaning_is_no_tag() {
    let mut s = bare();
    s.rect((230.0, 80.0), (50.0, 30.0)).text((233.0, 79.0), "E1").text((233.0, 86.0), "E1 Input 24V");
    s.line((250.0, 40.0), (250.0, 80.0)).line((250.0, 110.0), (250.0, 140.0)).line((200.0, 40.0), (250.0, 40.0)).line((170.0, 140.0), (250.0, 140.0));
    assert_eq!(tags_behind(s, 225.0), [""]);
}

#[test]
fn a_plate_with_holes_is_no_module() {
    for name in ["M8", "IP65", "DN15", "RAL7035", "A4"] {
        let mut s = circuit();
        outline(&mut s, 3);
        s.text((232.0, 66.0), name);
        let got = tags_behind(s, 225.0);
        assert!(got.iter().all(String::is_empty), "{name}: {got:?}");
    }
}

#[test]
fn tags_at_the_left_of_their_devices_stay_with_them() {
    let mut s = bare();
    for (i, x) in [240.0, 260.0, 280.0].into_iter().enumerate() {
        part(&mut s, x, 10.0);
        s.text((x - 10.7, 86.0), &format!("KB{}", i + 5));
    }
    s.line((200.0, 40.0), (280.0, 40.0)).line((240.0, 140.0), (280.0, 140.0));
    assert_eq!(tags_behind(s, 225.0), ["-KB5", "-KB6", "-KB7"]);
}

#[test]
fn addresses_beside_devices_are_no_tags() {
    for name in ["I0", "E1", "Q4"] {
        let mut s = bare();
        for i in 0..3 {
            let x = 240.0 + 8.0 * f64::from(i);
            part(&mut s, x, 2.0);
            s.text((x + 2.0, 86.0), &format!("{name}.{i}"));
        }
        s.line((200.0, 40.0), (256.0, 40.0)).line((240.0, 140.0), (256.0, 140.0));
        let got = tags_behind(s, 225.0);
        assert!(got.iter().all(String::is_empty), "{name}: {got:?}");
    }
}

#[test]
fn dotted_tags_at_the_left_of_their_devices_are_not_those_of_the_ones_before() {
    let mut s = bare();
    for i in 0..4 {
        let x = 240.0 + 8.0 * f64::from(i);
        part(&mut s, x, 2.0);
        s.text((x - 6.5, 86.0), &format!("R2.{}", i + 1));
    }
    s.line((200.0, 40.0), (264.0, 40.0)).line((240.0, 140.0), (264.0, 140.0));
    let got = tags_behind(s, 225.0);
    assert!(got.iter().zip(1..).all(|(t, k)| t.is_empty() || *t == format!("-R2.{k}")), "{got:?}");
}

#[test]
fn signs_in_a_ruled_list_are_no_contacts() {
    let mut s = circuit();
    for i in 0..3 {
        let y = 65.0 + f64::from(i) * 8.0;
        s.line((230.0, y + 3.0), (330.0, y + 3.0)).line((242.5, y), (244.3, y)).line((245.7, y), (247.5, y)).circle((245.0, y), 0.7, "S").text((248.8, y + 1.0), &format!("TB2:{}", i + 1)).text((270.0, y + 1.0), "2.5 mm2");
    }
    for x in [230.0, 265.0, 330.0] {
        s.line((x, 60.0), (x, 84.0));
    }
    assert!(tags_behind(s, 225.0).iter().all(String::is_empty));
}

#[test]
fn names_below_plugs_in_close_rows_stay_with_them() {
    let mut s = circuit();
    for i in 0..4 {
        let y = 52.0 + 8.0 * f64::from(i);
        s.rect((165.0, y - 2.5), (5.0, 5.0)).line((170.0, y), (209.0, y)).line((210.0, y), (212.0, y)).rect((212.0, y - 2.5), (5.0, 5.0)).rect((220.0, y - 2.5), (5.0, 5.0)).line((225.0, y), (227.0, y));
        s.text((221.0, y + 4.9), &format!("-X{}", i + 1));
    }
    let got = tags_behind(s, 205.0);
    assert!(got.iter().all(|t| t.is_empty() || t.starts_with("-X")), "{got:?}");
    assert!((1..5).all(|k| got.contains(&format!("-X{k}"))), "{got:?}");
}

/// Rings of free contacts, each with a stub at both sides, and with an outline around them.
fn rings(s: &mut Sheet, at: &[(f64, f64)], level: bool, outline: bool) {
    for &(x, y) in at {
        let p = |by: f64| if level { (x + by, y) } else { (x, y + by) };
        s.line(p(-2.5), p(-0.7)).line(p(0.7), p(2.5)).circle((x, y), 0.7, "S");
    }
    if outline {
        let of = |k: fn(&(f64, f64)) -> f64| at.iter().map(k).fold((f64::INFINITY, f64::NEG_INFINITY), |m, v| (m.0.min(v), m.1.max(v)));
        let (x, y) = (of(|p| p.0), of(|p| p.1));
        s.rect((x.0 - 15.0, y.0 - 15.0), (x.1 - x.0 + 30.0, y.1 - y.0 + 30.0));
    }
}

/// The names at the rings of a sheet, each of which has to be the one drawn at it.
fn at_rings(s: Sheet, names: &[(&str, (f64, f64))]) -> usize {
    let src = read(&file(&[s], None), "").unwrap();
    let mut right = 0;
    for p in src.pages[0].placements.iter().filter(|p| p.tag.starts_with("-TB")) {
        let own = names.iter().find(|n| p.tag == format!("-{}", n.0)).unwrap();
        assert!((p.at.0 - own.1 .0).abs() < 3.0 && (p.at.1 - own.1 .1).abs() < 3.0, "{} {:?}", p.tag, p.at);
        right += 1;
    }
    right
}

#[test]
fn the_other_rows_of_a_sheet_tell_the_side_of_the_names() {
    // Names between two rings of a row, and behind them others that can only be those of the ring before.
    let names = ["TB2:6", "TB6:19", "TB2:5", "TB2:4", "TB2:3", "TB2:2", "TB2:1", "TB6:13", "TB6:1", "TB6:2"];
    let x = [56.09, 71.97, 82.55, 93.13, 103.72, 114.30, 124.88, 159.28, 188.38, 225.43].map(|x| x + 150.0);
    for (outline, free, count) in [(false, false, 10), (true, false, 10), (true, true, 10), (false, true, 10)] {
        let mut s = circuit();
        let mut at: Vec<(f64, f64)> = x.iter().map(|x| (*x, 110.0)).collect();
        for (name, p) in names.iter().zip(&at) {
            s.text((p.0 + 3.18, p.1 + 2.68), name);
        }
        let named: Vec<_> = names.iter().copied().zip(at.iter().copied()).collect();
        if free {
            // One without a name behind the last of the row: both readings are complete there.
            at.push((x[6] + 10.58, 110.0));
        }
        rings(&mut s, &at, false, outline);
        assert_eq!(at_rings(s, &named), count, "{outline} {free}");
    }
}

#[test]
fn names_below_and_beside_their_contacts_keep_them() {
    for outline in [false, true] {
        // Eight names below seven rings.
        let mut s = circuit();
        let at: Vec<(f64, f64)> = [153.99, 161.93, 169.86, 177.80, 193.68, 201.61, 209.55].iter().map(|x| (x + 80.0, 70.11)).collect();
        let named: Vec<(String, (f64, f64))> = (0..8).map(|k| (format!("TB1:{}", 8 - k), (232.66 + 7.94 * k as f64 + 1.33, 70.11))).collect();
        named.iter().for_each(|n| _ = s.text((n.1 .0 - 1.33, 79.15), &n.0));
        rings(&mut s, &at, false, outline);
        let named: Vec<_> = named.iter().map(|n| (n.0.as_str(), n.1)).collect();
        assert_eq!(at_rings(s, &named), 7, "below, {outline}");
        // A column with the names beside it.
        let mut s = circuit();
        let at: Vec<(f64, f64)> = (0..6).map(|k| (234.16, 74.61 + 5.292 * k as f64)).collect();
        let names: Vec<String> = (15..21).map(|k| format!("TB3:{k}")).collect();
        for (p, name) in at.iter().zip(&names) {
            s.text((241.04, p.1 + 2.16), name);
        }
        rings(&mut s, &at, true, outline);
        let named: Vec<_> = names.iter().map(String::as_str).zip(at.iter().copied()).collect();
        assert_eq!(at_rings(s, &named), 6, "beside, {outline}");
    }
}

#[test]
fn sockets_drawn_twice_or_named_at_another_height_keep_their_names() {
    for twice in [false, true] {
        let mut s = circuit();
        for (i, (y, up)) in [(32.5, 0.5), (53.8, 2.0), (75.1, 2.0), (155.0, 2.0)].into_iter().enumerate() {
            s.rect((212.0, y - 2.5), (5.0, 5.0)).line((210.0, y), (212.0, y)).line((170.0, y), (209.0, y)).rect((165.0, y - 2.5), (5.0, 5.0));
            for _ in 0..1 + usize::from(twice) {
                s.rect((220.0, y - 2.5), (5.0, 5.0)).line((225.0, y), (227.0, y));
            }
            s.text((221.0, y - 2.5 - up), &format!("-X{}", i + 1));
        }
        assert_eq!(tags_behind(s, 219.0).len(), 4, "{twice}");
    }
}

#[test]
fn a_potential_in_a_sentence_says_nothing_about_a_caption() {
    for (caption, named) in [("E1 Input 24V", false), ("E1  Board V5.88 Ultra - outputs < 5V external Step/Dir", true)] {
        let mut s = circuit();
        s.0 = s.0.replace("(-", "(");
        s.rect((230.0, 80.0), (100.0, 30.0)).text((233.0, 79.0), "E1").text((233.0, 86.0), caption);
        for x in [250.0, 290.0] {
            s.line((x, 110.0), (x, 125.0)).circle((x, 110.0), 0.7, "S");
        }
        assert_eq!(tags_behind(s, 229.0).contains(&"-E1".to_string()), named, "{caption}");
    }
}

#[test]
fn heaters_with_the_letter_of_inputs_keep_their_tags() {
    // Three heaters with their tags at the right and once more below, and what shows that such names are addresses.
    let with = |more: &[(&str, (f64, f64))], card: bool| {
        let mut s = bare();
        for (i, x) in [240.0, 251.0, 262.0].into_iter().enumerate() {
            part(&mut s, x, 3.0);
            s.text((x + 2.3, 86.0), &format!("E0.{}", i + 1)).text((x - 2.0, 160.0), &format!("E0.{}", i + 1));
        }
        s.line((200.0, 40.0), (262.0, 40.0)).line((240.0, 140.0), (262.0, 140.0));
        more.iter().for_each(|(t, at)| _ = s.text(*at, t));
        if card {
            s.rect((280.0, 190.0), (60.0, 20.0));
            for k in 0..5 {
                let x = 290.0 + 10.0 * k as f64;
                s.line((x, 210.0), (x, 230.0)).text((x + 0.7, 213.0), &format!("E0.{}", k + 1));
            }
        }
        tags_behind(s, 225.0).into_iter().take(3).collect::<Vec<_>>()
    };
    assert_eq!(with(&[], false), ["-E0.1", "-E0.2", "-E0.3"]);
    assert_eq!(with(&[("F0.1", (300.0, 100.0)), ("F0.2", (320.0, 100.0))], false), ["-E0.1", "-E0.2", "-E0.3"]);
    assert_eq!(with(&[("E0.0", (300.0, 100.0))], false), ["", "", ""]);
    assert_eq!(with(&[("A0.3", (300.0, 100.0))], false), ["", "", ""]);
    assert_eq!(with(&[], true), ["", "", ""]);
}

#[test]
fn a_spare_card_with_names_at_its_rings_is_a_module() {
    let with = |names: &[&str], up: f64| {
        let mut s = circuit();
        outline(&mut s, 3);
        s.text((232.0, 66.0), "IO1").text((262.0, 80.0), "DIGITAL INPUTS");
        names.iter().enumerate().for_each(|(i, n)| _ = s.text((243.7 + 25.0 * i as f64, 100.0 - up), n));
        tags_behind(s, 225.0)
    };
    assert_eq!((with(&["08", "09", "10"], 2.0), with(&["08", "09", "10"], 5.0)), (vec!["-IO1".to_string()], vec!["-IO1".to_string()]));
    assert_eq!(with(&["06", "07"], 2.0), ["-IO1"]);
    // None, the same at all, sizes, only one, and far away.
    for (names, up) in [(&[][..], 2.0), (&["M8", "M8", "M8"], 2.0), (&["M4", "M5", "M6"], 2.0), (&["08"], 2.0), (&["08", "09", "10"], 15.0)] {
        assert!(!with(names, up).contains(&"-IO1".to_string()), "{names:?} {up}");
    }
}

/// Motor protection switches in a row: three poles named 1, 3, 5 on a box of trips with 2, 4, 6 below, a drive at the left, and
/// the box of a drive unit below. `feet`: `2`, `4`, `6` where the contacts meet the box as well.
fn breakers(count: usize, named: bool, tags: &dyn Fn(usize) -> [(f64, f64, String); 2], feet: bool, closed: bool) -> Sheet {
    let (mut s, mut lines) = (circuit(), Sheet::default());
    s.0 = s.0.replace("(-", "(-91");
    for k in 0..count {
        let x0 = 222.0 + 52.0 * k as f64;
        let at = [12.0, 17.6, 23.3].map(|x| x0 + x);
        for (i, x) in at.into_iter().enumerate() {
            lines.line((x, 40.0), (x, 69.0)).line((x, 80.4), (x, 102.0));
            let y = |y: f64| (HEIGHT - y) * MM;
            s.0 += &format!("{:.4} {:.4} m {:.4} {:.4} l {:.4} {:.4} m {:.4} {:.4} l S\n", x * MM, y(69.0), x * MM, y(70.0), (x - 2.0) * MM, y(70.0), x * MM, y(74.0));
            if named {
                s.text((x + 0.6, 70.0), ["1", "3", "5"][i]).text((x + 0.6, 82.6), ["2", "4", "6"][i]);
            }
            if feet {
                s.text((x + 0.6, 75.0), ["2", "4", "6"][i]);
            }
        }
        // The box of the trips in two rows of cells, the drive and its dashes.
        s.rect((x0 + 7.7, 74.7), (18.3, 5.7)).line((x0 + 7.7, 74.7), (x0 + 7.7, 73.9)).line((x0 + 7.7, 77.5), (x0 + 26.0, 77.5));
        for (i, x) in at.into_iter().enumerate() {
            if i > 0 {
                s.line((x - 2.8, 74.7), (x - 2.8, 80.4));
            }
            s.text((x - 1.0, 80.0), "I>").line((x - 1.0, 75.4), (x + 1.0, 75.4)).line((x + 1.0, 75.4), (x + 1.0, 76.8));
        }
        s.line((x0 + 3.0, 71.0), (x0 + 3.0, 73.5)).line((x0 + 3.0, 72.3), (x0 + 5.0, 72.3));
        for j in 0..6 {
            let x = x0 + 5.5 + 2.6 * f64::from(j);
            s.line((x, 72.3), (x + 1.6, 72.3));
        }
        for (x, y, t) in tags(k) {
            s.text((x0 + x, y), &t);
        }
        // The drive unit below.
        s.line((x0 + 4.0, 102.0), (x0 + 46.0, 102.0)).line((x0 + 4.0, 102.0), (x0 + 4.0, 132.0)).line((x0 + 46.0, 102.0), (x0 + 46.0, 132.0));
        if closed {
            s.line((x0 + 4.0, 132.0), (x0 + 46.0, 132.0));
        }
        for (i, x) in at.into_iter().enumerate() {
            s.text((x - 1.0, 105.0), ["L1", "L2", "L3"][i]);
            if closed {
                lines.line((x, 132.0), (x, 140.0));
            }
        }
    }
    let to = 222.0 + 52.0 * (count - 1) as f64 + 23.3;
    lines.line((200.0, 40.0), (to, 40.0)).line((220.0, 140.0), (to, 140.0));
    s.0 += &lines.0;
    s
}

#[test]
fn the_numbers_of_its_connections_make_contacts_and_trips_one_breaker() {
    // The box has a tag of its own, as that of an overload relay.
    let tags = |k: usize| [(-5.0, 71.0, format!("-91Q{}", k + 1)), (-5.0, 79.0, format!("-91F{}", k + 1))];
    for count in [1, 2, 3] {
        let of = |letter: &str| tags_behind(breakers(count, true, &tags, false, true), 212.0).iter().filter(|t| t.starts_with(&format!("-91{letter}"))).count();
        assert_eq!((of("Q"), of("F")), (count, 0), "{count}");
        // Contacts with both of their numbers are those of a contactor, and without any the tags tell.
        for (named, feet) in [(true, true), (false, false)] {
            let all = tags_behind(breakers(count, named, &tags, feet, true), 212.0);
            assert_eq!([0, 1].map(|i| all.iter().filter(|t| t.starts_with(["-91Q", "-91F"][i])).count()), [3 * count, count], "{count} {named}");
        }
    }
}

#[test]
fn the_tag_at_the_corner_of_a_box_is_not_that_of_the_trips_above_it() {
    for count in [1, 2, 3] {
        for closed in [true, false] {
            for y in [100.5, 95.0] {
                let s = breakers(count, false, &|k| [(-5.0, 71.0, format!("-91Q{}", k + 1)), (4.0, y, format!("-91U{}", k + 1))], false, closed);
                let all = tags_behind(s, 212.0);
                let of = |letter: &str| all.iter().filter(|t| t.starts_with(letter)).count();
                assert_eq!((of("-91Q"), of("-91U")), (count, if closed { count } else { 0 }), "{count} {closed} {y} {all:?}");
            }
        }
    }
}

#[test]
fn rings_in_a_side_of_a_box_are_the_connections_of_a_device_and_no_rail() {
    let (r, y) = (0.53, 100.0);
    // Each ring has a conductor to a device of its own. How many of these are in one net: with the whole box, and with the
    // lower side only, which is a rail.
    let joined = |n: usize, step: f64, rings_first: bool, whole: bool, up: bool| {
        let mut s = framed(true, (20.0, 230.0));
        let x = |k: usize| 258.0 + step * k as f64;
        let (a, b, top) = (250.0, x(n - 1) + 8.0, if up { 130.0 } else { 70.0 });
        let way = if up { -1.0 } else { 1.0 };
        let sides = |s: &mut Sheet| {
            if whole {
                s.line((a, top), (b, top)).line((a, top), (a, y)).line((b, top), (b, y));
            }
        };
        if !rings_first {
            sides(&mut s);
        }
        for k in 0..n {
            s.circle((x(k), y), r, "S");
        }
        for k in 0..n {
            s.line((x(k), y + way * r), (x(k), y + way * 3.0));
        }
        for k in 0..=n {
            s.line((if k == 0 { a } else { x(k - 1) + r }, y), (if k == n { b } else { x(k) - r }, y));
        }
        if rings_first {
            sides(&mut s);
        }
        for k in 0..n {
            let (level, out) = (y + way * (8.0 + 4.0 * (n - k) as f64), 259.0 + 18.0 * k as f64);
            let (end, device) = if up { (55.0, 50.0) } else { (165.0, 170.0) };
            s.line((x(k), y + way * 3.0), (x(k), level)).line((x(k), level), (out, level)).line((out, level), (out, end)).device(out, device, &format!("-R{k}"), ["1", "2"]);
        }
        let all = nets(&read(&file(&[s], None), "").unwrap());
        all.iter().map(|n| n.iter().filter(|p| p.starts_with("-R") && !p.ends_with(':')).count()).max().unwrap_or(0)
    };
    for n in [4, 8] {
        for step in [4.0, 8.0] {
            for (rings_first, up) in [(false, false), (true, false), (true, true)] {
                assert!(joined(n, step, rings_first, true, up) <= 1, "{n} {step} {rings_first} {up}");
            }
        }
    }
    assert_eq!(joined(4, 4.0, true, false, false), 4);
}

#[test]
fn a_rail_in_a_rectangle_of_busbars_and_a_jumper_at_the_edge_of_a_strip_stay_conductors() {
    let (r, y) = (0.53, 100.0);
    let x = |k: usize| 258.0 + 4.0 * k as f64;
    let (a, b, top) = (250.0, x(3) + 8.0, 80.0);
    let rail = |bars: bool, dots: bool| {
        let mut s = framed(true, (20.0, 230.0));
        for k in 0..4 {
            s.circle((x(k), y), r, "S");
        }
        for k in 0..4 {
            s.line((x(k), y + r), (x(k), y + 3.0));
        }
        for k in 0..3 {
            s.line((x(k) + r, y), (x(k + 1) - r, y));
        }
        if bars {
            // The supply of the busbars comes in at the upper one.
            s.line((a, y), (x(0) - r, y)).line((x(3) + r, y), (b, y)).line((a, top), (b, top)).line((a, top), (a, y)).line((b, top), (b, y));
            s.line((260.0, 60.0), (260.0, top)).device(260.0, 55.0, "-Q1", ["1", "2"]);
            if dots {
                s.dot((260.0, top));
            }
        } else {
            // The box of the strip goes on behind its terminals.
            s.rect((a, top), (b - a, y - top)).text((a + 2.0, top + 4.0), "-X7");
        }
        for k in 0..4 {
            let (level, out) = (y + 24.0 - 4.0 * k as f64, 259.0 + 18.0 * k as f64);
            s.line((x(k), y + 3.0), (x(k), level)).line((x(k), level), (out, level)).line((out, level), (out, 165.0)).device(out, 170.0, &format!("-R{k}"), ["1", "2"]);
        }
        let all = nets(&read(&file(&[s], None), "").unwrap());
        all.iter().map(|n| n.iter().filter(|p| p.starts_with("-R") && !p.ends_with(':')).count()).max().unwrap_or(0)
    };
    assert_eq!((rail(true, true), rail(false, false)), (4, 4));
    // Without the dot it is the box of a device.
    assert_eq!(rail(true, false), 1);
}

#[test]
fn a_dashed_conductor_through_terminals_stays_one_where_one_of_them_has_a_branch() {
    let (r, y) = (0.53, 100.0);
    for rings in 1..=3 {
        for branches in 0..=rings {
            let mut s = framed(true, (20.0, 230.0));
            let x = |k: usize| 250.0 + 80.0 * (k + 1) as f64 / (rings + 1) as f64;
            for (k, x) in [250.0, 330.0].into_iter().enumerate() {
                s.line((x, y), (x, 120.0)).device(x, 125.0, &format!("-Q{}", k + 1), ["1", "2"]);
            }
            for k in 0..rings {
                s.circle((x(k), y), r, "S");
            }
            s.0 += "[4 2] 0 d\n";
            s.line((250.0, y), (330.0, y));
            s.0 += "[] 0 d\n";
            for k in 0..branches {
                s.line((x(k), y + r), (x(k), 165.0)).device(x(k), 170.0, &format!("-R{k}"), ["1", "2"]);
            }
            let all = nets(&read(&file(&[s], None), "").unwrap());
            assert!(all.iter().any(|n| ["-Q1:1", "-Q2:1"].iter().all(|p| n.iter().any(|q| q == p))), "{rings} {branches} {all:?}");
        }
    }
}

#[test]
fn a_breaker_takes_the_tag_left_of_its_drive_where_the_one_below_is_that_of_a_box() {
    // The tag of the box is nearer to the breaker than its own one.
    let of = |count: usize, named: bool, x: f64| tags_behind(breakers(count, named, &|k| [(x, 71.0, format!("-91Q{}", k + 1)), (4.0, 95.0, format!("-91U{}", k + 1))], false, false), 200.0);
    for named in [true, false] {
        for count in [1, 2] {
            assert_eq!(of(count, named, -14.0), (1..=count).map(|k| format!("-91Q{k}")).collect::<Vec<_>>(), "{count} {named}");
        }
        // Too far at the left for a tag: it has none rather than that of the box.
        assert!(!of(1, named, -20.0).contains(&"-91U1".to_string()), "{named}");
    }
}

#[test]
fn terminals_one_after_the_other_on_a_conductor_have_a_name_each() {
    let r = 0.5;
    // Pairs in conductors side by side, each terminal with the name of its strip. `upright`: the conductors.
    let tags = |count: usize, far: f64, slash: bool, edge: bool, upright: bool, off: f64| {
        let p = |along: f64, across: f64| if upright { (55.0 + across, 200.0 + along) } else { (55.0 + along, 200.0 + across) };
        let mut s = framed(true, (20.0, 230.0));
        let mut want = Vec::new();
        for k in 0..count {
            let c = 10.0 + 14.0 * k as f64;
            s.line(p(0.0, c), p(20.0 - r, c)).line(p(20.0 + r, c), p(20.0 + far - r, c)).line(p(20.0 + far + r, c), p(45.0, c));
            for (strip, along) in [("P", 20.0), ("A", 20.0 + far)] {
                let m = p(along, c);
                s.circle(m, r, "S").text(if upright { (m.0 + off, m.1 + 0.9) } else { (m.0 - 1.9, m.1 + off) }, &format!("{}{strip}1", 7 - k));
                if slash {
                    s.line((m.0 - 0.9, m.1 + 0.9), (m.0 + 0.9, m.1 - 0.9));
                }
                want.push(format!("{}{strip}1", 7 - k));
            }
            if upright {
                s.device(p(0.0, c).0, 195.0, &format!("-Q{k}"), ["1", "2"]).device(p(0.0, c).0, 250.0, &format!("-R{k}"), ["1", "2"]);
            }
        }
        if edge {
            // The edge of a box that the first ones stand at.
            s.0 += "[4 2] 0 d\n";
            s.line(p(20.0, 0.0), p(20.0, 14.0 * count as f64 + 8.0));
            s.0 += "[] 0 d\n";
        }
        for c in ["F", "K", "Q", "R"] {
            s.0 = s.0.replace(&format!("(-{c}"), &format!("(4{c}"));
        }
        let src = read(&file(&[s], None), "").unwrap();
        let all = src.pages[0].placements.iter().filter(|q| q.at.0 > 50.0 && (203.0..242.0).contains(&q.at.1)).map(|q| q.tag.clone());
        want.sort();
        (all.collect::<std::collections::BTreeSet<_>>().into_iter().collect::<Vec<_>>(), want)
    };
    for (count, far, off) in [(1, 2.1, 1.5), (3, 2.1, 1.5), (3, 2.1, -5.4), (6, 2.1, 1.5), (1, 6.0, -5.4), (6, 6.0, 1.5)] {
        for (slash, edge) in [(true, true), (true, false), (false, true)] {
            let (found, want) = tags(count, far, slash, edge, true, off);
            assert_eq!(found, want, "{count} {far} {off} {slash} {edge}");
        }
    }
    // Above and below level conductors.
    for off in [-1.5, 3.4] {
        let (found, want) = tags(2, 6.0, true, false, false, off);
        assert_eq!(found, want, "{off}");
    }
}

#[test]
fn a_place_at_the_end_of_a_conductor_is_its_target_and_not_that_of_the_frame_below() {
    // A frame of dashes, a place above its corner, and a conductor that ends in the row of the text.
    let tag = |end: f64, joined: bool, y: f64| {
        let mut s = framed(true, (20.0, 230.0));
        s.0 += "[4 1 1 1] 0 d\n";
        s.sides((290.0, 90.0), (70.0, 60.0));
        s.0 += "[] 0 d\n";
        s.device(325.0, 125.0, "-K9", ["A1", "A2"]).line((325.0, 130.0), (325.0, 200.0)).device(325.0, 205.0, "-R9", ["1", "2"]);
        s.text((290.5, 87.0), "+FIELD").line((325.0, 120.0), (325.0, y)).line((325.0, y), (end, y));
        if joined {
            s.line((end, y), (end, 60.0)).device(end, 55.0, "-R8", ["1", "2"]);
        }
        let src = read(&file(&[s], None), "").unwrap();
        src.pages[0].placements.iter().map(|p| p.tag.clone()).find(|t| t.ends_with("-K9")).unwrap()
    };
    for end in [303.0, 306.0] {
        assert_eq!(tag(end, false, 86.0), "-K9", "{end}");
        // It goes on to a device, or ends in another row.
        assert_eq!([tag(end, true, 86.0), tag(end, false, 82.0)], ["+FIELD-K9", "+FIELD-K9"], "{end}");
    }
    assert_eq!(tag(316.0, false, 86.0), "+FIELD-K9");
}

#[test]
fn the_place_at_the_corner_of_a_frame_drawn_whole_holds_in_it() {
    let tag = |dashed: bool, at: (f64, f64), place: &str, size: (f64, f64)| {
        let mut s = framed(true, (20.0, 230.0));
        if dashed {
            s.0 += "[4 1 1 1] 0 d\n";
        }
        s.rect((290.0, 90.0), size);
        s.0 += "[] 0 d\n";
        s.device(310.0, 97.0, "-K9", ["A1", "A2"]).line((310.0, 102.0), (310.0, 200.0)).device(310.0, 205.0, "-R9", ["1", "2"]).text(at, place);
        let src = read(&file(&[s], None), "").unwrap();
        src.pages[0].placements.iter().map(|p| p.tag.clone()).find(|t| t.ends_with("-K9")).unwrap()
    };
    let (corner, above, large) = ((277.0, 91.5), (290.0, 89.0), (70.0, 60.0));
    assert_eq!([tag(true, corner, "+DOOR", large), tag(false, corner, "+DOOR", large), tag(true, above, "+DOOR", large)], ["+DOOR-K9"; 3]);
    // Above one drawn through, at one that is too low, and the name of a potential.
    assert_eq!([tag(false, above, "+DOOR", large), tag(true, corner, "+DOOR", (70.0, 14.0))], ["-K9"; 2]);
    for potential in ["+UB", "+PE", "+L1"] {
        assert_eq!([tag(true, corner, potential, large), tag(false, (281.0, 91.5), potential, large)], ["-K9"; 2], "{potential}");
    }
}

#[test]
fn a_device_in_a_box_drawn_as_a_rectangle_has_the_names_of_both() {
    for lines in [true, false] {
        for (name, tag) in [("-S20-S1", "-S20-S1"), ("-S21-S1", "-S1")] {
            let mut s = framed(true, (20.0, 230.0));
            if lines {
                s.sides((250.0, 60.0), (110.0, 60.0));
            } else {
                s.rect((250.0, 60.0), (110.0, 60.0));
            }
            s.text((243.0, 62.5), "-S20").line((290.0, 40.0), (290.0, 75.0)).line((290.0, 85.0), (290.0, 140.0)).device(290.0, 80.0, "-S1", ["1", "2"]);
            let mut other = framed(true, (20.0, 230.0));
            other.text((260.0, 60.0), name);
            assert_eq!(first_tags_behind(&[s, other], 212.0), [tag], "{lines} {name}");
        }
    }
}

#[test]
fn a_strip_in_a_box_keeps_its_tag_and_the_pins_of_a_plug_are_of_the_device() {
    // Four rings in a box with `-X1` beside the first of them. The conductors lead through them or end there.
    let read = |lines: bool, outer: bool, through: bool| {
        let mut s = framed(true, (20.0, 230.0));
        if lines {
            s.sides((250.0, 60.0), (110.0, 60.0));
        } else {
            s.rect((250.0, 60.0), (110.0, 60.0));
        }
        if outer {
            s.text((243.0, 62.5), "-S20");
        }
        for k in 0..4 {
            let x = 285.0 + 15.0 * f64::from(k);
            s.circle((x, 80.0), 0.6, "S").line((x, 80.6), (x, 140.0)).text((x + 1.2, 81.0), &format!("{}", k + 1));
            if through {
                s.line((x, 50.0), (x, 79.4));
            }
        }
        s.text((273.0, 81.0), "-X1");
        first_tags_behind(&[s], 212.0)
    };
    for outer in [true, false] {
        for lines in [true, false] {
            assert_eq!(read(lines, outer, true), ["-X1"; 4], "{lines} {outer}");
        }
    }
    assert_eq!(read(true, true, false), ["-S20"; 4]);
}

#[test]
fn a_conductor_that_ends_half_its_width_before_the_rings_leads_through_them() {
    let (r, width) = (0.5825, 0.233);
    // Pairs as above in lines of this width, which end `gap` before the circles; the edge of a box through the upper ones.
    let tags = |count: usize, gap: f64, far: f64, edge: bool| {
        let mut s = framed(true, (20.0, 230.0));
        s.0.insert_str(0, &format!("{:.4} w\n", width * MM));
        let (top, out) = (220.0, r + gap);
        let mut want = Vec::new();
        for k in 0..count {
            let x = 65.0 + 12.0 * k as f64;
            s.line((x, 200.0), (x, top - 2.3)).line((x, top - 2.3), (x, top - out)).line((x, top + out), (x, top + far - out)).line((x, top + far + out), (x, top + far + 2.3)).line((x, top + far + 2.3), (x, 245.0));
            for (strip, y) in [("A", top), ("P", top + far)] {
                s.circle((x, y), r, "S").line((x - 0.7, y + 0.7), (x + 0.7, y - 0.7)).text((x + 1.5, y + 0.9), &format!("{}{strip}1", 7 - k));
                want.push(format!("{}{strip}1", 7 - k));
            }
            s.device(x, 195.0, &format!("-Q{k}"), ["1", "2"]).device(x, 250.0, &format!("-R{k}"), ["1", "2"]);
        }
        if edge {
            s.0 += "[4 2] 0 d\n";
            s.line((55.0, top), (69.0 + 12.0 * count as f64, top));
            s.0 += "[] 0 d\n";
        }
        for c in ["F", "K", "Q", "R"] {
            s.0 = s.0.replace(&format!("(-{c}"), &format!("(4{c}"));
        }
        let src = read(&file(&[s], None), "").unwrap();
        let all = src.pages[0].placements.iter().filter(|q| q.at.0 > 50.0 && (203.0..242.0).contains(&q.at.1)).map(|q| q.tag.clone());
        want.sort();
        (all.collect::<std::collections::BTreeSet<_>>().into_iter().collect::<Vec<_>>(), want)
    };
    for count in [1, 3, 6] {
        for (gap, far) in [(width / 2.0, 2.097), (width, 2.097), (width / 2.0, 6.0), (width, 6.0)] {
            for edge in [false, true] {
                let (found, want) = tags(count, gap, far, edge);
                assert_eq!(found, want, "{count} {gap} {far} {edge}");
            }
        }
    }
    // A gap wider than the strokes: nothing shows that the conductor goes through.
    for gap in [0.35, 0.5] {
        assert_eq!(tags(1, gap, 2.097, false).0, [""], "{gap}");
    }
}

#[test]
fn a_bridge_in_a_row_has_the_tag_of_the_strip_and_never_that_of_a_device_above() {
    let (r, y) = (0.53, 225.0);
    let x = |k: usize| 60.0 + 6.0 * k as f64;
    // Rings with a line to the next one but after each third, a device above every second one. The tags in the row.
    let tags = |count: usize, row: &str, number: bool| {
        let mut s = framed(true, (20.0, 230.0));
        s.text((x(0) - 7.0, y + 0.9), row);
        for k in 0..count {
            s.circle((x(k), y), r, "S");
            if number {
                s.text((x(k) + 0.8, y - 1.4), &format!("{}", k + 1));
            }
            if k % 2 == 0 {
                s.line((x(k), y - r), (x(k), 200.0)).device(x(k), 195.0, &format!("-Q{k}"), ["2", "1"]);
            }
            if k % 3 < 2 && k + 1 < count {
                s.line((x(k) + r, y), (x(k + 1) - r, y));
            }
        }
        let src = read(&file(&[s], None), "").unwrap();
        src.pages[0].placements.iter().filter(|p| (p.at.1 - y).abs() < 5.0).map(|p| p.tag.clone()).collect::<Vec<_>>()
    };
    assert_eq!(tags(12, "-X1", true), ["-X1"; 4]);
    // Without numbers nothing says that the row goes on, and without a strip there is none.
    for (row, number) in [("-X1", false), ("", true), ("", false)] {
        let all = tags(12, row, number);
        assert!(!all.is_empty() && all.iter().all(|t| t.is_empty() || t == "-X1"), "{row} {number} {all:?}");
    }
    // A link of two rings beside its own tag is a device.
    assert_eq!(tags(2, "-S5", true), ["-S5"]);
}

#[test]
fn the_tag_of_a_strip_right_above_a_row_is_that_of_the_whole_row() {
    let (r, y) = (0.53, 225.0);
    let x = |k: usize| 60.0 + 12.0 * k as f64;
    // Rings with numbers and a device above or below each, the tag `dx` before the first one and `dy` above it.
    let tags = |(dx, dy): (f64, f64), above: bool, what: &str| {
        let mut s = framed(true, (20.0, 230.0));
        for k in 0..6 {
            s.circle((x(k), y), r, "S").text((x(k) + 0.8, if above { y + 2.8 } else { y - 1.4 }), &format!("{}", k + 1));
            if above {
                s.line((x(k), y - r), (x(k), 200.0)).device(x(k), 195.0, &format!("-Q{k}"), ["2", "1"]);
            } else {
                s.line((x(k), y + r), (x(k), 250.0)).device(x(k), 255.0, &format!("-R{k}"), ["1", "2"]);
            }
        }
        s.text((if what == "last" { x(5) - 2.5 } else { x(0) - dx }, y - dy), "-X1");
        match what {
            "symbol" => _ = s.rect((54.0, y - 12.0), (5.0, 8.0)).line((56.5, y - 12.0), (56.5, 200.0)).text((57.5, y - 13.0), "1"),
            "line" => _ = s.line((40.0, y - r - 0.3), (x(5) + 10.0, y - r - 0.3)),
            "strip" => _ = s.text((x(3) - 2.5, y - dy), "-X2"),
            _ => {}
        }
        let src = read(&file(&[s], None), "").unwrap();
        src.pages[0].placements.iter().filter(|p| (p.at.1 - y).abs() < 4.0).map(|p| p.tag.clone()).collect::<Vec<_>>()
    };
    for at in [(7.0, 1.0), (7.0, 1.5), (7.0, 2.0), (2.5, 1.5), (2.5, 2.0), (1.0, 2.0)] {
        for above in [true, false] {
            assert_eq!(tags(at, above, ""), ["-X1"; 6], "{at:?} {above}");
            // The tag of a symbol above it, of a box over the row or of a strip that starts later is not that of the row.
            for what in ["symbol", "line", "last"] {
                assert_ne!(tags(at, above, what), ["-X1"; 6], "{at:?} {above} {what}");
            }
            let two = tags(at, above, "strip");
            assert!(two[..3].iter().all(|t| t == "-X1") && two[3..].iter().all(|t| t != "-X1"), "{at:?} {above} {two:?}");
        }
    }
}

#[test]
fn rings_at_the_edge_of_a_device_drawn_from_ring_to_ring_join_no_conductors() {
    let (r, width) = (0.6004, 0.24);
    let out = r + width / 2.0;
    // The edge of a box in pieces that end half their width before the rings on it, a conductor from outside at each ring but
    // `unused`, `bent` ones as one path, maybe through two terminals with a slash. The nets that lead to two rings of the edge,
    // and the names of the terminals.
    let edge = |count: usize, pitch: f64, upright: bool, closed: bool, unused: usize, bent: bool, pairs: bool| {
        let mut s = framed(true, (20.0, 230.0));
        s.0.insert_str(0, &format!("{:.4} w\n", width * MM));
        let p = |along: f64, across: f64| if upright { (200.0 + across, 110.0 + along) } else { (200.0 + along, 130.0 + across) };
        let end = pitch * (count - 1) as f64;
        s.line(p(-7.0, 0.0), p(-out, 0.0)).line(p(end + out, 0.0), p(end + 7.0, 0.0));
        if closed {
            s.line(p(end + 7.0, 0.0), p(end + 7.0, 50.0)).line(p(-7.0, 0.0), p(-7.0, 50.0)).line(p(-7.0, 50.0), p(end + 7.0, 50.0));
        }
        for k in 0..count {
            let a = pitch * k as f64;
            s.circle(p(a, 0.0), r, "S");
            let t = p(a, 3.4);
            s.text((t.0, t.1 + 0.9), &format!("E51.{k}"));
            if k + 1 < count {
                s.line(p(a + out, 0.0), p(a + pitch - out, 0.0));
            }
            if k == unused {
                continue;
            }
            let mut from = -out;
            if pairs {
                for (strip, d) in [("A", -8.0), ("P", -10.1)] {
                    let c = p(a, d);
                    s.circle(c, r, "S").line((c.0 - 0.7, c.1 + 0.7), (c.0 + 0.7, c.1 - 0.7)).text((c.0 + 1.5, c.1 + 0.9), &format!("{}{strip}1", k + 1));
                }
                s.line(p(a, -out), p(a, -8.0 + out)).line(p(a, -8.0 - out), p(a, -10.1 + out));
                from = -10.1 - out;
            }
            if bent {
                let [a, b, c] = [p(a, from), p(a, -20.0 - k as f64), p(a + 30.0, -20.0 - k as f64)].map(|q| format!("{:.4} {:.4}", q.0 * MM, (HEIGHT - q.1) * MM));
                s.0 += &format!("{a} m {b} l {c} l S\n");
            } else {
                s.line(p(a, from), p(a, -40.0));
            }
        }
        for c in ["F", "K", "Q", "R"] {
            s.0 = s.0.replace(&format!("(-{c}"), &format!("(4{c}"));
        }
        let src = read(&file(&[s], None), "").unwrap();
        let placed = &src.pages[0].placements;
        let here = |i: usize| placed.get(i).is_some_and(|q| {
            let (along, across) = if upright { (q.at.1 - 110.0, q.at.0 - 200.0) } else { (q.at.0 - 200.0, q.at.1 - 130.0) };
            (-5.0..52.0).contains(&across) && (-9.0..end + 9.0).contains(&along)
        });
        let project = openecraft_import::output::project(&src).unwrap().0;
        let joined = Netlist::build(&project, true).nets.iter().filter(|n| n.pins.iter().filter(|q| here(q.sym)).count() > 1).count();
        let mut names: Vec<String> = placed.iter().map(|q| q.tag.clone()).filter(|t| t.ends_with("A1") || t.ends_with("P1")).collect();
        names.sort();
        (joined, names)
    };
    for upright in [true, false] {
        for (count, pitch, closed) in [(3, 4.8, true), (8, 4.8, true), (3, 4.8, false), (8, 4.8, false), (3, 9.0, true), (8, 9.0, true)] {
            for unused in [count, 1, 0] {
                for (bent, pairs) in [(false, false), (true, false), (false, true), (true, true)] {
                    assert_eq!(edge(count, pitch, upright, closed, unused, bent, pairs).0, 0, "{upright} {count} {pitch} {closed} {unused} {bent} {pairs}");
                }
            }
        }
    }
    // The terminals in the conductors that lead there have a name each.
    for bent in [false, true] {
        assert_eq!(edge(3, 12.0, false, true, 3, bent, true).1, ["1A1", "1P1", "2A1", "2P1", "3A1", "3P1"], "{bent}");
    }
}
