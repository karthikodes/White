//! The looks: Glass by day and by night, and Notebook. `shared/looks.json` has every colour, line and shadow, and
//! What an item wears is worked out here, in the same way as in `web/src/paint.ts`.
//! Agents never hear of looks: `red` is `red` in all of them.

use crate::look::{Face, Role, face};
use crate::model::{Font, Item, Kind, Meaning, Status, Style};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::OnceLock;

/// How far it lies below, how soft it is, how much larger than the shape, its colour.
pub type Shadow = (f64, f64, f64, String);

/// A body with its edge. Colours may have two more digits for how much shows through.
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Body {
    pub top: String,
    pub low: String,
    pub edge: String,
    pub width: f64,
    pub dash: bool,
    /// A line of light inside the upper edge.
    pub light: String,
    pub shadow: Vec<Shadow>,
    /// The name, and what stands under it.
    pub text: String,
    pub second: String,
}
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Badge {
    pub back: String,
    pub ink: String,
    pub ring: String,
    pub shadow: Shadow,
}
#[derive(Clone, Deserialize)]
pub struct Frame {
    pub edge: String,
    pub width: f64,
    pub radius: f64,
    pub fill: String,
}
#[derive(Clone, Deserialize)]
pub struct Hurt {
    pub edge: String,
    width: f64,
    shadow: Vec<Shadow>,
}
#[derive(Clone, Deserialize)]
struct Full {
    to: String,
    share: f64,
    text: String,
    edge: String,
}
/// What only a palette has: bodies and panes with a little depth. Without it a look paints them flat.
#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Deep {
    /// What a body is mixed from, and how much of its colour is in it.
    pub base: String,
    pub mix: f64,
    pub pan: String,
    pub edge: String,
    light: String,
    shadow: Vec<Shadow>,
    pub pill: String,
    pub pill_ink: String,
}
/// The colours of charts. They were tested together, also for people who see some colours alike, so their order never changes.
#[derive(Clone, Deserialize)]
pub struct Chart {
    pub series: Vec<String>,
    /// When there is only one series, and what steps back behind something that is lifted.
    pub one: String,
    pub rest: String,
    /// Steps of a waterfall.
    pub down: String,
    pub up: String,
    pub round: f64,
}
/// A font, how much larger it is than the one lines are broken with, and how much lower it stands.
#[derive(Clone, Deserialize)]
#[serde(untagged)]
enum Letter {
    Usual(String, f64),
    Lower(String, f64, f64),
}
#[derive(Clone, Deserialize)]
pub struct Paint {
    pub dark: bool,
    pub board: String,
    /// From top to bottom, for a ground that is not one colour.
    pub fade: Vec<String>,
    /// Soft clouds: middle, radii and reach as parts of the picture, colour.
    pub clouds: Vec<(f64, f64, f64, f64, f64, String)>,
    pub dots: String,
    pub grain: bool,
    /// Lines wobble as if drawn by hand, and shadows are hatched.
    pub drawn: bool,
    pub text: String,
    pub second: String,
    pub label: String,
    pub head: String,
    pub coral: String,
    pub line: String,
    pub rule: String,
    pub under_head: String,
    pub between: String,
    pub arrow: f64,
    pub radius: f64,
    pub angle: f64,
    tint: f64,
    pub section: Frame,
    #[serde(rename = "box")]
    plain: Body,
    accent: Body,
    later: Body,
    pub hurts: Hurt,
    full: Full,
    badge: Badge,
    badge_hurts: Badge,
    badge_later: Badge,
    /// Body, edge and shadow of the small squares in a legend.
    chips: HashMap<String, (String, String, String)>,
    pub patch: String,
    pub chart: Chart,
    #[serde(rename = "type")]
    letters: HashMap<String, Letter>,
    tones: HashMap<String, String>,
    #[serde(default)]
    pub deep: Deep,
}

/// The quieter ink beside another one, as quiet as it can be on this colour.
fn quiet_on(ink: &str, color: &str) -> String {
    [0.28, 0.2, 0.12, 0.06].iter().map(|much| mix(ink, color, *much)).find(|q| contrast(q, color) >= 4.5).unwrap_or(ink.into())
}
/// Words that can be read on a colour, whatever it is: 4.5 to 1 at least.
pub fn ink_on(color: &str) -> &'static str {
    let much = |ink: &str| contrast(ink, color);
    if much("#FFFFFF") >= much("#1D1A14") && much("#FFFFFF") >= 4.5 { "#FFFFFF" } else if much("#1D1A14") >= 4.5 { "#1D1A14" } else if much("#FFFFFF") >= 4.5 { "#FFFFFF" } else { "#000000" }
}

