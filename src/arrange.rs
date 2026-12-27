//! Tidying: flow, tree, grid and columns. Works on units, and a section with its contents is one unit.

use crate::desk::{Desk, Dir};
use crate::look::{Role, font_size, pad, text_width, up};
use crate::model::{Kind, Rect, Size};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Flow,
    Tree,
    Grid,
    Columns,
}

#[derive(Clone, Copy)]
pub struct Edge {
    pub from: usize,
    pub to: usize,
    pub label: f64,
    /// How far the joined item's middle is from the middle of its unit, at each end.
    pub from_at: (f64, f64),
    pub to_at: (f64, f64),
}

pub const GAP: f64 = 96.0;
pub const SIDE: f64 = 48.0;

pub fn label_width(text: &str, size: f64) -> f64 {
    text.split('\n').map(|l| text_width(l, size, Role::Label)).fold(0.0, f64::max)
}

pub fn is_heading(desk: &Desk, id: &str) -> bool {
    desk.board.get(id).is_some_and(|t| t.kind == Kind::Text && matches!(t.size, Size::L | Size::Xl))
}

/// Room above and below a line across the board, and between the parts of a board.
pub const ABOVE: f64 = 60.0;
pub const BELOW: f64 = 36.0;
const PARTS: f64 = 72.0;

/// Lays out units. Several headings, or lines across, make parts of a board: each heading with what comes after it. Parts
/// stand beside each other, and a line across begins a new row of them.
pub fn lay(
    desk: &Desk, units: &[(Vec<String>, Rect)], edges: &[Edge], how: &dyn Fn(&[(f64, f64)], &[Edge]) -> Vec<(f64, f64)>,
) -> Vec<(f64, f64)> {
    let named = |id: &str| desk.board.get(id).is_some_and(|t| t.kind == Kind::Table && !t.text.starts_with('\n'));
    let heading = |i: usize| matches!(&units[i].0[..], [one] if is_heading(desk, one) || named(one)) && !edges.iter().any(|e| e.from == i || e.to == i);
    let rule = |i: usize| desk.rules.contains(&units[i].0[0]);
    if (0..units.len()).filter(|i| heading(*i)).count() < 2 && !(0..units.len()).any(rule) {
        return part(desk, units, edges, how);
    }
    // Rows of parts, each with its units.
    let mut rows: Vec<Vec<Vec<usize>>> = vec![vec![vec![]]];
    for i in 0..units.len() {
        let row = rows.last_mut().unwrap();
        if rule(i) && row.iter().any(|p| !p.is_empty()) {
            rows.push(vec![vec![i]]);
        } else if heading(i) && !row.last().unwrap().is_empty() {
            row.push(vec![i]);
        } else {
            row.last_mut().unwrap().push(i);
        }
    }
    let mut at = vec![(0.0, 0.0); units.len()];
    // Every part by itself, from its own corner, and how large it is.
    let mut size_of = |p: &Vec<usize>| {
        let own: Vec<_> = p.iter().map(|i| units[*i].clone()).collect();
        let place = |i: usize| p.iter().position(|j| *j == i);
        let inner: Vec<Edge> = edges.iter().filter_map(|e| Some(Edge { from: place(e.from)?, to: place(e.to)?, ..*e })).collect();
        let found = part(desk, &own, &inner, how);
        let all = Rect::around(&found.iter().zip(&own).map(|(f, u)| Rect::new(f.0, f.1, u.1.w, u.1.h)).collect::<Vec<_>>()).unwrap();
        p.iter().zip(found).for_each(|(i, f)| at[*i] = (f.0 - all.x, f.1 - all.y));
        (all.w, all.h)
    };
    let sizes: Vec<Vec<(f64, f64)>> = rows.iter().map(|r| r.iter().map(&mut size_of).collect()).collect();
    // Without lines to say where, a row goes on until it is much wider than what is below it would be tall.
    let area: f64 = sizes.iter().flatten().map(|s| (s.0 + PARTS) * (s.1 + PARTS)).sum();
    let most = 1500f64.max((area * 2.2).sqrt());
    // The second part of each row begins where that of the others does, if that costs little.
    let first = sizes.iter().filter(|r| r.len() > 1).map(|r| r[0].0).fold(0.0, f64::max);
    let mut y = 0.0;
    for (n, (row, sizes)) in rows.iter().zip(&sizes).enumerate() {
        if n > 0 {
            y += ABOVE + BELOW;
        }
        let (mut x, mut high) = (0.0, 0.0f64);
        for (k, (p, s)) in row.iter().zip(sizes).enumerate() {
            if x > 0.0 && x + s.0 > most {
                (x, y, high) = (0.0, y + high + ABOVE + BELOW, 0.0);
            }
            p.iter().for_each(|i| at[*i] = (at[*i].0 + x, at[*i].1 + y));
            x += PARTS + if k == 0 && first - s.0 < 320.0 { first.max(s.0) } else { s.0 };
            high = high.max(s.1);
        }
        y += high;
    }
    at
}

