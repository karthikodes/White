//! Chalk, the board as plain lines. LANGUAGE.md has the rules. This file reads lines, works out what they
//! mean on a board that already has things on it, and writes a board as lines.

use crate::change::{distance, short, slug};
use crate::inside::{Level, Tree, can_hold};
use crate::look::look;
use crate::rich::bare;
use crate::styles::Styles;
use crate::table::{self, Side};
use crate::model::{Align, Board, Fields, Font, Heads, Item, Kind, Meaning, Shape, Size, Style, check_id, read_color};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};

// What one line says

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Details {
    /// Fields as the board knows them: kind, shape, color, ...
    pub fields: Fields,
    /// Places in words: ("right of", "API")
    pub place: Vec<(String, String)>,
    pub id: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mention {
    pub words: String,
    pub details: Details,
    /// `Name: a short line under it`
    pub under: Option<String>,
    /// In quotes or with a sign: exactly these words, whatever else they look like.
    pub exact: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub heads: Heads,
    pub dashed: bool,
    /// Written right to left, `A <- B`.
    pub back: bool,
    pub label: Option<String>,
    pub details: Details,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    Title(String),
    Palette(String),
    Doing(String),
    /// `[green] means paid`
    Means(String, String),
    /// `---`, a line across the board
    Rule,
    /// One item, or several joined by arrows. There is one link less than there are items.
    Items(Vec<Mention>, Vec<Link>),
    Section(Mention),
    /// A row of a table: `| Apple | 3 |`
    Row(Vec<String>),
    /// `|---|---:|` under the head of a table, if it says where the words stand.
    Sides(Vec<Option<Side>>),
    /// `with {"series": ...}`: what is laid over the description of a chart.
    With(String),
    /// `inside Checkout:`, with the way there if one name is not enough.
    Inside(Vec<String>),
    /// `drawing Parcel [at 0,0]:`. What follows is SVG.
    Drawing(Mention),
    /// Some of it, as whole elements.
    Svg(String),
    Reword(Mention, Mention),
    Remove(String),
    RemoveArrows(Vec<String>),
}

/// A line that was read, with how far it is indented and what was odd about it.
#[derive(Clone, Debug, PartialEq)]
pub struct Read {
    pub indent: usize,
    pub line: Line,
    pub notes: Vec<String>,
}

/// A line with its number, read or with what is wrong with it.
pub type Numbered = (usize, Result<Option<Read>, String>);

const SIGNS: &[(&str, &str, Option<bool>)] = &[
    ("- [ ] ", "task", None), ("- [x] ", "task", Some(true)), ("- [X] ", "task", Some(true)),
    ("[ ] ", "task", None), ("[x] ", "task", Some(true)), ("[X] ", "task", Some(true)),
    ("! ", "pain", None), ("? ", "question", None), ("= ", "decision", None), ("* ", "idea", None),
    ("- ", "", None), ("\u{2022} ", "", None),
];

/// Arrows as they are written, longest first. The last field says whether they need a space on both sides,
/// because words may contain them.
const ARROWS: &[(&str, Heads, bool, bool, bool)] = &[
    // written, heads, dashed, right to left, needs spaces
    ("<-->", Heads::Both, false, false, false), ("<..>", Heads::Both, true, false, false), ("<->", Heads::Both, false, false, false),
    ("-.->", Heads::End, true, false, false), ("..>", Heads::End, true, false, false), ("==>", Heads::End, false, false, false),
    ("-->", Heads::End, false, false, false), ("->", Heads::End, false, false, false),
    ("\u{2194}", Heads::Both, false, false, false), ("\u{2192}", Heads::End, false, false, false),
    ("<--", Heads::End, false, true, true), ("<-", Heads::End, false, true, true),
    ("---", Heads::None, false, false, true), ("--", Heads::None, false, false, true), ("-.-", Heads::None, true, false, true),
];

/// True where a quote opens: at the start of words, not after them as in 5" pipe.
fn opens_quote(before: &str) -> bool {
    before.trim_end().is_empty() || before.ends_with([' ', '[', ':', '>', ',', '='])
}

/// Splits `text` at the first place outside quotes where `at` says how long the separator is.
fn split_outside<'a, T>(text: &'a str, mut at: impl FnMut(&str, &str) -> Option<(usize, T)>) -> Option<(&'a str, T, &'a str)> {
    let mut quoted = false;
    let mut skip = false;
    for (i, c) in text.char_indices() {
        if skip {
            skip = false;
            continue;
        }
        match c {
            '\\' if quoted => skip = true,
            '"' if quoted => quoted = false,
            // A quote that never closes is only a character.
            '"' if opens_quote(&text[..i]) && closes(&text[i + 1..]) => quoted = true,
            _ if quoted => {}
            _ => {
                if let Some((length, found)) = at(&text[..i], &text[i..]) {
                    return Some((&text[..i], found, &text[i + length..]));
                }
            }
        }
    }
    None
}
/// The parts between commas. One in quotes separates nothing: `below "Alpha, first", green`.
fn at_commas(text: &str) -> Vec<&str> {
    let mut out = vec![];
    let mut rest = text;
    while let Some((part, (), after)) = split_outside(rest, |_, r| r.starts_with(',').then_some((1, ()))) {
        out.push(part);
        rest = after;
    }
    out.push(rest);
    out
}
fn closes(rest: &str) -> bool {
    let mut skip = false;
    rest.chars().any(|c| {
        let end = c == '"' && !skip;
        skip = c == '\\' && !skip;
        end
    })
}

/// Words, with quotes taken off if there are any.
fn unquote(text: &str) -> String {
    let t = text.trim();
    // One pair of quotes around all of it, not the ones of `"A: b" / "C"`.
    let inner = t.strip_prefix('"').and_then(|t| t.strip_suffix('"')).filter(|i| (!i.ends_with('\\') || i.ends_with("\\\\")) && !closes(i));
    let Some(inner) = inner else { return t.split_whitespace().collect::<Vec<_>>().join(" ") };
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('n') => out.push('\n'),
                Some(c) => out.push(c),
                None => out.push('\\'),
            },
            c => out.push(c),
        }
    }
    out
}

const SAME: &str = "same as";
const PLACES: &[(&str, &str)] = &[
    ("to the right of ", "right of"), ("right of ", "right of"), ("to the left of ", "left of"), ("left of ", "left of"),
    ("above ", "above"), ("below ", "below"), ("under ", "below"), ("next to ", "near"), ("near ", "near"),
    ("inside ", "inside"), ("in ", "inside"), ("between ", "between"),
    // No place, but found in the same way: the box whose inside this one has, too.
    ("the same as ", SAME), ("same as ", SAME), ("same inside as ", SAME),
];
/// Out of every box and section.
const ON_THE_PAGE: &[&str] = &["on the page", "on page", "in the page"];

/// One detail as fields of an item, or `None` if it is no detail at all.
fn detail(word: &str) -> Option<Vec<(&'static str, Value)>> {
    let w = word.trim().to_lowercase();
    let shape = |s: Shape| Some(vec![("kind", json!("box")), ("shape", json!(s.word()))]);
    match w.as_str() {
        "box" | "rounded" => return shape(Shape::Rounded),
        "rectangle" | "rect" | "square" => return shape(Shape::Rectangle),
        "ellipse" | "circle" | "oval" => return shape(Shape::Ellipse),
        "diamond" => return shape(Shape::Diamond),
        "pill" => return shape(Shape::Pill),
        "db" | "database" | "cylinder" => return shape(Shape::Cylinder),
        // The parts of a neural network.
        "layer" | "plate" => return shape(Shape::Layer),
        "block" => return shape(Shape::Block),
        "neurons" | "neural net" | "neural network" => return shape(Shape::Neurons),
        // A small picture of what goes in or comes out.
        "frame" => return shape(Shape::Frame),
        "list" | "numbered" | "numbered list" => return Some(vec![("lay", json!("list"))]),
        "row" | "in a row" | "side by side" => return Some(vec![("lay", json!("row"))]),
        "in a column" => return Some(vec![("lay", json!("column"))]),
        "grid" | "tiles" => return Some(vec![("lay", json!("grid"))]),
        "no tag" => return Some(vec![("tag", Value::Null)]),
        "note" | "sticky" => return Some(vec![("kind", json!("note"))]),
        "text" => return Some(vec![("kind", json!("text"))]),
        "drawing" => return Some(vec![("kind", json!("drawing"))]),
        "image" | "picture" | "pdf" => return Some(vec![("kind", json!("image"))]),
        // A box with a file behind it. Only the person can bring one in.
        "file" => return Some(vec![]),
        "section" => return Some(vec![("kind", json!("section"))]),
        "table" => return Some(vec![("kind", json!("table"))]),
        "own inside" | "an inside of its own" => return Some(vec![("same", Value::Null)]),
        "maybe" => return Some(vec![("maybe", json!(true))]),
        "keep" | "kept" => return Some(vec![("maybe", Value::Null)]),
        "done" => return Some(vec![("done", json!(true))]),
        "open" => return Some(vec![("done", json!(false))]),
        // The same for what the numbers in it come to.
        _ if w.ends_with(" over") && w.contains(" inside is ") || w.ends_with(" inside is in units that cannot be added") || w.strip_suffix(" inside").is_some_and(|f| crate::facts::read(f).is_some()) => return Some(vec![]),
        // What `look` says of a box with something in it. Sent back, it changes nothing.
        _ if w.split_once(' ').is_some_and(|(n, what)| matches!(what, "inside" | "open" | "pieces") && n.parse::<u32>().is_ok()) => return Some(vec![]),
        "fill" | "filled" | "solid" => return Some(vec![("style", json!("fill"))]),
        "outline" | "outlined" => return Some(vec![("style", json!("outline"))]),
        "dashed" | "dotted" => return Some(vec![("style", json!("dashed"))]),
        "bare" => return Some(vec![("style", json!("bare"))]),
        "no goal" => return Some(vec![("kind", json!("table")), ("goal", json!(""))]),
        "hurts" => return Some(vec![("meaning", json!("pain"))]),
        "small" => return Some(vec![("size", json!("s"))]),
        "medium" | "normal" => return Some(vec![("size", json!("m"))]),
        "large" | "big" => return Some(vec![("size", json!("l"))]),
        "huge" => return Some(vec![("size", json!("xl"))]),
        "heading" => return Some(vec![("kind", json!("text")), ("size", json!("l"))]),
        "title" => return Some(vec![("kind", json!("text")), ("size", json!("xl"))]),
        "hand" | "handwritten" => return Some(vec![("font", json!("hand"))]),
        "code" | "mono" => return Some(vec![("font", json!("code"))]),
        "plain" => return Some(vec![("font", json!("plain"))]),
        "exact" => return Some(vec![("exact", json!(true))]),
        "not exact" => return Some(vec![("exact", Value::Null)]),
        "right" => return Some(vec![("align", json!("right"))]),
        "left" => return Some(vec![("align", json!("left"))]),
        "centre" | "center" | "centered" => return Some(vec![("align", json!("center"))]),
        _ => {}
    }
    if let Some((style, true)) = chart_word(&w) {
        return Some(vec![("kind", json!("table")), ("style", json!(style.word()))]);
    }
    if w.starts_with("goal ") {
        let goal = word.trim()[5..].trim();
        return crate::chart::number(goal, false).map(|_| vec![("kind", json!("table")), ("goal", json!(goal))]);
    }
    let state = match w.as_str() {
        "works" | "works today" | "built" | "live" => "works",
        "partly" | "partly built" | "in progress" => "partly",
        "suggested" | "pick" => "suggested",
        "later" | "planned" | "not built" | "missing" | "not yet" => "later",
        _ => "",
    };
    if !state.is_empty() {
        return Some(vec![("state", json!(state))]);
    }
    if let Some(name) = w.strip_prefix("icon ") {
        // One that is not there is said when it is put on the item.
        return Some(vec![("icon", json!(crate::icons::find(name).unwrap_or(name.trim())))]);
    }
    if Meaning::read(&w).is_some() {
        return Some(vec![("meaning", json!(w))]);
    }
    if let Some((x, y)) = w.strip_prefix("at ").and_then(|p| p.split_once(',')) {
        let (x, y) = (x.trim().parse::<f64>().ok()?, y.trim().parse::<f64>().ok()?);
        return Some(vec![("x", json!(x)), ("y", json!(y))]);
    }
    if let Some(free) = free_detail(&w) {
        return Some(free);
    }
    if let Some(n) = times(&w) {
        return Some(vec![("times", json!(n))]);
    }
    if let Some((a, b)) = w.split_once('x') {
        if let (Ok(a), Ok(b)) = (a.trim().parse::<f64>(), b.trim().parse::<f64>()) {
            return Some(vec![("w", json!(a)), ("h", json!(b))]);
        }
    }
    read_color(&json!(w)).ok().map(|c| vec![("color", json!(c))])
}

/// `x6`, `6x` or `6 times`: how often something is there, in a row.
fn times(w: &str) -> Option<u32> {
    let sign = ['x', '\u{d7}'];
    let n = w.strip_prefix(sign).or_else(|| w.strip_suffix(sign)).or_else(|| w.strip_suffix(" times"))?.trim();
    n.bytes().all(|b| b.is_ascii_digit()).then(|| n.parse().ok()).flatten().filter(|n| (1..=crate::model::MOST_TIMES as u32).contains(n))
}

/// The kinds of charts by all their names. The second says whether the word can mean nothing else. The others count only for something
/// that has rows, as `price [number]` or `route [line]` may just be a name.
fn chart_word(w: &str) -> Option<(Style, bool)> {
    let known = |w: &str| Some(match w {
        "chart" | "graph" | "plot" => (Style::Chart, w == "chart"),
        "bars" | "bar" => (Style::Bars, w == "bars"),
        "columns" | "column" | "histogram" => (Style::Columns, w != "column"),
        "stacked" | "stacked bars" | "stacked bar" | "stacked columns" | "stacked column" => (Style::Stacked, true),
        "line" | "lines" | "trend" | "area" | "sparkline" => (Style::Line, false),
        "share" | "shares" | "parts" | "part of whole" | "parts of a whole" => (Style::Share, false),
        "ring" | "pie" | "donut" | "doughnut" => (Style::Ring, !matches!(w, "ring")),
        "dots" | "scatter" | "scatterplot" => (Style::Dots, w != "dots"),
        "waterfall" | "bridge" => (Style::Waterfall, w == "waterfall"),
        "compare" | "comparison" | "versus" | "before and after" => (Style::Compare, w != "versus"),
        "number" | "kpi" | "metric" | "stat" => (Style::Number, w == "kpi"),
        "funnel" => (Style::Funnel, false),
        "sankey" | "flows" => (Style::Sankey, w == "sankey"),
        "heatmap" | "heat map" => (Style::Heatmap, true),
        "radar" | "spider" => (Style::Radar, false),
        "treemap" | "tree map" => (Style::Treemap, true),
        "sunburst" => (Style::Sunburst, true),
        "candles" | "candlestick" | "candlesticks" | "ohlc" => (Style::Candles, w != "candles"),
        "boxplot" | "box plot" | "box plots" | "boxplots" => (Style::Boxplot, true),
        "gauge" => (Style::Gauge, false),
        "custom" | "chart custom" | "echarts" => (Style::Custom, w != "custom"),
        _ => return None,
    });
    known(w).or_else(|| Some((known([" chart", " graph", " plot"].iter().find_map(|e| w.strip_suffix(e))?.trim())?.0, true)))
}

/// The fields for a shape or kind by its name here.
pub fn shape_fields(name: &str) -> Fields {
    detail(name).unwrap_or_default().into_iter().map(|(k, v)| (k.to_string(), v)).collect()
}

pub fn known_details() -> Vec<String> {
    let words = [
        "box", "rectangle", "ellipse", "diamond", "pill", "db", "database", "note", "text", "maybe", "keep", "done", "open", "fill", "outline", "dashed", "small",
        "heading", "title", "large", "huge", "hand", "code", "left", "centre", "works", "partly", "suggested", "later", "hurts", "bars", "columns", "stacked", "waterfall", "chart",
        "sankey", "heatmap", "treemap", "sunburst", "candlestick", "boxplot", "chart custom", "x6", "own inside", "size 4 GB", "size none",
    ];
    words.iter().map(|w| w.to_string()).chain(Meaning::ALL.iter().map(|w| w.to_string())).chain(look().colors.iter().cloned()).collect()
}

/// For tests: details one by one, and whether White has a word for one, which it then draws in its own way.
#[cfg(test)]
pub fn parts_of(inside: &str) -> Vec<String> {
    at_commas(inside).into_iter().map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect()
}
#[cfg(test)]
pub fn is_known(part: &str) -> bool {
    let low = part.to_lowercase();
    is_detail(part) && !part.contains(" x ") || chart_word(&low).is_some() || low.starts_with("palette ") || low.starts_with("icon ") || low.starts_with("id=")
}
/// Whether a word in brackets means something already, so that nobody can call a style that.
pub fn is_detail(name: &str) -> bool {
    let low = name.to_lowercase();
    detail(name).is_some() || ON_THE_PAGE.contains(&low.as_str()) || PLACES.iter().any(|(w, _)| low.starts_with(w)) || low.starts_with("at ")
}

