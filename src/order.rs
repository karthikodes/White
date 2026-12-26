//! How tidy one level of a board is, from 0 to 100, as somebody sees it who looks at it for the first time. A pure function
//! of what is drawn, so that layouts and forms can be judged by a program: `white look --order`. Each kind of disorder
//! costs points up to a limit, and says why.

use crate::look::{outer, title};
use crate::model::{Board, Item, Kind, Rect, Size};
use crate::route::{Route, crosses, routes};
use std::collections::HashMap;

/// A window that many people look at a board in, in points.
const WINDOW: (f64, f64) = (1440.0, 820.0);
/// Lines closer than this look like one.
const SAME: f64 = 3.0;

pub struct Order {
    pub points: f64,
    /// What it lost points for, the most first: how many, and why in words.
    pub lost: Vec<(f64, String)>,
}

/// Grows from 0 to 1. At `half` it is a half.
fn much(x: f64, half: f64) -> f64 {
    let x = x.max(0.0);
    x / (x + half)
}
fn words(i: &Item) -> usize {
    i.text.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).count()
}
fn mean(all: &[f64]) -> f64 {
    if all.is_empty() { 0.0 } else { all.iter().sum::<f64>() / all.len() as f64 }
}
/// How far two things are apart, the way arrows run.
fn between(a: &Rect, b: &Rect) -> f64 {
    (a.x - b.right()).max(b.x - a.right()).max(0.0) + (a.y - b.bottom()).max(b.y - a.bottom()).max(0.0)
}