/// One part: units joined by arrows with `how`, headings on top, and everything else without arrows in rows underneath.
pub fn part(
    desk: &Desk, units: &[(Vec<String>, Rect)], edges: &[Edge], how: &dyn Fn(&[(f64, f64)], &[Edge]) -> Vec<(f64, f64)>,
) -> Vec<(f64, f64)> {
    let size = |i: usize| (units[i].1.w, units[i].1.h);
    let linked = |i: usize| edges.iter().any(|e| e.from == i || e.to == i);
    let heading = |i: usize| matches!(&units[i].0[..], [one] if is_heading(desk, one));
    let (joined, rest): (Vec<usize>, Vec<usize>) = (0..units.len()).partition(|i| linked(*i));
    let (heads, loose): (Vec<usize>, Vec<usize>) = rest.into_iter().partition(|i| heading(*i));
    let mut at = vec![(0.0, 0.0); units.len()];
    let (mut wide, mut y) = (0.0f64, 0.0f64);
    if !joined.is_empty() {
        let place = |i: usize| joined.iter().position(|j| *j == i).unwrap();
        let inner: Vec<Edge> = edges.iter().map(|e| Edge { from: place(e.from), to: place(e.to), ..*e }).collect();
        let found = how(&joined.iter().map(|i| size(*i)).collect::<Vec<_>>(), &inner);
        for (i, p) in joined.iter().zip(found) {
            at[*i] = p;
            wide = wide.max(p.0 + size(*i).0);
            y = y.max(p.1 + size(*i).1 + SIDE * 1.5);
        }
    }
    // Wide rather than tall, like the screen it will be looked at on.
    let area: f64 = loose.iter().map(|i| (size(*i).0 + SIDE) * (size(*i).1 + SIDE)).sum();
    let room = wide.max((loose.iter().map(|i| size(*i).0 + SIDE).sum::<f64>()).min(900f64.max((area * 1.9).sqrt())));
    let (mut x, mut row) = (0.0, 0.0f64);
    for i in loose {
        if x > 0.0 && x + size(i).0 > room {
            (x, y, row) = (0.0, y + row + SIDE, 0.0);
        }
        at[i] = (x, y);
        x += size(i).0 + SIDE;
        row = row.max(size(i).1);
    }
    let mut top = 0.0;
    for i in heads.into_iter().rev() {
        top -= size(i).1 + 36.0;
        at[i] = (0.0, top);
    }
    at
}

