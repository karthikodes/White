//! A board with sections reads like a page: rows from top to bottom in the order things were written, all from the same left
//! edge and equally far apart. Small sections share a row, a flow has one for itself, and the whole aims at the shape of a
//! window. A flow that is too long goes on in a second line, and one that leads into another stands so that the arrow
//! between them is straight. A form can say which parts stand in which row.
//!
//! Only new things and things that nobody holds are placed like this. Without sections, boards are laid out as `arrange` does.

use crate::arrange::{Edge, GAP, SIDE, edges_between, flow, is_heading, label_width, lay, part};
use crate::desk::{Desk, Dir};
use crate::frame::{alike, bare, has_gap};
use crate::look::{font_size, named, over, pad, up};
use crate::model::{Board, Item, Kind, Rect, Size};
use std::collections::{HashMap, HashSet};

/// The rows of a form: names of its parts. `sure` when somebody asked for this form, and not just any that would fit.
#[derive(Clone, Debug, Default)]
pub struct Rows {
    pub sure: bool,
    pub rows: Vec<Vec<String>>,
}

/// Between rows, and between things in a row.
const ROWS: f64 = 72.0;
const BESIDE: f64 = 48.0;
/// Between the lines of a flow that goes on below.
pub const LINES: f64 = 72.0;
/// The window a page is made for.
const WINDOW: (f64, f64) = (1440.0, 820.0);
/// Shown so large, everything can be read, and larger is no better.
pub const CLEAR: f64 = 0.8;
/// Boards with more than this are not laid out twice to compare.
pub const MANY: usize = 400;

/// How large a page of this size can be shown.
pub fn fits(w: f64, h: f64) -> f64 {
    (WINDOW.0 / (w + 80.0)).min(WINDOW.1 / (h + 80.0))
}

/// Something that keeps its shape while the page is made: a section, a flow of loose boxes, a heading with what is under it.
struct Block {
    /// Its units, and where they are in it.
    units: Vec<(usize, (f64, f64))>,
    w: f64,
    h: f64,
    /// Room for a name on top of its frame.
    over: f64,
    /// A flow has a row of its own.
    alone: bool,
    name: String,
}

/// Boxes in a section that are one line of arrows.
struct Chain {
    ids: Vec<String>,
    sizes: Vec<(f64, f64)>,
    gaps: Vec<f64>,
}

impl Chain {
    fn of(desk: &Desk, section: &str) -> Option<Chain> {
        let inside: Vec<&Item> = desk.board.solids().filter(|i| desk.parent.get(&i.id).is_some_and(|p| p == section)).collect();
        if inside.len() < 2 || inside.iter().any(|i| !matches!(i.kind, Kind::Box | Kind::Note | Kind::Image)) {
            return None;
        }
        let here: HashSet<&str> = inside.iter().map(|i| i.id.as_str()).collect();
        let mut next: HashMap<&str, (&str, f64)> = HashMap::new();
        let mut to: HashSet<&str> = HashSet::new();
        let mut arrows: Vec<&Item> = desk.board.arrows().collect();
        arrows.sort_by_key(|a| a.z);
        for a in arrows {
            let (Some(f), Some(t)) = (a.from.as_deref(), a.to.as_deref()) else { continue };
            if !here.contains(f) || !here.contains(t) {
                continue;
            }
            // The way back to an earlier one runs below. The row stays a row.
            let mut on = Some(t);
            while let Some(at) = on.filter(|at| *at != f) {
                on = next.get(at).map(|n| n.0);
            }
            if on.is_some() {
                continue;
            }
            let label = label_width(&a.text, font_size(Kind::Arrow, a.size));
            if next.insert(f, (t, label)).is_some() || !to.insert(t) {
                return None;
            }
        }
        let mut at = inside.iter().map(|i| i.id.as_str()).find(|i| !to.contains(i))?;
        let mut c = Chain { ids: vec![at.into()], sizes: vec![], gaps: vec![] };
        while let Some((t, label)) = next.get(at) {
            c.ids.push(t.to_string());
            c.gaps.push(GAP.max(if *label > 0.0 { up(label + 34.0, 24.0) } else { 0.0 }));
            at = t;
        }
        c.sizes = c.ids.iter().map(|i| (desk.board.items[i].w, desk.board.items[i].h)).collect();
        (c.ids.len() == inside.len()).then_some(c)
    }

