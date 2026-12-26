//! Where arrows go. `web/src/route.ts` is the same algorithm for the live page; a test keeps them equal.
//!
//! 1. For every arrow, try each pair of sides with a few right-angled shapes and keep the cheapest one:
//!    short, few corners, not through other items.
//! 2. Arrows that share a side get their own spot along it and their own lane where they turn, and are
//!    straightened where possible. Arrows between the same two items run next to each other.
//!    An arrow goes through the frame of a section, or the wall of an opened box, once if it leads out of it, and around those
//!    it has nothing to do with, if there is a way. It does not run along a frame, where one could not tell them apart.
//! 3. The words on an arrow go in the middle of its longest part, or where they are clear of everything else.

use crate::look::{lid, title, wall_name};
use crate::model::{Board, Item, Kind, Rect, Shape};
use std::collections::BTreeMap;

pub type Point = (f64, f64);

#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    pub points: Vec<Point>,
    pub label: Point,
}

const STUB: f64 = 22.0;
const TIP: f64 = 1.0;
const DIRS: [Point; 5] = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0), (0.0, 0.0)];
/// Added when the two sides do not face each other. Keeps arrows calm when an item grows a little.
const TURNED: f64 = 48.0;
const AROUND: f64 = 200.0;
/// Distance between lines that turn side by side.
const LANE: f64 = 11.0;
/// A line so close to a frame looks like a part of it.
const NEAR: f64 = 5.0;
const ALONG: f64 = 160.0;
/// Side number for an end that is not attached to anything.
const FREE: usize = 4;

#[derive(Clone, Copy)]
struct End {
    rect: Rect,
    shape: Option<Shape>,
    /// A row of a table, which can only be reached from the left and the right.
    row: bool,
}

impl End {
    fn sides(&self) -> &'static [usize] {
        if self.row { &[0, 2] } else if self.shape.is_some() { &[0, 1, 2, 3] } else { &[FREE] }
    }
    fn length(&self, side: usize) -> f64 {
        if side % 2 == 0 { self.rect.h } else { self.rect.w }
    }
    /// How far from the middle of a side an arrow may sit.
    fn reach(&self, side: usize) -> f64 {
        let l = self.length(side);
        match self.shape {
            Some(Shape::Ellipse | Shape::Diamond) => l * 0.22,
            Some(Shape::Pill) if side % 2 == 0 => l * 0.37,
            Some(_) => (l / 2.0 - 9.0).max(0.0),
            None => 0.0,
        }
    }
    fn at(&self, side: usize, off: f64) -> Point {
        let r = &self.rect;
        let (cx, cy, a, b) = (r.cx(), r.cy(), r.w / 2.0, r.h / 2.0);
        let round = |t: f64| (1.0 - t * t).max(0.0).sqrt();
        let (dx, dy) = DIRS[side];
        let across = side % 2 == 0;
        // How far the outline is pulled in from the plain rectangle at this offset.
        let inset = match self.shape {
            Some(Shape::Ellipse) => if across { a - a * round(off / b) } else { b - b * round(off / a) },
            Some(Shape::Diamond) => if across { a * off.abs() / b } else { b * off.abs() / a },
            Some(Shape::Pill) if across => {
                let c = b.min(a);
                c - c * round(off / c)
            }
            Some(Shape::Cylinder) if !across => lid(r) - lid(r) * round(off / a),
            _ => 0.0,
        };
        if across { (cx + dx * (a - inset), cy + off) } else { (cx + off, cy + dy * (b - inset)) }
    }
}

/// Where an arrow turns, counted from the edge of the item it turns next to.
#[derive(Clone, Copy, Default)]
struct Bend {
    at_start: bool,
    by: f64,
}

struct Path {
    points: Vec<Point>,
    cost: f64,
}

pub fn crosses(p: Point, q: Point, r: &Rect) -> bool {
    p.0.min(q.0) < r.right() && p.0.max(q.0) > r.x && p.1.min(q.1) < r.bottom() && p.1.max(q.1) > r.y
}