/// Layers along the arrows, for units that all have some. `down` swaps the two directions.
pub fn flow(sizes: &[(f64, f64)], edges: &[Edge], down: bool) -> Vec<(f64, f64)> {
    let n = sizes.len();
    // "along" is the way the arrows go, "across" is the other way.
    let along = |i: usize| if down { sizes[i].1 } else { sizes[i].0 };
    let across = |i: usize| if down { sizes[i].0 } else { sizes[i].1 };
    let mut group: Vec<usize> = (0..n).collect();
    fn root(g: &mut Vec<usize>, i: usize) -> usize {
        let mut i = i;
        while g[i] != i {
            g[i] = g[g[i]];
            i = g[i];
        }
        i
    }
    for e in edges {
        let (a, b) = (root(&mut group, e.from), root(&mut group, e.to));
        group[a.max(b)] = a.min(b);
    }
    let mut parts: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in 0..n {
        parts.entry(root(&mut group, i)).or_default().push(i);
    }
    let mut at = vec![(0.0, 0.0); n];
    let mut top = 0.0;
    for members in parts.into_values() {
        let mut places = layers(&members, &along, &across, edges, down);
        // Large things one after the other begin at the same height, like columns on a page.
        let starts: HashSet<u64> = places.values().map(|p| p.0.to_bits()).collect();
        if !down && starts.len() == members.len() && members.iter().all(|m| across(*m) > 150.0) {
            places.values_mut().for_each(|p| p.1 = 0.0);
        } else if !down {
            fold(&mut places, sizes, edges);
        }
        let height = members.iter().map(|m| places[m].1 + across(*m)).fold(0.0, f64::max);
        for m in &members {
            let (a, c) = places[m];
            at[*m] = (a, top + c);
        }
        top += height + SIDE * 1.5;
    }
    if down { at.into_iter().map(|(a, c)| (c, a)).collect() } else { at }
}

