//! Tables. Their words are one text: the name in the first line, then a line for each row with ` | ` between the cells. So
//! search, undo and saving need nothing new. `{green}` at the end of a header colours its column, at the end of a first
//! cell its row, and in any other cell only its words. `{right}` or `{center}` before that says where the words stand, in the
//! head for the whole column. A cell that begins with `! ` hurts. With the style `bars` the second
//! column is drawn as boxes as long as their numbers. `web/src/table.ts` does the same; a test keeps the two equal.

use crate::look::{Role, font_size, look};
use crate::model::{Item, Kind, Rect, Style, read_color};
use crate::rich::{self, Row};
use serde_json::json;

/// The id of a cell while its words are laid out.
pub const CELL: &str = "cell";
const PAD: (f64, f64) = (14.0, 8.39);
/// How high a bar is, and the room for each, in letter sizes.
pub const BAR: (f64, f64) = (2.3226, 3.0968);

/// The cells of one line. `\|` is a stroke that does not end a cell.
pub fn cells(line: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => out.last_mut().unwrap().push(chars.next().unwrap()),
            '|' => out.push(String::new()),
            c => out.last_mut().unwrap().push(c),
        }
    }
    out.iter().map(|c| c.trim().replace("<br>", "\n")).collect()
}
pub fn line(cells: &[String]) -> String {
    cells.iter().map(|c| c.trim().replace('|', "\\|").replace('\n', "<br>")).collect::<Vec<_>>().join(" | ")
}
/// The name, and the rows, all with the same number of cells.
pub fn read(text: &str) -> (String, Vec<Vec<String>>) {
    let mut lines = text.split('\n');
    let name = lines.next().unwrap_or("").trim().to_string();
    let mut rows: Vec<Vec<String>> = lines.map(cells).collect();
    let wide = rows.iter().map(Vec::len).max().unwrap_or(1);
    rows.iter_mut().for_each(|r| r.resize(wide, String::new()));
    if rows.is_empty() {
        rows.push(vec![String::new()]);
    }
    (name, rows)
}
#[cfg(test)]
pub fn text(name: &str, rows: &[Vec<String>]) -> String {
    [name.to_string()].into_iter().chain(rows.iter().map(|r| line(r))).collect::<Vec<_>>().join("\n")
}
/// Where the words of a cell stand.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Side {
    Left,
    Center,
    Right,
}
impl Side {
    /// As in the line of dashes under a head. `None` if it says nothing.
    pub fn of_dashes(cell: &str) -> Option<Side> {
        match (cell.trim().starts_with(':'), cell.trim().ends_with(':')) {
            (true, true) => Some(Side::Center),
            (false, true) => Some(Side::Right),
            (true, false) => Some(Side::Left),
            _ => None,
        }
    }
    pub fn dashes(self) -> &'static str {
        match self {
            Side::Left => "---",
            Side::Center => ":-:",
            Side::Right => "---:",
        }
    }
}
fn placed(words: &str) -> (&str, Option<Side>) {
    let of = |mark: &str| words.trim_end().strip_suffix(mark).map(str::trim_end);
    of("{right}").map(|w| (w, Some(Side::Right))).or_else(|| of("{center}").map(|w| (w, Some(Side::Center)))).unwrap_or((words, None))
}
/// Where the words of this cell stand, if it says so.
pub fn side(cell: &str) -> Option<Side> {
    placed(coloured(cell).0).1
}
/// Where the words of each column stand, as its head says.
pub fn sides(head: &[String]) -> Vec<Side> {
    head.iter().map(|c| side(c).unwrap_or(Side::Left)).collect()
}
/// The same words, somewhere else.
pub fn put(cell: &str, side: Side) -> String {
    let (words, color) = tint(cell);
    dress(words, Some(side), color.as_deref())
}
/// New words in the place of old ones: where they stand and their colour stay, unless the new ones say otherwise.
pub fn like(old: &str, new: &str) -> String {
    let ((words, color), at) = (tint(new), side(new));
    dress(words, at.or(side(old)), color.or(tint(old).1).as_deref())
}
fn dress(words: &str, side: Option<Side>, color: Option<&str>) -> String {
    let words = match side {
        Some(Side::Right) => format!("{words} {{right}}"),
        Some(Side::Center) => format!("{words} {{center}}"),
        _ => words.to_string(),
    };
    match color {
        Some("hurts") => format!("! {words}"),
        Some(c) => format!("{words} {{{c}}}"),
        None => words,
    }
}