    /// Lines of `per` boxes, all read from the left. `more` makes each gap wider.
    fn lay(&self, per: usize, more: f64) -> (Vec<(f64, f64)>, f64, f64) {
        let n = self.sizes.len();
        let mut wide = vec![0.0f64; per];
        let mut gaps = vec![0.0f64; per];
        let mut high = vec![0.0f64; n.div_ceil(per)];
        for k in 0..n {
            wide[k % per] = wide[k % per].max(self.sizes[k].0);
            high[k / per] = high[k / per].max(self.sizes[k].1);
            if k + 1 < n && (k + 1) % per != 0 {
                gaps[k % per] = gaps[k % per].max(self.gaps[k] + more);
            }
        }
        let x = |c: usize| (0..c).map(|j| wide[j] + gaps[j]).sum::<f64>();
        let y = |r: usize| high[..r].iter().map(|h| h + LINES).sum::<f64>();
        let at = (0..n).map(|k| {
            let (w, h) = self.sizes[k];
            ((x(k % per) + (wide[k % per] - w) / 2.0).round(), (y(k / per) + (high[k / per] - h) / 2.0).round())
        });
        let columns = per.min(n);
        (at.collect(), x(columns - 1) + wide[columns - 1], y(high.len()) - LINES)
    }
    /// How many stand in a line when it may be so wide. Lines are equally long as far as possible.
    fn per(&self, most: f64) -> usize {
        let n = self.sizes.len();
        (1..=n.div_ceil(2)).map(|lines| n.div_ceil(lines)).find(|per| self.lay(*per, 0.0).1 <= most).unwrap_or(n.div_ceil(n.div_ceil(2)).max(2)).max(2)
    }
    /// The middle of one of its boxes, from the left edge of the content.
    fn middle(&self, k: usize, more: f64) -> f64 {
        let (at, _, _) = self.lay(self.sizes.len(), more);
        at[k].0 + self.sizes[k].0 / 2.0
    }
}

/// The sections that follow each other like the steps of a plan, in that order, if this is one of them: at least three in one
/// line of arrows, all with nothing but a few notes. They stand side by side as columns, so that the way runs in one line.
pub fn steps(desk: &Desk, section: &str) -> Option<Vec<String>> {
    let is = |i: &str| desk.board.get(i).is_some_and(|i| i.kind == Kind::Section);
    let links: Vec<(&str, &str)> = desk.board.arrows().filter_map(|a| Some((a.from.as_deref()?, a.to.as_deref()?))).filter(|(f, t)| f != t && is(f) && is(t)).collect();
    // More than one way on, or back, and it is no longer a line.
    let next = |at: &str, back: bool| -> Result<Option<&str>, ()> {
        let mut all = links.iter().filter(|(f, t)| if back { *t == at } else { *f == at }).map(|(f, t)| if back { *f } else { *t });
        let one = all.next();
        if all.next().is_some() { Err(()) } else { Ok(one) }
    };
    let mut chain = vec![section];
    while let Some(before) = next(chain[0], true).ok()? {
        if chain.contains(&before) {
            return None;
        }
        chain.insert(0, before);
    }
    while let Some(after) = next(chain[chain.len() - 1], false).ok()? {
        if chain.contains(&after) || next(after, true).is_err() {
            return None;
        }
        chain.push(after);
    }
    let level = desk.parent.get(section);
    let notes = |s: &&str| {
        let inside: Vec<&Item> = desk.board.solids().filter(|i| desk.parent.get(&i.id).is_some_and(|p| p == *s)).collect();
        let joined = |i: &&Item| desk.board.arrows().any(|a| a.from.as_ref() == Some(&i.id) || a.to.as_ref() == Some(&i.id));
        desk.parent.get(*s) == level && (1..=7).contains(&inside.len()) && inside.iter().all(|i| i.kind == Kind::Note && !joined(i))
    };
    (chain.len() >= 3 && chain.iter().all(notes) && chain.iter().all(|s| next(s, false).is_ok())).then(|| chain.into_iter().map(str::to_string).collect())
}

/// Things in a section without arrows, in even rows. In a narrow place it has fewer columns.
struct Grid {
    ids: Vec<String>,
    sizes: Vec<(f64, f64)>,
    columns: usize,
}
impl Grid {
    fn of(desk: &Desk, section: &str) -> Option<Grid> {
        let mut inside: Vec<&Item> = desk.board.solids().filter(|i| desk.parent.get(&i.id).is_some_and(|p| p == section)).collect();
        let here = |e: &Option<String>| e.as_ref().is_some_and(|e| inside.iter().any(|i| i.id == *e));
        if inside.len() < 2 || inside.iter().any(|i| !matches!(i.kind, Kind::Box | Kind::Note)) || desk.board.arrows().any(|a| here(&a.from) && here(&a.to)) {
            return None;
        }
        inside.sort_by_key(|i| i.z);
        let mut edges: Vec<i64> = inside.iter().map(|i| i.x.round() as i64).collect();
        edges.sort();
        edges.dedup();
        Some(Grid { ids: inside.iter().map(|i| i.id.clone()).collect(), sizes: inside.iter().map(|i| (i.w, i.h)).collect(), columns: edges.len().min(inside.len()) })
    }
    fn lay(&self, columns: usize) -> (Vec<(f64, f64)>, f64, f64) {
        let at = crate::arrange::grid(&self.sizes, columns);
        let all = Rect::around(&at.iter().zip(&self.sizes).map(|(p, s)| Rect::new(p.0, p.1, s.0, s.1)).collect::<Vec<_>>()).unwrap();
        (at, all.w, all.h)
    }
}

/// Written behind a name in the rows of a form: these stand under each other, equally wide.
pub const STACKED: &str = " stacked";

/// One row of the page: its blocks, and the most columns that things in its sections may have.
#[derive(Clone, Debug)]
struct Row {
    blocks: Vec<usize>,
    columns: usize,
    /// One of several that are under each other like lanes.
    lane: bool,
}
const ANY: usize = 99;

