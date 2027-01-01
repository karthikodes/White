//! The board as an SVG, and as a PNG for agents and for export.

mod ground;
pub mod layers;
pub mod snug;

use crate::facts::Sum;
use crate::free;
use crate::table::Side;
use crate::look::{self, Face, Role, font_size, insets, lid, look, over};
use crate::model::{Align, Board, Font, Heads, Item, Kind, Meaning, Rect, Shape, Size, Status, Style};
use crate::paint::{Badge, Body, Paint};
use crate::rich::{self, Lead, Row};
use crate::route::{Point, Route, routes};
use base64::Engine;
use resvg::tiny_skia;
use resvg::usvg::{self, FontdbResolver, fontdb};
use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::Path;
use std::sync::LazyLock;

mod chart;

macro_rules! fonts {
    ($($name:literal)*) => { &[$(($name, include_bytes!(concat!("../assets/fonts/", $name, ".ttf")))),*] };
}
/// All font files, by the names they have in `shared/metrics.json`.
pub const FONTS: &[(&str, &[u8])] = fonts!("glass-400" "glass-500" "glass-700" "head-500" "title-400" "print-400" "print-700" "slant-400" "hand-500" "hand-700" "code-500" "code-700");

fn n(v: f64) -> String {
    let s = format!("{v:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn escape(s: &str) -> String {
    s.chars()
        .filter(|c| *c == '\n' || !c.is_control())
        .map(|c| match c {
            '<' => "&lt;".into(),
            '>' => "&gt;".into(),
            '&' => "&amp;".into(),
            '"' => "&quot;".into(),
            c => c.to_string(),
        })
        .collect()
}

/// How round the corners of an item are.
fn radius(kind: Kind, shape: Shape, h: f64, paint: &Paint) -> f64 {
    match (kind, shape) {
        (Kind::Section, _) => paint.section.radius,
        (Kind::Box, Shape::Pill) => h / 2.0,
        (Kind::Box, Shape::Rectangle) => 3.0,
        _ if h < 40.0 => paint.radius * 0.7,
        _ => paint.radius,
    }
}
/// The corner of a note that is folded over.
pub const FOLD: f64 = 15.0;

/// The outline of an item, pulled in by `inset`.
pub fn outline(kind: Kind, shape: Shape, r: &Rect, inset: f64, paint: &Paint) -> String {
    let q = r.grow(-inset);
    let (x, y, w, h) = (q.x, q.y, q.w.max(1.0), q.h.max(1.0));
    let rounded = |radius: f64| {
        let c = radius.min(w / 2.0).min(h / 2.0).max(0.0);
        format!(
            "M{} {}H{}a{c} {c} 0 0 1 {c} {c}V{}a{c} {c} 0 0 1 -{c} {c}H{}a{c} {c} 0 0 1 -{c} -{c}V{}a{c} {c} 0 0 1 {c} -{c}z",
            n(x + c), n(y), n(x + w - c), n(y + h - c), n(x + c), n(y + c), c = n(c)
        )
    };
    if kind == Kind::Note {
        // A leaf of paper with one corner folded.
        let f = (FOLD - inset * 0.6).min(w / 2.0).min(h / 2.0).max(0.0);
        return format!("M{0} {1}H{2}V{3}L{4} {5}H{0}z", n(x), n(y), n(x + w), n(y + h - f), n(x + w - f), n(y + h));
    }
    match shape {
        Shape::Ellipse if kind == Kind::Box => {
            let (a, b) = (n(w / 2.0), n(h / 2.0));
            format!("M{} {}a{a} {b} 0 0 1 {} 0a{a} {b} 0 0 1 -{} 0z", n(x), n(y + h / 2.0), n(w), n(w))
        }
        Shape::Diamond if kind == Kind::Box => {
            // The same distance from the edge all round needs more than `inset` at the points.
            let (a, b) = (r.w / 2.0, r.h / 2.0);
            let more = inset * (a * a + b * b).sqrt();
            let (a2, b2) = ((a - more / b).max(1.0), (b - more / a).max(1.0));
            let (cx, cy) = (r.cx(), r.cy());
            format!("M{} {}L{} {}L{} {}L{} {}z", n(cx), n(cy - b2), n(cx + a2), n(cy), n(cx), n(cy + b2), n(cx - a2), n(cy))
        }
        Shape::Cylinder if kind == Kind::Box => {
            let l = lid(r);
            let (a, l_) = (n(w / 2.0), n(l));
            format!("M{} {}a{a} {l_} 0 0 1 {} 0V{}a{a} {l_} 0 0 1 -{} 0z", n(x), n(y + l), n(w), n(y + h - l), n(w))
        }
        _ => rounded((radius(kind, shape, r.h, paint) - inset).max(1.0)),
    }
}

// Lines by hand, for the notebook. The page wobbles in the same way.

/// A number between -1 and 1 that is always the same for the same place.
fn chance(seed: f64, k: f64) -> f64 {
    let v = (seed * 12.9898 + k * 78.233).sin() * 43758.5453;
    (v - v.floor()) * 2.0 - 1.0
}
fn seed(id: &str) -> f64 {
    id.bytes().fold(7u32, |a, b| (a * 31 + b as u32) % 9973) as f64
}
/// Walks along some points and strays a little to both sides. Ends stay where they are, unless it comes round again.
fn by_hand(points: &[Point], closed: bool, seed: f64, much: f64) -> Vec<Point> {
    let mut all: Vec<(Point, f64)> = vec![];
    let mut long = 0.0;
    for w in points.windows(2) {
        let l = (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
        let steps = (l / 8.0).ceil().max(1.0) as usize;
        for k in 0..steps {
            let t = k as f64 / steps as f64;
            all.push(((w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t), long + l * t));
        }
        long += l;
    }
    all.push((points[points.len() - 1], long));
    let turns = (long / 19.0).round().max(2.0);
    let stray = |at: f64, which: f64| {
        let v = at / long.max(0.01) * turns;
        let (k, t) = (v.floor(), v - v.floor());
        let t = t * t * (3.0 - 2.0 * t);
        let of = |k: f64| if closed { chance(seed + which, k % turns) } else if k <= 0.0 || k >= turns { 0.0 } else { chance(seed + which, k) };
        (of(k) * (1.0 - t) + of(k + 1.0) * t) * much
    };
    all.iter().map(|((x, y), at)| (x + stray(*at, 0.0), y + stray(*at, 50.0))).collect()
}
fn through(points: &[Point], closed: bool) -> String {
    let mut d = String::new();
    points.iter().enumerate().for_each(|(k, p)| {
        let _ = write!(d, "{}{} {}", if k == 0 { "M" } else { "L" }, n(p.0), n(p.1));
    });
    if closed { d + "z" } else { d }
}
/// The outline as points, to be drawn by hand.
fn corners(kind: Kind, shape: Shape, r: &Rect, paint: &Paint) -> Vec<Point> {
    let mut p: Vec<Point> = vec![];
    let mut arc = |cx: f64, cy: f64, a: f64, b: f64, from: f64, to: f64, steps: usize| {
        (0..=steps).for_each(|k| {
            let t = (from + (to - from) * k as f64 / steps as f64).to_radians();
            p.push((cx + a * t.cos(), cy + b * t.sin()));
        })
    };
    let (x, y, right, bottom) = (r.x, r.y, r.right(), r.bottom());
    match (kind, shape) {
        (Kind::Note, _) => p.extend([(x, y), (right, y), (right, bottom - FOLD), (right - FOLD, bottom), (x, bottom)]),
        (Kind::Box, Shape::Ellipse) => arc(r.cx(), r.cy(), r.w / 2.0, r.h / 2.0, -90.0, 264.0, 44),
        (Kind::Box, Shape::Diamond) => p.extend([(r.cx(), y), (right, r.cy()), (r.cx(), bottom), (x, r.cy())]),
        (Kind::Box, Shape::Cylinder) => {
            let l = lid(r);
            arc(r.cx(), y + l, r.w / 2.0, l, 180.0, 360.0, 14);
            arc(r.cx(), bottom - l, r.w / 2.0, l, 0.0, 180.0, 14);
        }
        _ => {
            let c = radius(kind, shape, r.h, paint).min(r.w / 2.0).min(r.h / 2.0);
            let steps = if c > 12.0 { 7 } else { 3 };
            arc(right - c, y + c, c, c, -90.0, 0.0, steps);
            arc(right - c, bottom - c, c, c, 0.0, 90.0, steps);
            arc(x + c, bottom - c, c, c, 90.0, 180.0, steps);
            arc(x + c, y + c, c, c, 180.0, 270.0, steps);
        }
    }
    let first = p[0];
    p.push(first);
    p
}
/// Short strokes to the lower right of a box, instead of a shadow.
fn hatch(kind: Kind, shape: Shape, r: &Rect) -> String {
    if kind == Kind::Box && !matches!(shape, Shape::Rounded | Shape::Rectangle) {
        return String::new();
    }
    let mut d = String::new();
    let cut = if kind == Kind::Note { FOLD } else { 0.0 };
    let mut x = 9.0;
    while x < r.w - 1.0 - cut {
        let _ = write!(d, "M{} {}l6.2 -5.6", n(r.x + x - 2.0), n(r.bottom() + 6.6));
        x += 8.97;
    }
    let mut y = 10.0;
    while y < r.h + 4.0 - cut {
        let _ = write!(d, "M{} {}l5.6 -5", n(r.right() + 1.0), n(r.y + y + 2.0));
        y += 8.07;
    }
    d
}

/// The font of some words in SVG.
pub fn family(f: &Face) -> String {
    let (name, weight) = f.name.split_once('-').unwrap();
    format!("font-family=\"White {}{}\" font-weight=\"{weight}\"", name[..1].to_uppercase(), &name[1..])
}
/// Where letters stand in a row that begins at `y` and is `l` high.
fn stands(f: &Face, size: f64, y: f64, l: f64) -> f64 {
    y + (l - (f.up + f.down) * size) / 2.0 + f.up * size
}
/// The colours for words: the name or running words, what stands under a name, and whether links can be blue there.
#[derive(Clone, Copy)]
struct Inks<'a> {
    first: &'a str,
    second: &'a str,
    plate: bool,
    /// Bold words among quiet ones.
    strong: &'a str,
}

/// Words laid out in rows.
fn words(out: &mut String, item: &Item, r: &Rect, inks: Inks, paint: &Paint) {
    if item.text.trim().is_empty() {
        return;
    }
    let (side, above, below) = insets(item);
    let room = r.w - 2.0 * side;
    let rows = rich::rows(item, room);
    let start = r.y + above + ((r.h - above - below - rich::height(&rows)) / 2.0).max(0.0);
    let centre = item.align.unwrap_or(if item.kind == Kind::Box { Align::Center } else { Align::Left });
    for row in &rows {
        write_row(out, item, row, (r.x + side, start + row.y, room), centre, inks, paint);
    }
}
/// `at` is the left edge, the top and the room there is. Lines are broken with the letters of one look, so in another they
/// are measured again, and made smaller if they would not fit.
fn write_row(out: &mut String, item: &Item, row: &Row, at: (f64, f64, f64), side: impl Into<Align>, inks: Inks, paint: &Paint) {
    let side: Align = side.into();
    let l = row.size * look().line_height;
    let (left, y, room) = at;
    let y = y + paint.face_at(item.font, row.role, false).2 * row.size;
    let color = match row.role {
        Role::Under => inks.second,
        Role::Head => &paint.head,
        Role::Hurts => &paint.coral,
        _ => inks.first,
    };
    let mut runs: Vec<(&rich::Run, &Face, f64, f64)> = row
        .runs
        .iter()
        .map(|run| {
            let m = &run.mark;
            let (face, scale) = paint.face(if m.code { Font::Code } else { item.font }, row.role, m.bold);
            let size = row.size * scale * if m.code { rich::CODE } else { 1.0 };
            (run, face, size, run.text.chars().map(|c| face.letter(c)).sum::<f64>() * size)
        })
        .collect();
    let all: f64 = runs.iter().map(|r| r.3).sum();
    let squeeze = ((room - row.indent).max(20.0) / all.max(1.0)).min(1.0);
    if squeeze < 0.995 {
        runs.iter_mut().for_each(|r| (r.2, r.3) = (r.2 * squeeze, r.3 * squeeze));
    }
    let mut x = match side {
        _ if row.listed => left + row.indent,
        Align::Center => left + (room - all * squeeze) / 2.0,
        Align::Right => left + room - all * squeeze,
        Align::Left => left + row.indent,
    };
    match &row.lead {
        Some(Lead::Dot) => {
            let _ = write!(out, "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{color}\"/>", n(x - row.size * 0.75), n(y + l * 0.52), n(row.size * 0.16));
        }
        Some(Lead::Check(done)) => {
            let (b, at) = (row.size * 0.86, (x - row.size * 1.25, y + (l - row.size * 0.86) / 2.0));
            let (back, tick) = paint.tick();
            let (fill, line) = if *done { (back, back) } else { ("none", color) };
            let _ = write!(out, "<rect x=\"{}\" y=\"{}\" width=\"{2}\" height=\"{2}\" rx=\"{3}\" fill=\"{fill}\" stroke=\"{line}\" stroke-width=\"1.4\"/>", n(at.0), n(at.1), n(b), n(b * 0.26));
            if *done {
                let _ = write!(out, "<path d=\"M{} {}l{} {}l{} {}\" fill=\"none\" stroke=\"{tick}\" stroke-width=\"1.8\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>", n(at.0 + b * 0.24), n(at.1 + b * 0.52), n(b * 0.2), n(b * 0.22), n(b * 0.34), n(-b * 0.44));
            }
        }
        Some(Lead::Number(t)) => {
            let (f, scale) = paint.face(item.font, row.role, false);
            let size = row.size * scale;
            let _ = write!(out, "<text x=\"{}\" y=\"{}\" font-size=\"{}\" {} fill=\"{color}\" text-anchor=\"end\">{t}</text>", n(x - row.size * 0.32), n(stands(f, size, y, l)), n(size), family(f));
        }
        None => {}
    }
    for (run, f, size, wide) in runs {
        let m = &run.mark;
        let base = stands(f, size, y, l);
        let mut ink = if m.bold && item.snug && row.role != Role::Under { inks.strong } else { color }.to_string();
        let mut block = |color: &str, opacity: &str| {
            let _ = write!(out, "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"4\" fill=\"{color}\"{opacity}/>", n(x - 2.0), n(y + l * 0.06), n(wide + 4.0), n(l * 0.9));
        };
        if m.high {
            // On something yellow it has to be another colour.
            block(&paint.full(if item.color == "yellow" { "orange" } else { "yellow" }), "");
            ink = paint.full_text().into();
        } else if m.code {
            block(color, " fill-opacity=\"0.1\"");
        } else if m.link.is_some() && inks.plate {
            ink = paint.words("blue");
        }
        // Icons between the words are runs of their own.
        if run.text.starts_with(rich::is_icon) {
            for (k, c) in run.text.chars().enumerate() {
                icon_path(out, crate::icons::by_number(c as u32 - 0xE000), x + size * rich::ICON * (k as f64 + 0.5), y + l / 2.0, size * 1.08, &ink);
            }
            x += wide;
            continue;
        }
        let text = format!("<text x=\"{}\" y=\"{}\" font-size=\"{}\" {} fill=\"{ink}\" xml:space=\"preserve\">{}</text>", n(x), n(base), n(size), family(f), escape(&run.text));
        match &m.link {
            Some(a) => {
                let _ = write!(out, "<a href=\"{}\">{text}</a>", escape(a));
            }
            None => out.push_str(&text),
        }
        for (on, dy) in [(m.link.is_some(), size * 0.14), (m.strike, -size * 0.28)] {
            if on {
                let _ = write!(out, "<path d=\"M{} {}h{}\" stroke=\"{ink}\" stroke-width=\"{}\"/>", n(x), n(base + dy), n(wide), n((size * 0.075).max(1.0)));
            }
        }
        x += wide;
    }
}
/// One line of small words that are not an item, such as those of a legend.
fn small(out: &mut String, text: &str, x: f64, y: f64, size: f64, role: Role, color: &str, paint: &Paint) -> f64 {
    let (f, scale) = paint.face(Font::Plain, role, false);
    let _ = write!(out, "<text x=\"{}\" y=\"{}\" font-size=\"{}\" {} fill=\"{color}\">{}</text>", n(x), n(stands(f, size * scale, y - size / 2.0, size)), n(size * scale), family(f), escape(text));
    text.chars().map(|c| f.letter(c)).sum::<f64>() * size * scale
}

/// The signs in the round badges of an item: whether it is done, what it means, its own icon.
pub fn signs(item: &Item) -> Vec<&'static str> {
    let mut all = vec![];
    match (item.done, item.meaning) {
        (Some(true), _) => all.push(look().done.as_str()),
        // Coral says it already.
        (_, Some(Meaning::Pain)) if !item.icon.is_empty() => {}
        (_, Some(m)) => all.push(look().meanings[m.word()].as_str()),
        _ => {}
    }
    if !item.icon.is_empty() {
        all.push(crate::icons::path(&item.icon));
    }
    all
}
pub fn badge_at(item: &Item) -> Point {
    let r = item.rect();
    match (item.kind, item.shape) {
        (Kind::Box, Shape::Ellipse) => (r.x + r.w * 0.13, r.y + r.h * 0.13),
        (Kind::Box, Shape::Diamond) => (r.x + r.w * 0.22, r.y + r.h * 0.22),
        (Kind::Box, Shape::Cylinder) => (r.x + 4.0, r.y + lid(&r)),
        (Kind::Text, _) => (r.x - 24.0, r.y + font_size(item.kind, item.size) * 0.62),
        // The name stands at the left.
        (Kind::Section, _) => (r.right() - 22.0, r.y),
        _ => (r.x + 3.0, r.y + 3.0),
    }
}
/// A round badge, 32 across at its usual size.
fn badge(out: &mut String, sign: &str, x: f64, y: f64, size: f64, b: &Badge, paint: &Paint) {
    let k = size / 32.0;
    let (down, blur, spread, color) = &b.shadow;
    if !color.is_empty() {
        let _ = write!(out, "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{color}\" filter=\"url(#dot-{blur})\"/>", n(x), n(y + down * k), n(16.0 * k + spread));
    }
    let ring = if b.ring.is_empty() { String::new() } else { format!(" stroke=\"{}\" stroke-width=\"{}\"", b.ring, if paint.drawn { 1.7 } else { 1.5 }) };
    let _ = write!(out, "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\"{ring}/>", n(x), n(y), n(16.0 * k), b.back);
    icon_path(out, sign, x, y, 17.0 * k, &b.ink);
}

