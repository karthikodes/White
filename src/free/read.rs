//! SVG as somebody else wrote it, turned into fields of items. Only what is on the lists here is read. The rest is left out and said by name.
//! Nothing of the text itself is kept: every number, colour and path is read and written anew.

use super::{Pen, Seg, colour, foot, high, letters, segments, short, tenth, through, weight, wide};
use crate::model::{Board, Fields, Font, Item, Kind, LIMIT, MAX_TEXT, Rect, Shape, check_id};
use base64::Engine;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::path::Path;
use std::str::FromStr;
use svgtypes::{Length, LengthUnit, PointsParser, TransformListParser, TransformListToken};

const LONGEST: usize = 2 << 20;
/// A picture as data may make it longer.
const LONGEST_WITH_PICTURES: usize = 24 << 20;
pub const MOST_PIECES: usize = 2000;
const DEEPEST: usize = 40;

/// What a thing gets from the groups around it.
const INHERITED: &[&str] = &[
    "fill", "stroke", "stroke-width", "stroke-dasharray", "stroke-linecap", "stroke-linejoin", "fill-opacity", "stroke-opacity",
    "font-size", "font-weight", "font-family", "text-anchor", "dominant-baseline", "color",
];
/// What it says for itself.
const OWN: &[&str] = &[
    "x", "y", "width", "height", "rx", "ry", "cx", "cy", "r", "x1", "y1", "x2", "y2", "points", "d", "dx", "dy", "opacity", "href",
    "marker-start", "marker-end", "preserveAspectRatio", "data-words",
];
/// What changes nothing that one could see here.
const QUIET: &[&str] = &[
    "id", "class", "version", "viewBox", "transform", "style", "stroke-miterlimit", "shape-rendering", "text-rendering", "image-rendering", "vector-effect", "space", "role", "lang",
    "paint-order", "pointer-events", "cursor", "overflow", "tabindex", "focusable", "alignment-baseline", "baseProfile", "enable-background", "fill-rule", "clip-rule", "target", "rel", "font", "title",
];
type Attrs = BTreeMap<String, String>;

// Turning, moving, stretching

