//! Where arrows go. `web/src/route.ts` is the same algorithm for the live page; a test keeps them equal.
//!
//! 1. For every arrow, try each pair of sides with a few right-angled shapes and keep the cheapest one:
//!    short, few corners, not through other items.
//! 2. Arrows that share a side get their own spot along it and their own lane where they turn, and are
//!    straightened where possible. Arrows between the same two items run next to each other.
//!    Where something is in every one of these ways, it goes round it, right beside it.
//!    An arrow goes through the frame of a section, or the wall of an opened box, once if it leads out of it, and around those
//!    it has nothing to do with, if there is a way. It does not run along a frame, where one could not tell them apart.
//! 3. The words on an arrow go in the middle of its longest part, or where they are clear of everything else.

use crate::look::{lid, wall_name};
use crate::model::{Board, Item, Kind, Rect, Shape};
use std::collections::BTreeMap;

pub type Point = (f64, f64);

#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    pub points: Vec<Point>,
    pub label: Point,
    /// Where a line that runs down pauses behind the name of a section: after which point, from where to where.
    pub pauses: Vec<(usize, f64, f64)>,
}

const STUB: f64 = 22.0;
/// The least before a head: the head itself, and a corner.
const LAST: f64 = 18.0;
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
/// How often a way is mended that goes through something, and what it costs then to lie on another arrow or to cross it.
const DODGES: usize = 2;
const SHARED: f64 = 120.0;
/// So many pairs of sides may try a way round, and so many arrows on one board. Beyond that it is a tangle, and only takes time.
const PAIRS: usize = 3;
const ROUND: usize = 10;
const APART: usize = 8;
/// So far beside something a straight arrow passes it.
const ASIDE: f64 = 8.0;
const SLIP: f64 = 6.0;
/// So much longer has the way round the name of a section to be, before a line goes on behind the name.
const MUCH: f64 = 2.0;
const OVER: f64 = 40.0;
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
    /// It goes through something.
    through: bool,
}