/// Something with a body: what lies under it, the body itself, the light on it, its edge. `id` names what it needs.
fn body(out: &mut String, (kind, shape): (Kind, Shape), r: &Rect, b: &Body, id: &str, paint: &Paint) {
    if paint.drawn {
        if !b.top.is_empty() && !b.dash {
            let _ = write!(out, "<path d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.1\" stroke-opacity=\"0.5\"/>", hatch(kind, shape, r), paint.text);
        }
        let d = through(&by_hand(&corners(kind, shape, r, paint), true, seed(id), 1.0), true);
        let fill = if b.top.is_empty() { "none" } else { &b.top };
        let _ = write!(out, "<path d=\"{d}\" fill=\"{fill}\" stroke=\"{}\" stroke-width=\"{}\" stroke-linejoin=\"round\"{}/>", b.edge, b.width, if b.dash { " stroke-dasharray=\"6 5\"" } else { "" });
    } else {
        if !b.shadow.is_empty() {
            // A shadow lies beside a body that lets light through, not under it.
            let (big, d) = (r.grow(80.0), outline(kind, shape, r, 0.4, paint));
            let _ = write!(out, "<clipPath id=\"o-{id}\"><path clip-rule=\"evenodd\" d=\"M{} {}h{}v{}h-{}z{d}\"/></clipPath><g clip-path=\"url(#o-{id})\">", n(big.x), n(big.y), n(big.w), n(big.h), n(big.w));
            for (down, blur, spread, color) in &b.shadow {
                let _ = write!(out, "<path d=\"{}\" fill=\"{color}\" filter=\"url(#soft-{blur})\" transform=\"translate(0 {down})\"/>", outline(kind, shape, r, -spread, paint));
            }
            out.push_str("</g>");
        }
        let fill = if b.top == b.low {
            if b.top.is_empty() { "none".into() } else { b.top.clone() }
        } else {
            let (sin, cos) = paint.angle.to_radians().sin_cos();
            let half = (r.w * sin.abs() + r.h * cos.abs()) / 2.0;
            let _ = write!(
                out,
                "<linearGradient id=\"g-{id}\" gradientUnits=\"userSpaceOnUse\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"><stop stop-color=\"{}\"/><stop offset=\"1\" stop-color=\"{}\"/></linearGradient>",
                n(r.cx() - sin * half), n(r.cy() + cos * half), n(r.cx() + sin * half), n(r.cy() - cos * half), b.top, b.low
            );
            format!("url(#g-{id})")
        };
        let _ = write!(out, "<path d=\"{}\" fill=\"{fill}\"/>", outline(kind, shape, r, 0.0, paint));
        if !b.light.is_empty() && (kind != Kind::Box || matches!(shape, Shape::Rounded | Shape::Rectangle | Shape::Pill)) {
            let c = radius(kind, shape, r.h, paint).min(r.w / 2.0).min(r.h / 2.0);
            let _ = write!(
                out,
                "<path d=\"M{} {}A{4} {4} 0 0 1 {} {}H{5}A{4} {4} 0 0 1 {6} {1}\" fill=\"none\" stroke=\"{7}\"/>",
                n(r.x + 1.5), n(r.y + c), n(r.x + c), n(r.y + 1.5), n(c - 1.5), n(r.right() - c), n(r.right() - 1.5), b.light
            );
        }
        let _ = write!(out, "<path d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"{}/>", outline(kind, shape, r, b.width / 2.0, paint), b.edge, b.width, if b.dash { " stroke-dasharray=\"4.5 3.5\"" } else { "" });
    }
    let mut inner = |d: String| {
        let _ = write!(out, "<path d=\"{d}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\" stroke-opacity=\"0.8\"/>", if paint.drawn || paint.dark { &b.edge } else { &paint.section.edge }, b.width);
    };
    if kind == Kind::Box && shape == Shape::Cylinder {
        let (e, i) = (lid(r), b.width / 2.0);
        inner(format!("M{} {}a{} {} 0 0 0 {} 0", n(r.x + i), n(r.y + e), n(r.w / 2.0 - i), n(e), n(r.w - 2.0 * i)));
    }
    if kind == Kind::Note {
        inner(format!("M{} {}h-{f}v{f}", n(r.right() - b.width / 2.0), n(r.bottom() - FOLD), f = n(FOLD - b.width / 2.0)));
    }
}

