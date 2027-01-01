//! The palettes of a whole board: seven with a name, and one from any colour somebody picks. A palette is a few colours. The rest of
//! a look follows from them here, and the page gets it ready made.

use crate::paint::{Paint, contrast, mix};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// What a palette is made of.
#[derive(Clone, Debug)]
struct Few {
    name: String,
    dark: bool,
    /// The ground, and two clouds of light on it: above at the right, and below at the left.
    ground: String,
    clouds: [(f64, f64, f64, f64, String); 2],
    ink: String,
    dim: String,
    /// A pane on the ground and its edge, both let the ground through.
    pan: String,
    edge: String,
    /// What the bodies are mixed from, and how much of a colour is in them.
    base: String,
    mix: f64,
    /// The small pill on an arrow, and its words.
    pill: String,
    pill_ink: String,
    /// orange, blue, violet, green, teal, yellow, red.
    tones: [String; 7],
}
pub const NAMES: &[&str] = &["night", "black", "day", "sunset", "forest", "ocean", "sand"];
const TONES: [&str; 7] = ["orange", "blue", "violet", "green", "teal", "yellow", "red"];

#[allow(clippy::too_many_arguments)]
fn few(name: &str, ground: &str, clouds: [(f64, f64, f64, f64, &str); 2], ink: &str, dim: &str, pan: &str, edge: &str, base: &str, mix: f64, pill: [&str; 2], tones: [&str; 7]) -> Few {
    let s = str::to_string;
    Few {
        name: s(name), dark: contrast(ground, "#FFFFFF") > contrast(ground, "#000000"), ground: s(ground), clouds: clouds.map(|c| (c.0, c.1, c.2, c.3, s(c.4))), ink: s(ink), dim: s(dim), pan: s(pan), edge: s(edge),
        base: s(base), mix, pill: s(pill[0]), pill_ink: s(pill[1]), tones: tones.map(s),
    }
}
fn named(name: &str) -> Option<Few> {
    let (above, below) = ((0.85, 0.0, 0.9, 0.6), (0.0, 1.0, 0.8, 0.6));
    let at = |p: (f64, f64, f64, f64), c| (p.0, p.1, p.2, p.3, c);
    Some(match name {
        "night" => few(name, "#0F1224", [at(above, "#2B2F6B"), at(below, "#123C4A")], "#F3F4FB", "#A6ABC8", "#FFFFFF0D", "#FFFFFF1C", "#141833", 0.26, ["#F7D65A", "#2A2205"],
            ["#FFB457", "#6EA8FF", "#B793FF", "#4FD8A0", "#46CFE0", "#F7D65A", "#FF8B80"]),
        "black" => few(name, "#040508", [at(above, "#0D0F1C"), at(below, "#07110F")], "#F3F4FB", "#A6ABC8", "#FFFFFF0B", "#FFFFFF1F", "#0C0E16", 0.26, ["#F7D65A", "#2A2205"],
            ["#FFB457", "#6EA8FF", "#B793FF", "#4FD8A0", "#46CFE0", "#F7D65A", "#FF8B80"]),
        "day" => few(name, "#FBFAF8", [at(above, "#E3E6FF"), at(below, "#FFE9DA")], "#1D2140", "#5F6585", "#FFFFFFB8", "#1D214018", "#FFFFFF", 0.13, ["#2A2F5C", "#FFFFFF"],
            ["#E8851C", "#3D74E8", "#8A55E0", "#179A68", "#0F97AB", "#B98A00", "#DB4C3F"]),
        "sunset" => few(name, "#2A1030", [at((0.9, 0.0, 0.9, 0.6), "#A8325E"), at((0.0, 1.0, 0.9, 0.7), "#5E2A35")], "#FFF3EC", "#DDB0BA", "#FFFFFF10", "#FFFFFF22", "#36143A", 0.28, ["#FFD98A", "#3B1230"],
            ["#FFC15E", "#FF8A6B", "#FF6FA5", "#FFD9A0", "#E88CFF", "#FFE27A", "#FF7A7A"]),
        "forest" => few(name, "#0D211B", [at(above, "#1F5A46"), at(below, "#4D4A1C")], "#EEF7EE", "#9DBDAC", "#FFFFFF0D", "#FFFFFF1C", "#12302A", 0.26, ["#E9F5C8", "#1C3010"],
            ["#E8B44C", "#5FC9A4", "#A9D468", "#7FE0C4", "#8CC7E8", "#F0DD7A", "#F08C6C"]),
        "ocean" => few(name, "#07202E", [at(above, "#0E5A74"), at(below, "#1B2E66")], "#EAF6FB", "#9BBBCB", "#FFFFFF0D", "#FFFFFF1E", "#0B2B3D", 0.27, ["#FFC9A3", "#3A1C0A"],
            ["#FFA96B", "#5CC4F5", "#9DA8FF", "#5FE0C0", "#3FD3E6", "#FFE08A", "#FF8F86"]),
        "sand" => few(name, "#F6EFE3", [at(above, "#F9DCC4"), at(below, "#E4E8CF")], "#33261A", "#74624F", "#FFFDF8C4", "#33261A1C", "#FFFBF4", 0.15, ["#6B3E26", "#FFF6EA"],
            ["#D9772B", "#3F7CAC", "#8C5A9E", "#5B8C3A", "#2F8F86", "#B8860B", "#C44D3C"]),
        _ => return None,
    })
}