/// What a detour has to look at: nothing yet, while the sides are chosen, or where all others run.
#[derive(Clone, Copy)]
enum Round<'a> {
    Never,
    Alone,
    Beside(&'a [(Point, Point)]),
    /// The same, for one that lies on another: it may turn a little earlier or later.
    Apart(&'a [(Point, Point)]),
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
    a: &End, sa: usize, pa: Point, b: &End, sb: usize, pb: Point, bend: Bend, blocks: &[Rect], walls: &[Wall], around: Round, beat: f64,
) -> Option<Path> {
    let (da, db) = (DIRS[sa], DIRS[sb]);
    let p = (pa.0, pa.1);
    let q = (pb.0 + db.0 * TIP, pb.1 + db.1 * TIP);
    let facing = sa != FREE && sb != FREE && (sa + 2) % 4 == sb;
    let ahead = (q.0 - p.0) * da.0 + (q.1 - p.1) * da.1;
    // Around something in a section, a way runs between the boxes and the frame, as near to the boxes as a head allows. It does
    // not start between them.
    let home = walls.iter().any(|w| w.rect.contains(&a.rect) && w.rect.contains(&b.rect));
    // The last piece is longer than the head, with a corner before it.
    let stubs = if facing && ahead > 0.0 { let last = STUB.min(ahead / 2.0).max(LAST.min(ahead - 6.0)); [STUB.min(ahead - last), last] } else if home && sa == sb { [LAST - 2.0; 2] } else { [STUB; 2] };
    let p1 = (p.0 + da.0 * stubs[0], p.1 + da.1 * stubs[0]);
    let q1 = (q.0 + db.0 * stubs[1], q.1 + db.1 * stubs[1]);
    let (mx, my) = ((p1.0 + q1.0) / 2.0, (p1.1 + q1.1) / 2.0);
    // Where a line between facing sides turns: near its end, or near its start.
    let room = if facing { (ahead - stubs[0] - stubs[1]).max(0.0) } else { 0.0 };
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
    let mut shapes: Vec<[Point; 3]> = [
        lane,
        [(q1.0, p1.1), (q1.0, p1.1)],
        [(p1.0, q1.1), (p1.0, q1.1)],
        [(mx, p1.1), (mx, q1.1)],
        [(p1.0, my), (q1.0, my)],
        [(right, p1.1), (right, q1.1)],
        [(left, p1.1), (left, q1.1)],
        [(p1.0, bottom), (q1.0, bottom)],
        [(p1.0, top), (q1.0, top)],
    ].map(|s| [s[0], s[1], s[1]]).to_vec();
    // Along the wall of an opened box, on either side of it.
    for Wall { rect: r, .. } in walls {
        shapes.extend([r.x - LANE, r.x + LANE, r.right() - LANE, r.right() + LANE].map(|x| [(x, p1.1), (x, q1.1), (x, q1.1)]));
        shapes.extend([r.y - LANE, r.y + LANE, r.bottom() - LANE, r.bottom() + LANE].map(|y| [(p1.0, y), (q1.0, y), (q1.0, y)]));
    }
    if matches!(around, Round::Apart(_)) {
        for by in [LANE, 2.0 * LANE] {
            shapes.extend([right + by, left - by, mx - by, mx + by].map(|x| [(x, p1.1), (x, q1.1), (x, q1.1)]));
            shapes.extend([bottom + by, top - by, my - by, my + by].map(|y| [(p1.0, y), (q1.0, y), (q1.0, y)]));
        }
    }
    // The corners of a diamond are drawn in. Whoever turns to go round something first leaves all of it behind.
    let clear = |e: &End, at: Point, d: Point, stub: f64| {
        let r = &e.rect;
        let past = if d.0 > 0.0 { r.right() - at.0 } else if d.0 < 0.0 { at.0 - r.x } else if d.1 > 0.0 { r.bottom() - at.1 } else { at.1 - r.y };
        if e.shape.is_some() && past > stub - 6.0 { let by = past + 10.0; (at.0 + d.0 * by, at.1 + d.1 * by) } else { (at.0 + d.0 * stub, at.1 + d.1 * stub) }
    };
    let own = [ra.grow(-1.0), rb.grow(-1.0)];
    // What a way costs by itself, wherever it leads through.
    let alone = |s: &[Point; 3], p1: Point, q1: Point| {
        let (points, back) = tidy(&[p, p1, s[0], s[1], s[2], q1, q]);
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
        (cost, points)
    };
    let (taken, lanes) = match around { Round::Beside(t) | Round::Apart(t) => (t, 3), _ => (&[][..], 1) };
    let mut found: Option<Path> = None;
    // The least bad way so far, and what it goes through.
    let mut least = (f64::INFINITY, vec![]);
    let mut ways: Vec<(f64, Vec<Point>)> = shapes.iter().map(|s| alone(s, p1, q1)).collect();
    for round in 0.. {
        for (mut cost, points) in ways {
            // Equally good ways differ in the last digits. The first one stays.
            let limit = found.as_ref().map_or(beat, |f| f.cost) - 0.01;
            if cost >= limit {
                continue;
            }
            let hit: Vec<&Rect> = blocks.iter().filter(|r| points.windows(2).any(|w| crosses(w[0], w[1], r))).collect();
            cost += 900.0 * hit.len() as f64;
            for w in walls {
                cost += w.cost * crossings(&points, &w.rect).saturating_sub(w.free) as f64;
                cost += if along(&points, &w.rect) > 24.0 { ALONG } else { 0.0 };
            }
            // Beside what is in the way others may run already, and on one of its two sides fewer are crossed.
            if round > 0 || matches!(around, Round::Apart(_)) {
                for t in taken {
                    if cost >= limit {
                        break;
                    }
                    cost += SHARED * f64::from(points.windows(2).any(|w| lies_on((w[0], w[1]), *t)));
                    cost += OVER * f64::from(points.windows(2).any(|w| cuts((w[0], w[1]), *t) || cuts(*t, (w[0], w[1]))));
                }
            }
            let through = !hit.is_empty();
            if cost < least.0 {
                least = (cost, hit);
            }
            if cost < limit {
                found = Some(Path { points, cost, through });
            }
        }
        // Something is in every way: right beside it, on either side, there is one that goes round.
        let Some(r) = least.1.first().filter(|_| round < DODGES && !matches!(around, Round::Never | Round::Apart(_))) else { break };
        let (p1, q1) = (clear(a, p, da, stubs[0]), clear(b, q, db, stubs[1]));
        let (mut xs, mut ys) = (vec![p1.0, q1.0, mx], vec![p1.1, q1.1, my]);
        for k in 0..lanes {
            let by = 4.0 + LANE * k as f64;
            xs.extend([r.x - by, r.right() + by]);
            ys.extend([r.y - by, r.bottom() + by]);
        }
        let both = |x: f64, y: f64| [[(x, p1.1), (x, y), (q1.0, y)], [(p1.0, y), (x, y), (x, q1.1)]];
        ways = xs.iter().flat_map(|x| ys.iter().flat_map(|y| both(*x, *y))).map(|s| alone(&s, p1, q1)).collect();
    }
    found
}

/// Whether a piece that runs across goes over one that runs down.
fn cuts(a: (Point, Point), b: (Point, Point)) -> bool {
    let (x, y) = (b.0.0, a.0.1);
    (a.0.1 - a.1.1).abs() < 0.5 && (b.0.0 - b.1.0).abs() < 0.5 && x > a.0.0.min(a.1.0) && x < a.0.0.max(a.1.0) && y > b.0.1.min(b.1.1) && y < b.0.1.max(b.1.1)
}

/// Whether two pieces run so close to each other for a while that one cannot tell them apart.
fn lies_on(a: (Point, Point), b: (Point, Point)) -> bool {
    let shared = |a: f64, b: f64, c: f64, d: f64| a.max(b).min(c.max(d)) - a.min(b).max(c.min(d)) > 12.0;
    let flat = |w: (Point, Point)| (w.0.1 - w.1.1).abs() < 0.5;
    let upright = |w: (Point, Point)| (w.0.0 - w.1.0).abs() < 0.5;
    flat(a) && flat(b) && (a.0.1 - b.0.1).abs() < 6.0 && shared(a.0.0, a.1.0, b.0.0, b.1.0)
        || upright(a) && upright(b) && (a.0.0 - b.0.0).abs() < 6.0 && shared(a.0.1, a.1.1, b.0.1, b.1.1)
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

type Middle = fn(&Rect) -> f64;
/// The sides that face each other, across and down, where the two stand like that.
fn straight(a: &End, b: &End) -> Vec<([usize; 2], Middle)> {
    let (r, q) = (&a.rect, &b.rect);
    let mut out: Vec<([usize; 2], Middle)> = vec![];
    if a.shape.is_none() || b.shape.is_none() {
        return out;
    }
    if q.x > r.right() { out.push(([0, 2], Rect::cy)) } else if r.x > q.right() { out.push(([2, 0], Rect::cy)) }
    if a.row || b.row {
        return out;
    }
    if q.y > r.bottom() { out.push(([1, 3], Rect::cx)) } else if r.y > q.bottom() { out.push(([3, 1], Rect::cx)) }
    out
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
    /// Where it leaves and arrives beside the middle, to run straight past something that is in the way there.
    aside: Option<[f64; 2]>,
    /// The way straight on behind the name of a section, if there is one, and whether it takes it.
    behind: Option<([usize; 2], [f64; 2])>,
    paused: bool,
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
    routes_and_crowded(board).0
}
/// The same, and the arrows of a compact board whose words find no free place.
pub fn routes_and_crowded(board: &Board) -> (BTreeMap<String, Route>, crate::label::Crowd) {
    let mut out = BTreeMap::new();
    let mut plans: Vec<Plan> = vec![];
    let walls: Vec<&Item> =
        board.items.values().filter(|i| !board.pieces.contains_key(&i.id)).filter(|i| matches!(i.kind, Kind::Box | Kind::Note | Kind::Text | Kind::Image | Kind::Table | Kind::Drawing) || (i.kind == Kind::Section && !i.text.is_empty())).collect();
    // Going through a section one has nothing to do with is bad, but better than a way around the whole board.
    let frames: Vec<(String, Rect, f64)> = board
        .items
        .values()
        .filter(|i| i.kind == Kind::Section)
        .map(|i| (i.id.clone(), i.rect(), if board.walls.contains(&i.id) { 900.0 } else { 260.0 }))
        .collect();
    // The names of sections, and of boxes that are open.
    let names: Vec<Rect> = walls.iter().filter(|i| i.kind == Kind::Section && !i.text.trim().is_empty()).map(|i| if board.walls.contains(&i.id) { wall_name(i) } else { crate::snug::name_room(i) }).collect();
    let mut between: BTreeMap<(String, String), [usize; 2]> = BTreeMap::new();
    let short = crate::snug::short_ways(board);
    for arrow in board.arrows().filter(|a| !short.contains_key(&a.id)) {
        let (Some(a), Some(b)) = (end(board, &arrow.from, &arrow.from_row, &arrow.start), end(board, &arrow.to, &arrow.to_row, &arrow.end)) else {
            continue;
        };
        if a.shape.is_none() && b.shape.is_none() {
            let points = vec![(a.rect.x, a.rect.y), (b.rect.x, b.rect.y)];
            out.insert(arrow.id.clone(), Route { label: label(&points), points, pauses: vec![] });
            continue;
        }
        let near = a.rect.union(&b.rect).grow(60.0);
        let blocks: Vec<Rect> = walls
            .iter()
            .filter(|i| Some(&i.id) != arrow.from.as_ref() && Some(&i.id) != arrow.to.as_ref())
            // Nor is a drawing in the way of an arrow to one of its pieces.
            .filter(|i| i.kind != Kind::Drawing || ![&arrow.from, &arrow.to].into_iter().flatten().any(|e| board.pieces.get(e) == Some(&i.id)))
            .map(|i| if board.walls.contains(&i.id) { wall_name(i) } else if i.kind == Kind::Section { crate::snug::name_room(i) } else { i.rect().grow(8.0) })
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
        let mut aside = None;
        let mut paused = false;
        let mut behind = None;
        if sides.is_none() {
            let mut cost = f64::INFINITY;
            let mut through = false;
            // How long the way is that was found.
            let mut long = f64::INFINITY;
            let at = |[sa, sb]: [usize; 2], off: [f64; 2], blocks: &[Rect], around: Round, beat: f64| best(&a, sa, a.at(sa, off[0]), &b, sb, b.at(sb, off[1]), Bend::default(), blocks, &open, around, beat);
            let way = |sa: usize, sb: usize, around: Round, beat: f64| at([sa, sb], [0.0; 2], &blocks, around, beat);
            for &sa in a.sides() {
                for &sb in b.sides() {
                    if let Some(path) = way(sa, sb, Round::Never, cost) {
                        (cost, through, long) = (path.cost, path.through, length(&path.points));
                        sides = Some([sa, sb]);
                    }
                }
            }
            // Straight on, but not through the middle of both: through that of one of them, or right beside the name of a section, or
            // a box, that is in the way there.
            for (s, middle) in straight(&a, &b) {
                let (ca, cb, ra, rb) = (middle(&a.rect), middle(&b.rect), a.reach(s[0]), b.reach(s[1]));
                let (low, high) = ((ca - ra).max(cb - rb), (ca + ra).min(cb + rb));
                let edges = |r: &Rect| if s[0] % 2 == 0 { [r.y - ASIDE, r.bottom() + ASIDE] } else { [r.x - ASIDE, r.right() + ASIDE] };
                let mut spots: Vec<f64> = [ca, cb].into_iter().chain(blocks.iter().flat_map(edges)).filter(|v| *v >= low && *v <= high).collect();
                spots.sort_by(|p, q| (p - ca).abs().total_cmp(&(q - ca).abs()));
                for v in spots.into_iter().take(6) {
                    if let Some(path) = at(s, [v - ca, v - cb], &blocks, Round::Never, cost - 24.0).filter(|p| !p.through) {
                        (cost, through, long) = (path.cost + 24.0, false, length(&path.points));
                        (sides, aside) = (Some(s), Some([v - ca, v - cb]));
                    }
                }
            }
            // The name of a section over the middle of a box: in or out beside it, at that end only.
            for (s, middle) in straight(&a, &b).into_iter().filter(|s| s.0[0] % 2 == 1) {
                for (k, e) in [&a, &b].into_iter().enumerate() {
                    let c = middle(&e.rect);
                    for v in blocks.iter().filter(|r| names.contains(r) && r.x < c + ASIDE && c - ASIDE < r.right()).flat_map(|r| [r.x - ASIDE, r.right() + ASIDE]) {
                        let off = if k == 0 { [v - c, 0.0] } else { [0.0, v - c] };
                        if (v - c).abs() > e.reach(s[k]) {
                            continue;
                        }
                        if let Some(path) = at(s, off, &blocks, Round::Never, cost - 24.0).filter(|p| !p.through) {
                            (cost, through, long) = (path.cost + 24.0, false, length(&path.points));
                            (sides, aside) = (Some(s), Some(off));
                        }
                    }
                }
            }
            // Something is in the way from every side. The best few get a chance to go round it.
            if through {
                let mut all: Vec<(f64, [usize; 2])> = a.sides().iter().flat_map(|sa| b.sides().iter().map(|sb| [*sa, *sb])).filter_map(|s| Some((way(s[0], s[1], Round::Never, f64::INFINITY)?.cost, s))).collect();
                all.sort_by(|a, b| a.0.total_cmp(&b.0));
                for (_, s) in all.into_iter().take(PAIRS) {
                    if let Some(path) = way(s[0], s[1], Round::Alone, cost) {
                        (cost, long) = (path.cost, length(&path.points));
                        (sides, aside) = (Some(s), None);
                    }
                }
            }
            // The name of a section over all of the box: where the way round is much longer, the line runs straight down and pauses
            // behind the words, as it does at its own.
            let pieces = |p: &Path| {
                let (top, bottom) = (p.points[0].1.min(p.points[1].1), p.points[0].1.max(p.points[1].1));
                let over: Vec<&Rect> = names.iter().filter(|r| r.x < p.points[0].0 && p.points[0].0 < r.right() && r.y > top && r.bottom() < bottom).collect();
                let first = over.iter().map(|r| r.y).fold(bottom, f64::min) - top;
                [first, bottom - over.iter().map(|r| r.bottom()).fold(top, f64::max)].into_iter()
            };
            let bare: Vec<Rect> = blocks.iter().filter(|r| !names.contains(r)).copied().collect();
            for (s, middle) in straight(&a, &b).into_iter().filter(|s| s.0[0] % 2 == 1 && bare.len() < blocks.len()) {
                let (ca, cb) = (middle(&a.rect), middle(&b.rect));
                for v in [ca, cb].into_iter().filter(|v| (v - ca).abs() <= a.reach(s[0]) && (v - cb).abs() <= b.reach(s[1])) {
                    let path = at(s, [v - ca, v - cb], &bare, Round::Never, f64::INFINITY).filter(|p| !p.through && p.points.len() == 2);
                    // Its own words stand beside a piece of it, and not on the name.
                    let path = path.filter(|p| crate::look::label(arrow).is_none_or(|l| pieces(p).any(|d| d > l.h + 20.0)));
                    let Some(now) = path.map(|p| length(&p.points)).filter(|l| *l < long) else { continue };
                    if now * MUCH < long {
                        (long, sides, aside, paused) = (now, Some(s), Some([v - ca, v - cb]), true);
                    } else if !paused && behind.is_none() {
                        behind = Some((s, [v - ca, v - cb]));
                    }
                }
            }
        }
        let sides = sides.unwrap_or([0, 0]);
        between.insert(ends.clone(), sides);
        plans.push(Plan { arrow, ends: [ends.0, ends.1], a, b, sides, off: [0.0; 2], aside, nth: [0.0; 2], count: [1.0; 2], back: false, blocks, walls: open, behind, paused });
    }
    // Where one line goes on behind a name to reach a box, the others that come from there do the same.
    let reached: Vec<String> = plans.iter().filter(|p| p.paused).flat_map(|p| p.ends.clone()).collect();
    for p in &mut plans {
        if let Some((sides, aside)) = p.behind.filter(|_| !p.paused && p.ends.iter().any(|e| reached.contains(e))) {
            (p.sides, p.aside, p.paused) = (sides, Some(aside), true);
        }
        if p.paused {
            p.blocks.retain(|r| !names.contains(r));
        }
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

    // Several that come straight from where they are, into a wide side: each goes straight on, if they do not get too close.
    for ((_, side), ends) in &shared {
        let mid = |r: &Rect| if side % 2 == 0 { r.cy() } else { r.cx() };
        let to: Vec<(usize, usize, f64)> = ends.iter().map(|(_, n, which)| {
            let p = &plans[*n];
            let (mine, other) = if *which == 0 { (&p.a, &p.b) } else { (&p.b, &p.a) };
            (*n, *which, mid(&other.rect) - mid(&mine.rect))
        }).collect();
        let alone = |&(n, which, off): &(usize, usize, f64)| {
            let p = &plans[n];
            let (mine, facing) = (if which == 0 { &p.a } else { &p.b }, (p.sides[which] + 2) % 4 == p.sides[1 - which]);
            facing && p.count[1 - which] == 1.0 && p.a.shape.is_some() && p.b.shape.is_some() && off.abs() <= mine.reach(*side)
        };
        if to.len() > 1 && to.iter().all(alone) && to.windows(2).all(|w| w[1].2 - w[0].2 >= 24.0) {
            to.into_iter().for_each(|(n, which, off)| plans[n].off[which] = off);
        }
    }

    // Beside the middle only where no other arrow needs the room.
    for p in &mut plans {
        if let Some(aside) = p.aside.filter(|a| (0..2).all(|k| a[k] == 0.0 || p.count[k] == 1.0)) {
            (0..2).filter(|k| aside[*k] != 0.0).for_each(|k| p.off[k] = aside[k]);
        }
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
    // First all whose way is free, then those that have to go round something: they see where the others run.
    let mut later = vec![];
    let lead = |p: &Plan, around: Round| {
        let [sa, sb] = p.sides;
        let (mut pa, mut pb) = (p.a.at(sa, p.off[0]), p.b.at(sb, p.off[1]));
        // A step of a few points looks like a slip. One end moves over, and the line is straight.
        let step = if sa % 2 == 0 { pb.1 - pa.1 } else { pb.0 - pa.0 };
        if sa != FREE && sb != FREE && (sa + 2) % 4 == sb && step.abs() < SLIP {
            if (p.off[1] - step).abs() <= p.b.reach(sb) {
                pb = p.b.at(sb, p.off[1] - step);
            } else if (p.off[0] + step).abs() <= p.a.reach(sa) {
                pa = p.a.at(sa, p.off[0] + step);
            }
        }
        // Lines that turn next to each other must not cross: going down, the lower one turns first.
        // The way back of another arrow turns at the same end as that one does.
        let ahead = if sa % 2 == 0 { pb.1 - pa.1 } else { pb.0 - pa.0 };
        let way = if ahead > 0.5 { 1.0 } else if ahead < -0.5 { -1.0 } else { 0.0 };
        let most = (p.count[0] + p.count[1]) / 2.0 - 1.0;
        let lane = (p.nth[0] + p.nth[1]) * way;
        let bend = Bend { at_start: p.back, by: LANE * if p.back { most - lane } else { most + lane } };
        best(&p.a, sa, pa, &p.b, sb, pb, bend, &p.blocks, &p.walls, around, f64::INFINITY)
    };
    let pieces = |w: &[Point]| w.windows(2).map(|w| (w[0], w[1])).collect::<Vec<_>>();
    let mut ways: Vec<Option<Vec<Point>>> = vec![None; plans.len()];
    for (n, p) in plans.iter().enumerate() {
        match lead(p, Round::Never) {
            Some(path) if path.through && later.len() < ROUND => later.push(n),
            path => ways[n] = path.map(|p| p.points),
        }
    }
    let mut taken: Vec<(Point, Point)> = ways.iter().flatten().flat_map(|w| pieces(w)).collect();
    for n in later {
        ways[n] = lead(&plans[n], Round::Beside(&taken)).map(|p| p.points);
        taken.extend(ways[n].iter().flat_map(|w| pieces(w)));
    }
    // Two that have nothing to do with each other and lie on one line read like one arrow. The later one moves over.
    let mut moved = 0;
    for n in 0..plans.len() {
        let Some(own) = ways[n].as_ref().map(|w| pieces(w)) else { continue };
        let apart = |m: usize| !plans[n].ends.iter().any(|e| plans[m].ends.contains(e));
        let lies = |w: &Vec<Point>| pieces(w).iter().any(|t| own.iter().any(|o| lies_on(*o, *t)));
        if moved == APART || !(0..n).any(|m| apart(m) && ways[m].as_ref().is_some_and(lies)) {
            continue;
        }
        moved += 1;
        let others: Vec<(Point, Point)> = ways.iter().enumerate().filter(|(m, _)| *m != n).flat_map(|(_, w)| w).flat_map(|w| pieces(w)).collect();
        if let Some(path) = lead(&plans[n], Round::Apart(&others)).filter(|p| !p.through) {
            ways[n] = Some(path.points);
        }
    }
    for (p, w) in plans.iter().zip(ways) {
        if let Some(points) = w {
            out.insert(p.arrow.id.clone(), Route { label: label(&points), points, pauses: vec![] });
        }
    }
    for (id, (points, label)) in &short {
        out.insert(id.clone(), Route { points: points.clone(), label: *label, pauses: vec![] });
    }
    for r in out.values_mut() {
        r.pauses = pauses(&r.points, &names);
    }
    place_labels(board, &walls, &mut out, &short);
    let crowded = crate::label::settle(board, &mut out);
    (out, crowded)
}

fn length(p: &[Point]) -> f64 {
    p.windows(2).map(|w| (w[0].0 - w[1].0).abs() + (w[0].1 - w[1].1).abs()).sum()
}
/// Where lines that run down cross the name of a section. There is always some line left before and after, and room for a head.
fn pauses(points: &[Point], names: &[Rect]) -> Vec<(usize, f64, f64)> {
    let mut out = vec![];
    for (k, w) in points.windows(2).enumerate().filter(|(_, w)| (w[0].0 - w[1].0).abs() < 0.5) {
        let (top, bottom) = (w[0].1.min(w[1].1) + LAST, w[0].1.max(w[1].1) - LAST);
        let mut here: Vec<(usize, f64, f64)> = names.iter().filter(|r| r.x - 3.0 < w[0].0 && w[0].0 < r.right() + 3.0 && r.y - 1.0 > top && r.bottom() + 1.0 < bottom).map(|r| (k, r.y - 1.0, r.bottom() + 1.0)).collect();
        here.sort_by(|a, b| a.1.total_cmp(&b.1));
        // In the direction of the line.
        if w[0].1 > w[1].1 {
            here = here.into_iter().rev().map(|(k, a, b)| (k, b, a)).collect();
        }
        out.extend(here);
    }
    out
}

/// Moves labels that would cover another arrow, another label, an item or the frame of a section. Right at the name of a section
/// they would read like a part of it.
fn place_labels(board: &Board, walls: &[&Item], routes: &mut BTreeMap<String, Route>, short: &BTreeMap<String, crate::snug::Way>) {
    let lines: Vec<(&str, Point, Point)> = {
        let all = routes.iter().filter_map(|(id, r)| Some((board.items.get_key_value(id)?.0, r)));
        all.flat_map(|(id, r)| r.points.windows(2).map(move |w| (id.as_str(), w[0], w[1]))).collect()
    };
    let rooms: Vec<Rect> = walls.iter().map(|i| if board.walls.contains(&i.id) { wall_name(i).grow(6.0) } else if i.kind == Kind::Section { crate::snug::name_room(i).grow(6.0) } else { i.rect() }).collect();
    let frames: Vec<Rect> = walls.iter().filter(|i| i.kind == Kind::Section).map(|i| i.rect()).collect();
    let mut taken: Vec<Rect> = short.iter().filter_map(|(id, w)| { let l = board.get(id).and_then(crate::look::label)?; Some(Rect::new(w.1.0 - l.w / 2.0, w.1.1 - l.h / 2.0, l.w, l.h)) }).collect();
    for (id, route) in routes.iter_mut().filter(|(id, _)| !short.contains_key(*id)) {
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