/// All that is known about the page before its rows are.
struct Plan<'a> {
    /// Flows that no form speaks of may share a row, and what the form does not know goes where there is room.
    dense: bool,
    blocks: Vec<Block>,
    form: Option<&'a Vec<Vec<String>>>,
    hints: Vec<(usize, Dir, usize)>,
    /// Blocks that arrows join, with the room the words on them need.
    joined: HashMap<(usize, usize), f64>,
    grids: HashMap<usize, (Grid, (f64, f64))>,
    /// Steps of a plan, each with the next one.
    steps: Vec<(usize, usize)>,
}

impl Plan<'_> {
    /// Its size when things in it may have so many columns.
    fn size(&self, b: usize, columns: usize) -> (f64, f64) {
        match self.grids.get(&b).filter(|(g, _)| columns < g.columns) {
            Some((g, frame)) => { let (_, w, h) = g.lay(columns); (w + frame.0, h + frame.1) }
            None => (self.blocks[b].w, self.blocks[b].h),
        }
    }
    fn gap(&self, a: usize, b: usize) -> f64 {
        self.joined.get(&(a.min(b), a.max(b))).map_or(BESIDE, |label| GAP.max(if *label > 0.0 { up(label + 34.0, 24.0) } else { 0.0 }))
    }
    fn width(&self, row: &[usize], columns: usize) -> f64 {
        row.iter().map(|b| self.size(*b, columns).0).sum::<f64>() + row.windows(2).map(|w| self.gap(w[0], w[1])).sum::<f64>()
    }

    /// Which blocks stand in which row, when a row may be so wide.
    fn rows(&self, wide: f64) -> Vec<Row> {
        let mut out = self.unplaced(wide);
        // A place that somebody has given wins over everything, a form too. Each one may push another away once.
        for _ in 0..self.hints.len() {
            let mut moved = false;
            for (b, way, other) in &self.hints {
                let at = |rows: &Vec<Row>, b: usize| rows.iter().enumerate().find_map(|(r, row)| Some((r, row.blocks.iter().position(|o| *o == b)?)));
                let (Some(me), Some(o)) = (at(&out, *b), at(&out, *other)) else { continue };
                let right = match way {
                    Dir::Right => me.0 == o.0 && me.1 > o.1,
                    Dir::Left => me.0 == o.0 && me.1 < o.1,
                    Dir::Above => me.0 < o.0,
                    _ => me.0 > o.0,
                };
                if right {
                    continue;
                }
                moved = true;
                out[me.0].blocks.remove(me.1);
                out.retain(|r| !r.blocks.is_empty());
                let o = at(&out, *other).unwrap();
                match way {
                    Dir::Right => out[o.0].blocks.insert(o.1 + 1, *b),
                    Dir::Left => out[o.0].blocks.insert(o.1, *b),
                    _ => self.over_or_under(&mut out, o.0, *b, *way),
                }
            }
            if !moved {
                break;
            }
        }
        out
    }

    /// Whom a block stands over or under, if somebody said so.
    fn beside(&self, b: usize, way: Dir) -> Option<usize> {
        self.hints.iter().find(|h| h.0 == b && (h.1 == Dir::Above) == (way == Dir::Above) && !matches!(h.1, Dir::Left | Dir::Right)).map(|h| h.2)
    }
    /// Puts a block into the row over or under row `r`. Those that say the same of others in `r` are there already, and stay: they
    /// share the row, in the order of the ones they belong to.
    fn over_or_under(&self, out: &mut Vec<Row>, r: usize, b: usize, way: Dir) {
        let place = |o: usize| self.beside(o, way).and_then(|n| out[r].blocks.iter().position(|x| *x == n));
        let next = if way == Dir::Above { r.checked_sub(1) } else { Some(r + 1).filter(|n| *n < out.len()) };
        let mine = place(b);
        let shared = next.filter(|n| mine.is_some() && !out[*n].lane && out[*n].blocks.iter().all(|o| place(*o).is_some()));
        match shared {
            Some(n) => {
                let at = out[n].blocks.iter().filter(|o| place(**o) <= mine).count();
                out[n].blocks.insert(at, b);
            }
            None => out.insert(if way == Dir::Above { r } else { r + 1 }, Row { blocks: vec![b], columns: ANY, lane: false }),
        }
    }

    /// The same before anybody's places.
    fn unplaced(&self, wide: f64) -> Vec<Row> {
        let blocks = &self.blocks;
        let fit = |row: &[usize], b: usize, wide: f64| self.width(&[row, &[b]].concat(), ANY) <= wide;
        let shares = |row: &Row, b: usize| self.dense || !blocks[b].alone && !row.blocks.iter().any(|r| blocks[*r].alone);
        let room = |row: &Row, b: usize| !row.blocks.is_empty() && !row.lane && shares(row, b) && self.width(&[&row.blocks[..], &[b]].concat(), row.columns) <= wide;
        let one = |b: usize| Row { blocks: vec![b], columns: ANY, lane: false };
        let mut out: Vec<Row> = vec![];
        let Some(form) = self.form else {
            for b in 0..blocks.len() {
                let placed = self.hints.iter().find(|h| h.0 == b).and_then(|(_, way, other)| Some((*way, out.iter().position(|r| r.blocks.contains(other))?, *other)));
                match placed {
                    Some((way @ (Dir::Right | Dir::Left), r, other)) => {
                        let at = out[r].blocks.iter().position(|o| *o == other).unwrap();
                        out[r].blocks.insert(if way == Dir::Right { at + 1 } else { at }, b);
                    }
                    Some((way, r, _)) => self.over_or_under(&mut out, r, b, way),
                    _ if out.last().is_some_and(|r| room(r, b)) => out.last_mut().unwrap().blocks.push(b),
                    _ => out.push(one(b)),
                }
            }
            return out;
        };
        // Exact names first, so that a similar one does not take the place of the right one.
        let mut whose: Vec<Option<(usize, usize)>> = vec![None; blocks.len()];
        for exact in [true, false] {
            for (r, row) in form.iter().enumerate() {
                for (k, part) in row.iter().enumerate().filter(|(_, p)| !is_open(p)) {
                    let want = bare(part);
                    let same = |b: &usize| whose[*b].is_none() && !blocks[*b].name.is_empty() && { let own = bare(&blocks[*b].name); if exact { own == want } else { alike(&own, &want) } };
                    if let Some(b) = (0..blocks.len()).find(same).filter(|_| !whose.contains(&Some((r, k)))) {
                        whose[b] = Some((r, k));
                    }
                }
            }
        }
        // A part whose name the form leaves open takes every section that is left.
        let open = form.iter().enumerate().find_map(|(r, row)| Some((r, row.iter().position(|p| is_open(p))?)));
        if let Some(open) = open {
            (0..blocks.len()).filter(|b| whose[*b].is_none() && !blocks[*b].name.is_empty()).collect::<Vec<_>>().into_iter().for_each(|b| whose[b] = Some(open));
        }
        for (r, parts) in form.iter().enumerate() {
            let mut row: Vec<usize> = (0..blocks.len()).filter(|b| whose[*b].is_some_and(|w| w.0 == r)).collect();
            row.sort_by_key(|b| (whose[*b], *b));
            if parts.iter().any(|p| p.ends_with(STACKED)) {
                out.extend(row.into_iter().map(|b| Row { lane: true, ..one(b) }));
                continue;
            }
            if row.is_empty() {
                continue;
            }
            // Rather fewer columns inside than a second line of sections.
            if let Some(columns) = [ANY, 3, 2, 1].into_iter().find(|c| self.width(&row, *c) <= wide) {
                out.push(Row { blocks: row, columns, lane: false });
                continue;
            }
            let mut line: Vec<usize> = vec![];
            for b in row {
                if !line.is_empty() && !fit(&line, b, wide) {
                    out.push(Row { blocks: std::mem::take(&mut line), columns: ANY, lane: false });
                }
                line.push(b);
            }
            out.push(Row { blocks: line, columns: ANY, lane: false });
        }
        // What the form does not know goes into the next row with room, after what it was written after.
        for b in (0..blocks.len()).filter(|b| whose[*b].is_none()) {
            // Next to what its arrows lead to, or in the order in which it was written.
            let tied = out.iter().rposition(|r| r.blocks.iter().any(|o| *o < b && self.joined.contains_key(&(*o, b))));
            if let Some(r) = tied.filter(|_| !self.dense) {
                out.insert(r + 1, one(b));
                continue;
            }
            // A flow of the form keeps its row for itself.
            let known = |r: &Row| r.blocks.iter().any(|o| blocks[*o].alone && whose[*o].is_some());
            let after = tied.or((0..b).rev().find_map(|p| out.iter().position(|r| r.blocks.contains(&p))));
            match after.and_then(|a| (a..out.len()).find(|r| !known(&out[*r]) && room(&out[*r], b))) {
                Some(r) => out[r].blocks.push(b),
                None => out.insert(after.map_or(0, |a| a + 1), one(b)),
            }
        }
        out
    }

    /// Where each block goes when these are the rows, how large it is there, and how large the page is.
    fn set(&self, rows: &[Row]) -> (Vec<Rect>, f64, f64) {
        let mut at = vec![Rect::new(0.0, 0.0, 0.0, 0.0); self.blocks.len()];
        let (mut y, mut wide) = (0.0, 0.0f64);
        // Rows with as many sections as the one before share its columns, if none of them gets much wider by that.
        let mut columns: Vec<Vec<f64>> = rows.iter().map(|r| r.blocks.iter().map(|b| self.size(*b, r.columns).0).collect()).collect();
        let plain = |r: &Row| !r.blocks.iter().any(|b| self.blocks[*b].alone || self.blocks[*b].name.is_empty());
        let mut k = 0;
        while k < rows.len() {
            let same = (k..rows.len()).take_while(|j| rows[*j].blocks.len() == rows[k].blocks.len() && rows[*j].lane == rows[k].lane && (rows[k].lane || plain(&rows[*j]))).count();
            if same > 1 && (rows[k].lane || rows[k].blocks.len() > 1) {
                for c in 0..rows[k].blocks.len() {
                    let most = (k..k + same).map(|j| columns[j][c]).fold(0.0, f64::max);
                    if rows[k].lane || (k..k + same).all(|j| columns[j][c] >= most * 0.6) {
                        (k..k + same).for_each(|j| columns[j][c] = most);
                    }
                }
            }
            k += same.max(1);
        }
        for (row, columns) in rows.iter().zip(&columns) {
            let over = row.blocks.iter().map(|b| self.blocks[*b].over).fold(0.0, f64::max);
            let high = row.blocks.iter().map(|b| self.size(*b, row.columns).1 - self.blocks[*b].over).fold(0.0, f64::max);
            // Frames that are joined, or nearly as high as the highest, end at the same height.
            let joined = row.blocks.windows(2).any(|w| self.joined.contains_key(&(w[0].min(w[1]), w[0].max(w[1]))));
            // Whoever stands to the left of one that was to stand under somebody begins further left, and pushes nobody.
            let mut x = 0.0;
            let mut before = 0.0;
            for (k, b) in row.blocks.iter().enumerate() {
                if let Some(o) = self.beside(*b, Dir::Below).filter(|o| at[*o].w > 0.0) {
                    x = at[o].x - before;
                    break;
                }
                before += columns[k] + row.blocks.get(k + 1).map_or(0.0, |n| self.gap(*b, *n));
            }
            for (k, b) in row.blocks.iter().enumerate() {
                // Under whom it was to stand, or as little to the right of that as there is room for.
                if let Some(o) = self.beside(*b, Dir::Below).filter(|o| at[*o].w > 0.0) {
                    x = f64::max(x, at[o].x);
                }
                let own = self.size(*b, row.columns).1 - self.blocks[*b].over;
                at[*b] = Rect::new(x, y + over - self.blocks[*b].over, columns[k], if joined || own >= high * 0.7 { high } else { own } + self.blocks[*b].over);
                x += columns[k] + row.blocks.get(k + 1).map_or(0.0, |n| self.gap(*b, *n));
            }
            wide = wide.max(x);
            y += over + high + ROWS;
        }
        // The same for those over somebody, from the bottom up. Whoever stands to the right moves along.
        for row in rows.iter().rev() {
            if let Some((b, o)) = row.blocks.iter().find_map(|b| Some((*b, self.beside(*b, Dir::Above)?))) {
                let by = at[o].x - at[b].x;
                row.blocks.iter().for_each(|b| at[*b].x += by);
            }
            let mut end = f64::NEG_INFINITY;
            for (k, b) in row.blocks.iter().enumerate() {
                let want = self.beside(*b, Dir::Above).map_or(at[*b].x, |o| at[o].x.max(at[*b].x));
                at[*b].x = want.max(end);
                end = at[*b].right() + row.blocks.get(k + 1).map_or(0.0, |n| self.gap(*b, *n));
            }
            wide = wide.max(end);
        }
        let left = at.iter().map(|r| r.x).fold(f64::INFINITY, f64::min).min(0.0);
        at.iter_mut().for_each(|r| r.x -= left);
        wide -= left;
        (at, wide, (y - ROWS).max(0.0))
    }

    /// The rows that let the page be shown the largest.
    fn best(&self) -> (Vec<Row>, f64) {
        let widest = self.blocks.iter().map(|b| b.w).fold(0.0, f64::max);
        let mut found: Option<(Vec<Row>, f64)> = None;
        for wide in [widest, 900.0, 1100.0, 1300.0, 1500.0, 1750.0, 2000.0, 2300.0].into_iter().filter(|w| *w >= widest) {
            let r = self.rows(wide);
            let (_, w, h) = self.set(&r);
            // The way through a plan is read in one line, unless that makes it much smaller.
            let torn = self.steps.iter().filter(|(a, b)| !r.iter().any(|r| r.blocks.contains(a) && r.blocks.contains(b))).count();
            let worth = fits(w, h) * 0.75f64.powi(torn as i32);
            if found.as_ref().is_none_or(|f| worth > f.1 * 1.02) {
                found = Some((r, worth));
            }
        }
        found.unwrap()
    }
}