// One colour is enough

/// Light, strength and direction of a colour, as the eye sees them (Oklch).
fn seen(hex: &str) -> (f64, f64, f64) {
    let c = |k: usize| { let v = u8::from_str_radix(&hex[k..k + 2], 16).unwrap_or(0) as f64 / 255.0; if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } };
    let (r, g, b) = (c(1), c(3), c(5));
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    let (a, d) = (1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s, 0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s);
    (0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s, a.hypot(d), d.atan2(a).to_degrees().rem_euclid(360.0))
}
/// The other way round. A colour that no screen has gets weaker until it has one.
fn hex(light: f64, strong: f64, way: f64) -> String {
    let mut strong = strong;
    loop {
        let (a, b) = (strong * way.to_radians().cos(), strong * way.to_radians().sin());
        let l = (light + 0.3963377774 * a + 0.2158037573 * b).powi(3);
        let m = (light - 0.1055613458 * a - 0.0638541728 * b).powi(3);
        let s = (light - 0.0894841775 * a - 1.2914855480 * b).powi(3);
        let rgb = [4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s, -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s, -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s];
        if strong < 0.002 || rgb.iter().all(|v| (-0.0005..=1.0005).contains(v)) {
            let c = rgb.map(|v| { let v = v.clamp(0.0, 1.0); ((if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }) * 255.0).round() as u8 });
            return format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]);
        }
        strong *= 0.94;
    }
}
/// A palette around one colour: a light one makes a light board, a dark or strong one a dark board.
fn around(color: &str) -> Few {
    let (light, strong, way) = seen(color);
    let grey = strong < 0.02;
    let s = |much: f64| if grey { 0.0 } else { much * (strong / 0.12).clamp(0.35, 1.2) };
    let dark = light < 0.78;
    let tone = |turn: f64| hex(if dark { 0.8 } else { 0.58 }, if grey { 0.09 } else { 0.135 }, if grey { 60.0 + turn } else { way + turn });
    // The colour itself comes first, the others stand around it and far enough apart.
    let tones = [tone(48.0), tone(0.0), tone(-48.0), tone(105.0), tone(-100.0), tone(165.0), hex(if dark { 0.75 } else { 0.57 }, 0.16, 25.0)];
    let (above, below) = ((0.85, 0.0, 0.9, 0.6), (0.0, 1.0, 0.8, 0.6));
    let f = |p: (f64, f64, f64, f64), c: String| (p.0, p.1, p.2, p.3, c);
    if dark {
        Few {
            name: color.to_uppercase(), dark, ground: hex(0.2, s(0.045), way), clouds: [f(above, hex(0.38, s(0.11), way)), f(below, hex(0.33, s(0.07), way - 70.0))], ink: hex(0.975, s(0.008), way), dim: hex(0.77, s(0.035), way),
            pan: "#FFFFFF0D".into(), edge: "#FFFFFF1E".into(), base: hex(0.245, s(0.05), way), mix: 0.27, pill: hex(0.89, 0.1, way + 165.0), pill_ink: hex(0.25, 0.05, way + 165.0), tones,
        }
    } else {
        Few {
            name: color.to_uppercase(), dark, ground: hex(0.975, s(0.012), way), clouds: [f(above, hex(0.91, s(0.06), way)), f(below, hex(0.93, s(0.045), way + 80.0))], ink: hex(0.26, s(0.05), way), dim: hex(0.49, s(0.04), way),
            pan: "#FFFFFFB8".into(), edge: format!("{}1A", hex(0.26, s(0.05), way)), base: "#FFFFFF".into(), mix: 0.14, pill: hex(0.36, s(0.09), way), pill_ink: "#FFFFFF".into(), tones,
        }
    }
}

