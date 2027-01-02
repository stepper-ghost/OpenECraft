//! Pages that repeat what the circuits show or list parts: diagrams of terminals, plugs, cables and devices, lists,
//! layouts and the first pages. Many are drawn with lines and symbols like a circuit; their title tells what they are.

use crate::page::{Document, Page, Text};

/// Where the title block is at most, from the lower edge, and the heading, as a share of the height.
const TITLE_BLOCK: f64 = 40.0;
const HEADING: f64 = 0.2;
/// The least height of the letters of a heading, and compared with the biggest there.
const LETTERS: f64 = 2.5;
const BIGGEST: f64 = 0.8;
/// At the edges, as a share of the width, stand the titles of the page before and the page after.
const EDGE: f64 = 0.12;
const LONGEST: usize = 70;
const SAME: f64 = 1.0;
/// So many numbers of a sheet or marks may stand before the name.
const BEFORE: usize = 3;

/// Names of such pages, without accents, as titles begin.
const REPORTS: &[&str] = &[
    "artikelstuckliste", "artikelsummenstuckliste", "assembly drawing", "betriebsmittelliste", "appliance list", "bill of material", "bornier", "borniers",
    "cabinet layout", "cable connection diagram", "cable diagram", "cable name", "cable overview", "connection list", "contents", "cover page", "cover sheet",
    "deckblatt", "device connection diagram", "device tag list", "diagrama de bornes", "door layout", "enclosure layout", "esquema de bornes", "floor plan",
    "gerateanschlussplan", "geratestuckliste", "grundriss", "implantation", "indice de paginas", "inhaltsverzeichnis", "inhoudsopgave", "kabelanschlussplan", "kabelname",
    "kabelplan", "kabelubersicht", "klemmenanschlussplan", "klemmenleistenplan", "klemmenleistenubersicht", "klemmenplan", "klemmenstroken",
    "klemmenstrook", "klemmenubersicht", "lageplan", "layout armadio", "legenda simboli", "lighting plan", "list of folios", "lista collegamenti", "lista collegamento", "lista de materiales",
    "lista stron", "liste des folios", "listwa zaciskowa", "listwy zaciskowe", "location diagram", "morsettiera", "morsettiere", "nom du cable",
    "nombre de cable", "nome cavo", "nomenclature", "onderdeellijst", "page de garde", "panel door layout", "panel layout", "parts list", "pin connection diagram",
    "plan de bornes", "plan de cables", "plan de masse", "plan des bornes", "planimetria", "plano de cables", "plano de conexiones de bornes",
    "plano de conexiones de dispositivos", "plc card overview", "plc rack layout", "plug diagram", "plug overview", "portada", "rack layout", "reflected ceiling plan",
    "regua de bornes", "schaltschrankaufbau", "schema allacciamento morsetti", "schemat zaciskow", "schrankaufbau", "site plan",
    "sommaire", "sps kartenubersicht", "steckerplan", "steckerubersicht", "strona tytulowa", "structure identifier overview", "stuckliste", "sub panel layout", "subpanel layout",
    "symbol list", "symbol overview", "symbols legend", "symbolubersicht", "table of contents", "terminal board", "terminal bord",
    "terminal connection diagram", "terminal diagram", "terminal strip", "terminal strip diagram", "terminal strip overview", "title page",
    "verbindungsliste",
];

/// Those of them that are just names of a terminal strip.
const STRIPS: &[&str] = &[
    "bornier", "borniers", "klemmenleistenplan", "klemmenplan", "klemmenstroken", "klemmenstrook", "listwa zaciskowa", "listwy zaciskowe", "morsettiera", "morsettiere",
    "regua de bornes", "terminal board", "terminal bord", "terminal strip",
];

/// Those that show no circuit even when nothing else is there: first pages, lists of contents and pictures of cabinets, doors
/// and buildings. Some stand on sheets of circuits as well, as the place where a conductor is earthed.
const PICTURES: &[&str] = &[
    "aufbauplan", "cabinet layout", "capa", "cover page", "cover sheet", "deckblatt", "door layout", "enclosure layout", "floor plan",
    "front view", "frontansicht", "grundriss", "inhaltsverzeichnis", "lageplan", "layout armadio", "lighting plan", "list of contents", "montageplatte",
    "mounting panel", "mounting plate", "page de garde", "panel front view", "panel layout", "placa de montagem", "placa de montaje", "plaque de montage", "portada", "quadro de cargas",
    "reflected ceiling plan", "schaltschrankaufbau", "schrankaufbau", "simbologia", "site plan", "strona tytulowa", "symbols legend", "tabela de conteudos",
    "table of contents", "title page", "titelblatt", "titelseite", "vista frontale",
];
/// Names of lists that also stand upright beside their table, in letters as large as a heading. Names of strips do so in circuits.
const UPRIGHT: [&str; 7] = ["connection list", "elenco collegamenti", "lista collegamenti", "lista collegamento", "lista de conexiones", "liste des connexions", "verbindungsliste"];

/// The bookmark of the page, its title or its heading is the name of such a page.
pub(super) fn is_report(doc: &Document, p: usize) -> bool {
    let upright = |t: &Text| (t.angle.abs() - 90.0).abs() < 0.5 && t.size >= LETTERS && begins_with(&t.text, &UPRIGHT) && !on_every_page(doc, t);
    is_named(doc, p, REPORTS) || doc.pages[p].texts.iter().any(upright)
}

