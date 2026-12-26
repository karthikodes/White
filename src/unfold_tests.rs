//! Levels keep their promises: nothing lies on anything, left stays left, and level 1 is the board as it is stored.

use crate::chalk::Reader;
use crate::hub::{Draw, Hub, Who};
use crate::inside::{Room, room};
use crate::model::{Board, Fields, Item, Kind, Rect};
use crate::tests::{hub, no_overlaps};
use crate::unfold::{View, unfold};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::time::Instant;

fn draw(h: &Hub, lines: &str) {
    let who = Who { key: "pipe:1".into(), name: "Claude".into(), agent: true };
    let mut r = Reader::default();
    let n = r.number(lines);
    let d = h.draw(&who, &mut r, n, Draw::default());
    assert_eq!(d.problems, [], "{lines}");
}
fn at(b: &Board, level: usize) -> View {
    unfold(b, &b.tree(), None, level, &HashMap::new())
}
fn random(mut seed: u64) -> impl FnMut(usize) -> usize {
    move |n| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    }
}

/// Boxes in boxes with sections, notes and arrows between any two of them.
fn made_up(name: &str, seed: u64) -> Board {
    let mut random = random(seed);
    let h = hub(name);
    let mut all: Vec<String> = vec![];
    let mut lines = String::new();
    let (mut depth, mut n) = (0usize, 0);
    for _ in 0..10 + random(25) {
        let indent = "  ".repeat(depth);
        n += 1;
        match random(8) {
            0 | 1 if depth < 5 => {
                lines.push_str(&format!("{indent}Box {n}\n{indent}inside Box {n}:\n{indent}  First {n}\n"));
                all.push(format!("First {n}"));
                depth += 1;
            }
            2 => depth = depth.saturating_sub(1 + random(2)),
            3 => lines.push_str(&format!("{indent}Group {n}:\n{indent}  In {n} -> Also {n}\n")),
            4 => lines.push_str(&format!("{indent}! Pain {n} that is a little longer\n")),
            _ => {
                lines.push_str(&format!("{indent}Item {n}\n"));
                all.push(format!("Item {n}"));
            }
        }
    }
    draw(&h, &lines);
    let b = h.state().board.clone();
    let id = |w: &String| b.items.values().find(|i| i.text == *w).unwrap().id.clone();
    let tree = b.tree();
    let mut b2 = b.clone();
    for k in 0..random(14) {
        let (x, y) = (id(&all[random(all.len())]), id(&all[random(all.len())]));
        if x != y && !tree.is_within(&x, &y) && !tree.is_within(&y, &x) {
            let mut a = Item::new(&format!("arrow-{k}"), Kind::Arrow);
            (a.from, a.to, a.z) = (Some(x), Some(y), 1000 + k as i64);
            if random(3) == 0 {
                a.text = "says".into();
            }
            b2.items.insert(a.id.clone(), a);
        }
    }
    let mut loose = Item::new("loose", Kind::Arrow);
    (loose.start, loose.end) = (Some([-40.0, -60.0]), Some([200.0, -80.0]));
    b2.items.insert("loose".into(), loose);
    b2
}

/// Whether what came before another thing on the same level, in the same section, still does, with no smaller gap. A row may
/// go on in the next line. Returns how often one does.
fn keeps_order(b: &Board, v: &View) -> usize {
    let mut below = 0;
    let section = |i: &Item| b.parent(&i.id).map(|s| s.id.clone());
    let all: Vec<&Item> = b.solids().filter(|i| v.board.get(&i.id).is_some()).collect();
    for a in &all {
        for o in all.iter().filter(|o| o.inside == a.inside && o.id != a.id && section(o) == section(a)) {
            let (p, q) = (v.board.items[&a.id].rect(), v.board.items[&o.id].rect());
            let sections = a.kind == Kind::Section || o.kind == Kind::Section;
            if a.rect().right() <= o.x && !sections {
                let next = q.y >= p.bottom() + crate::page::LINES - 0.01;
                assert!(next || q.x - p.right() >= o.x - a.rect().right() - 0.01, "{} and {}: {p:?} {q:?}", a.id, o.id);
                below += usize::from(next && q.x < p.right());
            }
            if a.rect().bottom() <= o.y && !sections {
                assert!(q.y - p.bottom() >= o.y - a.rect().bottom() - 0.01, "{} above {}", a.id, o.id);
            }
        }
    }
    below
}