/// A part of a form whose name is left open, as in `<Who> stacked`.
fn is_open(part: &str) -> bool {
    has_gap(part.trim_end_matches(STACKED))
}

/// The form that is meant, if one is: most of its parts, or most of the sections, have its names.
fn form_for<'a>(forms: &'a [Rows], names: &[String]) -> Option<&'a Vec<Vec<String>>> {
    let own: Vec<String> = names.iter().map(|n| bare(n)).collect();
    let mut found: Option<(usize, &Rows)> = None;
    for f in forms {
        let parts: Vec<String> = f.rows.iter().flatten().filter(|p| !is_open(p)).map(|p| bare(p)).collect();
        let hits = parts.iter().filter(|p| own.iter().any(|o| o == *p || alike(o, p))).count();
        let enough = if f.sure { hits >= 2 || hits == parts.len() && hits > 0 } else { hits >= 3 && hits * 5 >= own.len() * 3 && hits * 2 >= parts.len() };
        if enough && found.as_ref().is_none_or(|b| hits > b.0) {
            found = Some((hits, f));
        }
    }
    found.map(|f| &f.1.rows)
}

fn is_section(desk: &Desk, unit: &(Vec<String>, Rect)) -> bool {
    unit.0.len() == 1 && desk.board.get(&unit.0[0]).is_some_and(|i| i.kind == Kind::Section)
}