/// The board as it is drawn: one level, or several that are unfolded.
pub fn order(board: &Board) -> Order {
    let mut lost: Vec<(f64, String)> = vec![];
    let mut lose = |most: f64, share: f64, why: String| {
        let p = most * share.clamp(0.0, 1.0);
        if p >= 0.5 {
            lost.push((p, why));
        }
    };
    let is_heading = |i: &Item| i.kind == Kind::Text && matches!(i.size, Size::L | Size::Xl);
    let things: Vec<&Item> = board.solids().filter(|i| i.kind != Kind::Pen).collect();
    let leaves: Vec<&Item> = things.iter().copied().filter(|i| i.kind != Kind::Section).collect();
    let Some(bounds) = Rect::around(&things.iter().map(|i| outer(i)).collect::<Vec<_>>()) else { return Order { points: 100.0, lost } };
    let n = leaves.len().max(1) as f64;
    let home: HashMap<&str, Option<&str>> = things.iter().map(|i| (i.id.as_str(), board.parent(&i.id).map(|p| p.id.as_str()))).collect();
    let ways: Vec<(&Item, Route)> = routes(board).into_iter().filter_map(|(id, r)| Some((board.get(&id)?, r))).collect();
    let arrows = ways.len().max(1) as f64;

    // Things on things, or half out of their section.
    let mut on = 0.0;
    for (k, a) in things.iter().enumerate() {
        for b in &things[k + 1..] {
            let (r, q) = (a.rect(), b.rect());
            let apart = !r.grow(-4.0).touches(&q.grow(-4.0));
            let within = a.kind == Kind::Section && r.grow(4.0).contains(&q) || b.kind == Kind::Section && q.grow(4.0).contains(&r);
            on += f64::from(!apart && !within);
        }
    }
    lose(30.0, much(on / n, 0.12), format!("{on} things lie on others"));

    // Arrows through what they have nothing to do with.
    let walls: Vec<(&str, Rect)> = leaves.iter().map(|i| (i.id.as_str(), i.rect().grow(-5.0))).chain(things.iter().filter(|i| i.kind == Kind::Section && !i.text.is_empty()).map(|i| (i.id.as_str(), title(i)))).collect();
    let mut through = 0.0;
    let mut across = 0.0;
    for (a, way) in &ways {
        let own = |id: &str| a.from.as_deref() == Some(id) || a.to.as_deref() == Some(id);
        let cuts = |r: &Rect| way.points.windows(2).any(|w| crosses(w[0], w[1], r));
        through += walls.iter().filter(|(id, r)| !own(id) && cuts(r)).count() as f64;
        // Straight through a section in which neither end is.
        let ends = [way.points[0], way.points[way.points.len() - 1]];
        across += things.iter().filter(|s| s.kind == Kind::Section && !own(&s.id)).filter(|s| { let r = s.rect().grow(-5.0); cuts(&r) && !ends.iter().any(|p| r.has(p.0, p.1)) }).count() as f64;
    }
    lose(25.0, much((through + across * 0.6) / arrows, 0.12), format!("arrows go through {} things and {} sections they have nothing to do with", through, across));

    // Arrows over each other.
    let mut over = 0.0;
    for (k, (a, p)) in ways.iter().enumerate() {
        for (b, q) in &ways[k + 1..] {
            let shared = [&a.from, &a.to].into_iter().flatten().any(|e| Some(e) == b.from.as_ref() || Some(e) == b.to.as_ref());
            let cross = p.points.windows(2).flat_map(|u| q.points.windows(2).map(move |v| (u, v))).filter(|(u, v)| {
                let flat = |w: &[(f64, f64)]| (w[0].1 - w[1].1).abs() < 0.5;
                let (h, s) = match (flat(u), flat(v)) { (true, false) => (u, v), (false, true) => (v, u), _ => return false };
                let (x, y) = (s[0].0, h[0].1);
                x > h[0].0.min(h[1].0) + 1.0 && x < h[0].0.max(h[1].0) - 1.0 && y > s[0].1.min(s[1].1) + 1.0 && y < s[0].1.max(s[1].1) - 1.0
            }).count() as f64;
            over += if shared { cross.min(1.0) * 0.5 } else { cross };
        }
    }
    lose(15.0, much(over / arrows, 0.3), format!("arrows cross {} times", over.ceil()));

    // The way of an arrow against the shortest one, and how far apart things are that belong together.
    let usual = { let mut w: Vec<f64> = leaves.iter().map(|i| i.w).collect(); w.sort_by(f64::total_cmp); w.get(w.len() / 2).copied().unwrap_or(150.0).max(60.0) };
    let (mut round, mut far) = (vec![], vec![]);
    for (a, way) in &ways {
        let (Some(f), Some(t)) = (a.from.as_ref().and_then(|i| board.get(i)), a.to.as_ref().and_then(|i| board.get(i))) else { continue };
        let short = between(&f.rect(), &t.rect()).max(40.0);
        let long: f64 = way.points.windows(2).map(|w| (w[0].0 - w[1].0).abs() + (w[0].1 - w[1].1).abs()).sum();
        round.push((long / short - 1.0).clamp(0.0, 3.0) * (long / (usual * 2.0)).min(1.0) + (way.points.len().saturating_sub(2)) as f64 * 0.06);
        far.push((long / (usual * 2.0) - 1.0).clamp(0.0, 6.0));
    }
    lose(14.0, much(mean(&round), 0.7), format!("arrows take {:.0}% more than the shortest way", mean(&round) * 100.0));
    lose(12.0, much(mean(&far), 1.6), "what is joined stands far apart".into());

    // Edges that line up. In each section, and on the page itself, sections count as things there.
    let mut groups: std::collections::BTreeMap<Option<&str>, Vec<(&str, Rect)>> = Default::default();
    for i in &things {
        groups.entry(home[i.id.as_str()]).or_default().push((&i.id, i.rect()));
    }
    // In the middle between the things it leads to, or that lead to it.
    let centred = |id: &str, r: &Rect| {
        [true, false].into_iter().any(|out| {
            let ends = ways.iter().filter_map(|(a, _)| { let (own, other) = if out { (&a.from, &a.to) } else { (&a.to, &a.from) }; if own.as_deref() == Some(id) { board.get(other.as_ref()?).map(Item::rect) } else { None } });
            let all: Vec<Rect> = ends.collect();
            let mid = |v: &dyn Fn(&Rect) -> f64| (all.iter().map(v).fold(f64::INFINITY, f64::min) + all.iter().map(v).fold(f64::NEG_INFINITY, f64::max)) / 2.0;
            all.len() > 1 && ((mid(&Rect::cy) - r.cy()).abs() <= SAME || (mid(&Rect::cx) - r.cx()).abs() <= SAME)
        })
    };
    let (mut stray, mut lines_lost, mut uneven, mut gaps, mut counted) = (0.0, 0.0, 0.0, 0.0, 0.0);
    // What stands on the page itself is seen first, and counts as much as everything inside of it.
    let inner: f64 = groups.iter().filter(|(k, g)| k.is_some() && g.len() > 1).map(|(_, g)| g.len() as f64).sum();
    let sections: Vec<Rect> = things.iter().filter(|i| i.kind == Kind::Section).map(|i| i.rect()).collect();
    for (section, named) in groups.iter().filter(|(_, g)| g.len() > 1) {
        let all: Vec<Rect> = named.iter().map(|n| n.1).collect();
        let near = |a: f64, b: f64| (a - b).abs() <= SAME;
        // Two sections are read like paragraphs: only the edges where they begin make a line.
        let read = |a: &Rect, b: &Rect| section.is_none() && sections.contains(a) && sections.contains(b);
        let level = |a: &Rect, b: &Rect| near(a.y, b.y) || !read(a, b) && (near(a.cy(), b.cy()) || near(a.bottom(), b.bottom()));
        let upright = |a: &Rect, b: &Rect| near(a.x, b.x) || !read(a, b) && (near(a.cx(), b.cx()) || near(a.right(), b.right()));
        // Groups of things in one row and in one column. A tidy board needs few of them.
        let lines = |same: &dyn Fn(&Rect, &Rect) -> bool| {
            let mut first: Vec<&Rect> = vec![];
            all.iter().for_each(|r| if !first.iter().any(|f| same(f, r)) { first.push(r) });
            first.len() as f64
        };
        let m = all.len() as f64;
        let alone = named.iter().enumerate().filter(|(k, (id, r))| !all.iter().enumerate().any(|(j, o)| j != *k && (level(r, o) || upright(r, o))) && !centred(id, r)).count() as f64;
        stray += alone;
        let (least, most) = (2.0 * m.sqrt(), 2.0 * m);
        let ragged = ((lines(&level) + lines(&upright) - least.max(m + 1.0).min(most - 1.0)) / (most - m).max(1.0)).clamp(0.0, 1.0);
        let weight = if section.is_none() { m.max(inner) } else { m };
        lines_lost += weight * (alone / m * 1.3 + ragged * 0.7).min(1.0);
        // Gaps to the next one on the right and below.
        for side in [true, false] {
            let mut own = vec![];
            for a in &all {
                let next = all.iter().filter(|b| if side { b.x >= a.right() - 1.0 && b.y < a.bottom() && a.y < b.bottom() } else { b.y >= a.bottom() - 1.0 && b.x < a.right() && a.x < b.right() });
                let gap = next.map(|b| if side { b.x - a.right() } else { b.y - a.bottom() }).fold(f64::INFINITY, f64::min);
                if gap.is_finite() {
                    own.push(gap);
                }
            }
            own.sort_by(f64::total_cmp);
            let Some(&mid) = own.get(own.len() / 2) else { continue };
            uneven += own.iter().filter(|g| (*g - mid).abs() > (mid * 0.3).max(16.0)).count() as f64;
            gaps += own.len() as f64;
        }
        counted += weight;
    }
    if counted > 0.0 {
        lose(14.0, lines_lost / counted, format!("{stray} things line up with nothing, and there are more edges than needed"));
    }
    if gaps > 0.0 {
        lose(8.0, uneven / gaps, format!("{uneven} of {gaps} gaps are not like the others"));
    }

    lose(14.0, (n - 20.0) / 25.0, format!("{n} things on one level"));
    let long: Vec<f64> = leaves.iter().filter(|i| matches!(i.kind, Kind::Box | Kind::Note)).map(|i| ((words(i) as f64 - 8.0) / 8.0).clamp(0.0, 2.0)).collect();
    lose(12.0, much(mean(&long), 0.25), format!("{} boxes and notes have more than eight words", long.iter().filter(|l| **l > 0.0).count()));

    // Things without a section, an arrow or a heading over them.
    let heads: Vec<&&Item> = leaves.iter().filter(|i| is_heading(i)).collect();
    let under = |i: &Item| heads.iter().any(|h| i.y >= h.rect().bottom() - 4.0 && i.y - h.rect().bottom() < 420.0 && i.rect().right() > h.x - 40.0 && i.x < h.x + 1200.0);
    let loose = leaves.iter().filter(|i| !is_heading(i) && i.kind != Kind::Table && home[i.id.as_str()].is_none() && !ways.iter().any(|(a, _)| a.from.as_ref() == Some(&i.id) || a.to.as_ref() == Some(&i.id)) && !under(i)).count() as f64;
    // With nothing else on the board they are simply a board of notes.
    lose(14.0, loose / n * if things.len() == leaves.len() && ways.is_empty() { 0.4 } else { 1.6 }, format!("{loose} things belong to nothing"));
    let away = heads.iter().filter(|h| {
        let r = h.rect();
        !things.iter().any(|i| i.id != h.id && i.y >= r.bottom() - 4.0 && i.y - r.bottom() < 110.0 && outer(i).x < r.x + 260.0 && i.rect().right() > r.x)
    }).count() as f64;
    lose(10.0, away / heads.len().max(1) as f64, format!("{away} headings stand away from what they head"));

    // Everything at once in a window: how small it gets, and how much of the window is empty.
    let page = bounds.grow(40.0);
    let zoom = (WINDOW.0 / page.w).min(WINDOW.1 / page.h).min(1.0);
    lose(22.0, (0.8 - zoom) / 0.6, format!("all at once it is shown at {:.0}%", zoom * 100.0));
    let area = |r: &Rect| r.w * r.h;
    let tops: f64 = things.iter().filter(|i| home[i.id.as_str()].is_none()).map(|i| area(&i.rect())).sum();
    let filled = (tops * 0.5 + leaves.iter().map(|i| area(&i.rect())).sum::<f64>() * 0.7) * zoom * zoom / (WINDOW.0 * WINDOW.1);
    // A small board leaves room, and that is fine.
    let whole = page.w.max(page.h * WINDOW.0 / WINDOW.1) / WINDOW.0;
    lose(12.0, (0.24 - filled) / 0.24 * whole.min(1.0), format!("{:.0}% of the window is used", filled * 100.0));

    lost.sort_by(|a, b| b.0.total_cmp(&a.0));
    Order { points: (100.0 - lost.iter().map(|l| l.0).sum::<f64>()).max(0.0), lost }
}

