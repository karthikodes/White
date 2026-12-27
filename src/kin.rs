//! Parts of the same kind: three offers with a price each, ten machines with the same steps. They are there to be compared, so the compact
//! way (`compact.rs`) gives them the same width and puts what has the same name in each of them on the same line.

use crate::model::{Item, Kind, Style};
use std::collections::HashSet;

/// What makes two names the same: no numbers, no capitals, and nothing behind a comma.
fn key(i: &Item) -> String {
    let first = i.text.split('\n').next().unwrap_or("");
    let first = first.split(": ").next().unwrap_or("").split(", ").next().unwrap_or("");
    let mut out = String::new();
    for c in first.trim().to_lowercase().chars() {
        if !c.is_ascii_digit() { out.push(c) } else if !out.ends_with('#') { out.push('#') }
    }
    out
}
/// The names in one part. Some write the name of the part before each of them, or something like it: `Clay fire`, `Clay floor` in Clay oven.
/// It does not count, also where one name in between has none. What is drawn is the name as it is written.
pub fn keys(part: &Item, inside: &[&Item]) -> Vec<String> {
    let mut all: Vec<String> = inside.iter().map(|i| if i.kind == Kind::Note || i.kind == Kind::Text { String::new() } else { key(i) }).collect();
    let first = |k: &str| k.split_once(' ').map(|k| k.0.to_string());
    let real: Vec<&String> = all.iter().filter(|k| !k.is_empty()).collect();
    let common = real.first().and_then(|k| first(k)).filter(|p| real.len() > 1 && real.iter().all(|k| k.starts_with(&format!("{p} "))));
    let own: Vec<String> = key(part).split([' ', '-']).filter(|w| !w.is_empty()).map(str::to_string).collect();
    let named = |p: &str| own.iter().any(|w| w == p || p.chars().count() > 1 && w.starts_with(p) || w.chars().count() > 1 && p.starts_with(w.as_str()));
    for k in all.iter_mut() {
        if let Some(p) = first(k).filter(|p| common.as_ref() == Some(p) || named(p)) {
            *k = k[p.len() + 1..].to_string();
        }
    }
    all
}
/// Whether these two have about the same in them.
fn alike(a: &[String], b: &[String]) -> bool {
    let set = |k: &[String]| k.iter().filter(|k| !k.is_empty()).cloned().collect::<HashSet<_>>();
    let (a, b) = (set(a), set(b));
    let (both, least) = (a.intersection(&b).count(), a.len().min(b.len()));
    both > 0 && both * 2 >= least && (both > 1 || least == 1 || least == 2 && a.len() == b.len())
}
/// Which of these parts, one after the other, are of one kind: from where, and how many. Beside two that are alike it is enough to have one
/// name that half of them have, too: the smallest of ten machines is still one of them.
pub fn runs(parts: &[Vec<String>]) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = vec![];
    let shares = |k: usize, run: std::ops::Range<usize>| {
        let many = run.len();
        many > 1 && parts[k].iter().any(|n| !n.is_empty() && run.clone().filter(|o| parts[*o].contains(n)).count() * 2 >= many)
    };
    let mut from = 0;
    while from < parts.len() {
        let mut many = 1;
        while from + many < parts.len() && ((from..from + many).any(|k| alike(&parts[k], &parts[from + many])) || shares(from + many, from..from + many)) {
            many += 1;
        }
        if many > 1 {
            // And so does one before them.
            let end = from + many;
            let low = out.last().map_or(0, |o| o.0 + o.1);
            while from > low && shares(from - 1, from..end) { from -= 1 }
            out.push((from, end - from));
            from = end;
        } else {
            from += 1;
        }
    }
    out
}
/// On which line each thing of each part stands: `parts[k][n]` is the name of the thing `n` in the part `k`, empty for notes.
pub fn lines(parts: &[Vec<String>]) -> (Vec<Vec<usize>>, usize) {
    // Each line has the name it began with, and who has something in it.
    let mut lines: Vec<(String, HashSet<usize>)> = vec![];
    let mut at: Vec<Vec<u64>> = vec![vec![]; parts.len()];
    // Lines move when one comes between them, so each has a number of its own that stays.
    let mut ids: Vec<u64> = vec![];
    let mut next = 0;
    let longest = (0..parts.len()).rev().max_by_key(|k| parts[*k].len()).unwrap_or(0);
    let order = [longest].into_iter().chain((0..parts.len()).filter(|k| *k != longest));
    for k in order {
        let mut last: Option<usize> = None;
        for (n, name) in parts[k].iter().enumerate() {
            let free = |l: &(String, HashSet<usize>)| !l.1.contains(&k);
            let begin = last.map_or(0, |l| l + 1);
            let same = (begin..lines.len()).chain(0..begin.min(lines.len())).find(|l| lines[*l].0 == *name && free(&lines[*l]));
            // Another name at the same place, if nothing else here is called like that line and nobody else has this name: `Train` beside `Flight`.
            let beside = Some(begin).filter(|l| {
                lines.get(*l).is_some_and(|l| free(l) && l.0.is_empty() == name.is_empty() && !parts[k].contains(&l.0)) && !parts.iter().enumerate().any(|(o, p)| o != k && p.contains(name))
            });
            // What each says first about itself in its own words stands on the first line of all.
            let first = Some(0).filter(|l| begin == 0 && n == 0 && lines.first().is_some_and(|l| free(l) && !l.0.is_empty() && !name.is_empty() && !parts[k].contains(&l.0)) && !parts.iter().enumerate().any(|(o, p)| p.contains(&lines[*l].0) && !lines[*l].1.contains(&o)) && lines[0].1.iter().all(|o| !parts[*o][1..].contains(name)) && !parts.iter().any(|p| p.iter().skip(1).any(|o| o == name)));
            let line = same.or(beside).or(first).unwrap_or_else(|| {
                lines.insert(begin, (name.clone(), HashSet::new()));
                ids.insert(begin, next);
                next += 1;
                begin
            });
            lines[line].1.insert(k);
            at[k].push(ids[line]);
            last = Some(line);
            let _ = n;
        }
    }
    let place = |id: &u64| ids.iter().position(|i| i == id).unwrap();
    (at.iter().map(|l| l.iter().map(place).collect()).collect(), lines.len())
}
/// Lines of a card.
pub fn is_line(i: &Item) -> bool {
    i.kind == Kind::Note && i.style == Style::Bare
}

