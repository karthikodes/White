//! Drawing freely: the fields for it, and a drawing as SVG. Reading is in `free/read.rs`, writing in `free/write.rs`. See FREE.md.
//! The page has the same measures in `web/src/free.ts`; a test keeps the two equal.

mod read;
mod write;

pub use read::plan;
pub use write::piece;

use crate::look::{Role, look, plain_face};
use crate::model::{Align, Board, Font, Item, Kind, LIMIT, Rect};
use serde_json::Value;
use std::str::FromStr;
use svgtypes::{SimplePathSegment, SimplifyingPathParser};

/// So many numbers a path may have.
pub const MOST_NUMBERS: usize = 20_000;

/// A number with so many decimals at most, and none that say nothing.
pub fn short(v: f64, decimals: usize) -> String {
    let s = format!("{v:.decimals$}");
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.') } else { &s };
    if s == "-0" { "0".into() } else { s.into() }
}
pub fn tenth(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

// Colours

/// A colour with a name of White's stays a name and follows the look. All others are what CSS says, also with some transparency.
pub fn colour(word: &str) -> Option<String> {
    let w = word.trim().to_lowercase();
    if look().colors.contains(&w) {
        return Some(w);
    }
    if w == "none" || w == "transparent" {
        return Some("none".into());
    }
    let c = svgtypes::Color::from_str(&w).ok()?;
    Some(match c.alpha {
        0 => "none".into(),
        255 => format!("#{:02x}{:02x}{:02x}", c.red, c.green, c.blue),
        a => format!("#{:02x}{:02x}{:02x}{a:02x}", c.red, c.green, c.blue),
    })
}
fn words<'a>(field: &str, v: &'a Value) -> Result<&'a str, String> {
    match v {
        Value::Null => Ok(""),
        Value::String(s) if s.len() < 400 => Ok(s.trim()),
        _ => Err(format!("`{field}` must be words, not {}", crate::change::short(&v.to_string(), 40))),
    }
}
pub fn read_fill(v: &Value) -> Result<String, String> {
    let w = words("fill", v)?;
    if w.is_empty() { Ok(String::new()) } else { colour(w).ok_or_else(|| format!("`fill` must be a colour or none, not \"{w}\"")) }
}

/// How an edge or a stroke looks.
#[derive(Clone, Debug, PartialEq)]
pub struct Pen {
    pub color: String,
    pub width: f64,
    pub dash: Vec<f64>,
    pub round: bool,
}
impl Pen {
    pub fn words(&self) -> String {
        if self.color == "none" || self.width <= 0.0 {
            return "none".into();
        }
        let dash: String = self.dash.iter().map(|d| format!(" {}", short(*d, 1))).collect();
        format!("{} {}{dash}{}", self.color, short(self.width, 2), if self.round { " round" } else { "" })
    }
    /// `None` for no line at all.
    pub fn of(words: &str) -> Option<Pen> {
        let mut parts = words.split_whitespace();
        let color = colour(parts.next()?).filter(|c| c != "none")?;
        let mut pen = Pen { color, width: 1.0, dash: vec![], round: false };
        for (k, p) in parts.enumerate() {
            match p {
                "round" => pen.round = true,
                "dashed" => pen.dash = vec![12.0, 10.0],
                _ => {
                    let n = p.trim_end_matches("px").parse::<f64>().ok().filter(|n| n.is_finite() && (0.0..=10_000.0).contains(n))?;
                    if k == 0 { pen.width = (n.min(1000.0) * 100.0).round() / 100.0 } else if pen.dash.len() < 16 { pen.dash.push(tenth(n)) }
                }
            }
        }
        if pen.dash.iter().all(|d| *d <= 0.0) {
            pen.dash.clear();
        }
        Some(pen)
    }
}
pub fn read_pen(v: &Value) -> Result<String, String> {
    let w = words("line", v)?;
    if w.is_empty() || w == "none" {
        return Ok(w.into());
    }
    if w.split_whitespace().next().and_then(colour).as_deref() == Some("none") {
        return Ok("none".into());
    }
    Pen::of(w).map(|p| p.words()).ok_or_else(|| format!("`line` is a colour, a width and maybe dashes, as in \"#5B9DFF 3 12 10\", not \"{w}\""))
}

