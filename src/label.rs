//! The words of arrows on a compact board: none lies on another one, on the head of an arrow, on a thing or on a name. Where a label is already
//! free it stays. For the others all places along the arrow are tried. What finds none is said, and the layout (`compact.rs`) makes room.
//! The page does the same in `web/src/label.ts`, and a test keeps the two equal.

use crate::look;
use crate::model::{Board, Heads, Item, Kind, Rect};
use crate::route::{Point, Route};
use std::collections::{BTreeMap, BTreeSet};

/// How long and how wide the head of an arrow is, with a little air.
const HEAD: (f64, f64) = (14.0, 7.0);
/// So far beside its line a label stands.
const BESIDE: f64 = 9.0;

/// Places beside a point of the line: at both sides, then more and more on it, and in the end away from it, which is better than on something.
const PLACES: usize = 81;
/// What it costs to stand away from its line. From here on the layout makes room.
const FAR: f64 = 400.0;
fn place_beside(k: usize, half: f64) -> f64 {
    let sign = if k % 2 == 0 { 1.0 } else { -1.0 };
    match k {
        0 | 1 => sign * (half + BESIDE),
        2 | 3 => sign * half * 0.7,
        4 | 5 => sign * half * 0.4,
        6 => 0.0,
        _ => -sign * (half + BESIDE + 10.0 * ((k - 5) / 2) as f64),
    }
}

/// The heads of an arrow.
pub fn heads(a: &Item, points: &[Point]) -> Vec<Rect> {
    let head = |tip: Point, from: Point| {
        let (dx, dy) = (from.0 - tip.0, from.1 - tip.1);
        if dx.abs() >= dy.abs() { Rect::new(if dx > 0.0 { tip.0 } else { tip.0 - HEAD.0 }, tip.1 - HEAD.1, HEAD.0, HEAD.1 * 2.0) } else { Rect::new(tip.0 - HEAD.1, if dy > 0.0 { tip.1 } else { tip.1 - HEAD.0 }, HEAD.1 * 2.0, HEAD.0) }
    };
    let n = points.len();
    if n < 2 { return vec![] }
    match a.heads {
        Heads::None => vec![],
        Heads::End => vec![head(points[n - 1], points[n - 2])],
        Heads::Both => vec![head(points[n - 1], points[n - 2]), head(points[0], points[1])],
    }
}
fn around(c: Point, l: &look::Label) -> Rect {
    Rect::new(c.0 - l.w / 2.0, c.1 - l.h / 2.0, l.w, l.h)
}