/// A table: its name as a heading, thin lines between the rows, the first cells bold. As bars, the second column is drawn as
/// boxes as long as their numbers.
fn table(out: &mut String, item: &Item, r: &Rect, paint: &Paint) {
    let g = crate::table::grid(item);
    let (px, py) = crate::table::padding(item, false);
    let bars = crate::table::bars(item);
    let first = if item.color == "ink" { paint.text.clone() } else { paint.words(&item.color) };
    for row in &g.name {
        write_row(out, item, row, (r.x, r.y + row.y, r.w), false, Inks { first: &first, second: &paint.second, plate: true, strong: &first }, paint);
    }
    snug::beside(out, item, &g.name, r, paint);
    if let Some(w) = &g.wise {
        return snug::table(out, item, r, &g, w, paint);
    }
    let plain = Inks { first: &paint.text, second: &paint.second, plate: true, strong: &paint.text };
    if bars {
        let (size, _) = (font_size(item.kind, item.size), 0);
        let high = size * crate::table::BAR.0;
        let words = |k: usize| crate::table::read(&item.text).1[k].get(1).cloned().unwrap_or_default();
        let most = (0..g.cells.len()).map(|k| crate::table::number(&words(k))).fold(0.0, f64::max).max(1e-9);
        for (k, row) in g.cells.iter().enumerate() {
            let (top, tall) = (r.y + g.ys[k], g.ys[k + 1] - g.ys[k]);
            for line in &row[0] {
                let y = top + (tall - rich::height(&row[0])) / 2.0 + line.y;
                write_row(out, item, line, (r.x + 2.0, y, g.xs[1] - 14.0), false, Inks { first: &paint.label, ..plain }, paint);
            }
            let Some(cell) = row.get(1) else { continue };
            let (number, aim) = (words(k), crate::table::tint(&words(k)).1.as_deref() == Some("aim") || g.tints[k][0].as_deref() == Some("aim"));
            let room = r.w - g.xs[1];
            let bar = Rect::new(r.x + g.xs[1], top + (tall - high) / 2.0, (room * crate::table::number(&number) / most).max(6.0), high);
            let mut one = Item::new("bar", Kind::Box);
            one.state = aim.then_some(Status::Later);
            one.color = g.tints[k][0].clone().filter(|c| c != "aim" && c != "hurts").unwrap_or("ink".into());
            if g.tints[k][0].as_deref() == Some("hurts") {
                one.meaning = Some(Meaning::Pain);
            }
            let b = paint.body(&one);
            body(out, (Kind::Box, Shape::Rounded), &bar, &b, &format!("{}-{k}", item.id), paint);
            for line in cell {
                let y = top + (tall - rich::height(cell)) / 2.0 + line.y;
                let inside = line.w + 20.0 <= bar.w;
                let (at, wide) = if inside { (bar.x, bar.w) } else { (bar.right() + 9.0, line.w * 1.2) };
                write_row(out, item, line, (at, y, wide), inside, Inks { first: if inside { &b.text } else { &paint.text }, ..plain }, paint);
            }
        }
        return;
    }
    let block = |out: &mut String, x: f64, y: f64, w: f64, h: f64, color: &str| {
        let _ = write!(out, "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{color}\"/>", n(r.x + x), n(r.y + y), n(w), n(h));
    };
    for (k, row) in g.tints.iter().enumerate() {
        for (c, t) in row.iter().enumerate() {
            if let Some(t) = t.as_ref().filter(|t| !matches!(t.as_str(), "aim" | "hurts")) {
                block(out, g.xs[c], g.ys[k], g.xs[c + 1] - g.xs[c], g.ys[k + 1] - g.ys[k], &paint.wash(t));
            }
        }
    }
    for (k, y) in g.ys.iter().enumerate().skip(1) {
        let (color, width) = if k == 1 { (&paint.under_head, if paint.drawn { 2.0 } else { 1.5 }) } else { (&paint.between, 1.0) };
        let d = if paint.drawn && k == 1 { through(&by_hand(&[(r.x, r.y + y), (r.right(), r.y + y)], false, seed(&item.id), 0.8), false) } else { format!("M{} {}h{}", n(r.x), n(r.y + y), n(r.w)) };
        let _ = write!(out, "<path d=\"{d}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"{width}\"/>");
    }
    let all = crate::table::read(&item.text).1;
    for (k, row) in g.cells.iter().enumerate() {
        for (c, cell) in row.iter().enumerate() {
            // The colour of one cell is that of its words.
            let own = crate::table::tint(&all[k][c]).1.filter(|t| k > 0 && c > 0 && !matches!(t.as_str(), "aim" | "hurts"));
            let color = own.map_or(paint.text.clone(), |t| paint.words(&t));
            for line in cell {
                let (room, side) = (g.xs[c + 1] - g.xs[c] - 2.0 * px, if line.listed { Side::Left } else { g.sides[k][c] });
                let over = if side == Side::Right { room - line.w } else { 0.0 };
                write_row(out, item, line, (r.x + g.xs[c] + px + over, r.y + g.ys[k] + py + line.y, room), side == Side::Center, Inks { first: &color, ..plain }, paint);
            }
        }
    }
}