// Letters

pub fn read_letters(v: &Value) -> Result<String, String> {
    let said = match v {
        Value::Number(n) => n.to_string(),
        _ => words("letters", v)?.to_lowercase(),
    };
    if said.is_empty() {
        return Ok(said);
    }
    let mut parts = said.split_whitespace();
    let size = parts.next().and_then(|p| p.trim_end_matches("px").parse::<f64>().ok()).filter(|n| n.is_finite() && (0.5..=4000.0).contains(n));
    let weight = parts.next().map_or(Some(400), weight);
    match (size, weight) {
        (Some(s), Some(w)) => Ok(format!("{} {w}", short(s, 1))),
        _ => Err(format!("`letters` are a size and a weight, as in \"35 700\", not \"{said}\"")),
    }
}
/// A weight as CSS says it, in the steps there are: the letters have no others.
pub fn weight(word: &str) -> Option<u32> {
    Some(match word.trim() {
        "normal" | "regular" | "lighter" => 400,
        "medium" => 500,
        "bold" | "bolder" | "semibold" => 700,
        w => match w.parse::<f64>().ok().filter(|n| (1.0..=1000.0).contains(n))? {
            n if n < 450.0 => 400,
            n if n < 550.0 => 500,
            _ => 700,
        },
    })
}
/// Size and weight, where an item says them.
pub fn letters(item: &Item) -> Option<(f64, u32)> {
    let (size, weight) = item.letters.split_once(' ')?;
    Some((size.parse().ok()?, weight.parse().ok()?))
}
/// What words of a weight are, as far as their letters go.
pub fn role(weight: u32) -> Role {
    match weight {
        0..450 => Role::Words,
        450..550 => Role::Label,
        _ => Role::Name,
    }
}
/// How wide the longest line is, on an even tenth so that the middle is on a tenth, too.
pub fn wide(text: &str, size: f64, weight: u32, font: Font) -> f64 {
    // Whoever writes SVG counts on letters as wide as those of Arial and Helvetica. Ours give way a little where they are wider.
    let f = if font == Font::Plain { crate::look::face(if weight < 600 { "svg-400" } else { "svg-700" }) } else { plain_face(font, role(weight), false) };
    let most = text.split('\n').map(|l| l.chars().map(|c| f.letter(c)).sum::<f64>()).fold(0.0, f64::max) * size;
    ((most * 5.0 - 0.001).ceil() / 5.0).max(0.2)
}
/// From the top of a line to where its letters stand.
pub fn foot(size: f64) -> f64 {
    tenth(size * ((look().line_height - 1.2) / 2.0 + 0.93))
}
pub fn high(text: &str, size: f64) -> f64 {
    tenth(text.split('\n').count() as f64 * size * look().line_height)
}
/// Where a line of text hangs: its left end, its middle or its right end.
pub fn hang(item: &Item) -> f64 {
    match item.align {
        Some(Align::Center) => item.x + item.w / 2.0,
        Some(Align::Right) => item.x + item.w,
        _ => item.x,
    }
}
/// After its words or its letters changed: as large as they are, and hanging where it did.
pub fn refit(item: &mut Item) {
    let Some((size, weight)) = letters(item).filter(|_| item.is_literal()) else { return };
    let at = hang(item);
    item.w = wide(&item.text, size, weight, item.font);
    item.h = high(&item.text, size);
    item.x = tenth(match item.align { Some(Align::Center) => at - item.w / 2.0, Some(Align::Right) => at - item.w, _ => at });
}