fn layers(
    members: &[usize], along: &dyn Fn(usize) -> f64, across: &dyn Fn(usize) -> f64, edges: &[Edge], down: bool,
) -> HashMap<usize, (f64, f64)> {
    let place: HashMap<usize, usize> = members.iter().enumerate().map(|(k, m)| (*m, k)).collect();
    let n = members.len();
    let off = |at: (f64, f64)| if down { at.0 } else { at.1 };
    let mut links: Vec<(usize, usize, f64, f64, f64)> = edges
        .iter()
        .filter(|e| e.from != e.to && place.contains_key(&e.from) && place.contains_key(&e.to))
        .map(|e| (place[&e.from], place[&e.to], e.label, off(e.from_at), off(e.to_at)))
        .collect();
    // Arrows run forward in the order they were drawn. One that closes a loop is turned round.
    let mut out: Vec<Vec<usize>> = vec![vec![]; n];
    let mut turned: Vec<(usize, usize)> = vec![];
    for l in &mut links {
        let mut seen = vec![false; n];
        let mut stack = vec![l.1];
        while let Some(v) = stack.pop() {
            if !std::mem::replace(&mut seen[v], true) {
                stack.extend(&out[v]);
            }
        }
        if seen[l.0] {
            *l = (l.1, l.0, l.2, l.4, l.3);
            turned.push((l.0, l.1));
        }
        out[l.0].push(l.1);
    }
    // Longest path gives the layer, then things with only outgoing arrows move next to where they lead.
    let mut rank = vec![0usize; n];
    for _ in 0..n {
        let mut changed = false;
        for l in &links {
            if rank[l.1] < rank[l.0] + 1 {
                rank[l.1] = rank[l.0] + 1;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    for i in 0..n {
        if !links.iter().any(|l| l.1 == i) {
            if let Some(m) = links.iter().filter(|l| l.0 == i).map(|l| rank[l.1]).min() {
                rank[i] = m - 1;
            }
        }
    }
    let depth = rank.iter().max().unwrap() + 1;
    // Long arrows get a stand-in on every layer they pass, so a lane stays free for them.
    let mut size: Vec<f64> = members.iter().map(|m| across(*m)).collect();
    let mut thick = vec![0.0f64; depth];
    for i in 0..n {
        thick[rank[i]] = thick[rank[i]].max(along(members[i]));
    }
    let mut gaps = vec![GAP; depth];
    let mut chain: Vec<(usize, usize, f64, f64)> = vec![];
    // In a plain row the way back finds room below, and nobody has to step aside for it.
    let row = depth == n;
    links.retain(|l| !(row && turned.contains(&(l.0, l.1)) && rank[l.1] > rank[l.0] + 1));
    for l in &links {
        gaps[rank[l.0]] = gaps[rank[l.0]].max(if l.2 > 0.0 { up(l.2 + 34.0, 24.0) } else { 0.0 });
        let mut from = (l.0, l.3);
        for r in rank[l.0] + 1..rank[l.1] {
            size.push(10.0);
            rank.push(r);
            chain.push((from.0, size.len() - 1, from.1, 0.0));
            from = (size.len() - 1, 0.0);
        }
        chain.push((from.0, l.1, from.1, l.4));
    }
    let mut layer: Vec<Vec<usize>> = vec![vec![]; depth];
    for i in 0..size.len() {
        layer[rank[i]].push(i);
    }
    // Neighbours on the layer before (or after), each with how far to shift so that the arrow runs straight.
    let near = |i: usize, before: bool| -> Vec<(usize, f64)> {
        chain
            .iter()
            .filter_map(|c| {
                if before && c.1 == i { Some((c.0, c.2 - c.3)) } else if !before && c.0 == i { Some((c.1, c.3 - c.2)) } else { None }
            })
            .collect()
    };
    // Two arrows from one unit still have an order: that of the items inside it they leave from.
    const INSIDE: f64 = 1e-5;
    let crossings = |layer: &Vec<Vec<usize>>| -> usize {
        let mut pos = vec![0.0; size.len()];
        layer.iter().for_each(|l| l.iter().enumerate().for_each(|(k, i)| pos[*i] = k as f64));
        let mut count = 0;
        for (k, a) in chain.iter().enumerate() {
            for b in &chain[k + 1..] {
                let from = (pos[a.0] + a.2 * INSIDE) - (pos[b.0] + b.2 * INSIDE);
                let to = (pos[a.1] + a.3 * INSIDE) - (pos[b.1] + b.3 * INSIDE);
                if rank[a.0] == rank[b.0] && from * to < 0.0 {
                    count += 1;
                }
            }
        }
        count
    };
    let mut best = (crossings(&layer), layer.clone());
    for sweep in 0..10 {
        let down = sweep % 2 == 0;
        let mut pos = vec![0.0; size.len()];
        layer.iter().for_each(|l| l.iter().enumerate().for_each(|(k, i)| pos[*i] = k as f64));
        let order: Vec<usize> = if down { (1..depth).collect() } else { (0..depth.saturating_sub(1)).rev().collect() };
        for r in order {
            let mut keyed: Vec<(f64, usize)> = layer[r]
                .iter()
                .map(|i| {
                    let around = near(*i, down);
                    let mean = around.iter().map(|j| pos[j.0] + j.1 * INSIDE).sum::<f64>() / around.len().max(1) as f64;
                    (if around.is_empty() { pos[*i] } else { mean }, *i)
                })
                .collect();
            keyed.sort_by(|a, b| a.0.total_cmp(&b.0));
            layer[r] = keyed.into_iter().map(|k| k.1).collect();
            layer[r].iter().enumerate().for_each(|(k, i)| pos[*i] = k as f64);
        }
        let c = crossings(&layer);
        if c < best.0 {
            best = (c, layer.clone());
        }
    }
    let layer = best.1;
    // Middles across: each wants to sit level with its neighbours, in order and without touching.
    let mut mid = vec![0.0; size.len()];
    for l in &layer {
        let total: f64 = l.iter().map(|i| size[*i] + SIDE).sum::<f64>() - SIDE;
        let mut at = -total / 2.0;
        for i in l {
            mid[*i] = at + size[*i] / 2.0;
            at += size[*i] + SIDE;
        }
    }
    for round in 0..24 {
        let down = round % 2 == 0;
        let order: Vec<usize> = if down { (0..depth).collect() } else { (0..depth).rev().collect() };
        for r in order {
            let wish: Vec<f64> = layer[r]
                .iter()
                .map(|i| {
                    let mut around = near(*i, down);
                    if around.is_empty() || round >= 20 {
                        around = [near(*i, true), near(*i, false)].concat();
                    }
                    if around.is_empty() { mid[*i] } else { around.iter().map(|j| mid[j.0] + j.1).sum::<f64>() / around.len() as f64 }
                })
                .collect();
            let sizes: Vec<f64> = layer[r].iter().map(|i| size[*i]).collect();
            for (i, m) in layer[r].iter().zip(spread(&wish, &sizes, SIDE)) {
                mid[*i] = m;
            }
        }
    }
    let least = (0..n).map(|i| mid[i] - size[i] / 2.0).fold(f64::INFINITY, f64::min);
    let mut start = vec![0.0; depth];
    for r in 1..depth {
        start[r] = start[r - 1] + thick[r - 1] + gaps[r - 1];
    }
    (0..n)
        .map(|i| {
            let a = start[rank[i]] + (thick[rank[i]] - along(members[i])) / 2.0;
            (members[i], (a, mid[i] - size[i] / 2.0 - least))
        })
        .collect()
}

/// The middles closest to `wish` that keep the order and leave `gap` between neighbours.
fn spread(wish: &[f64], sizes: &[f64], gap: f64) -> Vec<f64> {
    // Take the needed distances out, average neighbours that are out of order, put the distances back.
    let mut offset = vec![0.0; wish.len()];
    for i in 1..wish.len() {
        offset[i] = offset[i - 1] + (sizes[i - 1] + sizes[i]) / 2.0 + gap;
    }
    let mut blocks: Vec<(f64, usize)> = vec![];
    for (w, o) in wish.iter().zip(&offset) {
        blocks.push((w - o, 1));
        while blocks.len() > 1 && blocks[blocks.len() - 2].0 > blocks[blocks.len() - 1].0 {
            let (b, a) = (blocks.pop().unwrap(), blocks.pop().unwrap());
            blocks.push(((a.0 * a.1 as f64 + b.0 * b.1 as f64) / (a.1 + b.1) as f64, a.1 + b.1));
        }
    }
    blocks.iter().flat_map(|b| std::iter::repeat_n(b.0, b.1)).zip(&offset).map(|(v, o)| v + o).collect()
}

/// A flow that is too long to be read at once goes on in a second line, and in a third. It breaks only where one single arrow
/// goes on, so what divides and comes together again stays in one piece.
fn fold(places: &mut HashMap<usize, (f64, f64)>, sizes: &[(f64, f64)], edges: &[Edge]) {
    let mut order: Vec<usize> = places.keys().copied().collect();
    order.sort_by(|a, b| places[a].0.total_cmp(&places[b].0).then(a.cmp(b)));
    let right = |i: usize| places[&i].0 + sizes[i].0;
    // Pieces that cannot be broken, from left to right.
    let mut pieces: Vec<Vec<usize>> = vec![vec![]];
    for (k, i) in order.iter().enumerate() {
        let before: HashSet<usize> = order[..k].iter().copied().collect();
        let across: Vec<&Edge> = edges.iter().filter(|e| places.contains_key(&e.from) && places.contains_key(&e.to) && before.contains(&e.from) != before.contains(&e.to)).collect();
        let clear = order[..k].iter().map(|j| right(*j)).fold(f64::NEG_INFINITY, f64::max) < places[i].0;
        if k > 0 && clear && matches!(across[..], [one] if before.contains(&one.from)) {
            pieces.push(vec![]);
        }
        pieces.last_mut().unwrap().push(*i);
    }
    let left = |p: &[usize]| p.iter().map(|i| places[i].0).fold(f64::INFINITY, f64::min);
    let wide = |p: &[Vec<usize>]| p.last().unwrap().iter().map(|i| right(*i)).fold(0.0, f64::max) - left(&p[0]);
    let lines_of = |most: f64| {
        let mut out = vec![];
        let mut from = 0;
        for k in 1..=pieces.len() {
            if k == pieces.len() || wide(&pieces[from..=k]) > most {
                out.push(from..k);
                from = k;
            }
        }
        out
    };
    let tall = |p: &[Vec<usize>]| {
        let y = p.iter().flatten().map(|i| (places[i].1, places[i].1 + sizes[*i].1)).fold((f64::INFINITY, 0.0f64), |a, b| (a.0.min(b.0), a.1.max(b.1)));
        (y.0, y.1 - y.0)
    };
    // As inside a section: another line has to make it clearly larger.
    let mut best: Option<(f64, Vec<std::ops::Range<usize>>)> = None;
    let mut widths: Vec<f64> = (0..pieces.len()).flat_map(|a| (a..pieces.len()).map(move |b| (a, b))).map(|(a, b)| wide(&pieces[a..=b])).collect();
    widths.sort_by(|a, b| b.total_cmp(a));
    widths.dedup();
    for most in widths {
        let lines = lines_of(most);
        let w = lines.iter().map(|l| wide(&pieces[l.clone()])).fold(0.0, f64::max);
        let h = lines.iter().map(|l| tall(&pieces[l.clone()]).1 + crate::page::LINES).sum::<f64>() - crate::page::LINES;
        let worth = crate::page::fits(w, h).min(crate::page::CLEAR) * 0.9f64.powi(lines.len() as i32 - 1);
        // Of two that are equally good the one with the more even lines, which comes later.
        if best.as_ref().is_none_or(|b| worth > b.0 * 1.02 || worth > b.0 * 0.999 && lines.len() == b.1.len() && lines.len() > 1) {
            best = Some((worth, lines));
        }
    }
    let Some((_, lines)) = best.filter(|b| b.1.len() > 1) else { return };
    let mut top = 0.0;
    let mut moves = vec![];
    for l in lines {
        let p = &pieces[l];
        let (y, h) = tall(p);
        moves.extend(p.iter().flatten().map(|i| (*i, (-left(&p[0]), top - y))));
        top += h + crate::page::LINES;
    }
    for (i, d) in moves {
        let p = places.get_mut(&i).unwrap();
        *p = (p.0 + d.0, p.1 + d.1);
    }
}

fn tree(sizes: &[(f64, f64)], edges: &[Edge], down: bool) -> Vec<(f64, f64)> {
    let n = sizes.len();
    let along = |i: usize| if down { sizes[i].1 } else { sizes[i].0 };
    let across = |i: usize| if down { sizes[i].0 } else { sizes[i].1 };
    let mut up: Vec<Option<usize>> = vec![None; n];
    for e in edges {
        let mut at = Some(e.from);
        while let Some(a) = at {
            if a == e.to {
                break;
            }
            at = up[a];
        }
        if up[e.to].is_none() && at.is_none() && e.from != e.to {
            up[e.to] = Some(e.from);
        }
    }
    let kids = |p: Option<usize>| (0..n).filter(|i| up[*i] == p).collect::<Vec<_>>();
    let mut level = vec![0; n];
    for i in 0..n {
        let mut at = up[i];
        while let Some(a) = at {
            level[i] += 1;
            at = up[a];
        }
    }
    let mut thick = vec![0.0f64; n + 1];
    (0..n).for_each(|i| thick[level[i]] = thick[level[i]].max(along(i)));
    let mut out = vec![(0.0, 0.0); n];
    // Leaves are laid side by side, every parent sits over the middle of its children.
    fn lay(
        i: usize, at: f64, kids: &dyn Fn(Option<usize>) -> Vec<usize>, across: &dyn Fn(usize) -> f64, mid: &mut Vec<f64>,
    ) -> f64 {
        let below = kids(Some(i));
        let mut end = at;
        for k in &below {
            end = lay(*k, end, kids, across, mid) + SIDE;
        }
        if below.is_empty() {
            mid[i] = at + across(i) / 2.0;
            return at + across(i);
        }
        mid[i] = (mid[below[0]] + mid[*below.last().unwrap()]) / 2.0;
        let short = at - (mid[i] - across(i) / 2.0);
        if short > 0.0 {
            // Wider than its children: move the whole branch along.
            fn slide(i: usize, by: f64, kids: &dyn Fn(Option<usize>) -> Vec<usize>, mid: &mut Vec<f64>) {
                mid[i] += by;
                kids(Some(i)).into_iter().for_each(|k| slide(k, by, kids, mid));
            }
            slide(i, short, kids, mid);
            end += short;
        }
        (end - SIDE).max(mid[i] + across(i) / 2.0)
    }
    let mut mid = vec![0.0; n];
    let mut at = 0.0;
    for r in kids(None) {
        at = lay(r, at, &kids, &across, &mut mid) + SIDE;
    }
    for i in 0..n {
        let a: f64 = (0..level[i]).map(|l| thick[l] + 80.0).sum();
        out[i] = if down { (mid[i] - across(i) / 2.0, a) } else { (a, mid[i] - across(i) / 2.0) };
    }
    out
}

pub fn grid(sizes: &[(f64, f64)], columns: usize) -> Vec<(f64, f64)> {
    let mut wide = vec![0.0f64; columns];
    let mut tall = vec![0.0f64; sizes.len().div_ceil(columns)];
    for (i, s) in sizes.iter().enumerate() {
        wide[i % columns] = wide[i % columns].max(s.0);
        tall[i / columns] = tall[i / columns].max(s.1);
    }
    let gap = 24.0;
    let place = |i: usize, all: &[f64]| all[..i].iter().map(|v| v + gap).sum::<f64>();
    (0..sizes.len()).map(|i| (place(i % columns, &wide), place(i / columns, &tall))).collect()
}

/// Arrows between units. An arrow from something inside a section counts as one from the section.
/// `units` are lists of ids that move together, with the room they take.
pub fn edges_between(desk: &Desk, units: &[(Vec<String>, Rect)]) -> Vec<Edge> {
    let mut whose: HashMap<String, usize> = HashMap::new();
    for (n, (ids, _)) in units.iter().enumerate() {
        for i in ids.iter().flat_map(|i| desk.unit(i)) {
            whose.insert(i, n);
        }
    }
    let at = |id: &str, unit: usize| {
        let (r, u) = (desk.bare(id), units[unit].1);
        (r.cx() - u.cx(), r.cy() - u.cy())
    };
    let mut out: Vec<Edge> = vec![];
    for a in desk.board.in_order().into_iter().filter(|a| a.kind == Kind::Arrow) {
        let (Some(f), Some(t)) = (&a.from, &a.to) else { continue };
        if let (Some(&from), Some(&to)) = (whose.get(f), whose.get(t)) {
            if from != to {
                let label = label_width(&a.text, font_size(Kind::Arrow, a.size));
                out.push(Edge { from, to, label, from_at: at(f, from), to_at: at(t, to) });
            }
        }
    }
    out
}

/// Tidies the given units on one level. What a person holds stays put, and the rest lines up with it.
pub fn arrange(desk: &mut Desk, ids: Vec<String>, mode: Mode, down: Option<bool>, columns: Option<usize>, inside: Option<&str>) {
    let mut ids = ids;
    if ids.is_empty() {
        return;
    }
    // sort_by needs a consistent order, which "roughly level" is not for every board. Rows first, then x.
    let mut rows: Vec<Vec<String>> = vec![];
    ids.sort_by(|a, b| desk.rect(a).cy().total_cmp(&desk.rect(b).cy()));
    for id in ids {
        let r = desk.rect(&id);
        match rows.last_mut().filter(|row| (desk.rect(&row[0]).cy() - r.cy()).abs() < r.h.min(desk.rect(&row[0]).h) / 2.0) {
            Some(row) => row.push(id),
            None => rows.push(vec![id]),
        }
    }
    for row in &mut rows {
        row.sort_by(|a, b| desk.rect(a).x.total_cmp(&desk.rect(b).x));
    }
    let mut ids: Vec<String> = rows.concat();
    let whole = inside.is_none() && desk.board.solids().filter(|i| i.kind != Kind::Pen && desk.parent.get(&i.id) == desk.parent.get(&ids[0])).count() == ids.len();
    let sizes = |desk: &Desk, ids: &[String]| ids.iter().map(|i| (desk.rect(i).w, desk.rect(i).h)).collect::<Vec<_>>();
    let before = Rect::around(&ids.iter().map(|i| desk.rect(i)).collect::<Vec<_>>()).unwrap();
    let mut units: Vec<(Vec<String>, Rect)> = ids.iter().map(|i| (vec![i.clone()], desk.rect(i))).collect();
    let places = match mode {
        // The whole board, with sections: it becomes a page. Their insides have just been tidied, too.
        Mode::Flow if whole && !down.unwrap_or(false) && desk.parent.get(&ids[0]).is_none() => {
            let own = ids.iter().cloned().collect();
            crate::page::page(desk, &mut units, &own, false)
        }
        Mode::Flow => lay(desk, &units, &edges_between(desk, &units), &|s, e| flow(s, e, down.unwrap_or(false))),
        Mode::Tree => lay(desk, &units, &edges_between(desk, &units), &|s, e| tree(s, e, down.unwrap_or(true))),
        Mode::Grid => {
            let n = columns.unwrap_or_else(|| (ids.len() as f64 * 1.4).sqrt().ceil() as usize).clamp(1, ids.len());
            grid(&sizes(desk, &ids), n)
        }
        Mode::Columns => {
            // One column for each section, one for each kind of meaning, the rest last.
            let order = ["idea", "question", "pain", "decision", "task", "step", "system"];
            let key = |desk: &Desk, id: &String| {
                let i = desk.board.get(id).unwrap();
                match (i.kind, i.meaning) {
                    (Kind::Section, _) => (0, id.clone()),
                    (_, Some(m)) => (1 + order.iter().position(|o| *o == m.word()).unwrap_or(0), String::new()),
                    _ => (9, String::new()),
                }
            };
            let mut stacks: Vec<((usize, String), Vec<String>)> = vec![];
            let (heads, rest): (Vec<String>, Vec<String>) = ids.iter().cloned().partition(|i| is_heading(desk, i));
            for id in &rest {
                let k = key(desk, id);
                match stacks.iter_mut().find(|s| s.0 == k) {
                    Some(s) => s.1.push(id.clone()),
                    None => stacks.push((k, vec![id.clone()])),
                }
            }
            if !stacks.iter().any(|s| s.0.0 == 0) {
                stacks.sort_by(|a, b| a.0.cmp(&b.0));
            } else {
                stacks.sort_by_key(|s| s.0.0 != 0);
            }
            let (mut x, mut out) = (0.0, vec![]);
            for (_, stack) in &stacks {
                let (mut y, mut wide) = (0.0, 0.0f64);
                for id in stack {
                    out.push((x, y));
                    y += desk.rect(id).h + 24.0;
                    wide = wide.max(desk.rect(id).w);
                }
                x += wide + SIDE;
            }
            ids = stacks.into_iter().flat_map(|s| s.1).collect();
            let mut top = 0.0;
            for id in heads.into_iter().rev() {
                top -= desk.rect(&id).h + 36.0;
                out.push((0.0, top));
                ids.push(id);
            }
            out
        }
    };
    let all = Rect::around(
        &places.iter().zip(sizes(desk, &ids)).map(|(p, s)| Rect::new(p.0, p.1, s.0, s.1)).collect::<Vec<_>>(),
    )
    .unwrap();
    // Start where the things already were. If one of them has to stay, everything lines up with that one.
    let held: Vec<usize> = (0..ids.len()).filter(|i| desk.is_fixed(&ids[*i])).collect();
    let mut origin = match inside.and_then(|s| desk.board.get(s)) {
        Some(s) => (s.x + pad(s), s.y + crate::look::pad_above(s)),
        None => (before.x, before.y),
    };
    if let Some(&h) = held.first() {
        let r = desk.rect(&ids[h]);
        origin = (r.x - places[h].0 + all.x, r.y - places[h].1 + all.y);
    } else if inside.is_none() {
        let skip: HashSet<String> = ids.iter().flat_map(|i| desk.unit(i)).collect();
        let level = desk.parent.get(&ids[0]).cloned();
        origin = desk.free_spot(all.w, all.h, origin, Dir::Any, level.as_deref(), &skip);
    }
    for (id, p) in ids.iter().zip(&places) {
        desk.move_unit(id, origin.0 + p.0 - all.x, origin.1 + p.1 - all.y);
    }
    for h in held {
        desk.settle(&ids[h]);
    }
    if let Some(s) = inside {
        desk.shrink_wrap(s);
        desk.settle(s);
    } else if let Some(first) = ids.first().cloned() {
        if let Some(p) = desk.parent.get(&first).cloned() {
            desk.settle(&first);
            desk.settle(&p);
        }
    }
}