/// A closed box with something in it: two thin edges below, before the box itself.
fn more_behind(out: &mut String, item: &Item, r: &Rect, paint: &Paint) {
    let round = matches!(item.shape, Shape::Ellipse | Shape::Diamond);
    for (k, much) in [(1.0, 0.8), (2.0, 0.45)] {
        let (less, y) = (if round { r.w * 0.3 } else { 12.0 + k * 7.0 }, r.bottom() + k * 4.5);
        let color = if paint.drawn { &paint.text } else { &paint.line };
        let _ = write!(out, "<path d=\"M{} {} H{}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"1.2\" stroke-opacity=\"{much}\"/>", n(r.x + less), n(y), n(r.right() - less));
    }
}
/// How wide words are in a sign.
fn wide_in_sign(words: &str, paint: &Paint) -> f64 {
    let (f, scale, _) = paint.face_at(Font::Plain, Role::Name, false);
    words.chars().map(|c| f.letter(c)).sum::<f64>() * 12.5 * scale
}
/// What the sign on the lower edge of a closed box says, and how wide it is: how many parts are inside or whose inside it has, and what the
/// numbers in there come to, as much as there is room for.
fn door_says(item: &Item, r: &Rect, all: usize, with: Option<&(String, String)>, sums: Option<&Vec<Sum>>, paint: &Paint) -> (String, f64) {
    let ways = sums.map_or(vec![], |s| crate::facts::ways_to_say(s));
    if with.is_none() && ways.is_empty() {
        let words = all.to_string();
        return (words.clone(), 27.0 + 7.5 * words.len() as f64);
    }
    let wide = |t: &str| wide_in_sign(t, paint) + 29.0;
    let mut head = match with {
        Some((_, name)) => format!("same as {}", if name.is_empty() { "another box" } else { name }),
        None => all.to_string(),
    };
    // Not much wider than its box, so that it reaches nothing beside it.
    let row = crate::snug::is_row(item) && item.snug;
    let room = if row { (r.w / 2.0 - 24.0).max(104.0) } else { (r.w + 16.0).max(120.0) };
    if let Some(words) = ways.iter().map(|w| format!("{head} \u{b7} {w}")).find(|w| wide(w) <= room) {
        let w = wide(&words);
        return (words, w);
    }
    // That it is too much is said in words, also where there is little room.
    if let (Some((_, name)), true) = (with, row || sums.is_some_and(|s| s.iter().any(|s| s.over))) {
        if let Some(words) = ways.iter().map(|w| format!("as {name} \u{b7} {w}")).find(|w| wide(w) <= room) {
            let w = wide(&words);
            return (words, w);
        }
    }
    if let (Some((_, name)), true) = (with, row && wide(&head) > room) { head = format!("as {name}") }
    // And never without the beginning of a name.
    while with.is_some() && wide(&head) > room && head.chars().count() > 12 {
        head = format!("{}\u{2026}", head.chars().take(head.chars().count() - 2).collect::<String>().trim_end());
    }
    let w = wide(&head);
    (head, w)
}
/// That sign, and where it is. On a compact board it keeps to the right half, because arrows go on below the middle.
pub fn door_at(item: &Item, r: &Rect, all: usize, with: Option<&(String, String)>, sums: Option<&Vec<Sum>>, paint: &Paint) -> (String, Rect) {
    let (words, w) = door_says(item, r, all, with, sums, paint);
    let row = crate::snug::is_row(item) && item.snug;
    let middle = !row && (matches!(item.shape, Shape::Ellipse | Shape::Diamond) || r.w < w + 40.0);
    (words, Rect::new(if middle { r.x + (r.w - w) / 2.0 } else { r.right() - w - 14.0 }, r.bottom() - if row { 10.0 } else { 8.0 }, w, 22.0))
}
/// Every sign with words, with the thing it belongs to: for the tests, which look what lies on what.
#[cfg(test)]
pub fn all_signs(board: &Board, paint: &Paint) -> Vec<(String, Rect, String)> {
    board.solids().flat_map(|i| {
        let (r, open, mut out) = (i.rect(), board.walls.contains(&i.id), vec![]);
        if let Some((q, w)) = times_at(i, open) {
            out.push((i.id.clone(), q, w));
        }
        let sums = board.sums.get(&i.id);
        if let Some(n) = board.inner.get(&i.id) {
            let (words, at) = door_at(i, &r, n.0, board.shares.get(&i.id), sums, paint);
            out.push((i.id.clone(), at, words));
        } else if let Some(s) = sums {
            let (q, w) = total_at(i, open, s, paint);
            out.push((i.id.clone(), q, w));
        }
        out
    }).collect()
}
/// That sign.
fn door(out: &mut String, item: &Item, r: &Rect, (all, open): (usize, usize), with: Option<&(String, String)>, sums: Option<&Vec<Sum>>, paint: &Paint) {
    let (words, Rect { x, y, w, .. }) = door_at(item, r, all, with, sums, paint);
    let words = escape(&words);
    let (back, face) = (if paint.dark { "#262B3D" } else { "#FFFFFF" }, paint.face_at(Font::Plain, Role::Name, false));
    let _ = write!(out, "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"22\" rx=\"11\" fill=\"{back}\" stroke=\"{}\" stroke-width=\"{}\"/>", n(x), n(y), n(w), edge_of(sums.map_or(&[], |s| s), paint), if paint.drawn { 1.6 } else { 1.1 });
    let _ = write!(out, "<text x=\"{}\" y=\"{}\" {} font-size=\"{}\" fill=\"{}\">{words}</text>", n(x + 9.0), n(y + 15.4), family(face.0), n(12.5 * face.1), paint.text);
    icon_path(out, "M9.5 6l6 6-6 6", x + w - 11.5, y + 11.0, 12.0, &paint.text);
    if open > 0 {
        let _ = write!(out, "<circle cx=\"{}\" cy=\"{}\" r=\"3.6\" fill=\"{}\"/>", n(x + w - 2.0), n(y + 2.0), paint.lit());
    }
}

/// What the numbers in a section or an open box come to: on the line of its name, at the right end of the frame. If both do not fit there, on
/// the frame below the name. `open`: a box whose inside one sees, which has its name within the frame.
pub fn total_at(item: &Item, open: bool, sums: &[Sum], paint: &Paint) -> (Rect, String) {
    let r = item.rect();
    if item.snug && item.kind == Kind::Section && !open {
        // One number needs no name: it is that of the numbers below it. And of one alone there is no sum.
        let sums: &[Sum] = &sums.iter().filter(|s| !s.once).cloned().collect::<Vec<_>>();
        let ways = crate::facts::ways_to_say(sums);
        let (t, size) = (crate::snug::title(item), crate::snug::heading_size(item));
        let room = r.w - 2.0 * crate::snug::PAD - 8.0 - crate::snug::heading_tag(item);
        // What stands small beside the name comes first, unless the numbers are those of the part itself.
        let quiet = crate::snug::heading(item).1;
        let beside = if quiet.is_empty() || crate::snug::heading_below(item) { 0.0 } else { look::text_width(&quiet, 13.5, Role::Words) + 8.0 };
        let words = ways.iter().skip(if sums.len() == 1 && item.facts.is_empty() { 3 } else { 0 }).find(|w| look::text_width(w, size, Role::Name) + t.w + beside + 14.0 <= room).or(ways.last().filter(|_| beside == 0.0 && item.tag.is_empty())).cloned().unwrap_or_default();
        let w = look::text_width(&words, size, Role::Name).min(room);
        return (Rect::new(r.right() - crate::snug::PAD - 4.0 - w - crate::snug::heading_tag(item), t.y, w, t.h), words);
    }
    let ways: Vec<(String, f64)> = crate::facts::ways_to_say(sums).into_iter().skip(usize::from(sums.len() > 2)).map(|w| { let n = wide_in_sign(&w, paint) + 20.0; (w, n) }).collect();
    let at = |x: f64, y: f64, w: &(String, f64)| (Rect::new(x, y, w.1, 22.0), w.0.clone());
    // What stands on the frame at the right already.
    let taken = 14.0 + times_at(item, open).map_or(0.0, |t| t.0.w + 6.0) + if open || signs(item).is_empty() { 0.0 } else { 8.0 + 27.5 * signs(item).len() as f64 };
    let (line, name, end) = if open {
        let words = item.text.split('\n').next().unwrap_or("");
        (r.y + 27.0, 26.0 + crate::look::text_width(words, font_size(Kind::Section, Size::M), Role::Heading), r.right() - 26.0)
    } else {
        let (line, name) = crate::look::last_line(item);
        (line, name, r.right() - if signs(item).is_empty() { 14.0 } else { taken })
    };
    if name > 0.0 {
        if let Some(w) = ways.iter().find(|w| end - w.1 >= r.x + name + 14.0) {
            return at(end - w.1, line - 11.0, w);
        }
    }
    let w = ways.iter().find(|w| w.1 <= r.w - taken - 14.0).unwrap_or(&ways[ways.len() - 1]);
    if open || name == 0.0 { at((r.right() - taken - w.1).max(r.x + 14.0), r.y - 11.0, w) } else { at(r.x + 14.0, r.y - 9.0, w) }
}
fn total(out: &mut String, item: &Item, open: bool, sums: &[Sum], paint: &Paint) {
    if item.snug && item.kind == Kind::Section && !open {
        let (q, words) = total_at(item, open, sums, paint);
        return snug::total(out, item, &words, &q, sums.iter().any(|s| s.over), paint);
    }
    let ((q, words), face) = (total_at(item, open, sums, paint), paint.face_at(Font::Plain, Role::Name, false));
    let _ = write!(out, "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"22\" rx=\"11\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"/>", n(q.x), n(q.y), n(q.w), if paint.dark { "#262B3D" } else { "#FFFFFF" }, edge_of(sums, paint), if paint.drawn { 1.6 } else { 1.1 });
    let _ = write!(out, "<text x=\"{}\" y=\"{}\" {} font-size=\"{}\" fill=\"{}\">{}</text>", n(q.x + 10.0), n(q.y + 15.4), family(face.0), n(12.5 * face.1), paint.text, escape(&words));
}
/// More than fits is said in words. The edge only helps to see it.
fn edge_of<'a>(sums: &[Sum], paint: &'a Paint) -> &'a str {
    if sums.iter().any(|s| s.over) { &paint.hurts.edge } else if paint.drawn { &paint.text } else { &paint.line }
}

/// Where it says how often something is there: on the corner at the right, across from the badges. `open`: a box whose inside one sees.
pub fn times_at(item: &Item, open: bool) -> Option<(Rect, String)> {
    if item.times < 2 {
        return None;
    }
    let (r, words) = (item.rect(), format!("\u{d7}{}", item.times));
    let w = 15.0 + 7.8 * words.chars().count() as f64;
    let (x, y) = match (item.kind, item.shape) {
        (Kind::Box, Shape::Ellipse) => (r.right() - r.w * 0.13, r.y + r.h * 0.13),
        (Kind::Box, Shape::Diamond) => (r.right() - r.w * 0.22, r.y + r.h * 0.22),
        (Kind::Box, Shape::Cylinder) => (r.right() - 6.0, r.y + lid(&r)),
        // Its badges stand there.
        (Kind::Section, _) => (r.right() - 14.0 - w / 2.0 - if open || signs(item).is_empty() { 0.0 } else { 8.0 + 27.5 * signs(item).len() as f64 }, r.y),
        (Kind::Text, _) => (r.right() + 6.0 + w / 2.0, r.y + font_size(item.kind, item.size) * 0.62),
        _ => (r.right() - 6.0 - w * 0.3, r.y),
    };
    Some((Rect::new(x - w / 2.0, y - 11.0, w, 22.0), words))
}
fn often(out: &mut String, item: &Item, open: bool, paint: &Paint) {
    let Some((r, words)) = times_at(item, open) else { return };
    let (back, face) = (if paint.dark { "#262B3D" } else { "#FFFFFF" }, paint.face_at(Font::Plain, Role::Name, false));
    let _ = write!(out, "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"22\" rx=\"11\" fill=\"{back}\" stroke=\"{}\" stroke-width=\"{}\"/>", n(r.x), n(r.y), n(r.w), if paint.drawn { &paint.text } else { &paint.line }, if paint.drawn { 1.6 } else { 1.1 });
    let _ = write!(out, "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" {} font-size=\"{}\" fill=\"{}\">{words}</text>", n(r.cx()), n(r.y + 15.6), family(face.0), n(13.0 * face.1), paint.text);
}

