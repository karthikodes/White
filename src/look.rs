//! Sizes and letter widths. The page reads the same files, so both draw alike. Colours are in `paint.rs`.

use crate::draw::layers;
use crate::model::{Font, Item, Kind, Rect, Shape, Size, Style};
use crate::rich;
use crate::table;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Look {
    pub line_height: f64,
    /// Letter sizes for a box, for running words and tables, and for the small words on arrows and over sections.
    pub sizes: HashMap<String, HashMap<String, f64>>,
    /// Letter sizes of the short lines under the name in a box.
    pub under: HashMap<String, f64>,
    pub colors: Vec<String>,
    pub aliases: HashMap<String, String>,
    /// The drawing of each sign, on a square of 24.
    pub meanings: HashMap<String, String>,
    pub done: String,
    pub states: HashMap<String, String>,
    pub hurts: String,
    pub open: Vec<String>,
}

pub fn look() -> &'static Look {
    static LOOK: OnceLock<Look> = OnceLock::new();
    LOOK.get_or_init(|| serde_json::from_str(include_str!("../shared/look.json")).expect("shared/look.json"))
}

/// What some words are for. The look decides which letters they get.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// The name in a box, and the first cell of a row.
    Name,
    /// The short line under it.
    Under,
    Words,
    Heading,
    /// On arrows and over sections.
    Label,
    /// The first row of a table.
    Head,
    /// A cell that hurts.
    Hurts,
}

#[derive(Deserialize)]
struct Letters {
    letters: String,
    faces: HashMap<String, Widths>,
}
#[derive(Deserialize)]
struct Widths {
    up: f64,
    down: f64,
    #[serde(default)]
    wide: Vec<f64>,
    #[serde(default)]
    every: f64,
}
/// One font file: how wide its letters are, and how far they reach up and down, all for a letter size of 1.
pub struct Face {
    pub name: String,
    pub up: f64,
    pub down: f64,
    near: Vec<f64>,
    far: HashMap<char, f64>,
}
impl Face {
    pub fn letter(&self, c: char) -> f64 {
        // An icon between words.
        if rich::is_icon(c) {
            return rich::ICON;
        }
        let known = if (c as usize) < self.near.len() { self.near[c as usize] } else { self.far.get(&c).copied().unwrap_or(0.0) };
        if known > 0.0 {
            return known;
        }
        match c as u32 {
            0..=0x1F | 0x200B..=0x200F | 0xFE00..=0xFE0F => 0.0,
            0x1100..=0x11FF | 0x2600..=0x27BF | 0x2E80..=0xFFFF | 0x1F000..=0x3FFFF => 1.0,
            _ => 0.58,
        }
    }
}
/// The face of a family whose weight is the closest: what CSS asks for, in the letters there are.
pub fn nearest(family: &str, weight: f64) -> &'static Face {
    let far = |n: &str| n.split_once('-').filter(|(f, _)| *f == family).and_then(|(_, w)| w.parse::<f64>().ok()).map(|w| (w - weight).abs());
    let name = crate::draw::FONTS.iter().filter_map(|n| Some((far(n.0)?, n.0))).min_by(|a, b| a.0.total_cmp(&b.0)).map_or("glass-400", |n| n.1);
    face(name)
}
/// A font by its name in `shared/metrics.json`, such as `glass-700`.
pub fn face(name: &str) -> &'static Face {
    static FACES: OnceLock<HashMap<String, Face>> = OnceLock::new();
    let all = FACES.get_or_init(|| {
        let l: Letters = serde_json::from_str(include_str!("../shared/metrics.json")).expect("shared/metrics.json");
        let make = |(name, w): (&String, &Widths)| {
            let (mut near, mut far) = (vec![0.0; 0x180], HashMap::new());
            for (k, c) in l.letters.chars().enumerate() {
                let wide = if w.every > 0.0 { w.every } else { w.wide[k] } / 1000.0;
                if (c as usize) < near.len() { near[c as usize] = wide } else { far.insert(c, wide); }
            }
            (name.clone(), Face { name: name.clone(), up: w.up, down: w.down, near, far })
        };
        l.faces.iter().map(make).collect()
    });
    &all[name]
}
/// The letters lines are broken with. They are those of the Glass look: a board keeps its lines whatever it is looked at in.
pub fn plain_face(font: Font, role: Role, bold: bool) -> &'static Face {
    let strong = bold || matches!(role, Role::Name | Role::Hurts);
    face(match font {
        Font::Hand => if strong { "hand-700" } else { "hand-500" },
        Font::Code => if strong { "code-700" } else { "code-500" },
        Font::Plain if strong => "glass-700",
        Font::Plain => match role {
            Role::Heading => "head-500",
            Role::Label => "glass-500",
            _ => "glass-400",
        },
    })
}