#[derive(Clone, Copy, Debug, PartialEq)]
struct Way([f64; 6]);
impl Way {
    const STAY: Way = Way([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    fn then(self, o: [f64; 6]) -> Way {
        let m = self.0;
        Way([
            m[0] * o[0] + m[2] * o[1], m[1] * o[0] + m[3] * o[1], m[0] * o[2] + m[2] * o[3], m[1] * o[2] + m[3] * o[3],
            m[0] * o[4] + m[2] * o[5] + m[4], m[1] * o[4] + m[3] * o[5] + m[5],
        ])
    }
    fn to(self, x: f64, y: f64) -> (f64, f64) {
        let m = self.0;
        (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
    }
    /// How much larger it makes things, over all.
    fn much(self) -> f64 {
        (self.0[0] * self.0[3] - self.0[1] * self.0[2]).abs().sqrt()
    }
    /// Only moves and stretches along the axes.
    fn is_straight(self) -> bool {
        let e = self.much().max(1e-9) * 1e-6;
        self.0[1].abs() <= e && self.0[2].abs() <= e
    }
    fn read(self, words: &str) -> Option<Way> {
        let mut out = self;
        for t in TransformListParser::from(words) {
            out = match t.ok()? {
                TransformListToken::Matrix { a, b, c, d, e, f } => out.then([a, b, c, d, e, f]),
                TransformListToken::Translate { tx, ty } => out.then([1.0, 0.0, 0.0, 1.0, tx, ty]),
                TransformListToken::Scale { sx, sy } => out.then([sx, 0.0, 0.0, sy, 0.0, 0.0]),
                TransformListToken::Rotate { angle } => {
                    let (sin, cos) = angle.to_radians().sin_cos();
                    out.then([cos, sin, -sin, cos, 0.0, 0.0])
                }
                TransformListToken::SkewX { angle } => out.then([1.0, 0.0, angle.to_radians().tan(), 1.0, 0.0, 0.0]),
                TransformListToken::SkewY { angle } => out.then([1.0, angle.to_radians().tan(), 0.0, 1.0, 0.0, 0.0]),
            };
        }
        out.0.iter().all(|n| n.is_finite() && n.abs() <= LIMIT * LIMIT).then_some(out)
    }
}

/// One element, with all that counts for it.
#[derive(Clone, Default)]
pub(super) struct Raw {
    pub name: String,
    pub id: Option<String>,
    pub attrs: Attrs,
    /// The words of a text, in the pieces it was written in.
    spans: Vec<Span>,
}
#[derive(Clone, Default)]
struct Span {
    words: String,
    attrs: Attrs,
}

struct Reader<'a> {
    /// The folder with the files of the board. `None`: pictures cannot be kept.
    files: Option<&'a Path>,
    raw: Vec<(Raw, Way, f64)>,
    /// Names of what was left out.
    out: BTreeSet<String>,
    notes: Vec<String>,
    /// The first colour of each gradient.
    first: HashMap<String, String>,
    /// How large the whole is, for numbers in percent.
    size: (f64, f64),
}

/// An `&` that begins nothing, and names for letters that only HTML knows.
fn mended(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 64);
    let mut rest = text;
    while let Some(k) = rest.find('&') {
        out.push_str(&rest[..k]);
        rest = &rest[k + 1..];
        let name = rest.split_once(';').map(|n| n.0).filter(|n| !n.is_empty() && n.len() < 12 && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '#'));
        let letter = name.and_then(|n| Some(match n { "nbsp" => "\u{a0}", "middot" => "\u{b7}", "times" => "\u{d7}", "deg" => "\u{b0}", "euro" => "\u{20ac}", "hellip" => "\u{2026}", "rarr" => "\u{2192}", "larr" => "\u{2190}", "copy" => "\u{a9}", "bull" => "\u{2022}", _ => return None }));
        match (name, letter) {
            (Some(n), Some(l)) => {
                out.push_str(l);
                rest = &rest[n.len() + 1..];
            }
            (Some(n), None) if n.starts_with('#') || ["amp", "lt", "gt", "quot", "apos"].contains(&n) => out.push('&'),
            _ => out.push_str("&amp;"),
        }
    }
    out + rest
}
/// Before anything is taken apart: how deep it goes at most, and which prefixes its names have.
fn first_look(text: &str) -> Result<BTreeSet<&str>, String> {
    let (mut deep, mut names) = (0usize, BTreeSet::new());
    for part in text.split('<').skip(1) {
        if part.starts_with('/') {
            deep = deep.saturating_sub(1);
        } else if part.starts_with(|c: char| c.is_ascii_alphabetic()) {
            let tag = part.split_once('>').map_or(part, |p| p.0);
            if !tag.ends_with('/') {
                deep += 1;
            }
            if deep > DEEPEST * 3 {
                return Err(format!("it is nested deeper than {DEEPEST} levels"));
            }
            for (k, _) in tag.match_indices(':') {
                let before = &tag[..k];
                let name = &before[before.rfind(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_').map_or(0, |b| b + 1)..];
                if name.starts_with(|c: char| c.is_ascii_alphabetic()) && name.len() < 30 && !name.starts_with("xml") && names.len() < 30 {
                    names.insert(name);
                }
            }
        }
    }
    Ok(names)
}

impl Reader<'_> {
    fn read(&mut self, text: &str) -> Result<(), String> {
        let pictures = text.contains("data:image/");
        if text.len() > if pictures { LONGEST_WITH_PICTURES } else { LONGEST } {
            return Err("the drawing is too long: 2 MB of SVG at most".into());
        }
        let mut body = text.trim_start_matches('\u{feff}').trim();
        if body.starts_with("<?xml") {
            body = body.split_once("?>").map_or("", |b| b.1).trim_start();
        }
        let low: String = body.chars().take(400).collect::<String>().to_lowercase();
        if low.starts_with("<!doctype") {
            // The usual one of an SVG file says nothing. One that brings its own words along could blow up.
            let (kind, rest) = body.split_once('>').unwrap_or((body, ""));
            if kind.contains('[') {
                return Err("a document type with things of its own is not read. Leave the <!DOCTYPE> out".into());
            }
            body = rest;
        }
        let names: String = first_look(body)?.iter().map(|n| format!(" xmlns:{n}=\"urn:{n}\"")).collect();
        let whole = format!("<all{names}>{}</all>", mended(body));
        let options = roxmltree::ParsingOptions { allow_dtd: false, nodes_limit: 60_000, ..Default::default() };
        let doc = roxmltree::Document::parse_with_options(&whole, options).map_err(|e| {
            let line = e.pos().row;
            let said = whole.lines().nth(line.saturating_sub(1) as usize).unwrap_or("").trim().trim_end_matches("</all>");
            format!("this is no SVG that can be read: {e}, in `{}`", crate::change::short(if line == 1 { said.split_once('>').map_or(said, |s| s.1) } else { said }, 80))
        })?;
        for n in doc.descendants().filter(|n| matches!(n.tag_name().name(), "linearGradient" | "radialGradient")) {
            let stop = n.children().find(|c| c.tag_name().name() == "stop").and_then(|s| own(&s).0.get("stop-color").cloned());
            if let (Some(id), Some(c)) = (n.attribute("id"), stop) {
                self.first.insert(id.into(), c);
            }
        }
        self.group(&doc.root_element(), &Attrs::new(), Way::STAY, 1.0, 0)
    }

    /// The attributes of an element, those in `style` as well. What is on no list is said.
    fn attrs(&mut self, n: &roxmltree::Node) -> Attrs {
        let (all, unknown) = own(n);
        self.out.extend(unknown);
        all
    }

    fn group(&mut self, node: &roxmltree::Node, around: &Attrs, way: Way, opacity: f64, deep: usize) -> Result<(), String> {
        if deep > DEEPEST {
            return Err(format!("it is nested deeper than {DEEPEST} levels"));
        }
        for n in node.children().filter(roxmltree::Node::is_element) {
            let name = n.tag_name().name();
            match name {
                "title" | "desc" | "metadata" | "defs" | "linearGradient" | "radialGradient" | "marker" | "namedview" => continue,
                "svg" | "g" | "a" | "rect" | "circle" | "ellipse" | "line" | "polyline" | "polygon" | "path" | "text" | "image" => {}
                _ => {
                    self.out.insert(name.chars().take(30).collect());
                    continue;
                }
            }
            let own = self.attrs(&n);
            let own_way = n.attribute("transform").map(str::to_string).or_else(|| in_style(&n, "transform"));
            let Some(mut to) = own_way.map_or(Some(way), |t| way.read(&t)) else {
                self.note(format!("`{name}` was left out: its transform cannot be read"));
                continue;
            };
            let more = own.get("opacity").and_then(|o| share(o)).unwrap_or(1.0) * opacity;
            // What it hands on, or needs itself.
            let mut style = around.clone();
            style.extend(own.iter().filter(|(k, _)| INHERITED.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())));
            if matches!(name, "svg" | "g" | "a") {
                if name == "a" && n.attributes().any(|a| a.name() == "href") {
                    self.out.insert("href".into());
                }
                if name == "svg" {
                    to = self.sheet(&n, to, deep);
                }
                self.group(&n, &style, to, more, deep + 1)?;
                continue;
            }
            if self.raw.len() >= MOST_PIECES {
                return Err(format!("a drawing has {MOST_PIECES} pieces at most"));
            }
            let mut attrs = style;
            attrs.extend(own);
            let spans = if name == "text" { self.spans(&n) } else { vec![] };
            self.raw.push((Raw { name: name.into(), id: n.attribute("id").map(str::to_string), attrs, spans }, to, more));
        }
        Ok(())
    }

    /// The numbers inside a sheet may be others than those it is drawn in.
    fn sheet(&mut self, n: &roxmltree::Node, way: Way, deep: usize) -> Way {
        let number = |a: &str| n.attribute(a).and_then(|v| Length::from_str(v).ok()).filter(|l| l.unit != LengthUnit::Percent).map(|l| l.number).filter(|v| v.is_finite() && *v > 0.0 && *v < LIMIT);
        let (w, h) = (number("width"), number("height"));
        let view = n.attribute("viewBox").and_then(|v| svgtypes::ViewBox::from_str(v).ok()).filter(|v| [v.x, v.y, v.w, v.h].iter().all(|n| n.is_finite() && n.abs() < LIMIT) && v.w > 0.0 && v.h > 0.0);
        let mut to = way;
        if deep > 0 {
            // One in another lies somewhere.
            to = to.then([1.0, 0.0, 0.0, 1.0, number("x").unwrap_or(0.0), number("y").unwrap_or(0.0)]);
        }
        let Some(v) = view else {
            self.size = (w.unwrap_or(self.size.0), h.unwrap_or(self.size.1));
            return to;
        };
        self.size = (v.w, v.h);
        let k = match (w, h) { (Some(w), Some(h)) => (w / v.w).min(h / v.h), (Some(w), None) => w / v.w, (None, Some(h)) => h / v.h, _ => 1.0 };
        let (dx, dy) = (w.map_or(0.0, |w| (w - v.w * k) / 2.0), h.map_or(0.0, |h| (h - v.h * k) / 2.0));
        to.then([k, 0.0, 0.0, k, dx - v.x * k, dy - v.y * k])
    }

    /// The words of a text with what counts for each part of them.
    fn spans(&mut self, node: &roxmltree::Node) -> Vec<Span> {
        let mut out: Vec<Span> = vec![];
        let mut next: Vec<(roxmltree::Node, Attrs, usize)> = node.children().rev().map(|c| (c, Attrs::new(), 1)).collect();
        // The place of a part counts for the first words in it only.
        let mut place: Attrs = Attrs::new();
        while let Some((n, style, deep)) = next.pop() {
            if n.is_text() {
                let mut attrs = style;
                attrs.append(&mut place);
                out.push(Span { words: n.text().unwrap_or("").into(), attrs });
            } else if n.is_element() {
                let name = n.tag_name().name();
                if name != "tspan" && name != "a" || deep > DEEPEST {
                    if !matches!(name, "title" | "desc") { self.out.insert(name.chars().take(30).collect()); }
                    continue;
                }
                let own = self.attrs(&n);
                place.extend(own.iter().filter(|(k, _)| ["x", "y", "dx", "dy"].contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())));
                let mut inner = style;
                inner.extend(own.into_iter().filter(|(k, _)| INHERITED.contains(&k.as_str())));
                next.extend(n.children().rev().map(|c| (c, inner.clone(), deep + 1)));
            }
        }
        out
    }

    fn note(&mut self, words: String) {
        if !self.notes.contains(&words) && self.notes.len() < 12 {
            self.notes.push(words);
        }
    }

    // One element as items

    fn length(&self, a: &Attrs, name: &str, usual: f64) -> Option<f64> {
        let Some(v) = a.get(name) else { return Some(usual) };
        // Of several, as `x` may have for single letters, the first.
        let v = v.trim().split([' ', ',']).next().unwrap_or("");
        let whole = match name {
            "x" | "width" | "cx" | "rx" | "x1" | "x2" | "dx" => self.size.0,
            "y" | "height" | "cy" | "ry" | "y1" | "y2" | "dy" => self.size.1,
            _ => (self.size.0.powi(2) + self.size.1.powi(2)).sqrt() / 2f64.sqrt(),
        };
        let em = if name == "font-size" { 16.0 } else { self.length(a, "font-size", 16.0)? };
        measure(v, whole, em)
    }

    /// A colour, with how much of it one sees where only the item can say that.
    fn paint(&mut self, a: &Attrs, name: &str, usual: &str) -> (String, f64) {
        let said = a.get(name).map_or(usual, |s| s.trim());
        let c = match said {
            "currentColor" | "currentcolor" => a.get("color").and_then(|c| colour(c)).unwrap_or("ink".into()),
            "context-fill" | "context-stroke" | "inherit" => usual.into(),
            _ => match said.strip_prefix("url(") {
                Some(rest) => {
                    let id = rest.split(')').next().unwrap_or("").trim_matches(['"', '\'', ' ']);
                    match id.strip_prefix('#').and_then(|i| self.first.get(i)).and_then(|c| colour(c)) {
                        Some(c) => {
                            self.note("a gradient became its first colour".into());
                            c
                        }
                        None => {
                            self.out.insert(format!("{name} with an address"));
                            "none".into()
                        }
                    }
                }
                None => colour(said).unwrap_or_else(|| {
                    self.note(format!("\"{}\" is no colour", crate::change::short(said, 30)));
                    if usual.is_empty() { "none".into() } else { usual.into() }
                }),
            },
        };
        let seen = a.get(&format!("{name}-opacity")).and_then(|o| share(o)).unwrap_or(1.0);
        faded(&c, seen)
    }

    fn pen(&mut self, a: &Attrs, much: f64) -> (String, f64) {
        let (color, seen) = self.paint(a, "stroke", "none");
        let width = self.length(a, "stroke-width", 1.0).unwrap_or(1.0).abs() * much;
        let dash = a.get("stroke-dasharray").filter(|d| d.trim() != "none").map_or(vec![], |d| d.split([' ', ',']).filter(|p| !p.is_empty()).filter_map(|p| measure(p, self.size.0, 16.0)).map(|d| tenth(d.abs() * much).min(10_000.0)).take(16).collect::<Vec<f64>>());
        let round = [("stroke-linecap", "round"), ("stroke-linejoin", "round")].iter().any(|(k, v)| a.get(*k).is_some_and(|w| w.trim() == *v));
        let pen = Pen { color, width: ((width * 100.0).round() / 100.0).min(1000.0), dash: if dash.iter().all(|d| *d <= 0.0) { vec![] } else { dash }, round };
        (pen.words(), seen)
    }

    /// The fields of what one element became. Nothing for what cannot be seen.
    fn items(&mut self, raw: &Raw, way: Way, opacity: f64) -> Vec<Fields> {
        let a = &raw.attrs;
        let made = match raw.name.as_str() {
            "text" => return self.text(raw, way, opacity),
            "image" => self.image(a, way),
            "rect" | "circle" | "ellipse" => self.shape(&raw.name, a, way),
            _ => self.path(&raw.name, a, way),
        };
        let Some(mut f) = made else {
            self.note(format!("a `{}` was left out: {}", raw.name, if raw.name == "image" { "its picture cannot be used" } else { "its numbers are missing, not above zero, or too large" }));
            return vec![];
        };
        let mut seen = opacity;
        if raw.name != "image" {
            let ((fill, one), (line, two)) = (self.paint(a, "fill", "#000000"), self.pen(a, way.much()));
            seen *= if fill == "none" { two } else { one };
            f.insert("fill".into(), json!(fill));
            f.insert("line".into(), if line == "none" { Value::Null } else { json!(line) });
        }
        f.insert("opacity".into(), if seen >= 0.995 { Value::Null } else { json!((seen * 100.0).round() / 100.0) });
        vec![f]
    }

    fn shape(&mut self, name: &str, a: &Attrs, way: Way) -> Option<Fields> {
        let l = |n: &str| self.length(a, n, 0.0);
        let r = match name {
            "rect" => Rect::new(l("x")?, l("y")?, l("width")?, l("height")?),
            "circle" => { let r = l("r")?; Rect::new(l("cx")? - r, l("cy")? - r, 2.0 * r, 2.0 * r) }
            _ => { let (rx, ry) = (l("rx")?, l("ry")?); Rect::new(l("cx")? - rx, l("cy")? - ry, 2.0 * rx, 2.0 * ry) }
        };
        if r.w <= 0.0 || r.h <= 0.0 {
            return None;
        }
        // One of the two corners is enough.
        let corner = if name == "rect" { if a.contains_key("rx") { l("rx")? } else { l("ry")? }.clamp(0.0, r.w.min(r.h) / 2.0) } else { 0.0 };
        let round = name != "rect";
        let (at, corner) = if way.is_straight() {
            let (p, q) = (way.to(r.x, r.y), way.to(r.right(), r.bottom()));
            (Rect::new(p.0.min(q.0), p.1.min(q.1), (p.0 - q.0).abs(), (p.1 - q.1).abs()), corner * way.0[0].abs().min(way.0[3].abs()))
        } else {
            // One that is turned or slanted is a path.
            return laid(&through(&edge(&r, if round { None } else { Some(corner) }), |x, y| way.to(x, y)));
        };
        let mut f = placed(&at)?;
        f.insert("kind".into(), json!("box"));
        f.insert("shape".into(), json!(if round { "ellipse" } else { "rounded" }));
        f.insert("round".into(), if round { Value::Null } else { crate::model::number(corner) });
        if let Some(w) = a.get("data-words") {
            f.insert("text".into(), json!(w));
        }
        Some(f)
    }

    fn path(&mut self, name: &str, a: &Attrs, way: Way) -> Option<Fields> {
        let points = || -> Vec<(f64, f64)> { a.get("points").map_or(vec![], |p| PointsParser::from(p.as_str()).take(super::MOST_NUMBERS / 2 + 1).collect()) };
        let along = |p: Vec<(f64, f64)>, closed: bool| -> Vec<Seg> { p.iter().enumerate().map(|(k, p)| if k == 0 { Seg::M(p.0, p.1) } else { Seg::L(p.0, p.1) }).chain(closed.then_some(Seg::Z)).collect() };
        let all = match name {
            "line" => {
                let l = |n: &str| self.length(a, n, 0.0);
                vec![Seg::M(l("x1")?, l("y1")?), Seg::L(l("x2")?, l("y2")?)]
            }
            "polyline" => along(points(), false),
            "polygon" => along(points(), true),
            _ => match segments(a.get("d").map_or("", String::as_str)) {
                Ok((all, broken)) => {
                    if broken {
                        self.note("a `path` ends where it could not be read any more".into());
                    }
                    all
                }
                Err(e) => {
                    self.note(e);
                    return None;
                }
            },
        };
        if all.len() < 2 || all.len() > super::MOST_NUMBERS {
            return None;
        }
        let mut f = laid(&through(&all, |x, y| way.to(x, y)))?;
        let has = |m: &str| a.get(m).is_some_and(|m| m.trim() != "none");
        f.insert("heads".into(), json!(match (has("marker-start"), has("marker-end")) { (false, false) => "none", (false, true) => "end", _ => "both" }));
        Some(f)
    }

    fn image(&mut self, a: &Attrs, way: Way) -> Option<Fields> {
        let href = a.get("href")?.trim();
        let files = self.files?;
        let src = if let Some(data) = href.strip_prefix("data:image/") {
            let (kind, data) = data.split_once(',')?;
            let kind = kind.strip_suffix(";base64").filter(|k| ["png", "jpeg", "jpg", "webp"].contains(k))?;
            let bytes = base64::engine::general_purpose::STANDARD.decode(data.split_whitespace().collect::<String>()).ok()?;
            // What it is, the bytes say, and not whoever sends them.
            let real = match bytes.as_slice() {
                [0x89, b'P', b'N', b'G', ..] => "png",
                [0xFF, 0xD8, 0xFF, ..] => "jpg",
                [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "webp",
                _ => return None,
            };
            let _ = kind;
            crate::files::keep(files, &bytes, &format!("picture.{real}")).ok()?.src
        } else {
            crate::files::inside(files, href).filter(|_| crate::web::picture_type(href).is_some())?;
            href.to_string()
        };
        let l = |n: &str, usual: f64| self.length(a, n, usual);
        let r = Rect::new(l("x", 0.0)?, l("y", 0.0)?, l("width", 100.0)?, l("height", 100.0)?);
        if r.w <= 0.0 || r.h <= 0.0 {
            return None;
        }
        // As large as fits, in the middle, if it does not say that it may be stretched.
        let r = match crate::files::inside(files, &src).and_then(|p| std::fs::read(p).ok()).and_then(|b| size_of(&b)).filter(|_| a.get("preserveAspectRatio").is_none_or(|p| p.trim() != "none")) {
            Some((w, h)) => { let k = (r.w / w).min(r.h / h); Rect::new(r.cx() - w * k / 2.0, r.cy() - h * k / 2.0, w * k, h * k) }
            None => r,
        };
        let (c, k) = (way.to(r.cx(), r.cy()), way.much());
        let (w, h) = if way.is_straight() { (r.w * way.0[0].abs(), r.h * way.0[3].abs()) } else { (r.w * k, r.h * k) };
        let mut f = placed(&Rect::new(c.0 - w / 2.0, c.1 - h / 2.0, w, h))?;
        f.insert("kind".into(), json!("image"));
        f.insert("src".into(), json!(src));
        if !way.is_straight() || way.0[0] < 0.0 || way.0[3] < 0.0 {
            self.note("pictures stand upright".into());
        }
        Some(f)
    }

    /// A text, one item for each line and for each change of style. Lines right below each other are one.
    fn text(&mut self, raw: &Raw, way: Way, opacity: f64) -> Vec<Fields> {
        struct Run { words: String, attrs: Attrs, x: f64, y: f64, size: f64, weight: u32, font: Font, wide: f64 }
        let mut groups: Vec<Vec<Run>> = vec![];
        let (Some(mut x), Some(mut y)) = (self.length(&raw.attrs, "x", 0.0), self.length(&raw.attrs, "y", 0.0)) else { return vec![] };
        if let (Some(dx), Some(dy)) = (self.length(&raw.attrs, "dx", 0.0), self.length(&raw.attrs, "dy", 0.0)) {
            (x, y) = (x + dx, y + dy);
        }
        // A new line in the text is a space, and there is none before the first word. Several spaces in one line were written on purpose.
        let mut space = true;
        for s in &raw.spans {
            let mut a = raw.attrs.clone();
            a.extend(s.attrs.iter().map(|(k, v)| (k.clone(), v.clone())));
            let place = |n: &str| s.attrs.contains_key(n).then(|| self.length(&a, n, 0.0)).flatten();
            let (px, py, dx, dy) = (place("x"), place("y"), place("dx"), place("dy"));
            if px.is_some() || py.is_some() || groups.is_empty() {
                groups.push(vec![]);
                space = true;
            }
            (x, y) = (px.unwrap_or(x) + dx.unwrap_or(0.0), py.unwrap_or(y) + dy.unwrap_or(0.0));
            let mut words = String::new();
            for (k, l) in s.words.lines().enumerate() {
                let l: String = l.chars().map(|c| if c == '\t' { ' ' } else { c }).filter(|c| !c.is_control()).collect();
                let l = if k > 0 || space { l.trim_start_matches(' ') } else { &l };
                if k > 0 && !space && !l.is_empty() {
                    words = words.trim_end_matches(' ').to_string() + " ";
                }
                if !l.is_empty() {
                    space = false;
                }
                words.push_str(l);
            }
            space = space || words.ends_with(' ') && s.words.contains('\n');
            if words.is_empty() {
                continue;
            }
            let size = self.length(&a, "font-size", 16.0).filter(|s| *s > 0.0).unwrap_or(16.0);
            let weight = a.get("font-weight").and_then(|w| weight(w)).unwrap_or(400);
            let family = a.get("font-family").map_or(String::new(), |f| f.to_lowercase());
            let is = |all: &[&str]| all.iter().any(|w| family.contains(w));
            let font = if is(&["mono", "courier", "consol", "menlo", "code"]) { Font::Code } else if is(&["cursive", "comic", "marker", "handwrit"]) { Font::Hand } else { Font::Plain };
            let wide = wide(&words, size, weight, font);
            groups.last_mut().unwrap().push(Run { words, attrs: a, x, y, size, weight, font, wide });
            x += wide;
        }
        let mut out: Vec<Fields> = vec![];
        for mut g in groups {
            // No space at the end of a line.
            while let Some(last) = g.last_mut() {
                last.words.truncate(last.words.trim_end_matches(' ').len());
                if !last.words.is_empty() { break }
                g.pop();
            }
            let Some(first) = g.first() else { continue };
            let side = first.attrs.get("text-anchor").map_or("start", |s| s.trim()).to_string();
            // Next to each other and alike: one.
            let mut runs: Vec<Run> = vec![];
            for r in g {
                let same = |a: &Attrs, b: &Attrs| INHERITED.iter().all(|k| a.get(*k) == b.get(*k));
                match runs.last_mut() {
                    Some(o) if same(&o.attrs, &r.attrs) && o.y == r.y && (o.x + o.wide - r.x).abs() < 0.3 => {
                        o.words += &r.words;
                        o.wide = wide(&o.words, o.size, o.weight, o.font);
                    }
                    _ => runs.push(r),
                }
            }
            let one = runs.len() == 1;
            let all = runs.last().map_or(0.0, |l| l.x + wide(&l.words, l.size, l.weight, l.font)) - runs[0].x;
            let back = match side.as_str() { "middle" => all / 2.0, "end" => all, _ => 0.0 };
            for r in runs {
                let lift = match r.attrs.get("dominant-baseline").map_or("", |b| b.trim()) {
                    "middle" | "central" => 0.35,
                    "hanging" | "text-before-edge" | "text-top" => 0.75,
                    "text-after-edge" | "ideographic" | "text-bottom" => -0.22,
                    _ => 0.0,
                };
                let at = if one { r.x } else { r.x - back };
                let Some(f) = self.line(&r.words, (at, r.y + lift * r.size), (r.size, r.weight, r.font), if one { &side } else { "start" }, &r.attrs, way, opacity) else {
                    self.note("a `text` was left out: its numbers are too large".into());
                    continue;
                };
                // The next line of the same words.
                if let Some(o) = out.last_mut().filter(|_| one) {
                    let n = |f: &Fields, k: &str| f.get(k).and_then(Value::as_f64).unwrap_or(0.0);
                    let like = ["letters", "color", "align", "font", "line", "opacity"].iter().all(|k| o.get(*k) == f.get(*k));
                    let hang = |f: &Fields| match f.get("align").and_then(Value::as_str) { Some("center") => n(f, "x") + n(f, "w") / 2.0, Some("right") => n(f, "x") + n(f, "w"), _ => n(f, "x") };
                    let size = letters_of(&f).map_or(0.0, |l| l.0);
                    let words = format!("{}\n{}", o["text"].as_str().unwrap_or(""), f["text"].as_str().unwrap_or(""));
                    if like && (hang(o) - hang(&f)).abs() < 0.11 && (n(o, "y") + high(o["text"].as_str().unwrap_or(""), size) - n(&f, "y")).abs() < 0.16 && words.chars().count() <= MAX_TEXT {
                        let (at, w) = (hang(o), n(o, "w").max(n(&f, "w")));
                        let left = match f.get("align").and_then(Value::as_str) { Some("center") => at - w / 2.0, Some("right") => at - w, _ => at };
                        o.insert("h".into(), crate::model::number(high(&words, size)));
                        (o["x"], o["w"], o["text"]) = (crate::model::number(left), crate::model::number(w), json!(words));
                        continue;
                    }
                }
                out.push(f);
            }
        }
        out
    }

    /// One line of words as an item. `at` is where it hangs, on the line the letters stand on.
    #[allow(clippy::too_many_arguments)]
    fn line(&mut self, words: &str, at: (f64, f64), (size, weight, font): (f64, u32, Font), side: &str, a: &Attrs, way: Way, opacity: f64) -> Option<Fields> {
        let much = way.much();
        let size = tenth(size * much);
        if !(0.5..=4000.0).contains(&size) {
            return None;
        }
        let words: String = words.chars().take(MAX_TEXT).collect();
        if !way.is_straight() || way.0[0] < 0.0 || way.0[3] < 0.0 {
            self.note("letters stand upright: they cannot be turned, slanted or mirrored".into());
        }
        let (hx, hy) = way.to(at.0, at.1);
        let (hx, hy) = (tenth(hx), tenth(hy));
        let (w, h) = (wide(&words, size, weight, font), high(&words, size));
        let from = match side { "middle" => w / 2.0, "end" => w, _ => 0.0 };
        let mut f = placed(&Rect::new(hx - from, hy - foot(size), w, h))?;
        let (mut color, one) = self.paint(a, "fill", "ink");
        let (mut halo, two) = self.pen(a, much);
        let mut seen = opacity * one;
        if color == "none" {
            // Only the outline of the letters: they get its colour.
            if halo == "none" { return None }
            (color, seen) = (halo.split(' ').next().unwrap_or("ink").to_string(), opacity * two);
            halo = "none".into();
        }
        if color.len() == 9 {
            seen *= u8::from_str_radix(&color[7..], 16).unwrap_or(255) as f64 / 255.0;
            color.truncate(7);
        }
        f.insert("kind".into(), json!("text"));
        f.insert("text".into(), json!(words));
        f.insert("letters".into(), json!(format!("{} {weight}", short(size, 1))));
        f.insert("color".into(), json!(color));
        f.insert("align".into(), match side { "middle" => json!("center"), "end" => json!("right"), _ => Value::Null });
        f.insert("font".into(), json!(font.word()));
        f.insert("line".into(), if halo == "none" { Value::Null } else { json!(halo) });
        if seen < 0.995 {
            f.insert("opacity".into(), json!((seen * 100.0).round() / 100.0));
        }
        Some(f)
    }
}

