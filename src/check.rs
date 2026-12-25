//! Looks at a board after an agent's step and says what that step made worse: things that lie on each other, words
//! that do not fit, an arrow through a box. Problems that were there before, or that a person made, are not its business.

use crate::look::height_for;
use crate::model::{Board, Item, Kind, Rect};
use std::collections::BTreeMap;

/// More than this would not be read anyway.
const MOST: usize = 4;
/// Touching a little is not lying on each other.
const LITTLE: f64 = 4.0;

type Key = (&'static str, String, String);

fn find(board: &Board, names: &dyn Fn(&str) -> String, only: Option<&BTreeMap<Key, String>>) -> BTreeMap<Key, String> {
    let mut out = BTreeMap::new();
    let mut say = |kind: &'static str, a: &str, b: &str, words: &dyn Fn() -> String| {
        let key = (kind, a.to_string(), b.to_string());
        if only.is_none_or(|o| o.contains_key(&key)) {
            out.insert(key, words());
        }
    };
    let solids: Vec<&Item> = board.solids().filter(|i| !matches!(i.kind, Kind::Pen | Kind::Image)).collect();
    let near = |a: Rect, b: Rect| a.x < b.right() - LITTLE && b.x < a.right() - LITTLE && a.y < b.bottom() - LITTLE && b.y < a.bottom() - LITTLE;
    for (n, a) in solids.iter().enumerate() {
        let r = a.rect();
        if matches!(a.kind, Kind::Box | Kind::Note) && height_for(a) > r.h + 2.0 {
            say("fit", &a.id, "", &|| format!("the words do not fit in {}", names(&a.id)));
        }
        for b in &solids[n + 1..] {
            let q = b.rect();
            if !near(r, q) {
                continue;
            }
            match (a.kind == Kind::Section, b.kind == Kind::Section) {
                (false, false) => say("on", &a.id, &b.id, &|| format!("{} lies on {}", names(&b.id), names(&a.id))),
                (true, true) if !r.grow(LITTLE).contains(&q) && !q.grow(LITTLE).contains(&r) => {
                    say("on", &a.id, &b.id, &|| format!("the sections {} and {} overlap", names(&a.id), names(&b.id)));
                }
                (true, false) if !r.grow(LITTLE).contains(&q) => say("out", &b.id, &a.id, &|| format!("{} sticks out of {}", names(&b.id), names(&a.id))),
                (false, true) if !q.grow(LITTLE).contains(&r) => say("out", &a.id, &b.id, &|| format!("{} sticks out of {}", names(&a.id), names(&b.id))),
                _ => {}
            }
        }
    }
    let boxes: Vec<&Item> = solids.into_iter().filter(|i| i.kind != Kind::Section).collect();
    for (id, route) in crate::route::routes(board) {
        let a = &board.items[&id];
        for i in &boxes {
            if a.from.as_ref() == Some(&i.id) || a.to.as_ref() == Some(&i.id) {
                continue;
            }
            let r = i.rect().grow(-6.0);
            let through = route.points.windows(2).any(|w| crosses(w[0], w[1], r));
            if through {
                say("through", &id, &i.id, &|| format!("the arrow {} runs through {}", names(&id), names(&i.id)));
            }
        }
    }
    out
}

/// Whether a line from `a` to `b` goes through a rectangle (Liang and Barsky).
fn crosses(a: (f64, f64), b: (f64, f64), r: Rect) -> bool {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let (mut from, mut to) = (0.0f64, 1.0f64);
    for (p, q) in [(-dx, a.0 - r.x), (dx, r.right() - a.0), (-dy, a.1 - r.y), (dy, r.bottom() - a.1)] {
        if p == 0.0 {
            if q < 0.0 {
                return false;
            }
        } else if p < 0.0 {
            from = from.max(q / p);
        } else {
            to = to.min(q / p);
        }
    }
    from < to
}

/// One short line, or nothing.
pub fn worse(before: &Board, after: &Board) -> Option<String> {
    let names = crate::chalk::names(after);
    let name = |id: &str| names.get(id).cloned().unwrap_or_else(|| id.into());
    let (was, is) = (before.tree(), after.tree());
    let mut now = BTreeMap::new();
    // Only things on one level can be in each other's way.
    for level in after.levels() {
        let (old, new) = (before.level(&was, level.as_deref()), after.level(&is, level.as_deref()));
        if old == new {
            continue;
        }
        let mut found = find(&new, &name, None);
        if !found.is_empty() {
            let known = find(&old, &|_| String::new(), Some(&found));
            found.retain(|k, _| !known.contains_key(k));
        }
        now.extend(found);
    }
    let count = now.len();
    let first: Vec<String> = now.into_values().take(MOST).collect();
    let more = if count > MOST { format!(", and {} more", count - MOST) } else { String::new() };
    (count > 0).then(|| format!("Look out: {}{more}. arrange tidies.", first.join(", ")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Shape;

    fn board(items: &[(&str, Kind, [f64; 4])], arrows: &[(&str, &str)]) -> Board {
        let mut b = Board::default();
        for (id, kind, [x, y, w, h]) in items {
            let mut i = Item::new(id, *kind);
            (i.text, i.shape, i.x, i.y, i.w, i.h) = (id.to_uppercase(), Shape::Rounded, *x, *y, *w, *h);
            b.items.insert(id.to_string(), i);
        }
        for (f, t) in arrows {
            let mut a = Item::new(&format!("{f}-{t}"), Kind::Arrow);
            (a.from, a.to) = (Some(f.to_string()), Some(t.to_string()));
            b.items.insert(a.id.clone(), a);
        }
        b
    }

    #[test]
    fn only_what_this_step_made_worse_is_said() {
        let good = [("a", Kind::Box, [0.0, 0.0, 150.0, 66.0]), ("b", Kind::Box, [400.0, 0.0, 150.0, 66.0]), ("s", Kind::Section, [350.0, -80.0, 260.0, 200.0])];
        assert_eq!(worse(&Board::default(), &board(&good, &[("a", "b")])), None);
        let bad = [("a", Kind::Box, [0.0, 0.0, 150.0, 66.0]), ("c", Kind::Box, [40.0, 20.0, 150.0, 66.0])];
        let said = worse(&Board::default(), &board(&bad, &[])).unwrap();
        assert_eq!(said, "Look out: C lies on A. arrange tidies.");
        assert_eq!(worse(&board(&bad, &[]), &board(&bad, &[])), None);
        let out = [good[1], good[2], ("d", Kind::Note, [560.0, 60.0, 200.0, 84.0])];
        assert_eq!(worse(&board(&good, &[]), &board(&out, &[])).unwrap(), "Look out: D sticks out of S. arrange tidies.");
        let mut small = board(&good, &[]);
        small.items.get_mut("a").unwrap().text = "Many words that need much more room than this little box has to give them all".into();
        assert!(worse(&board(&good, &[]), &small).unwrap().starts_with("Look out: the words do not fit in"));
        assert!(crosses((0.0, 0.0), (10.0, 10.0), Rect::new(4.0, 4.0, 2.0, 2.0)) && !crosses((0.0, 0.0), (10.0, 0.0), Rect::new(4.0, 4.0, 2.0, 2.0)));
    }
}