/// A palette by its name, or `#rrggbb`. `None` if there is no such one.
pub fn read(words: &str) -> Option<String> {
    let w = words.trim().to_lowercase();
    if NAMES.contains(&w.as_str()) {
        return Some(w);
    }
    crate::model::read_color(&json!(w)).ok().filter(|c| c.starts_with('#') && c.len() == 7).map(|c| c.to_uppercase())
}

/// Everything a look says, from these few.
fn whole(f: &Few) -> Value {
    static ALL: OnceLock<Value> = OnceLock::new();
    let all = ALL.get_or_init(|| serde_json::from_str(include_str!("../shared/looks.json")).unwrap());
    let mut v = all[if f.dark { "night" } else { "day" }].clone();
    let veil = |c: &str, much: &str| format!("{}{much}", &c[..7]);
    let mut put = |k: &str, x: Value| { v[k] = x; };
    put("name", json!(f.name));
    put("dark", json!(f.dark));
    put("board", json!(f.ground));
    put("fade", json!([]));
    put("clouds", json!(f.clouds.iter().map(|(x, y, w, h, c)| json!([x, y, w, h, 0.7, c])).collect::<Vec<_>>()));
    put("dots", json!(veil(&f.ink, if f.dark { "14" } else { "12" })));
    // Quiet words can be read on every ground, also where a cloud and a pane lie on each other.
    let pane = u8::from_str_radix(&f.pan[7..9], 16).unwrap_or(0) as f64 / 255.0;
    let grounds: Vec<String> = [&f.ground, &f.clouds[0].4, &f.clouds[1].4].iter().flat_map(|g| [g.to_string(), mix(g, &f.pan[..7], pane)]).collect();
    let dim = crate::paint::until(&f.dim, &f.ink, 4.7, &grounds.iter().map(String::as_str).collect::<Vec<_>>());
    for (k, c) in [("text", &f.ink), ("second", &dim), ("label", &dim), ("head", &dim)] {
        put(k, json!(c));
    }
    put("line", json!(mix(&f.ink, &f.ground, 0.34)));
    put("rule", json!(veil(&f.ink, "24")));
    put("under_head", json!(veil(&f.ink, "33")));
    put("between", json!(veil(&f.ink, "17")));
    put("coral", json!(f.tones[6]));
    put("me", json!(f.tones[1]));
    put("arrow", json!(2.4));
    put("radius", json!(13));
    put("angle", json!(135));
    let shadow = if f.dark { json!([[4, 14, 0, "#00000026"]]) } else { json!([[4, 14, -2, veil(&f.ink, "1A")]]) };
    let light = if f.dark { "#FFFFFF24" } else { "#FFFFFFA0" };
    put("section", json!({ "edge": f.edge, "width": 1.3, "radius": 19, "fill": f.pan }));
    put("box", json!({ "top": f.pan, "low": f.pan, "edge": f.edge, "width": 1.3, "light": "", "shadow": [] }));
    put("later", json!({ "top": "", "low": "", "edge": veil(&f.dim, "A0"), "width": 1.4, "light": "", "shadow": [], "text": dim, "second": dim }));
    let accent = &f.pill;
    put("accent", json!({ "top": accent, "low": accent, "edge": accent, "width": 1.0, "light": "", "shadow": shadow, "text": f.pill_ink, "second": f.pill_ink }));
    put("hurts", json!({ "edge": f.tones[6], "width": 1.6, "shadow": [[0, 18, -8, veil(&f.tones[6], "70")]] }));
    put("full", json!({ "to": f.base, "share": 0.5, "text": f.ink, "edge": light }));
    put("badge", json!({ "back": f.ink, "ink": f.ground, "ring": "", "shadow": [3, 7, -2, "#00000040"] }));
    put("badge_hurts", json!({ "back": f.tones[6], "ink": if f.dark { &f.base } else { "#FFFFFF" }, "ring": "" }));
    put("badge_later", json!({ "back": mix(&f.ground, &f.ink, 0.12), "ink": f.dim, "ring": veil(&f.ink, "2E") }));
    put("chips", json!({ "works": [mix(&f.base, &f.ink, 0.2), veil(&f.ink, "40"), ""], "partly": [mix(&f.base, &f.ink, 0.2), veil(&f.ink, "80"), ""], "suggested": [accent, "", ""], "later": ["", veil(&f.ink, "66"), ""], "hurts": [f.tones[6], "", ""] }));
    put("chart", json!({ "series": [f.tones[1], f.tones[0], f.tones[3], f.tones[2], f.tones[4], f.tones[5]], "one": f.tones[3], "rest": mix(&f.ground, &f.ink, 0.34), "down": f.tones[6], "up": f.tones[3], "round": 4 }));
    put("patch", json!(mix(&f.ground, &f.ink, 0.05)));
    let mut tones = serde_json::Map::from_iter([("ink".to_string(), json!(mix(&f.ink, &f.ground, 0.34)))]);
    TONES.iter().zip(&f.tones).for_each(|(n, c)| { tones.insert(n.to_string(), json!(c)); });
    put("tones", Value::Object(tones));
    put("tint", json!(f.mix));
    put("deep", json!({ "base": f.base, "mix": f.mix, "pan": f.pan, "edge": f.edge, "light": light, "shadow": shadow, "pill": f.pill, "pill_ink": f.pill_ink }));
    let (glass, panel) = (mix(&f.ground, &f.ink, if f.dark { 0.13 } else { 0.0 }), mix(&f.ground, &f.ink, if f.dark { 0.08 } else { 0.0 }));
    let (glass, panel) = if f.dark { (glass, panel) } else { ("#FFFFFF".to_string(), mix("#FFFFFF", &f.ground, 0.4)) };
    v["ui"]["glass"] = json!(format!("linear-gradient(170deg,{glass}E6,{panel}E6)"));
    v["ui"]["panel"] = json!(format!("linear-gradient(170deg,{glass}F7,{panel}F7)"));
    v["ui"]["accent"] = json!(format!("linear-gradient(170deg,{accent},{accent})"));
    v["ui"]["accent_text"] = json!(f.pill_ink);
    v["ui"]["hover"] = json!(veil(&f.ink, "14"));
    v["ui"]["faint"] = json!(veil(&f.ink, "2B"));
    v
}

