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
    "artikelstuckliste", "artikelsummenstuckliste", "betriebsmittelliste", "appliance list", "bill of material", "bornier", "borniers",
    "cabinet layout", "cable connection diagram", "cable diagram", "cable name", "cable overview", "connection list", "cover page", "cover sheet",
    "deckblatt", "device connection diagram", "device tag list", "diagrama de bornes", "door layout", "enclosure layout", "esquema de bornes", "floor plan",
    "gerateanschlussplan", "geratestuckliste", "grundriss", "implantation", "indice de paginas", "inhaltsverzeichnis", "inhoudsopgave", "kabelanschlussplan", "kabelname",
    "kabelplan", "kabelubersicht", "klemmenanschlussplan", "klemmenleistenplan", "klemmenleistenubersicht", "klemmenplan", "klemmenstroken",
    "klemmenstrook", "klemmenubersicht", "lageplan", "layout armadio", "legenda simboli", "lighting plan", "list of folios", "lista de materiales",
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

/// Those that show no circuit even when nothing else is there: first pages, lists of contents and pictures of cabinets, doors
/// and buildings. Some stand on sheets of circuits as well, as the place where a conductor is earthed.
const PICTURES: &[&str] = &[
    "aufbauplan", "cabinet layout", "capa", "cover page", "cover sheet", "deckblatt", "door layout", "enclosure layout", "floor plan",
    "front view", "frontansicht", "grundriss", "inhaltsverzeichnis", "lageplan", "layout armadio", "lighting plan", "list of contents", "montageplatte",
    "mounting panel", "mounting plate", "page de garde", "panel front view", "panel layout", "placa de montagem", "placa de montaje", "plaque de montage", "portada", "quadro de cargas",
    "reflected ceiling plan", "schaltschrankaufbau", "schrankaufbau", "simbologia", "site plan", "strona tytulowa", "symbols legend", "tabela de conteudos",
    "table of contents", "title page", "titelblatt", "titelseite", "vista frontale",
];
/// Texts that go on in one another stand so close, in heights of their letters: some programs write a name in pieces.
const PIECES: f64 = 0.2;

/// The bookmark of the page, its title or its heading is the name of such a page.
pub(super) fn is_report(doc: &Document, p: usize) -> bool {
    is_named(doc, p, REPORTS)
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
        title && !on_every_page(doc, t) && {
            let text = whole(page, t);
            text.chars().count() <= LONGEST && begins_with(&text, names)
        }
    })
}

fn words(page: &Page) -> impl Iterator<Item = &Text> {
    page.texts.iter().filter(|t| t.angle.abs() < 0.5 && t.text.trim().chars().count() > 3 && t.text.chars().any(char::is_alphabetic))
}

/// A text and what goes on right behind it on its line.
fn whole(page: &Page, t: &Text) -> String {
    let (mut text, mut end) = (t.text.clone(), t.at[0] + t.width);
    while let Some(next) = page.texts.iter().find(|n| n.angle.abs() < 0.5 && n.at[0] > t.at[0] && (n.at[1] - t.at[1]).abs() <= 0.05 * t.size && (n.size - t.size).abs() <= 0.05 * t.size && (n.at[0] - end).abs() <= PIECES * t.size && n.at[0] + n.width > end) {
        text.push_str(&next.text);
        end = next.at[0] + next.width;
    }
    text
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