/// Its title is the name of a terminal strip and it is no form of a program, which has its name as a heading.
pub(super) fn is_strip(doc: &Document, p: usize) -> bool {
    let page = &doc.pages[p];
    let heading = |t: &Text| t.at[1] <= HEADING * page.height && begins_with(&t.text, REPORTS);
    let others: Vec<&str> = REPORTS.iter().copied().filter(|n| !STRIPS.contains(n)).collect();
    is_named(doc, p, STRIPS) && !is_named(doc, p, &others) && !words(page).any(heading)
}

/// The same for a page that shows no circuit, whatever the other pages are.
pub(super) fn is_picture(doc: &Document, p: usize) -> bool {
    is_named(doc, p, PICTURES)
}

fn is_named(doc: &Document, p: usize, names: &[&str]) -> bool {
    if doc.bookmarks.iter().any(|b| b.page == Some(p) && begins_with(&b.title, names)) {
        return true;
    }
    let page = &doc.pages[p];
    let heading = |t: &Text| t.at[1] <= HEADING * page.height;
    let biggest = words(page).filter(|t| heading(t)).map(|t| t.size).fold(LETTERS, f64::max);
    words(page).any(|t| {
        let inside = t.at[0] >= EDGE * page.width && t.at[0] <= (1.0 - EDGE) * page.width;
        let title = t.at[1] >= page.height - TITLE_BLOCK && inside || heading(t) && t.size >= LETTERS && t.size >= BIGGEST * biggest;
        title && t.text.chars().count() <= LONGEST && begins_with(&t.text, names) && !on_every_page(doc, t)
    })
}

fn words(page: &Page) -> impl Iterator<Item = &Text> {
    page.texts.iter().filter(|t| t.angle.abs() < 0.5 && t.text.trim().chars().count() > 3 && t.text.chars().any(char::is_alphabetic))
}

/// It belongs to the form then.
fn on_every_page(doc: &Document, t: &Text) -> bool {
    let same = |u: &Text| u.text == t.text && (u.at[0] - t.at[0]).abs() <= SAME && (u.at[1] - t.at[1]).abs() <= SAME;
    doc.pages.len() > 1 && doc.pages.iter().all(|p| p.texts.iter().any(same))
}

fn begins_with(s: &str, names: &[&str]) -> bool {
    let plain: String = s.to_lowercase().chars().map(plain).collect();
    let words: Vec<&str> = plain.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let marks = words.iter().take(BEFORE).take_while(|w| w.chars().count() <= 2 || w.contains(|c: char| c.is_ascii_digit())).count();
    names.iter().any(|r| r.split(' ').enumerate().all(|(k, w)| words.get(marks + k) == Some(&w)))
}

/// So many addresses at least, and more of them than this for each name of a device.
const ADDRESSES: usize = 4;
const TO_A_DEVICE: usize = 4;
/// How a network of a program begins, without accents, with its number behind it.
const NETWORKS: [&str; 8] = ["net", "network", "netzwerk", "reseau", "segmento", "segment", "rung", "rete"];

/// The ladder program of a controller, drawn with contacts and coils between two rails like a circuit: headings with the
/// numbers of its networks, and the addresses of inputs, outputs and memory instead of devices. A circuit with the
/// addresses of its controller has devices, and one drawn as a ladder relays.
pub(super) fn is_program(page: &Page) -> bool {
    let texts = || page.texts.iter().map(|t| t.text.trim());
    let heading = |s: &str| {
        let plain: String = s.to_lowercase().chars().map(plain).collect();
        let mut words = plain.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty());
        words.next().is_some_and(|w| NETWORKS.contains(&w)) && words.next().is_some_and(|w| w.len() <= 4 && w.bytes().all(|b| b.is_ascii_digit()))
    };
    let addresses = texts().filter(|s| is_address(s)).count();
    let devices = texts().filter(|s| !is_address(s) && (super::is_device(s) || crate::tags::whole_tag(s))).count();
    addresses >= ADDRESSES && addresses > TO_A_DEVICE * devices && texts().any(heading)
}

/// `I0.0`, `%MW10`, `I:1/0`, `P00020`: a letter and a place with its bit, a sign before it, or at least four digits that
/// begin with a zero, the last one hexadecimal.
fn is_address(s: &str) -> bool {
    let digits = |s: &str, most: usize| (1..=most).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit());
    let bit = |s: &str, sign: char| s.split_once(sign).is_some_and(|(place, bit)| digits(place, 4) && digits(bit, 2));
    let signed = s.strip_prefix('%');
    let s = signed.unwrap_or(s);
    let Some(rest) = s.strip_prefix(|c: char| c.is_ascii_uppercase()) else { return false };
    let wide = rest.strip_prefix(['X', 'B', 'W', 'D']).unwrap_or(rest);
    let of_file = rest.split_once(':').is_some_and(|(file, r)| (file.is_empty() || digits(file, 3)) && (bit(r, '/') || bit(r, '.')));
    let long = rest.starts_with('0') && (4..=6).contains(&rest.len()) && rest.strip_suffix(|c: char| c.is_ascii_digit() || ('A'..='F').contains(&c)).is_some_and(|r| digits(r, 5));
    signed.is_some() && (digits(wide, 5) || bit(wide, '.')) || s.starts_with(['I', 'Q', 'M', 'E', 'A']) && bit(rest, '.') || of_file || long
}

/// Without its accent.
fn plain(c: char) -> char {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ą' => 'a',
        'ç' | 'ć' | 'č' => 'c',
        'è' | 'é' | 'ê' | 'ë' | 'ę' | 'ě' => 'e',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'ł' => 'l',
        'ñ' | 'ń' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
        'ś' | 'š' => 's',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        'ź' | 'ż' | 'ž' => 'z',
        _ => c,
    }
}