/// The whole look of a palette, for the page.
pub fn value(name: &str) -> Value {
    whole(&named(name).unwrap_or_else(|| around(&read(name).unwrap_or("#5B9DFF".into()))))
}
/// The same for pictures. Made once for each.
pub fn paint(name: &str) -> &'static Paint {
    static ALL: OnceLock<Mutex<HashMap<String, &'static Paint>>> = OnceLock::new();
    let mut all = ALL.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    // Somebody who drags over a wheel of colours makes many. After some hundred they all get the same place again.
    if all.len() > 400 && !all.contains_key(name) {
        return crate::paint::paint("day");
    }
    all.entry(name.into()).or_insert_with(|| Box::leak(Box::new(serde_json::from_value(value(name)).expect("a palette is a look"))))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_colour_comes_back_as_it_was() {
        for c in ["#0F1224", "#FFB457", "#808080", "#FFFFFF", "#000000", "#3D74E8"] {
            let (l, s, w) = seen(c);
            let back = hex(l, s, w);
            let far: i32 = [1, 3, 5].iter().map(|k| (i32::from_str_radix(&c[*k..k + 2], 16).unwrap() - i32::from_str_radix(&back[*k..k + 2], 16).unwrap()).abs()).max().unwrap();
            assert!(far <= 2, "{c} {back}");
        }
    }
}