#[test]
fn every_level_keeps_order_and_gaps_and_lays_nothing_on_anything() {
    let (mut opened, mut below) = (0, 0);
    for seed in 0..80 {
        let b = made_up(&format!("u-{seed}"), seed);
        let tree = b.tree();
        let one = at(&b, 1);
        for i in one.board.solids() {
            assert_eq!(i.rect(), b.items[&i.id].rect(), "level 1 moves nothing");
        }
        assert_eq!(one.board.get("loose").unwrap().start, b.items["loose"].start);
        for level in [2, 3, 1000] {
            let v = at(&b, level);
            no_overlaps(&v.board);
            below += keeps_order(&b, &v);
            opened += v.open.len();
            for i in b.solids() {
                let depth = tree.depth(&i.id);
                assert_eq!(v.board.get(&i.id).is_some(), depth < level, "{} on level {level}", i.id);
                // What is inside lies in its box, and below the name.
                if let Some(box_) = i.inside.as_ref().filter(|_| depth < level) {
                    let (r, o) = (v.board.items[&i.id].rect(), v.board.items[box_].rect());
                    assert!(o.contains(&r) && r.y >= o.y + crate::unfold::BAND - 0.01, "{} in {box_}: {r:?} {o:?}", i.id);
                }
            }
            for a in v.board.arrows().filter(|a| a.from.is_some()) {
                assert!([&a.from, &a.to].into_iter().flatten().all(|e| v.board.get(e).is_some()));
            }
        }
        // All levels open: every arrow is there with its real ends, except general ones that a finer one says as well.
        let all = at(&b, 1000);
        assert!(all.count.is_empty());
        for a in b.arrows().filter(|a| all.board.get(&a.id).is_none()) {
            let (f, t) = (a.from.as_ref().unwrap(), a.to.as_ref().unwrap());
            let within = |i: &Option<String>, b: &str| i.as_deref().is_some_and(|i| i == b || tree.is_within(i, b));
            assert!(a.text.is_empty() && all.board.arrows().any(|o| within(&o.from, f) && within(&o.to, t)), "{f} -> {t}");
        }
    }
    assert!(opened > 400 && below > 20, "{opened} {below}");
}

#[test]
fn a_page_with_open_boxes_can_be_read_at_once() {
    let h = hub("u-page");
    draw(&h, "In short:\n  Fresh bread: At the door by seven\n  Goal: No street without us\nHow it works [below In short]:\n  Order -> Plan -> Knead -> Bake -> Load -> Hand over\n\
        How it gets better [below How it works]:\n  Ask people -> Try a recipe -> Taste it -> Keep the best\nWhere it stands [below How it gets better]:\n  | Street | Now | Goal |\n  | Mill Lane | 12 | 30 |\n  | Long Road | 4 | 30 |\n\
        Next and open [right of Where it stands]:\n  ! The oven is old\n  [ ] Ask the baker\nKeep the best -> Bake: best recipe\ninside Bake:\n  Warm up -> Fill -> Wait -> Turn -> Look -> Take out");
    let b = h.state().board.clone();
    let id = |w: &str| b.items.values().find(|i| i.text.split('\n').next() == Some(w)).unwrap().id.clone();
    for level in [1, 2] {
        let v = at(&b, level);
        no_overlaps(&v.board);
        let r = |w: &str| v.board.items[&id(w)].rect();
        let all = Rect::around(&v.board.solids().map(crate::look::outer).collect::<Vec<_>>()).unwrap();
        assert!((1.3..=2.05).contains(&(all.w / all.h)), "level {level}: {all:?}");
        // Places that somebody gave hold on both levels, and so does the left edge.
        let parts = ["In short", "How it works", "How it gets better", "Where it stands"];
        assert!(parts.windows(2).all(|w| r(w[0]).bottom() < r(w[1]).y), "level {level}");
        assert!(parts.iter().all(|p| r(p).x == r("In short").x), "level {level}");
        assert!(r("Next and open").x > r("Where it stands").right() && (r("Next and open").y - r("Where it stands").y).abs() < 40.0);
    }
    // From inside, that row is as it is stored.
    let v = unfold(&b, &b.tree(), Some(&id("Bake")), 1, &HashMap::new());
    assert!(v.board.solids().all(|i| i.rect() == b.items[&i.id].rect()));
}