fn thing(out: &mut String, item: &Item, board: &Board, paint: &Paint, files: &Path) {
    let r = item.rect();
    let inner = board.inner.get(&item.id);
    if inner.is_some() && item.style != Style::Bare && item.kind != Kind::Text {
        more_behind(out, item, &r, paint);
    }
    let seen = item.opacity * if item.maybe { 0.62 } else if item.done == Some(true) { 0.6 } else { 1.0 };
    let _ = write!(out, "<g{}>", if seen < 1.0 { format!(" opacity=\"{}\"", n(seen)) } else { String::new() });
    let words_in = if item.color == "ink" { paint.text.clone() } else { paint.words(&item.color) };
    match item.kind {
        Kind::Pen if item.is_plain() => plainly(out, item, &r, paint),
        Kind::Box | Kind::Note if item.is_plain() && !layers::is(item) => {
            plainly(out, item, &r, paint);
            // Words on a colour of somebody's own are light or dark, whichever can be read.
            let ink = if item.color != "ink" { own_color(&item.color, true, paint) } else if item.fill.starts_with('#') { crate::paint::ink_on(&item.fill[..7]).into() } else if matches!(item.fill.as_str(), "" | "none" | "ink") { paint.text.clone() } else { paint.full_text().into() };
            words(out, item, &r, Inks { first: &ink, second: &ink, plate: false, strong: &ink }, paint);
        }
        Kind::Section if item.snug && !board.walls.contains(&item.id) => snug::section(out, item, &r, paint),
        Kind::Section => {
            let f = &paint.section;
            let later = item.state == Some(Status::Later);
            let own = free::Pen::of(&item.line);
            let color = if let Some(p) = &own { own_color(&p.color, true, paint) } else if item.line == "none" { "none".into() } else if item.color == "ink" { f.edge.clone() } else { format!("{}{}", &paint.tone(&item.color)[..7], if paint.drawn { "" } else { "A6" }) };
            let width = own.as_ref().map_or(f.width, |p| p.width);
            let dash = if item.style == Style::Dashed || later || own.is_some_and(|p| !p.dash.is_empty()) { " stroke-dasharray=\"6 5\"" } else { "" };
            if item.style != Style::Bare {
                let d = if paint.drawn {
                    through(&by_hand(&corners(item.kind, item.shape, &r, paint), true, seed(&item.id), 1.2), true)
                } else {
                    outline(item.kind, item.shape, &r, width / 2.0, paint)
                };
                let fill = if !item.fill.is_empty() { own_color(&item.fill, false, paint) } else if f.fill.is_empty() { "none".into() } else { f.fill.clone() };
                let _ = write!(out, "<path d=\"{d}\" fill=\"{fill}\" stroke=\"{color}\" stroke-width=\"{width}\"{dash}/>");
            }
            if board.walls.contains(&item.id) {
                // A box that stands open has its name inside, at the top left.
                let name = Item { text: item.text.split('\n').next().unwrap_or("").into(), size: Size::M, ..item.clone() };
                let color = if item.color == "ink" { &paint.text } else { &words_in };
                if let Some(row) = rich::rows(&name, r.w - 52.0).first() {
                    write_row(out, &name, row, (r.x + 26.0, r.y + 13.0, r.w - 52.0), false, Inks { first: color, second: color, plate: true, strong: color }, paint);
                }
                out.push_str("</g>");
                often(out, item, true, paint);
                if let Some(s) = board.sums.get(&item.id) {
                    total(out, item, true, s, paint);
                }
                return;
            }
            let size = font_size(item.kind, item.size);
            let color = if item.color == "ink" { paint.text.clone() } else { words_in };
            for row in rich::rows(item, (r.w - 8.0).max(60.0)) {
                write_row(out, item, &row, (r.x + 4.0, r.y - over(item) + row.y, r.w.max(60.0 + size)), false, Inks { first: &color, second: &color, plate: true, strong: &color }, paint);
            }
        }
        Kind::Box if item.snug && item.shape == Shape::Frame => snug::frame(out, item, &r, paint),
        Kind::Box | Kind::Note => {
            let b = paint.body(item);
            if item.style != Style::Bare {
                // Corners as round as somebody wants them.
                let cut = paint.bent(item);
                // A note is no leaf of paper here.
                let kind = if crate::snug::is_row(item) { Kind::Box } else { item.kind };
                if layers::is(item) { layers::draw(out, item, &r, &b, paint) } else { body(out, (kind, item.shape), &r, &b, &item.id, cut.as_ref().unwrap_or(paint)) }
            }
            if crate::snug::is_row(item) {
                snug::row(out, item, &r, &b, paint);
            } else if layers::is(item) {
                // Its words stand below it, on the ground.
                words(out, item, &r, Inks { first: &paint.text, second: &paint.second, plate: true, strong: &paint.text }, paint);
            } else {
            words(out, item, &r, Inks { first: &b.text, second: &b.second, plate: item.style != Style::Fill, strong: &b.text }, paint);
            }
        }
        Kind::Table if crate::compact::is_card(board, item) => {
            snug::card(out, item, paint);
            if crate::chart::is(item) { chart::chart(out, item, &r, paint) } else { table(out, item, &r, paint) }
        }
        Kind::Table if crate::chart::is(item) => chart::chart(out, item, &r, paint),
        Kind::Table => table(out, item, &r, paint),
        Kind::Text if item.is_literal() => {
            let ink = own_color(&item.color, true, paint);
            if !item.line.is_empty() {
                // A line around the letters lies under them.
                let mut under = String::new();
                words(&mut under, item, &r, Inks { first: &ink, second: &ink, plate: false, strong: &ink }, paint);
                out.push_str(&under.replace("<text ", &format!("<text{} stroke-linejoin=\"round\" ", pen_marks(&item.line, paint).replace(" stroke-linecap=\"round\" stroke-linejoin=\"round\"", ""))));
            }
            words(out, item, &r, Inks { first: &ink, second: &ink, plate: false, strong: &ink }, paint);
        }
        Kind::Text if item.snug && !item.exact => snug::text(out, item, &r, paint),
        Kind::Text => words(out, item, &r, Inks { first: &words_in, second: &paint.second, plate: true, strong: &words_in }, paint),
        Kind::Pen => {
            let _ = write!(
                out,
                "<path d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>",
                pen_path(item), if item.color == "ink" { paint.text.clone() } else { paint.stroke(&item.color) }, pen_width(item.size)
            );
        }
        Kind::Image => {
            let (x, y, w, h) = (n(r.x), n(r.y), n(r.w), n(r.h));
            match crate::files::picture(files, &item.src, (r.w * 3.0) as f32) {
                Some(bytes) if !item.src.is_empty() => {
                    let data = base64::engine::general_purpose::STANDARD.encode(bytes);
                    let kind = crate::web::picture_type(&item.src).unwrap_or("image/png");
                    let _ = write!(out, "<image x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" preserveAspectRatio=\"none\" href=\"data:{kind};base64,{data}\"/>");
                }
                _ => {
                    let _ = write!(out, "<rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" rx=\"6\" fill=\"none\" stroke=\"{}\" stroke-dasharray=\"6 5\"/>", paint.line);
                }
            }
        }
        Kind::Arrow | Kind::Legend | Kind::Drawing => {}
    }
    out.push_str("</g>");
    if let Some(&n) = inner {
        door(out, item, &r, n, board.shares.get(&item.id), board.sums.get(&item.id), paint);
    } else if let Some(s) = board.sums.get(&item.id) {
        total(out, item, false, s, paint);
    }
    often(out, item, false, paint);
    let (x, y) = badge_at(item);
    let size = if item.kind == Kind::Text { 26.0 } else { 32.0 };
    // Several stand beside each other, those of a section to the left of the corner.
    let step = if item.kind == Kind::Section { -0.86 } else { 0.86 } * size;
    // In a row they stand in its disc.
    let inside = crate::snug::is_row(item) || item.snug && item.shape == Shape::Frame;
    for (k, sign) in signs(item).iter().filter(|_| !inside).enumerate() {
        badge(out, sign, x + k as f64 * step, y, size, &paint.badge(item), paint);
    }
}

/// One of the icons, `size` wide around a spot.
fn icon_path(out: &mut String, d: &str, x: f64, y: f64, size: f64, color: &str) {
    let k = size / 24.0;
    let _ = write!(
        out,
        "<path transform=\"translate({} {}) scale({k})\" d=\"{d}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>",
        n(x - size / 2.0), n(y - size / 2.0)
    );
}
/// What the looks of things on this board mean. Only what is used, and only when there is something to explain.
pub struct Legend {
    /// The left end, and the middle of the line.
    pub at: Point,
    /// A state, `hurts` or a colour, and what it means.
    pub list: Vec<(String, String)>,
}
/// Every heading explains what stands under it. On a board without headings one legend stands above everything.
pub fn legends(board: &Board) -> Vec<Legend> {
    let named: Vec<(String, String)> = board.legend().map_or(vec![], |l| l.text.split('\n').filter_map(|l| l.split_once(": ")).map(|(c, t)| (c.into(), t.into())).collect());
    let mut heads: Vec<&Item> = board.solids().filter(|i| i.kind == Kind::Text && matches!(i.size, Size::L | Size::Xl) && !board.pieces.contains_key(&i.id)).collect();
    heads.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
    // A thing belongs to the lowest heading above it, and of several beside each other to the last one that begins before it.
    let head_of = |i: &Item| heads.iter().filter(|h| h.y <= i.y && h.x <= i.x + i.w / 2.0).max_by(|a, b| if (a.y - b.y).abs() < 30.0 { a.x.total_cmp(&b.x) } else { a.y.total_cmp(&b.y) }).map(|h| h.id.as_str());
    let mut groups: Vec<(Option<&str>, Vec<&Item>)> = std::iter::once(None).chain(heads.iter().map(|h| Some(h.id.as_str()))).map(|h| (h, vec![])).collect();
    for i in board.items.values().filter(|i| i.kind != Kind::Legend && !board.pieces.contains_key(&i.id)) {
        let h = head_of(i);
        groups.iter_mut().find(|g| g.0 == h).unwrap().1.push(i);
    }
    let first = heads.first().map(|h| h.id.as_str());
    let mut out: Vec<Legend> = vec![];
    let mut told: BTreeSet<String> = BTreeSet::new();
    for (head, items) in groups {
        let words = |key: &str, usual: &str| named.iter().find(|(c, _)| c == key).map_or(usual.to_string(), |(_, t)| t.clone());
        let mut list: Vec<(String, String)> = Status::ALL.iter().filter(|s| items.iter().any(|i| i.state.is_some_and(|t| t.word() == **s))).map(|s| (s.to_string(), words(s, &look().states[*s]))).collect();
        list.extend(named.iter().filter(|(c, _)| !look().states.contains_key(c) && items.iter().any(|i| i.color == *c)).cloned());
        if !list.is_empty() && items.iter().any(|i| i.meaning == Some(Meaning::Pain) && i.done != Some(true)) {
            list.push(("hurts".into(), words("hurts", &look().hurts)));
        }
        // Once is enough.
        list.retain(|(what, _)| told.insert(what.clone()));
        if list.is_empty() {
            continue;
        }
        let wide: f64 = list.iter().map(|(_, t)| 49.0 + look::text_width(t, 14.5, Role::Words)).sum();
        let at = match head.or(first).and_then(|h| board.get(h)) {
            Some(h) => {
                let own = Item { w: h.w, ..h.clone() };
                let (x, y) = (h.x + rich::natural(&own).min(h.w) + 28.0, h.y + h.h / 2.0 + 1.0);
                let room = Rect::new(x, y - 12.0, wide, 24.0);
                if board.solids().any(|i| i.id != h.id && i.kind != Kind::Section && i.rect().touches(&room)) { (h.x + 2.0, h.y - 20.0) } else { (x, y) }
            }
            None => {
                let Some(all) = Rect::around(&board.solids().map(look::outer).collect::<Vec<_>>()) else { continue };
                (all.x + 4.0, all.y - 34.0)
            }
        };
        out.push(Legend { at, list });
    }
    out
}
/// A small square that shows how a state or a colour looks.
fn chip(out: &mut String, what: &str, x: f64, y: f64, paint: &Paint) {
    let (fill, edge, shadow) = paint.chip(what);
    if !shadow.is_empty() {
        let _ = write!(out, "<rect x=\"{}\" y=\"{}\" width=\"13\" height=\"13\" rx=\"4\" fill=\"{shadow}\" filter=\"url(#dot-8)\"/>", n(x + 2.0), n(y - 3.5));
    }
    let line = if edge.is_empty() { String::new() } else { format!(" stroke=\"{edge}\" stroke-width=\"1.5\"{}", if matches!(what, "later" | "partly") { " stroke-dasharray=\"4 3\"" } else { "" }) };
    let i = if edge.is_empty() { 0.0 } else { 0.75 };
    let _ = write!(out, "<rect x=\"{}\" y=\"{}\" width=\"{w}\" height=\"{w}\" rx=\"{}\" fill=\"{}\"{line}/>", n(x + i), n(y - 8.5 + i), n(5.0 - i), if fill.is_empty() { "none" } else { &fill }, w = n(17.0 - 2.0 * i));
}
fn write_legend(out: &mut String, l: &Legend, paint: &Paint) {
    let mut x = l.at.0;
    for (what, words) in &l.list {
        chip(out, what, x, l.at.1, paint);
        x += 25.0 + small(out, words, x + 25.0, l.at.1, 14.5, Role::Words, &paint.text, paint) + 24.0;
    }
}