fn channels(hex: &str) -> [f64; 3] {
    let n = u32::from_str_radix(hex.trim_start_matches('#').get(..6).unwrap_or("0"), 16).unwrap_or(0);
    [(n >> 16) as f64, (n >> 8 & 255) as f64, (n & 255) as f64]
}
/// The digits after the colour itself.
fn veil(hex: &str) -> &str {
    hex.get(7..).unwrap_or("")
}
/// Keeps how much shows through the first.
pub fn mix(a: &str, b: &str, share_of_b: f64) -> String {
    let (x, y) = (channels(a), channels(b));
    let c = [0, 1, 2].map(|i| (x[i] + (y[i] - x[i]) * share_of_b).round().clamp(0.0, 255.0) as u8);
    format!("#{:02X}{:02X}{:02X}{}", c[0], c[1], c[2], veil(a))
}
pub fn brightness(c: &str) -> f64 {
    let l = channels(c).map(|v| {
        let v = v / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    });
    0.2126 * l[0] + 0.7152 * l[1] + 0.0722 * l[2]
}
pub fn contrast(a: &str, b: &str) -> f64 {
    let (a, b) = (brightness(a), brightness(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}
/// Moves a colour towards the colour of the words, only as far as it takes to stand out from all of these.
pub fn until(color: &str, text: &str, least: f64, from: &[&str]) -> String {
    let mut c = color.to_uppercase();
    for _ in 0..40 {
        if from.iter().all(|b| contrast(&c, b) >= least) {
            break;
        }
        c = mix(&c, text, 0.08);
    }
    c
}

/// `look` is a word such as `night` or `notebook`. What is missing or unknown is Glass by day.
pub fn paint(look: &str) -> &'static Paint {
    static ALL: OnceLock<HashMap<String, Paint>> = OnceLock::new();
    let all = ALL.get_or_init(|| serde_json::from_str(include_str!("../shared/looks.json")).expect("shared/looks.json"));
    let has = |w: &str| look.split([' ', '-']).any(|l| l == w);
    &all[if has("notebook") { "notebook" } else if has("night") || has("dark") { "night" } else { "day" }]
}

/// For documents: the day look on white paper, with thin edges in place of shadows and glass.
pub fn paper() -> &'static Paint {
    static PAPER: OnceLock<Paint> = OnceLock::new();
    PAPER.get_or_init(|| {
        let mut all: serde_json::Value = serde_json::from_str(include_str!("../shared/looks.json")).expect("shared/looks.json");
        let day = &mut all["day"];
        let line = "#C2C8E8";
        day["board"] = "#FFFFFF".into();
        day["patch"] = "#FFFFFF".into();
        day["dots"] = "".into();
        day["clouds"] = serde_json::json!([]);
        day["section"]["fill"] = "".into();
        for (body, color) in [("box", "#FFFFFF"), ("accent", "#474E83"), ("later", "")] {
            (day[body]["top"], day[body]["low"], day[body]["light"], day[body]["shadow"]) = (color.into(), color.into(), "".into(), serde_json::json!([]));
        }
        (day["box"]["edge"], day["box"]["width"], day["accent"]["edge"]) = (line.into(), 1.2.into(), "#474E83".into());
        day["full"]["edge"] = line.into();
        day["hurts"]["shadow"] = serde_json::json!([]);
        for badge in ["badge", "badge_hurts", "badge_later"] {
            day[badge]["shadow"] = serde_json::json!([0, 0, 0, ""]);
        }
        (day["badge"]["ring"], day["badge_later"]["ring"]) = (line.into(), line.into());
        day["chips"]["works"] = serde_json::json!(["#FFFFFF", line, ""]);
        serde_json::from_value(day.take()).expect("the paper look")
    })
}

/// For slides and pages of text, which are white: the colours of the board if they are light ones.
pub fn document(board: &crate::model::Board) -> &'static Paint {
    if !board.snug { return paper() }
    let own = of(board, "day");
    if own.dark { crate::palette::paint("day") } else { own }
}
/// What a board is painted with for somebody who has chosen this look.
pub fn of(board: &crate::model::Board, look: &str) -> &'static Paint {
    match (board.palette.as_str(), board.snug, look) {
        ("", true, "night") => crate::palette::paint("night"),
        ("", true, "day" | "") => crate::palette::paint("day"),
        ("", _, _) => paint(look),
        (p, _, _) => crate::palette::paint(p),
    }
}