#[test]
fn one_box_opened_by_hand_moves_only_what_is_in_its_way() {
    let h = hub("u-one");
    draw(&h, "A -> B -> C\nX -> Y\ninside B:\n  One -> Two -> Three -> Four\n  inside Two:\n    Deep");
    let b = h.state().board.clone();
    let id = |w: &str| b.items.values().find(|i| i.text == w).unwrap().id.clone();
    let v = unfold(&b, &b.tree(), None, 1, &HashMap::from([(id("B"), true)]));
    let r = |w: &str| v.board.items[&id(w)].rect();
    assert_eq!(v.open.iter().collect::<Vec<_>>(), [&id("B")]);
    assert_eq!(r("A").x, b.items[&id("A")].x, "A stands before it");
    assert!((r("A").cy() - r("B").cy()).abs() < 1.0 && (r("C").cy() - r("B").cy()).abs() < 1.0, "a row stays a row");
    assert!(r("C").x > b.items[&id("C")].x + 300.0);
    assert!(v.board.get(&id("Deep")).is_none() && r("One").x > r("A").right());
    // At level 2 it can be closed by hand as well.
    let v = unfold(&b, &b.tree(), None, 2, &HashMap::from([(id("B"), false)]));
    assert_eq!(v.board.items[&id("C")].rect(), b.items[&id("C")].rect());
    // From inside a box, that box is the start and nothing around it is there.
    let v = unfold(&b, &b.tree(), Some(&id("B")), 1, &HashMap::new());
    assert_eq!(v.board.solids().count(), 4);
    assert_eq!(v.board.items[&id("One")].rect(), b.items[&id("One")].rect());
}

/// How often arrows go through walls of opened boxes, and how often they would have to.
fn through_walls(v: &View) -> (usize, usize, usize) {
    let ways = crate::route::routes(&v.board);
    let (mut all, mut needed, mut twice) = (0, 0, 0);
    for (id, way) in &ways {
        let a = v.board.get(id).unwrap();
        let place = |id: &Option<String>, p: &Option<[f64; 2]>| id.as_ref().and_then(|i| v.board.get(i)).map(|i| (i.rect().cx(), i.rect().cy())).or(p.map(|p| (p[0], p[1])));
        let (Some(p), Some(q)) = (place(&a.from, &a.start), place(&a.to, &a.end)) else { continue };
        for w in v.open.iter().filter(|w| Some(*w) != a.from.as_ref() && Some(*w) != a.to.as_ref()) {
            let r = v.board.get(w).unwrap().rect();
            let must = usize::from(r.has(p.0, p.1) != r.has(q.0, q.1));
            let does = crate::route::crossings(&way.points, &r);
            all += does;
            needed += must;
            twice += usize::from(does > must);
        }
    }
    (all, needed, twice)
}

#[test]
fn an_arrow_goes_through_a_wall_once_or_not_at_all() {
    // Two rows of opened boxes. The arrow from the first to the last has to go around the one between them.
    let h = hub("walls");
    draw(&h, "Shop -> Post -> Bank\ninside Shop:\n  Cart -> Pay\ninside Post:\n  Sort -> Drive\ninside Bank:\n  Check -> Book");
    draw(&h, "Shop / Pay -> Bank / Book");
    let v = at(&h.state().board, 2);
    assert_eq!(v.open.len(), 3);
    let (all, needed, twice) = through_walls(&v);
    assert_eq!((all, needed, twice), (2, 2, 0));
    let mut sum = [0; 3];
    for seed in 0..60 {
        let b = made_up("through", seed);
        for level in 2..5 {
            let s = through_walls(&at(&b, level));
            sum = [sum[0] + s.0, sum[1] + s.1, sum[2] + s.2];
        }
    }
    assert!(sum[1] > 500 && sum[0] == sum[1] && sum[2] == 0, "went through walls {} times, had to {} times, too often for {} arrows", sum[0], sum[1], sum[2]);
}