/// Whose words have no free place, and whose lie on the line of another arrow.
#[derive(Clone, Default, Debug)]
pub struct Crowd {
    pub stuck: BTreeSet<String>,
    pub crossed: BTreeSet<String>,
}
/// Finds a free place for each label that has none.
pub fn settle(board: &Board, routes: &mut BTreeMap<String, Route>) -> Crowd {
    let mut left = Crowd::default();
    let mine: Vec<(String, look::Label)> = routes.keys().filter_map(|id| { let a = board.get(id)?; Some((id.clone(), look::label(a).filter(|_| a.snug)?)) }).collect();
    if mine.is_empty() {
        return left;
    }
    let framed = |i: &Item| i.kind == Kind::Section || board.walls.contains(&i.id);
    let solids: Vec<&Item> = board.solids().filter(|i| i.w > 0.0 && (i.kind != Kind::Section || !i.text.is_empty()) && !matches!(i.kind, Kind::Pen | Kind::Legend) && !board.pieces.contains_key(&i.id)).collect();
    let tips: Vec<Rect> = routes.iter().filter_map(|(id, r)| Some(heads(board.get(id)?, &r.points))).flatten().collect();
    // What it may not lie on, and what only its own arrow may take it over.
    let walls = |a: &Item| -> (Vec<Rect>, Vec<(Rect, bool)>) {
        let end = |e: &Option<String>| e.as_deref().and_then(|e| board.get(e));
        let (f, t) = (end(&a.from), end(&a.to));
        let own = |i: &Item| [f, t].into_iter().flatten().any(|e| board.pieces.get(&e.id) == Some(&i.id));
        let mut things: Vec<Rect> = solids.iter().filter(|i| !framed(i) && !own(i)).map(|i| i.rect()).collect();
        // The line of a name goes to the right end, where its numbers stand.
        things.extend(solids.iter().filter(|i| framed(i) && !i.text.trim().is_empty()).map(|i| if board.walls.contains(&i.id) { look::wall_name(i) } else { let n = crate::snug::name_room(i); Rect::new(n.x, n.y, (i.x + i.w - crate::snug::PAD - n.x).max(n.w), n.h) }));
        things.extend(tips.iter().copied());
        let frames = solids.iter().filter(|i| framed(i)).map(|i| {
            let r = i.rect();
            let within = |e: Option<&Item>| e.is_some_and(|e| e.id != i.id && r.contains(&e.rect()));
            (r, within(f) != within(t))
        }).collect();
        (things, frames)
    };
    let hits = |r: &Rect, things: &[Rect], frames: &[(Rect, bool)], taken: &[Rect]| {
        let r = r.grow(1.0);
        things.iter().chain(taken).filter(|o| o.touches(&r)).count() + frames.iter().filter(|(o, crossed)| !crossed && o.touches(&r) && !o.contains(&r)).count()
    };
    let line = |a: &Point, b: &Point| Rect::new(a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs()).grow(1.0);
    let ids: Vec<String> = mine.iter().map(|m| m.0.clone()).collect();
    let mut taken: Vec<Rect> = vec![];
    let mut later = vec![];
    for (id, l) in mine {
        let (things, frames) = walls(board.get(&id).unwrap());
        let r = around(routes[&id].label, &l);
        if hits(&r, &things, &frames, &taken) == 0 { taken.push(r) } else { later.push((id, l, things, frames)) }
    }
    for (id, l, things, frames) in later {
        let points = routes[&id].points.clone();
        let near = Rect::around(&points.iter().map(|p| Rect::new(p.0, p.1, 0.0, 0.0)).collect::<Vec<_>>()).unwrap().grow(l.w + l.h + 20.0 + 5.0 * PLACES as f64);
        let things: Vec<Rect> = things.into_iter().filter(|o| o.touches(&near)).collect();
        let lines: Vec<(Point, Point)> = routes.iter().filter(|(o, _)| **o != id).flat_map(|(_, r)| r.points.windows(2).map(|w| (w[0], w[1])).collect::<Vec<_>>()).collect();
        let long = points.windows(2).map(|w| (w[0].0 - w[1].0).abs() + (w[0].1 - w[1].1).abs()).fold(1.0, f64::max);
        let (mut best, mut place) = (f64::INFINITY, routes[&id].label);
        for w in points.windows(2) {
            let (p, q) = (w[0], w[1]);
            let (dx, dy) = ((p.0 - q.0).abs(), (p.1 - q.1).abs());
            let flat = dx > dy;
            let half = if flat { l.h / 2.0 } else { l.w / 2.0 };
            for step in 0..19 {
                // From the middle to both ends.
                let t = 0.5 + 0.05 * f64::from((step + 1) / 2) * if step % 2 == 0 { 1.0 } else { -1.0 };
                for (k, by) in (0..PLACES).map(|k| (k, place_beside(k, half))) {
                    let away = by;
                    let c = (p.0 + (q.0 - p.0) * t + if flat { 0.0 } else { away }, p.1 + (q.1 - p.1) * t + if flat { away } else { 0.0 });
                    let mut cost = (1.0 - (dx + dy) / long) * 30.0 + (t - 0.5).abs() * 40.0 + k as f64 * 4.0 + if k > 6 { FAR } else { 0.0 };
                    if cost >= best { continue }
                    let r = around(c, &l);
                    let r1 = r.grow(1.0);
                    cost += 1000.0 * hits(&r, &things, &frames, &taken) as f64;
                    cost += 60.0 * frames.iter().filter(|(o, crossed)| *crossed && o.touches(&r1) && !o.contains(&r1)).count() as f64;
                    cost += 120.0 * lines.iter().filter(|(a, b)| line(a, b).touches(&r)).count() as f64;
                    if cost < best { (best, place) = (cost, c) }
                }
            }
        }
        place = ((place.0 * 100.0).round() / 100.0, (place.1 * 100.0).round() / 100.0);
        if best >= FAR { left.stuck.insert(id.clone()); }
        taken.push(around(place, &l));
        routes.get_mut(&id).unwrap().label = place;
    }
    for id in ids {
        let r = around(routes[&id].label, &look::label(board.get(&id).unwrap()).unwrap());
        if routes.iter().any(|(o, w)| *o != id && w.points.windows(2).any(|w| line(&w[0], &w[1]).touches(&r))) { left.crossed.insert(id); }
    }
    left
}