thread_local!(static SNUG: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
/// Short words that mean nothing else are shown as they are: `new`, `34 ms on this laptop`, `2022`. Only on boards of the compact way: on
/// others they belong to the name.
fn tag_of(words: &str) -> Option<&str> {
    let w = words.trim();
    // `memory size not told`: memory is how sizes are written here, and with words behind it it says nothing itself.
    let w = w.strip_prefix("memory ").filter(|r| r.contains(' ') && !["not ", "is ", "of ", "to ", "for "].iter().any(|n| r.starts_with(n))).unwrap_or(w);
    // A number may say more: `38 euro a day`, `about 0.6 s on a phone`.
    let (long, many) = if w.contains(|c: char| c.is_ascii_digit()) { (48, 10) } else { (30, 4) };
    (SNUG.get() && w.chars().count() <= long && w.split(' ').count() <= many && w.contains(char::is_alphanumeric) && !w.contains([':', '=', '[', ']', '|', '"', '#', '<'])).then_some(w)
}
/// Whether that is one of our words with a wrong letter, and not simply another word.
fn misspelt(w: &str, ours: &str, far: usize) -> bool {
    const REAL: &[&str] = &["core", "dark", "early", "final", "first", "hard", "heard", "last", "late", "light", "need", "needed", "paid", "path", "plan", "real", "rent", "same", "sent", "slow", "small", "sold", "third", "wide", "work"];
    w.chars().next() == ours.chars().next() && far <= if w.chars().count() > 7 { 2 } else { 1 + usize::from(swapped(w, ours)) } && !REAL.contains(&w) && crate::icons::find(w).is_none()
}
fn swapped(a: &str, b: &str) -> bool {
    let sorted = |w: &str| { let mut l: Vec<char> = w.chars().collect(); l.sort_unstable(); l };
    sorted(a) == sorted(b)
}
/// `Dec 2026` and `since 2022` are no numbers of something.
fn is_date(name: &str, value: &str) -> bool {
    const WHEN: &[&str] = &["since", "from", "until", "till", "before", "after", "spring", "summer", "autumn", "fall", "winter", "early", "late", "mid", "end", "begin", "around", "about"];
    let (low, number) = (name.to_lowercase(), value.trim().parse::<u32>().unwrap_or(u32::MAX));
    // `Postgres 16` and `Room 12` are names.
    if name.starts_with(char::is_uppercase) && number != u32::MAX && !crate::facts::counts(&low) {
        return true;
    }
    // A year with any word before it, except where it could be so many of something: `Maker 2024`, and `cost 2024`.
    if (1900..=2100).contains(&number) && !crate::facts::counts(&low) && low != "year" {
        return true;
    }
    let day = number <= 31 || (1000..=2999).contains(&number);
    let month = ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"].iter().any(|m| low.len() > 2 && m.starts_with(low.as_str())) || low == "sept";
    day && (month || WHEN.contains(&low.as_str()))
}
/// How many of them one thing takes.
const TAGS: usize = 6;
/// New ones beside those that are there. One with the same words and another number takes the place of the old one, `no tag` takes all away.
/// A compact board finds the sizes itself. There `2048 x 1024` says something about the thing: how large a picture is, or a room.
fn size_as_words(f: &mut Fields) {
    let (w, h) = (f.shift_remove("w"), f.shift_remove("h"));
    if let (Some(w), Some(h)) = (w, h) {
        let old = f.get("tag").and_then(Value::as_str).unwrap_or("").to_string();
        f.insert("tag".into(), json!(joined_tags(&old, &format!("{} x {}", w.as_f64().unwrap_or(0.0), h.as_f64().unwrap_or(0.0)))));
    }
}
fn joined_tags(old: &str, new: &str) -> String {
    let kind = |t: &str| t.chars().filter(|c| !c.is_ascii_digit() && !".,".contains(*c)).collect::<String>().to_lowercase();
    let mut all: Vec<&str> = old.split(", ").filter(|t| !t.is_empty()).collect();
    for t in new.split(", ") {
        if let Some(o) = all.iter_mut().find(|o| kind(o) == kind(t)) {
            *o = t;
        } else {
            all.push(t);
        }
    }
    all.truncate(TAGS);
    all.join(", ")
}

/// What is in the brackets. `Err` when it is not a list of details but part of the words. `rows`: it is about something with rows.
fn read_details(inside: &str, rows: bool) -> Result<(Details, Vec<String>), Option<String>> {
    // A comma also stands in "at 120,80" and in "goal 1,500".
    let mut parts: Vec<String> = vec![];
    for p in at_commas(inside) {
        match parts.last_mut() {
            Some(last) if last.trim().to_lowercase().starts_with("goal ") && last.ends_with(|c: char| c.is_ascii_digit()) && p.starts_with(|c: char| c.is_ascii_digit()) => {
                *last = format!("{last},{p}");
            }
            Some(last) if SNUG.get() && last.trim().starts_with(|c: char| c.is_ascii_digit()) && !last.contains(' ') && p.len() >= 3 && p.bytes().take(3).all(|b| b.is_ascii_digit()) && !p.as_bytes().get(3).is_some_and(u8::is_ascii_digit) => {
                *last = format!("{last},{p}");
            }
            // And in "cost 1,200".
            Some(last) if p.len() >= 3 && p.bytes().take(3).all(|b| b.is_ascii_digit()) && !p.as_bytes().get(3).is_some_and(u8::is_ascii_digit) && last.ends_with(|c: char| c.is_ascii_digit()) && crate::facts::read(last).is_some() => {
                *last = format!("{last},{p}");
            }
            Some(last) if last.trim().to_lowercase().starts_with("at ") && !last.contains(',') && p.trim().parse::<f64>().is_ok() => {
                *last = format!("{last},{p}");
            }
            _ => parts.push(p.to_string()),
        }
    }
    let (mut out, mut unknown, mut close, mut good) = (Details::default(), vec![], None, 0);
    let mut saved = Fields::new();
    // `70 x 2.80` on a compact board is something about the thing, in these words.
    let sized = SNUG.get() && !parts.iter().any(|p| p.trim().to_lowercase().starts_with("at "));
    for p in parts.iter().map(|p| p.trim()).filter(|p| !p.is_empty()) {
        let low = p.to_lowercase();
        if let Some(id) = low.strip_prefix("id=").map(|_| p[3..].trim()) {
            check_id(id).map_err(Some)?;
            out.id = Some(id.into());
        } else if ON_THE_PAGE.contains(&low.as_str()) {
            out.place.push(("on the page".into(), String::new()));
        } else if let Some((w, way)) = PLACES.iter().find(|(w, _)| low.starts_with(w)) {
            let name = p[w.len()..].trim();
            // Two names are taken apart first.
            out.place.push((way.to_string(), if *way == "between" { name.to_string() } else { unquote(name) }));
        } else if let Some(fields) = detail(p).filter(|f| !(sized && low.contains(" x ") && f[0].0 == "w")).or_else(|| chart_word(&low).filter(|_| rows).map(|(s, _)| vec![("kind", json!("table")), ("style", json!(s.word()))])) {
            out.fields.extend(fields.into_iter().map(|(k, v)| (k.to_string(), v)));
        } else if let Some(fields) = crate::styles::named(p) {
            saved.extend(fields);
        } else if let Some((name, value)) = crate::facts::read(p).filter(|(n, v)| !(SNUG.get() && is_date(n, v))).map(|(n, v)| (n, json!(v))).or_else(|| Some((p.strip_suffix(" none").filter(|n| crate::facts::read(&format!("{n} 1")).is_some())?.into(), Value::Null))) {
            // `size 4 GB`, and `size none` takes it away.
            let all = out.fields.entry("facts").or_insert_with(|| json!({}));
            all.as_object_mut().unwrap().insert(name, value);
        } else {
            let near = known_details().into_iter().chain(crate::styles::all_names()).map(|k| (distance(&low, &k), k)).min();
            let like = near.filter(|(d, _)| *d <= 1 + low.len() / 5 && low.chars().count() > 3).filter(|(d, k)| !SNUG.get() || misspelt(&low, k, *d));
            let there = out.fields.get("tag").and_then(Value::as_str).unwrap_or("").to_string();
            // `[line]` may be the kind of a chart, which its rows will say.
            if let Some(t) = tag_of(p).filter(|_| like.is_none() && chart_word(&low).is_none() && there.split(", ").count() < TAGS) {
                out.fields.insert("tag".into(), json!(if there.is_empty() { t.to_string() } else { format!("{there}, {t}") }));
                good += 1;
                continue;
            }
            if let Some((_, k)) = like {
                close = Some(format!("I do not know \"{p}\" in brackets. Did you mean \"{k}\"?"));
            }
            unknown.push(p.to_string());
            continue;
        }
        good += 1;
    }
    // `[line, goal 20]` can only be about a chart.
    if !rows && !unknown.is_empty() && out.fields.get("kind") == Some(&json!("table")) {
        return read_details(inside, true);
    }
    // What was written beside the name of a saved style wins over it.
    for (k, v) in saved {
        out.fields.entry(k).or_insert(v);
    }
    match (good, close) {
        (_, Some(hint)) => Err(Some(hint)),
        (0, None) => Err(None),
        _ => Ok((out, unknown)),
    }
}

/// Takes `[...]` off the end of some words.
fn take_details(text: &str, notes: &mut Vec<String>) -> Result<(String, Details), String> {
    take_details_of(text, false, notes)
}
fn take_details_of(text: &str, rows: bool, notes: &mut Vec<String>) -> Result<(String, Details), String> {
    let t = text.trim_end();
    if t.ends_with(']') {
        // The bracket that belongs to the last one, outside quotes.
        let mut start = None;
        let mut rest = t;
        let mut base = 0;
        while let Some((before, _, after)) = split_outside(rest, |_, r| r.starts_with('[').then_some((1, ()))) {
            start = Some(base + before.len());
            base += before.len() + 1;
            rest = after;
        }
        if let Some(at) = start {
            let inside = &t[at + 1..t.len() - 1];
            match read_details(inside, rows) {
                Ok((details, unknown)) => {
                    if !unknown.is_empty() {
                        notes.push(format!("left out \"{}\", which is no detail I know{}", unknown.join(", "), if SNUG.get() { " and too long to stand beside a name: write it as `Name: words` or as a line below" } else { "" }));
                    }
                    return Ok((t[..at].trim_end().to_string(), details));
                }
                Err(Some(hint)) => return Err(hint),
                Err(None) => notes.push(format!("read \"[{inside}]\" as part of the words")),
            }
        }
    }
    Ok((t.to_string(), Details::default()))
}

/// `Two shops [line]`, now that it is known to have rows: words at its end that say what kind of chart it is.
fn as_chart(words: &str) -> Option<(String, Fields)> {
    let (name, inside) = words.trim_end().strip_suffix(']')?.rsplit_once('[')?;
    let (d, unknown) = read_details(inside, true).ok()?;
    (unknown.is_empty() && d.fields.contains_key("style") && d.place.is_empty() && d.id.is_none()).then(|| (name.trim_end().to_string(), d.fields))
}

fn read_mention(text: &str, notes: &mut Vec<String>) -> Result<Mention, String> {
    read_mention_of(text, false, notes)
}
/// `rows`: it has a colon behind it, so rows may follow.
fn read_mention_of(text: &str, rows: bool, notes: &mut Vec<String>) -> Result<Mention, String> {
    let mut t = text.trim();
    let mut sign = None;
    // What speaks for something, as in `+ It is made here`, beside what speaks against it.
    let good = SNUG.get() && t.starts_with("+ ");
    if good {
        sign = Some(("", None));
        t = t[2..].trim_start();
    }
    for (s, meaning, done) in SIGNS.iter().filter(|_| !good) {
        if let Some(rest) = t.strip_prefix(s) {
            sign = Some((*meaning, *done));
            t = rest.trim_start();
            // "[ ] ? Next step": what nobody knows yet is a question.
            if let Some(rest) = t.strip_prefix("? ").filter(|_| *meaning != "question") {
                sign = Some(("question", None));
                t = rest.trim_start();
            }
            break;
        }
    }
    let (mut words, mut details) = take_details_of(t, rows, notes)?;
    // `* Spare oven [maybe]: the old one may fail`. A note is one run of words, but its marks may stand before the colon, as
    // on a box. Brackets that hold no detail stay words.
    if sign.is_some() {
        let ends = |before: &str, rest: &str| (rest.starts_with(": ") && before.ends_with(']')).then_some((2, ()));
        let mut own_notes = vec![];
        let own = split_outside(&words, ends).and_then(|(name, (), line)| Some((name, line, take_details(name, &mut own_notes).ok()?)));
        if let Some((_, line, (bare, own))) = own.filter(|(name, _, (bare, _))| bare.len() < name.len()) {
            words = format!("{bare}: {line}");
            let later = std::mem::replace(&mut details, own);
            details.fields.extend(later.fields);
            details.place.extend(later.place);
            details.id = details.id.or(later.id);
            notes.append(&mut own_notes);
        }
    }
    if let Some((meaning, done)) = sign {
        let put = |f: &mut Fields, k: &str, v: Value| {
            f.entry(k.to_string()).or_insert(v);
        };
        put(&mut details.fields, "kind", json!("note"));
        if good {
            put(&mut details.fields, "icon", json!("check"));
        }
        if !meaning.is_empty() {
            put(&mut details.fields, "meaning", json!(meaning));
        }
        if meaning == "task" {
            put(&mut details.fields, "done", done.map_or(Value::Null, |d| json!(d)));
        }
    }
    let quoted = words.starts_with('"');
    let words = unquote(words.rsplit_once(" (").filter(|(_, c)| !quoted && c.split(", ").all(|c| c.trim_end_matches(')').ends_with(" inside") || c.ends_with(" open)")) && c.starts_with(|c: char| c.is_ascii_digit())).map_or(&words, |w| w.0));
    if words.is_empty() && !quoted && details.id.is_none() {
        return Err("there are no words here".into());
    }
    Ok(Mention { words, details, under: None, exact: quoted || sign.is_some() })
}

/// The same for something that stands alone: `API: takes orders` is a name with a line under it.
fn read_named(text: &str, notes: &mut Vec<String>) -> Result<Mention, String> {
    let t = text.trim();
    let colon = |before: &str, rest: &str| (rest.starts_with(": ") && !before.trim().is_empty()).then_some((2, ()));
    let split = split_outside(t, colon).filter(|(_, _, line)| !SIGNS.iter().any(|(s, ..)| t.starts_with(s)) && !line.trim().is_empty());
    let Some((name, _, line)) = split else { return read_mention(t, notes) };
    if let Some(open) = line.trim().strip_prefix("? ") {
        return read_mention(&format!("? {}: {open}", name.trim()), notes);
    }
    let (line, more) = take_details(line, notes)?;
    let mut m = read_mention(name, notes)?;
    m.details.fields.extend(more.fields);
    m.details.place.extend(more.place);
    m.details.id = m.details.id.or(more.id);
    let kind = m.details.fields.get("kind").and_then(Value::as_str);
    if line.is_empty() || matches!(kind, Some("note" | "text")) {
        // Words that run on are not a name.
        m.words = if line.is_empty() { format!("{}:", m.words) } else { format!("{}: {}", m.words, unquote(&line)) };
    } else {
        m.under = Some(unquote(&line));
    }
    Ok(m)
}

/// "B: label" after an arrow. A colon inside a time or an address is not a label.
fn split_label(text: &str) -> (&str, Option<&str>) {
    let found = split_outside(text, |before, rest| {
        let mut next = rest.chars();
        if next.next() != Some(':') {
            return None;
        }
        let (last, next) = (before.chars().last(), next.next());
        let label = match next {
            None => true,
            Some(c) if c.is_whitespace() => true,
            Some(c) => c.is_alphabetic() && last.is_some_and(|l| l.is_alphabetic() || l == ']' || l == '"'),
        };
        label.then_some((1, ()))
    });
    match found {
        Some((name, _, label)) => (name, Some(label)),
        None => (text, None),
    }
}

/// `inside Orders [db]:` says two things at once: `Orders [db]`, and then `inside Orders:`.
fn into_with_details(line: &str) -> Option<(String, String)> {
    let t = line.trim_start();
    let whole = t.strip_prefix("inside ")?.trim_end().strip_suffix(':')?.trim_end().strip_suffix(']')?;
    let (name, details) = whole.rsplit_once('[')?;
    read_details(details, false).ok()?;
    let indent = &line[..line.len() - t.len()];
    Some((format!("{indent}{whole}]"), format!("{indent}inside {}:", name.trim_end())))
}

/// What only the other lines of one text can tell. `Hamburg:` is a box with an inside, and no section, if `Vienna [same as Hamburg]` stands
/// somewhere. And `Balancer -> Web 1, Web 2` are two arrows if Web 1 and Web 2 are things of their own.
fn said_together(lines: Vec<Numbered>) -> Vec<Numbered> {
    let mentions = |l: &Numbered| -> Vec<Mention> {
        match &l.1 {
            Ok(Some(Read { line: Line::Items(m, _), .. })) => m.clone(),
            Ok(Some(Read { line: Line::Section(m), .. })) => vec![m.clone()],
            _ => vec![],
        }
    };
    let all: Vec<Mention> = lines.iter().flat_map(&mentions).collect();
    let names: std::collections::HashSet<String> = all.iter().map(|m| norm(&m.words)).collect();
    let shared: std::collections::HashSet<String> = all.iter().flat_map(|m| &m.details.place).filter(|p| p.0 == SAME).map(|p| norm(&p.1)).collect();
    let parts = |m: &Mention| -> Vec<Mention> {
        let words: Vec<&str> = m.words.split(", ").map(str::trim).collect();
        let several = !m.exact && m.details == Details::default() && m.under.is_none() && words.len() > 1 && words.iter().all(|w| names.contains(&norm(w)));
        if several { words.iter().map(|w| Mention { words: w.to_string(), ..m.clone() }).collect() } else { vec![m.clone()] }
    };
    let deeper = |k: usize, indent: usize| lines[k + 1..].iter().find_map(|l| l.1.as_ref().ok()?.as_ref()).is_some_and(|r| r.indent > indent && !matches!(r.line, Line::Row(_) | Line::Sides(_)));
    let mut out = vec![];
    for (k, (n, read)) in lines.iter().enumerate() {
        let Ok(Some(r)) = read else {
            out.push((*n, read.clone()));
            continue;
        };
        let mut say = |line: Line| out.push((*n, Ok(Some(Read { line, ..r.clone() }))));
        match &r.line {
            Line::Section(m) if shared.contains(&norm(&m.words)) && deeper(k, r.indent) => {
                let mut m = m.clone();
                m.details.fields.shift_remove("kind");
                say(Line::Items(vec![m.clone()], vec![]));
                say(Line::Inside(vec![m.words]));
            }
            Line::Items(m, links) if links.is_empty() && m.len() == 1 && shared.contains(&norm(&m[0].words)) && deeper(k, r.indent) => {
                say(r.line.clone());
                say(Line::Inside(vec![m[0].words.clone()]));
            }
            Line::Items(m, links) if !links.is_empty() && m.iter().any(|m| parts(m).len() > 1) => {
                for (i, l) in links.iter().enumerate() {
                    for a in parts(&m[i]) {
                        for b in parts(&m[i + 1]) {
                            say(Line::Items(vec![a.clone(), b], vec![l.clone()]));
                        }
                    }
                }
            }
            _ => say(r.line.clone()),
        }
    }
    sources_first(out)
}
/// `Two [same as Step]` can stand before Step does: what it shares is then said again where Step is there, and not where it is not.
fn sources_first(mut lines: Vec<Numbered>) -> Vec<Numbered> {
    let first = |lines: &[Numbered], name: &str| {
        lines.iter().position(|l| match &l.1 {
            Ok(Some(Read { line: Line::Items(m, _), .. })) => m.iter().any(|m| norm(&m.words) == name),
            Ok(Some(Read { line: Line::Section(m), .. })) => norm(&m.words) == name,
            Ok(Some(Read { line: Line::Inside(way), .. })) => way.last().is_some_and(|w| norm(w) == name),
            _ => false,
        })
    };
    // The boxes one is in at a line, with how far they are indented.
    let mut within: Vec<(usize, Vec<String>)> = vec![];
    let mut late: Vec<(usize, Numbered)> = vec![];
    for k in 0..lines.len() {
        let Ok(Some(r)) = &lines[k].1 else { continue };
        let (indent, line) = (r.indent, r.line.clone());
        within.retain(|(i, _)| *i < indent);
        let way: Vec<String> = within.iter().flat_map(|(_, w)| w.clone()).collect();
        match line {
            Line::Inside(w) => within.push((indent, w)),
            Line::Items(mut all, links) => {
                let before = late.len();
                for m in &mut all {
                    let Some(at) = m.details.place.iter().position(|p| p.0 == SAME) else { continue };
                    let Some(source) = first(&lines, &norm(&m.details.place[at].1)).filter(|s| *s > k) else { continue };
                    let place = m.details.place.remove(at);
                    let again = Mention { words: way.iter().chain([&m.words]).cloned().collect::<Vec<_>>().join(" / "), details: Details { place: vec![place], ..Details::default() }, under: None, exact: m.exact && way.is_empty() };
                    // Behind all that is indented under the source, as this line stands for itself.
                    let to = (source + 1..lines.len()).find(|i| matches!(&lines[*i].1, Ok(Some(r)) if r.indent == 0 && !matches!(r.line, Line::Row(_) | Line::Sides(_)))).unwrap_or(lines.len());
                    late.push((to, (lines[k].0, Ok(Some(Read { indent: 0, line: Line::Items(vec![again], vec![]), notes: vec![] })))));
                }
                if late.len() > before {
                    if let Ok(Some(r)) = &mut lines[k].1 {
                        r.line = Line::Items(all, links);
                    }
                }
            }
            _ => {}
        }
    }
    late.sort_by_key(|l| l.0);
    for (to, line) in late.into_iter().rev() {
        lines.insert(to, line);
    }
    lines
}

/// What stands behind `with`, if it is JSON.
fn is_with(line: &str) -> Option<&str> {
    line.trim_start().strip_prefix("with").map(str::trim_start).filter(|t| t.starts_with('{'))
}
/// `Steps [funnel]: Visits 4,200, Baskets 1,900` says a chart in one line: its name and its rows.
fn chart_in_one(line: &str) -> Option<(String, Vec<String>)> {
    let (name, rest) = line.split_once("]: ")?;
    let name = format!("{name}]");
    as_chart(&name)?;
    let rows: Vec<String> = rest.split(", ").map(|p| {
        let p = p.trim().trim_end_matches(['.', ';']);
        let (words, n) = p.rsplit_once([' ', ':', '='])?;
        let words = words.trim_end_matches([' ', ':', '=']).trim();
        (!words.is_empty() && crate::chart::number(n, false).is_some()).then(|| format!("| {} | {n} |", words.replace('|', "\\|")))
    }).collect::<Option<_>>()?;
    (rows.len() > 1).then_some((name, rows))
}
/// Whether each bracket that is opened outside of words is closed as well.
fn whole(json: &str) -> bool {
    let (mut deep, mut words, mut skip) = (0i64, false, false);
    for c in json.chars() {
        match c {
            _ if skip => skip = false,
            '\\' if words => skip = true,
            '"' => words = !words,
            '{' | '[' if !words => deep += 1,
            '}' | ']' if !words => deep -= 1,
            _ => {}
        }
    }
    deep <= 0
}

/// Reads one line. `Ok(None)` for an empty one.
pub fn read_line(raw: &str) -> Result<Option<Read>, String> {
    let line = raw.trim_end();
    let indent = line.chars().take_while(|c| c.is_whitespace()).map(|c| if c == '\t' { 2 } else { 1 }).sum();
    let t = line.trim_start();
    let mut notes = vec![];
    let done = |line: Line, notes: Vec<String>| Ok(Some(Read { indent, line, notes }));
    if t.is_empty() || t.starts_with("```") {
        return Ok(None);
    }
    if t.len() > 2 && t.chars().all(|c| c == '-') {
        return done(Line::Rule, notes);
    }
    if let Some(row) = t.strip_prefix('|') {
        let row = row.trim_end();
        let cells = table::cells(row.strip_suffix('|').filter(|r| !r.ends_with('\\')).unwrap_or(row));
        // The line of dashes in Markdown. Without a colon it is only for looks.
        let dashes = cells.iter().all(|c| !c.is_empty() && c.contains('-') && c.chars().all(|c| "-: ".contains(c)));
        let sides: Vec<Option<Side>> = if dashes { cells.iter().map(|c| Side::of_dashes(c)).collect() } else { vec![] };
        return if sides.iter().any(Option::is_some) { done(Line::Sides(sides), notes) } else if dashes { Ok(None) } else { done(Line::Row(cells), notes) };
    }
    if let Some(json) = is_with(t) {
        return done(Line::With(json.trim_end().into()), notes);
    }
    if let Some(words) = t.strip_prefix("//") {
        return done(Line::Doing(unquote(words)), notes);
    }
    if let Some(words) = t.strip_prefix("# ") {
        return done(Line::Title(unquote(words)), notes);
    }
    if let Some(name) = t.strip_prefix("[palette ").and_then(|t| t.strip_suffix(']')) {
        return done(Line::Palette(name.trim().into()), notes);
    }
    if let Some((color, words)) = t.strip_prefix('[').and_then(|t| t.split_once("] means")) {
        let known = detail(color).unwrap_or_default().into_iter().find_map(|(k, v)| match (k, v.as_str()?) {
            ("color" | "state", v) => Some(v.to_string()),
            ("meaning", "pain") => Some("hurts".into()),
            _ => None,
        });
        let color = known.ok_or(format!("\"{color}\" is no colour or state. Write `[green] means paid` or `[later] means next year`"))?;
        return done(Line::Means(color, unquote(words)), notes);
    }
    if t.starts_with("##") && t.trim_start_matches('#').starts_with(' ') {
        let mut m = read_mention(t.trim_start_matches('#'), &mut notes)?;
        m.details.fields.entry("kind".to_string()).or_insert(json!("text"));
        m.details.fields.entry("size".to_string()).or_insert(json!("l"));
        return done(Line::Items(vec![m], vec![]), notes);
    }
    if let Some(rest) = t.strip_prefix("remove ") {
        let mut names = vec![];
        let mut rest = rest;
        while let Some((name, _, after)) = split_outside(rest, find_arrow) {
            names.push(unquote(name));
            rest = after;
        }
        names.push(unquote(split_label(rest).0));
        if names.iter().any(String::is_empty) {
            return Err("write `remove Name` or `remove A -> B`".into());
        }
        return done(if names.len() == 1 { Line::Remove(unquote(rest)) } else { Line::RemoveArrows(names) }, notes);
    }
    let reword = |_: &str, rest: &str| rest.starts_with(" => ").then_some((4, ()));
    if let Some((from, _, to)) = split_outside(t, reword) {
        let (from, to) = (read_mention(from, &mut notes)?, read_named(to, &mut notes)?);
        return done(Line::Reword(from, to), notes);
    }
    // Items and the arrows between them.
    let (mut mentions, mut links): (Vec<Mention>, Vec<Link>) = (vec![], vec![]);
    let mut rest = t;
    let mut arrow: Option<(Heads, bool, bool)> = None;
    loop {
        let split = split_outside(rest, find_arrow);
        let part = split.as_ref().map_or(rest, |s| s.0);
        if let Some((heads, dashed, back)) = arrow {
            let (name, label) = split_label(part);
            let (label, details) = match label {
                Some(l) => {
                    let (l, d) = take_details(l, &mut notes)?;
                    (Some(unquote(&l)).filter(|l| !l.is_empty()), d)
                }
                None => (None, Details::default()),
            };
            links.push(Link { heads, dashed, back, label, details });
            mentions.push(read_mention(name, &mut notes).map_err(|_| "there is nothing after the arrow".to_string())?);
        } else if split.is_some() {
            // `API: takes orders -> Queue`: before the first arrow a colon cannot begin the words on it.
            mentions.push(read_named(part, &mut notes).map_err(|e| if e.starts_with("there are no") { "there is nothing before the arrow".into() } else { e })?);
        }
        match split {
            Some((_, a, after)) => {
                arrow = Some(a);
                rest = after;
            }
            None => break,
        }
    }
    // "Install: one line -> Set up: another -> Run: a third": where each has words, they stand under its name.
    if links.len() > 1 && mentions[0].under.is_some() && links.iter().all(|l| l.label.is_some()) {
        for (m, l) in mentions[1..].iter_mut().zip(&mut links) {
            m.under = l.label.take();
            m.details.fields.extend(std::mem::take(&mut l.details).fields);
        }
    }
    if !mentions.is_empty() {
        return done(Line::Items(mentions, links), notes);
    }
    if let Some(way) = t.strip_prefix("inside ").and_then(|w| w.strip_suffix(':')).filter(|w| !w.trim().is_empty() && !w.ends_with(']')) {
        return done(Line::Inside(steps(way)), notes);
    }
    // "Backend:", "Backend [blue]:" or "Backend: [blue]"
    let (before, bracket) = match t.rfind('[') {
        Some(at) if t.ends_with(']') && t[..at].trim_end().ends_with(':') => (t[..at].trim_end(), &t[at..]),
        _ => (t, ""),
    };
    if before.ends_with(':') && !(before.starts_with('"') && before.ends_with(":\"")) {
        let mut m = read_mention_of(&format!("{} {bracket}", before.trim_end_matches(':')), true, &mut notes)?;
        m.details.fields.insert("kind".into(), json!("section"));
        return done(Line::Section(m), notes);
    }
    let m = read_named(t, &mut notes)?;
    done(Line::Items(vec![m], vec![]), notes)
}

/// "Web shop / Checkout" as its names.
pub fn steps(way: &str) -> Vec<String> {
    let mut out = vec![];
    let mut rest = way;
    while let Some((name, _, after)) = split_outside(rest, |_, r| r.starts_with(" / ").then_some((3, ()))) {
        out.push(unquote(name));
        rest = after;
    }
    out.push(unquote(rest));
    out
}

fn find_arrow(before: &str, rest: &str) -> Option<(usize, (Heads, bool, bool))> {
    let c = rest.as_bytes()[0];
    if !matches!(c, b'-' | b'<' | b'.' | b'=' | 0xE2) {
        return None;
    }
    ARROWS.iter().find_map(|(written, heads, dashed, back, spaces)| {
        let after = rest.strip_prefix(written)?;
        // "Smoother: from 24 -> 60 frames" is a change of numbers in a line under a name.
        let number = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());
        if before.contains(": ") && number(after.trim_start().chars().next()) && number(before.trim_end().trim_end_matches('%').chars().last()) {
            return None;
        }
        let apart = before.ends_with(' ') && (after.is_empty() || after.starts_with(' '));
        (!spaces || apart).then_some((written.len(), (*heads, *dashed, *back)))
    })
}

// What lines mean on a board