pub fn font_size(kind: Kind, size: Size) -> f64 {
    let list = match kind {
        Kind::Box => "box",
        Kind::Section => "title",
        Kind::Arrow => "label",
        _ => "text",
    };
    look().sizes[list][size.word()]
}
/// The names of sections, of tables and of boxes that stand open have one size, so that they are on one line beside each other.
pub fn size_as(item: &Item, first: Role) -> f64 {
    if let Some((size, _)) = crate::free::letters(item) {
        return size;
    }
    if item.snug {
        match (item.kind, item.size) {
            _ if item.id == crate::table::CELL => return look().sizes["title"][item.size.word()] * 0.8,
            (Kind::Section, _) => return crate::snug::heading_size(item),
            (Kind::Text, Size::Xl) => return 36.0,
            (Kind::Text, Size::L) => return 21.0,
            _ => {}
        }
    }
    font_size(if first == Role::Heading && item.id == crate::table::CELL { Kind::Section } else { item.kind }, item.size)
}
/// What the first words of an item are.
pub fn role(item: &Item) -> Role {
    if let Some((_, weight)) = crate::free::letters(item) {
        return crate::free::role(weight);
    }
    match item.kind {
        Kind::Box => Role::Name,
        Kind::Section => Role::Heading,
        Kind::Arrow => Role::Label,
        Kind::Text if matches!(item.size, Size::L | Size::Xl) => if item.snug { Role::Name } else { Role::Heading },
        _ => Role::Words,
    }
}

pub fn text_width(text: &str, size: f64, role: Role) -> f64 {
    let f = plain_face(Font::Plain, role, false);
    text.chars().map(|c| f.letter(c)).sum::<f64>() * size
}

/// Breaks words into lines no wider than `max`. The page has the same function; a test keeps them equal.
pub fn wrap(text: &str, max: f64, size: f64, role: Role) -> Vec<String> {
    let mut lines = vec![];
    for paragraph in text.split('\n') {
        let mut line = String::new();
        for word in paragraph.split(' ') {
            let joined = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if text_width(&joined, size, role) <= max + 0.01 {
                line = joined;
                continue;
            }
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            for c in word.chars() {
                line.push(c);
                if text_width(&line, size, role) > max + 0.01 && line.chars().count() > 1 {
                    line.pop();
                    lines.push(std::mem::take(&mut line));
                    line.push(c);
                }
            }
        }
        lines.push(line);
    }
    lines
}

/// The words on an arrow: lines, letter size, and the room they take.
pub struct Label {
    pub lines: Vec<String>,
    pub size: f64,
    pub w: f64,
    pub h: f64,
}
pub fn label(arrow: &Item) -> Option<Label> {
    if arrow.text.trim().is_empty() {
        return None;
    }
    if arrow.snug {
        let (w, h) = crate::snug::pill(&arrow.text);
        return Some(Label { lines: vec![arrow.text.clone()], size: crate::snug::SMALL, w, h });
    }
    let size = font_size(Kind::Arrow, arrow.size);
    let lines = wrap(&arrow.text, 190.0, size, Role::Label);
    let w = lines.iter().map(|s| text_width(s, size, Role::Label)).fold(0.0, f64::max) + 14.0;
    let h = lines.len() as f64 * size * look().line_height + 4.0;
    Some(Label { lines, size, w, h })
}