/// Lays out units on one level. `own` are sections whose inside the program has laid out itself, so that it may break
/// their flow or make it wider. Returns where each unit goes, and makes `units` say how large they are now.
pub fn page(desk: &mut Desk, units: &mut [(Vec<String>, Rect)], own: &HashSet<String>, down: bool) -> Vec<(f64, f64)> {
    let edges = edges_between(desk, units);
    let as_flow = |desk: &Desk, units: &[(Vec<String>, Rect)]| lay(desk, units, &edges, &|s, e| flow(s, e, down));
    let sections = units.iter().filter(|u| is_section(desk, u)).count();
    if sections < 2 && desk.hints.is_empty() || !can_be(units.iter().filter(|u| u.0.len() == 1).filter_map(|u| desk.board.get(&u.0[0])), down) || units.iter().any(|u| desk.rules.contains(&u.0[0])) {
        return as_flow(desk, units);
    }
    let names: Vec<String> = units.iter().filter(|u| u.0.len() == 1).filter_map(|u| desk.board.get(&u.0[0])).filter(|i| matches!(i.kind, Kind::Section | Kind::Table)).map(|i| crate::chalk::called(i).to_string()).collect();
    let forms = desk.forms.clone();
    let form = form_for(&forms, &names);
    if desk.board.items.len() > MANY {
        return as_page(desk, units, &edges, own, form, false);
    }
    // Both ways to fill the rows are tried, and the tidier one is taken. A page is easier to read when each flow has its row.
    let mut ways = vec![];
    for (dense, more) in [(false, 3.0), (true, 0.0)] {
        let (mut desk, mut units) = (desk.clone(), units.to_vec());
        let at = as_page(&mut desk, &mut units, &edges, own, form, dense);
        ways.push((tidiness(&desk, &units, &at) + more, desk, units, at));
    }
    // Without a form it may also be one flow, unless somebody said how the sections stand to each other.
    if form.is_none() && desk.hints.is_empty() && !edges.is_empty() {
        let at = as_flow(desk, units);
        ways.push((tidiness(desk, units, &at), desk.clone(), units.to_vec(), at));
    }
    let (_, new, sizes, at) = ways.into_iter().reduce(|a, b| if b.0 > a.0 { b } else { a }).unwrap();
    *desk = new;
    units.clone_from_slice(&sizes);
    at
}

