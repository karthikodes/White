//! A drawing as lines of SVG, one for each piece. Sent back, they change nothing.

use super::read::{Raw, parts};
use super::{Pen, foot, hang, letters, on_board, path_words, short, tenth};
use crate::look::look;
use crate::model::{Align, Font, Heads, Item, Kind, Shape};

/// What a piece is in SVG.
pub(super) fn name_of(i: &Item) -> &'static str {
    match i.kind {
        Kind::Text => "text",
        Kind::Pen => "path",
        Kind::Image => "image",
        _ if i.shape == Shape::Ellipse => if i.w == i.h { "circle" } else { "ellipse" },
        _ => "rect",
    }
}

/// A piece as the element that would make it.
pub(super) fn raw_of(i: &Item) -> Raw {
    let mut r = Raw::default();
    (r.name, r.id) = (name_of(i).into(), Some(i.id.clone()));
    let n = |v: f64| short(v, 1);
    let mut put = |k: &str, v: String| drop(r.attrs.insert(k.into(), v));
    let about = (i.x + i.w / 2.0, i.y + i.h / 2.0);
    let mut lines = vec![];
    match i.kind {
        Kind::Text => {
            let (size, weight) = letters(i).unwrap_or((crate::look::font_size(i.kind, i.size), 400));
            let step = tenth(size * look().line_height);
            let mut at = (hang(i), i.y + foot(size));
            at = (tenth(at.0), tenth(at.1));
            put("x", n(at.0));
            put("y", n(at.1));
            put("font-size", n(size));
            if weight != 400 {
                put("font-weight", weight.to_string());
            }
            match i.align {
                Some(Align::Center) => put("text-anchor", "middle".into()),
                Some(Align::Right) => put("text-anchor", "end".into()),
                _ => {}
            }
            match i.font {
                Font::Code => put("font-family", "monospace".into()),
                Font::Hand => put("font-family", "cursive".into()),
                Font::Plain => {}
            }
            if i.color != "ink" {
                put("fill", i.color.clone());
            }
            lines = parts(&i.text, at, step);
        }
        Kind::Pen => {
            put("d", path_words(&if i.path.is_empty() { super::segments(&crate::draw::pen_path(i)).map_or(vec![], |s| s.0) } else { on_board(i) }, true));
            if i.heads != Heads::None {
                put("marker-end", "url(#head)".into());
            }
            if i.heads == Heads::Both {
                put("marker-start", "url(#head)".into());
            }
        }
        _ if name_of(i) == "circle" => {
            put("cx", n(about.0));
            put("cy", n(about.1));
            put("r", short(i.w / 2.0, 2));
        }
        _ if name_of(i) == "ellipse" => {
            put("cx", short(about.0, 2));
            put("cy", short(about.1, 2));
            put("rx", short(i.w / 2.0, 2));
            put("ry", short(i.h / 2.0, 2));
        }
        _ => {
            for (k, v) in [("x", i.x), ("y", i.y), ("width", i.w), ("height", i.h)] {
                put(k, n(v));
            }
            if let Some(c) = i.round.filter(|c| *c > 0.0) {
                put("rx", n(c));
            }
            if i.kind == Kind::Image {
                put("href", i.src.clone());
                put("preserveAspectRatio", "none".into());
            }
        }
    }
    if name_of(i) == "circle" {
        put("cx", short(about.0, 2));
        put("cy", short(about.1, 2));
    }
    if !matches!(i.kind, Kind::Text | Kind::Image) {
        put("fill", if i.fill.is_empty() { "none".into() } else { i.fill.clone() });
        if !i.text.is_empty() && i.kind == Kind::Box {
            put("data-words", i.text.clone());
        }
    }
    if let Some(p) = Pen::of(&i.line) {
        put("stroke", p.color);
        put("stroke-width", short(p.width, 2));
        if !p.dash.is_empty() {
            put("stroke-dasharray", p.dash.iter().map(|d| n(*d)).collect::<Vec<_>>().join(" "));
        }
        if p.round {
            put("stroke-linecap", "round".into());
        }
    }
    if i.opacity < 1.0 {
        put("opacity", short(i.opacity, 2));
    }
    r.with_words(lines)
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\n', "&#10;")
}
/// The order people write them in.
const ORDER: &[&str] = &[
    "x", "y", "cx", "cy", "r", "rx", "ry", "width", "height", "d", "href", "font-size", "font-weight", "font-family", "text-anchor", "fill", "stroke", "stroke-width", "stroke-dasharray", "stroke-linecap",
    "marker-start", "marker-end", "opacity", "preserveAspectRatio", "data-words",
];
fn line(i: &Item) -> String {
    let r = raw_of(i);
    let mut out = format!("<{} id=\"{}\"", r.name, i.id);
    // `rx` of a box comes after its size.
    let late = |k: &str| r.name == "rect" && k == "rx";
    for k in ORDER.iter().filter(|k| !late(k)).flat_map(|k| if *k == "height" && r.name == "rect" { vec!["height", "rx"] } else { vec![*k] }) {
        if let Some(v) = r.attrs.get(k) {
            out += &format!(" {k}=\"{}\"", escape(v));
        }
    }
    if r.name != "text" {
        return out + "/>";
    }
    out.push('>');
    for (words, at) in r.words() {
        match (at.get("x"), at.get("y")) {
            (Some(x), Some(y)) => out += &format!("<tspan x=\"{x}\" y=\"{y}\">{}</tspan>", escape(words)),
            _ => out += &escape(words),
        }
    }
    out + "</text>"
}

/// One piece of a drawing. `None` for what SVG has no word for.
pub fn piece(i: &Item) -> Option<String> {
    matches!(i.kind, Kind::Box | Kind::Text | Kind::Pen | Kind::Image).then(|| line(i))
}