pub fn pen_width(size: Size) -> f64 {
    match size {
        Size::S => 2.0,
        Size::M => 3.5,
        Size::L => 7.0,
        Size::Xl => 13.0,
    }
}

pub fn pen_path(item: &Item) -> String {
    let p = &item.points;
    let most = |k: usize| p.iter().skip(k).step_by(2).copied().fold(1.0, f64::max);
    let (sx, sy) = (item.w / most(0), item.h / most(1));
    let at = |i: usize| (item.x + p[i * 2] * sx, item.y + p[i * 2 + 1] * sy);
    let count = p.len() / 2;
    if count == 0 {
        return "M0 0".into();
    }
    let mut d = format!("M{} {}", n(at(0).0), n(at(0).1));
    for i in 1..count.saturating_sub(1) {
        let (a, b) = (at(i), at(i + 1));
        let _ = write!(d, "Q{} {} {} {}", n(a.0), n(a.1), n((a.0 + b.0) / 2.0), n((a.1 + b.1) / 2.0));
    }
    let e = at(count - 1);
    let _ = write!(d, "L{} {}", n(e.0), n(e.1));
    d
}

/// How round the corner at a point of a way is. A head has a straight line before it that is as long as the head itself.
pub fn corner(p: &[Point], k: usize, heads: Heads, most: f64) -> f64 {
    let long = |a: Point, b: Point| (a.0 - b.0).hypot(a.1 - b.1);
    let (la, lc) = (long(p[k - 1], p[k]), long(p[k], p[k + 1]));
    let r = most.min(la / 2.0).min(lc / 2.0);
    let r = if heads != Heads::None && k == p.len() - 2 { r.min(lc - HEAD) } else { r };
    if heads == Heads::Both && k == 1 { r.min(la - HEAD).max(0.0) } else { r.max(0.0) }
}
const HEAD: f64 = 12.0;

/// `line` is the same way, without what lies under its heads.
fn track(points: &[Point], line: &[Point], heads: Heads) -> String {
    let mut d = format!("M{} {}", n(line[0].0), n(line[0].1));
    for i in 1..points.len() - 1 {
        let (a, b, c) = (points[i - 1], points[i], points[i + 1]);
        let (la, lc) = ((a.0 - b.0).hypot(a.1 - b.1), (c.0 - b.0).hypot(c.1 - b.1));
        let r = corner(points, i, heads, 14.0);
        let to = |p: Point, l: f64| (b.0 + (p.0 - b.0) * r / l.max(0.01), b.1 + (p.1 - b.1) * r / l.max(0.01));
        let (p, q) = (to(a, la), to(c, lc));
        let _ = write!(d, "L{} {}Q{} {} {} {}", n(p.0), n(p.1), n(b.0), n(b.1), n(q.0), n(q.1));
    }
    let e = line[line.len() - 1];
    let _ = write!(d, "L{} {}", n(e.0), n(e.1));
    d
}

/// The point `by` before the last one. A line stops inside its head, so its square end does not show at the tip.
fn short_of(a: Point, b: Point, by: f64) -> Point {
    let l = (a.0 - b.0).hypot(a.1 - b.1).max(0.01);
    let back = by.min(l / 2.0);
    (b.0 + (a.0 - b.0) * back / l, b.1 + (a.1 - b.1) * back / l)
}

fn head(out: &mut String, a: Point, b: Point, color: &str, paint: &Paint) {
    let turn = (b.1 - a.1).atan2(b.0 - a.0).to_degrees();
    let shape = if paint.drawn { format!("d=\"M-11.5 -7L0 0L-11 7\" fill=\"none\" stroke=\"{color}\" stroke-width=\"{}\" stroke-linecap=\"round\"", paint.arrow) } else { format!("d=\"M0 0L-11.5 -6.2V6.2z\" fill=\"{color}\" stroke=\"{color}\" stroke-width=\"0.8\"") };
    let _ = write!(out, "<path transform=\"translate({} {}) rotate({})\" {shape} stroke-linejoin=\"round\"/>", n(b.0), n(b.1), n(turn));
}
/// The same way with its corners cut, for a line by hand.
fn eased(p: &[Point], line: &[Point], heads: Heads) -> Vec<Point> {
    let mut out = vec![line[0]];
    for (k, w) in p.windows(3).enumerate() {
        let (a, b, c) = (w[0], w[1], w[2]);
        let r = corner(p, k + 1, heads, 12.0);
        let toward = |q: Point, by: f64| {
            let l = (q.0 - b.0).hypot(q.1 - b.1).max(0.01);
            (b.0 + (q.0 - b.0) * by / l, b.1 + (q.1 - b.1) * by / l)
        };
        let (s, e) = (toward(a, r), toward(c, r));
        out.extend([s, ((s.0 + e.0 + 2.0 * b.0) / 4.0, (s.1 + e.1 + 2.0 * b.1) / 4.0), e]);
    }
    out.push(line[line.len() - 1]);
    out
}

/// A way in the pieces one sees, between the names of sections it goes on behind.
fn split(pts: &[Point], line: &[Point], pauses: &[(usize, f64, f64)]) -> Vec<(Vec<Point>, Vec<Point>)> {
    let (mut out, mut from) = (vec![], 0);
    let mut start: Option<Point> = None;
    let piece = |p: &[Point], start: Option<Point>, from: usize, to: usize, end: Option<Point>| start.into_iter().chain(p[from..to].iter().copied()).chain(end).collect::<Vec<Point>>();
    for (k, a, b) in pauses {
        let end = Some((pts[*k].0, *a));
        out.push((piece(pts, start, from, k + 1, end), piece(line, start, from, k + 1, end)));
        (start, from) = (Some((pts[*k].0, *b)), k + 1);
    }
    out.push((piece(pts, start, from, pts.len(), None), piece(line, start, from, pts.len(), None)));
    out
}

/// `late` is what comes on top of all lines: the words of arrows on a compact board.
fn arrow(out: &mut String, late: &mut String, item: &Item, route: &Route, paint: &Paint) {
    let color = paint.stroke(&item.color);
    let pts = &route.points;
    let last = pts.len() - 1;
    // A line that joins nothing divides the board.
    let rule = item.from.is_none() && item.to.is_none() && item.heads == Heads::None && item.color == "ink" && item.style == Style::Fill;
    let mut line = pts.clone();
    let inside = if paint.drawn { 0.5 } else { 7.0 };
    if item.heads != Heads::None {
        line[last] = short_of(pts[last - 1], pts[last], inside);
    }
    if item.heads == Heads::Both {
        line[0] = short_of(pts[1], pts[0], inside);
    }
    let faded = if item.maybe { " opacity=\"0.62\"" } else if item.done == Some(true) { " opacity=\"0.6\"" } else { "" };
    let dash = if item.style == Style::Fill { "" } else { " stroke-dasharray=\"7 6\"" };
    let (stroke, width) = if rule { (&paint.rule, if paint.drawn { 2.0 } else { 1.0 }) } else { (&color, paint.arrow) };
    let one = |pts: &[Point], line: &[Point]| if paint.drawn { through(&by_hand(&eased(pts, line, item.heads), false, seed(&item.id), 1.1), false) } else { track(pts, line, item.heads) };
    let d: String = split(pts, &line, &route.pauses).iter().map(|(p, l)| one(p, l)).collect();
    let _ = write!(out, "<g{faded}><path d=\"{d}\" fill=\"none\" stroke=\"{stroke}\" stroke-width=\"{width}\"{dash}/>");
    if item.heads != Heads::None {
        head(out, pts[last - 1], pts[last], &color, paint);
    }
    if item.heads == Heads::Both {
        head(out, pts[1], pts[0], &color, paint);
    }
    if item.snug && !item.text.trim().is_empty() {
        let _ = write!(late, "<g{faded}>");
        snug::label(late, item, route.label, paint);
        late.push_str("</g>");
    } else if let Some(look::Label { lines, size, w, h }) = look::label(item) {
        let (x, y) = route.label;
        let _ = write!(out, "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"8\" fill=\"{}\"/>", n(x - w / 2.0), n(y - h / 2.0), n(w), n(h), paint.patch);
        let lh = size * look().line_height;
        let (f, scale) = paint.face(Font::Plain, Role::Label, false);
        for (i, line) in lines.iter().enumerate() {
            let wide = line.chars().map(|c| f.letter(c)).sum::<f64>() * size * scale;
            small(out, line, x - wide / 2.0, y - h / 2.0 + 2.0 + lh * (i as f64 + 0.5), size, Role::Label, if item.color == "ink" { &paint.label } else { &color }, paint);
        }
        for sign in signs(item) {
            badge(out, sign, x - w / 2.0 - 9.0, y, 24.0, &paint.badge(item), paint);
        }
    }
    out.push_str("</g>");
}