/// An item or arrow that these lines made.
#[derive(Clone, Debug)]
struct New {
    id: String,
    fields: Fields,
    place: Vec<String>,
    section: Option<String>,
    /// The box it is in.
    level: Level,
    /// Had a line of its own outside every section, so an arrow in one does not pull it in.
    outside: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum Open {
    Section(String),
    Inside(String),
}
impl Open {
    fn id(&self) -> &str {
        match self {
            Open::Section(i) | Open::Inside(i) => i,
        }
    }
}

/// How far a name reaches. The same words may stand in several boxes.
#[derive(Clone, Copy, PartialEq)]
enum Reach {
    /// A line of its own in a box says what is in there.
    Here,
    /// The ends of an arrow: here, or in the boxes around.
    Around,
    /// To change, remove or place something it has to be there already, and may be anywhere.
    Anywhere,
}

/// Lines of SVG that are being gathered.
struct Sheet {
    /// The line above them, how far it is indented, and the line it stands on.
    head: (String, usize, usize),
    /// Nothing below it so far: it may still be the name of a section.
    begun: bool,
    text: String,
    first: usize,
    /// Its name has been said.
    named: bool,
    /// How many elements are open.
    deep: i64,
}
/// `Parcel at 0,0` without brackets around the place, as many write it.
fn placed_name(name: &str) -> String {
    let split = name.rsplit_once(" at ").or_else(|| name.rsplit_once(", at "));
    match split {
        Some((n, at)) if !n.trim().is_empty() && at.split_once(',').is_some_and(|(x, y)| [x, y].iter().all(|v| v.trim().parse::<f64>().is_ok())) => format!("{} [at {}]", n.trim().trim_end_matches(','), at.replace(' ', "")),
        _ => name.into(),
    }
}
/// `drawing Parcel [at 0,0]:`, with how far it is indented.
fn heads_drawing(line: &str) -> Option<(&str, usize)> {
    let t = line.trim_start();
    let name = t.trim_end().strip_prefix("drawing ")?.strip_suffix(':')?.trim();
    (!name.is_empty()).then(|| (name, line.len() - t.len()))
}
/// The same without its colon or with a capital, which only the SVG below it (`next`) tells from other words.
fn heads_drawing_loosely<'a>(line: &'a str, next: Option<&str>) -> Option<(&'a str, usize)> {
    let svg = next?.trim_start().strip_prefix('<')?.starts_with(|c: char| c.is_ascii_alphabetic());
    let t = line.trim_start();
    let (word, name) = t.split_once(' ')?;
    let name = name.trim().trim_end_matches(':').trim_end();
    (svg && word.eq_ignore_ascii_case("drawing") && !name.is_empty()).then(|| (name, line.len() - t.len()))
}
/// A drawing without anything drawn: what its line says by itself, which is a box or the name of a section.
fn undrawn(name: &str, indent: usize) -> Result<Option<Read>, String> {
    let placed = placed_name(name);
    let mut read = read_line(&format!("{}drawing {placed}:", " ".repeat(indent)))?;
    if let Some(r) = read.as_mut().filter(|_| placed.contains("[at ")) {
        r.notes.push(format!("{} has no SVG lines below it, so it is only a box. Lines such as `<rect .../>` below it, indented, make it a drawing", quote(&format!("drawing {}", name.trim()))));
    }
    Ok(read)
}
/// How many elements a line opens and does not close.
fn opens(line: &str) -> i64 {
    let mut n = 0;
    let bytes = line.as_bytes();
    for (k, b) in bytes.iter().enumerate() {
        match (b, bytes.get(k + 1)) {
            (b'<', Some(b'/')) => n -= 1,
            (b'<', Some(c)) if c.is_ascii_alphabetic() => n += 1,
            (b'/', Some(b'>')) => n -= 1,
            _ => {}
        }
    }
    n
}

/// Reads lines in order and remembers what they made, so more lines can follow later.
#[derive(Default)]
pub struct Reader {
    /// Does not know what is on the board, for pasting: a copy must become new items.
    apart: bool,
    /// The box all of it goes into, for pasting while one is in a box.
    pub base: Level,
    /// The box that the line which is read now is about.
    level: Level,
    /// Sections, and boxes one is drawing in, with how far they are indented.
    open: Vec<(usize, Open)>,
    /// The last line, if it was one plain item: a deeper line after it makes it a section.
    last: Option<(usize, String)>,
    new: Vec<New>,
    arrows: Vec<New>,
    /// Names that lines gave with `id=`, and earlier words of reworded items.
    names: HashMap<String, String>,
    /// A line across the board goes above what comes next.
    rule: bool,
    /// How far a box was indented that the line before opened.
    under: Option<usize>,
    /// The table that rows on the next line belong to, and how often each first cell came up in this list of rows.
    table: Option<String>,
    seen: HashMap<String, usize>,
    count: usize,
    /// JSON behind `with` that goes on in the next line, and where it began.
    json: Option<(usize, String)>,
    /// What looked odd about the last line has been understood.
    understood: bool,
    /// Places in the line at hand that lead nowhere.
    wrong_places: Vec<String>,
    ended: bool,
    /// How often new words looked like a mistake. Said a few times only.
    hints: usize,
    /// Saved styles that can be named in brackets here.
    pub styles: Styles,
    /// SVG of a drawing whose end has not come yet.
    sheet: Option<Sheet>,
    /// The drawing that SVG on the next lines belongs to.
    canvas: Option<String>,
    /// Where the 0,0 of drawings goes, where these lines say so.
    origins: HashMap<String, (f64, f64)>,
    /// Pieces for drawings, from the lines at hand: their fields, and what each drawing holds after them.
    pieces: Vec<Fields>,
    drawn: HashMap<String, Vec<Item>>,
    /// The folder with the files of the board, for pictures in a drawing.
    pub files: Option<std::path::PathBuf>,
    /// The board is laid out the compact way.
    pub snug: bool,
    /// Things that have a line of their own in a section.
    own_line: HashSet<String>,
    /// Arrows of a section that lead to something in another one: the section, the name, that thing, and the arrows.
    borrowed: Vec<(String, String, String, Vec<String>)>,
    /// The line before named a heading that is there: rows may follow, and make a table of it.
    headed: Option<(usize, String)>,
    /// Things whose lines go `Chair: Ada -> Treasurer: Ben`: a name with a line at both ends.
    called: HashSet<String>,
    /// Headings of these lines that arrows lead to or from: parts now, and what comes after each of them is in it.
    parted: Vec<String>,
    /// The line that is read now has the same steps as another section.
    repeats: bool,
}

fn palette(name: &str, work: &mut Work) -> Result<(), String> {
    let name = name.trim();
    let p = if matches!(name, "none" | "auto") { String::new() } else { crate::palette::read(name).ok_or_else(|| format!("there is no palette \"{name}\". There are {}, or any colour, as in [palette #5B9DFF]", crate::palette::NAMES.join(", ")))? };
    work.palette = Some(p);
    Ok(())
}

/// What a piece of Chalk comes down to, for `change`.
#[derive(Default, Debug)]
pub struct Work {
    pub input: Fields,
    /// Items these lines made earlier, which may be laid out again.
    pub again: HashSet<String>,
    pub title: Option<String>,
    /// A palette for the whole board. Empty for none.
    pub palette: Option<String>,
    pub doing: Option<String>,
    /// Lines that did not work, with their number.
    pub problems: Vec<(usize, String)>,
    pub notes: Vec<(usize, String)>,
}

pub fn norm(words: &str) -> String {
    words.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// Names of tables that say nothing beside the name of their part.
fn is_plain(name: &str) -> bool {
    let plain = ["a", "the", "result", "results", "status", "state", "table", "number", "numbers", "score", "scores", "scoreboard", "measure", "measures", "metric", "metrics", "overview", "summary", "progress", "now", "today", "data", "facts", "figures", "and"];
    norm(name).split(' ').all(|w| plain.contains(&w))
}

/// The board and the new things as these lines see them.
struct Book<'a> {
    board: Option<&'a Board>,
    by_words: HashMap<String, Vec<String>>,
    /// Notes by the name before their colon: `! Problem: sold out by 11`. It counts where nothing else is called like that.
    by_name: HashMap<String, Vec<String>>,
    /// Kind and section of everything there is.
    all: HashMap<String, (Kind, Option<String>)>,
    /// And its box.
    tree: Tree,
    arrows: HashMap<(String, String), String>,
    edits: Vec<(String, Fields)>,
    removed: Vec<String>,
}

enum Found {
    One(String),
    Many(Vec<String>),
    None,
}

impl Book<'_> {
    /// An item goes by all its words, by the name in its first line, and by either without Markdown.
    fn add_words(&mut self, id: &str, words: &str, boxed: bool) {
        let mut all = vec![norm(words)];
        if boxed {
            all.push(norm(words.split('\n').next().unwrap_or("")));
        }
        if words.contains(['*', '~', '=', '`', '[']) {
            all.extend(all.clone().iter().map(|w| norm(&bare(w))));
        }
        all.sort();
        all.dedup();
        for w in all.into_iter().filter(|w| !w.is_empty()) {
            self.by_words.entry(w).or_default().push(id.to_string());
        }
        if let Some((name, _)) = words.split_once(": ").filter(|(n, _)| (1..5).contains(&n.split(' ').count()) && !n.contains('\n')) {
            self.by_name.entry(norm(name)).or_default().push(id.to_string());
        }
    }
    fn drop_words(&mut self, id: &str) {
        self.by_words.values_mut().for_each(|l| l.retain(|i| i != id));
    }
    fn edit(&mut self, id: &str) -> &mut Fields {
        let at = self.edits.iter().position(|(i, _)| i == id).unwrap_or_else(|| {
            self.edits.push((id.to_string(), Map::new()));
            self.edits.len() - 1
        });
        &mut self.edits[at].1
    }
    /// Words that are there and differ from these only as a typing mistake does. "Server A" and "Server B",
    /// or "Step 1" and "Step 2", are two things.
    fn mistyped(&self, words: &str, level: Option<&str>) -> Option<String> {
        let low = norm(words);
        let mine: Vec<&str> = low.split(' ').collect();
        let slip = |a: &str, b: &str| {
            let least = a.chars().count().min(b.chars().count());
            a == b || least >= 4 && a.len().abs_diff(b.len()) <= 2 && !a.contains(|c: char| c.is_ascii_digit()) && distance(a, b) <= if least > 7 { 2 } else { 1 }
        };
        let near = self.by_words.iter().filter(|(w, l)| !l.is_empty() && w.len().abs_diff(low.len()) <= 3).find(|(w, l)| {
            if !l.iter().any(|i| self.tree.home(i) == level) {
                return false;
            }
            let theirs: Vec<&str> = w.split(' ').collect();
            theirs.len() == mine.len() && theirs.iter().zip(&mine).filter(|(a, b)| a != b).count() == 1 && theirs.iter().zip(&mine).all(|(a, b)| slip(a, b))
        })?;
        Some(self.board.and_then(|b| b.get(&near.1[0])).map_or(near.0.clone(), |i| i.text.clone()))
    }
    /// The way to an item through the boxes it is in.
    fn way(&self, id: &str) -> String {
        let words = |id: &str| self.by_words.iter().find(|(_, l)| l.iter().any(|i| i == id)).map_or(id.into(), |(w, _)| self.board.and_then(|b| b.get(id)).map_or(w.clone(), |i| called(i).to_string()));
        let sections = if self.board.is_some_and(|b| b.snug) { self.sections(self.all.get(id).and_then(|a| a.1.as_deref())) } else { vec![] };
        let mut way: Vec<String> = [id].into_iter().chain(sections.iter().map(String::as_str)).chain(self.tree.around(id)).map(|i| quote(&short_words(&words(i)))).collect();
        way.reverse();
        way.join(" / ")
    }
    /// The sections something is in, from the inside, beginning with this one.
    fn sections(&self, from: Option<&str>) -> Vec<String> {
        std::iter::successors(from.map(str::to_string), |s| self.all.get(s)?.1.clone()).take(50).collect()
    }
    /// Whether it is in a section that has nothing to do with this one.
    fn is_foreign(&self, id: &str, here: &str) -> bool {
        let Some(own) = self.all.get(id).and_then(|a| a.1.as_deref()) else { return false };
        !self.sections(Some(here)).iter().any(|s| s == own) && !self.sections(Some(own)).iter().any(|s| s == here)
    }
    /// Close words, for a hint.
    fn hint(&self, words: &str) -> String {
        let low = norm(words);
        let near = self.by_words.iter().filter(|(_, l)| !l.is_empty()).map(|(w, l)| (distance(&low, w), w, &l[0])).min();
        match near {
            Some((d, w, id)) if d <= 1 + low.chars().count() / 4 => {
                let shown = self.board.and_then(|b| b.get(id)).map_or(w.clone(), |i| i.text.clone());
                format!(". Did you mean \"{}\"?", short(&shown, 60))
            }
            _ => String::new(),
        }
    }
}

impl Reader {
    /// `Facts [heading]` with an arrow to it means the part below it, so it becomes one: up to the next heading, all of it is inside.
    fn part_headings(&mut self) {
        if !self.snug { return }
        let head = |n: &New| n.fields.get("kind") == Some(&json!("text")) && n.fields.get("size") == Some(&json!("l"));
        let ends: HashSet<String> = self.arrows.iter().flat_map(|a| [a.fields.get("from"), a.fields.get("to")]).flatten().filter_map(Value::as_str).map(str::to_string).collect();
        self.parted.extend(self.new.iter().filter(|n| head(n) && ends.contains(&n.id)).map(|n| n.id.clone()).collect::<Vec<_>>());
        let mut now: Option<(String, Option<String>, Level)> = None;
        let mut filled: HashSet<String> = HashSet::new();
        for n in &mut self.new {
            if self.parted.contains(&n.id) {
                now = Some((n.id.clone(), n.section.clone(), n.level.clone()));
            } else if head(n) || n.id == "title" {
                now = None;
            } else if let Some((id, home, level)) = now.as_ref().filter(|(id, home, level)| n.level == *level && (n.section == *home || n.section.as_ref() == Some(id))) {
                let _ = (home, level);
                n.section = Some(id.clone());
                filled.insert(id.clone());
            }
        }
        for n in self.new.iter_mut().filter(|n| self.parted.contains(&n.id)) {
            // With nothing below it, it is a thing like any other.
            n.fields.insert("kind".into(), json!(if filled.contains(&n.id) { "section" } else { "box" }));
            ["size", "style"].iter().for_each(|k| drop(n.fields.shift_remove(*k)));
        }
    }
    /// A new table or part with the name of a heading that has nothing below it stands where that heading was.
    fn fill_headings(&mut self, book: &mut Book) {
        let Some(board) = book.board.filter(|b| b.snug && !self.apart) else { return };
        let name = |t: &str| norm(crate::snug::name_of(t.split('\n').next().unwrap_or("")).0);
        if !self.new.iter().any(|n| matches!(n.fields.get("kind").and_then(Value::as_str), Some("table" | "section"))) { return }
        for h in crate::compact::empty_headings(board, &book.removed) {
            let (Some(i), home) = (board.get(&h), board.parent(&h).map(|p| p.id.clone())) else { continue };
            let Some(n) = self.new.iter_mut().find(|n| matches!(n.fields.get("kind").and_then(Value::as_str), Some("table" | "section")) && n.section == home && n.level == i.inside && name(n.fields.get("text").and_then(Value::as_str).unwrap_or("")) == name(&i.text)) else { continue };
            n.fields.insert("z".into(), json!(i.z));
            book.removed.push(h);
        }
        // Where the heading has something below it already, a table with its name comes first there, and needs no name of its own.
        for h in board.solids().filter(|i| i.kind == Kind::Text && i.size == crate::model::Size::L && !book.removed.contains(&i.id)) {
            let home = board.parent(&h.id).map(|p| p.id.clone());
            let Some(n) = self.new.iter_mut().find(|n| n.fields.get("kind") == Some(&json!("table")) && n.id > h.id && n.section == home && n.level == h.inside && name(n.fields.get("text").and_then(Value::as_str).unwrap_or("")) == name(&h.text)) else { continue };
            let rows = n.fields["text"].as_str().unwrap_or("").split_once('\n').map_or("", |t| t.1).to_string();
            n.fields.insert("text".into(), json!(format!("\n{rows}")));
            n.fields.insert("z".into(), json!(h.z));
        }
    }
    /// Arrows from one thing to everything in a part are one arrow to the part.
    fn one_arrow(&mut self, book: &mut Book, work: &mut Work) {
        if !self.snug { return }
        let end = |n: &New, k: &str| n.fields.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let home = |id: &str| self.new.iter().find(|n| n.id == id).map_or_else(|| book.all.get(id).and_then(|a| a.1.clone()), |n| n.section.clone());
        let mut found: Vec<(bool, String, String, Vec<String>)> = vec![];
        for (out, one, other) in [(true, "from", "to"), (false, "to", "from")] {
            let mut by: HashMap<(String, String), Vec<&New>> = HashMap::new();
            for a in self.arrows.iter().filter(|a| a.fields.get("kind") != Some(&json!("legend")) && !a.fields.contains_key("text") && !a.fields.contains_key("from_row") && !a.fields.contains_key("to_row")) {
                if let Some(s) = home(&end(a, other)) { by.entry((end(a, one), s)).or_default().push(a) }
            }
            for ((x, s), all) in by {
                let kids: HashSet<String> = self.new.iter().filter(|n| n.section.as_ref() == Some(&s) && !matches!(n.fields.get("kind").and_then(Value::as_str), Some("note" | "text"))).map(|n| n.id.clone()).collect();
                let reached: HashSet<String> = all.iter().map(|a| end(a, other)).collect();
                // Parts of a part, three and more. Two arrows to two boxes say more than one to both.
                let parts = kids.iter().all(|k| self.new.iter().any(|n| n.id == *k && n.fields.get("kind") == Some(&json!("section"))));
                if kids.len() > 1 && (parts || kids.len() > 2) && reached == kids && x != s && home(&x).as_ref() != Some(&s) && self.new.iter().any(|n| n.id == s) {
                    found.push((out, x, s, all.iter().map(|a| a.id.clone()).collect()));
                }
            }
        }
        found.sort();
        for (out, x, s, ids) in found {
            let words = |id: &str| short(&self.text_of(book, id), 60);
            work.notes.push((0, if out { format!("{} leads to everything in {}, so this is one arrow to that part", quote(&words(&x)), quote(&words(&s))) } else { format!("everything in {} leads to {}, so this is one arrow from that part", quote(&words(&s)), quote(&words(&x))) }));
            let mut ids = ids.into_iter();
            let first = ids.next();
            let gone: Vec<String> = ids.collect();
            if let Some(a) = self.arrows.iter_mut().find(|a| Some(&a.id) == first.as_ref()) {
                a.fields.insert(if out { "to" } else { "from" }.into(), json!(s));
            }
            self.arrows.retain(|a| !gone.contains(&a.id));
            book.removed.extend(gone.into_iter().filter(|g| book.board.is_some_and(|b| b.items.contains_key(g))));
        }
    }
    /// For pasting: everything becomes new, whatever is on the board already.
    pub fn on(hub: &crate::hub::Hub) -> Reader {
        Reader { styles: Styles::of_page(hub), files: Some(hub.files()), snug: hub.state().board.snug, ..Default::default() }
    }
    pub fn apart() -> Reader {
        Reader { apart: true, ..Default::default() }
    }

    /// The level a line is on, and the boxes around it, the nearest first.
    fn levels<'a>(&'a self, book: &'a Book) -> impl Iterator<Item = Option<&'a str>> {
        let own = self.level.as_deref();
        std::iter::successors(Some(own), |l| l.map(|b| book.tree.home(b)))
    }

    fn find(&self, book: &Book, words: &str, here: Option<&str>, section: Option<bool>, reach: Reach) -> Found {
        if let Some(id) = self.names.get(&norm(words)).filter(|id| book.all.contains_key(*id)) {
            return Found::One(id.clone());
        }
        // A line of its own in a section is about that section.
        let elsewhere = |id: &String| self.snug && reach == Reach::Here && here.is_some_and(|h| book.is_foreign(id, h));
        let mut all = book.by_words.get(&norm(words)).cloned().unwrap_or_default();
        if all.is_empty() && self.snug {
            // "Harbour" is "The Harbour", as long as only one of them is there.
            let low = norm(words);
            let other = low.strip_prefix("the ").map_or_else(|| format!("the {low}"), str::to_string);
            all = book.by_words.get(&other).filter(|l| l.len() == 1).cloned().unwrap_or_default();
        }
        if all.is_empty() && self.snug {
            all = book.by_name.get(&norm(words)).into_iter().flatten().filter(|i| book.all.get(*i).is_some_and(|a| matches!(a.0, Kind::Note | Kind::Section))).cloned().collect();
        }
        let mut found: Vec<String> = vec![];
        for level in self.levels(book) {
            found = all.iter().filter(|i| book.tree.home(i) == level).cloned().collect();
            if !found.is_empty() || reach == Reach::Here {
                break;
            }
        }
        if found.iter().all(elsewhere) {
            // Unless an arrow has only just named it over there: this is where it belongs.
            found.retain(|i| self.new.iter().any(|n| n.id == *i) && !self.own_line.contains(i));
            if found.len() > 1 { found.clear() }
        } else {
            found.retain(|i| !elsewhere(i));
        }
        let id = words.trim();
        // "Goal: be faster" may be written for the box with that name and that line under it.
        let whole = words.replacen(": ", " ", 1);
        let all = if all.is_empty() && reach == Reach::Anywhere && whole != words { book.by_words.get(&norm(&whole)).cloned().unwrap_or_default() } else { all };
        if found.is_empty() && reach == Reach::Anywhere {
            // The id of something near comes before the words of something far.
            if book.all.contains_key(id) && self.levels(book).any(|l| l == book.tree.home(id)) {
                return Found::One(id.into());
            }
            found = all.clone();
        }
        // A box and a section may share their words. What is asked for decides.
        if let (Some(want), true) = (section, found.len() > 1) {
            let fits: Vec<String> = found.iter().filter(|i| (book.all[*i].0 == Kind::Section) == want).cloned().collect();
            if !fits.is_empty() {
                found = fits;
            }
        }
        if found.len() > 1 {
            let same: Vec<String> = found.iter().filter(|i| book.all[*i].1.as_deref() == here).cloned().collect();
            if same.len() == 1 {
                found = same;
            } else if self.snug && same.is_empty() {
                // The nearest section around it, and then what is in none.
                let near = book.sections(here).into_iter().map(Some).chain([None]).map(|s| found.iter().filter(|i| book.all[*i].1 == s).cloned().collect::<Vec<_>>()).find(|n| !n.is_empty());
                found = near.unwrap_or(found);
            }
        }
        match found.len() {
            0 => {
                // An id names one thing wherever it is. But "cache" in another box is only another cache.
                if book.all.contains_key(id) && !all.iter().any(|i| i == id) && !elsewhere(&id.to_string()) {
                    return Found::One(id.into());
                }
                let way = steps(words);
                if way.len() > 1 { self.on_the_way(book, &way).map_or(Found::None, Found::One) } else { Found::None }
            }
            1 => Found::One(found.remove(0)),
            _ => Found::Many(found),
        }
    }

    /// `Two: tokens x 768` as `look` writes it means the box Two, whose second line that is. Also when these lines have only just made it.
    /// The second one is the line under its name, if it has none yet.
    fn by_both_lines(&self, book: &Book, words: &str, here: Option<&str>) -> Option<(String, Option<String>)> {
        let (name, under) = words.split_once(": ")?;
        let Found::One(id) = self.find(book, name, here, Some(true), Reach::Around) else { return None };
        if !can_hold(book.all[&id].0) {
            return None;
        }
        let said = |f: &Fields| f.get("text").and_then(Value::as_str).map(str::to_string);
        let new = self.new.iter().find(|n| n.id == id).and_then(|n| said(&n.fields));
        let edit = book.edits.iter().find(|(i, _)| *i == id).and_then(|(_, f)| said(f));
        let text = new.or(edit).or_else(|| Some(book.board?.get(&id)?.text.clone()))?;
        match text.split_once('\n') {
            Some((_, line)) => (norm(line) == norm(under)).then_some((id, None)),
            None => Some((id, Some(under.trim().to_string()))),
        }
    }