fn letters_of(f: &Fields) -> Option<(f64, u32)> {
    let mut i = Item::new("t", Kind::Text);
    i.letters = f.get("letters")?.as_str()?.into();
    letters(&i)
}
/// A share as a number or in percent.
fn share(words: &str) -> Option<f64> {
    let w = words.trim();
    let n = match w.strip_suffix('%') { Some(p) => p.trim().parse::<f64>().ok()? / 100.0, None => w.parse::<f64>().ok()? };
    n.is_finite().then(|| n.clamp(0.0, 1.0))
}
/// A colour one sees less of. White's own colours cannot say that themselves, so the item does.
fn faded(c: &str, seen: f64) -> (String, f64) {
    if seen >= 0.999 || c == "none" {
        return (c.into(), 1.0);
    }
    if !c.starts_with('#') {
        return (c.into(), seen);
    }
    let was = if c.len() == 9 { u8::from_str_radix(&c[7..], 16).unwrap_or(255) } else { 255 } as f64;
    match (was * seen).round() as u8 { 0 => ("none".into(), 1.0), a => (format!("{}{a:02x}", &c[..7]), 1.0) }
}
fn measure(v: &str, whole: f64, em: f64) -> Option<f64> {
    let l = Length::from_str(v).ok()?;
    let n = l.number * match l.unit {
        LengthUnit::None | LengthUnit::Px => 1.0,
        LengthUnit::Em => em,
        LengthUnit::Ex => em / 2.0,
        LengthUnit::In => 96.0,
        LengthUnit::Cm => 96.0 / 2.54,
        LengthUnit::Mm => 9.6 / 2.54,
        LengthUnit::Pt => 4.0 / 3.0,
        LengthUnit::Pc => 16.0,
        LengthUnit::Percent => whole / 100.0,
    };
    (n.is_finite() && n.abs() <= LIMIT).then_some(n)
}
fn in_style(n: &roxmltree::Node, name: &str) -> Option<String> {
    declared(n.attribute("style")?).find(|(k, _)| k == name).map(|d| d.1)
}
fn declared(style: &str) -> impl Iterator<Item = (String, String)> + '_ {
    style.split(';').filter_map(|d| d.split_once(':')).map(|(k, v)| (k.trim().to_lowercase(), v.trim().trim_end_matches("!important").trim().to_string()))
}
/// What an element says itself, and the names of what is on no list.
fn own(n: &roxmltree::Node) -> (Attrs, Vec<String>) {
    let (mut out, mut unknown) = (Attrs::new(), vec![]);
    let mut take = |k: &str, v: String, css: bool| {
        let usual = v.is_empty() || matches!(v.as_str(), "none" | "normal" | "auto" | "inherit" | "visible" | "initial");
        if INHERITED.contains(&k) || OWN.contains(&k) || k == "stop-color" || k == "stop-opacity" || k == "offset" {
            if v != "inherit" && v.len() < if matches!(k, "d" | "points" | "href") { usize::MAX } else { 4000 } {
                out.insert(k.into(), v);
            }
        } else if !(QUIET.contains(&k) || usual || !css && (k.starts_with("data-") || k.starts_with("aria-"))) {
            unknown.push(k.chars().take(30).collect());
        }
    };
    for a in n.attributes().filter(|a| a.namespace().is_none() || a.name() == "href") {
        take(a.name(), a.value().trim().to_string(), false);
    }
    // What `style` says counts more, as in a browser.
    if let Some(s) = n.attribute("style") {
        declared(s).filter(|(k, _)| k != "transform").for_each(|(k, v)| take(&k, v, true));
    }
    (out, unknown)
}
/// An item with its room, unless it would lie beyond the board.
fn placed(r: &Rect) -> Option<Fields> {
    let r = Rect::new(tenth(r.x), tenth(r.y), tenth(r.w), tenth(r.h));
    if [r.x, r.y, r.right(), r.bottom()].iter().any(|v| !v.is_finite() || v.abs() > LIMIT / 2.0) {
        return None;
    }
    let n = crate::model::number;
    Some(Fields::from_iter([("exact".to_string(), json!(true)), ("x".into(), n(r.x)), ("y".into(), n(r.y)), ("w".into(), n(r.w)), ("h".into(), n(r.h))]))
}
fn laid(all: &[Seg]) -> Option<Fields> {
    let (r, d) = super::from_corner(all);
    let mut f = placed(&r)?;
    f.insert("kind".into(), json!("pen"));
    f.insert("path".into(), json!(d));
    Some(f)
}
/// The edge of a box, or of an ellipse without a corner, as a path.
fn edge(r: &Rect, corner: Option<f64>) -> Vec<Seg> {
    // How far the handles of a quarter of a circle reach.
    const K: f64 = 0.552_284_75;
    let (a, b) = corner.map_or((r.w / 2.0, r.h / 2.0), |c| (c, c));
    let (x, y, x2, y2) = (r.x, r.y, r.right(), r.bottom());
    if a <= 0.0 {
        return vec![Seg::M(x, y), Seg::L(x2, y), Seg::L(x2, y2), Seg::L(x, y2), Seg::Z];
    }
    let (p, q) = (a * (1.0 - K), b * (1.0 - K));
    let mut out = vec![
        Seg::M(x + a, y), Seg::L(x2 - a, y), Seg::C(x2 - p, y, x2, y + q, x2, y + b), Seg::L(x2, y2 - b), Seg::C(x2, y2 - q, x2 - p, y2, x2 - a, y2),
        Seg::L(x + a, y2), Seg::C(x + p, y2, x, y2 - q, x, y2 - b), Seg::L(x, y + b), Seg::C(x, y + q, x + p, y, x + a, y), Seg::Z,
    ];
    if corner.is_none() {
        out.retain(|s| !matches!(s, Seg::L(..)));
    }
    out
}
/// How large a picture is, from its first bytes.
fn size_of(b: &[u8]) -> Option<(f64, f64)> {
    let two = |k: usize| Some(u16::from_be_bytes([*b.get(k)?, *b.get(k + 1)?]) as f64);
    let little = |k: usize| Some((u16::from_le_bytes([*b.get(k)?, *b.get(k + 1)?]) & 0x3FFF) as f64);
    let size = match b {
        [0x89, b'P', b'N', b'G', ..] => (two(16)? * 65536.0 + two(18)?, two(20)? * 65536.0 + two(22)?),
        [0xFF, 0xD8, ..] => {
            let mut k = 2;
            loop {
                match b.get(k..k + 2)? {
                    [0xFF, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF] => break (two(k + 7)?, two(k + 5)?),
                    [0xFF, 0xFF] => k += 1,
                    [0xFF, _] => k += 2 + two(k + 2)? as usize,
                    _ => return None,
                }
            }
        }
        _ if b.get(12..16) == Some(b"VP8 ") => (little(26)?, little(28)?),
        _ if b.get(12..16) == Some(b"VP8X") => {
            let three = |k: usize| Some(*b.get(k)? as f64 + *b.get(k + 1)? as f64 * 256.0 + *b.get(k + 2)? as f64 * 65536.0 + 1.0);
            (three(24)?, three(27)?)
        }
        _ => return None,
    };
    (size.0 >= 1.0 && size.1 >= 1.0).then_some(size)
}