impl Order {
    pub fn words(&self) -> String {
        let mut out = format!("Order: {:.0} of 100", self.points);
        self.lost.iter().for_each(|(p, why)| out.push_str(&format!("\n  -{p:.0}  {why}")));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unfold::unfold;

    /// Ten boards of `bench/order`, sorted by eye before there was a number, the tidiest first. With the level they are shown at.
    /// The second level of `delivery` stood in seventh place until rows of open boxes went on below. It was looked at again then.
    /// So was `bakery` when arrows began to go round boxes: it is still the last but one, but no longer a tangle.
    const BY_EYE: [(&str, usize); 11] = [
        ("swot", 1), ("shop-by-hand", 1), ("delivery", 2), ("delivery", 1), ("shop-sonnet", 1), ("notes", 1), ("decision", 1), ("lending", 1), ("parcel", 1), ("bakery", 1), ("scattered", 1),
    ];
    fn board(name: &str, level: usize) -> Board {
        let text = std::fs::read_to_string(format!("{}/bench/order/{name}.board.json", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let b = crate::store::read(&text).unwrap().board;
        unfold(&b, &b.tree(), None, level, &Default::default()).board
    }

    #[test]
    fn the_number_agrees_with_the_eye() {
        let points: Vec<f64> = BY_EYE.iter().map(|(n, l)| order(&board(n, *l)).points).collect();
        // Spearman: how much two rankings are alike, from -1 to 1.
        let rank = |k: usize| points.iter().filter(|p| **p > points[k]).count() as f64 + points.iter().filter(|p| **p == points[k]).count() as f64 / 2.0 - 0.5;
        let n = points.len() as f64;
        let apart: f64 = (0..points.len()).map(|k| (rank(k) - k as f64).powi(2)).sum();
        let alike = 1.0 - 6.0 * apart / (n * (n * n - 1.0));
        assert!(alike > 0.92, "{alike:.2}: {points:.0?}");
        assert!(points[0] > 90.0 && points[9] < 65.0 && points[10] < 25.0, "{points:.0?}");
    }

    #[test]
    fn it_does_not_matter_where_a_board_lies_and_every_disorder_costs() {
        let good = board("shop-by-hand", 1);
        let was = order(&good).points;
        let mut moved = good.clone();
        let ids: Vec<String> = moved.items.keys().cloned().collect();
        ids.iter().for_each(|i| moved.shift(i, 3120.0, -4080.0));
        assert!((order(&moved).points - was).abs() < 0.01);
        let worse = |act: &dyn Fn(&mut Board)| {
            let mut b = good.clone();
            act(&mut b);
            let o = order(&b);
            assert!(o.points < was - 1.0, "{} is not below {was}", o.points);
            o.words()
        };
        let any = |b: &Board, kind: Kind| b.in_order().iter().filter(|i| i.kind == kind).map(|i| i.id.clone()).collect::<Vec<_>>();
        assert!(worse(&|b| { let ids = any(b, Kind::Box); let r = b.items[&ids[0]].rect(); let i = b.items.get_mut(&ids[1]).unwrap(); (i.x, i.y) = (r.x + 20.0, r.y + 20.0); }).contains("lie on others"));
        assert!(worse(&|b| any(b, Kind::Note).iter().for_each(|i| b.items.get_mut(i).unwrap().text = "Many words that nobody reads on a board, since there are so very many of them here".into())).contains("more than eight words"));
        assert!(worse(&|b| { let id = any(b, Kind::Section)[1].clone(); b.shift(&id, 0.0, 2500.0); b.contents(&id).iter().for_each(|i| b.shift(i, 0.0, 2500.0)); }).contains("all at once it is shown at"));
        assert_eq!(order(&Board::default()).points, 100.0);
    }
}