    /// "Web shop / Checkout": each name in the box before it. The first one can be anywhere.
    fn on_the_way(&self, book: &Book, way: &[String]) -> Option<String> {
        let (first, rest) = way.split_first()?;
        let Found::One(mut at) = self.find(book, first, None, self.snug.then_some(true), Reach::Anywhere) else { return None };
        for name in rest {
            let real = self.real_box(book, &at);
            let mut inside: Vec<&String> = book.by_words.get(&norm(name))?.iter().filter(|i| book.tree.home(i) == Some(&real) || book.all[*i].1.as_ref() == Some(&at)).collect();
            if self.snug && inside.len() > 1 {
                inside.retain(|i| book.all[*i].1.is_none());
            }
            let [one] = inside[..] else { return None };
            at = one.clone();
        }
        Some(at)
    }

    /// Where the inside of a box really is: in itself, or in the one it shares it with, also if these lines have only just said so.
    fn real_box(&self, book: &Book, id: &str) -> String {
        let mut at = id.to_string();
        for _ in 0..100 {
            let new = self.new.iter().find(|n| n.id == at).map(|n| n.fields.get("same"));
            let edit = book.edits.iter().rev().find_map(|(i, f)| (*i == at).then(|| f.get("same")).flatten());
            let next = match (edit, new) {
                (Some(v), _) | (None, Some(Some(v))) => v.as_str().map(str::to_string),
                (None, Some(None)) => None,
                (None, None) => book.board.and_then(|b| b.get(&at)?.same.clone()),
            };
            match next.filter(|n| book.all.contains_key(n)) {
                Some(n) => at = n,
                None => break,
            }
        }
        at
    }

    /// The same for lines that go inside, and says so: whoever writes there changes it for all of them.
    fn the_real(&self, book: &Book, id: String, notes: &mut Vec<String>) -> String {
        let real = self.real_box(book, &id);
        if real != id {
            notes.push(format!("{} has the same inside as {}, so this counts for both", short(&book.way(&id), 60), short(&book.way(&real), 60)));
        }
        real
    }

    /// Something that has to be there.
    fn known(&self, book: &Book, words: &str, here: Option<&str>) -> Result<String, String> {
        match self.find(book, words, here, None, Reach::Anywhere) {
            Found::One(id) => Ok(id),
            Found::Many(ids) => Err(several(book, words, &ids)),
            Found::None => Err(format!("there is no \"{}\"{}", short(words, 60), book.hint(words))),
        }
    }

    /// "Card provider red" and "Fraud check in Backend", which should have brackets. Only where nothing else can be
    /// meant: a colour, `done` or a look after the words of an item that was there before, or a section that is there.
    fn without_brackets(&self, book: &Book, m: &Mention, here: Option<&str>) -> Option<Mention> {
        if m.exact || m.details != Details::default() {
            return None;
        }
        let section = |p: &str| {
            let name = p.strip_prefix("in ").or(p.strip_prefix("inside "))?;
            matches!(self.find(book, name, here, Some(true), Reach::Around), Found::One(id) if book.all[&id].0 == Kind::Section).then_some(())
        };
        let clear = |p: &str| matches!(p, "done" | "fill" | "filled" | "outline" | "dashed") || read_color(&json!(p)).is_ok();
        for (at, _) in m.words.match_indices(' ').collect::<Vec<_>>().into_iter().rev() {
            let (before, rest) = (&m.words[..at], m.words[at + 1..].trim());
            let known = |words: &str| matches!(self.find(book, words, here, None, Reach::Around), Found::One(id) if book.board.is_some_and(|b| b.get(&id).is_some()));
            let Ok((name, _)) = take_details(before, &mut vec![]) else { continue };
            let parts: Vec<&str> = rest.split(',').map(str::trim).collect();
            let fits = if known(&name) { parts.iter().all(|p| clear(&p.to_lowercase()) || section(p).is_some()) } else { parts.len() == 1 && section(rest).is_some() };
            if fits {
                let (words, mut details) = take_details(&format!("{name} [{rest}]"), &mut vec![]).ok()?;
                let (_, own) = take_details(before, &mut vec![]).ok()?;
                details.fields.extend(own.fields);
                return Some(Mention { words, details, under: None, exact: true });
            }
        }
        None
    }

    /// "Cart [in Checkout]" is the Cart that is in there, if there is one. Out on the page comes the only one there is.
    fn placed(&self, book: &Book, m: &Mention, here: Option<&str>) -> Option<String> {
        let (way, name) = m.details.place.iter().find(|(w, _)| w == "inside" || w == "on the page")?;
        let same = book.by_words.get(&norm(&m.words))?;
        if way == "on the page" {
            let Found::One(id) = self.find(book, &m.words, None, None, Reach::Anywhere) else { return None };
            return same.iter().find(|i| book.tree.home(i).is_none()).cloned().or(Some(id));
        }
        let Found::One(b) = self.find(book, name, here, Some(true), Reach::Anywhere) else { return None };
        let b = self.real_box(book, &b);
        same.iter().find(|i| book.tree.home(i) == Some(&b) || book.all[*i].1.as_ref() == Some(&b)).cloned()
    }

    /// Finds an item or makes it. `alone` when it is the only thing on its line.
    fn mention(&mut self, book: &mut Book, m: &Mention, here: Option<&str>, alone: bool, notes: &mut Vec<String>) -> Result<String, String> {
        let mut own = None;
        let laid = |f: &Fields| !f.contains_key("x") && !matches!(f.get("kind").and_then(Value::as_str), Some("image" | "drawing" | "text"));
        if self.snug && m.details.fields.contains_key("w") && laid(&m.details.fields) && !matches!(self.find(book, &m.words, here, None, Reach::Here), Found::One(id) if matches!(book.all[&id].0, Kind::Image | Kind::Drawing | Kind::Pen | Kind::Text) && self.text_of(book, &id) != m.words) {
            own = Some(m.clone());
            size_as_words(&mut own.as_mut().unwrap().details.fields);
        }
        let m = own.as_ref().unwrap_or(m);
        let id = self.mention_it(book, m, here, alone, notes)?;
        if alone && here.is_some() {
            self.own_line.insert(id.clone());
        }
        Ok(id)
    }
    fn mention_it(&mut self, book: &mut Book, m: &Mention, here: Option<&str>, alone: bool, notes: &mut Vec<String>) -> Result<String, String> {
        let wants_section = m.details.fields.get("kind") == Some(&json!("section"));
        // The title said once more, with its details: `Mill [40 people, since 1920]`.
        if self.snug && alone && here.is_none() && self.level.is_none() && !self.apart && m.details.id.is_none() && m.details.fields.keys().all(|k| matches!(k.as_str(), "tag" | "facts" | "icon" | "color")) {
            let old = book.board.and_then(|b| b.solids().find(|i| crate::snug::is_title(i) && i.inside.is_none() && i.id != "title" && norm(i.text.split('\n').next().unwrap_or("")) == norm(&m.words)));
            if let Some(i) = old.filter(|i| !book.removed.contains(&i.id)) {
                let quiet: Vec<String> = m.under.iter().cloned().chain(m.details.fields.get("tag").and_then(Value::as_str).unwrap_or("").split(", ").map(str::to_string)).filter(|t| !t.is_empty()).collect();
                let mut f = m.details.fields.clone();
                f.shift_remove("tag");
                if !quiet.is_empty() { f.insert("text".into(), json!(format!("{}\n{}", i.text.split('\n').next().unwrap_or(""), quiet.join(" \u{b7} ")))); }
                if !f.is_empty() { book.edits.push((i.id.clone(), f)) }
                return Ok(i.id.clone());
            }
        }
        // `! Problem: sold out by 11` is the Problem that an arrow has named a moment ago.
        if self.snug && alone && m.details.id.is_none() && m.details.fields.get("kind") == Some(&json!("note")) {
            if let Some((name, _)) = m.words.split_once(": ").filter(|(n, _)| n.split(' ').count() < 5) {
                if let Found::One(id) = self.find(book, name, here, Some(false), Reach::Here) {
                    if book.all[&id].0 == Kind::Box && self.is_only_named(&id) && !self.own_line.contains(&id) {
                        let section = here.map(str::to_string);
                        if let Some(n) = self.new.iter_mut().find(|n| n.id == id) {
                            n.fields.insert("text".into(), json!(m.words));
                            n.outside |= here.is_none();
                            if here.is_some() { n.section = section.clone() }
                        }
                        book.drop_words(&id);
                        book.all.insert(id.clone(), (Kind::Note, if here.is_some() { section } else { book.all[&id].1.clone() }));
                        book.add_words(&id, &m.words, false);
                        self.details(book, &id, &m.details, here)?;
                        return Ok(id);
                    }
                }
            }
        }
        let found = match &m.details.id {
            Some(id) => match self.names.get(&norm(id)).or(book.all.contains_key(id).then_some(id)) {
                Some(id) if book.all.contains_key(id) => Found::One(id.clone()),
                _ => Found::None,
            },
            None => match self.placed(book, m, here) {
                Some(id) => Found::One(id),
                None => self.find(book, &m.words, here, Some(wants_section), if alone { Reach::Here } else { Reach::Around }),
            },
        };
        // `Prices:` where only a heading says Prices so far: the part comes below it, or in its place if it is empty.
        let found = match found {
            Found::One(id) if self.snug && wants_section && heading_on(book, &id) => Found::None,
            f => f,
        };
        // Of several with this name an arrow means the one that other arrows lead to already.
        let found = match found {
            Found::Many(ids) if self.snug && !alone && !here.is_some_and(|h| ids.iter().all(|i| book.is_foreign(i, h))) => {
                let ends = |id: &String| self.arrows.iter().any(|a| [a.fields.get("from"), a.fields.get("to")].contains(&Some(&json!(id)))) || book.board.is_some_and(|b| b.arrows().any(|a| a.from.as_ref() == Some(id) || a.to.as_ref() == Some(id)));
                let joined: Vec<&String> = ids.iter().filter(|i| ends(i)).collect();
                if let [one] = joined[..] {
                    let one = one.clone();
                    notes.push(format!("{} is the one in {}, where the other arrows are", quote(&short(&m.words, 60)), book.way(&one)));
                    Found::One(one)
                } else { Found::Many(ids) }
            }
            f => f,
        };
        // Between two sections that have the same names inside, each arrow stays in its own.
        let found = match (found, here) {
            (Found::One(id), Some(h)) if self.snug && !alone && m.details.id.is_none() && !m.words.contains(" / ") && book.is_foreign(&id, h) => {
                if self.repeats { Found::None } else {
                    self.borrowed.push((h.to_string(), norm(&m.words), id.clone(), vec![]));
                    Found::One(id)
                }
            }
            (Found::Many(ids), Some(h)) if self.snug && !alone && ids.iter().all(|i| book.is_foreign(i, h)) => Found::None,
            (f, _) => f,
        };
        let id = match found {
            Found::Many(ids) => return Err(several(book, &m.words, &ids)),
            Found::One(id) => {
                self.rule = false;
                let (kind, home) = book.all[&id].clone();
                // An arrow named it a moment ago, and now it turns out to be a section.
                let grows = wants_section && kind == Kind::Box && m.under.is_none() && self.is_only_named(&id);
                if let Some(n) = self.new.iter_mut().find(|n| grows && n.id == id) {
                    n.fields.insert("kind".into(), json!("section"));
                    book.all.insert(id.clone(), (Kind::Section, home.clone()));
                } else if wants_section && !matches!(kind, Kind::Section | Kind::Table) {
                    return Err(format!("\"{}\" is already there as a {}. Give the section other words", m.words, kind.word()));
                }
                if let Some(n) = self.new.iter_mut().find(|n| n.id == id) {
                    n.outside |= alone && here.is_none();
                    // Made by an arrow a moment ago, and now part of a section: that is where it belongs.
                    if (alone || !n.outside) && (home.is_none() || self.snug && alone && here.is_some_and(|h| book.is_foreign(&id, h))) && here.is_some() && here != Some(id.as_str()) && n.level == self.level {
                        n.section = here.map(str::to_string);
                        book.all.insert(id.clone(), (kind, n.section.clone()));
                    }
                }
                id
            }
            Found::None => {
                if let Some(meant) = self.without_brackets(book, m, here).filter(|_| !self.apart) {
                    let rest = m.words.get(meant.words.len()..).unwrap_or("").trim().trim_start_matches('[').replace(']', ",");
                    notes.push(format!("read as {} [{}]. Details go in square brackets", quote(&meant.words), rest.trim()));
                    return self.mention(book, &meant, here, alone, notes);
                }
                if m.details.fields.get("kind") == Some(&json!("image")) {
                    return Err("pictures come from the person, by pasting or dropping them".into());
                }
                let taken = |id: &String| book.all.contains_key(id) || book.board.is_some_and(|b| b.items.contains_key(id));
                let wish = m.details.id.clone().filter(|_| !self.apart).unwrap_or_else(|| slug(&m.words));
                let mut id = wish.clone();
                let mut k = 2;
                while taken(&id) {
                    id = format!("{wish}-{k}");
                    k += 1;
                }
                if let Some(name) = &m.details.id {
                    self.names.insert(norm(name), id.clone());
                }
                if let Some(other) = book.by_words.get(&norm(&m.words)).and_then(|l| l.first()).filter(|o| !(self.snug && here.is_some() && (self.repeats || self.own_line.contains(*o) || self.new.iter().any(|n| n.id == **o)))).filter(|o| !heading_on(book, o)).filter(|_| !self.apart && self.level == self.base && self.hints < 5) {
                    self.hints += 1;
                    notes.push(format!("\"{}\" is new here. The other one is {}", short(&m.words, 60), book.way(other)));
                }
                if let Some(near) = book.mistyped(&m.words, self.level.as_deref()).filter(|_| !self.apart && self.hints < 5) {
                    self.hints += 1;
                    notes.push(format!("\"{}\" is new. Did you mean \"{}\"?", short(&m.words, 60), short(&near, 60)));
                }
                let mut fields = Map::new();
                fields.insert("id".into(), json!(id));
                fields.insert("kind".into(), json!("box"));
                fields.insert("text".into(), json!(m.under.as_ref().map_or(m.words.clone(), |u| format!("{}\n{u}", m.words))));
                let kind = m.details.fields.get("kind").and_then(Value::as_str).and_then(Kind::read).unwrap_or(Kind::Box);
                if here.is_none() && std::mem::take(&mut self.rule) {
                    fields.insert("rule".into(), json!(true));
                }
                self.new.push(New { id: id.clone(), fields, place: vec![], section: here.map(str::to_string), level: self.level.clone(), outside: alone && here.is_none() });
                book.all.insert(id.clone(), (kind, here.map(str::to_string)));
                book.tree.put(&id, self.level.clone());
                if m.details.id.is_none() || !m.words.is_empty() {
                    book.add_words(&id, &m.words, true);
                }
                // Arrows of this section went to the one in another section, because this one was not there yet.
                for (_, _, other, arrows) in self.borrowed.extract_if(.., |b| alone && Some(b.0.as_str()) == here && b.1 == norm(&m.words)) {
                    for n in self.arrows.iter_mut().filter(|n| arrows.contains(&n.id)) {
                        for end in ["from", "to"] {
                            if n.fields.get(end) == Some(&json!(other)) { n.fields.insert(end.into(), json!(id)); }
                        }
                    }
                    let ours: Vec<_> = book.arrows.iter().filter(|(_, a)| arrows.contains(a)).map(|(k, a)| (k.clone(), a.clone())).collect();
                    for ((f, t), a) in ours {
                        book.arrows.remove(&(f.clone(), t.clone()));
                        let new = |e: String| if e == other { id.clone() } else { e };
                        book.arrows.insert((new(f), new(t)), a);
                    }
                }
                id
            }
        };
        if let Some(under) = &m.under {
            self.put_under(book, &id, under)?;
        }
        self.details(book, &id, &m.details, here)?;
        Ok(id)
    }

    /// The lines under a name are replaced, the name stays as it is.
    fn put_under(&mut self, book: &mut Book, id: &str, under: &str) -> Result<(), String> {
        match book.all[id].0 {
            Kind::Section if self.snug => {}
            Kind::Section => return Err("a section has only a title. Put a note in it, or give the box other words".into()),
            Kind::Table => return Err("a table changes by its rows: its name with a colon, and then lines like `| Apple | 3 |`".into()),
            _ => {}
        }
        // On a compact board the line of a part stands small beside its name.
        let part = book.all[id].0 == Kind::Section;
        let with = |old: &str| { let first = old.split('\n').next().unwrap_or(""); if part { format!("{}: {under}", first.split(": ").next().unwrap_or("")) } else { format!("{first}\n{under}") } };
        if let Some(n) = self.new.iter_mut().find(|n| n.id == id) {
            let text = with(n.fields.get("text").and_then(Value::as_str).unwrap_or(""));
            n.fields.insert("text".into(), json!(text));
        } else if let Some(i) = book.board.and_then(|b| b.get(id)) {
            let text = with(&i.text);
            if text != i.text {
                book.edit(id).insert("text".into(), json!(text));
            }
        }
        Ok(())
    }

    /// What a place in brackets means: how, by what, and for "between" the other one.
    fn place(&mut self, book: &mut Book, id: &str, way: &str, name: &str, here: Option<&str>) -> Result<(String, String, Option<String>), String> {
        if way == "on the page" {
            return Ok((way.into(), String::new(), None));
        }
        if way == "between" {
            let (a, (), b) = split_outside(name, |_, r| r.starts_with(" and ").then_some((5, ()))).ok_or("write \"between A and B\"")?;
            return Ok((way.into(), self.known(book, &unquote(a), here)?, Some(self.known(book, &unquote(b), here)?)));
        }
        let wants = match way {
            "inside" => Some(true),
            SAME => Some(false),
            _ => None,
        };
        match self.find(book, name, here, wants, Reach::Anywhere) {
            Found::One(i) if way == SAME => {
                let real = self.real_box(book, &i);
                let words = |id: &str| short(&book.way(id), 60);
                let within = |a: &str| book.tree.is_within(id, a);
                if real == id {
                    Err("a box cannot share its own inside".into())
                } else if !can_hold(book.all[&real].0) {
                    Err(format!("a {} has no inside that could be shared", book.all[&real].0.word()))
                } else if within(&real) {
                    Err(format!("{} is in {}, so sharing that inside would never end", words(id), words(&real)))
                } else if book.all.keys().any(|k| book.tree.home(k) == Some(id)) {
                    Err(format!("{} has things of its own inside. Take them out first, or leave it as it is", words(id)))
                } else {
                    Ok((way.into(), real, None))
                }
            }
            Found::One(i) if i == id => Err("it cannot be placed by itself".into()),
            Found::One(i) => Ok((way.into(), i, None)),
            Found::Many(ids) => Err(several(book, name, &ids)),
            Found::None => {
                // `below Alpha, first`: the comma ended the name.
                let whole = book.by_words.keys().find(|w| w.strip_prefix(&norm(name)).is_some_and(|r| r.starts_with(',')));
                let hint = whole.map_or_else(|| book.hint(name), |w| format!(". A name with a comma needs quotes, as in {way} \"{w}\""));
                Err(if way == SAME { format!("there is no \"{}\" whose inside it could share{hint}", short(name, 60)) } else { format!("there is no \"{}\" to place it {way}{hint}", short(name, 60)) })
            }
        }
    }

    /// Adds details to an item. On something that is already on the board only what is different counts,
    /// so sending a line again changes nothing.
    fn details(&mut self, book: &mut Book, id: &str, d: &Details, here: Option<&str>) -> Result<(), String> {
        // Neither is an icon that is not there.
        let known: Details;
        let d = match d.fields.get("icon").and_then(Value::as_str).filter(|n| !n.is_empty() && *n != "none" && crate::icons::find(n).is_none()) {
            Some(name) => {
                self.wrong_places.push({ let said = crate::icons::hint(name); format!("{said}{} The rest of the line is drawn.", if said.ends_with('?') { "" } else { "." }) });
                let mut less = d.clone();
                less.fields.shift_remove("icon");
                known = less;
                &known
            }
            None => d,
        };
        let mut place = vec![];
        let mut same = None;
        for (way, name) in &d.place {
            match self.place(book, id, way, name, here) {
                Ok(p) if p.0 == SAME => same = Some(json!(p.1)),
                Ok(mut p) => {
                    if p.0 == "inside" {
                        p.1 = self.real_box(book, &p.1);
                    }
                    place.push(p);
                }
                // A wrong place is no reason to lose the colour, the kind and the arrows of the line.
                Err(e) => self.wrong_places.push(format!("{e}{} The rest of the line is drawn.", if e.ends_with(['.', '?']) { "" } else { "." })),
            }
        }
        let words = |p: &(String, String, Option<String>)| match &p.2 {
            Some(b) => format!("between {} and {b}", p.1),
            None => format!("{} {}", p.0, p.1),
        };
        if let Some(n) = self.new.iter_mut().find(|n| n.id == id) {
            for (k, v) in &d.fields {
                let v = match k.as_str() {
                    "facts" => crate::facts::joined(n.fields.get(k).unwrap_or(&Value::Null), v),
                    "tag" => json!(joined_tags(n.fields.get(k).and_then(Value::as_str).unwrap_or(""), v.as_str().unwrap_or(""))),
                    _ => v.clone(),
                };
                n.fields.insert(k.clone(), v);
            }
            if let Some(b) = same {
                n.fields.insert("same".into(), b);
            }
            if let Some(kind) = d.fields.get("kind").and_then(Value::as_str).and_then(Kind::read) {
                book.all.entry(id.to_string()).and_modify(|a| a.0 = kind);
            }
            for p in &place {
                if p.0 == "on the page" {
                    (n.section, n.level) = (None, None);
                } else if p.0 == "inside" {
                    // In a box, or in a section, which is in a box or on the page itself.
                    let section = book.all[&p.1].0 == Kind::Section;
                    n.section = section.then(|| p.1.clone());
                    n.level = if section { book.tree.home(&p.1).map(str::to_string) } else { Some(p.1.clone()) };
                }
                if p.0 == "inside" || p.0 == "on the page" {
                    book.all.entry(id.to_string()).and_modify(|a| a.1 = n.section.clone());
                    book.tree.put(id, n.level.clone());
                } else {
                    n.place = vec![words(p)];
                }
            }
            return Ok(());
        }
        let Some(item) = book.board.and_then(|b| b.get(id)) else { return Ok(()) };
        let mut fields = d.fields.clone();
        if let Some(b) = same {
            fields.insert("same".into(), b);
        }
        if let Some(f) = fields.get_mut("facts") {
            let now = book.edits.iter().find(|(i, _)| i == id).and_then(|(_, f)| f.get("facts").cloned()).unwrap_or(item.get("facts"));
            *f = crate::facts::joined(&now, f);
        }
        if let Some(t) = fields.get_mut("tag") {
            let now = book.edits.iter().find(|(i, _)| i == id).and_then(|(_, f)| f.get("tag").cloned()).unwrap_or(item.get("tag"));
            *t = json!(joined_tags(now.as_str().unwrap_or(""), t.as_str().unwrap_or("")));
            let new = t.as_str().unwrap_or("").to_string();
            let text = book.edits.iter().find(|(i, _)| i == id).and_then(|(_, f)| f.get("text")).and_then(Value::as_str).unwrap_or(&item.text);
            // Said twice, it is there already.
            if let Some(text) = crate::change::with_tags(item.kind, item.id == "title", text, &new).filter(|_| !text.contains(&new)) {
                fields.insert("text".into(), json!(text));
            }
        }
        // A shape on a note makes it a box, but a sign on a box does not make it a note.
        let sign = fields.get("kind") == Some(&json!("note")) && !fields.contains_key("shape") && fields.contains_key("meaning");
        // `API [heading]` makes the words of a box that is there larger, and no more.
        let larger = fields.get("kind") == Some(&json!("text")) && matches!(fields.get("size").and_then(Value::as_str), Some("l" | "xl")) && item.kind != Kind::Text;
        // `Prices [table]` takes a chart back to its rows.
        if item.kind == Kind::Table && fields.get("kind") == Some(&json!("table")) && !fields.contains_key("style") && !fields.contains_key("goal") {
            fields.insert("style".into(), json!("fill"));
        }
        if sign || larger || matches!(item.kind, Kind::Section | Kind::Arrow | Kind::Pen | Kind::Image | Kind::Table) {
            fields.shift_remove("kind");
        }
        if fields.contains_key("done") && fields["done"].is_null() && item.done != Some(true) {
            fields.shift_remove("done");
        }
        // What is on the board already does not become a suggestion again.
        if fields.get("maybe") == Some(&json!(true)) && !item.maybe {
            fields.shift_remove("maybe");
        }
        fields.retain(|k, v| {
            let mut wish = item.clone();
            wish.set(k, v).is_err() || wish != *item
        });
        let board = book.board.unwrap();
        let holds = |p: &(String, String, Option<String>)| {
            if p.0 == "on the page" {
                return item.inside.is_none();
            }
            let (r, Some(o)) = (item.rect(), board.get(&p.1).map(Item::rect)) else { return false };
            if p.0 != "inside" && board.get(&p.1).is_some_and(|o| o.inside != item.inside) {
                return false;
            }
            match p.0.as_str() {
                "right of" => r.x >= o.right() && r.y < o.bottom() && r.bottom() > o.y,
                "left of" => r.right() <= o.x && r.y < o.bottom() && r.bottom() > o.y,
                "above" => r.bottom() <= o.y && r.x < o.right() && r.right() > o.x,
                "below" => r.y >= o.bottom() && r.x < o.right() && r.right() > o.x,
                "inside" => item.inside.as_ref() == Some(&p.1) || board.parent(id).is_some_and(|s| s.id == p.1),
                _ => false,
            }
        };
        let out = place.iter().any(|p| p.0 == "on the page" && !holds(p));
        // From this line on it is there.
        let goes = place.iter().find(|p| p.0 == "inside" && !holds(p)).map(|p| if book.all[&p.1].0 == Kind::Section { book.tree.home(&p.1).map(str::to_string) } else { Some(p.1.clone()) });
        if let Some(to) = goes.or(out.then_some(None)) {
            for i in board.contents(id).iter().chain([&id.to_string()]) {
                book.tree.put(i, to.clone());
            }
        }
        let place: Vec<String> = place.iter().filter(|p| p.0 != "on the page" && !holds(p)).map(words).collect();
        if out {
            book.edit(id).insert("level".into(), Value::Null);
        }
        if !fields.is_empty() || !place.is_empty() {
            let edit = book.edit(id);
            edit.extend(fields);
            if !place.is_empty() {
                edit.insert("place".into(), json!(place.join(", ")));
            }
        }
        Ok(())
    }