impl Paint {
    /// The quiet version of a colour of the palette, or of somebody's own `#hex`.
    pub fn tone(&self, color: &str) -> String {
        self.tones.get(color).cloned().unwrap_or_else(|| mix(&color.to_uppercase(), &self.text, 0.15))
    }
    /// All grounds words can stand on.
    fn grounds(&self) -> Vec<&str> {
        self.fade.iter().chain([&self.board]).chain(self.clouds.iter().map(|c| &c.5)).map(String::as_str).collect()
    }
    /// Words in a colour, on the board. With a palette also on a pane of that colour.
    pub fn words(&self, color: &str) -> String {
        if color == "ink" { self.text.clone() } else { until(&self.tone(color), &self.text, if self.deep.base.is_empty() { 4.5 } else { 5.2 }, &self.grounds()) }
    }
    /// The strong colour of a thing, and what can be read on it.
    pub fn strong(&self, color: &str) -> (String, String) {
        let dark = &self.deep.base;
        if color == "ink" && !dark.is_empty() {
            return (mix(dark, &self.text, 0.24), self.text.clone());
        }
        let mut c = if color == "ink" { mix(&self.line, &self.text, 0.25)[..7].to_string() } else { self.tone(color)[..7].to_string() };
        // By day white words stand on it, so it is as dark as they need.
        while !self.dark && !self.drawn && contrast("#FFFFFF", &c) < 4.6 {
            c = mix(&c, "#000000", 0.06);
        }
        let ink = if !dark.is_empty() && contrast(dark, &c) >= 4.5 { dark.clone() } else { ink_on(&c).into() };
        (c, ink)
    }
    /// An arrow or a pen stroke.
    pub fn stroke(&self, color: &str) -> String {
        if color == "ink" { self.line.clone() } else { until(&self.tone(color), &self.text, 3.0, &self.grounds()) }
    }
    /// A full body in a colour.
    pub fn full(&self, color: &str) -> String {
        until(&mix(&self.tone(color), &self.full.to, self.full.share), &self.full.to, 4.6, &[&self.full.text])
    }
    /// A colour an item says itself: White's own ones follow the look, all others are as given.
    pub fn own(&self, color: &str, line: bool) -> String {
        match color {
            "ink" => self.text.clone(),
            c if c.starts_with('#') => c.into(),
            c if line => self.stroke(c),
            c => self.full(c),
        }
    }
    /// The look for a box whose corners somebody has set.
    pub fn bent(&self, i: &Item) -> Option<Paint> {
        i.round.filter(|_| i.kind == Kind::Box).map(|c| Paint { radius: if i.h < 40.0 { c / 0.7 } else { c }, ..self.clone() })
    }
    pub fn full_text(&self) -> &str {
        &self.full.text
    }
    /// The colour of what wants to be seen, as on the page.
    pub fn lit(&self) -> &str {
        &self.accent.top[..7]
    }
    /// A box that is ticked, and the tick in it.
    pub fn tick(&self) -> (&str, &str) {
        (&self.accent.low[..7], &self.accent.text)
    }
    /// A colour of a chart by its name in `src/plot.rs`: a series, a colour of the palette, or `on` one of them for words.
    pub fn chart_ink(&self, ink: &str) -> String {
        if let Some(under) = ink.strip_prefix("on ") {
            let c = self.chart_ink(under);
            return if contrast("#FFFFFF", &c) >= contrast("#1D1A14", &c) { "#FFFFFF" } else { "#1D1A14" }.into();
        }
        match ink {
            "text" | "" => self.text.clone(),
            "soft" => self.second.clone(),
            "one" => self.chart.one.clone(),
            "rest" => self.chart.rest.clone(),
            // Words in the colour of a bar.
            "down words" | "up words" => until(if ink == "up words" { &self.chart.up } else { &self.chart.down }, &self.text, 4.8, &self.grounds()),
            "down" => self.chart.down.clone(),
            "up" => self.chart.up.clone(),
            "hurts" => self.coral.clone(),
            _ => match ink.strip_prefix('s').and_then(|k| k.parse::<usize>().ok()) {
                Some(k) => self.chart.series[k].clone(),
                None => self.stroke(ink),
            },
        }
    }
    /// How a state or a colour looks in a legend: body, edge, shadow.
    pub fn chip(&self, what: &str) -> (String, String, String) {
        self.chips.get(what).cloned().unwrap_or_else(|| (self.tone(what)[..7].into(), String::new(), String::new()))
    }
    /// A light wash of a colour, for rows and columns.
    pub fn wash(&self, color: &str) -> String {
        format!("{}{}", &self.tone(color)[..7], if self.dark { "38" } else { "2E" })
    }

