//! The parts of a neural network: a layer as a plate seen from the side, a block of several steps with stripes on its
//! front, and the neurons of a plain network. The higher a plate, the larger its picture, and the thicker, the more
//! channels it has. `web/src/layers.ts` draws the same.

use super::{by_hand, n, seed, through};
use crate::model::{Item, Kind, Rect, Shape};
use crate::paint::{Body, Paint, brightness, mix};
use crate::rich;
use crate::route::Point;
use std::fmt::Write;

/// How far a plate goes back and up for each pixel of its height.
const BACK: f64 = 0.36;
const UP: f64 = 0.17;
/// More of them than that are only a number at the corner.
const MOST: u32 = 12;
/// Between the picture and the words below it.
const GAP: f64 = 6.0;
/// How high the picture is when nobody has said so, and how small it may get.
pub const USUAL: f64 = 96.0;
const LEAST: f64 = 12.0;

pub fn is(i: &Item) -> bool {
    i.kind == Kind::Box && matches!(i.shape, Shape::Layer | Shape::Block | Shape::Neurons)
}

/// The words may be wider than the picture, for a plate is thin.
pub fn room(i: &Item) -> f64 {
    i.w.max(120.0)
}
/// What the words take away from the height.
pub fn below(i: &Item) -> f64 {
    if i.text.trim().is_empty() { 0.0 } else { rich::height(&rich::rows(i, room(i))) + GAP }
}
/// Space between the edge and the words, as `look::insets` has it.
pub fn insets(i: &Item) -> (f64, f64, f64) {
    ((i.w - room(i)) / 2.0, (i.h - below(i)).max(LEAST) + GAP, 0.0)
}
pub fn height_for(i: &Item) -> f64 {
    (below(i) + LEAST * 2.0).ceil()
}
/// How wide it is when nobody has said so: thin plates, or neurons in three columns.
pub fn usual_width(i: &Item) -> f64 {
    if i.shape == Shape::Neurons { USUAL } else { USUAL / (1.0 + UP) * BACK + 10.0 * f64::from(2 * i.times.clamp(1, MOST) - 1) }
}

pub struct Plates {
    pub high: f64,
    pub thick: f64,
    pub back: f64,
    pub up: f64,
    pub count: u32,
}
/// As many plates as there are layers. Each is as thick as the gap to the next.
pub fn plates(w: f64, h: f64, times: u32) -> Plates {
    let count = times.clamp(1, MOST);
    let parts = f64::from(2 * count - 1);
    let back = (h / (1.0 + UP) * BACK).min(w - 2.0 * parts).max(0.0);
    let up = back * UP / BACK;
    Plates { high: h - up, thick: (w - back) / parts, back, up, count }
}

/// The dots of a plain network, column by column from its corner, and how large they are.
pub fn neurons(w: f64, h: f64) -> (Vec<Vec<Point>>, f64) {
    let columns = (w / h * 2.4 + 1.0).round().clamp(3.0, 8.0);
    let most = (h / 26.0).round().clamp(4.0, 9.0);
    let r = (h / most * 0.31).min(w / (columns - 1.0) * 0.28);
    let column = |k: f64| {
        let many = if k == 0.0 || k == columns - 1.0 { most - 1.0 } else { most };
        let x = r + 1.0 + (w - 2.0 * r - 2.0) * k / (columns - 1.0);
        (0..many as usize).map(|j| (x, h / 2.0 + (j as f64 - (many - 1.0) / 2.0) * h / most)).collect()
    };
    ((0..columns as usize).map(|k| column(k as f64)).collect(), r)
}