/// Drops repeated and in-line points. Also counts how often the line doubles back on itself.
fn tidy(points: &[Point]) -> (Vec<Point>, f64) {
    let mut out: Vec<Point> = vec![];
    let mut back = 0.0;
    for &p in points {
        if let Some(&l) = out.last() {
            if (l.0 - p.0).abs() < 0.5 && (l.1 - p.1).abs() < 0.5 {
                continue;
            }
        }
        if out.len() >= 2 {
            let (a, b) = (out[out.len() - 2], out[out.len() - 1]);
            let (ux, uy, vx, vy) = (b.0 - a.0, b.1 - a.1, p.0 - b.0, p.1 - b.1);
            if (ux * vy - uy * vx).abs() < 0.5 {
                if ux * vx + uy * vy < 0.0 {
                    back += 1.0;
                }
                out.pop();
            }
        }
        out.push(p);
    }
    // Two items that almost touch: all points lie on one spot. A way still needs its end, or it has no direction.
    if out.len() == 1 {
        out.extend(points.last());
    }
    (out, back)
}

/// How often a way goes through a wall.
pub fn crossings(points: &[Point], r: &Rect) -> usize {
    let inside = |p: Point| p.0 > r.x && p.0 < r.right() && p.1 > r.y && p.1 < r.bottom();
    let count = points.windows(2).map(|w| match (inside(w[0]), inside(w[1])) {
        (true, true) => 0,
        (false, false) => 2 * usize::from(crosses(w[0], w[1], r)),
        _ => 1,
    });
    count.sum()
}

/// How far a way runs on one of the edges of a frame, or so near that it looks like it.
fn along(points: &[Point], r: &Rect) -> f64 {
    let shared = |a: f64, b: f64, from: f64, to: f64| (a.max(b).min(to) - a.min(b).max(from)).max(0.0);
    let on = |w: &[Point]| {
        let (p, q) = (w[0], w[1]);
        if (p.1 - q.1).abs() < 0.5 && ((p.1 - r.y).abs() < NEAR || (p.1 - r.bottom()).abs() < NEAR) {
            shared(p.0, q.0, r.x, r.right())
        } else if (p.0 - q.0).abs() < 0.5 && ((p.0 - r.x).abs() < NEAR || (p.0 - r.right()).abs() < NEAR) {
            shared(p.1, q.1, r.y, r.bottom())
        } else {
            0.0
        }
    };
    points.windows(2).map(on).sum()
}

/// A frame nearby, how often the arrow has to go through it, and what each time more costs.
#[derive(Clone, Copy)]
struct Wall {
    rect: Rect,
    free: usize,
    cost: f64,
}