    /// What a box or a note wears. How far a thing is shows in its body, a colour is only a tint, and coral is for what hurts.
    pub fn body(&self, i: &Item) -> Body {
        let full = i.style == Style::Fill && i.color != "ink";
        let mut b = match i.state {
            Some(Status::Later) => self.later.clone(),
            Some(Status::Suggested) => self.accent.clone(),
            _ if i.kind == Kind::Box && i.style == Style::Fill && !full => self.accent.clone(),
            _ => self.plain.clone(),
        };
        if b.text.is_empty() {
            (b.text, b.second) = (self.text.clone(), self.second.clone());
        }
        let plain = !matches!(i.state, Some(Status::Later | Status::Suggested));
        b.dash = i.maybe || i.style == Style::Dashed || matches!(i.state, Some(Status::Later | Status::Partly));
        if b.dash && plain {
            (b.edge, b.width) = (self.later.edge.clone(), self.later.width);
        }
        if plain && !self.deep.base.is_empty() && (i.color != "ink" || full) {
            let (tone, d) = (self.tone(&i.color), &self.deep);
            (b.top, b.low) = (mix(&d.base, &tone, d.mix + 0.12), mix(&d.base, &tone, d.mix));
            b.edge = if b.dash { tone } else { format!("{}9E", &tone[..7]) };
            b.second = until(&mix(&b.text, &b.top, 0.2), &b.text, 4.5, &[&b.top, &b.low]);
            if full {
                let (c, ink) = self.strong(&i.color);
                (b.low, b.top) = (mix(&c, &self.text, 0.06), c);
                b.second = quiet_on(&ink, &b.top);
                b.text = ink;
            }
            (b.light, b.shadow) = (d.light.clone(), d.shadow.clone());
        } else if plain && full {
            let c = self.full(&i.color);
            (b.top, b.low) = (c.clone(), c.clone());
            b.text = self.full.text.clone();
            b.second = until(&mix(&self.full.text, &c, 0.2), &self.full.text, 4.5, &[&c]);
            b.edge = if b.dash { self.tone(&i.color) } else { self.full.edge.clone() };
        } else if plain && i.color != "ink" {
            let tone = self.tone(&i.color);
            (b.top, b.low) = (mix(&b.top, &tone, self.tint), mix(&b.low, &tone, self.tint));
            if !self.drawn || b.dash {
                b.edge = mix(&b.edge, &tone, 0.45);
            }
        }
        if self.hurting(i) {
            (b.edge, b.width) = (self.hurts.edge.clone(), self.hurts.width);
            if plain {
                b.shadow = self.hurts.shadow.clone();
            }
        }
        // What somebody said of this one alone. The depth of the look stays, and the words can always be read.
        if i.fill == "none" || i.is_plain() && i.fill.is_empty() {
            (b.top, b.low, b.light, b.shadow) = (String::new(), String::new(), String::new(), vec![]);
            (b.text, b.second) = (self.text.clone(), self.second.clone());
        } else if !i.fill.is_empty() {
            let c = self.own(&i.fill, false);
            (b.top, b.low) = (c.clone(), c.clone());
            let c = c[..7].to_string();
            b.text = ink_on(&c).into();
            b.second = quiet_on(&b.text, &c);
            if !self.hurting(i) && !self.drawn {
                b.edge = mix(&c, &b.text, 0.18);
            }
        }
        if let Some(p) = crate::free::Pen::of(&i.line) {
            (b.edge, b.width, b.dash) = (self.own(&p.color, true), p.width, !p.dash.is_empty());
        } else if i.line == "none" || i.is_plain() {
            b.edge = "#00000000".into();
        }
        b
    }
    /// A pane with things on it, such as a section: above, below, and its edge.
    pub fn pane(&self, color: &str) -> (String, String, String) {
        let d = &self.deep;
        if d.base.is_empty() {
            let edge = if color == "ink" { self.section.edge.clone() } else { format!("{}{}", &self.tone(color)[..7], if self.drawn { "" } else { "A6" }) };
            return (self.section.fill.clone(), self.section.fill.clone(), edge);
        }
        if color == "ink" {
            return (d.pan.clone(), d.pan.clone(), d.edge.clone());
        }
        let tone = self.tone(color);
        (format!("{}26", &tone[..7]), format!("{}0F", &tone[..7]), format!("{}73", &tone[..7]))
    }
    pub fn hurting(&self, i: &Item) -> bool {
        i.meaning == Some(Meaning::Pain) && i.done != Some(true)
    }
    /// The round badge at the corner of an item.
    pub fn badge(&self, i: &Item) -> Badge {
        let mut b = if self.hurting(i) { self.badge_hurts.clone() } else if i.state == Some(Status::Later) { self.badge_later.clone() } else { self.badge.clone() };
        b.shadow = self.badge.shadow.clone();
        if i.color != "ink" && !self.hurting(i) {
            b.ink = until(&self.tone(&i.color), if self.dark { "#000000" } else { &self.text }, 3.0, &[&b.back]);
        }
        b
    }
    /// The letters for some words, and how much larger or smaller they are than those lines are broken with.
    pub fn face(&self, font: Font, role: Role, bold: bool) -> (&'static Face, f64) {
        let (face, size, _) = self.face_at(font, role, bold);
        (face, size)
    }
    /// The same, with how much lower they stand, in letter sizes.
    pub fn face_at(&self, font: Font, role: Role, bold: bool) -> (&'static Face, f64, f64) {
        if font != Font::Plain {
            return (crate::look::plain_face(font, role, bold), 1.0, 0.0);
        }
        let word = match role {
            _ if bold && !matches!(role, Role::Name | Role::Hurts) => "bold",
            Role::Name => "name",
            Role::Under => "under",
            Role::Words => "words",
            Role::Heading => "heading",
            Role::Label => "label",
            Role::Head => "head",
            Role::Hurts => "hurts",
        };
        match &self.letters[word] {
            Letter::Usual(name, size) => (face(name), *size, 0.0),
            Letter::Lower(name, size, down) => (face(name), *size, *down),
        }
    }
}