pub fn draw(out: &mut String, i: &Item, r: &Rect, b: &Body, paint: &Paint) {
    let r = Rect { h: (r.h - below(i)).max(LEAST), ..*r };
    let base = if b.top.is_empty() { b.edge.as_str() } else { b.top.as_str() };
    // Lines on a plate are lighter than it, and darker on a light one.
    let light = brightness(base) > 0.6;
    let (line, dash) = (if light { "#000000" } else { "#FFFFFF" }, if b.dash { " stroke-dasharray=\"6 5\"" } else { "" });
    let shade = |to: &str, share: f64| if b.top.is_empty() { "none".to_string() } else { mix(&b.top, to, share) };
    if i.shape == Shape::Neurons {
        let (columns, dot) = neurons(r.w, r.h);
        let mut d = String::new();
        for pair in columns.windows(2) {
            for p in &pair[0] {
                for q in &pair[1] {
                    let _ = write!(d, "M{} {}L{} {}", n(r.x + p.0), n(r.y + p.1), n(r.x + q.0), n(r.y + q.1));
                }
            }
        }
        let _ = write!(out, "<path d=\"{d}\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.3\" stroke-opacity=\"0.5\"/>", mix(base, line, 0.3));
        for (x, y) in columns.iter().flatten() {
            let _ = write!(out, "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"{dash}/>", n(r.x + x), n(r.y + y), n(dot), shade("#FFFFFF", 0.0), b.edge, b.width);
        }
        return;
    }
    let p = plates(r.w, r.h, i.times);
    let (top, low, grid) = (r.y + p.up, r.y + p.up + p.high, mix(base, line, 0.35));
    for k in 0..p.count {
        let x = r.x + f64::from(k) * 2.0 * p.thick;
        let (right, far) = (x + p.thick, x + p.thick + p.back);
        let mut side = |part: f64, points: [Point; 4], fill: String| {
            let d = if paint.drawn { through(&by_hand(&[&points[..], &points[..1]].concat(), true, seed(&i.id) + f64::from(k) * 7.0 + part, 0.8), true) } else { through(&points, true) };
            let _ = write!(out, "<path d=\"{d}\" fill=\"{fill}\" stroke=\"{}\" stroke-width=\"{}\" stroke-linejoin=\"round\"{dash}/>", b.edge, b.width);
        };
        side(0.0, [(right, top), (far, top - p.up), (far, low - p.up), (right, low)], shade("#000000", if light { 0.14 } else { 0.38 }));
        side(1.0, [(x, top), (x + p.back, top - p.up), (far, top - p.up), (right, top)], shade("#FFFFFF", 0.34));
        side(2.0, [(x, top), (right, top), (right, low), (x, low)], shade("#FFFFFF", 0.0));
        let cells = (p.high / 24.0).round().max(3.0);
        let mut d = String::new();
        for j in 1..cells as u32 {
            let t = f64::from(j) / cells;
            let _ = write!(d, "M{0} {1}V{2}M{3} {4}L{5} {6}", n(right + p.back * t), n(top - p.up * t), n(low - p.up * t), n(right), n(top + p.high * t), n(far), n(top - p.up + p.high * t));
        }
        let _ = write!(out, "<path d=\"{d}\" fill=\"none\" stroke=\"{grid}\" stroke-width=\"1.1\" stroke-opacity=\"0.55\"/>");
        if i.shape == Shape::Block {
            let many = (p.high / 9.0).round().clamp(3.0, 9.0);
            let lean = (p.high / many * 0.4).min(4.0);
            let mut d = String::new();
            for j in 1..many as u32 {
                let y = top + p.high * f64::from(j) / many;
                let _ = write!(d, "M{} {}L{} {}", n(x), n(y + lean), n(right), n(y - lean));
            }
            let _ = write!(out, "<path d=\"{d}\" fill=\"none\" stroke=\"{line}\" stroke-width=\"2\" stroke-opacity=\"0.75\"/>");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plates_fill_their_box_from_edge_to_edge() {
        for (w, h, times) in [(40.0, 117.0, 1), (200.0, 117.0, 6), (20.0, 300.0, 1), (60.0, 300.0, 12), (500.0, 40.0, 40)] {
            let p = plates(w, h, times);
            assert!((f64::from(2 * p.count - 1) * p.thick + p.back - w).abs() < 1e-9, "{w} x {h}");
            assert!((p.high + p.up - h).abs() < 1e-9 && p.thick >= 1.9, "{w} x {h}: {}", p.thick);
        }
        assert_eq!(plates(200.0, 117.0, 40).count, 12);
    }

    #[test]
    fn neurons_stay_in_their_box() {
        for (w, h) in [(60.0, 74.0), (146.0, 152.0), (400.0, 90.0)] {
            let (columns, r) = neurons(w, h);
            assert!((3..=8).contains(&columns.len()));
            assert!(columns.iter().flatten().all(|(x, y)| *x >= r && *x <= w - r && *y >= r && *y <= h - r), "{w} x {h}");
        }
    }
}