    /// Sets the level the line is on, and gives the section it is in.
    fn whereabouts(&mut self) -> Option<String> {
        let inside = self.open.iter().rev().find(|(_, o)| matches!(o, Open::Inside(_)));
        self.level = inside.map(|(_, o)| o.id().to_string()).or(self.base.clone());
        match self.open.last() {
            Some((_, Open::Section(id))) => Some(id.clone()),
            _ => None,
        }
    }
    /// Named by an arrow a moment ago and nothing more, so it can still become a section.
    fn is_only_named(&self, id: &str) -> bool {
        self.new.iter().any(|n| n.id == id && !n.outside && !n.fields.contains_key("shape"))
    }

    /// One end of an arrow: an item, or `Prices | Apple`, a row of a table.
    fn hang(&mut self, book: &mut Book, m: &Mention, here: Option<&str>, notes: &mut Vec<String>) -> Result<(String, String), String> {
        if let Some((name, row)) = m.words.split_once(" | ").filter(|_| !m.exact) {
            if let Found::One(id) = self.find(book, name, here, None, Reach::Around) {
                if book.all[&id].0 == Kind::Table {
                    let rows = table::read(&self.text_of(book, &id)).1;
                    let key = table::key(row);
                    let found = rows.iter().find(|r| table::key(&r[0]) == key).ok_or_else(|| {
                        let all: Vec<&str> = rows.iter().skip(1).take(12).map(|r| table::tint(&r[0]).0).collect();
                        format!("\"{}\" has no row \"{}\". Its rows: {}", short(name, 60), short(row, 60), all.join(", "))
                    })?;
                    return Ok((id, bare(table::tint(&found[0]).0)));
                }
            }
        }
        Ok((self.mention(book, m, here, false, notes)?, String::new()))
    }
    /// The words of an item as these lines have them so far.
    fn text_of(&self, book: &Book, id: &str) -> String {
        let fresh = self.new.iter().chain(&self.arrows).find(|n| n.id == id).and_then(|n| n.fields.get("text"));
        let edited = book.edits.iter().find(|(i, _)| i == id).and_then(|(_, f)| f.get("text"));
        fresh.or(edited).and_then(Value::as_str).map(str::to_string).or_else(|| Some(book.board?.get(id)?.text.clone())).unwrap_or_default()
    }
    fn put_text(&mut self, book: &mut Book, id: &str, text: String) {
        if let Some(n) = self.new.iter_mut().chain(&mut self.arrows).find(|n| n.id == id) {
            n.fields.insert("text".into(), json!(text));
        } else if self.text_of(book, id) != text {
            book.edit(id).insert("text".into(), json!(text));
        }
    }
    /// A new thing without anything in it becomes a table, now that rows follow. Whether it is one.
    fn make_table(&mut self, book: &mut Book, id: &str) -> bool {
        if book.all.get(id).is_some_and(|a| a.0 == Kind::Table) {
            return true;
        }
        let full = self.new.iter().any(|n| n.section.as_deref() == Some(id));
        let Some(n) = self.new.iter_mut().find(|n| n.id == id).filter(|_| !full) else { return false };
        n.fields.insert("kind".into(), json!("table"));
        n.fields.shift_remove("shape");
        book.all.entry(id.to_string()).and_modify(|a| a.0 = Kind::Table);
        if let Some((name, fields)) = n.fields.get("text").and_then(Value::as_str).and_then(as_chart) {
            n.fields.extend(fields);
            n.fields.insert("text".into(), json!(name));
            book.add_words(id, &name, true);
        }
        true
    }
    fn style_of(&self, book: &Book, id: &str) -> Option<Style> {
        let fresh = self.new.iter().find(|n| n.id == id).and_then(|n| n.fields.get("style"));
        let edited = book.edits.iter().find(|(i, _)| i == id).and_then(|(_, f)| f.get("style"));
        fresh.or(edited).and_then(Value::as_str).and_then(Style::read).or_else(|| Some(book.board?.get(id)?.style))
    }
    /// `with {...}` below a chart.
    fn lay_over(&mut self, book: &mut Book, json: &str) -> Result<(), String> {
        let id = self.table.clone().ok_or("`with` belongs below a chart: its name with a colon, then its rows, then `with {...}`")?;
        let words = crate::echarts::read_with(&json!(json))?;
        let kinds = crate::echarts::names();
        match self.style_of(book, &id) {
            Some(s) if crate::echarts::KINDS.contains(&s) => {}
            Some(s) if crate::chart::is_style(s) => return Err(format!("`with` is for charts that ECharts draws: {kinds}. A [{}] chart has `goal` and colours. For more write it as [chart custom] with a whole ECharts description", s.word())),
            _ => return Err(format!("`with` needs a kind of chart in brackets behind the name: {kinds}")),
        }
        if !self.make_table(book, &id) {
            return Err("`with` belongs below a chart, and this is a section with other things in it".into());
        }
        let v = json!(words);
        if let Some(n) = self.new.iter_mut().find(|n| n.id == id) {
            n.fields.insert("with".into(), v);
        } else if book.board.and_then(|b| b.get(&id)).is_none_or(|i| i.with != words) {
            book.edit(&id).insert("with".into(), v);
        }
        Ok(())
    }
    /// Where the words of the columns stand. It is kept with the head, `Price {right}`.
    fn sides(&mut self, book: &mut Book, sides: &[Option<Side>]) {
        let Some(id) = self.table.clone().filter(|t| book.all.get(t).is_some_and(|a| a.0 == Kind::Table)) else { return };
        // A chart puts its numbers where they belong.
        if self.style_of(book, &id).is_some_and(crate::chart::is_style) {
            return;
        }
        let old = self.text_of(book, &id);
        let mut lines: Vec<String> = old.split('\n').map(str::to_string).collect();
        if let Some(head) = lines.get_mut(1) {
            let put = |(k, c): (usize, String)| sides.get(k).copied().flatten().map_or(c.clone(), |s| table::put(&c, s));
            *head = table::line(&table::cells(head).into_iter().enumerate().map(put).collect::<Vec<_>>());
            self.put_text(book, &id, lines.join("\n"));
        }
    }
    /// A row goes to the table named on the line before. One with the same first cell is replaced, others are added.
    fn row(&mut self, book: &mut Book, here: Option<&str>, cells: &[String]) -> Result<(), String> {
        let named = self.table.clone().or(here.map(str::to_string)).map(|t| self.table_in(book, &t).unwrap_or(t));
        let id = match named {
            Some(id) => id,
            None => {
                // One without a name is known by its first row.
                let bare = |r: &[String]| r.iter().map(|c| table::tint(c).0.to_string()).collect::<Vec<_>>();
                let head = bare(cells);
                let there = book.board.filter(|_| !self.apart).and_then(|b| b.solids().find(|i| i.kind == Kind::Table && i.inside == self.level && called(i).is_empty() && i.text.split('\n').nth(1).is_some_and(|l| bare(&table::cells(l)) == head)));
                there.map(|i| i.id.clone()).unwrap_or_else(|| {
                    let id = (1..).map(|k| if k == 1 { "table".into() } else { format!("table-{k}") }).find(|i| !book.all.contains_key(i) && book.board.is_none_or(|b| !b.items.contains_key(i))).unwrap();
                    let fields = Map::from_iter([("id".to_string(), json!(id)), ("kind".into(), json!("table")), ("text".into(), json!(""))]);
                    self.new.push(New { id: id.clone(), fields, place: vec![], section: here.map(str::to_string), level: self.level.clone(), outside: here.is_none() });
                    book.all.insert(id.clone(), (Kind::Table, here.map(str::to_string)));
                    book.tree.put(&id, self.level.clone());
                    id
                })
            }
        };
        if !self.make_table(book, &id) {
            return Err("rows need a table: its name with a colon on the line before, one that is not a section or box already".into());
        }
        if self.table.as_ref() != Some(&id) {
            self.seen.clear();
            self.table = Some(id.clone());
        }
        let old = self.text_of(book, &id);
        // A flow is known by both of its ends, and what is in a group by the group and its name.
        let both = cells.len() > 2 && matches!(self.style_of(book, &id), Some(Style::Sankey | Style::Treemap | Style::Sunburst));
        let key_of = |cells: &[String]| if both { format!("{}\u{1}{}", table::key(&cells[0]), cells.get(1).map_or(String::new(), |c| table::key(c))) } else { table::key(&cells[0]) };
        let (mut lines, key) = (old.split('\n').map(str::to_string).collect::<Vec<_>>(), key_of(cells));
        let nth = self.seen.entry(key.clone()).or_default();
        let same: Vec<usize> = (1..lines.len()).filter(|k| key_of(&table::cells(&lines[*k])) == key).collect();
        match same.get(*nth) {
            Some(k) => {
                // A colour that was there stays, and where the words stand, unless something new is said.
                let was = table::cells(&lines[*k]);
                let keep = |(k, c): (usize, &String)| was.get(k).map_or(c.clone(), |w| table::like(w, c));
                lines[*k] = table::line(&cells.iter().enumerate().map(keep).collect::<Vec<_>>());
            }
            None => lines.push(table::line(cells)),
        }
        *nth += 1;
        self.put_text(book, &id, lines.join("\n"));
        Ok(())
    }

    fn link(&mut self, book: &mut Book, a: (String, String), b: (String, String), l: &Link) -> Result<(), String> {
        if a == b || a.0 == b.0 && (a.1.is_empty() || b.1.is_empty()) {
            return Err("an arrow needs two different items".into());
        }
        let (from, to) = if l.back { (b, a) } else { (a, b) };
        if let Some(h) = [&from.0, &to.0].into_iter().find(|i| self.snug && heading_on(book, i)) {
            let words = short(&self.text_of(book, h), 60);
            return Err(format!("\"{words}\" is a heading, and an arrow leads from one thing to another. Write the part as `{words}:` with its lines indented, then the arrow can go there"));
        }
        let mut fields = Map::new();
        if let Some(label) = &l.label {
            fields.insert("text".into(), json!(label));
        }
        if l.dashed {
            fields.insert("style".into(), json!("dashed"));
        }
        if l.heads != Heads::End {
            fields.insert("heads".into(), json!(l.heads.word()));
        }
        for (k, v) in &l.details.fields {
            if !matches!(k.as_str(), "color" | "style" | "size" | "meaning" | "done" | "maybe") {
                // An icon or a number after the words is meant for the thing the arrow goes to, if these lines have only just made it.
                let end = &to.0;
                if let Some(n) = self.new.iter_mut().find(|n| n.id == *end && l.details.id.is_none()) {
                    n.fields.entry(k.clone()).or_insert(v.clone());
                    continue;
                }
                return Err("an arrow can have a colour, dashed, a size, a meaning, maybe or done in brackets".into());
            }
            fields.insert(k.clone(), v.clone());
        }
        let hangs = |(id, row): &(String, String)| if row.is_empty() { id.clone() } else { format!("{id}|{}", table::key(row)) };
        let key = (hangs(&from), hangs(&to));
        let back = (key.1.clone(), key.0.clone());
        let ((from, from_row), (to, to_row)) = (from, to);
        // Without a direction, or with both, the other way round is the same arrow.
        let there = book.arrows.get(&key).or_else(|| {
            let id = book.arrows.get(&back)?;
            let both = l.heads != Heads::End || self.arrows.iter().find(|n| n.id == *id).map(|n| n.fields.contains_key("heads")).unwrap_or(false)
                || book.board.and_then(|b| b.get(id)).is_some_and(|a| a.heads != Heads::End);
            both.then_some(id)
        });
        if let Some(id) = there.cloned() {
            if let Some(n) = self.arrows.iter_mut().find(|n| n.id == id) {
                // `A -> B: letters` and `A -> B: parcels` in one text are one arrow with both words.
                if let (true, Some(old), Some(new)) = (self.snug, n.fields.get("text").and_then(Value::as_str), fields.get("text").and_then(Value::as_str)) {
                    if !old.is_empty() && !old.split(", ").any(|o| o == new) {
                        let both = format!("{old}, {new}");
                        fields.insert("text".into(), json!(both));
                    } else if !old.is_empty() {
                        fields.shift_remove("text");
                    }
                }
                n.fields.extend(fields);
            } else if let Some(item) = book.board.and_then(|b| b.get(&id)) {
                if fields.get("maybe") == Some(&json!(true)) && !item.maybe {
                    fields.shift_remove("maybe");
                }
                fields.retain(|k, v| {
                    let mut wish = item.clone();
                    wish.set(k, v).is_err() || wish != *item
                });
                if !fields.is_empty() {
                    book.edit(&id).extend(fields);
                }
            }
            return Ok(());
        }
        let base = format!("{}-{}", crate::change::shorter(&from), crate::change::shorter(&to));
        let mut id = base.clone();
        let mut k = 2;
        while book.all.contains_key(&id) || book.board.is_some_and(|b| b.items.contains_key(&id)) {
            id = format!("{base}-{k}");
            k += 1;
        }
        fields.insert("id".into(), json!(id));
        fields.insert("kind".into(), json!("arrow"));
        fields.insert("from".into(), json!(from));
        fields.insert("to".into(), json!(to));
        for (k, row) in [("from_row", from_row), ("to_row", to_row)] {
            if !row.is_empty() {
                fields.insert(k.into(), json!(row));
            }
        }
        book.all.insert(id.clone(), (Kind::Arrow, None));
        book.arrows.insert(key, id.clone());
        self.arrows.push(New { id, fields, place: vec![], section: None, level: None, outside: false });
        Ok(())
    }

    /// Numbers and reads some text. Numbers go on from the text before.
    pub fn number(&mut self, text: &str) -> Vec<Numbered> {
        let _at_hand = self.styles.at_hand();
        SNUG.set(self.snug);
        let mut out = vec![];
        let mut rest = text.lines();
        while let Some(l) = rest.next() {
            self.count += 1;
            if self.sheet.is_some() && self.on_the_sheet(l, &mut out) {
                continue;
            }
            let below = || rest.clone().find(|n| !n.trim().is_empty());
            if let Some((name, indent)) = heads_drawing(l).or_else(|| heads_drawing_loosely(l, below())).filter(|_| !self.ended && self.json.is_none()) {
                self.sheet = Some(Sheet { head: (name.into(), indent, self.count), begun: false, text: String::new(), first: 0, named: false, deep: 0 });
                continue;
            }
            if let Some((at, mut all)) = self.json.take() {
                all.push('\n');
                all.push_str(l);
                if whole(&all) { out.push((at, read_line(&all))) } else { self.json = Some((at, all)) }
                continue;
            }
            if let Some((name, rows)) = chart_in_one(l).filter(|_| !self.ended) {
                let indent = " ".repeat(name.chars().take_while(|c| c.is_whitespace()).count() + 2);
                out.push((self.count, read_line(&format!("{name}:"))));
                out.extend(rows.iter().map(|r| (self.count, read_line(&format!("{indent}{r}")))));
                continue;
            }
            // Words behind the colon of a chart that has its rows below are no part of it.
            if let Some((name, _)) = l.split_once("]: ").filter(|(name, _)| !self.ended && as_chart(&format!("{name}]")).is_some() && rest.clone().find(|n| !n.trim().is_empty()).is_some_and(|n| n.trim_start().starts_with('|'))) {
                out.push((self.count, read_line(&format!("{name}]:"))));
                continue;
            }
            if !self.ended && is_with(l).is_some_and(|j| !whole(j)) {
                self.json = Some((self.count, l.into()));
                continue;
            }
            // Under this `look` says other things, which are not to be drawn.
            self.ended |= l.starts_with("--- ");
            if let Some((details, inside)) = into_with_details(l).filter(|_| !self.ended) {
                out.extend([details, inside].map(|l| (self.count, read_line(&l))));
                continue;
            }
            // "Prices: | Fruit | Euro |" is the name of a table and its first row. Without rows after it, it is a row itself.
            match l.split_once(": |").filter(|(name, row)| !self.ended && row.trim_end().ends_with('|') && !name.contains('|') && !name.trim().is_empty()) {
                Some((name, row)) => {
                    let indent = name.chars().take_while(|c| c.is_whitespace()).count();
                    if indent > 0 && rest.clone().find(|n| !n.trim().is_empty()).is_some_and(|n| !n.trim_start().starts_with('|')) {
                        out.push((self.count, read_line(&format!("{}| {} |{row}", " ".repeat(indent), name.trim()))));
                        continue;
                    }
                    out.push((self.count, read_line(&format!("{name}:"))));
                    out.push((self.count, read_line(&format!("{}|{row}", " ".repeat(indent + 2)))));
                }
                None => out.push((self.count, if self.ended { Ok(None) } else { read_line(l) })),
            }
        }
        // Whole pieces are drawn as they come, also when more of them follow later.
        if self.sheet.as_ref().is_some_and(|s| s.deep <= 0) {
            self.put_sheet(&mut out);
        }
        said_together(out)
    }

    /// One more line of SVG. False when it is none: then the drawing has ended, or never was one.
    fn on_the_sheet(&mut self, l: &str, out: &mut Vec<Numbered>) -> bool {
        let count = self.count;
        let s = self.sheet.as_mut().unwrap();
        let t = l.trim_start();
        if t.is_empty() || t.starts_with("```") {
            return true;
        }
        let deeper = l.len() - t.len() > s.head.1;
        if s.deep > 0 || t.starts_with('<') || s.begun && deeper {
            if !s.begun {
                s.begun = true;
            }
            if s.text.is_empty() {
                s.first = count;
            }
            s.text.push_str(l);
            s.text.push('\n');
            s.deep += opens(l);
            return true;
        }
        if s.begun {
            self.put_sheet(out);
        } else {
            let (name, indent, line) = s.head.clone();
            out.push((line, undrawn(&name, indent)));
        }
        self.sheet = None;
        false
    }
    fn put_sheet(&mut self, out: &mut Vec<Numbered>) {
        let Some(s) = self.sheet.as_mut().filter(|s| !s.text.trim().is_empty()) else { return };
        s.deep = 0;
        if !std::mem::replace(&mut s.named, true) {
            // Only now, together with its first pieces.
            let (name, indent, line) = s.head.clone();
            let mut notes = vec![];
            out.push((line, read_mention(&placed_name(&name), &mut notes).map(|m| Some(Read { indent, line: Line::Drawing(m), notes }))));
        }
        let read = Read { indent: s.head.1 + 2, line: Line::Svg(std::mem::take(&mut s.text)), notes: vec![] };
        out.push((s.first, Ok(Some(read))));
    }

    /// What is missing when no more lines come.
    pub fn end(&mut self) -> Vec<Numbered> {
        let mut out = vec![];
        // Something in it was never closed, which its reader says, or nothing stood below the name.
        self.put_sheet(&mut out);
        if let Some(s) = self.sheet.take().filter(|s| !s.begun) {
            out.push((s.head.2, undrawn(&s.head.0, s.head.1)));
        }
        out.extend(self.json.take().map(|(at, _)| (at, Err("a bracket in the JSON behind `with` is never closed".into()))));
        out
    }

    /// What these lines have made so far.
    pub fn made(&self) -> HashSet<String> {
        self.new.iter().chain(&self.arrows).map(|n| n.id.clone()).collect()
    }