#[derive(Clone)]
pub struct Picture {
    pub svg: String,
    pub area: Rect,
    /// Nothing shows through anywhere.
    pub solid: bool,
    /// How its ground falls off, if it is not of one colour.
    soft: Option<ground::Soft>,
}

/// The ground: one colour or a soft fall of light, clouds, dots, the grain of paper.
fn ground(out: &mut String, area: &Rect, words: &[Rect], paint: &Paint, grained: bool) {
    let (x, y, w, h) = (n(area.x - 1.0), n(area.y - 1.0), n(area.w + 2.0), n(area.h + 2.0));
    let soft = !paint.fade.is_empty() || !paint.clouds.is_empty();
    if soft {
        out.push_str(ground::FROM);
    }
    let mut fill = |color: &str| {
        let _ = write!(out, "<rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" fill=\"{color}\"/>");
    };
    if let [a, b, c] = &paint.fade[..] {
        fill("url(#fade)");
        let _ = write!(out, "<linearGradient id=\"fade\" x2=\"0\" y2=\"1\"><stop stop-color=\"{a}\"/><stop offset=\"0.8\" stop-color=\"{b}\"/><stop offset=\"1\" stop-color=\"{c}\"/></linearGradient>");
    } else {
        fill(&paint.board);
    }
    for (k, (cx, cy, rx, ry, reach, color)) in paint.clouds.iter().enumerate() {
        let _ = write!(
            out,
            "<radialGradient id=\"cloud-{k}\" cx=\"0\" cy=\"0\" r=\"1\" gradientTransform=\"translate({cx} {cy}) scale({rx} {ry})\"><stop stop-color=\"{color}\"/><stop offset=\"{reach}\" stop-color=\"{color}\" stop-opacity=\"0\"/></radialGradient>\
             <rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" fill=\"url(#cloud-{k})\"/>"
        );
    }
    if soft {
        out.push_str(ground::TO);
    }
    if paint.dots.is_empty() {
        return;
    }
    // None behind words that stand on the ground itself.
    let holes: String = words.iter().map(|r| format!("M{} {}h{}v{}h-{}z", n(r.x), n(r.y), n(r.w), n(r.h), n(r.w))).collect();
    // Dots 24 apart, every fourth a little stronger. On a very wide picture they stand further apart, or they would be a grey veil.
    let step = 24.0 * 2f64.powf((area.w / 2800.0).max(1.0).log2().ceil());
    let mut d = String::new();
    (0..4).for_each(|i| (0..4).for_each(|j| {
        let _ = write!(d, "M{} {}h1.5v1.5h-1.5z", n(i as f64 * step + step / 2.0 - 0.75), n(j as f64 * step + step / 2.0 - 0.75));
    }));
    let _ = write!(
        out,
        "<pattern id=\"dots\" x=\"{4}\" y=\"{4}\" width=\"{5}\" height=\"{5}\" patternUnits=\"userSpaceOnUse\"><path d=\"{d}\" fill=\"{0}\"/><path d=\"M{6} {6}h1.8v1.8h-1.8z\" fill=\"{0}\"/></pattern><path d=\"M{x} {y}h{1}v{2}h-{1}z{3}\" fill-rule=\"evenodd\" fill=\"url(#dots)\"/>",
        paint.dots, w, h, holes, n(-step / 2.0), n(step * 4.0), n(step / 2.0 - 0.9)
    );
    if paint.grain && grained {
        let _ = write!(
            out,
            "<pattern id=\"grain\" width=\"128\" height=\"128\" patternUnits=\"userSpaceOnUse\"><image width=\"128\" height=\"128\" href=\"{}\"/></pattern><rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" fill=\"url(#grain)\"/>",
            grain()
        );
    }
}
/// A small piece of paper, a little uneven.
fn grain() -> &'static str {
    static GRAIN: LazyLock<String> = LazyLock::new(|| {
        let mut map = tiny_skia::Pixmap::new(128, 128).unwrap();
        let mut n = 7u32;
        for p in map.pixels_mut() {
            n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let a = (n >> 24) as f32 / 255.0 * 0.075;
            *p = tiny_skia::ColorU8::from_rgba(115, 92, 56, (a * 255.0) as u8).premultiply();
        }
        format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(map.encode_png().unwrap()))
    });
    &GRAIN
}

/// A colour an item says itself: White's own ones follow the look, all others are as given.
pub fn own_color(color: &str, line: bool, paint: &Paint) -> String {
    if matches!(color, "" | "none") { "none".into() } else { paint.own(color, line) }
}
fn seen_through(color: &str, name: &str) -> String {
    // Not every program that shows an SVG reads a colour with a fourth part.
    match color.len() {
        9 => format!("{name}=\"{}\" {name}-opacity=\"{}\"", &color[..7], n(u8::from_str_radix(&color[7..], 16).unwrap_or(255) as f64 / 255.0)),
        _ => format!("{name}=\"{color}\""),
    }
}
fn pen_marks(line: &str, paint: &Paint) -> String {
    let Some(p) = free::Pen::of(line) else { return String::new() };
    let dash = if p.dash.is_empty() { String::new() } else { format!(" stroke-dasharray=\"{}\"", p.dash.iter().map(|d| n(*d)).collect::<Vec<_>>().join(" ")) };
    format!(" {} stroke-width=\"{}\"{dash}{}", seen_through(&own_color(&p.color, true, paint), "stroke"), n(p.width), if p.round { " stroke-linecap=\"round\" stroke-linejoin=\"round\"" } else { "" })
}
/// Painted as it says itself: no shadow, no line by hand, nothing of the look but the colours that belong to it.
fn plainly(out: &mut String, item: &Item, r: &Rect, paint: &Paint) {
    let fill = seen_through(&own_color(&item.fill, false, paint), "fill");
    let pen = pen_marks(&item.line, paint);
    if item.kind == Kind::Pen {
        let all = free::on_board(item);
        let _ = write!(out, "<path d=\"{}\" {fill}{pen}/>", free::path_words(&all, true));
        for (tip, wide) in heads_of(item, &all) {
            let color = free::Pen::of(&item.line).map_or("none".into(), |p| own_color(&p.color, true, paint));
            let _ = wide;
            let _ = write!(out, "<path d=\"M{} {}L{} {}L{} {}Z\" {}/>", n(tip[0].0), n(tip[0].1), n(tip[1].0), n(tip[1].1), n(tip[2].0), n(tip[2].1), seen_through(&color, "fill"));
        }
        return;
    }
    let d = match (item.shape, item.round) {
        (Shape::Rounded | Shape::Rectangle, round) if item.kind == Kind::Box => {
            let c = round.unwrap_or(if item.shape == Shape::Rectangle { 0.0 } else { radius(item.kind, item.shape, r.h, paint) }).min(r.w / 2.0).min(r.h / 2.0);
            let _ = write!(out, "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"{} {fill}{pen}/>", n(r.x), n(r.y), n(r.w), n(r.h), if c > 0.0 { format!(" rx=\"{}\"", n(c)) } else { String::new() });
            return;
        }
        _ => outline(item.kind, item.shape, r, 0.0, paint),
    };
    let _ = write!(out, "<path d=\"{d}\" {fill}{pen}/>");
}
/// The heads at the ends of a path: three points each, and how wide.
pub fn heads_of(item: &Item, all: &[free::Seg]) -> Vec<([Point; 3], f64)> {
    let Some(pen) = free::Pen::of(&item.line).filter(|_| item.heads != Heads::None) else { return vec![] };
    let mut p: Vec<Point> = vec![];
    for s in all {
        match *s {
            free::Seg::M(x, y) | free::Seg::L(x, y) => p.push((x, y)),
            free::Seg::C(a, b, c, d, x, y) => p.extend([(a, b), (c, d), (x, y)]),
            free::Seg::Z => {}
        }
    }
    let far = |a: Point, b: Point| (a.0 - b.0).hypot(a.1 - b.1) > 0.5;
    let long = 8.0 + pen.width * 2.2;
    let one = |tip: Point, from: Option<&Point>| from.map(|f| {
        let l = (tip.0 - f.0).hypot(tip.1 - f.1);
        let (ux, uy) = ((tip.0 - f.0) / l, (tip.1 - f.1) / l);
        // The tip a little further on, so that the line does not show beside it.
        let t = (tip.0 + ux * pen.width, tip.1 + uy * pen.width);
        let (bx, by, half) = (t.0 - ux * long, t.1 - uy * long, long * 0.55);
        ([t, (bx - uy * half, by + ux * half), (bx + uy * half, by - ux * half)], long)
    });
    let mut out = vec![];
    if let Some(e) = p.last() {
        out.extend(one(*e, p.iter().rev().find(|q| far(**q, *e))));
    }
    if let Some(s) = p.first().filter(|_| item.heads == Heads::Both) {
        out.extend(one(*s, p.iter().find(|q| far(**q, *s))));
    }
    out
}