// What it does to a drawing that may be there

/// What a text of SVG does to a drawing.
#[derive(Default, Debug)]
pub struct Plan {
    pub add: Vec<Fields>,
    pub edit: Vec<(String, Fields)>,
    /// Pieces that a new version of the whole does not have any more.
    pub gone: Vec<String>,
    pub notes: Vec<String>,
    /// All pieces that are in the drawing afterwards, as they will be.
    pub pieces: Vec<Item>,
}

/// The fields that a line of SVG speaks about. What is not among what it became is taken back.
const ABOUT: &[&str] = &["kind", "shape", "x", "y", "w", "h", "text", "color", "align", "font", "letters", "fill", "line", "round", "opacity", "path", "heads", "src"];

fn alike(i: &Item) -> String {
    let f = i.fields();
    ABOUT.iter().filter_map(|k| f.get(*k).map(|v| format!("{k}{v}"))).collect()
}
/// What a line became, as a short sum, and where it hangs.
fn trace(i: &Item) -> String {
    let sum = alike(i).bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    format!("{:08x} {} {}", sum >> 32 ^ sum & 0xFFFF_FFFF, short(super::hang(i), 1), short(i.y, 1))
}
fn sum_of(sent: &str) -> &str {
    sent.split(' ').next().unwrap_or("")
}
fn place_of(sent: &str) -> Option<(f64, f64)> {
    let mut p = sent.split(' ').skip(1).filter_map(|n| n.parse::<f64>().ok());
    Some((p.next()?, p.next()?))
}
/// The same sort of thing: only such a piece can be a new version of another.
fn like(a: &Item, b: &Item) -> bool {
    a.kind == b.kind && (a.kind != Kind::Box || (a.shape == Shape::Ellipse) == (b.shape == Shape::Ellipse))
}