    /// Works out more lines. `board` is the board as it is now, `changed` what other people have touched since
    /// these lines made it: that is theirs now.
    pub fn take(&mut self, board: &Board, lines: Vec<Numbered>, changed: &dyn Fn(&str) -> bool) -> Work {
        let mut work = Work::default();
        self.pieces.clear();
        self.drawn.clear();
        // Things made earlier that somebody removed or changed are not ours to lay out any more.
        let seen: HashSet<String> = self.new.iter().chain(&self.arrows).map(|n| n.id.clone()).filter(|id| board.items.contains_key(id)).collect();
        let first = self.new.is_empty() && self.arrows.is_empty();
        if !first {
            let ours = |n: &New| seen.contains(&n.id) && !changed(&n.id);
            self.new.retain(ours);
            let left: HashSet<String> = self.new.iter().map(|n| n.id.clone()).collect();
            self.arrows.retain(|n| ours(n) && n.fields.get("kind") != Some(&json!("legend")) && ["from", "to"].iter().any(|e| n.fields[*e].as_str().is_some_and(|i| left.contains(i))));
            work.again = self.new.iter().chain(&self.arrows).map(|n| n.id.clone()).collect();
        }
        let mut book = Book {
            board: Some(board),
            by_words: HashMap::new(),
            by_name: HashMap::new(),
            all: HashMap::new(),
            tree: board.tree(),
            arrows: HashMap::new(),
            edits: vec![],
            removed: vec![],
        };
        let homes = board.homes();
        for i in board.in_order() {
            if self.apart && !work.again.contains(&i.id) {
                continue;
            }
            let home = if i.is_solid() { homes.get(&i.id).cloned() } else { None };
            book.all.insert(i.id.clone(), (i.kind, home));
            if i.kind == Kind::Arrow {
                if let (Some(f), Some(t)) = (&i.from, &i.to) {
                    let hangs = |id: &String, row: &str| if row.is_empty() { id.clone() } else { format!("{id}|{}", table::key(row)) };
                    book.arrows.entry((hangs(f, &i.from_row), hangs(t, &i.to_row))).or_insert(i.id.clone());
                }
            } else if i.is_solid() && !i.text.is_empty() {
                book.add_words(&i.id, if i.kind == Kind::Table { called(i) } else { &i.text }, i.kind == Kind::Box);
                // "Where it stands: Ours and theirs" goes by either name.
                if let Some((section, own)) = called(i).split_once(": ").filter(|_| i.kind == Kind::Table) {
                    [section, own].iter().for_each(|w| book.add_words(&i.id, w, false));
                }
            }
        }
        for (number, line) in lines {
            let read = match line {
                Ok(Some(r)) => r,
                Ok(None) => continue,
                Err(e) => {
                    work.problems.push((number, e));
                    continue;
                }
            };
            let mut notes = vec![];
            let made = self.one(&mut book, &read, &mut work, &mut notes);
            // `[line]` behind the name of a table looked like a part of it, until that table was found.
            if !std::mem::take(&mut self.understood) {
                work.notes.extend(read.notes.iter().map(|n| (number, n.clone())));
            }
            work.problems.extend(self.wrong_places.drain(..).map(|e| (number, e)));
            if let Err(e) = made {
                work.problems.push((number, e));
            }
            work.notes.extend(notes.into_iter().map(|n| (number, n)));
        }
        self.part_headings();
        self.fill_headings(&mut book);
        self.one_arrow(&mut book, &mut work);
        // As `change` wants it.
        let mut add: Vec<Value> = vec![];
        let only_tables = self.only_tables(board, &work.again);
        // A chart that has no rows yet is one all the same. A section with something in it is not.
        let filled: HashSet<String> = self.new.iter().chain(&self.arrows).filter_map(|n| n.section.clone()).collect();
        for n in self.new.iter_mut().filter(|n| n.fields.get("kind") == Some(&json!("section")) && n.fields.get("style").and_then(Value::as_str).and_then(Style::read).is_some_and(crate::chart::is_style)) {
            if filled.contains(&n.id) { n.fields.shift_remove("style"); } else { n.fields.insert("kind".into(), json!("table")); }
        }
        for n in &self.new {
            if only_tables.values().any(|s| *s == n.id) {
                continue;
            }
            let mut f = n.fields.clone();
            let mut n = n;
            // It takes the place of the section it was in, and both names.
            if let Some(s) = only_tables.get(&n.id).and_then(|s| self.new.iter().find(|n| n.id == *s)) {
                let words = f["text"].as_str().unwrap_or("").to_string();
                let (own, rows) = words.split_once('\n').unwrap_or((&words, ""));
                let part = s.fields["text"].as_str().unwrap_or("");
                f.insert("text".into(), json!(if is_plain(own) { format!("{part}\n{rows}") } else { format!("{part}: {words}") }));
                if is_plain(own) {
                    work.notes.push((0, format!("the table \"{own}\" goes by the name of its part, \"{part}\": one title is enough")));
                }
                n = s;
            } else if n.fields.get("kind") == Some(&json!("table")) {
                // Alone in a part that was there before: that one's name is enough here, too.
                let alone = |s: &String| !self.new.iter().any(|o| o.id != n.id && o.section.as_ref() == Some(s)) && board.get(s).is_some_and(|b| b.kind == Kind::Section && !b.text.is_empty() && board.contents(s).iter().all(|i| book.removed.contains(i) || work.again.contains(i)));
                let words = f["text"].as_str().unwrap_or("").to_string();
                if let Some((own, rows)) = words.split_once('\n').filter(|(own, _)| is_plain(own) && !own.is_empty() && n.section.as_ref().is_some_and(alone)) {
                    f.insert("text".into(), json!(format!("\n{rows}")));
                    work.notes.push((0, format!("the table \"{own}\" goes by the name of its part: one title is enough")));
                }
            }
            // Years minus euros are nothing.
            if self.snug && f.get("style") == Some(&json!("compare")) {
                let mut i = Item::new("t", Kind::Table);
                (i.style, i.text) = (Style::Compare, f.get("text").and_then(Value::as_str).unwrap_or("").into());
                if let Some((a, b)) = crate::wise::apart(&crate::chart::read(&i)) {
                    f.shift_remove("style");
                    work.notes.push((0, format!("a difference says nothing here ({a} and {b}), so this is a table. [compare] is for two columns with the same unit")));
                }
            }
            // Words cannot be drawn as a chart, and nobody tells eight colours apart: then the rows say it best.
            if self.snug && f.get("style") == Some(&json!("chart")) {
                let mut i = Item::new("t", Kind::Table);
                (i.style, i.text) = (Style::Chart, f.get("text").and_then(Value::as_str).unwrap_or("").into());
                let (c, rows) = (crate::chart::read(&i), table::read(&i.text).1);
                let words = (1..rows.first().map_or(0, Vec::len)).filter(|k| !c.series.iter().any(|s| s.column == *k) && rows.iter().skip(1).any(|r| !r[*k].trim().is_empty())).count();
                if words > 0 || c.series.len() > 6 {
                    f.shift_remove("style");
                    let why = if words > 0 { "it has a column of words" } else { "so many columns are no chart anybody can read" };
                    work.notes.push((0, format!("{} is a table, because {why}", if c.name.is_empty() { "the chart".into() } else { quote(&c.name) })));
                }
            }
            // Whoever wrote only `[chart]` hears once what it became, and what else there is.
            if f.get("style") == Some(&json!("chart")) {
                let mut i = Item::new("t", Kind::Table);
                (i.style, i.text) = (Style::Chart, f.get("text").and_then(Value::as_str).unwrap_or("").into());
                let c = crate::chart::read(&i);
                if c.rows.len() > 1 {
                    let others: Vec<&str> = ["columns", "stacked", "bars", "line", "share", "ring", "waterfall", "dots", "number"].into_iter().filter(|k| *k != c.kind.word()).collect();
                    work.notes.push((0, format!("{} is drawn as [{}]. Other words there: {}, goal 20. For more: {}", if c.name.is_empty() { "the chart".into() } else { quote(&c.name) }, c.kind.word(), others.join(", "), crate::echarts::names())));
                }
            }
            f.insert("level".into(), json!(n.level));
            let home = n.section.as_ref().map_or("outside".into(), |s| format!("inside {s}"));
            let place: Vec<String> = [home].into_iter().chain(n.place.iter().cloned()).collect();
            if !place.is_empty() && !f.contains_key("x") {
                f.insert("place".into(), json!(place.join(", ")));
            } else if let Some(s) = n.section.as_ref().filter(|s| !board.items.contains_key(*s)) {
                // In a section that these lines make, also with a place of its own.
                f.insert("inside".into(), json!(s));
            }
            add.push(Value::Object(f));
        }
        // A drawing without a piece that one could see is none.
        add.retain(|a| a.get("kind") != Some(&json!("drawing")) || a.get("start").is_some());
        add.extend(self.pieces.drain(..).map(Value::Object));
        add.extend(self.arrows.iter().map(|n| Value::Object(n.fields.clone())));
        let edit: Vec<Value> = book
            .edits
            .into_iter()
            .filter(|(id, _)| !book.removed.contains(id))
            .map(|(id, mut f)| {
                f.insert("id".into(), json!(id));
                Value::Object(f)
            })
            .collect();
        for (key, list) in [("add", add), ("edit", edit), ("remove", book.removed.iter().map(|i| json!(i)).collect())] {
            if !list.is_empty() {
                work.input.insert(key.into(), Value::Array(list));
            }
        }
        work
    }

    /// New tables with a name that are alone in a new section with a name: two titles for one thing. By the table's id.
    fn only_tables(&self, board: &Board, again: &HashSet<String>) -> HashMap<String, String> {
        let words = |n: &New| n.fields.get("text").and_then(Value::as_str).unwrap_or("").to_string();
        let kind = |n: &New, k: &str| n.fields.get("kind") == Some(&json!(k));
        let mut out = HashMap::new();
        for s in self.new.iter().filter(|n| kind(n, "section") && !words(n).is_empty() && !words(n).contains([':', '\n'])) {
            let inside: Vec<&New> = self.new.iter().filter(|n| n.section.as_deref() == Some(&s.id)).collect();
            let old = board.contents(&s.id).iter().any(|i| !again.contains(i));
            let joined = self.arrows.iter().any(|a| ["from", "to"].iter().any(|e| a.fields.get(*e) == Some(&json!(s.id))));
            if let ([one], false, false) = (&inside[..], old, joined) {
                if kind(one, "table") && !words(one).starts_with('\n') && one.place.is_empty() {
                    out.insert(one.id.clone(), s.id.clone());
                }
            }
        }
        out
    }

    /// The table without a name in a section, if there is one: rows under the name of the section are meant for it.
    fn table_in(&self, book: &Book, section: &str) -> Option<String> {
        let mut all = book.all.iter().filter(|(id, (kind, home))| *kind == Kind::Table && home.as_deref() == Some(section) && self.text_of(book, id).starts_with('\n'));
        all.next().map(|a| a.0.clone()).filter(|_| all.next().is_none())
    }

    /// `Apples | 3` without the outer strokes, where a table goes on or a section has nothing in it yet.
    fn as_row(&self, book: &Book, read: &Read) -> Option<Read> {
        let Line::Items(items, links) = &read.line else { return None };
        let [m] = &items[..] else { return None };
        // `Visits: 4,200`, deeper than the name of a chart.
        if let Some(n) = m.under.as_ref().filter(|n| links.is_empty() && m.details == Details::default() && crate::chart::number(n, false).is_some_and(|n| n.tail.trim().chars().count() < 4)) {
            let (at, home) = self.open.iter().rev().find(|(i, _)| *i < read.indent)?;
            let id = self.table.as_deref().unwrap_or(home.id());
            let chart = self.style_of(book, id).is_some_and(crate::chart::is_style) && table::read(&self.text_of(book, id)).1.iter().all(|r| r.len() < 3);
            return chart.then(|| Read { indent: read.indent.max(at + 1), line: Line::Row(vec![m.words.clone(), n.clone()]), notes: vec![] });
        }
        if !links.is_empty() || m.exact || m.under.is_some() || m.details != Details::default() || !m.words.contains(" | ") {
            return None;
        }
        let (at, home) = self.open.iter().rev().find(|(i, _)| *i < read.indent)?;
        let empty = self.new.iter().any(|n| n.id == home.id()) && !self.new.iter().any(|n| n.section.as_deref() == Some(home.id()));
        let known = book.by_words.contains_key(&norm(m.words.split(" | ").next().unwrap_or("")));
        let fits = matches!(home, Open::Section(_)) && (self.table.is_some() || self.table_in(book, home.id()).is_some() || empty && !known);
        fits.then(|| Read { indent: read.indent.max(at + 1), line: Line::Row(table::cells(&m.words)), notes: vec![] })
    }

    /// A new table that gets something else beside its rows becomes a section with both.
    fn split(&mut self, book: &mut Book, id: &str) -> bool {
        let Some(k) = self.new.iter().position(|n| n.id == id) else { return false };
        let inner = (1..).map(|k| if k == 1 { "table".to_string() } else { format!("table-{k}") }).find(|i| !book.all.contains_key(i) && book.board.is_none_or(|b| !b.items.contains_key(i))).unwrap();
        let words = self.text_of(book, id);
        let (name, rows) = words.split_once('\n').unwrap_or((&words, ""));
        let mut fields = self.new[k].fields.clone();
        fields.insert("id".into(), json!(inner));
        fields.insert("text".into(), json!(format!("\n{rows}")));
        let n = &mut self.new[k];
        n.fields.insert("kind".into(), json!("section"));
        n.fields.insert("text".into(), json!(name));
        n.fields.shift_remove("style");
        let level = n.level.clone();
        self.new.insert(k + 1, New { id: inner.clone(), fields, place: vec![], section: Some(id.into()), level: level.clone(), outside: false });
        book.all.insert(id.into(), (Kind::Section, book.all[id].1.clone()));
        book.all.insert(inner.clone(), (Kind::Table, Some(id.into())));
        book.tree.put(&inner, level);
        true
    }

    /// `# How a parcel travels: 40 a day [time 2 h, palette sunset]`. On a compact board the title is a thing on it, with a quiet line below
    /// and its numbers beside it.
    fn large_title(&mut self, book: &mut Book, line: &str, work: &mut Work, notes: &mut Vec<String>) -> Result<(), String> {
        let mut line = line.to_string();
        // The palette first, because it is about the board.
        if let Some(at) = line.to_lowercase().find("palette ").filter(|at| line[..*at].contains('[')) {
            let end = line[at..].find([',', ']']).map_or(line.len(), |e| at + e);
            // The rest of the line counts whatever the palette is.
            if let Err(e) = palette(&line[at + 8..end], work) {
                notes.push(e);
            }
            line = format!("{}{}", &line[..at], line[end..].trim_start_matches([',', ' '])).replace("[]", "").replace(", ]", "]");
        }
        let (words, details) = take_details(&line, notes)?;
        let (name, under) = words.split_once(": ").map_or((words.as_str(), ""), |(n, u)| (n.trim(), u.trim()));
        // Below `inside X:` it is the headline of that inside, and the board keeps its own.
        let level = self.level.clone();
        let id = match &level {
            None => "title".to_string(),
            Some(l) => {
                let old = book.board.and_then(|b| b.solids().find(|i| crate::snug::is_title(i) && i.inside == level)).map(|i| i.id.clone());
                old.or_else(|| self.new.iter().find(|n| n.level == level && n.fields.get("size") == Some(&json!("xl"))).map(|n| n.id.clone())).unwrap_or(format!("title-{l}"))
            }
        };
        if level.is_none() { work.title = Some(name.to_string()); }
        let there = book.board.and_then(|b| b.get(&id)).filter(|i| i.kind == Kind::Text);
        let mut f = details.fields;
        size_as_words(&mut f);
        let tags = f.get("tag").and_then(Value::as_str).unwrap_or("").replace(", ", " \u{b7} ");
        f.retain(|k, _| matches!(k.as_str(), "facts" | "color" | "icon"));
        // Short words about it stand in its quiet line.
        let under = [under, tags.as_str()].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" \u{b7} ");
        f.insert("text".into(), json!(if under.is_empty() { name.to_string() } else { format!("{name}\n{under}") }));
        if let Some(n) = self.new.iter_mut().find(|n| n.id == id) {
            n.fields.extend(f);
        } else if let Some(i) = there {
            // Only the name was said: what stands below it stays.
            let first = i.text.split('\n').next().unwrap_or("");
            if under.is_empty() && first == name { f.shift_remove("text"); }
            if !f.is_empty() { book.edits.push((id, f)) }
        } else if !book.all.contains_key(&id) {
            f.extend([("id".to_string(), json!(id)), ("kind".into(), json!("text")), ("size".into(), json!("xl"))]);
            book.all.insert(id.clone(), (Kind::Text, None));
            book.tree.put(&id, level.clone());
            self.new.push(New { id, fields: f, place: vec![], section: None, level, outside: true });
        }
        Ok(())
    }

    fn one(&mut self, book: &mut Book, read: &Read, work: &mut Work, notes: &mut Vec<String>) -> Result<(), String> {
        match &read.line {
            Line::Palette(p) => return palette(p, work),
            Line::Title(t) if book.board.is_some_and(|b| b.snug) => {
                self.open.retain(|(i, _)| *i < read.indent);
                self.whereabouts();
                (self.table, self.last) = (None, None);
                return self.large_title(book, t, work, notes);
            }
            Line::Title(t) => {
                work.title = Some(match t.rsplit_once(" [palette ").and_then(|(t, p)| Some((t, p.strip_suffix(']')?))) {
                    Some((t, p)) => { if let Err(e) = palette(p, work) { notes.push(e); } t.into() }
                    None => t.clone(),
                });
                return Ok(());
            }
            Line::Doing(t) => {
                work.doing = Some(t.clone());
                return Ok(());
            }
            // Parts of a compact board stand apart by themselves.
            Line::Rule if self.snug => return Ok(()),
            Line::Rule => {
                self.rule = read.indent == 0;
                return Ok(());
            }
            Line::Means(color, words) => {
                // One line for each colour, in an item that is not on the board itself.
                let there = self.arrows.iter().find(|n| n.fields.get("kind") == Some(&json!("legend"))).map(|n| n.id.clone());
                let there = there.or_else(|| book.board?.legend().map(|l| l.id.clone()));
                let old = there.as_deref().map_or(String::new(), |id| self.text_of(book, id));
                let mut lines: Vec<String> = old.split('\n').filter(|l| !l.is_empty() && l.split_once(": ").is_none_or(|(c, _)| c != color)).map(str::to_string).collect();
                if !words.is_empty() {
                    lines.push(format!("{color}: {words}"));
                }
                if let Some(id) = there {
                    self.put_text(book, &id, lines.join("\n"));
                } else if !lines.is_empty() {
                    // In a file from before, a box may have this id.
                    let used = |id: &String| book.all.contains_key(id) || book.board.is_some_and(|b| b.items.contains_key(id));
                    let id = (1..).map(|k| if k == 1 { LEGEND.to_string() } else { format!("{LEGEND}-{k}") }).find(|id| !used(id)).unwrap();
                    let fields = Map::from_iter([("id".to_string(), json!(id)), ("kind".into(), json!("legend")), ("text".into(), json!(lines.join("\n")))]);
                    self.arrows.push(New { id: id.clone(), fields, place: vec![], section: None, level: None, outside: true });
                    book.all.insert(id, (Kind::Legend, None));
                }
                return Ok(());
            }
            _ => {}
        }
        if let Line::With(json) = &read.line {
            return self.lay_over(book, json);
        }
        // `Goal: 350` right after the rows of a chart.
        if let (Line::Items(items, links), Some(id)) = (&read.line, self.table.clone()) {
            let goal = items[0].under.as_deref().filter(|_| links.is_empty() && crate::chart::GOALS.contains(&norm(&items[0].words).as_str())).and_then(|u| crate::chart::number(u.split(' ').next()?, false).map(|_| u.split(' ').next().unwrap().to_string()));
            if let Some(goal) = goal.filter(|_| self.style_of(book, &id).is_some_and(crate::chart::is_style) && book.all.get(&id).is_some_and(|a| a.0 == Kind::Table)) {
                match self.new.iter_mut().find(|n| n.id == id) {
                    Some(n) => { n.fields.insert("goal".into(), json!(goal)); }
                    None => { book.edit(&id).insert("goal".into(), json!(goal)); }
                }
                return Ok(());
            }
        }
        let row = self.as_row(book, read);
        let read = row.as_ref().unwrap_or(read);
        let under = self.under.take();
        if let Line::Sides(sides) = &read.line {
            self.sides(book, sides);
            return Ok(());
        }
        if let Line::Row(cells) = &read.line {
            // Under a plain name, deeper than it: that is what the table is called.
            // `Sold [line]` says by itself that rows follow, wherever they begin.
            let last = self.last.take();
            let kind = |id: &str| self.snug && as_chart(&self.text_of(book, id)).is_some();
            if let Some((_, id)) = last.filter(|(indent, id)| *indent < read.indent || *indent == read.indent && kind(id)) {
                self.seen.clear();
                self.table = Some(id);
            }
            // `Prices` and rows below it, where Prices is a heading: a table of that name.
            if let Some((indent, h)) = self.headed.take().filter(|h| h.0 <= read.indent) {
                let words = self.text_of(book, &h);
                let m = Mention { words, exact: true, details: Details { fields: Map::from_iter([("kind".to_string(), json!("section"))]), ..Default::default() }, ..Default::default() };
                self.open.retain(|(i, _)| *i < indent);
                let here = self.whereabouts();
                let id = self.mention(book, &m, here.as_deref(), true, notes)?;
                self.seen.clear();
                self.table = Some(id);
            }
            // Rows need not be indented, neither under a name nor right under a box they go into.
            self.open.retain(|(indent, o)| (*indent < read.indent || under == Some(*indent)) && !book.removed.iter().any(|r| r == o.id()));
            let here = self.whereabouts();
            return self.row(book, here.as_deref(), cells);
        }
        self.table = None;
        self.headed = None;
        // A forgotten colon: something deeper under a plain new item makes that item a section.
        if let Some((indent, id)) = self.last.take() {
            if read.indent > indent {
                if let Some(n) = self.new.iter_mut().find(|n| n.id == id) {
                    n.fields.insert("kind".into(), json!("section"));
                    ["shape", "done"].iter().for_each(|k| drop(n.fields.shift_remove(*k)));
                    // A part has its line beside its name, and that is how it is written.
                    if let Some((name, line)) = n.fields.get("text").and_then(Value::as_str).filter(|_| self.snug).and_then(|t| t.split_once('\n')).filter(|(n, _)| !n.contains(": ")) {
                        let (text, name) = (format!("{name}: {}", line.replace('\n', " ")), norm(name));
                        n.fields.insert("text".into(), json!(text));
                        book.by_name.entry(name).or_default().push(id.clone());
                    }
                    book.all.entry(id.clone()).and_modify(|a| a.0 = Kind::Section);
                    self.open.retain(|(i, _)| *i < indent);
                    self.open.push((indent, Open::Section(id)));
                }
            }
        }
        self.open.retain(|(indent, o)| *indent < read.indent && book.all.contains_key(o.id()));
        let mut here = self.whereabouts();
        if let Some(t) = here.clone().filter(|h| book.all[h].0 == Kind::Table) {
            if matches!(read.line, Line::Items(..) | Line::Section(_)) && !self.split(book, &t) {
                here = None;
            }
        }
        let here = here.as_deref();
        match &read.line {
            Line::Section(m) => {
                // "Checkout:" for a box that is there means what is in it.
                let box_ = match self.find(book, &m.words, here, Some(true), Reach::Here) {
                    Found::One(id) if can_hold(book.all[&id].0) && m.details.id.is_none() && !self.is_only_named(&id) => Some(id),
                    // Only if it says all of it. `Phase 1: plan:` may well be a section beside a box Phase 1.
                    Found::None if m.details.id.is_none() && m.details.place.is_empty() => self.by_both_lines(book, &m.words, here).filter(|b| b.1.is_none()).map(|b| b.0),
                    _ => None,
                };
                if let Some(id) = box_ {
                    notes.push(format!("read as `inside {}:`, because that is a {}", quote(&m.words), book.all[&id].0.word()));
                    self.open.push((read.indent, Open::Inside(self.the_real(book, id, notes))));
                    self.under = Some(read.indent);
                    return Ok(());
                }
                let id = self.mention(book, m, here, true, notes)?;
                self.seen.clear();
                self.table = Some(id.clone());
                if book.all[&id].0 != Kind::Table {
                    self.open.push((read.indent, Open::Section(id)));
                }
            }
            Line::Inside(way) => {
                // "Input / Output" can also be one name.
                let whole = match self.find(book, &way.join(" / "), here, None, Reach::Around) {
                    Found::One(id) if way.len() > 1 => Some(id),
                    _ => self.on_the_way(book, way),
                };
                let id = match (whole, way.as_slice()) {
                    (Some(id), _) => id,
                    (None, [one]) => match self.find(book, one, here, None, Reach::Around) {
                        Found::Many(ids) => return Err(several(book, one, &ids)),
                        _ => match self.by_both_lines(book, one, here) {
                            Some((id, line)) => {
                                if let Some(line) = line {
                                    self.put_under(book, &id, &line)?;
                                }
                                id
                            }
                            None => self.mention(book, &Mention { words: one.clone(), exact: true, ..Default::default() }, here, true, notes)?,
                        },
                    },
                    _ => return Err(format!("there is no \"{}\"{}", way.join(" / "), book.hint(way.last().unwrap()))),
                };
                let kind = book.all[&id].0;
                match kind {
                    Kind::Section => self.open.push((read.indent, Open::Section(id))),
                    _ if can_hold(kind) => self.open.push((read.indent, Open::Inside(self.the_real(book, id, notes)))),
                    _ => return Err(format!("a {} cannot have anything inside", kind.word())),
                }
            }
            Line::Items(mentions, links) => {
                let alone = links.is_empty();
                // `Two shops [line]` for a table that is there shows it another way.
                let shown = as_chart(&mentions[0].words).filter(|_| alone && !mentions[0].exact).and_then(|(words, fields)| match self.find(book, &words, here, None, Reach::Here) {
                    Found::One(id) if book.all[&id].0 == Kind::Table => Some([Mention { words, details: Details { fields, ..Default::default() }, ..Default::default() }]),
                    _ => None,
                });
                self.understood = shown.is_some();
                let mentions = shown.as_ref().map_or(&mentions[..], |m| &m[..]);
                // `Chair: Ada -> Treasurer: Ben` has two names with a line each, and `Chair -> Secretary: Cleo` goes on like that.
                let mut both = None;
                if let ([a, b], [l]) = (mentions, &links[..]) {
                    let known = |book: &Book| matches!(self.find(book, &a.words, here, None, Reach::Around), Found::One(id) if self.called.contains(&id));
                    if self.snug && l.details == Details::default() && b.under.is_none() && l.label.is_some() && (a.under.is_some() || known(book)) {
                        both = Some(([a.clone(), Mention { under: l.label.clone(), ..b.clone() }], [Link { label: None, ..l.clone() }]));
                    }
                }
                let named = both.is_some();
                let (mentions, links) = both.as_ref().map_or((mentions, &links[..]), |(m, l)| (&m[..], &l[..]));
                if !alone {
                    // The same steps as in another section, one after the other, are the steps of this one.
                    let far: Vec<Option<String>> = mentions.iter().map(|m| match (self.find(book, &m.words, here, None, Reach::Around), here) {
                        (Found::One(id), Some(h)) if self.snug && book.is_foreign(&id, h) => Some(id),
                        _ => None,
                    }).collect();
                    self.repeats = far.windows(2).zip(links).any(|(w, l)| matches!(w, [Some(a), Some(b)] if { let (a, b) = if l.back { (b, a) } else { (a, b) }; book.arrows.contains_key(&(a.clone(), b.clone())) }));
                    let (before, mut ends) = (self.borrowed.len(), vec![]);
                    for m in mentions {
                        match self.hang(book, m, here, notes) {
                            Ok(e) => ends.push(e),
                            Err(e) => { self.repeats = false; return Err(e); }
                        }
                    }
                    self.repeats = false;
                    if named { self.called.extend(ends.iter().map(|e| e.0.clone())) }
                    let old = self.arrows.len();
                    for (k, l) in links.iter().enumerate() {
                        self.link(book, ends[k].clone(), ends[k + 1].clone(), l)?;
                    }
                    let made: Vec<String> = self.arrows[old.min(self.arrows.len())..].iter().map(|n| n.id.clone()).collect();
                    self.borrowed[before..].iter_mut().for_each(|b| b.3 = made.clone());
                    return Ok(());
                }
                let mut ids = vec![self.mention(book, &mentions[0], here, alone, notes)?];
                if self.snug && heading_on(book, &ids[0]) {
                    self.headed = Some((read.indent, ids[0].clone()));
                }
                // `Prices [table]`, or the name of one that is there: rows on the next lines are its rows.
                let table = mentions[0].details.fields.get("kind") == Some(&json!("table")) || book.all[&ids[0]].0 == Kind::Table;
                if table {
                    self.seen.clear();
                    self.table = Some(ids[0].clone());
                    return Ok(());
                }
                // What a section can have as well does not speak against it.
                let d = &mentions[0].details;
                // On a compact board indented lines below say that by themselves, whatever stands in the brackets and whether it hurts or is asked.
                let plain = if self.snug { !matches!(d.fields.get("kind").and_then(Value::as_str), Some("table" | "text" | "image" | "drawing")) && !(d.fields.get("kind") == Some(&json!("note")) && !d.fields.contains_key("meaning")) } else { false } || d.place.is_empty() && d.id.is_none() && d.fields.keys().all(|k| ["icon", "color", "facts", "times", "state", "tag"].contains(&k.as_str()));
                if alone && plain && self.new.iter().any(|n| n.id == ids[0]) {
                    self.last = Some((read.indent, ids.remove(0)));
                }
            }
            Line::Drawing(m) => {
                let id = match self.find(book, &m.words, here, None, Reach::Here) {
                    Found::One(id) if book.all[&id].0 == Kind::Drawing => id,
                    Found::Many(ids) => return Err(several(book, &m.words, &ids)),
                    _ => {
                        let mut m = m.clone();
                        m.exact = true;
                        m.details.fields.insert("kind".into(), json!("drawing"));
                        self.canvas = None;
                        if m.details.id.as_ref().is_some_and(|id| book.all.contains_key(id)) {
                            return Err(format!("\"{}\" is there already, and no drawing", m.details.id.unwrap()));
                        }
                        // Another thing may have this name. A drawing is one of its own.
                        let known = std::mem::take(&mut book.by_words);
                        let made = self.mention(book, &m, here, true, notes);
                        for (w, ids) in known {
                            book.by_words.entry(w).or_default().splice(0..0, ids);
                        }
                        made?
                    }
                };
                self.canvas = Some(id.clone());
                if let (Some(x), Some(y)) = (m.details.fields.get("x").and_then(Value::as_f64), m.details.fields.get("y").and_then(Value::as_f64)) {
                    self.origins.insert(id.clone(), (x, y));
                }
                if let Some(d) = book.board.and_then(|b| b.get(&id)) {
                    let mut details = m.details.clone();
                    ["x", "y", "w", "h", "kind"].iter().for_each(|k| drop(details.fields.shift_remove(*k)));
                    self.details(book, &id, &details, here)?;
                    if let Some((x, y)) = self.origins.get(&id).filter(|o| **o != crate::free::origin(d)) {
                        let s = d.start.unwrap_or([0.0, 0.0]);
                        let e = book.edit(&id);
                        e.insert("x".into(), json!(x + s[0]));
                        e.insert("y".into(), json!(y + s[1]));
                    }
                }
            }
            Line::Svg(text) => {
                let Some(id) = self.canvas.clone() else { return Ok(()) };
                let ahead = self.drawn.get(&id).cloned().unwrap_or_default();
                let top = book.board.map_or(0, Board::top) + 1 + self.new.len() as i64 + self.pieces.len() as i64;
                let plan = {
                    let there: HashSet<&str> = self.pieces.iter().filter_map(|p| p["id"].as_str()).collect();
                    let used = |i: &str| there.contains(i) || book.all.contains_key(i) || book.board.is_some_and(|b| b.items.contains_key(i));
                    crate::free::plan(book.board, &id, &ahead, text, self.files.as_deref(), top, &used)?
                };
                self.wrong_places.extend(plan.notes.iter().map(|n| format!("in the drawing: {n}")));
                if plan.pieces.is_empty() {
                    return Err("there is nothing in this drawing that could be seen".into());
                }
                for (piece, f) in plan.edit {
                    // One that these lines have only just made changes as it is made.
                    match self.pieces.iter_mut().find(|p| p["id"].as_str() == Some(&piece)) {
                        Some(p) => p.extend(f),
                        None => book.edit(&piece).extend(f),
                    }
                }
                for f in plan.add {
                    // Named from now on, for arrows and for `inside`.
                    let piece = f["id"].as_str().unwrap_or("").to_string();
                    let kind = f.get("kind").and_then(Value::as_str).and_then(Kind::read).unwrap_or(Kind::Box);
                    book.all.insert(piece.clone(), (kind, None));
                    book.tree.put(&piece, Some(id.clone()));
                    book.add_words(&piece, f.get("text").and_then(Value::as_str).unwrap_or(""), false);
                    self.pieces.push(f);
                }
                for piece in plan.gone {
                    self.drop(book, &piece);
                }
                // As large as its pieces, wherever its 0,0 goes.
                let mut d = book.board.and_then(|b| b.get(&id)).cloned().unwrap_or_else(|| Item::new(&id, Kind::Drawing));
                let was = d.clone();
                if let Some((x, y)) = self.origins.get(&id) {
                    let s = d.start.unwrap_or([0.0, 0.0]);
                    (d.x, d.y) = (x + s[0], y + s[1]);
                }
                crate::free::enclose(&mut d, &plan.pieces);
                self.drawn.insert(id.clone(), plan.pieces);
                let placed = self.origins.contains_key(&id);
                if let Some(n) = self.new.iter_mut().find(|n| n.id == id) {
                    for k in ["w", "h", "start"].into_iter().chain(["x", "y"].into_iter().filter(|_| placed)) {
                        n.fields.insert(k.into(), d.get(k));
                    }
                } else {
                    let new = was.difference(&d).1;
                    if !new.is_empty() {
                        book.edit(&id).extend(new);
                    }
                }
            }
            Line::Reword(from, to) => {
                let id = match (self.find(book, &from.words, here, None, Reach::Anywhere), self.find(book, &to.words, here, None, Reach::Here)) {
                    (Found::One(a), Found::One(b)) if a != b && (!self.snug || book.all[&a].1 == book.all[&b].1) => {
                        return Err(format!("there is already a \"{}\". Remove one of the two, or use other words", short(&to.words, 60)));
                    }
                    (Found::One(a), _) => a,
                    // Said twice: it has these words already.
                    (Found::None, Found::One(b)) => b,
                    (Found::Many(ids), _) => return Err(several(book, &from.words, &ids)),
                    _ => return Err(format!("there is no \"{}\"{}", short(&from.words, 60), book.hint(&from.words))),
                };
                book.drop_words(&id);
                book.add_words(&id, &to.words, true);
                // The old name still counts, unless something else has it.
                if !self.snug || book.by_words.get(&norm(&from.words)).is_none_or(Vec::is_empty) {
                    self.names.insert(norm(&from.words), id.clone());
                }
                // What stood under the old name stays, unless all of it was named or something new is given.
                let text = |old: &str| match (&to.under, old.split_once('\n')) {
                    (Some(u), _) => format!("{}\n{u}", to.words),
                    (None, Some((name, rest))) if norm(name) == norm(&from.words) || norm(&bare(name)) == norm(&from.words) => format!("{}\n{rest}", to.words),
                    _ => to.words.clone(),
                };
                if let Some(n) = self.new.iter_mut().find(|n| n.id == id) {
                    let new = text(n.fields.get("text").and_then(Value::as_str).unwrap_or(""));
                    n.fields.insert("text".into(), json!(new));
                } else if let Some(i) = book.board.and_then(|b| b.get(&id)) {
                    let new = if matches!(i.kind, Kind::Box | Kind::Table) { text(&i.text) } else { to.words.clone() };
                    if new != i.text {
                        book.edit(&id).insert("text".into(), json!(new));
                    }
                }
                self.details(book, &id, &to.details, here)?;
            }
            Line::Remove(name) => {
                if let Some((t, row)) = name.split_once(" | ") {
                    if let Found::One(id) = self.find(book, t, here, None, Reach::Anywhere) {
                        if book.all[&id].0 == Kind::Table {
                            let (old, key) = (self.text_of(book, &id), table::key(row));
                            let left: Vec<&str> = old.split('\n').enumerate().filter(|(k, l)| *k < 2 || table::key(&table::cells(l)[0]) != key).map(|(_, l)| l).collect();
                            if left.len() == old.split('\n').count() {
                                return Err(format!("there is no row \"{}\" in \"{}\"", short(row, 60), short(t, 60)));
                            }
                            self.put_text(book, &id, left.join("\n"));
                            return Ok(());
                        }
                    }
                }
                let ids = match self.known(book, name, here) {
                    Ok(id) => vec![id],
                    Err(e) => {
                        // Perhaps a list.
                        let each: Vec<Result<String, String>> = at_commas(name).into_iter().map(|n| self.known(book, &unquote(n), here)).collect();
                        if each.len() < 2 || each.iter().any(Result::is_err) {
                            let quoted = format!("remove {name}");
                            return Err(if e.contains("Did you mean") || e.contains("several") { e } else { format!("{e}. If these are the words of an item, write \"{quoted}\" in quotes") });
                        }
                        each.into_iter().flatten().collect()
                    }
                };
                for id in ids {
                    self.drop(book, &id);
                }
            }
            Line::RemoveArrows(names) => {
                let mut ids = vec![];
                for n in names {
                    ids.push(self.known(book, n, here)?);
                }
                for w in ids.windows(2) {
                    let key = (w[0].clone(), w[1].clone());
                    let id = book.arrows.get(&key).cloned().ok_or_else(|| format!("there is no arrow from \"{}\" to \"{}\"", names[0], names[names.len() - 1]))?;
                    self.drop(book, &id);
                }
            }
            Line::Title(_) | Line::Palette(_) | Line::Doing(_) | Line::Row(_) | Line::Sides(_) | Line::With(_) | Line::Means(..) | Line::Rule => {}
        }
        Ok(())
    }

    fn drop(&mut self, book: &mut Book, id: &str) {
        // What is in it goes with it.
        let deep: Vec<String> = book.all.keys().filter(|i| book.tree.is_within(i, id)).cloned().collect();
        for i in deep {
            self.new.retain(|n| n.id != i);
            self.arrows.retain(|n| n.fields["from"] != json!(i) && n.fields["to"] != json!(i));
            book.arrows.retain(|(f, t), _| *f != i && *t != i);
            book.drop_words(&i);
            book.all.remove(&i);
        }
        self.new.retain(|n| n.id != id);
        self.arrows.retain(|n| n.id != id && n.fields.get("from") != Some(&json!(id)) && n.fields.get("to") != Some(&json!(id)));
        self.new.iter_mut().filter(|n| n.section.as_deref() == Some(id)).for_each(|n| n.section = None);
        book.arrows.retain(|(f, t), a| f != id && t != id && a != id);
        book.drop_words(id);
        book.all.remove(id);
        if book.board.is_some_and(|b| b.items.contains_key(id)) {
            book.removed.push(id.to_string());
        }
    }
}