/// The words of a cell, and the colour in braces after them, or `hurts`. Where they stand is left out.
pub fn tint(cell: &str) -> (&str, Option<String>) {
    let (words, color) = coloured(cell);
    (placed(words).0, color)
}
fn coloured(cell: &str) -> (&str, Option<String>) {
    if let Some(words) = cell.strip_prefix("! ") {
        return (words, Some("hurts".into()));
    }
    let known = |c: &str| if c == "aim" { Some("aim".into()) } else { read_color(&json!(c)).ok() };
    let found = cell.strip_suffix('}').and_then(|c| c.rsplit_once('{')).and_then(|(words, c)| Some((words.trim_end(), known(c)?)));
    found.map_or((cell, None), |(w, c)| (w, Some(c)))
}
/// What a row goes by: the words of its first cell.
pub fn key(cell: &str) -> String {
    rich::bare(tint(cell).0).split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

pub fn bars(item: &Item) -> bool {
    item.kind == Kind::Table && item.style == Style::Bars
}
/// The first number in some words: "$2,140" is 2140, "3.5k" is 3500.
pub fn number(words: &str) -> f64 {
    let from = words.find(|c: char| c.is_ascii_digit()).unwrap_or(words.len());
    let rest = &words[from..];
    let end = rest.find(|c: char| !c.is_ascii_digit() && c != ',' && c != '.').unwrap_or(rest.len());
    let n = rest[..end].replace(',', "").trim_end_matches('.').parse::<f64>().unwrap_or(0.0);
    n * match rest[end..].chars().next() {
        Some('k' | 'K') => 1e3,
        Some('m' | 'M') if !rest[end..].starts_with("mi") => 1e6,
        _ => 1.0,
    }
}

pub struct Grid {
    pub name: Vec<Row>,
    /// Where columns and rows begin and end, from the corner of the table. The name stands above the first row.
    pub xs: Vec<f64>,
    pub ys: Vec<f64>,
    pub cells: Vec<Vec<Vec<Row>>>,
    pub tints: Vec<Vec<Option<String>>>,
    pub sides: Vec<Vec<Side>>,
    pub keys: Vec<String>,
    /// What it says by itself, on a compact board.
    pub wise: Option<crate::wise::Wise>,
}

/// A cell as an item, so its words are laid out like all others.
fn probe(item: &Item, words: &str) -> Item {
    let mut p = Item::new(CELL, Kind::Text);
    (p.text, p.size, p.font) = (words.into(), item.size, item.font);
    p
}
/// What the words in a cell are. The head is quiet, the first cell of a row is its name.
fn part(item: &Item, row: usize, column: usize, cell: &str) -> Role {
    match (row, column) {
        _ if bars(item) => if column == 0 { Role::Label } else { Role::Words },
        (0, _) => Role::Head,
        (_, 0) => Role::Name,
        _ if tint(cell).1.as_deref() == Some("hurts") => Role::Hurts,
        _ => Role::Words,
    }
}
/// The name of a table is a heading over it.
fn heading(item: &Item, name: &str) -> Item {
    Item { snug: item.snug, ..probe(item, if item.snug { crate::snug::name_of(name).0 } else { name }) }
}

/// Around the words of a cell.
pub fn padding(item: &Item, tiles: bool) -> (f64, f64) {
    if !item.snug { PAD } else if tiles { (11.0, 8.0) } else { (11.0, 5.5) }
}
fn wise(item: &Item, name: &str, rows: &[Vec<String>]) -> Option<crate::wise::Wise> {
    // What a heading above it says about more or less counts for it, too (`compact.rs`).
    let said = match item.no.as_str() { "1" => format!("{name}, higher is better"), "2" => format!("{name}, lower is better"), _ => name.to_string() };
    (item.snug && item.style == Style::Fill).then(|| crate::wise::read(&said, rows))
}
/// The words of a cell as they are shown.
fn said(wise: Option<&crate::wise::Wise>, n: usize, k: usize, cell: &str) -> String {
    let words = tint(cell).0;
    if n > 0 && k > 0 && wise.is_some_and(|w| w.tiles && !w.quiet[n][k]) { crate::wise::with_amount(words) } else if n > 0 && wise.is_some_and(|w| w.counts[k]) { crate::chart::thousands(words, ",") } else { words.into() }
}
/// Beside the numbers of a column of differences: room for their bars.
pub const DIFFERENCE: f64 = 92.0;

pub fn grid(item: &Item) -> Grid {
    let (name, rows) = read(&item.text);
    let wise = wise(item, &name, &rows);
    let pad = padding(item, wise.as_ref().is_some_and(|w| w.tiles));
    let wide = rows[0].len();
    let given = if item.cols.len() == wide && item.cols.iter().sum::<f64>() > 0.0 { item.cols.clone() } else { vec![1.0; wide] };
    let all: f64 = given.iter().sum();
    let mut xs = vec![0.0];
    given.iter().for_each(|w| xs.push(xs[xs.len() - 1] + (w / all * item.w * 100.0).round() / 100.0));
    let name = if name.is_empty() { vec![] } else { rich::rows_as(&heading(item, &name), item.w, if item.snug { Role::Name } else { Role::Heading }) };
    let size = font_size(item.kind, item.size);
    let mut ys = vec![if name.is_empty() { 0.0 } else { if item.snug { rich::height(&name).ceil() + 6.0 } else { crate::look::up(rich::height(&name) + size * 0.9, 12.0) } }];
    let least = size * look().line_height;
    // Only a table has a head whose colours count for the whole column.
    let columns: Vec<Option<String>> = rows[0].iter().map(|c| tint(c).1.filter(|c| !bars(item) && c != "hurts")).collect();
    let (mut out, mut tints) = (vec![], vec![]);
    for (n, row) in rows.iter().enumerate() {
        let laid: Vec<Vec<Row>> = row.iter().enumerate().map(|(k, c)| rich::rows_as(&probe(item, &said(wise.as_ref(), n, k, c)), xs[k + 1] - xs[k] - 2.0 * pad.0 - if wise.as_ref().is_some_and(|w| w.bars[k].is_some()) { DIFFERENCE } else { 0.0 }, part(item, n, k, c))).collect();
        let high = laid.iter().map(|r| rich::height(r)).fold(least, f64::max) + 2.0 * pad.1;
        let high = if item.snug { high.ceil() } else { crate::look::up(high, 12.0) };
        ys.push(((ys[ys.len() - 1] + if bars(item) { high.max(size * BAR.1) } else { high }) * 100.0).round() / 100.0);
        let own = if n > 0 || bars(item) { tint(&row[0]).1 } else { None };
        tints.push(columns.iter().map(|c| own.clone().or(c.clone())).collect());
        out.push(laid);
    }
    let columns = sides(&rows[0]);
    let sides: Vec<Vec<Side>> = rows.iter().map(|r| r.iter().zip(&columns).map(|(c, s)| side(c).unwrap_or(*s)).collect()).collect();
    let sides: Vec<Vec<Side>> = match &wise {
        Some(w) => rows.iter().zip(sides).map(|(r, s): (&Vec<String>, Vec<Side>)| s.into_iter().enumerate().map(|(k, s)| if w.right[k] && s == Side::Left && side(&r[k]).is_none() { Side::Right } else { s }).collect()).collect(),
        None => sides,
    };
    let keys = rows.iter().map(|r| key(&r[0])).collect();
    Grid { name, xs, ys, cells: out, tints, sides, keys, wise }
}

/// Good widths for the columns, given their words.
pub fn usual(item: &Item) -> Vec<f64> {
    let (name, rows) = read(&item.text);
    let wise = wise(item, &name, &rows);
    let pad = padding(item, wise.as_ref().is_some_and(|w| w.tiles));
    let column = |k: usize| rows.iter().enumerate().map(|(n, r)| rich::natural_as(&probe(item, &said(wise.as_ref(), n, k, &r[k])), part(item, n, k, &r[k])).min(if item.snug { 210.0 } else { 230.0 })).fold(46.0, f64::max).ceil() + 2.0 * pad.0 + 2.0;
    let more = |k: usize| if wise.as_ref().is_some_and(|w| w.bars[k].is_some()) { DIFFERENCE } else { 0.0 };
    let column = |k: usize| if item.snug { column(k) + more(k) } else { crate::look::up(column(k), 12.0) };
    let mut out: Vec<f64> = (0..rows[0].len()).map(column).collect();
    if bars(item) {
        out.iter_mut().skip(1).for_each(|w| *w = w.max(240.0));
    }
    let (all, least) = (out.iter().sum::<f64>(), rich::natural_as(&heading(item, &name), Role::Heading).min(700.0).ceil() + 2.0);
    if all < least {
        out.iter_mut().for_each(|w| *w = (*w * least / all).ceil());
    }
    out
}

/// Makes a column wide enough again for its longest word, after words have changed.
pub fn widen(item: &mut Item) {
    let (rows, xs) = (read(&item.text).1, grid(item).xs);
    let least = |k: usize| {
        let word = |(n, r): (usize, &Vec<String>)| {
            let role = part(item, n, k, &r[k]);
            tint(&r[k]).0.split_whitespace().map(|w| rich::natural_as(&probe(item, w), role).min(230.0)).fold(0.0, f64::max)
        };
        rows.iter().enumerate().map(word).fold(0.0, f64::max).ceil() + 2.0 * padding(item, false).0 + 2.0
    };
    let now: Vec<f64> = (0..xs.len() - 1).map(|k| xs[k + 1] - xs[k]).collect();
    let wide: Vec<f64> = now.iter().enumerate().map(|(k, w)| w.max(least(k))).collect();
    if wide != now {
        item.w = wide.iter().sum();
        item.cols = wide;
    }
}

/// The part of a table an arrow to one of its rows ends at.
pub fn row_rect(item: &Item, name: &str) -> Option<Rect> {
    if item.kind != Kind::Table || name.is_empty() {
        return None;
    }
    if crate::chart::is(item) {
        return crate::plot::row_band(item, &key(name));
    }
    let (g, name) = (grid(item), key(name));
    let n = g.keys.iter().position(|k| *k == name)?;
    Some(Rect::new(item.x, item.y + g.ys[n], item.w, g.ys[n + 1] - g.ys[n]))
}