#[test]
fn arrows_that_fall_together_become_one_with_a_number() {
    let h = hub("u-arrows");
    draw(&h, "Shop\nBank\nPost\ninside Shop:\n  Cart\n  Pay\n  Send\nShop / Cart -> Bank: asks\nShop / Pay -> Bank: pays\nShop / Pay ..> Post: tells\nBank -> Shop / Pay\nShop -> Post: parcels\nShop / Send -> Post");
    let b = h.state().board.clone();
    let words = |v: &View| {
        let mut all: Vec<String> = v.board.arrows().map(|a| format!("{} {} {} {:?}", v.board.items[a.from.as_ref().unwrap()].text, v.board.items[a.to.as_ref().unwrap()].text, a.text, a.style)).collect();
        all.sort();
        all
    };
    assert_eq!(words(&at(&b, 1)), ["Bank Shop  Fill", "Shop Bank 2 Fill", "Shop Post parcels (2) Fill"]);
    assert_eq!(at(&b, 2).board.arrows().count(), 6);
    assert!(words(&at(&b, 2)).contains(&"Pay Post tells Dashed".to_string()));
    // Without words the general one goes when a finer one can be seen. A single finer one is no number.
    draw(&h, "Bank -> Post\ninside Bank:\n  Desk -> Post");
    let b = h.state().board.clone();
    let of = |v: &View| words(v).into_iter().filter(|w| w.ends_with(" Fill") && (w.starts_with("Bank Post") || w.starts_with("Desk Post"))).collect::<Vec<_>>();
    assert_eq!((of(&at(&b, 1)), of(&at(&b, 2))), (vec!["Bank Post  Fill".to_string()], vec!["Desk Post  Fill".to_string()]));
}

#[test]
fn five_thousand_items_on_sixty_levels_are_quick() {
    let mut b = Board::default();
    let mut around: Option<String> = None;
    for level in 0..60 {
        for n in 0..84 {
            let mut i = Item::new(&format!("i{level}-{n}"), Kind::Box);
            (i.x, i.y, i.inside) = (f64::from(n % 12) * 220.0, f64::from(n / 12) * 120.0, around.clone());
            b.items.insert(i.id.clone(), i);
        }
        around = Some(format!("i{level}-{}", (level * 7) % 84));
    }
    let tree = b.tree();
    let from = Instant::now();
    let v = unfold(&b, &tree, None, 1000, &HashMap::new());
    let took = from.elapsed();
    assert_eq!((v.board.items.len(), v.open.len()), (5040, 59));
    println!("5,040 items on 60 levels: {took:?}");
    // It takes 9 ms here. The limit is for a mistake that makes it ten times slower, not for a slow or a busy computer.
    assert!(took.as_millis() < if cfg!(debug_assertions) { 3000 } else { 200 }, "{took:?}");
}

// Shared with the page: web/tests/inside.test.ts checks that the page comes to the same places.