/// One thing a line of SVG became.
struct Entry {
    wish: Option<String>,
    fields: Fields,
    item: Item,
    /// The piece it is.
    is: Option<String>,
    /// It is that piece just as it was sent before, or as it is now.
    same: bool,
}

/// `drawing` is the one the lines are for, if it is there already. `ahead` are pieces as earlier lines of the same text left them. `top` is
/// the highest place in the order so far, and `used` says of an id whether it is taken.
pub fn plan(board: Option<&Board>, drawing: &str, ahead: &[Item], text: &str, files: Option<&Path>, top: i64, used: &dyn Fn(&str) -> bool) -> Result<Plan, String> {
    let mut r = Reader { files, raw: vec![], out: BTreeSet::new(), notes: vec![], first: HashMap::new(), size: (0.0, 0.0) };
    r.read(text)?;
    let there: Vec<Item> = if ahead.is_empty() { board.map_or(vec![], |b| b.pieces_of(drawing).into_iter().filter(|i| i.is_solid()).cloned().collect()) } else { ahead.to_vec() };
    let known: HashMap<&str, usize> = there.iter().enumerate().map(|(k, i)| (i.id.as_str(), k)).collect();
    let make = |id: &str, f: &Fields| -> Result<Item, String> {
        let mut i = Item::new(id, f.get("kind").and_then(Value::as_str).and_then(Kind::read).unwrap_or(Kind::Box));
        i.exact = true;
        f.iter().try_for_each(|(k, v)| i.set(k, v))?;
        Ok(i)
    };
    let own = |id: &str| [id.to_string(), format!("{}_{id}", crate::change::shorter(drawing))].into_iter().find(|i| known.contains_key(i.as_str()));

    // What the lines say, and which piece those with an id mean.
    let mut all: Vec<Entry> = vec![];
    let mut taken: HashSet<String> = HashSet::new();
    for (raw, way, opacity) in std::mem::take(&mut r.raw) {
        let id = raw.id.as_deref().map(|i| i.chars().map(|c| if c.is_alphanumeric() || "-_.".contains(c) { c } else { '-' }).take(40).collect::<String>()).filter(|i| check_id(i).is_ok());
        let old = id.as_deref().and_then(own).map(|i| &there[known[i.as_str()]]);
        let notes = (r.notes.clone(), r.out.clone());
        let mut made = r.items(&raw, way, opacity);
        if let Some(o) = old {
            let whole = made.len() == 1 && make("probe", &made[0]).is_ok_and(|i| sum_of(&trace(&i)) == sum_of(&o.sent));
            // Only what the line says changes. What it is turned or moved by would count for all of it, so then it has to say all.
            if !whole && way == Way::STAY && super::write::name_of(o) == raw.name {
                (r.notes, r.out) = notes;
                let mut whole = super::write::raw_of(o);
                whole.attrs.extend(raw.attrs.clone());
                if raw.spans.iter().any(|s| !s.words.trim().is_empty()) {
                    whole.spans = raw.spans.clone();
                }
                let turn = Way::STAY.read(whole.attrs.remove("transform").as_deref().unwrap_or("")).unwrap_or(Way::STAY);
                let seen = whole.attrs.get("opacity").and_then(|o| share(o)).unwrap_or(1.0);
                made = r.items(&whole, turn, seen);
            }
        }
        for (n, f) in made.into_iter().enumerate() {
            // The second part of a text has the same id with a number.
            let wish = id.as_ref().map(|i| if n == 0 { i.clone() } else { format!("{i}-{}", n + 1) });
            let item = make("probe", &f)?;
            let is = wish.as_deref().and_then(own).filter(|i| taken.insert(i.clone()));
            let same = is.as_ref().is_some_and(|i| { let o = &there[known[i.as_str()]]; sum_of(&trace(&item)) == sum_of(&o.sent) || alike(&item) == alike(o) });
            all.push(Entry { wish, fields: f, item, is, same });
        }
    }
    // Without an id: the same line as before is the piece it made, whatever became of that since. So is one that says what is there now.
    for by_trace in [true, false] {
        let mut same: HashMap<String, VecDeque<&str>> = HashMap::new();
        for i in there.iter().filter(|i| !taken.contains(&i.id) && (!by_trace || !i.sent.is_empty())) {
            same.entry(if by_trace { sum_of(&i.sent).into() } else { alike(i) }).or_default().push_back(&i.id);
        }
        for e in all.iter_mut().filter(|e| e.is.is_none() && e.wish.is_none()) {
            let key = if by_trace { sum_of(&trace(&e.item)).to_string() } else { alike(&e.item) };
            if let Some(id) = same.get_mut(&key).and_then(VecDeque::pop_front) {
                (e.is, e.same) = (Some(id.into()), true);
                taken.insert(id.into());
            }
        }
    }
    // Most of it is there: then this is the drawing once more, with something changed in it, and the other lines are new versions.
    let sheet = text.contains("<svg");
    let found = all.iter().filter(|e| e.is.is_some()).count();
    let again = !there.is_empty() && found > 0 && (found * 2 >= all.len() || sheet && found * 4 >= all.len());
    if again {
        let words = |i: &Item| i.text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
        let far = |e: &Item, o: &Item| { let p = place_of(&o.sent).unwrap_or((super::hang(o), o.y)); (super::hang(e) - p.0).hypot(e.y - p.1) };
        for by_words in [true, false] {
            for k in 0..all.len() {
                if all[k].is.is_some() || all[k].wish.is_some() || by_words && all[k].item.text.is_empty() {
                    continue;
                }
                let e = &all[k].item;
                let near = there.iter().filter(|o| !taken.contains(&o.id) && like(e, o) && if by_words { words(o) == words(e) } else { far(e, o) < 0.6 }).min_by(|a, b| far(e, a).total_cmp(&far(e, b)));
                if let Some(o) = near {
                    taken.insert(o.id.clone());
                    all[k].is = Some(o.id.clone());
                }
            }
        }
        // Between two that are known, what is left on both sides, one after the other.
        let mut from = 0;
        for k in 0..all.len() {
            if let Some(i) = &all[k].is {
                from = known[i.as_str()] + 1;
                continue;
            }
            let to = all[k..].iter().find_map(|e| e.is.as_ref()).map_or(there.len(), |i| known[i.as_str()]);
            let next = (from..to.max(from)).find(|n| !taken.contains(&there[*n].id) && like(&all[k].item, &there[*n])).filter(|_| all[k].wish.is_none());
            if let Some(n) = next {
                taken.insert(there[n].id.clone());
                all[k].is = Some(there[n].id.clone());
                from = n + 1;
            }
        }
    }

    let mut plan = Plan::default();
    let mut now: HashMap<String, Item> = there.iter().map(|i| (i.id.clone(), i.clone())).collect();
    // The order they lie on each other in: what is there, and each new one below the known one that comes after it in the text.
    let mut said: Vec<(String, bool)> = vec![];
    for e in all {
        if let Some(id) = e.is {
            said.push((id.clone(), false));
            if e.same {
                continue;
            }
            let o = &there[known[id.as_str()]];
            let mut i = o.clone();
            let mut to = e.fields;
            for k in ABOUT {
                if !to.contains_key(*k) && !matches!(*k, "kind" | "text" | "color" | "font" | "shape" | "heads" | "src") {
                    to.insert((*k).into(), Value::Null);
                }
            }
            // A shape that somebody chose by hand stays, as a rect cannot say it.
            if o.kind == Kind::Box && o.shape != Shape::Ellipse && to.get("shape") == Some(&json!("rounded")) {
                to.shift_remove("shape");
            }
            // It says the place it said before: where somebody has put it since is where it stays.
            let sent = trace(&e.item);
            let stays = !o.sent.is_empty() && place_of(&sent) == place_of(&o.sent) && (super::hang(o), o.y) != place_of(&sent).unwrap_or_default();
            to.retain(|k, v| !(matches!(k.as_str(), "x" | "y" | "w" | "h") && v.is_null() || stays && matches!(k.as_str(), "x" | "y")));
            if stays && o.is_literal() {
                to.shift_remove("w");
                to.shift_remove("h");
            }
            to.iter().try_for_each(|(k, v)| i.set(k, v))?;
            if stays {
                super::refit(&mut i);
            }
            i.sent = sent;
            let (_, new) = o.difference(&i);
            if !new.is_empty() {
                plan.edit.push((id.clone(), new));
            }
            now.insert(id, i);
            continue;
        }
        let i = &e.item;
        let word = match i.kind { Kind::Pen => "path", Kind::Image => "image", _ if i.shape == Shape::Ellipse => "circle", _ => "rect" };
        let free = |i: &String| !used(i) && !now.contains_key(i) && check_id(i).is_ok();
        // From its words, or from its place.
        let base = match crate::change::slug(&i.text).as_str() { "item" => format!("{word}-{:.0}-{:.0}", i.x, i.y), s => s.to_string() };
        let mut wishes: Vec<String> = e.wish.iter().flat_map(|w| [w.clone(), format!("{}_{w}", crate::change::shorter(drawing))]).collect();
        wishes.push(base.clone());
        let id = wishes.into_iter().find(free).unwrap_or_else(|| (2..).map(|k| format!("{base}-{k}")).find(free).unwrap());
        let mut f = e.fields;
        f.insert("sent".into(), json!(trace(i)));
        f.insert("id".into(), json!(id));
        f.insert("level".into(), json!(drawing));
        now.insert(id.clone(), Item { id: id.clone(), sent: trace(i), ..e.item });
        said.push((id, true));
        plan.add.push(f);
    }
    if again && sheet {
        // Nobody has touched them, nothing is in them, and the new version does not have them.
        let untouched = |i: &&Item| !i.sent.is_empty() && (i.edited_by.is_empty() || i.edited_by == i.by) && board.is_none_or(|b| !b.items.values().any(|o| o.inside.as_deref() == Some(&i.id) || [&o.from, &o.to].into_iter().flatten().any(|e| *e == i.id)));
        plan.gone = there.iter().filter(|i| !taken.contains(&i.id)).filter(untouched).map(|i| i.id.clone()).collect();
        if !plan.gone.is_empty() {
            r.note(format!("{} that the new version does not have any more {}", match plan.gone.len() { 1 => "one piece".into(), n => format!("{n} pieces") }, if plan.gone.len() == 1 { "is gone" } else { "are gone" }));
        }
    }
    if there.len() + plan.add.len() > MOST_PIECES {
        return Err(format!("a drawing has {MOST_PIECES} pieces at most"));
    }
    // The order.
    let mut order: Vec<String> = there.iter().map(|i| i.id.clone()).filter(|i| !plan.gone.contains(i)).collect();
    let mut first = order.len();
    // From behind, so that for each new one what comes after it has its place already.
    let mut next = order.len();
    for (id, new) in said.iter().rev() {
        if *new {
            order.insert(next, id.clone());
            first = first.min(next);
        } else if let Some(k) = order.iter().position(|o| o == id) {
            next = k;
        }
    }
    let is_new: HashSet<&String> = said.iter().filter(|s| s.1).map(|s| &s.0).collect();
    let places: HashMap<&String, i64> = if is_new.is_empty() { HashMap::new() } else { order.iter().enumerate().skip(first).map(|(k, id)| (id, top + 1 + (k - first) as i64)).collect() };
    for f in &mut plan.add {
        let id = f["id"].as_str().unwrap_or("").to_string();
        f.insert("z".into(), json!(places[&id]));
    }
    for id in order.iter().filter(|i| !is_new.contains(i)) {
        let Some(z) = places.get(id) else { continue };
        match plan.edit.iter_mut().find(|e| e.0 == *id) {
            Some(e) => drop(e.1.insert("z".into(), json!(z))),
            None => plan.edit.push((id.clone(), Fields::from_iter([("z".to_string(), json!(z))]))),
        }
    }
    plan.pieces = order.iter().map(|id| { let mut i = now[id].clone(); if let Some(z) = places.get(id) { i.z = *z; } i }).collect();
    if !r.out.is_empty() {
        r.notes.insert(0, format!("left out: {}", r.out.iter().take(12).cloned().collect::<Vec<_>>().join(", ")));
    }
    plan.notes = r.notes;
    Ok(plan)
}

/// For `raw_of`: the words of an item as the parts of a text.
pub(super) fn parts(text: &str, first: (f64, f64), step: f64) -> Vec<(String, Option<(f64, f64)>)> {
    text.split('\n').enumerate().map(|(k, l)| (l.to_string(), (k > 0).then(|| (first.0, first.1 + step * k as f64)))).collect()
}
impl Raw {
    pub(super) fn with_words(mut self, lines: Vec<(String, Option<(f64, f64)>)>) -> Raw {
        self.spans = lines.into_iter().map(|(words, at)| Span { words, attrs: at.map_or(Attrs::new(), |(x, y)| Attrs::from([("x".into(), short(x, 1)), ("y".into(), short(y, 1))])) }).collect();
        self
    }
    pub(super) fn words(&self) -> impl Iterator<Item = (&str, &Attrs)> {
        self.spans.iter().map(|s| (s.words.as_str(), &s.attrs))
    }
}