/// `area: None` means everything on the board. `fonts` puts the letters into the file, for export.
/// `files` is the folder with the board's pictures.
pub fn svg(board: &Board, area: Option<Rect>, paint: &Paint, fonts: bool, files: &Path) -> Picture {
    svg_on(board, area, paint, fonts, files, Ground::Whole)
}
/// What lies behind everything.
#[derive(Clone, Copy, PartialEq)]
pub enum Ground {
    Nothing,
    /// One colour, for a document.
    Plain,
    /// Without the grain of the paper, which nobody sees in a very large picture, and which makes it ten times heavier.
    Smooth,
    Whole,
}
/// The same, on another ground.
pub fn svg_on(board: &Board, area: Option<Rect>, paint: &Paint, fonts: bool, files: &Path, behind: Ground) -> Picture {
    let board = &*board.painted();
    let routes = routes(board);
    let explain = legends(board);
    let area = area.unwrap_or_else(|| {
        let mut all = board.bounds().unwrap_or(Rect::new(0.0, 0.0, 400.0, 240.0));
        for (id, r) in &routes {
            for p in &r.points {
                all = all.union(&Rect::new(p.0, p.1, 0.0, 0.0));
            }
            if let Some(l) = board.get(id).and_then(look::label) {
                all = all.union(&Rect::new(r.label.0 - l.w / 2.0, r.label.1 - l.h / 2.0, l.w, l.h));
            }
        }
        for l in &explain {
            let wide: f64 = l.list.iter().map(|(_, t)| 52.0 + look::text_width(t, 16.0, Role::Words)).sum();
            all = all.union(&Rect::new(l.at.0, l.at.1 - 12.0, wide, 24.0));
        }
        all.grow(40.0)
    });
    let mut out = String::new();
    let mut free: Vec<Rect> = board.solids().filter(|i| matches!(i.kind, Kind::Text | Kind::Table) && !board.pieces.contains_key(&i.id)).map(|i| i.rect().grow(3.0)).collect();
    free.extend(board.solids().filter(|i| i.kind == Kind::Section && !i.text.is_empty()).map(|i| look::title(i).grow(3.0)));
    // Two holes that overlap would cancel each other out.
    let mut apart: Vec<Rect> = vec![];
    free.into_iter().for_each(|r| if !apart.iter().any(|o| o.touches(&r)) { apart.push(r) });
    if behind == Ground::Plain {
        let _ = write!(out, "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\"/>", n(area.x), n(area.y), n(area.w), n(area.h), paint.board);
    } else if behind != Ground::Nothing {
        ground(&mut out, &area, &apart, paint, behind == Ground::Whole);
    }
    let near = area.grow(60.0);
    let mut sections: Vec<&Item> = board.solids().filter(|i| i.kind == Kind::Section && i.rect().touches(&near)).collect();
    sections.sort_by(|a, b| (b.w * b.h).total_cmp(&(a.w * a.h)).then_with(|| a.id.cmp(&b.id)));
    for s in sections {
        thing(&mut out, s, board, paint, files);
    }
    let mut late = String::new();
    for i in board.in_order() {
        match i.kind {
            Kind::Section | Kind::Legend => {}
            Kind::Arrow => {
                if let Some(r) = routes.get(&i.id) {
                    arrow(&mut out, &mut late, i, r, paint);
                }
            }
            _ if i.rect().touches(&near) => thing(&mut out, i, board, paint, files),
            _ => {}
        }
    }
    out.push_str(&late);
    explain.iter().for_each(|l| write_legend(&mut out, l, paint));
    // What the drawing turned out to need: how soft its shadows are, and its letters.
    let mut top = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{0}\" height=\"{1}\" viewBox=\"{2} {3} {0} {1}\">", n(area.w), n(area.h), n(area.x), n(area.y));
    for (kind, room) in [("soft", "x=\"-0.4\" y=\"-1.5\" width=\"1.8\" height=\"4\""), ("dot", "x=\"-1.5\" y=\"-1.5\" width=\"4\" height=\"4\"")] {
        let used: BTreeSet<&str> = out.split(&format!("url(#{kind}-")).skip(1).filter_map(|p| p.split(')').next()).collect();
        for s in used {
            let _ = write!(top, "<filter id=\"{kind}-{s}\" {room}><feGaussianBlur stdDeviation=\"{}\"/></filter>", s.parse::<f64>().unwrap_or(8.0) / 2.0);
        }
    }
    if fonts {
        top.push_str("<style>");
        for (name, data) in FONTS {
            let f = look::face(name);
            if out.contains(&family(f)) {
                let (kind, weight) = name.split_once('-').unwrap();
                let _ = write!(top, "@font-face{{font-family:'White {}{}';font-weight:{weight};src:url(data:font/ttf;base64,{})}}", kind[..1].to_uppercase(), &kind[1..], base64::engine::general_purpose::STANDARD.encode(data));
            }
        }
        top.push_str("</style>");
    }
    out.insert_str(0, &top);
    out.push_str("</svg>");
    Picture { svg: out, area, solid: behind != Ground::Nothing, soft: if matches!(behind, Ground::Nothing | Ground::Plain) { None } else { ground::Soft::of(paint) } }
}

fn fonts() -> &'static FontdbResolver {
    static LETTERS: LazyLock<FontdbResolver> = LazyLock::new(|| {
        FontdbResolver::new(|| {
            let mut db = fontdb::Database::new();
            FONTS.iter().for_each(|f| db.load_font_data(f.1.to_vec()));
            // The computer's own fonts are only for letters ours does not have, such as Chinese or emoji.
            db.load_system_fonts();
            // One of the Mac says it knows every letter and draws them all as question marks.
            let blind: Vec<fontdb::ID> = db.faces().filter(|f| f.post_script_name.contains("LastResort")).map(|f| f.id).collect();
            blind.into_iter().for_each(|f| db.remove_face(f));
            db.set_sans_serif_family("White Glass");
            db
        })
    });
    &LETTERS
}

/// The drawing as the library reads it, with our letters.
pub fn tree_of(picture: &Picture) -> Result<usvg::Tree, String> {
    tree(&picture.svg)
}
pub fn tree(svg: &str) -> Result<usvg::Tree, String> {
    let options = usvg::Options { font_family: "White Glass".into(), ..Default::default() };
    // A picture may name others. Those in it are fine, those elsewhere on this computer are nobody's business.
    let image_href = usvg::ImageHrefResolver { resolve_string: Box::new(|_, _, _| None), ..Default::default() };
    let resolvers = usvg::Resolvers { font: fonts(), image_href };
    usvg::Tree::from_str(svg, &options, &resolvers).map_err(|e| e.to_string())
}

/// A chart that ECharts draws, without its name, and with its letters as outlines: a picture on a page has no fonts of ours.
pub fn outlined(item: &Item, paint: &Paint) -> Result<String, String> {
    let made = crate::echarts::svg(item, paint);
    let body = made.as_ref().as_ref().map_err(Clone::clone)?;
    let svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"{0}\" height=\"{1}\" viewBox=\"0 0 {0} {1}\">{body}</svg>", n(item.w), n(item.h));
    Ok(tree(&svg)?.to_string(&usvg::WriteOptions::default()))
}

/// So many rows of points are drawn at once.
const STRIP: u32 = 512;
/// Draws the picture `scale` times its size, but never more than `most` points on a side. In strips, each on a core of
/// its own: a large one would need more memory than some computers have.
pub fn png(picture: &Picture, scale: f64, most: f64) -> Result<Vec<u8>, String> {
    // The soft ground is not drawn but worked out, behind all the rest.
    let bare = picture.soft.as_ref().and_then(|soft| Some((soft, format!("{}{}", picture.svg.split_once(ground::FROM)?.0, picture.svg.split_once(ground::TO)?.1))));
    let tree = tree(bare.as_ref().map_or(&picture.svg, |b| &b.1))?;
    let scale = scale.min(most / picture.area.w.max(picture.area.h).max(1.0));
    let side = |v: f64| ((v * scale).round() as u32).max(1);
    let (w, h) = (side(picture.area.w), side(picture.area.h));
    let strip = |k: u32| -> Result<Vec<u8>, String> {
        let mut map = tiny_skia::Pixmap::new(w, STRIP.min(h - k * STRIP)).ok_or("the picture is too big")?;
        resvg::render(&tree, tiny_skia::Transform::from_translate(0.0, -((k * STRIP) as f32)).pre_scale(scale as f32, scale as f32), &mut map.as_mut());
        if let Some((soft, _)) = &bare {
            return Ok(soft.behind(map.data(), k * STRIP, (w, h)));
        }
        if picture.solid {
            return Ok(map.data().chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect());
        }
        Ok(map.pixels().iter().flat_map(|p| { let c = p.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect())
    };
    let mut out = vec![];
    let mut head = png::Encoder::new(&mut out, w, h);
    head.set_color(if picture.solid { png::ColorType::Rgb } else { png::ColorType::Rgba });
    head.set_depth(png::BitDepth::Eight);
    // For very large ones time matters more than the last tenth of the size.
    head.set_compression(if bare.is_none() && w as u64 * h as u64 > 20_000_000 { png::Compression::Fast } else { png::Compression::Balanced });
    // The pattern of the ground packs best as it is. Photos do not.
    if bare.is_some() && !picture.svg.contains("<image") {
        head.set_filter(png::Filter::NoFilter);
    }
    let mut body = head.write_header().map_err(|e| e.to_string())?;
    let mut to = body.stream_writer().map_err(|e| e.to_string())?;
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get() as u32).clamp(1, 12);
    let all: Vec<u32> = (0..h.div_ceil(STRIP)).collect();
    for some in all.chunks(cores as usize) {
        let strips: Vec<Result<Vec<u8>, String>> = std::thread::scope(|s| {
            let work: Vec<_> = some.iter().map(|k| s.spawn(|| strip(*k))).collect();
            work.into_iter().map(|w| w.join().unwrap_or_else(|_| Err("the picture could not be drawn".into()))).collect()
        });
        for s in strips {
            std::io::Write::write_all(&mut to, &s?).map_err(|e| e.to_string())?;
        }
    }
    to.finish().map_err(|e| e.to_string())?;
    body.finish().map_err(|e| e.to_string())?;
    Ok(out)
}

/// The program's icon as a picture of `size` pixels.
pub fn icon(svg: &str, size: f64) -> Result<Vec<u8>, String> {
    let tree = resvg::usvg::Tree::from_str(svg, &resvg::usvg::Options::default(), &Default::default()).map_err(|e| e.to_string())?;
    let mut map = resvg::tiny_skia::Pixmap::new(size as u32, size as u32).ok_or("no room")?;
    let scale = size as f32 / tree.size().width().max(1.0);
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut map.as_mut());
    map.encode_png().map_err(|e| e.to_string())
}