/// A heading that is on the board already.
fn heading_on(book: &Book, id: &str) -> bool {
    !book.removed.iter().any(|r| r == id) && book.board.and_then(|b| b.get(id)).is_some_and(|i| i.kind == Kind::Text && i.size == crate::model::Size::L)
}
fn several(book: &Book, words: &str, ids: &[String]) -> String {
    let ways: Vec<String> = ids.iter().map(|i| book.way(i)).collect();
    if ids.windows(2).any(|w| book.tree.home(&w[0]) != book.tree.home(&w[1])) || book.board.is_some_and(|b| b.snug) && ways.iter().collect::<HashSet<_>>().len() == ways.len() {
        return format!("several items say \"{}\". Say which: {}", short(words, 60), ways.join(", "));
    }
    format!("several items say \"{}\". Use the name in brackets that look shows: {}", short(words, 60), ids.join(", "))
}

// Writing

#[derive(Default)]
pub struct Show<'a> {
    pub title: Option<&'a str>,
    /// With `at x,y` and the size.
    pub places: bool,
    pub only_open: bool,
    /// Only what is in this section, or in this box.
    pub inside: Option<&'a str>,
    /// How many levels: 0 or 1 is one, 2 also reads every box on it, and so on.
    pub level: usize,
    /// Only these.
    pub only: Option<&'a HashSet<String>>,
}

/// Puts words in quotes if they could be read as something else.
fn quote(words: &str) -> String {
    let odd = words.is_empty()
        || words.trim() != words
        || words.contains("  ")
        || words.contains(['\n', '"', '\\'])
        || words.contains(": ")
        || words.contains("=>")
        || words.contains(" | ")
        || words.starts_with('|')
        || words.ends_with([':', ']'])
        || words.starts_with(['#', '['])
        || words.starts_with("//")
        || words.starts_with("```")
        || words.starts_with("remove ")
        || SIGNS.iter().any(|(s, ..)| words.starts_with(s))
        || split_outside(words, find_arrow).is_some()
        || split_label(words).1.is_some();
    if !odd {
        return words.into();
    }
    in_quotes(words)
}
fn in_quotes(words: &str) -> String {
    format!("\"{}\"", words.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"))
}

/// How to call things: by their words, if that is clear where one stands, and otherwise with the way there or by id.
struct Names<'a> {
    board: &'a Board,
    tree: Tree,
    /// How often the same words stand on one level.
    count: HashMap<(Option<&'a str>, String), usize>,
    /// On boards of the compact way a name counts inside its section: which one each thing is in, and how often its words stand there.
    sections: HashMap<&'a str, Option<&'a str>>,
    within: HashMap<(Option<&'a str>, String), usize>,
}
impl<'a> Names<'a> {
    fn new(board: &'a Board) -> Self {
        let mut count = HashMap::new();
        board.solids().for_each(|i| *count.entry((i.inside.as_deref(), norm(called(i)))).or_default() += 1);
        let (mut sections, mut within) = (HashMap::new(), HashMap::new());
        let homes = if board.snug { board.homes() } else { HashMap::new() };
        for i in board.solids().filter(|_| board.snug) {
            let s = homes.get(&i.id).and_then(|p| board.get(p)).map(|p| p.id.as_str());
            sections.insert(i.id.as_str(), s);
            *within.entry((s.or(i.inside.as_deref()), norm(called(i)))).or_default() += 1;
        }
        Names { board, tree: board.tree(), count, sections, within }
    }
    fn section(&self, id: &str) -> Option<&'a str> {
        self.sections.get(id).copied().flatten()
    }
    /// Whether something else on its level has the same words, in whatever section.
    fn many(&self, i: &Item) -> bool {
        self.count.get(&(i.inside.as_deref(), norm(called(i)))).is_some_and(|n| *n > 1)
    }
    /// Its name with the sections before it, as far as they are needed.
    fn steps(&self, i: &Item) -> Option<Vec<String>> {
        let mut way = vec![step(i)];
        let mut at = i;
        while self.board.snug && self.many(at) {
            let Some(s) = self.section(&at.id) else { break };
            at = &self.board.items[s];
            if self.twice(at) { return None }
            way.insert(0, step(at));
        }
        Some(way)
    }
    /// Whether another item on its level has the same words, or it has none.
    fn twice(&self, i: &Item) -> bool {
        // The pieces of a drawing go by their ids: the same words may stand in it many times.
        called(i).is_empty() || self.board.drawing_of(i).is_some() || if self.board.snug { self.within.get(&(self.section(&i.id).or(i.inside.as_deref()), norm(called(i)))).is_some_and(|n| *n > 1) } else { self.many(i) }
    }
    fn there(&self, level: Option<&str>, words: &str) -> bool {
        // The key borrows from the board, so this one has to as well.
        let level = level.and_then(|l| self.board.items.get_key_value(l)).map(|(k, _)| k.as_str());
        self.count.contains_key(&(level, norm(words)))
    }
    /// Whether something in a box around has the same words.
    fn around_has(&self, i: &Item) -> bool {
        let up = std::iter::successors(i.inside.as_deref(), |b| self.tree.home(b));
        up.map(|b| self.tree.home(b)).any(|level| self.there(level, called(i)))
    }
    /// For the line `inside ...:` on the level of the box itself.
    fn head(&self, id: &str, from: Option<&str>) -> String {
        match self.board.get(id) {
            Some(i) if i.inside.as_deref() == from && !self.twice(i) => self.steps(i).map_or(id.into(), |w| w.join(" / ")),
            _ => self.of(id, from, None),
        }
    }
    /// A solid item, as one calls it on a level.
    /// `here` is the section of the line.
    fn of(&self, id: &str, from: Option<&str>, here: Option<&str>) -> String {
        let Some(i) = self.board.get(id) else { return id.into() };
        if self.twice(i) {
            return id.into();
        }
        let words = quote(&short_words(called(i)));
        let home = i.inside.as_deref();
        if self.board.snug && self.many(i) && from == home {
            // The section of the line first, then those around it, then what is in none.
            let around = std::iter::successors(here, |s| self.section(s)).map(Some).chain([None]);
            let first = around.map(|s| s.or(home)).find(|s| { let s = s.and_then(|s| self.board.items.get_key_value(s)).map(|(k, _)| k.as_str()); self.within.contains_key(&(s, norm(called(i)))) });
            if first == Some(self.section(id).or(home)) {
                return words;
            }
            return self.steps(i).filter(|w| w.len() > 1).map_or(id.into(), |w| w.join(" / "));
        }
        // On the same level or on one around it, unless something nearer has the same words.
        let mut at = from;
        loop {
            if at == home {
                return words;
            }
            match at {
                Some(b) if !self.there(at, called(i)) => at = self.tree.home(b),
                _ => break,
            }
        }
        // The way from the level where both can be seen.
        let Some(mut way) = self.steps(i) else { return id.into() };
        way.reverse();
        for b in self.tree.around(id) {
            let box_ = &self.board.items[b];
            let Some(steps) = self.steps(box_).filter(|_| !self.twice(box_)) else { return id.into() };
            way.extend(steps.into_iter().rev());
            if from == box_.inside.as_deref() || from.is_some_and(|f| self.tree.around(f).any(|u| Some(u) == box_.inside.as_deref())) {
                break;
            }
        }
        way.reverse();
        way.join(" / ")
    }
}

/// The way to an item from the page itself, as `look` writes it.
pub fn whole_way(board: &Board, id: &str) -> String {
    let names = Names::new(board);
    let mut way: Vec<String> = vec![];
    for i in [id].into_iter().chain(board.around(id)).filter_map(|i| board.get(i)) {
        way.splice(0..0, names.steps(i).unwrap_or(vec![step(i)]));
    }
    way.join(" / ")
}

/// One name on a way, where " / " would be read as the next step.
fn step(i: &Item) -> String {
    if called(i).contains(" / ") { in_quotes(called(i)) } else { quote(called(i)) }
}

struct Writer<'a> {
    /// Everything that is shown, on every level.
    all: Vec<&'a Item>,
    board: &'a Board,
    show: &'a Show<'a>,
    names: Names<'a>,
    /// The section of every item that is shown.
    home: HashMap<&'a str, Option<&'a str>>,
    /// How much is in each box.
    counts: HashMap<String, (usize, usize)>,
    /// What the numbers in it come to.
    sums: std::collections::BTreeMap<String, Vec<crate::facts::Sum>>,
    /// The level that is written now, and the section.
    at: Option<&'a str>,
    here: Option<&'a str>,
    introduced: HashSet<&'a str>,
    /// Boxes with something inside, in the order in which they were written.
    boxes: Vec<&'a str>,
    out: String,
}

/// What an item is called: the first line in a box, all words elsewhere.
pub fn called(i: &Item) -> &str {
    if matches!(i.kind, Kind::Box | Kind::Table) { i.text.split('\n').next().unwrap_or("") } else { &i.text }
}

fn at_row(row: &str) -> String {
    if row.is_empty() { String::new() } else { format!(" | {row}") }
}

/// The id of what the colours mean, if no box has it already. It is found by its kind.
pub const LEGEND: &str = "legend";

/// The name of an item: its words, with the way there if it is in a box, or its id where that is not enough.
pub fn name_of(board: &Board, id: &str) -> String {
    let names = Names::new(board);
    match board.get(id) {
        Some(i) if i.kind == Kind::Arrow => {
            let end = |e: &Option<String>| e.as_deref().map_or("...".into(), |e| names.of(e, None, None));
            format!("{} -> {}", end(&i.from), end(&i.to))
        }
        _ => names.of(id, None, None),
    }
}
/// The same for the whole board at once.
pub fn names(board: &Board) -> HashMap<String, String> {
    let names = Names::new(board);
    let mut out: HashMap<String, String> = board.solids().map(|i| (i.id.clone(), names.of(&i.id, None, None))).collect();
    for a in board.arrows() {
        let end = |e: &Option<String>| e.as_ref().and_then(|e| out.get(e).cloned()).unwrap_or("...".into());
        let name = format!("{} -> {}", end(&a.from), end(&a.to));
        out.insert(a.id.clone(), name);
    }
    out
}

/// Names in messages need not repeat a whole paragraph.
fn short_words(words: &str) -> String {
    if words.chars().count() > 120 { short(words, 120) } else { words.into() }
}