/// The next step of a grid. The dots of the board are 24 apart, and things begin and end on them or half way between.
pub fn up(v: f64, step: f64) -> f64 {
    ((v - 0.05) / step).ceil() * step
}
/// Room over a section for its name, which stands outside, above the line.
pub fn over(item: &Item) -> f64 {
    if item.kind != Kind::Section || item.snug || item.text.trim().is_empty() {
        return 0.0;
    }
    let size = font_size(item.kind, item.size);
    up(wrap(&item.text, (item.w - 8.0).max(60.0), size, Role::Heading).len() as f64 * size * look().line_height + 5.0, 12.0)
}
/// The middle of the last line of the name of a section, and how far that line reaches from the left end of the frame. 0 without a name.
pub fn last_line(item: &Item) -> (f64, f64) {
    if item.snug {
        let t = crate::snug::title(item);
        return (t.cy(), t.right() - item.x);
    }
    let size = font_size(item.kind, item.size);
    let lines = if item.text.trim().is_empty() { vec![] } else { wrap(&item.text, (item.w - 8.0).max(60.0), size, Role::Heading) };
    let high = size * look().line_height;
    (item.y - over(item) + (lines.len() as f64 - 0.5) * high, lines.last().map_or(0.0, |l| 4.0 + text_width(l, size, Role::Heading)))
}
/// How high the name of a section or a table is, over its frame or over its first row. Beside each other the two are on one line.
pub fn named(item: &Item) -> f64 {
    match item.kind {
        Kind::Table if !crate::table::read(&item.text).0.is_empty() => up(font_size(Kind::Section, item.size) * look().line_height + 5.0, 12.0),
        _ => over(item),
    }
}
/// Room a section keeps clear around what is in it. One without a line needs little.
pub fn pad(section: &Item) -> f64 {
    if section.snug { crate::snug::PAD } else if section.style == Style::Bare { 12.0 } else { crate::desk::PAD }
}
/// From its upper edge to what is in it: a name that stands in the frame needs room there.
pub fn pad_above(section: &Item) -> f64 {
    if section.snug { crate::snug::band(section) } else { pad(section) }
}
/// All the room an item takes, a section with its name.
pub fn outer(item: &Item) -> Rect {
    let (r, over) = (item.rect(), over(item));
    Rect::new(r.x, r.y - over, r.w, r.h + over)
}
/// The words over a section.
pub fn title(item: &Item) -> Rect {
    if item.snug {
        return crate::snug::title(item);
    }
    let size = font_size(item.kind, item.size);
    let wide = wrap(&item.text, (item.w - 8.0).max(60.0), size, Role::Heading).iter().map(|l| text_width(l, size, Role::Heading)).fold(0.0, f64::max);
    Rect::new(item.x + 4.0, item.y - over(item), wide, (over(item) - 6.0).max(0.0))
}

/// The name of a box that stands open: inside its wall, at the top left. look.ts has the same.
pub fn wall_name(item: &Item) -> Rect {
    let size = font_size(Kind::Section, Size::M);
    Rect::new(item.x + 26.0, item.y + 12.0, text_width(item.text.split('\n').next().unwrap_or(""), size, Role::Heading).min(item.w - 52.0), 30.0)
}

pub fn lid(rect: &Rect) -> f64 {
    (rect.w * 0.07).clamp(6.0, 15.0).min(rect.h * 0.2)
}

/// Space between an item's edge and its words: left and right, top, bottom.
pub fn insets(item: &Item) -> (f64, f64, f64) {
    let r = item.rect();
    match item.kind {
        _ if layers::is(item) => layers::insets(item),
        Kind::Box => match item.shape {
            Shape::Rounded | Shape::Rectangle => (14.0, 13.75, 13.75),
            Shape::Pill => ((r.h / 2.0).min(26.0), 12.0, 12.0),
            Shape::Ellipse => (r.w * 0.147 + 4.0, r.h * 0.147 + 2.0, r.h * 0.147 + 2.0),
            Shape::Diamond => (r.w * 0.25, r.h * 0.25, r.h * 0.25),
            Shape::Frame | Shape::Layer | Shape::Block | Shape::Neurons => (14.0, 13.75, 13.75),
            Shape::Cylinder => (14.0, lid(&r) * 2.0 + 9.0, lid(&r) + 8.0),
        },
        Kind::Note => (16.0, 14.0, 14.0),
        _ => (0.0, 0.0, 0.0),
    }
}