#[allow(clippy::too_many_arguments)]
fn best(
    a: &End, sa: usize, pa: Point, b: &End, sb: usize, pb: Point, bend: Bend, blocks: &[Rect], walls: &[Wall], beat: f64,
) -> Option<Path> {
    let (da, db) = (DIRS[sa], DIRS[sb]);
    let p = (pa.0, pa.1);
    let q = (pb.0 + db.0 * TIP, pb.1 + db.1 * TIP);
    let facing = sa != FREE && sb != FREE && (sa + 2) % 4 == sb;
    let ahead = (q.0 - p.0) * da.0 + (q.1 - p.1) * da.1;
    // Around something in a section, a way runs half way between the boxes and the frame. It does not start between them.
    let home = walls.iter().any(|w| w.rect.contains(&a.rect) && w.rect.contains(&b.rect));
    let stub = if facing && ahead > 0.0 { STUB.min(ahead / 2.0) } else if home && sa == sb { 12.0 } else { STUB };
    let p1 = (p.0 + da.0 * stub, p.1 + da.1 * stub);
    let q1 = (q.0 + db.0 * stub, q.1 + db.1 * stub);
    let (mx, my) = ((p1.0 + q1.0) / 2.0, (p1.1 + q1.1) / 2.0);
    // Where a line between facing sides turns: near its end, or near its start.
    let room = if facing { (ahead - 2.0 * stub).max(0.0) } else { 0.0 };
    let (from, by) = if bend.at_start { (p1, bend.by.clamp(0.0, room)) } else { (q1, -bend.by.clamp(0.0, room)) };
    let turn = (from.0 + da.0 * by, from.1 + da.1 * by);
    let lane = if da.1 == 0.0 { [(turn.0, p1.1), (turn.0, q1.1)] } else { [(p1.0, turn.1), (q1.0, turn.1)] };
    let (ra, rb) = (&a.rect, &b.rect);
    let mut turned = if facing || sa == FREE || sb == FREE { 0.0 } else { TURNED };
    // Into the next line of a flow, far back to the left: out at the bottom and in at the top. At the sides others come and go.
    if ra.x - rb.right() > 240.0 && rb.y - ra.bottom() >= 48.0 {
        turned += if sa == 2 { ra.w / 2.0 } else { 0.0 } + if sb == 0 { rb.w / 2.0 } else { 0.0 };
    }
    let (left, right) = (ra.x.min(rb.x) - STUB, ra.right().max(rb.right()) + STUB);
    let (top, bottom) = (ra.y.min(rb.y) - STUB, ra.bottom().max(rb.bottom()) + STUB);
    let mut shapes = vec![
        lane,
        [(q1.0, p1.1), (q1.0, p1.1)],
        [(p1.0, q1.1), (p1.0, q1.1)],
        [(mx, p1.1), (mx, q1.1)],
        [(p1.0, my), (q1.0, my)],
        [(right, p1.1), (right, q1.1)],
        [(left, p1.1), (left, q1.1)],
        [(p1.0, bottom), (q1.0, bottom)],
        [(p1.0, top), (q1.0, top)],
    ];
    // Along the wall of an opened box, on either side of it.
    for Wall { rect: r, .. } in walls {
        shapes.extend([r.x - LANE, r.x + LANE, r.right() - LANE, r.right() + LANE].map(|x| [(x, p1.1), (x, q1.1)]));
        shapes.extend([r.y - LANE, r.y + LANE, r.bottom() - LANE, r.bottom() + LANE].map(|y| [(p1.0, y), (q1.0, y)]));
    }
    let own = [ra.grow(-1.0), rb.grow(-1.0)];
    let mut found: Option<Path> = None;
    for s in shapes {
        let (points, back) = tidy(&[p, p1, s[0], s[1], q1, q]);
        let mut cost = turned + back * 5000.0 + (points.len() as f64 - 2.0) * 36.0 + if home && facing && points.len() > 4 { AROUND } else { 0.0 };
        for w in points.windows(2) {
            cost += (w[0].0 - w[1].0).abs() + (w[0].1 - w[1].1).abs();
            if a.shape.is_some() && crosses(w[0], w[1], &own[0]) {
                cost += 3000.0;
            }
            if b.shape.is_some() && crosses(w[0], w[1], &own[1]) {
                cost += 3000.0;
            }
        }
        // Equally good ways differ in the last digits. The first one stays.
        let limit = found.as_ref().map_or(beat, |f| f.cost) - 0.01;
        if cost >= limit {
            continue;
        }
        for r in blocks {
            if points.windows(2).any(|w| crosses(w[0], w[1], r)) {
                cost += 900.0;
            }
        }
        for w in walls {
            cost += w.cost * crossings(&points, &w.rect).saturating_sub(w.free) as f64;
            cost += if along(&points, &w.rect) > 24.0 { ALONG } else { 0.0 };
        }
        if cost < limit {
            found = Some(Path { points, cost });
        }
    }
    found
}

fn end(board: &Board, id: &Option<String>, row: &str, point: &Option<[f64; 2]>) -> Option<End> {
    if let Some(rect) = id.as_ref().filter(|_| !row.is_empty()).and_then(|id| board.get(id)).and_then(|i| crate::table::row_rect(i, row)) {
        return Some(End { rect, shape: Some(Shape::Rectangle), row: true });
    }
    if let Some(item) = id.as_ref().and_then(|id| board.get(id)).filter(|i| i.is_solid()) {
        let shape = if item.kind == Kind::Box { item.shape } else { Shape::Rectangle };
        return Some(End { rect: item.rect(), shape: Some(shape), row: false });
    }
    point.map(|p| End { rect: Rect::new(p[0], p[1], 0.0, 0.0), shape: None, row: false })
}

fn label(points: &[Point]) -> Point {
    let mut best = (0.0, points[0]);
    for w in points.windows(2) {
        let (dx, dy) = ((w[0].0 - w[1].0).abs(), (w[0].1 - w[1].1).abs());
        let l = dx * 1.3 + dy;
        if l > best.0 {
            best = (l, ((w[0].0 + w[1].0) / 2.0, (w[0].1 + w[1].1) / 2.0));
        }
    }
    best.1
}

