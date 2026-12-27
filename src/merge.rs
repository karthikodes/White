//! Three versions of one page: how both sides knew it, how it is here, and what somebody else wrote into the file.
//! Changes that do not touch the same thing are all kept. Where they do, ours stays, and the caller keeps theirs aside.

use crate::model::{Fields, Item, Kind};
use crate::store::Saved;
use std::collections::BTreeSet;

pub struct Merged {
    pub saved: Saved,
    /// How often both sides had changed the same thing in different ways.
    pub clashes: usize,
}

/// The one that changed. `Err` if both did, and differently.
fn pick<T: PartialEq + Clone>(base: &T, ours: &T, theirs: &T) -> Result<T, ()> {
    if ours == theirs || theirs == base {
        Ok(ours.clone())
    } else if ours == base {
        Ok(theirs.clone())
    } else {
        Err(())
    }
}

pub fn merge(base: &Saved, ours: &Saved, theirs: &Saved) -> Merged {
    let mut clashes = 0;
    let mut out = Saved { id: ours.id.clone(), ..Default::default() };
    out.title = pick(&base.title, &ours.title, &theirs.title).unwrap_or_else(|()| {
        clashes += 1;
        ours.title.clone()
    });
    out.board.palette = pick(&base.board.palette, &ours.board.palette, &theirs.board.palette).unwrap_or_else(|()| ours.board.palette.clone());
    out.board.snug = pick(&base.board.snug, &ours.board.snug, &theirs.board.snug).unwrap_or(true);
    out.board.form = pick(&base.board.form, &ours.board.form, &theirs.board.form).unwrap_or_else(|()| ours.board.form.clone());
    let ids: BTreeSet<&String> = base.board.items.keys().chain(ours.board.items.keys()).chain(theirs.board.items.keys()).collect();
    for id in ids {
        let (b, o, t) = (base.board.get(id), ours.board.get(id), theirs.board.get(id));
        let item = match (pick(&b, &o, &t), o, t) {
            (Ok(i), ..) => i.cloned(),
            (Err(()), Some(o), Some(t)) => {
                let (item, more) = both(b, o, t);
                clashes += more;
                Some(item)
            }
            // Removed on one side and changed on the other: what somebody still worked on stays.
            (Err(()), one, other) => {
                clashes += 1;
                one.or(other).cloned()
            }
        };
        if let Some(i) = item {
            out.board.items.insert(id.clone(), i);
        }
    }
    // An arrow needs both its ends. If one side drew it to something the other side removed, that comes back.
    let ends: Vec<String> = out.board.arrows().flat_map(|a| [a.from.clone(), a.to.clone()]).flatten().filter(|e| out.board.get(e).is_none()).collect();
    for end in ends {
        if let Some(i) = ours.board.get(&end).or(theirs.board.get(&end)).or(base.board.get(&end)) {
            out.board.items.insert(end, i.clone());
            clashes += 1;
        }
    }
    // The same for a box that one side removed while the other put something into it.
    while let Some(b) = out.board.items.values().filter_map(|i| i.inside.clone()).find(|b| out.board.get(b).is_none()) {
        let Some(i) = ours.board.get(&b).or(theirs.board.get(&b)).or(base.board.get(&b)) else { break };
        out.board.items.insert(b, i.clone());
        clashes += 1;
    }
    // One side put A into B and the other B into A.
    clashes += out.board.mend().len();
    let whole = |i: &Item| i.kind != Kind::Arrow || [&i.from, &i.to].into_iter().flatten().all(|e| out.board.items.contains_key(e));
    let loose: Vec<String> = out.board.items.values().filter(|i| !whole(i)).map(|i| i.id.clone()).collect();
    loose.iter().for_each(|id| drop(out.board.items.remove(id)));
    out.chat = ours.chat.clone();
    out.chat.extend(theirs.chat.iter().filter(|c| !ours.chat.contains(c) && !base.chat.contains(c)).cloned());
    out.chat.sort_by(|a, b| a.at.cmp(&b.at));
    Merged { saved: out, clashes }
}