#[cfg(test)]
mod tests {
    use super::*;
    fn names(l: &str) -> Vec<String> { l.split(',').map(|w| w.trim().to_string()).collect() }

    #[test]
    fn the_same_names_stand_on_the_same_line() {
        let (at, many) = lines(&[names("flight, house, about # degrees,, total"), names("train, hut, about # degrees,, total"), names("flight, house, about # degrees,, total")]);
        assert_eq!((many, at[0].clone(), at[1].clone(), at[2].clone()), (5, vec![0, 1, 2, 3, 4], vec![0, 1, 2, 3, 4], vec![0, 1, 2, 3, 4]));
        let (at, many) = lines(&[names("eyes, motion, blur, mover, painter"), names("eyes, motion, mover,"), names("eyes, gate, motion, painter, extra"), names("painter")]);
        assert_eq!(many, 8);
        for (part, n) in [(0, 4), (2, 3), (3, 0)] { assert_eq!(at[part][n], at[0][4], "painter in {part}") }
        assert_eq!([at[1][2], at[2][2]], [at[0][3], at[0][1]]);
    }
    #[test]
    fn parts_of_one_kind() {
        let p = |l: &str| names(l);
        assert_eq!(runs(&[p("a, b, c"), p("a, b"), p("x, y"), p("price, size"), p("price, size, door"), p("price")]), [(0, 2), (3, 3)]);
        assert_eq!(runs(&[p("a, b, c, d"), p("a, x, y, z")]), []);
        let (s, k) = (Item { text: "Clay oven".into(), ..Item::new("s", Kind::Section) }, |t: &str| Item { text: t.into(), ..Item::new("k", Kind::Box) });
        assert_eq!(keys(&s, &[&k("Clay fire\nwood"), &k("Clay floor 2: stone")]), ["fire", "floor #"]);
    }
}