/// Whether these can be a page. With several headings each of them has a part of its own.
pub fn can_be<'a>(items: impl Iterator<Item = &'a Item>, down: bool) -> bool {
    !down && items.filter(|i| i.kind == Kind::Text && matches!(i.size, Size::L | Size::Xl)).count() < 2
}

/// How tidy these units would look at these places, on their own.
fn tidiness(desk: &Desk, units: &[(Vec<String>, Rect)], at: &[(f64, f64)]) -> f64 {
    let mut b = Board::default();
    for ((ids, r), p) in units.iter().zip(at) {
        for id in ids.iter().flat_map(|i| desk.unit(i)) {
            if let Some(i) = desk.board.get(&id).filter(|i| i.is_solid()) {
                b.items.insert(id.clone(), i.clone());
                b.shift(&id, p.0 - r.x, p.1 - r.y);
            }
        }
    }
    let there = |e: &Option<String>| e.as_ref().is_some_and(|e| b.items.contains_key(e));
    let arrows: Vec<Item> = desk.board.arrows().filter(|a| there(&a.from) && there(&a.to)).cloned().collect();
    arrows.into_iter().for_each(|a| drop(b.items.insert(a.id.clone(), a)));
    crate::order::order(&b).points
}

fn as_page(desk: &mut Desk, units: &mut [(Vec<String>, Rect)], edges: &[Edge], own: &HashSet<String>, form: Option<&Vec<Vec<String>>>, dense: bool) -> Vec<(f64, f64)> {
    let blocks = blocks(desk, units, edges);
    let whose = |u: usize| blocks.iter().position(|b| b.units.iter().any(|(v, _)| *v == u)).unwrap();
    let find = |id: &str| units.iter().position(|u| u.0[0] == id).map(whose);
    let hints = desk.hints.iter().filter_map(|(id, way, other)| Some((find(id)?, *way, find(other)?))).filter(|h| h.0 != h.2).collect();
    let mut joined: HashMap<(usize, usize), f64> = HashMap::new();
    for e in edges {
        let (a, b) = (whose(e.from), whose(e.to));
        if a != b {
            let label = joined.entry((a.min(b), a.max(b))).or_default();
            *label = label.max(e.label);
        }
    }
    let first = |b: &Block| units[b.units[0].0].0[0].clone();
    let steps = blocks.windows(2).enumerate().filter(|(_, w)| steps(desk, &first(&w[0])).is_some_and(|c| c.contains(&first(&w[1])))).map(|(k, _)| (k, k + 1)).collect();
    let mut plan = Plan { dense, blocks, form, hints, joined, grids: HashMap::new(), steps };
    // Sections whose inside may be changed, with their block.
    let mut chains: Vec<(usize, String, Chain)> = vec![];
    let mut frames: HashMap<usize, String> = HashMap::new();
    for k in 0..plan.blocks.len() {
        let [(u, _)] = plan.blocks[k].units[..] else { continue };
        if !is_section(desk, &units[u]) {
            continue;
        }
        let id = units[u].0[0].clone();
        let may = own.contains(&id) && !desk.is_fixed(&id);
        let s = &desk.board.items[&id];
        let frame = (2.0 * pad(s), pad(s) + crate::look::pad_above(s) + over(s));
        if may {
            frames.insert(k, id.clone());
            if let Some(g) = Grid::of(desk, &id) {
                plan.grids.insert(k, (g, frame));
            }
        }
        let found = Chain::of(desk, &id).filter(|c| c.ids.len() > 2);
        plan.blocks[k].alone |= found.is_some();
        if let Some(c) = found.filter(|_| may) {
            chains.push((k, id, c));
        }
    }
    let sized = |plan: &mut Plan, most: f64| {
        for (k, id, c) in &chains {
            let (_, w, h) = c.lay(c.per(most), 0.0);
            let s = &desk.board.items[id];
            (plan.blocks[*k].w, plan.blocks[*k].h) = (w + 2.0 * pad(s), h + pad(s) + crate::look::pad_above(s) + over(s));
        }
    };
    // A second line has to be worth it: the whole page is then shown clearly larger.
    let mut choice = (f64::INFINITY, 0.0);
    for most in [f64::INFINITY, 2600.0, 2200.0, 1800.0, 1400.0, 1100.0] {
        sized(&mut plan, most);
        let more: usize = chains.iter().map(|c| c.2.ids.len().div_ceil(c.2.per(most)) - 1).sum();
        let worth = plan.best().1.min(CLEAR) * 0.9f64.powi(more as i32);
        if worth > choice.1 * 1.02 {
            choice = (most, worth);
        }
    }
    let most = choice.0;
    sized(&mut plan, most);
    let (rows, _) = plan.best();
    // An arrow between two flows is straight when its two ends stand above each other. The shorter one gets wider gaps.
    let first = |k: usize| rows.iter().any(|r| r.blocks[0] == k);
    let mut more: Vec<f64> = vec![0.0; chains.len()];
    let mut settled: HashSet<usize> = HashSet::new();
    let widest = plan.blocks.iter().map(|b| b.w).fold(0.0, f64::max);
    for a in 0..chains.len() {
        for b in 0..chains.len() {
            let whole = |c: usize| chains[c].2.per(most) == chains[c].2.ids.len() && first(chains[c].0);
            if a == b || settled.contains(&a) || !whole(a) || !whole(b) {
                continue;
            }
            // From the last box of `a` that is joined to one of `b`.
            let joins = |i: &str, j: &str| desk.board.arrows().any(|w| { let e = (w.from.as_deref(), w.to.as_deref()); e == (Some(i), Some(j)) || e == (Some(j), Some(i)) });
            let pair = (0..chains[a].2.ids.len()).rev().find_map(|i| Some((i, (0..chains[b].2.ids.len()).find(|j| joins(&chains[a].2.ids[i], &chains[b].2.ids[*j]))?)));
            let Some((i, j)) = pair.filter(|p| p.0 > 0) else { continue };
            let short = chains[b].2.middle(j, more[b]) - chains[a].2.middle(i, 0.0);
            let each = short / i as f64;
            let end = plan.blocks[chains[a].0].w + each * (chains[a].2.ids.len() - 1) as f64;
            if short > 0.5 && each <= 260.0 && end <= widest + 1.0 {
                more[a] = each;
                plan.blocks[chains[a].0].w = end;
                settled.extend([a, b]);
            }
        }
    }
    let (at, _, _) = plan.set(&rows);
    let mut moved: Vec<(&String, &Vec<String>, Vec<(f64, f64)>)> = chains.iter().enumerate().map(|(n, (_, id, c))| (id, &c.ids, c.lay(c.per(most), more[n]).0)).collect();
    for row in &rows {
        let narrow = row.blocks.iter().filter_map(|b| Some((frames.get(b)?, &plan.grids.get(b)?.0))).filter(|(_, g)| row.columns < g.columns);
        moved.extend(narrow.map(|(id, g)| (id, &g.ids, g.lay(row.columns).0)));
    }
    for (id, ids, places) in moved {
        let s = desk.board.items[id].rect();
        let (inset, down) = (pad(&desk.board.items[id]), crate::look::pad_above(&desk.board.items[id]));
        for (i, p) in ids.iter().zip(places) {
            let b = desk.board.items.get_mut(i).unwrap();
            (b.x, b.y) = (s.x + inset + p.0, s.y + down + p.1);
        }
        desk.shrink_wrap(id);
    }
    for (b, id) in &frames {
        let s = desk.board.items.get_mut(id).unwrap();
        (s.w, s.h) = (s.w.max(at[*b].w).round(), s.h.max(at[*b].h - plan.blocks[*b].over).round());
    }
    let mut out = vec![(0.0, 0.0); units.len()];
    for (b, p) in plan.blocks.iter().zip(&at) {
        b.units.iter().for_each(|(u, q)| out[*u] = ((p.x + q.0).round(), (p.y + q.1).round()));
    }
    for u in units.iter_mut() {
        u.1 = Rect::around(&u.0.iter().map(|i| desk.rect(i)).collect::<Vec<_>>()).unwrap();
    }
    out
}