#[test]
fn the_page_and_the_program_agree_on_insides() {
    let list = |r: &Rect| json!([r.x, r.y, r.w, r.h].map(|v| (v * 1000.0).round() / 1000.0));
    let mut rooms = vec![];
    for (box_, inside) in [
        (Rect::new(0.0, 0.0, 160.0, 70.0), None),
        (Rect::new(100.0, -50.0, 300.0, 200.0), Some(Rect::new(0.0, 0.0, 200.0, 120.0))),
        (Rect::new(10.5, 20.0, 240.0, 160.0), Some(Rect::new(-400.0, 100.0, 2400.0, 600.0))),
        (Rect::new(-900.0, 0.0, 500.0, 120.0), Some(Rect::new(50.0, -2000.0, 300.0, 4000.0))),
    ] {
        let Room { scale, x, y } = room(&box_, inside);
        rooms.push(json!({ "box": list(&box_), "inside": inside.map(|r| list(&r)), "scale": scale, "x": x, "y": y }));
    }
    let mut cases = vec![];
    for seed in 0..24u64 {
        let b = made_up(&format!("u-page-{seed}"), 1000 + seed);
        let tree = b.tree();
        let mut random = random(seed);
        let boxes: Vec<&String> = b.solids().filter(|i| b.items.values().any(|o| o.inside.as_ref() == Some(&i.id))).map(|i| &i.id).collect();
        let inside = if seed % 6 == 5 { boxes.first().map(|b| b.as_str()) } else { None };
        let level = [1, 2, 3, 1000][random(4)];
        let mut chosen: HashMap<String, bool> = HashMap::new();
        for b in boxes.iter().filter(|_| seed % 3 == 0) {
            if random(3) == 0 {
                chosen.insert(b.to_string(), random(2) == 0);
            }
        }
        let v = unfold(&b, &tree, inside, level, &chosen);
        let mut open: Vec<&String> = v.open.iter().collect();
        open.sort();
        let places: Map<String, Value> = v.board.solids().map(|i| (i.id.clone(), list(&i.rect()))).collect();
        let arrows: Map<String, Value> = v.board.arrows().map(|a| {
            let end = |e: &Option<String>, p: Option<[f64; 2]>| e.as_ref().map_or(json!(p), |e| json!(e));
            (a.id.clone(), json!([end(&a.from, a.start), end(&a.to, a.end), a.text, v.count.get(&a.id).copied().unwrap_or(1)]))
        }).collect();
        let mut chosen: Vec<(String, bool)> = chosen.into_iter().collect();
        chosen.sort();
        cases.push(json!({
            "items": b.in_order().iter().map(|i| i.fields()).collect::<Vec<Fields>>(), "inside": inside, "level": level,
            "chosen": chosen.into_iter().map(|(k, v)| (k, json!(v))).collect::<Map<_, _>>(), "open": open, "places": places, "arrows": arrows,
        }));
    }
    let text = serde_json::to_string(&json!({ "room": rooms, "unfold": cases })).unwrap() + "\n";
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/web/tests/inside-cases.json");
    if std::fs::read_to_string(path).ok().as_deref() != Some(&text) {
        std::fs::write(path, text).unwrap();
    }
}

/// From a report: a box stands open, a section is at the top of what is in it, and the two names were drawn over each other.
#[test]
fn no_name_lies_on_another_name_or_on_a_box() {
    let inside = |name: &str, lines: &str, tab: &str| format!("inside {name}:\n{}\n", lines.lines().map(|l| format!("{tab}{l}")).collect::<Vec<_>>().join("\n"));
    let mut all = vec![inside("Oven", "Heat first:\n  Fire -> Stone\nStone -> Door", "  ")];
    all.extend((0..40).map(|n| inside(&format!("Kitchen {n}"), &crate::flow_tests::flow(n), "  ") + &format!("Before -> Kitchen {n} -> After")));
    for (n, lines) in all.iter().enumerate() {
        let b = crate::chalk_tests::board(&format!("names-{n}"), lines);
        let v = unfold(&b, &b.tree(), None, 2, &Default::default()).board;
        let names: Vec<(&str, Rect)> = v.solids().filter(|i| i.kind == Kind::Section && !i.text.is_empty()).map(|i| (i.text.as_str(), if v.walls.contains(&i.id) { crate::look::wall_name(i) } else { crate::look::title(i) })).collect();
        assert!(names.len() > 1 || n % 5 == 1, "{lines}");
        for (k, (a, r)) in names.iter().enumerate() {
            let other = names[k + 1..].iter().find(|o| o.1.touches(r)).map(|o| o.0);
            let on = v.solids().find(|i| i.kind != Kind::Section && i.rect().touches(r)).map(|i| i.text.as_str());
            assert_eq!((other, on), (None, None), "{a} in {lines}");
        }
    }
}