/// The same with a left and a right that may differ: left, right, top, bottom.
pub fn sides(item: &Item) -> (f64, f64, f64, f64) {
    crate::snug::sides(item).unwrap_or_else(|| { let (side, top, bottom) = insets(item); (side, side, top, bottom) })
}

/// Height an item needs for its words at its present width.
pub fn height_for(item: &Item) -> f64 {
    if crate::chart::is(item) {
        // A chart is as high as somebody made it.
        return item.h.max(crate::plot::least(item).1);
    }
    if item.kind == Kind::Table {
        return table::grid(item).ys.last().copied().unwrap_or(0.0).ceil();
    }
    if layers::is(item) {
        return layers::height_for(item);
    }
    // Some shapes have more room at the edges the taller they are, so ask as if it were tall.
    let (left, right, top, bottom) = sides(&Item { h: 1000.0, text: String::new(), points: vec![], ..item.clone() });
    let words = rich::height(&rich::rows(item, item.w - left - right - if item.snug { crate::snug::figures_wide(item) * f64::from(u8::from(crate::snug::is_title(item))) } else { 0.0 }));
    let words = if crate::snug::is_title(item) && !item.facts.is_empty() { words.max(48.0) } else { words };
    match (item.kind, item.shape) {
        (Kind::Box, Shape::Ellipse) => (words + 4.0) / 0.706,
        (Kind::Box, Shape::Diamond) => words * 2.0,
        (Kind::Box | Kind::Note, _) => words + top + bottom,
        _ => words,
    }
    .ceil()
}

/// A good size for an item, given its words. Used when nobody chose one.
pub fn fit(item: &mut Item, keep_width: bool) {
    if crate::chart::is(item) {
        let (w, h) = crate::plot::usual(item);
        (item.w, item.h) = (if keep_width { item.w } else { w }, h);
        return;
    }
    if item.kind == Kind::Table {
        if item.cols.len() != table::read(&item.text).1[0].len() {
            item.cols = table::usual(item);
            if !keep_width {
                item.w = item.cols.iter().sum();
            }
        } else {
            table::widen(item);
        }
        item.h = height_for(item);
        return;
    }
    if layers::is(item) {
        item.w = if keep_width { item.w } else { up(layers::usual_width(item), 24.0) };
        item.h = up(layers::USUAL + layers::below(item), 24.0);
        return;
    }
    let size = font_size(item.kind, item.size) / if item.kind == Kind::Box { 16.5 } else { 15.5 };
    let natural = rich::natural(item);
    let wide = |n: f64| up(n, 24.0);
    if !keep_width {
        let widest = |limit: f64| natural.min(limit * size) + 1.0;
        item.w = match item.kind {
            Kind::Box => match item.shape {
                Shape::Ellipse => wide((widest(170.0) + 8.0) / 0.706).max(144.0),
                Shape::Diamond => wide(widest(130.0) * 2.0).max(168.0),
                Shape::Pill => wide(widest(210.0) + 48.0).max(120.0),
                _ => wide(widest(212.0) + 30.0).max(120.0),
            },
            Kind::Note => (if natural > 420.0 * size { 240.0 } else { 192.0 }) * size.max(1.0),
            Kind::Text => widest(460.0).ceil() + 2.0,
            _ => item.w,
        };
    }
    let least = match (item.kind, item.shape) {
        (Kind::Box, Shape::Cylinder) => 96.0,
        (Kind::Box, Shape::Diamond) => 120.0,
        (Kind::Box, _) => 48.0,
        (Kind::Note, _) => 72.0,
        _ => 8.0,
    };
    if item.kind != Kind::Section {
        item.h = height_for(item).max(least);
        item.h = match item.kind {
            Kind::Box | Kind::Note => up(item.h, 24.0),
            Kind::Text if matches!(item.size, Size::L | Size::Xl) => up(item.h, 12.0),
            _ => item.h,
        };
    }
}