/// Quiet words in a section stand in the middle by themselves.
fn is_middle(i: &Item) -> bool {
    i.snug && i.kind == Kind::Text && i.size == crate::model::Size::M && i.align == Some(crate::model::Align::Center)
}
fn details_of(i: &Item, by_sign: bool, twice: bool, places: bool, inside: Option<&(usize, usize)>, same: Option<String>, sums: &[crate::facts::Sum]) -> String {
    let mut d: Vec<String> = vec![];
    if let Some(b) = same {
        d.push(format!("{SAME} {b}"));
    }
    if let Some((n, open)) = inside.filter(|i| i.0 > 0) {
        d.push(format!("{n} {}", if i.kind == Kind::Drawing { "pieces" } else { "inside" }));
        if *open > 0 {
            d.push(format!("{open} open"));
        }
    }
    if i.times > 1 {
        d.push(format!("x{}", i.times));
    }
    d.extend(i.facts.iter().map(|(n, v)| format!("{n} {v}")));
    if !i.tag.is_empty() {
        d.push(i.tag.clone());
    }
    if !i.lay.is_empty() {
        d.push(match i.lay.as_str() { "row" => "in a row", "column" => "in a column", l => l }.into());
    }
    d.extend(sums.iter().map(|s| s.told.clone()).filter(|t| !t.is_empty()));
    if i.exact {
        d.push("exact".into());
    }
    match i.kind {
        Kind::Drawing => d.push("drawing".into()),
        Kind::Box if i.shape != Shape::Rounded => d.push(if i.shape == Shape::Cylinder { "db" } else { i.shape.word() }.into()),
        Kind::Image if crate::files::is_pdf(&i.src) => d.push("pdf".into()),
        Kind::Text | Kind::Image => d.push(i.kind.word().into()),
        _ => {}
    }
    if i.kind == Kind::Box && !i.src.is_empty() {
        d.push("file".into());
    }
    if i.maybe {
        d.push("maybe".into());
    }
    if let (Some(m), false) = (i.meaning, by_sign) {
        d.push(m.word().into());
    }
    if let Some(t) = i.state {
        d.push(t.word().into());
    }
    if !i.icon.is_empty() {
        d.push(format!("icon {}", i.icon));
    }
    match i.done {
        Some(true) if !(by_sign && i.meaning == Some(Meaning::Task)) => d.push("done".into()),
        Some(false) => d.push("open".into()),
        _ => {}
    }
    let usual = "ink";
    if i.color != usual && i.kind != Kind::Image {
        d.push(i.color.clone());
    }
    let plain = if matches!(i.kind, Kind::Box | Kind::Note) { Style::Outline } else { Style::Fill };
    // The lines of a card and of a list look like that by themselves.
    if i.style != plain && i.kind != Kind::Arrow && !(i.snug && i.style == Style::Bare && i.no.contains('/')) {
        d.push(i.style.word().into());
    }
    if !i.goal.is_empty() && i.kind == Kind::Table {
        d.push(format!("goal {}", i.goal));
    }
    match i.size {
        Size::S => d.push("small".into()),
        Size::L => d.push("heading".into()),
        Size::Xl => d.push("title".into()),
        Size::M => {}
    }
    if i.font != Font::Plain {
        d.push(i.font.word().into());
    }
    if let Some(a) = i.align.filter(|_| !is_middle(i)).filter(|a| *a == Align::Right || (*a == Align::Center) != (i.kind == Kind::Box)) {
        d.push(match a { Align::Center => "centre", Align::Left => "left", Align::Right => "right" }.into());
    }
    say_free(i, &mut d);
    if twice || called(i).is_empty() && i.kind != Kind::Arrow {
        d.push(format!("id={}", i.id));
    }
    if (places || i.exact) && i.kind != Kind::Arrow {
        // To the tenth where the place is somebody's word.
        let n = |v: f64| crate::free::short(v, usize::from(i.exact));
        d.push(format!("at {},{}", n(i.x), n(i.y)));
        d.push(format!("{}x{}", n(i.w), n(i.h)));
    }
    if d.is_empty() { String::new() } else { format!(" [{}]", d.join(", ")) }
}

/// What an item says itself about its letters, its colours and its edge.
fn say_free(i: &Item, d: &mut Vec<String>) {
    if let Some((size, weight)) = crate::free::letters(i) {
        d.push(format!("{}px{}", crate::free::short(size, 1), match weight { 400 => " normal", 500 => " medium", _ => " bold" }));
    }
    for (name, v) in [("fill", &i.fill), ("line", &i.line)] {
        if !v.is_empty() {
            d.push(format!("{name} {v}"));
        }
    }
    if let Some(r) = i.round {
        d.push(format!("corner {}", crate::free::short(r, 1)));
    }
    if i.opacity < 1.0 {
        d.push(format!("opacity {}", crate::free::short(i.opacity, 2)));
    }
}
/// The same the other way round.
fn free_detail(w: &str) -> Option<Vec<(&'static str, Value)>> {
    let one = |k: &'static str, v: Value| Some(vec![(k, v)]);
    if let Some((size, rest)) = w.split_once("px") {
        let v = crate::free::read_letters(&json!(format!("{} {}", size.trim(), rest.trim()))).ok()?;
        return one("letters", json!(v));
    }
    let (word, rest) = w.split_once(' ')?;
    let rest = rest.trim();
    let n = || rest.trim_end_matches(['p', 'x', '%']).trim().parse::<f64>().ok();
    match word {
        "fill" => crate::free::read_fill(&json!(rest)).ok().and_then(|v| one("fill", json!(v))),
        "line" | "edge" => crate::free::read_pen(&json!(rest)).ok().and_then(|v| one("line", json!(v))),
        "corner" => one("round", json!(n()?)),
        "opacity" => one("opacity", json!(if rest.ends_with('%') { n()? / 100.0 } else { n()? })),
        _ => None,
    }
}

fn sign_of(i: &Item) -> Option<&'static str> {
    if i.kind != Kind::Note {
        return None;
    }
    Some(match i.meaning {
        Some(Meaning::Pain) => "! ",
        Some(Meaning::Question) => "? ",
        Some(Meaning::Decision) => "= ",
        Some(Meaning::Idea) => "* ",
        Some(Meaning::Task) if i.done == Some(true) => "[x] ",
        Some(Meaning::Task) => "[ ] ",
        _ => "- ",
    })
}

/// One item as Chalk says it the first time.
pub fn say(i: &Item, twice: bool, places: bool, inside: Option<&(usize, usize)>, same: Option<String>, sums: &[crate::facts::Sum]) -> String {
    let sign = sign_of(i);
    let by_sign = sign.is_some_and(|s| s != "- ");
    let words = match i.text.split_once('\n') {
        // A name with a line under it.
        Some((name, line)) if i.kind == Kind::Box && ![name, line].iter().any(|t| t.trim().is_empty() || t.trim() != *t || t.contains(['\n', '"', '\\']) || t.contains("  ")) => {
            format!("{}: {}", quote(name), if line.ends_with(']') || split_outside(line, find_arrow).is_some() { quote(line) } else { line.into() })
        }
        _ => quote(&i.text),
    };
    format!("{}{words}{}", sign.unwrap_or(""), details_of(i, by_sign, twice, places, inside, same, sums))
}

impl<'a> Writer<'a> {
    /// The name of the box whose inside this one has, too, as it can be written behind `same as`.
    fn same(&self, i: &Item) -> Option<String> {
        let real = self.board.source(&i.id);
        (real != i.id).then(|| {
            let name = self.names.of(real, self.at, self.here);
            if name.contains([',', ']']) && !name.starts_with('"') { in_quotes(&name) } else { name }
        })
    }
    fn mention(&mut self, id: &'a str) -> String {
        let i = &self.board.items[id];
        // Only on its own level a name can bring details along. Elsewhere it would be a new item.
        if i.inside.as_deref() == self.at && self.introduced.insert(&i.id) && !matches!(i.kind, Kind::Section | Kind::Table) {
            if self.counts.contains_key(id) {
                self.boxes.push(id);
            }
            return say(i, !called(i).is_empty() && self.names.twice(i), self.show.places, self.counts.get(id), self.same(i), self.sums.get(id).map_or(&[], |s| s));
        }
        self.names.of(id, self.at, self.here)
    }

    fn arrow(&mut self, line: &mut String, a: &'a Item) {
        let dashed = a.style != Style::Fill;
        line.push_str(match (a.heads, dashed) {
            (Heads::End, false) => " -> ",
            (Heads::End, true) => " ..> ",
            (Heads::Both, false) => " <-> ",
            (Heads::Both, true) => " <..> ",
            (Heads::None, _) => " -- ",
        });
        let to = self.mention(a.to.as_deref().unwrap_or(""));
        line.push_str(&to);
        line.push_str(&at_row(&a.to_row));
        let mut details = details_of(a, false, false, false, None, None, &[]);
        if a.heads == Heads::None && dashed {
            details = if details.is_empty() { " [dashed]".into() } else { details.replacen('[', "[dashed, ", 1) };
        }
        if !a.text.is_empty() || !details.is_empty() {
            line.push(':');
            if !a.text.is_empty() {
                line.push(' ');
                // Quotes are only needed here where the words could be read as an arrow or as details.
                let words = quote(&a.text);
                line.push_str(if split_outside(&a.text, find_arrow).is_none() && !a.text.contains(['"', '\\', '\n']) && !a.text.ends_with(']') && a.text.trim() == a.text { &a.text } else { &words });
            }
            line.push_str(&details);
        }
    }

    /// Arrows as lines, joined where one goes on from the other without words in between.
    fn arrows(&mut self, list: Vec<&'a Item>, indent: &str) {
        let mut left = list;
        while !left.is_empty() {
            let first = left.remove(0);
            let from = first.from.as_deref().unwrap_or("");
            let mut line = String::new();
            let mut chain = vec![first];
            while chain.last().unwrap().text.is_empty() {
                let end = chain.last().unwrap().to.as_deref();
                let row = &chain.last().unwrap().to_row;
                let on = left.iter().position(|a| a.from.as_deref() == end && a.from_row == *row && !chain.iter().any(|c| c.from == a.to || c.to == a.to));
                let Some(on) = on else { break };
                chain.push(left.remove(on));
            }
            // A sign is only read at the start of a line, and a name that a box around has too would mean that one.
            for (k, id) in [from].into_iter().chain(chain.iter().map(|a| a.to.as_deref().unwrap_or(""))).enumerate() {
                let i = &self.board.items[id];
                let new = !self.introduced.contains(id) && i.inside.as_deref() == self.at;
                // And in a chain the line under a name would be read as words on the arrow, or as part of the name.
                if new && (k > 0 && sign_of(i).is_some() || i.kind == Kind::Box && i.text.contains('\n') || self.at.is_some() && self.names.around_has(i) || self.board.snug && self.names.many(i)) {
                    let alone = self.mention(id);
                    self.out.push_str(&format!("{indent}{alone}\n"));
                }
            }
            line.push_str(&self.mention(from));
            line.push_str(&at_row(&first.from_row));
            for a in chain {
                self.arrow(&mut line, a);
            }
            self.out.push_str(&format!("{indent}{line}\n"));
        }
    }

    /// The line across the board above something.
    fn rule(&mut self, id: &str, depth: usize) {
        let line = self.board.get(&format!("line-{}", crate::change::shorter(id)));
        if depth == 0 && line.is_some_and(|l| l.kind == Kind::Arrow && l.from.is_none() && l.to.is_none()) {
            self.out.push_str("---\n");
        }
    }
    /// One level, and under each box on it what is inside, if that is shown.
    fn box_level(&mut self, box_: Option<&'a str>, items: &[&'a Item], arrows: &mut Vec<&'a Item>, depth: usize) {
        if box_.and_then(|b| self.board.get(b)).is_some_and(|b| b.kind == Kind::Drawing) {
            // `in` a drawing: that is the drawing itself.
            return self.pieces(box_.unwrap(), items, arrows, depth.saturating_sub(1));
        }
        self.at = box_;
        let here: Vec<&Item> = items.iter().copied().filter(|i| i.inside.as_deref() == box_).collect();
        // The headline of an inside is written as the title of a board is.
        if let Some(i) = here.iter().find(|i| box_.is_some() && self.board.snug && crate::snug::is_title(i) && !i.by_hand && !self.show.places && i.color == "ink" && i.icon.is_empty() && i.id.starts_with("title-") && !i.text.split('\n').next().unwrap_or("").contains(": ")) {
            let facts: Vec<String> = i.facts.iter().map(|(n, v)| format!("{n} {v}")).collect();
            let facts = if facts.is_empty() { String::new() } else { format!(" [{}]", facts.join(", ")) };
            self.out.push_str(&format!("{}# {}{facts}\n", "  ".repeat(depth), i.text.replacen('\n', ": ", 1).replace('\n', " ")));
            self.introduced.insert(&i.id);
        }
        let here: Vec<&Item> = here.into_iter().filter(|i| !(crate::snug::is_title(i) && self.introduced.contains(i.id.as_str()))).collect();
        // A box that is only pointed at from another level is introduced on its own.
        self.level(None, &here, arrows, depth);
        for b in std::mem::take(&mut self.boxes) {
            if items.iter().any(|i| i.inside.as_deref() == Some(b)) {
                let way = self.names.head(b, box_);
                self.out.push_str(&format!("{}inside {way}:\n", "  ".repeat(depth)));
                self.box_level(Some(b), items, arrows, depth + 1);
                self.at = box_;
            }
        }
    }

    /// A drawing as SVG, a line for each piece, and then what is inside of some of them.
    fn pieces(&mut self, id: &'a str, items: &[&'a Item], arrows: &mut Vec<&'a Item>, depth: usize) {
        let (indent, d) = ("  ".repeat(depth), &self.board.items[id]);
        let mut all: Vec<&'a Item> = items.iter().copied().filter(|i| i.inside.as_deref() == Some(id)).collect();
        all.sort_by(|a, b| a.z.cmp(&b.z).then_with(|| a.id.cmp(&b.id)));
        let at = crate::free::origin(d);
        let twice = if self.names.twice(d) { format!("id={}, ", d.id) } else { String::new() };
        self.out.push_str(&format!("{indent}drawing {} [{twice}at {},{}]:\n", quote(called(d)), crate::free::short(at.0, 1), crate::free::short(at.1, 1)));
        self.introduced.insert(&d.id);
        for i in &all {
            let Some(line) = crate::free::piece(i) else { continue };
            self.out.push_str(&format!("{indent}  {line}\n"));
            self.introduced.insert(&i.id);
        }
        let mine = |e: &Option<String>| e.as_ref().is_some_and(|e| all.iter().any(|i| i.id == *e));
        let (between, rest): (Vec<&Item>, Vec<&Item>) = arrows.iter().copied().partition(|a| mine(&a.from) && mine(&a.to));
        *arrows = rest;
        self.arrows(between, &indent);
    }

    fn level(&mut self, home: Option<&'a str>, items: &[&'a Item], arrows: &mut Vec<&'a Item>, depth: usize) {
        let indent = "  ".repeat(depth);
        let here: Vec<&Item> = items.iter().copied().filter(|i| self.home[i.id.as_str()] == home).collect();
        let is_here = |id: &Option<String>| id.as_ref().is_some_and(|id| here.iter().any(|i| i.id == *id && i.kind != Kind::Section));
        let (inner, rest): (Vec<&Item>, Vec<&Item>) = arrows.iter().copied().partition(|a| is_here(&a.from) && is_here(&a.to));
        *arrows = rest;
        self.here = home;
        // Tables first: arrows may lead to their rows.
        for t in here.iter().filter(|i| i.kind == Kind::Table) {
            self.rule(&t.id, depth);
            let mut words = format!("{indent}{}{}:\n", quote(called(t)), details_of(t, false, self.names.twice(t) && !called(t).is_empty(), self.show.places, None, None, &[]));
            for (k, r) in t.text.split('\n').skip(1).enumerate() {
                let cells = table::cells(r);
                let sides = table::sides(&cells);
                if k > 0 || sides.iter().all(|s| *s == Side::Left) {
                    words.push_str(&format!("{indent}  | {r} |\n"));
                    continue;
                }
                // Where the words stand is written as everybody knows it.
                let head: Vec<String> = cells.iter().map(|c| table::put(c, Side::Left)).collect();
                let dashes: Vec<&str> = sides.iter().map(|s| s.dashes()).collect();
                words.push_str(&format!("{indent}  | {} |\n{indent}  |{}|\n", table::line(&head), dashes.join("|")));
            }
            if !t.with.is_empty() {
                words.push_str(&format!("{indent}  with {}\n", t.with));
            }
            self.out.push_str(&words);
            self.introduced.insert(&t.id);
        }
        self.arrows(inner, &indent);
        for i in here.iter().filter(|i| i.kind != Kind::Section) {
            if i.kind == Kind::Drawing && self.all.iter().any(|o| o.inside.as_deref() == Some(&i.id)) {
                self.pieces(&i.id, &self.all.clone(), arrows, depth);
                continue;
            }
            if !self.introduced.contains(i.id.as_str()) {
                self.rule(&i.id, depth);
                let line = self.mention(&i.id);
                self.out.push_str(&format!("{indent}{line}\n"));
            }
        }
        for s in here.iter().filter(|i| i.kind == Kind::Section) {
            self.here = home;
            self.rule(&s.id, depth);
            let words = format!("{indent}{}{}:\n", quote(&s.text), details_of(s, false, self.names.twice(s) && !s.text.is_empty(), self.show.places, None, None, self.sums.get(&s.id).map_or(&[], |s| s)));
            self.out.push_str(&words);
            self.introduced.insert(&s.id);
            if depth < 20 {
                self.level(Some(&s.id), items, arrows, depth + 1);
            }
        }
    }
}

pub fn write(board: &Board, show: &Show) -> String {
    written(board, show).0
}

/// The lines, and in words what goes on below the levels that are shown.
pub fn written(board: &Board, show: &Show) -> (String, Option<String>) {
    let names = Names::new(board);
    let top = show.inside.map(|s| &board.items[s]);
    // In a box everything is on the level of that box, in a section on the level of the section.
    let (start, section) = match top {
        // Something that is copied starts where it is.
        None if show.only.is_some() => {
            let first = show.only.iter().flat_map(|o| o.iter()).filter_map(|i| board.get(i)).min_by_key(|i| (names.tree.depth(&i.id), &i.id));
            (first.and_then(|i| i.inside.as_deref()), None)
        }
        Some(i) if i.kind == Kind::Section => (i.inside.as_deref(), Some(i)),
        i => (i.map(|i| i.id.as_str()), None),
    };
    let within: Option<HashSet<String>> = section.map(|s| board.contents(&s.id).into_iter().chain([s.id.clone()]).collect());
    let deep = |i: &Item| match start {
        None => names.tree.depth(&i.id) < show.level.max(1),
        Some(b) => names.tree.around(&i.id).take(show.level.max(1)).any(|u| u == b),
    };
    let items: Vec<&Item> = board
        .in_order()
        .into_iter()
        .filter(|i| i.is_solid() && (i.kind != Kind::Pen || board.drawing_of(i).is_some()))
        .filter(|i| match show.only {
            Some(o) => o.contains(&i.id),
            // Everything that is open, wherever it is.
            None if show.only_open && show.inside.is_none() => true,
            None => deep(i) && within.as_ref().is_none_or(|w| w.contains(&i.id) || i.inside.as_deref() != start && names.tree.around(&i.id).any(|b| w.contains(b))),
        })
        .filter(|i| !show.only_open || i.is_open())
        .collect();
    let shown: HashSet<&str> = items.iter().map(|i| i.id.as_str()).collect();
    let has = |id: &Option<String>| id.as_deref().is_some_and(|i| shown.contains(i));
    let all: Vec<&Item> = board
        .in_order()
        .into_iter()
        .filter(|a| a.kind == Kind::Arrow && a.from.is_some() && a.to.is_some())
        .filter(|a| [&a.from, &a.to].into_iter().flatten().all(|e| board.get(e).is_some()))
        .collect();
    let mut arrows: Vec<&Item> =
        all.iter().copied().filter(|a| if show.only.is_some() { has(&a.from) && has(&a.to) } else { has(&a.from) || has(&a.to) }).collect();
    // An arrow into a closed box is said in full while there are few. Otherwise only how many go where.
    let closed = |e: &Option<String>| e.as_deref().is_some_and(|e| !shown.contains(e) && board.items[e].inside.is_some() && !names.tree.around(e).any(|b| Some(b) == start && show.inside.is_some()));
    let below: Vec<&Item> = if show.only.is_some() || show.only_open { vec![] } else { all.into_iter().filter(|a| closed(&a.from) || closed(&a.to)).collect() };
    let summary = (below.len() > MOST_BELOW).then(|| {
        let ids: HashSet<&str> = below.iter().map(|a| a.id.as_str()).collect();
        arrows.retain(|a| !ids.contains(a.id.as_str()));
        below_in_words(&names, &below, start)
    });
    if summary.as_ref().is_none_or(Option::is_none) {
        let there: HashSet<&str> = arrows.iter().map(|a| a.id.as_str()).collect();
        // Between two closed boxes: nothing of them is shown, but one sees the boxes.
        let more: Vec<&Item> = below.into_iter().filter(|a| !there.contains(a.id.as_str()) && names.seen(a, start).is_some()).collect();
        arrows.extend(more);
    }
    let homes = board.homes();
    let home = items.iter().map(|i| (i.id.as_str(), homes.get(&i.id).and_then(|p| board.get(p)).map(|p| p.id.as_str()).filter(|p| shown.contains(p)))).collect();
    let mut counts = if show.only.is_some() { HashMap::new() } else { board.counts(&names.tree) };
    for d in board.items.values().filter(|d| d.kind == Kind::Drawing && show.only.is_none()) {
        counts.insert(d.id.clone(), (board.pieces_of(&d.id).len(), 0));
    }
    let sums = if show.only.is_some() { Default::default() } else { crate::facts::sums(board) };
    let mut w = Writer { board, show, names, home, counts, sums, all: items.clone(), at: start, here: None, introduced: HashSet::new(), boxes: vec![], out: String::new() };
    let large = board.solids().find(|i| crate::snug::is_title(i) && i.inside.is_none() && (i.id == "title" || board.get("title").is_none()) && !i.by_hand).filter(|i| board.snug && i.kind == Kind::Text && show.title.is_some_and(|t| i.text.split('\n').next() == Some(t)) && !show.places && i.color == "ink");
    if let Some(i) = large {
        // The title that stands on the board is the title of the board.
        let mut d: Vec<String> = i.facts.iter().map(|(n, v)| format!("{n} {v}")).collect();
        d.extend((!board.palette.is_empty()).then(|| format!("palette {}", board.palette)));
        let d = if d.is_empty() { String::new() } else { format!(" [{}]", d.join(", ")) };
        w.out.push_str(&format!("# {}{d}\n", i.text.replace('\n', ": ")));
        w.introduced.insert(&i.id);
    } else if !board.palette.is_empty() && show.title.is_some() {
        w.out.push_str(&format!("[palette {}]\n", board.palette));
    }
    if let Some(t) = show.title.filter(|_| large.is_none()) {
        w.out.push_str(&format!("# {}\n", if t.trim() == t && !t.contains(['"', '\n']) { t.to_string() } else { quote(t) }));
    }
    let mut depth = 0;
    if let Some(b) = start.filter(|_| show.only.is_none() || show.inside.is_some()) {
        let way = w.names.head(b, None);
        if board.items[b].kind != Kind::Drawing {
            w.out.push_str(&format!("inside {way}:\n"));
        }
        depth = 1;
    }
    w.box_level(start, &items, &mut arrows, depth);
    // What is open in a box that is not, and other levels that nobody led to.
    let mut rest: Vec<&str> = items.iter().filter(|i| !w.introduced.contains(i.id.as_str())).filter_map(|i| i.inside.as_deref()).collect();
    rest.sort();
    rest.dedup();
    for b in rest {
        let left: Vec<&Item> = items.iter().copied().filter(|i| i.inside.as_deref() == Some(b)).collect();
        let way = w.names.head(b, None);
        if board.items[b].kind != Kind::Drawing {
            w.out.push_str(&format!("inside {way}:\n"));
        }
        w.box_level(Some(b), &left, &mut arrows, 1);
    }
    // Arrows between sections or levels come last, when everything has a home.
    (w.at, w.here) = (None, None);
    w.arrows(arrows, "");
    if let Some(l) = board.legend().filter(|_| show.only.is_none() && show.inside.is_none()) {
        l.text.split('\n').filter_map(|l| l.split_once(": ")).for_each(|(c, t)| w.out.push_str(&format!("[{c}] means {t}\n")));
    }
    (w.out, summary.flatten())
}

/// So many arrows into closed boxes are said one by one.
const MOST_BELOW: usize = 12;

/// "Checkout -> Bank (12), Search -> Bank (3)"
fn below_in_words(names: &Names, below: &[&Item], level: Option<&str>) -> Option<String> {
    let mut count: Vec<((String, String), usize)> = vec![];
    for a in below {
        let Some(pair) = names.seen(a, level) else { continue };
        match count.iter_mut().find(|(p, _)| *p == pair) {
            Some(c) => c.1 += 1,
            None => count.push((pair, 1)),
        }
    }
    count.sort_by_key(|c| std::cmp::Reverse(c.1));
    let words: Vec<String> = count.iter().take(20).map(|((a, b), n)| format!("{} -> {} ({n})", names.of(a, level, None), names.of(b, level, None))).collect();
    (!words.is_empty()).then(|| words.join(", "))
}
impl Names<'_> {
    /// The two things on a level that an arrow joins for somebody who looks at it.
    fn seen(&self, a: &Item, level: Option<&str>) -> Option<(String, String)> {
        let pair = (self.tree.seen_on(a.from.as_deref()?, level)?, self.tree.seen_on(a.to.as_deref()?, level)?);
        (pair.0 != pair.1).then_some(pair)
    }
}
