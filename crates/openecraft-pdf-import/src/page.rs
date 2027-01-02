//! What the pages of a PDF file show, freed of how PDF says it: paths, texts, pictures and links in
//! millimetres from the upper left corner of the sheet, y downwards, angles clockwise.

pub type Point = [f64; 2];
/// `[x0, y0, x1, y1]`, the upper left and the lower right corner.
pub type Rect = [f64; 4];
pub type Rgb = [u8; 3];

pub fn dist(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

pub fn round_to(v: f64, digits: i32) -> f64 {
    let f = 10f64.powi(digits);
    let r = (v * f).round() / f;
    if r == 0.0 {
        0.0
    } else {
        r
    }
}

/// The smallest rectangle around points; `None` without any.
pub fn bounds(points: impl IntoIterator<Item = Point>) -> Option<Rect> {
    points.into_iter().fold(None, |r: Option<Rect>, [x, y]| {
        Some(match r {
            None => [x, y, x, y],
            Some(r) => [r[0].min(x), r[1].min(y), r[2].max(x), r[3].max(y)],
        })
    })
}

pub fn union(a: Rect, b: Rect) -> Rect {
    [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
}

/// `inner` lies within `outer`, `slack` beyond its edges allowed.
pub fn within(inner: Rect, outer: Rect, slack: f64) -> bool {
    outer[0] - slack <= inner[0] && inner[2] <= outer[2] + slack && outer[1] - slack <= inner[1] && inner[3] <= outer[3] + slack
}

pub fn holds(r: Rect, p: Point, slack: f64) -> bool {
    r[0] - slack <= p[0] && p[0] <= r[2] + slack && r[1] - slack <= p[1] && p[1] <= r[3] + slack
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    pub color: Rgb,
    /// Millimetres; 0 is a hairline.
    pub width: f64,
    pub dash: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Segment {
    Line(Point, Point),
    Rect(Point, Point),
    Circle { c: Point, r: f64 },
    /// From `a` to `b` with growing angle, degrees.
    Arc { c: Point, a: Point, b: Point, r: f64, start: f64, end: f64 },
    Bezier([Point; 4]),
}

impl Segment {
    pub fn points_mut(&mut self) -> Vec<&mut Point> {
        match self {
            Segment::Line(a, b) | Segment::Rect(a, b) => vec![a, b],
            Segment::Circle { c, .. } => vec![c],
            Segment::Arc { c, a, b, .. } => vec![c, a, b],
            Segment::Bezier(p) => p.iter_mut().collect(),
        }
    }

    /// Where the segment starts and ends; none for closed ones.
    pub fn ends(&self) -> Option<(Point, Point)> {
        match self {
            Segment::Line(a, b) | Segment::Arc { a, b, .. } => Some((*a, *b)),
            Segment::Bezier(p) => Some((p[0], p[3])),
            _ => None,
        }
    }

    /// Its extent; that of the control points for Bézier curves.
    pub fn bounds(&self) -> Rect {
        match self {
            Segment::Line(a, b) | Segment::Rect(a, b) => [a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1])],
            Segment::Circle { c, r } => [c[0] - r, c[1] - r, c[0] + r, c[1] + r],
            Segment::Arc { c, a, b, r, start, end } => {
                let mut points = vec![*a, *b];
                let mut k = (start / 90.0).ceil() * 90.0;
                while k < *end {
                    points.push([c[0] + r * k.to_radians().cos(), c[1] + r * k.to_radians().sin()]);
                    k += 90.0;
                }
                bounds(points).unwrap_or_default()
            }
            Segment::Bezier(p) => bounds(*p).unwrap_or_default(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Path {
    pub segments: Vec<Segment>,
    pub stroke: Option<Stroke>,
    /// How far its lines reach beyond their ends in print, millimetres: half the pen with round or square caps.
    pub cap: f64,
    pub fill: Option<Rgb>,
    /// The form object or layer it belongs to; empty for the page itself.
    pub group: String,
    /// What its layer says about it.
    pub role: crate::layers::Role,
    /// A line of the form around the drawing: no conductor, but the lines of a table end at it.
    pub form: bool,
    /// Its place in the drawing order.
    pub z: usize,
}

impl Path {
    pub fn bounds(&self) -> Option<Rect> {
        self.segments.iter().map(Segment::bounds).reduce(union)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Text {
    pub text: String,
    /// The start of its baseline.
    pub at: Point,
    /// Size of the letters.
    pub size: f64,
    pub width: f64,
    pub angle: f64,
    pub color: Rgb,
    pub font: String,
    /// The characters come from the file and are not guessed.
    pub sure: bool,
    pub bold: bool,
    pub italic: bool,
    /// Neither filled nor outlined, as the text layer over a scan.
    pub hidden: bool,
    pub group: String,
    pub role: crate::layers::Role,
    pub z: usize,
}

impl Text {
    /// The upright rectangle around it, a fifth of its size below the baseline.
    pub fn bounds(&self) -> Rect {
        let (s, c) = self.angle.to_radians().sin_cos();
        let h = self.size;
        let corner = |dx: f64, dy: f64| [self.at[0] + dx * c - dy * s, self.at[1] + dx * s + dy * c];
        bounds([corner(0.0, 0.2 * h), corner(self.width, 0.2 * h), corner(self.width, -0.8 * h), corner(0.0, -0.8 * h)]).unwrap_or_default()
    }

    /// Where its baseline ends.
    pub fn end(&self) -> Point {
        let (s, c) = self.angle.to_radians().sin_cos();
        [self.at[0] + self.width * c, self.at[1] + self.width * s]
    }
}

#[derive(Clone, Debug, Default)]
pub struct Picture {
    pub bounds: Rect,
    /// Upper left, upper right, lower right and lower left corner when it is turned or mirrored.
    pub corners: Option<[Point; 4]>,
    /// `png` or `jpg`; empty when it could not be unpacked.
    pub format: &'static str,
    /// The same for each time the file draws it.
    pub data: std::sync::Arc<Vec<u8>>,
    pub pixels: (usize, usize),
    pub z: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Link {
    pub bounds: Rect,
    /// Index of the page it leads to.
    pub page: Option<usize>,
    pub at: Option<Point>,
    pub frame: Option<Rect>,
    pub uri: String,
}

#[derive(Clone, Debug, Default)]
pub struct Page {
    pub width: f64,
    pub height: f64,
    /// Its label in the file.
    pub label: String,
    pub paths: Vec<Path>,
    pub texts: Vec<Text>,
    pub pictures: Vec<Picture>,
    pub links: Vec<Link>,
    /// (Nearly) nothing but a picture: a scan.
    pub scan: bool,
    /// Too many lines over each other to recognise anything in them: a drawing alone.
    pub crowded: bool,
    /// Line widths the document draws symbols with, but no conductors, in thousandths of a millimetre.
    pub symbol_widths: Vec<i64>,
    /// Line widths whose long lines on this page are all those of the form, which other pages have at the same places.
    pub form_widths: Vec<i64>,
    /// Line widths of conductors whose ends show what they are, on a page where only the form or boxes seemed to have any.
    pub wire_widths: Vec<i64>,
    /// Line widths of conductors as counted before the lines of the form were left out; empty when none were.
    pub counted_widths: Vec<i64>,
    /// Where conductors meet that the document draws with a slant: joints on purpose. Twice where two
    /// slants lead to one place, to the branches on both sides of a conductor.
    pub joints: Vec<Point>,
}

#[derive(Clone, Debug, Default)]
pub struct Bookmark {
    pub title: String,
    pub page: Option<usize>,
    pub level: usize,
}

/// A file attached to the PDF file.
#[derive(Clone, Debug, Default)]
pub struct Attachment {
    pub name: String,
    pub data: Vec<u8>,
}

/// What kind of thing a note says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum NoteKind {
    Missing,
    GraphicOnly,
    Different,
    Info,
}

#[derive(Clone, Debug)]
pub struct Note {
    pub kind: NoteKind,
    pub text: String,
    pub page: Option<usize>,
    pub count: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Document {
    pub pages: Vec<Page>,
    pub bookmarks: Vec<Bookmark>,
    pub attachments: Vec<Attachment>,
    /// Title, author, creator, producer, …
    pub info: std::collections::BTreeMap<String, String>,
    pub notes: Vec<Note>,
    /// The numbers of the pages the file names but does not hold.
    pub lost: Vec<usize>,
}