/// One item that both sides changed, field by field.
fn both(base: Option<&Item>, ours: &Item, theirs: &Item) -> (Item, usize) {
    let (b, o, t) = (base.map(Item::fields).unwrap_or_default(), ours.fields(), theirs.fields());
    let mut clashes = 0;
    let mut out = Fields::new();
    for key in o.keys().chain(t.keys().filter(|k| !o.contains_key(*k))) {
        // Who touched it last says nothing about the work itself.
        let quiet = key == "edited_by" || key == "z";
        let v = pick(&b.get(key), &o.get(key), &t.get(key)).unwrap_or_else(|()| {
            clashes += usize::from(!quiet);
            o.get(key)
        });
        if let Some(v) = v {
            out.insert(key.clone(), v.clone());
        }
    }
    match Item::from_fields(&out) {
        Ok(i) => (i, clashes),
        Err(_) => (ours.clone(), clashes + 1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Said;

    fn page(items: &[(&str, &str, f64)], arrows: &[(&str, &str)]) -> Saved {
        let mut s = Saved { title: "T".into(), ..Default::default() };
        for (id, text, x) in items {
            let mut i = Item::new(id, Kind::Box);
            (i.text, i.x, i.w, i.h) = (text.to_string(), *x, 100.0, 60.0);
            s.board.items.insert(id.to_string(), i);
        }
        for (f, t) in arrows {
            let mut a = Item::new(&format!("{f}-{t}"), Kind::Arrow);
            (a.from, a.to) = (Some(f.to_string()), Some(t.to_string()));
            s.board.items.insert(a.id.clone(), a);
        }
        s
    }
    fn words(s: &Saved) -> Vec<(&str, &str, f64)> {
        s.board.items.values().filter(|i| i.kind == Kind::Box).map(|i| (i.id.as_str(), i.text.as_str(), i.x)).collect()
    }

    #[test]
    fn what_does_not_clash_is_all_kept() {
        let base = page(&[("a", "A", 0.0), ("b", "B", 0.0), ("c", "C", 0.0)], &[]);
        let ours = page(&[("a", "A", 50.0), ("b", "B", 0.0), ("new1", "Mine", 0.0)], &[]);
        let theirs = page(&[("a", "A better", 0.0), ("c", "C", 0.0), ("new2", "Theirs", 0.0)], &[]);
        let m = merge(&base, &ours, &theirs);
        // Moved here and reworded there; b removed there, c removed here; one new on each side.
        assert_eq!((words(&m.saved), m.clashes), (vec![("a", "A better", 50.0), ("new1", "Mine", 0.0), ("new2", "Theirs", 0.0)], 0));
    }

    #[test]
    fn the_framework_somebody_chose_stays() {
        let (none, mut swot, mut raci) = (page(&[], &[]), page(&[], &[]), page(&[], &[]));
        (swot.board.form, raci.board.form) = ("swot".into(), "raci".into());
        let form = |b, o, t| merge(b, o, t).saved.board.form;
        assert_eq!([form(&none, &none, &swot), form(&none, &swot, &none), form(&swot, &none, &swot), form(&none, &swot, &raci)], ["swot", "swot", "", "swot"]);
    }

    #[test]
    fn where_both_changed_the_same_thing_ours_stays_and_it_is_counted() {
        let base = page(&[("a", "A", 0.0), ("b", "B", 0.0)], &[]);
        let ours = page(&[("a", "Mine", 0.0), ("b", "B", 9.0)], &[]);
        let theirs = page(&[("a", "Theirs", 7.0)], &[]);
        let m = merge(&base, &ours, &theirs);
        assert_eq!((words(&m.saved), m.clashes), (vec![("a", "Mine", 7.0), ("b", "B", 9.0)], 2));
    }

    #[test]
    fn no_arrow_is_left_without_an_end_and_the_chat_has_everybodys_lines() {
        let base = page(&[("a", "A", 0.0), ("b", "B", 0.0)], &[]);
        let mut ours = page(&[("a", "A", 0.0), ("b", "B", 0.0)], &[("a", "b")]);
        let mut theirs = page(&[("a", "A", 0.0)], &[]);
        let said = |at: &str, text: &str| Said { at: at.into(), who: "P".into(), text: text.into(), ..Default::default() };
        ours.chat = vec![said("1", "one"), said("3", "three")];
        theirs.chat = vec![said("1", "one"), said("2", "two")];
        let m = merge(&base, &ours, &theirs);
        assert!(m.saved.board.items.contains_key("b") && m.saved.board.items.contains_key("a-b"));
        assert_eq!(m.saved.chat.iter().map(|c| c.text.as_str()).collect::<Vec<_>>(), ["one", "two", "three"]);
    }
}