struct Plan<'a> {
    arrow: &'a Item,
    /// What it hangs on at both ends: an item, or a row of a table.
    ends: [String; 2],
    a: End,
    b: End,
    sides: [usize; 2],
    off: [f64; 2],
    /// Its place among the arrows on that side, counted from the middle one.
    nth: [f64; 2],
    /// How many arrows there are on that side.
    count: [f64; 2],
    /// Runs back along the first arrow between the same sides.
    back: bool,
    blocks: Vec<Rect>,
    /// Sections and opened boxes nearby.
    walls: Vec<Wall>,
}

pub fn routes(board: &Board) -> BTreeMap<String, Route> {
    let mut out = BTreeMap::new();
    let mut plans: Vec<Plan> = vec![];
    let walls: Vec<&Item> =
        board.items.values().filter(|i| matches!(i.kind, Kind::Box | Kind::Note | Kind::Text | Kind::Image | Kind::Table) || (i.kind == Kind::Section && !i.text.is_empty())).collect();
    // Going through a section one has nothing to do with is bad, but better than a way around the whole board.
    let frames: Vec<(String, Rect, f64)> = board
        .items
        .values()
        .filter(|i| i.kind == Kind::Section)
        .map(|i| (i.id.clone(), i.rect(), if board.walls.contains(&i.id) { 900.0 } else { 260.0 }))
        .collect();
    let mut between: BTreeMap<(String, String), [usize; 2]> = BTreeMap::new();
    for arrow in board.arrows() {
        let (Some(a), Some(b)) = (end(board, &arrow.from, &arrow.from_row, &arrow.start), end(board, &arrow.to, &arrow.to_row, &arrow.end)) else {
            continue;
        };
        if a.shape.is_none() && b.shape.is_none() {
            let points = vec![(a.rect.x, a.rect.y), (b.rect.x, b.rect.y)];
            out.insert(arrow.id.clone(), Route { label: label(&points), points });
            continue;
        }
        let near = a.rect.union(&b.rect).grow(60.0);
        let blocks: Vec<Rect> = walls
            .iter()
            .filter(|i| Some(&i.id) != arrow.from.as_ref() && Some(&i.id) != arrow.to.as_ref())
            .map(|i| if board.walls.contains(&i.id) { wall_name(i) } else if i.kind == Kind::Section { title(i) } else { i.rect().grow(8.0) })
            .filter(|r| r.touches(&near))
            .collect();
        let own = |id: &String| Some(id) == arrow.from.as_ref() || Some(id) == arrow.to.as_ref();
        let within = |r: &Rect, e: &End| r.has(e.rect.cx(), e.rect.cy());
        let open: Vec<Wall> = frames
            .iter()
            .filter(|(id, r, _)| !own(id) && r.touches(&near))
            .map(|(_, r, cost)| Wall { rect: *r, free: usize::from(within(r, &a) != within(r, &b)), cost: *cost })
            .collect();
        // A second arrow between the same two items takes the same sides as the first.
        let hangs = |id: &Option<String>, row: &str, e: &End| format!("{}{}", id.as_deref().unwrap_or(""), if e.row { format!("|{}", crate::table::key(row)) } else { String::new() });
        let ends = (hangs(&arrow.from, &arrow.from_row, &a), hangs(&arrow.to, &arrow.to_row, &b));
        let mut sides = match (between.get(&ends), between.get(&(ends.1.clone(), ends.0.clone()))) {
            (Some(&s), _) => Some(s),
            (_, Some(&[sa, sb])) => Some([sb, sa]),
            _ => None,
        }
        .filter(|_| a.shape.is_some() && b.shape.is_some());
        if sides.is_none() {
            let mut cost = f64::INFINITY;
            for &sa in a.sides() {
                for &sb in b.sides() {
                    if let Some(path) = best(&a, sa, a.at(sa, 0.0), &b, sb, b.at(sb, 0.0), Bend::default(), &blocks, &open, cost) {
                        cost = path.cost;
                        sides = Some([sa, sb]);
                    }
                }
            }
        }
        let sides = sides.unwrap_or([0, 0]);
        between.insert(ends.clone(), sides);
        plans.push(Plan { arrow, ends: [ends.0, ends.1], a, b, sides, off: [0.0; 2], nth: [0.0; 2], count: [1.0; 2], back: false, blocks, walls: open });
    }

    // Arrows on the same side of the same item, in the order of where they go.
    let mut shared: BTreeMap<(String, usize), Vec<(f64, usize, usize)>> = BTreeMap::new();
    for (n, p) in plans.iter().enumerate() {
        for which in 0..2 {
            if p.sides[which] == FREE {
                continue;
            }
            let (other, side) = if which == 0 { (&p.b, p.sides[1]) } else { (&p.a, p.sides[0]) };
            let far = other.at(side, 0.0);
            let along = if p.sides[which] % 2 == 0 { far.1 } else { far.0 };
            shared.entry((p.ends[which].clone(), p.sides[which])).or_default().push((along, n, which));
        }
    }
    let mut offs = vec![];
    for ((_, side), ends) in &mut shared {
        // Arrows are planned in id order, so `n` settles ties the same way everywhere.
        ends.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        let count = ends.len() as f64;
        for (i, (_, n, which)) in ends.iter().enumerate() {
            let e = if *which == 0 { &plans[*n].a } else { &plans[*n].b };
            let step = if count > 1.0 { (2.0 * e.reach(*side) / (count - 1.0)).min(30.0) } else { 0.0 };
            offs.push((*n, *which, i as f64 - (count - 1.0) / 2.0, step, count));
        }
    }
    for (n, which, nth, step, count) in offs {
        plans[n].off[which] = nth * step;
        plans[n].nth[which] = nth;
        plans[n].count[which] = count;
    }

    // Arrows that join the same two facing sides: give them the same spots at both ends, so they run straight.
    let mut bundles: BTreeMap<[(String, usize); 2], Vec<usize>> = BTreeMap::new();
    for (n, p) in plans.iter().enumerate() {
        let [sa, sb] = p.sides;
        if sa != FREE && sb != FREE && (sa + 2) % 4 == sb {
            let mut key = [(p.ends[0].clone(), sa), (p.ends[1].clone(), sb)];
            key.sort();
            bundles.entry(key).or_default().push(n);
        }
    }
    let mut backs = vec![];
    for members in bundles.into_values() {
        let first = &plans[members[0]];
        let ends = [(first.ends[0].clone(), first.sides[0]), (first.ends[1].clone(), first.sides[1])];
        backs.extend(members.iter().filter(|n| plans[**n].ends[0] != first.ends[0]).copied());
        for end in ends {
            // Only an end that has no other arrows can take over the spots of the other end.
            if shared[&end].len() != members.len() {
                continue;
            }
            let moved: Vec<(usize, usize, f64)> = members
                .iter()
                .map(|n| {
                    let p = &plans[*n];
                    let mine = usize::from((p.ends[0].as_str(), p.sides[0]) != (end.0.as_str(), end.1));
                    let mid = |k: usize| {
                        let e = if k == 0 { &p.a } else { &p.b };
                        if p.sides[0] % 2 == 0 { e.rect.cy() } else { e.rect.cx() }
                    };
                    (*n, mine, mid(1 - mine) + p.off[1 - mine] - mid(mine))
                })
                .collect();
            let fits = |(n, mine, off): &(usize, usize, f64)| {
                let p = &plans[*n];
                off.abs() <= if *mine == 0 { p.a.reach(p.sides[0]) } else { p.b.reach(p.sides[1]) }
            };
            if moved.iter().all(fits) {
                moved.into_iter().for_each(|(n, mine, off)| plans[n].off[mine] = off);
                break;
            }
        }
    }
    backs.into_iter().for_each(|n| plans[n].back = true);
    for p in &mut plans {
        let [sa, sb] = p.sides;
        let (pa, pb) = (p.a.at(sa, p.off[0]), p.b.at(sb, p.off[1]));
        // Lines that turn next to each other must not cross: going down, the lower one turns first.
        // The way back of another arrow turns at the same end as that one does.
        let ahead = if sa % 2 == 0 { pb.1 - pa.1 } else { pb.0 - pa.0 };
        let way = if ahead > 0.5 { 1.0 } else if ahead < -0.5 { -1.0 } else { 0.0 };
        let most = (p.count[0] + p.count[1]) / 2.0 - 1.0;
        let lane = (p.nth[0] + p.nth[1]) * way;
        let bend = Bend { at_start: p.back, by: LANE * if p.back { most - lane } else { most + lane } };
        if let Some(path) = best(&p.a, sa, pa, &p.b, sb, pb, bend, &p.blocks, &p.walls, f64::INFINITY) {
            out.insert(p.arrow.id.clone(), Route { label: label(&path.points), points: path.points });
        }
    }
    place_labels(board, &walls, &mut out);
    out
}