/// Units that belong together: loose boxes with what their arrows join them to, a heading with what comes under it, and other
/// loose things that were written one after the other.
fn blocks(desk: &Desk, units: &[(Vec<String>, Rect)], edges: &[Edge]) -> Vec<Block> {
    let n = units.len();
    let section: Vec<bool> = units.iter().map(|u| is_section(desk, u)).collect();
    let mut group: Vec<usize> = (0..n).collect();
    // Small numbers of groups, so the simplest way will do.
    let mut join = |a: usize, b: usize| {
        let (x, y) = (group[a].min(group[b]), group[a].max(group[b]));
        group.iter_mut().filter(|g| **g == y).for_each(|g| *g = x);
    };
    edges.iter().filter(|e| !section[e.from] || !section[e.to]).for_each(|e| join(e.from, e.to));
    let linked = |i: usize| edges.iter().any(|e| (e.from == i || e.to == i) && (!section[e.from] || !section[e.to]));
    let table = |i: usize| units[i].0.len() == 1 && desk.board.get(&units[i].0[0]).is_some_and(|t| t.kind == Kind::Table);
    let mut before: Option<usize> = None;
    for i in 0..n {
        if section[i] || linked(i) || table(i) {
            before = None;
            continue;
        }
        if let Some(b) = before.filter(|_| !is_heading(desk, &units[i].0[0])) {
            join(b, i);
        }
        before = Some(i);
    }
    let mut out: Vec<Block> = vec![];
    for g in 0..n {
        let members: Vec<usize> = (0..n).filter(|i| group[*i] == g).collect();
        if members.is_empty() {
            continue;
        }
        let own: Vec<(Vec<String>, Rect)> = members.iter().map(|i| units[*i].clone()).collect();
        let place = |i: usize| members.iter().position(|m| *m == i);
        let inner: Vec<Edge> = edges.iter().filter_map(|e| Some(Edge { from: place(e.from)?, to: place(e.to)?, ..*e })).collect();
        let at = if members.len() == 1 { vec![(0.0, 0.0)] } else { part(desk, &own, &inner, &|s, e| flow(s, e, false)) };
        let all = Rect::around(&at.iter().zip(&own).map(|(p, u)| Rect::new(p.0, p.1, u.1.w, u.1.h)).collect::<Vec<_>>()).unwrap();
        let one = desk.board.get(&own[0].0[0]).filter(|_| members.len() == 1 && own[0].0.len() == 1);
        let name = one.filter(|i| matches!(i.kind, Kind::Section | Kind::Table)).map_or(String::new(), |i| crate::chalk::called(i).to_string());
        // A section with arrows in it that needs much room.
        let flows = one.is_some_and(|i| i.kind == Kind::Section && all.w > 700.0 && {
            let inside: HashSet<String> = desk.unit(&i.id).into_iter().collect();
            desk.board.arrows().any(|a| a.from.as_ref().is_some_and(|f| inside.contains(f)) && a.to.as_ref().is_some_and(|t| inside.contains(t)))
        });
        out.push(Block {
            over: one.map_or(0.0, named),
            units: members.iter().zip(at).map(|(u, p)| (*u, (p.0 - all.x, p.1 - all.y))).collect(),
            w: all.w, h: all.h, alone: flows || !inner.is_empty(), name,
        });
    }
    // What was written between two steps comes after the last one.
    let id = |b: &Block| units[b.units[0].0].0[0].clone();
    for k in 0..out.len() {
        let Some(chain) = steps(desk, &id(&out[k])).filter(|c| !out[..k].iter().any(|b| c.contains(&id(b)))) else { continue };
        let (mut own, others): (Vec<Block>, Vec<Block>) = out.drain(k..).partition(|b| chain.contains(&id(b)));
        own.sort_by_key(|b| chain.iter().position(|c| *c == id(b)));
        out.extend(own.into_iter().chain(others));
    }
    out
}

/// Under the last row of a page that is there, or in it if there is room: where new sections go. `old` is all of it.
pub fn next_row(desk: &Desk, new: &HashSet<String>, old: &Rect, w: f64) -> (f64, f64) {
    let tops: Vec<Rect> = desk.board.solids().filter(|i| !new.contains(&i.id) && !desk.parent.contains_key(&i.id)).map(crate::look::outer).collect();
    let last = tops.iter().map(|r| r.y).fold(f64::NEG_INFINITY, f64::max);
    let row: Vec<&Rect> = tops.iter().filter(|r| (r.y - last).abs() < 4.0).collect();
    let end = row.iter().map(|r| r.right()).fold(old.x, f64::max);
    let clear = !tops.iter().any(|r| (r.y - last).abs() >= 4.0 && r.bottom() > last - SIDE && r.right() > end);
    if clear && end + BESIDE + w <= old.right() + 1.0 { (end + BESIDE, last) } else { (old.x, old.bottom() + ROWS) }
}