#[cfg(test)]
pub const ALL: [&str; 3] = ["day", "night", "notebook"];
/// What the page has to come to as well.
#[cfg(test)]
pub fn table(items: &[Item]) -> serde_json::Value {
    let colors = crate::look::look().colors.iter().cloned().chain(["#8A5A36".into(), "#D6508F".into()]).collect::<Vec<String>>();
    let of = |look: &str| {
        let p = paint(look);
        let inks: serde_json::Map<_, _> = colors.iter().map(|c| (c.clone(), serde_json::json!([p.tone(c), p.words(c), p.stroke(c), p.full(c), p.wash(c)]))).collect();
        let worn: Vec<_> = items.iter().map(|i| serde_json::json!([p.body(i), p.badge(i)])).collect();
        serde_json::json!({ "inks": inks, "worn": worn })
    };
    ALL.iter().map(|l| (l.to_string(), of(l))).collect::<serde_json::Map<_, _>>().into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::look;

    /// A colour that lets something through, on what is behind it.
    fn over(a: &str, b: &str) -> String {
        let k = if a.len() > 7 { u8::from_str_radix(&a[7..9], 16).unwrap() as f64 / 255.0 } else { 1.0 };
        mix(b, &a[..7], k)
    }

    #[test]
    fn words_can_be_read_in_every_look() {
        let mut bad = vec![];
        for name in ALL {
            let p = paint(name);
            let mut least = |what: String, a: &str, b: &str, least: f64| {
                let c = contrast(a, b);
                if c < least {
                    bad.push(format!("{name}: {what} {a} on {b} is {c:.2}, not {least}"));
                }
            };
            for g in p.grounds() {
                for (what, c) in [("words", &p.text), ("labels", &p.label), ("the head of a table", &p.head), ("what hurts", &p.coral)] {
                    least(what.into(), c, g, 4.5);
                }
                least("an arrow".into(), &p.line, g, 3.0);
                for c in &look().colors {
                    least(format!("{c} words"), &p.words(c), g, 4.5);
                    least(format!("{c} arrow"), &p.stroke(c), g, 3.0);
                }
            }
            for color in &look().colors {
                for style in [Style::Outline, Style::Fill, Style::Dashed] {
                    for state in [None, Some(Status::Partly), Some(Status::Later), Some(Status::Suggested)] {
                        for meaning in [None, Some(Meaning::Pain)] {
                            let i = Item { color: color.clone(), style, state, meaning, ..Item::new("i", Kind::Box) };
                            let b = p.body(&i);
                            for g in p.grounds() {
                                // Words stand in the middle, where both ends of the gradient meet.
                                let back = if b.top.is_empty() { g.to_string() } else { mix(&over(&b.top, g), &over(&b.low, g), 0.5) };
                                least(format!("a name, {color} {style:?} {state:?}"), &b.text, &back, 4.5);
                                least(format!("a second line, {color} {style:?} {state:?}"), &b.second, &back, 4.5);
                            }
                        }
                    }
                }
            }
        }
        bad.dedup();
        assert!(bad.is_empty(), "{} \n{}", bad.len(), bad.join("\n"));
        assert!(std::ptr::eq(paint(""), paint("metro light crosses")) && paint("paper-dark").dark && paint("notebook").drawn);
    }
}