// Paths

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seg {
    M(f64, f64),
    L(f64, f64),
    C(f64, f64, f64, f64, f64, f64),
    Z,
}
/// A path in straight and curved lines, all in absolute numbers. As in a browser, what comes after a mistake is left out: then the second is true.
pub fn segments(d: &str) -> Result<(Vec<Seg>, bool), String> {
    let (mut out, mut at, mut count) = (vec![], (0.0, 0.0), 0);
    for s in SimplifyingPathParser::from(d) {
        let Ok(s) = s else { return Ok((out, true)) };
        let seg = match s {
            SimplePathSegment::MoveTo { x, y } => Seg::M(x, y),
            SimplePathSegment::LineTo { x, y } => Seg::L(x, y),
            SimplePathSegment::CurveTo { x1, y1, x2, y2, x, y } => Seg::C(x1, y1, x2, y2, x, y),
            SimplePathSegment::Quadratic { x1, y1, x, y } => {
                let third = |a: f64, b: f64| a + (b - a) * 2.0 / 3.0;
                Seg::C(third(at.0, x1), third(at.1, y1), third(x, x1), third(y, y1), x, y)
            }
            SimplePathSegment::ClosePath => Seg::Z,
        };
        let numbers: &[f64] = match &seg {
            Seg::M(x, y) | Seg::L(x, y) => {
                at = (*x, *y);
                &[*x, *y]
            }
            Seg::C(a, b, c, d, x, y) => {
                at = (*x, *y);
                &[*a, *b, *c, *d, *x, *y]
            }
            Seg::Z => &[],
        };
        if numbers.iter().any(|n| !n.is_finite() || n.abs() > LIMIT) {
            return Err("a path goes too far away".into());
        }
        count += numbers.len();
        if count > MOST_NUMBERS {
            return Err(format!("a path has more than {MOST_NUMBERS} numbers"));
        }
        out.push(seg);
    }
    Ok((out, false))
}
pub fn through(segments: &[Seg], by: impl Fn(f64, f64) -> (f64, f64)) -> Vec<Seg> {
    let all = segments.iter().map(|s| match *s {
        Seg::M(x, y) => { let p = by(x, y); Seg::M(p.0, p.1) }
        Seg::L(x, y) => { let p = by(x, y); Seg::L(p.0, p.1) }
        Seg::C(a, b, c, d, x, y) => { let (p, q, r) = (by(a, b), by(c, d), by(x, y)); Seg::C(p.0, p.1, q.0, q.1, r.0, r.1) }
        Seg::Z => Seg::Z,
    });
    all.collect()
}
/// The path as words. `brief` says straight lines along an axis with H and V.
pub fn path_words(segments: &[Seg], brief: bool) -> String {
    let n = |v: f64| short(v, 2);
    let (mut out, mut at) = (String::new(), (f64::NAN, f64::NAN));
    let mut start = at;
    for s in segments {
        match *s {
            Seg::M(x, y) => { out += &format!("M{} {}", n(x), n(y)); at = (x, y); start = at; }
            Seg::L(x, y) => {
                out += &if brief && n(y) == n(at.1) { format!("H{}", n(x)) } else if brief && n(x) == n(at.0) { format!("V{}", n(y)) } else { format!("L{} {}", n(x), n(y)) };
                at = (x, y);
            }
            Seg::C(a, b, c, d, x, y) => { out += &format!("C{} {} {} {} {} {}", n(a), n(b), n(c), n(d), n(x), n(y)); at = (x, y); }
            Seg::Z => { out.push('Z'); at = start; }
        }
    }
    out
}
pub fn read_path(v: &Value) -> Result<String, String> {
    let d = match v {
        Value::Null => return Ok(String::new()),
        Value::String(s) if s.len() <= 400_000 => s,
        _ => return Err("`path` must be the words of a path".into()),
    };
    if d.trim().is_empty() {
        return Ok(String::new());
    }
    let (all, _) = segments(d)?;
    if all.len() < 2 { Err("`path` must be a path such as M0 0L50 50".into()) } else { Ok(path_words(&all, false)) }
}
/// How far a path reaches, with the bellies of its curves.
pub fn reach(segments: &[Seg]) -> Rect {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    let mut add = |x: f64, y: f64| (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
    let mut at = (0.0, 0.0);
    let mut start = at;
    for (k, s) in segments.iter().enumerate() {
        match *s {
            // One that nothing is drawn from does not count.
            Seg::M(x, y) => {
                (at, start) = ((x, y), (x, y));
                if segments.get(k + 1).is_some_and(|n| !matches!(n, Seg::M(..))) { add(x, y) }
            }
            Seg::L(x, y) => { at = (x, y); add(x, y) }
            Seg::C(a, b, c, d, x, y) => {
                for t in turns(at.0, a, c, x).into_iter().chain(turns(at.1, b, d, y)) {
                    let u = 1.0 - t;
                    let of = |p: f64, q: f64, r: f64, s: f64| u * u * u * p + 3.0 * u * u * t * q + 3.0 * u * t * t * r + t * t * t * s;
                    add(of(at.0, a, c, x), of(at.1, b, d, y));
                }
                at = (x, y);
                add(x, y);
            }
            Seg::Z => at = start,
        }
    }
    if x0.is_finite() { Rect::new(x0, y0, x1 - x0, y1 - y0) } else { Rect::new(0.0, 0.0, 0.0, 0.0) }
}
/// Where a curve turns back in one direction.
fn turns(p: f64, q: f64, r: f64, s: f64) -> Vec<f64> {
    let (a, b, c) = (3.0 * (s - 3.0 * r + 3.0 * q - p), 6.0 * (r - 2.0 * q + p), 3.0 * (q - p));
    let all = if a.abs() < 1e-9 {
        if b.abs() < 1e-9 { vec![] } else { vec![-c / b] }
    } else {
        let d = b * b - 4.0 * a * c;
        if d < 0.0 { vec![] } else { vec![(-b + d.sqrt()) / (2.0 * a), (-b - d.sqrt()) / (2.0 * a)] }
    };
    all.into_iter().filter(|t| *t > 0.0 && *t < 1.0).collect()
}
/// A path from its own corner on, with where that is and how large it is.
pub fn from_corner(segments: &[Seg]) -> (Rect, String) {
    let r = reach(segments);
    let (x, y) = (tenth(r.x), tenth(r.y));
    (Rect::new(x, y, tenth(r.w), tenth(r.h)), path_words(&through(segments, |a, b| (a - x, b - y)), false))
}
/// The path of an item where it lies on the board, as large as somebody pulled it.
pub fn on_board(item: &Item) -> Vec<Seg> {
    let Ok((all, _)) = segments(&item.path) else { return vec![] };
    let own = reach(&all);
    let much = |is: f64, was: f64| if was < 0.05 || (is - was).abs() < 0.11 { 1.0 } else { is / was };
    let (sx, sy) = (much(item.w, own.w), much(item.h, own.h));
    through(&all, |x, y| (item.x + x * sx, item.y + y * sy))
}

// The room of a piece, and of a drawing

/// With half of its edge.
pub fn room(item: &Item) -> Rect {
    let line = Pen::of(&item.line).map_or(0.0, |p| p.width / 2.0);
    item.rect().grow(line)
}

impl Board {
    /// The pieces of a drawing have no inside of their own.
    pub fn is_piece(&self, id: &str) -> bool {
        self.get(id).is_some_and(|i| self.drawing_of(i).is_some())
    }
    /// The drawing something is a piece of.
    pub fn drawing_of(&self, item: &Item) -> Option<&Item> {
        self.get(item.inside.as_deref()?).filter(|d| d.kind == Kind::Drawing)
    }
    pub fn pieces_of(&self, id: &str) -> Vec<&Item> {
        let mut all: Vec<&Item> = self.items.values().filter(|i| i.inside.as_deref() == Some(id)).collect();
        all.sort_by(|a, b| a.z.cmp(&b.z).then_with(|| a.id.cmp(&b.id)));
        all
    }
    pub fn has_drawings(&self) -> bool {
        self.items.values().any(|i| i.kind == Kind::Drawing)
    }
}
/// Where the 0,0 of a drawing lies on its level.
pub fn origin(drawing: &Item) -> (f64, f64) {
    let s = drawing.start.unwrap_or([0.0, 0.0]);
    (tenth(drawing.x - s[0]), tenth(drawing.y - s[1]))
}
/// The block of a drawing is as large as its pieces, and its 0,0 stays where it is. False when it has none.
pub fn enclose<'a>(drawing: &mut Item, pieces: impl IntoIterator<Item = &'a Item>) -> bool {
    let rooms: Vec<Rect> = pieces.into_iter().map(room).collect();
    let Some(r) = Rect::around(&rooms) else { return false };
    let (ox, oy) = origin(drawing);
    let (x, y) = (tenth(r.x), tenth(r.y));
    drawing.start = Some([x, y]);
    (drawing.x, drawing.y) = (tenth(ox + x), tenth(oy + y));
    (drawing.w, drawing.h) = (tenth(r.w), tenth(r.h));
    true
}