/// Moves labels that would cover another arrow, another label, an item or the frame of a section. Right at the name of a section
/// they would read like a part of it.
fn place_labels(board: &Board, walls: &[&Item], routes: &mut BTreeMap<String, Route>) {
    let lines: Vec<(&str, Point, Point)> = {
        let all = routes.iter().filter_map(|(id, r)| Some((board.items.get_key_value(id)?.0, r)));
        all.flat_map(|(id, r)| r.points.windows(2).map(move |w| (id.as_str(), w[0], w[1]))).collect()
    };
    let rooms: Vec<Rect> = walls.iter().map(|i| if board.walls.contains(&i.id) { wall_name(i).grow(6.0) } else if i.kind == Kind::Section { title(i).grow(6.0) } else { i.rect() }).collect();
    let frames: Vec<Rect> = walls.iter().filter(|i| i.kind == Kind::Section).map(|i| i.rect()).collect();
    let mut taken: Vec<Rect> = vec![];
    for (id, route) in routes.iter_mut() {
        let Some(l) = board.get(id).and_then(crate::look::label) else { continue };
        let mut parts: Vec<(f64, Point, Point)> = route
            .points
            .windows(2)
            .map(|w| ((w[0].0 - w[1].0).abs() * 1.3 + (w[0].1 - w[1].1).abs(), w[0], w[1]))
            .collect();
        parts.sort_by(|a, b| b.0.total_cmp(&a.0));
        let longest = parts[0].0.max(1.0);
        let mut found = (f64::INFINITY, route.label);
        'search: for (weight, p, q) in parts {
            let (dx, dy) = ((p.0 - q.0).abs(), (p.1 - q.1).abs());
            let flat = dx > dy;
            let (len, along, half) = if flat { (dx, l.w, l.h / 2.0) } else { (dy, l.h, l.w / 2.0) };
            for t in [0.5, 0.35, 0.65, 0.2, 0.8] {
                // Above a line that runs across, to the right of one that runs down, and on the line only where nothing else is free.
                for (beside, more) in if flat { [(-1.0, 0.0), (1.0, 14.0), (0.0, 34.0)] } else { [(1.0, 0.0), (-1.0, 6.0), (0.0, 18.0)] } {
                    let mut cost = (1.0 - weight / longest) * 60.0 + (t - 0.5f64).abs() * 40.0;
                    cost += more;
                    if beside == 0.0 && t.min(1.0 - t) * len < along / 2.0 + 14.0 {
                        cost += 50.0;
                    }
                    if cost >= found.0 {
                        continue;
                    }
                    let away = beside * (half + 7.0);
                    let (x, y) = (p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t);
                    let c = if flat { (x, y + away) } else { (x + away, y) };
                    let r = Rect::new(c.0 - l.w / 2.0, c.1 - l.h / 2.0, l.w, l.h);
                    let (near, close, wide) = (r.grow(1.0), r.grow(3.0), r.grow(4.0));
                    for (whose, a, b) in &lines {
                        if cost >= found.0 {
                            break;
                        }
                        if *whose == id {
                            if beside != 0.0 && crosses(*a, *b, &near) {
                                cost += 80.0;
                            }
                        } else if crosses(*a, *b, &close) {
                            cost += 200.0;
                        }
                    }
                    cost += 400.0 * taken.iter().filter(|o| o.touches(&wide)).count() as f64;
                    cost += 300.0 * rooms.iter().filter(|o| o.touches(&near)).count() as f64;
                    cost += 120.0 * frames.iter().filter(|o| o.touches(&near) && !o.contains(&near)).count() as f64;
                    if cost < found.0 {
                        found = (cost, c);
                    }
                    if found.0 <= 0.0 {
                        break 'search;
                    }
                }
            }
        }
        route.label = found.1;
        taken.push(Rect::new(found.1.0 - l.w / 2.0, found.1.1 - l.h / 2.0, l.w, l.h));
    }
}
