//! The promises this program makes, each with a test.

use crate::change::{self, Context};
use crate::hub::{Heard, Hub, Mood, Who};
use crate::model::{Board, Fields, Heads, Item, Kind, Rect};
use crate::store::{self, Keeper, Said, Saving};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("board-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
pub fn hub(name: &str) -> Arc<Hub> {
    let (keeper, saved) = Keeper::open(&folder(name).join("board.json")).unwrap();
    let hub = Hub::new(keeper, saved, "test-page");
    std::mem::forget(hub.join(1, "k", "Sam", json!([])));
    hub
}
pub fn claude() -> Who {
    Who { key: "pipe:1".into(), name: "Claude".into(), agent: true }
}
fn fields(v: Value) -> Fields {
    v.as_object().unwrap().clone()
}
fn draw(hub: &Hub, v: Value) -> Result<change::Report, Vec<String>> {
    let args = fields(v);
    hub.agent(&claude(), Mood::Working, "");
    hub.agent_change(&claude(), "", |b, c| change::change(b, &args, c)).map(|r| r.0)
}
pub fn person(hub: &Hub, ops: Value) {
    hub.person_change(1, 1, ops.as_array().unwrap(), None);
}
fn rect(hub: &Hub, id: &str) -> Rect {
    hub.state().board.get(id).unwrap_or_else(|| panic!("no {id}")).rect()
}
fn on(board: &Board, v: Value) -> Result<(Board, change::Report), Vec<String>> {
    change::change(board, &fields(v), &Context { agent: "Claude", person: "Sam", ..Default::default() })
}
pub fn no_overlaps(b: &Board) {
    let all: Vec<&Item> = b.solids().collect();
    for (n, i) in all.iter().enumerate() {
        for o in all[n + 1..].iter().filter(|o| o.inside == i.inside) {
            let (small, big) = if i.w * i.h < o.w * o.h { (i, o) } else { (o, i) };
            let within = big.kind == Kind::Section && big.rect().contains(&small.rect());
            assert!(within || !i.rect().touches(&o.rect()), "{} {:?} overlaps {} {:?}", i.id, i.rect(), o.id, o.rect());
        }
    }
}

// Changes are per field

#[test]
fn moving_and_rewording_the_same_box_both_survive() {
    let h = hub("merge");
    draw(&h, json!({ "add": [{ "id": "api", "text": "API", "x": 0, "y": 0 }] })).unwrap();
    person(&h, json!([{ "set": "api", "to": { "x": 500, "y": 40 } }]));
    draw(&h, json!({ "edit": [{ "id": "api", "text": "Orders API", "color": "blue" }] })).unwrap();
    let s = h.state();
    let api = s.board.get("api").unwrap();
    assert_eq!((api.x, api.y, api.text.as_str(), api.color.as_str()), (500.0, 40.0, "Orders API", "blue"));
    assert_eq!((api.by.as_str(), api.edited_by.as_str()), ("Claude", "Claude"));
}

// The person wins

#[test]
fn a_held_item_keeps_its_place_and_words_and_the_agent_is_told() {
    let h = hub("held");
    draw(&h, json!({ "add": [{ "id": "api", "text": "API", "x": 0, "y": 0 }] })).unwrap();
    h.hold(1, HashSet::from(["api".to_string()]));
    let r = draw(&h, json!({ "edit": [{ "id": "api", "x": 900, "text": "Other", "color": "red" }] })).unwrap();
    assert_eq!(r.refused.len(), 1);
    assert!(r.refused[0].contains("\"api\"") && r.refused[0].contains("Sam") && r.refused[0].contains("x, text"), "{:?}", r.refused);
    let r = draw(&h, json!({ "remove": ["api"] })).unwrap();
    assert!(r.refused[0].contains("not removed"));
    {
        let s = h.state();
        let api = s.board.get("api").unwrap();
        assert_eq!((api.x, api.text.as_str(), api.color.as_str()), (0.0, "API", "red"));
    }
    h.hold(1, HashSet::new());
    draw(&h, json!({ "edit": [{ "id": "api", "x": 900 }] })).unwrap();
    assert_eq!(rect(&h, "api").x, 900.0);
}

#[test]
fn a_held_item_inside_a_section_stops_the_section_from_being_moved() {
    let h = hub("held-inside");
    draw(&h, json!({ "add": [{ "id": "s", "kind": "section", "text": "S" }, { "id": "a", "text": "A", "place": "inside s" }] })).unwrap();
    let before = (rect(&h, "s"), rect(&h, "a"));
    h.hold(1, HashSet::from(["a".to_string()]));
    let r = draw(&h, json!({ "edit": [{ "id": "s", "x": 3000 }] })).unwrap();
    assert!(!r.refused.is_empty());
    assert_eq!((rect(&h, "s"), rect(&h, "a")), before);
}

#[test]
fn arrange_never_moves_a_held_item_and_nothing_lands_on_it() {
    let h = hub("arrange-held");
    draw(&h, json!({ "add": [
        { "id": "a", "text": "A", "x": 0, "y": 0 }, { "id": "b", "text": "B", "x": 40, "y": 400 },
        { "id": "c", "text": "C", "x": 700, "y": 130 }, { "id": "d", "text": "D", "x": 300, "y": 900 }],
        "arrows": ["a -> b", "b -> c", "a -> d"] })).unwrap();
    let c = rect(&h, "c");
    h.hold(1, HashSet::from(["c".to_string()]));
    let (r, _) = h.agent_change(&claude(), "", |b, x| change::tidy(b, &fields(json!({ "as": "flow" })), x)).unwrap();
    assert_eq!(rect(&h, "c"), c);
    assert!(r.refused.iter().any(|l| l.contains("\"c\" stayed")));
    assert!(rect(&h, "a").right() < rect(&h, "b").x);
    no_overlaps(&h.state().board);
}

// The agent thinks for a while, and the person does not wait for it

fn told(h: &Hub) -> String {
    h.news("pipe:1").1.join("\n")
}
fn tidy(h: &Hub, v: Value) -> change::Report {
    let args = fields(v);
    h.agent_change(&claude(), "", |b, c| change::tidy(b, &args, c)).unwrap().0
}

#[test]
fn an_old_place_does_not_undo_a_move_the_agent_was_not_told_about() {
    let h = hub("stale-place");
    draw(&h, json!({ "add": [{ "id": "api", "text": "API", "x": 0, "y": 0 }] })).unwrap();
    told(&h);
    person(&h, json!([{ "set": "api", "to": { "x": 700 } }]));
    let old = json!({ "edit": [{ "id": "api", "x": 0, "y": 40, "color": "red" }] });
    let r = draw(&h, old.clone()).unwrap();
    assert_eq!(r.refused, ["\"api\": Sam moved it to 700,0 since you last looked, so x, y was left alone. Send it again if you still want that."]);
    {
        let s = h.state();
        let api = s.board.get("api").unwrap();
        assert_eq!((api.x, api.y, api.color.as_str()), (700.0, 0.0, "red"));
    }
    // Not told yet: it stays protected. Told: the agent may.
    assert_eq!(draw(&h, old.clone()).unwrap().refused.len(), 1);
    assert_eq!(told(&h), "Sam changed \"API\": moved it to 700,0");
    assert!(draw(&h, old).unwrap().refused.is_empty());
    assert_eq!((rect(&h, "api").x, rect(&h, "api").y), (0.0, 40.0));
}

#[test]
fn only_what_the_person_changed_is_left_alone() {
    let h = hub("stale-parts");
    draw(&h, json!({ "add": [{ "id": "a", "text": "A", "x": 0, "y": 0 }, { "id": "b", "text": "B", "x": 0, "y": 300 }] })).unwrap();
    told(&h);
    person(&h, json!([{ "set": "a", "to": { "text": "Mine" } }, { "set": "b", "to": { "w": 300 } }]));
    let r = draw(&h, json!({ "edit": [{ "id": "a", "x": 500, "text": "Yours" }, { "id": "b", "text": "Bee", "w": 150, "place": "right of a" }] })).unwrap();
    assert_eq!(r.refused.len(), 2, "{:?}", r.refused);
    assert!(r.refused[0].contains("changed the words from \"A\" to \"Mine\" since you last looked, so text was left alone"));
    let s = h.state();
    let (a, b) = (s.board.get("a").unwrap(), s.board.get("b").unwrap());
    assert_eq!((a.x, a.text.as_str()), (500.0, "Mine"));
    assert_eq!((b.w, b.text.as_str()), (300.0, "Bee"));
    assert!(b.x > a.rect().right());
}

#[test]
fn removing_waits_too_when_the_person_changed_the_item_or_joined_something_to_it() {
    let h = hub("stale-remove");
    draw(&h, json!({ "add": [{ "id": "a", "text": "A" }, { "id": "b", "text": "B" }, { "id": "c", "text": "C" }] })).unwrap();
    told(&h);
    person(&h, json!([{ "set": "a", "to": { "color": "blue" } }, { "add": { "id": "w", "kind": "arrow", "from": "b", "to": "c" } }, { "remove": "c" }]));
    person(&h, json!([{ "add": { "id": "w", "kind": "arrow", "from": "a", "to": "b" } }]));
    let r = draw(&h, json!({ "remove": ["a", "b"] })).unwrap();
    assert_eq!(r.refused.len(), 2, "{:?}", r.refused);
    assert!(r.refused[0].contains("set color to blue") && r.refused[1].contains("the arrow \"w\" on it"));
    let e = draw(&h, json!({ "edit": [{ "id": "c", "text": "See" }] })).unwrap_err();
    assert!(e[0].contains("Sam removed it since you last looked"), "{e:?}");
    told(&h);
    draw(&h, json!({ "remove": ["a", "b"] })).unwrap();
    assert!(h.state().board.items.is_empty());
}

#[test]
fn arrange_leaves_a_fresh_move_alone_once() {
    let h = hub("stale-arrange");
    draw(&h, json!({ "add": [
        { "id": "s", "kind": "section", "text": "S", "x": 0, "y": 600 }, { "id": "in1", "text": "One", "place": "inside s" }, { "id": "in2", "text": "Two", "place": "inside s" },
        { "id": "a", "text": "A", "x": 0, "y": 0 }, { "id": "b", "text": "B", "x": 300, "y": 0 }, { "id": "c", "text": "C", "x": 600, "y": 0 }],
        "arrows": ["a -> b", "b -> c", "in1 -> in2"] })).unwrap();
    told(&h);
    let sd = (rect(&h, "s"), rect(&h, "in1"), rect(&h, "in2"));
    let ops: Vec<Value> = [("s", sd.0), ("in1", sd.1), ("in2", sd.2)].map(|(i, r)| json!({ "set": i, "to": { "x": r.x + 90.0, "y": r.y + 50.0 } })).to_vec();
    person(&h, json!(ops));
    person(&h, json!([{ "set": "c", "to": { "x": 610, "y": 333 } }]));
    let there = (rect(&h, "s"), rect(&h, "in1"), rect(&h, "c"));
    let r = tidy(&h, json!({}));
    assert_eq!((rect(&h, "s"), rect(&h, "in1"), rect(&h, "c")), there);
    assert_eq!(r.refused.len(), 2, "the section speaks for what is in it: {:?}", r.refused);
    assert!(r.refused[0].contains("\"c\" stayed where it is: Sam moved it to 610,333"));
    no_overlaps(&h.state().board);
    told(&h);
    assert!(tidy(&h, json!({})).refused.is_empty());
    assert_ne!(rect(&h, "c"), there.2);
}

#[test]
fn nothing_pushes_a_fresh_move_aside_and_its_section_still_grows() {
    let h = hub("stale-push");
    draw(&h, json!({ "add": [{ "id": "s", "kind": "section", "text": "S", "x": 0, "y": 0 }, { "id": "a", "text": "A", "place": "inside s" }, { "id": "b", "text": "B", "x": 900, "y": 0 }] })).unwrap();
    told(&h);
    let s = rect(&h, "s");
    person(&h, json!([{ "set": "b", "to": { "x": s.right() + 40.0, "y": 20 } }]));
    let b = rect(&h, "b");
    draw(&h, json!({ "add": [{ "id": "c", "text": "C", "place": "right of a" }, { "id": "d", "text": "D", "place": "below a" }] })).unwrap();
    assert_eq!(rect(&h, "b"), b);
    assert!(rect(&h, "s").contains(&rect(&h, "d")));
}

#[test]
fn undoing_a_step_counts_as_the_persons_change_and_a_new_connection_does_not_reset_the_rule() {
    let h = hub("stale-undo");
    draw(&h, json!({ "add": [{ "id": "a", "text": "A", "x": 0, "y": 0 }] })).unwrap();
    draw(&h, json!({ "edit": [{ "id": "a", "x": 400 }] })).unwrap();
    told(&h);
    let step = h.state().lines.last().unwrap().step.unwrap();
    h.person_undo(1, true, Some(step));
    h.agent_left("pipe:1");
    let r = draw(&h, json!({ "edit": [{ "id": "a", "x": 400 }] })).unwrap();
    assert!(r.refused[0].contains("Sam undid your step"), "{:?}", r.refused);
    assert_eq!(rect(&h, "a").x, 0.0);
}

// Undo

#[test]
fn undo_is_per_person_and_an_agent_step_is_one_step() {
    let h = hub("undo");
    person(&h, json!([{ "add": { "id": "mine", "kind": "box", "text": "Mine", "x": 0, "y": 0, "w": 100, "h": 60 } }]));
    draw(&h, json!({ "add": [{ "id": "a", "text": "A" }, { "id": "b", "text": "B" }], "arrows": ["a -> b"] })).unwrap();
    let step = h.state().lines.iter().find_map(|l| l.step).unwrap();
    // The person's own undo takes back the person's own work, not the agent's.
    h.person_undo(1, true, None);
    assert_eq!(h.state().board.items.keys().cloned().collect::<Vec<_>>(), ["a", "a-b", "b"]);
    h.person_undo(1, false, None);
    assert!(h.state().board.get("mine").is_some());
    // The agent's whole call goes and comes back in one step.
    h.person_undo(1, true, Some(step));
    assert_eq!(h.state().board.items.len(), 1);
    h.person_undo(1, false, Some(step));
    assert_eq!(h.state().board.items.len(), 4);
}

#[test]
fn a_drag_is_one_undo_step() {
    let h = hub("drag");
    draw(&h, json!({ "add": [{ "id": "a", "text": "A", "x": 0, "y": 0 }] })).unwrap();
    for x in 1..=40 {
        h.person_change(1, x, &[json!({ "set": "a", "to": { "x": x * 10 } })], Some("drag-1".into()));
    }
    assert_eq!(rect(&h, "a").x, 400.0);
    h.person_undo(1, true, None);
    assert_eq!(rect(&h, "a").x, 0.0);
    h.person_undo(1, false, None);
    assert_eq!(rect(&h, "a").x, 400.0);
}

#[test]
fn undo_leaves_alone_what_somebody_changed_since() {
    let h = hub("undo-guard");
    draw(&h, json!({ "add": [{ "id": "a", "text": "A", "x": 0, "y": 0 }] })).unwrap();
    draw(&h, json!({ "edit": [{ "id": "a", "x": 300, "color": "red" }] })).unwrap();
    let step = h.state().lines.last().unwrap().step.unwrap();
    person(&h, json!([{ "set": "a", "to": { "x": 700 } }]));
    h.person_undo(1, true, Some(step));
    let s = h.state();
    let a = s.board.get("a").unwrap();
    assert_eq!((a.x, a.color.as_str()), (700.0, "ink"));
}

#[test]
fn removing_an_item_takes_its_arrows_and_undo_brings_them_back() {
    let h = hub("remove");
    draw(&h, json!({ "add": [{ "id": "a", "text": "A" }, { "id": "b", "text": "B" }], "arrows": ["a -> b: x"] })).unwrap();
    person(&h, json!([{ "remove": "a" }]));
    assert_eq!(h.state().board.items.len(), 1);
    h.person_undo(1, true, None);
    assert_eq!(h.state().board.items.len(), 3);
}

// Bad input

#[test]
fn a_call_with_a_mistake_changes_nothing_and_says_what_to_fix() {
    let h = hub("all-or-nothing");
    draw(&h, json!({ "add": [{ "id": "storefront", "text": "Shop" }] })).unwrap();
    let before = h.state().board.clone();
    let e = draw(&h, json!({
        "add": [{ "id": "ok", "text": "Fine" }, { "id": "bad", "text": "B", "color": "sparkly" }, { "id": "x", "text": "X", "place": "right of storefrnt" }],
        "arrows": ["ok -> nowhere"], "edit": [{ "id": "storefront", "w": "wide" }], "remove": ["ghost"],
    })).unwrap_err();
    assert_eq!(h.state().board, before);
    let all = e.join("\n");
    assert_eq!(e.len(), 5, "{all}");
    for part in ["`color` must be one of", "Did you mean \"storefront\"?", "nowhere", "`w` must be a number", "ghost"] {
        assert!(all.contains(part), "missing {part} in {all}");
    }
}

#[test]
fn input_from_different_models_is_understood() {
    let b = on(&Board::default(), json!({
        "add": "[{\"id\": \"db\", \"type\": \"database\", \"label\": \"Orders\", \"colour\": \"purple\"}]",
        "arrows": [{ "from": "Orders", "to": "web", "label": "reads" }],
        "items": null,
    }));
    assert!(b.unwrap_err()[0].contains("\"web\""));
    let (b, r) = on(&Board::default(), json!({
        "add": [{ "id": "db", "type": "database", "label": "Orders", "colour": "purple", "sparkle": 1 }, { "text": "Which one?", "meaning": "question" },
                { "id": "web", "text": "Web", "position": { "rightOf": "db" } }, "Orders -> web: reads"],
    })).unwrap();
    assert_eq!((b.items["db"].shape.word(), b.items["db"].color.as_str()), ("cylinder", "violet"));
    assert_eq!((b.items["which-one"].kind, b.items["which-one"].color.as_str()), (Kind::Note, "ink"));
    assert!(b.items["web"].x > b.items["db"].rect().right());
    assert!(b.items.contains_key("orders-web"));
    assert!(r.notes[0].contains("sparkle"));
}

// Places

#[test]
fn relative_places_mean_what_they_say() {
    let (b, _) = on(&Board::default(), json!({ "add": [
        { "id": "m", "text": "Middle", "x": 1000, "y": 1000 },
        { "id": "r", "text": "R", "place": "right of m" }, { "id": "l", "text": "L", "place": "left of m" },
        { "id": "a", "text": "A", "place": "above m" }, { "id": "b", "text": "B", "place": "below m" },
        { "id": "b2", "text": "B2", "place": "below m" }, { "id": "s", "kind": "section", "text": "Around", "place": "around m, r" },
        { "id": "in", "text": "In", "place": "inside s, below r" },
    ] })).unwrap();
    let r = |id: &str| b.items[id].rect();
    let m = r("m");
    assert!(r("r").x > m.right() && r("r").cy() == m.cy());
    assert!(r("l").right() < m.x && r("a").bottom() < m.y);
    assert!(r("b").y > m.bottom() && r("b2").y > m.bottom());
    assert!(r("s").contains(&m) && r("s").contains(&r("r")) && r("s").contains(&r("in")));
    assert!(!r("s").contains(&r("l")));
    assert!(r("in").y > r("r").bottom());
    no_overlaps(&b);
}

#[test]
fn what_stands_below_words_starts_where_they_start() {
    let (b, _) = on(&Board::default(), json!({ "add": [
        { "id": "title", "kind": "text", "size": "xl", "text": "A title that is a good deal wider than any box" },
        { "id": "a", "text": "A", "place": "below title" }, { "id": "b", "text": "B", "place": "right of a" },
        { "id": "c", "text": "C", "place": "below b" }, { "id": "s", "kind": "section", "text": "S", "place": "below a" }] })).unwrap();
    assert_eq!(b.items["a"].x, b.items["title"].x);
    assert_eq!(b.items["c"].rect().cx(), b.items["b"].rect().cx(), "below a box is still in the middle");
    no_overlaps(&b);
}

#[test]
fn a_gap_is_wide_enough_for_the_words_on_the_arrow() {
    let (b, _) = on(&Board::default(), json!({ "add": [{ "id": "a", "text": "A" }, { "id": "b", "text": "B", "place": "right of a" }],
        "arrows": ["a -> b: every order, once a minute"] })).unwrap();
    let gap = b.items["b"].x - b.items["a"].rect().right();
    assert!(gap > crate::arrange::label_width("every order, once a minute", 14.0) + 40.0, "{gap}");
}

#[test]
fn items_without_a_place_follow_their_arrows() {
    let (b, _) = on(&Board::default(), json!({ "add": [
        { "id": "shop", "text": "Shop" }, { "id": "api", "text": "API" }, { "id": "queue", "text": "Queue" }, { "id": "worker", "text": "Worker" }],
        "arrows": ["shop -> api", "api -> queue", "queue -> worker"] })).unwrap();
    let x = |id: &str| b.items[id].x;
    assert!(x("shop") < x("api") && x("api") < x("queue") && x("queue") < x("worker"));
    assert_eq!(b.items["shop"].rect().cy(), b.items["worker"].rect().cy());
    // Added later without a place, but joined to something: it goes next to that.
    let (b, _) = on(&b, json!({ "add": [{ "id": "log", "text": "Log" }], "arrows": ["worker -> log"] })).unwrap();
    assert!(b.items["log"].x > b.items["worker"].x && b.items["log"].x < b.items["worker"].x + 500.0);
}

#[test]
fn items_only_put_inside_a_new_section_follow_their_arrows_too() {
    let (b, _) = on(&Board::default(), json!({ "add": [
        { "id": "shop", "text": "Shop" }, { "id": "back", "kind": "section", "text": "Backend", "place": "right of shop" },
        { "id": "db", "text": "DB", "place": "inside back" }, { "id": "worker", "text": "Worker", "place": "inside back" },
        { "id": "queue", "text": "Queue", "place": "inside back" }, { "id": "api", "text": "API", "place": "inside back" }],
        "arrows": ["shop -> api", "api -> queue", "queue -> worker", "worker -> db"] })).unwrap();
    let r = |id: &str| b.items[id].rect();
    assert!(r("api").x < r("queue").x && r("queue").x < r("worker").x && r("worker").x < r("db").x);
    assert!(r("back").contains(&r("db")) && r("back").contains(&r("api")) && r("shop").right() < r("back").x);
    assert_eq!(r("shop").cy(), r("api").cy());
    no_overlaps(&b);
}

#[test]
fn words_always_fit_their_box() {
    for shape in crate::model::Shape::ALL {
        for text in ["A", "Payments and refunds service for all shops", "one\ntwo\nthree\nfour", "Donaudampfschifffahrtsgesellschaftskapitaen"] {
            let (b, _) = on(&Board::default(), json!({ "add": [{ "id": "a", "text": text, "shape": shape }] })).unwrap();
            let a = &b.items["a"];
            assert!(a.h >= crate::look::height_for(a) - 0.01, "{shape} {text}");
        }
    }
}

#[test]
fn new_items_never_land_on_others() {
    // A small fixed random series, so a failure can be repeated.
    let mut seed = 7u64;
    let mut random = move |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    };
    for round in 0..1000 {
        let mut b = Board::default();
        for call in 0..6 {
            let ids: Vec<String> = b.solids().map(|i| i.id.clone()).collect();
            let sections: Vec<String> = b.solids().filter(|i| i.kind == Kind::Section).map(|i| i.id.clone()).collect();
            let mut add = vec![];
            for k in 0..5 {
                let id = format!("i{call}-{k}");
                let mut item = json!({ "id": id, "text": "Some words to show here"[..4 + random(18)].to_string() });
                item["kind"] = json!(["box", "box", "note", "section", "text"][random(5)]);
                let near = |r: &mut dyn FnMut(usize) -> usize| ids[r(ids.len())].clone();
                match random(6) {
                    0 | 1 if !ids.is_empty() => {
                        let way = ["right of", "left of", "above", "below", "near"][random(5)];
                        item["place"] = json!(format!("{way} {}", near(&mut random)));
                    }
                    2 if !sections.is_empty() => item["place"] = json!(format!("inside {}", sections[random(sections.len())])),
                    3 => {
                        item["x"] = json!(random(900));
                        item["y"] = json!(random(700));
                    }
                    _ => {}
                }
                add.push(item);
            }
            b = on(&b, json!({ "add": add })).unwrap_or_else(|e| panic!("round {round}: {e:?}")).0;
            no_overlaps(&b);
        }
    }
}

#[test]
fn every_way_to_arrange_leaves_nothing_overlapping_and_keeps_sections_together() {
    let (b, _) = on(&Board::default(), json!({ "add": [
        { "id": "shop", "text": "Shop" }, { "id": "back", "kind": "section", "text": "Backend" },
        { "id": "api", "text": "API", "place": "inside back" }, { "id": "q", "text": "Queue", "place": "inside back" },
        { "id": "w", "text": "Worker", "place": "inside back" }, { "id": "db", "text": "DB" },
        { "id": "p", "text": "Slow", "meaning": "pain" }, { "id": "o", "text": "Why?", "meaning": "question" }],
        "arrows": ["shop -> api", "api -> q", "q -> w", "w -> db", "w -> api: again"] })).unwrap();
    for how in ["flow", "tree", "grid", "columns"] {
        for dir in ["right", "down"] {
            let args = fields(json!({ "as": how, "direction": dir }));
            let ctx = Context { agent: "Claude", person: "K", ..Default::default() };
            let (after, _) = change::tidy(&b, &args, &ctx).unwrap();
            no_overlaps(&after);
            for i in ["api", "q", "w"] {
                assert!(after.items["back"].rect().contains(&after.items[i].rect()), "{how} {dir} {i}");
            }
        }
    }
}

// Arrows

/// Room between two parallel lines, or none if they cross or touch.
fn apart(a: &crate::route::Route, b: &crate::route::Route) -> f64 {
    let mut least = f64::INFINITY;
    for u in a.points.windows(2) {
        for v in b.points.windows(2) {
            let gap = |a: (f64, f64), b: (f64, f64)| (a.0.min(a.1) - b.0.max(b.1)).max(b.0.min(b.1) - a.0.max(a.1)).max(0.0);
            least = least.min(gap((u[0].0, u[1].0), (v[0].0, v[1].0)).hypot(gap((u[0].1, u[1].1), (v[0].1, v[1].1))));
        }
    }
    least
}

#[test]
fn there_and_back_run_side_by_side_with_words_that_stay_clear() {
    // Side by side, under each other, a little off, far off, and with a third arrow on the same side.
    for (dx, dy, third) in [(300, 0, false), (300, 0, true), (300, 14, true), (0, 240, false), (0, 240, true), (320, 130, false), (340, -150, true), (-330, 90, false)] {
        let mut add = vec![json!({ "id": "board", "text": "Rust program", "x": 0, "y": 0 }), json!({ "id": "agent", "text": "Any AI agent", "shape": "pill", "x": dx, "y": dy })];
        let mut arrows = vec!["agent -> board: draws", "board -> agent: calls it"];
        if third {
            add.push(json!({ "id": "talk", "text": "Speech to text", "x": 0, "y": 520 }));
            arrows.push("talk -> board: words");
        }
        let (b, _) = on(&Board::default(), json!({ "add": add, "arrows": arrows })).unwrap();
        let r = crate::route::routes(&b);
        let case = format!("{dx},{dy} {third}");
        if (dx, dy) == (300, 0) {
            assert!(["agent-board", "board-agent"].iter().all(|a| r[*a].points.len() == 2), "{case}: straight when level");
        }
        assert!(apart(&r["agent-board"], &r["board-agent"]) >= 10.0, "{case}: {:?} {:?}", r["agent-board"], r["board-agent"]);
        let label = |id: &str| {
            let l = crate::look::label(&b.items[id]).unwrap();
            Rect::new(r[id].label.0 - l.w / 2.0, r[id].label.1 - l.h / 2.0, l.w, l.h)
        };
        for (id, i) in b.items.iter().filter(|(_, i)| !i.text.is_empty() && i.kind == Kind::Arrow) {
            for (other, o) in &b.items {
                if o.kind != Kind::Arrow {
                    assert!(!label(id).touches(&o.rect()), "{case}: \"{}\" covers {other}", i.text);
                } else if other != id {
                    assert!(!label(id).touches(&label(other)), "{case}: \"{}\" covers \"{}\"", i.text, o.text);
                    let r = label(id);
                    for w in crate::route::routes(&b)[other].points.windows(2) {
                        let line = Rect::new(w[0].0.min(w[1].0), w[0].1.min(w[1].1), (w[0].0 - w[1].0).abs(), (w[0].1 - w[1].1).abs()).grow(1.0);
                        assert!(!r.touches(&line), "{case}: \"{}\" lies on the arrow {other}", i.text);
                    }
                }
            }
        }
    }
}

// Listening

#[tokio::test]
async fn waiting_hears_the_chat_at_once_and_a_drag_as_one_event() {
    let h = hub("wait");
    draw(&h, json!({ "add": [{ "id": "a", "text": "A", "x": 0, "y": 0 }] })).unwrap();
    let listen = |h: Arc<Hub>, ms: u64| tokio::spawn(async move { h.wait(&claude(), Duration::from_millis(ms)).await });

    let w = listen(h.clone(), 5000);
    tokio::time::sleep(Duration::from_millis(50)).await;
    let start = Instant::now();
    h.person_says(1, "add a cache", &["a".into()], None);
    let Heard::Something { lines, changes, .. } = w.await.unwrap() else { panic!() };
    assert_eq!((lines, changes.len()), (vec!["Sam: add a cache (pointing at A)".to_string()], 0));
    // At once, and not only when it has been quiet for a while.
    assert!(start.elapsed() < super::hub::QUIET);

    let w = listen(h.clone(), 9000);
    h.hold(1, HashSet::from(["a".to_string()]));
    for x in 1..=20 {
        h.person_change(1, x, &[json!({ "set": "a", "to": { "x": x * 20 } })], Some("g".into()));
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    tokio::time::sleep(Duration::from_millis(1700)).await;
    assert!(!w.is_finished(), "still held, so still moving");
    h.hold(1, HashSet::new());
    let Heard::Something { lines, changes, .. } = w.await.unwrap() else { panic!() };
    assert!(lines.is_empty());
    assert_eq!(changes, ["Sam changed \"A\": moved it to 400,0"]);

    let start = Instant::now();
    assert!(matches!(h.wait(&claude(), Duration::from_millis(200)).await, Heard::Nothing));
    assert!(start.elapsed() < Duration::from_millis(3000));
}

#[tokio::test]
async fn what_was_written_before_an_agent_listens_is_not_lost_and_told_once() {
    let h = hub("early");
    h.person_says(1, "hello?", &[], Some((12.4, 7.0)));
    let Heard::Something { lines, .. } = h.wait(&claude(), Duration::from_secs(1)).await else { panic!() };
    assert_eq!(lines, ["Sam: hello? (pointing at an empty spot at 12,7)"]);
    assert!(matches!(h.wait(&claude(), Duration::from_millis(100)).await, Heard::Nothing));
}

// The file

#[test]
fn the_file_reads_back_the_same_and_one_change_is_one_line() {
    let (b, _) = on(&Board::default(), json!({ "add": [
        { "id": "a", "text": "Line one\nline \"two\"", "meaning": "pain", "done": false }, { "id": "s", "kind": "section", "text": "S" },
        { "id": "p", "kind": "pen", "points": [0, 0, 10.5, 20, 30, 5] }, { "id": "n", "text": "日本 é 🙂", "kind": "note" }],
        "arrows": ["a -> n: to"] })).unwrap();
    let chat = [Said { at: "2026-12-25T10:00:00Z".into(), who: "K".into(), agent: false, text: "hi".into(), shown: "API".into() }];
    let text = store::write("page-1", "T", &b, &chat);
    let back = store::read(&text).unwrap();
    assert_eq!((back.title.as_str(), &back.board, &back.chat[..]), ("T", &b, &chat[..]));
    assert_eq!(store::write("page-1", "T", &back.board, &back.chat), text);
    let mut c = b.clone();
    c.items.get_mut("a").unwrap().x = 77.0;
    let after = store::write("page-1", "T", &c, &chat);
    let differs = text.lines().zip(after.lines()).filter(|(a, b)| a != b).count();
    assert_eq!((differs, text.lines().count()), (1, after.lines().count()));
}

#[test]
fn a_damaged_file_is_refused_and_left_alone() {
    let path = folder("damaged").join("b.json");
    for bad in ["{ \"format\": \"board 1\", \"items\": [", "{}", "{\"format\": \"board 2\"}",
        "{\"format\": \"board 1\", \"items\": [{\"id\": \"a\", \"kind\": \"blob\"}]}"] {
        std::fs::write(&path, bad).unwrap();
        assert!(Keeper::open(&path).is_err_and(|e| e.contains("not changed")));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), bad);
    }
}

#[test]
fn saving_leaves_no_half_files_and_never_writes_over_somebody_else() {
    let d = folder("save");
    let path = d.join("b.json");
    let (mut k, _) = Keeper::open(&path).unwrap();
    assert!(matches!(k.save("one").unwrap(), Saving::Done) && matches!(k.save("one").unwrap(), Saving::Same));
    assert!(k.outside().unwrap().is_none());
    std::fs::write(&path, "from git").unwrap();
    assert_eq!(k.outside().unwrap().as_deref(), Some("from git"));
    assert!(matches!(k.save("two").unwrap(), Saving::Outside(t) if t == "from git"));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "from git");
    // Once it was taken in, saving goes on.
    k.agree("from git".into(), "from git".into());
    assert!(matches!(k.save("two").unwrap(), Saving::Done));
    let names: Vec<String> = std::fs::read_dir(&d).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    assert_eq!(names, ["b.json"]);
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn two_items_that_almost_touch_can_be_drawn() {
    for k in 0..240 {
        let mut b = Board::default();
        for (id, x) in [("a", 0.0), ("b", 100.0 + f64::from(k) * 0.05)] {
            let mut i = Item::new(id, Kind::Box);
            (i.x, i.y, i.w, i.h) = (x, 0.0, 100.0, 60.0);
            b.items.insert(id.into(), i);
        }
        let mut a = Item::new("l", Kind::Arrow);
        (a.from, a.to, a.heads) = (Some("a".into()), Some("b".into()), Heads::Both);
        b.items.insert("l".into(), a);
        assert!(crate::route::routes(&b)["l"].points.len() > 1);
        assert!(crate::draw::svg(&b, None, crate::paint::paint(""), false, Path::new("")).svg.contains("<path"));
    }
}

// Shared with the page: web/tests/shared.test.ts checks that the page gets the same lines and routes.

#[test]
fn the_page_and_the_program_agree() {
    let mut seed = 42u64;
    let mut random = move |n: i64| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as i64 % n
    };
    let n = |v: f64| (v * 100.0).round() / 100.0;
    let (mut cases, mut paused) = (vec![], 0);
    for case in 0..90 {
        let mut b = Board::default();
        for k in 0..9 {
            let mut i = Item::new(&format!("i{k}"), if k == 8 { Kind::Section } else { Kind::Box });
            i.shape = crate::model::Shape::read(crate::model::Shape::ALL[random(6) as usize]).unwrap();
            (i.x, i.y) = (random(1200) as f64, random(800) as f64);
            (i.w, i.h) = (80.0 + random(180) as f64, 50.0 + random(120) as f64);
            i.text = "Orders to be paid, sorted by date"[..5 + random(27) as usize].into();
            if k == 7 {
                i.kind = Kind::Table;
                i.text = format!("{}\nName {{green}} | **Price**\nApples | 3\nPears {{red}} | a good deal more than that, in winter\nPlums | [ ] ask", ["", "Prices"][random(2) as usize]);
                i.cols = vec![60.0 + random(90) as f64, 80.0];
                if random(3) == 0 {
                    i.style = crate::model::Style::Bars;
                }
                i.h = crate::look::height_for(&i);
            }
            b.items.insert(i.id.clone(), i);
        }
        let mut last = (0, 1);
        for k in 0..11 {
            let mut a = Item::new(&format!("a{k:02}"), Kind::Arrow);
            // Now and then the way back of the arrow before.
            let (f, t) = if random(3) == 0 { (last.1, last.0) } else { (random(9), random(9)) };
            last = (f, t);
            a.text = ["", "calls it", "every paid order, once a minute"][random(3) as usize].into();
            a.from = Some(format!("i{f}"));
            if t == f || random(6) == 0 { a.end = Some([random(1200) as f64, random(800) as f64]) } else { a.to = Some(format!("i{t}")) }
            for (id, row) in [(&a.from, &mut a.from_row), (&a.to, &mut a.to_row)] {
                if id.as_deref() == Some("i7") {
                    *row = ["", "Apples", "Pears", "gone"][random(4) as usize].into();
                }
            }
            b.items.insert(a.id.clone(), a);
        }
        // The last ones are views with two boxes opened, of which one may stand in the other.
        if (40..60).contains(&case) {
            for (id, r) in [("i5", Rect::new(100.0, 100.0, 700.0, 500.0)), ("i6", Rect::new(300.0 + random(500) as f64, 200.0, 420.0, 330.0))] {
                let i = b.items.get_mut(id).unwrap();
                i.kind = Kind::Section;
                (i.x, i.y, i.w, i.h) = (r.x, r.y, r.w, r.h);
                b.walls.insert(id.into());
            }
        }
        // And some where boxes stand above and in a section with a long name.
        if case >= 60 {
            let s = b.items.get_mut("i8").unwrap();
            (s.x, s.y, s.w, s.h, s.text) = (100.0, 400.0, 900.0, 400.0, "All orders of the week and what became of them, one by one".into());
            for k in 0..6 {
                let i = b.items.get_mut(&format!("i{k}")).unwrap();
                (i.x, i.y, i.w) = (120.0 + (k % 3) as f64 * 260.0 + random(40) as f64, if k < 3 { random(120) as f64 } else { 430.0 + random(60) as f64 }, 120.0 + random(100) as f64);
            }
        }
        let ways = crate::route::routes(&b);
        paused += ways.values().filter(|r| !r.pauses.is_empty()).count();
        let pauses: serde_json::Map<String, Value> = ways.iter().filter(|r| !r.1.pauses.is_empty()).map(|(id, r)| (id.clone(), json!(r.pauses.iter().map(|p| (p.0, n(p.1), n(p.2))).collect::<Vec<_>>()))).collect();
        let routes: serde_json::Map<String, Value> = ways
            .into_iter()
            .map(|(id, r)| (id, json!(r.points.iter().chain([&r.label]).map(|p| [n(p.0), n(p.1)]).collect::<Vec<_>>())))
            .collect();
        let heights: serde_json::Map<String, Value> =
            b.solids().filter(|i| matches!(i.kind, Kind::Box | Kind::Table)).map(|i| (i.id.clone(), json!(crate::look::height_for(i)))).collect();
        cases.push(json!({ "items": b.in_order().iter().map(|i| i.fields()).collect::<Vec<_>>(), "routes": routes, "pauses": pauses, "heights": heights, "open": b.walls }));
    }
    assert!(paused >= 5, "{paused} lines pause behind a name");
    // The parts of a network. Their words stand below them and may be wider than they are.
    let (mut b, mut heights) = (Board::default(), serde_json::Map::new());
    for (k, shape) in ["layer", "block", "neurons"].iter().enumerate() {
        for (j, text) in ["", "Conv", "Conv 3 x 3\n64 channels, and a few words more"].iter().enumerate() {
            let mut i = Item::new(&format!("n{k}{j}"), Kind::Box);
            (i.x, i.y, i.text) = (k as f64 * 300.0, j as f64 * 200.0, text.to_string());
            [("shape", json!(shape)), ("times", json!(j * 3))].iter().for_each(|(k, v)| i.set(k, v).unwrap());
            crate::look::fit(&mut i, false);
            heights.insert(i.id.clone(), json!(crate::look::height_for(&i)));
            b.items.insert(i.id.clone(), i);
        }
    }
    cases.push(json!({ "items": b.in_order().iter().map(|i| i.fields()).collect::<Vec<_>>(), "routes": {}, "pauses": {}, "heights": heights, "open": [] }));
    let plates: Vec<Value> = [(40.0, 117.0, 1), (200.0, 117.0, 6), (20.0, 300.0, 1), (60.0, 300.0, 12), (500.0, 40.0, 40)]
        .map(|(w, h, times)| {
            let (p, (dots, r)) = (crate::draw::layers::plates(w, h, times), crate::draw::layers::neurons(w, h));
            json!({ "w": w, "h": h, "times": times, "plates": [n(p.high), n(p.thick), n(p.back), n(p.up), p.count], "dots": dots.iter().map(|c| c.iter().map(|d| [n(d.0), n(d.1)]).collect::<Vec<_>>()).collect::<Vec<_>>(), "r": n(r) })
        })
        .into();
    // Words with Markdown in them: every row, and where each piece of it stands.
    let pieces = [
        "Orders", "**now** and then", "~~old~~ prices :cart: now", "==look here==", "run `cargo test`", "see [the page](https://example.com/a)", "https://example.com/very/long.",
        "- one", "  - deeper", "[ ] ask", "- [x] done it", "2. second", "a ** b", "== not", "Pneumonoultramicroscopicsilicovolcanoconiosis", "",
    ];
    let mut rich = vec![];
    for _ in 0..160 {
        let kind = [Kind::Box, Kind::Note, Kind::Text][random(3) as usize];
        let mut i = Item::new("i", kind);
        i.font = crate::model::Font::read(crate::model::Font::ALL[random(3) as usize]).unwrap();
        i.size = crate::model::Size::read(crate::model::Size::ALL[random(4) as usize]).unwrap();
        let lines: Vec<String> = (0..1 + random(4)).map(|_| (0..1 + random(3)).map(|_| pieces[random(16) as usize]).collect::<Vec<_>>().join(" ")).collect();
        i.text = lines.join("\n");
        let room = 60.0 + random(300) as f64;
        let rows: Vec<Value> = crate::rich::rows(&i, room)
            .iter()
            .map(|r| json!([n(r.y), n(r.indent), n(r.w), r.size, r.role, r.runs.iter().map(|q| json!([q.text, n(q.x), n(q.w), q.mark.link])).collect::<Vec<_>>()]))
            .collect();
        rich.push(json!({ "item": i.fields(), "room": room, "rows": rows }));
    }
    // What boxes and notes wear in every look.
    let mut worn = vec![];
    for kind in [Kind::Box, Kind::Note] {
        for style in ["fill", "outline", "dashed"] {
            for color in ["ink", "red", "#8A5A36"] {
                for state in [Value::Null, json!("partly"), json!("suggested"), json!("later")] {
                    for meaning in [Value::Null, json!("pain")] {
                        let mut i = Item::new("i", kind);
                        [("style", json!(style)), ("color", json!(color)), ("state", state.clone()), ("meaning", meaning)].iter().for_each(|(k, v)| i.set(k, v).unwrap());
                        worn.push(i);
                    }
                }
            }
        }
    }
    let paints = json!({ "items": worn.iter().map(Item::fields).collect::<Vec<_>>(), "looks": crate::paint::table(&worn) });
    let paints = serde_json::to_string(&paints).unwrap().replace("},\"", "},\n\"");
    let text = format!("{{\"paints\":{paints},\n\"rich\":[\n{}\n],\n\"parts\":[\n{}\n],\n\"cases\":[\n{}\n]}}\n", rich.iter().map(Value::to_string).collect::<Vec<_>>().join(",\n"), plates.iter().map(Value::to_string).collect::<Vec<_>>().join(",\n"), cases.iter().map(Value::to_string).collect::<Vec<_>>().join(",\n"));
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/web/tests/shared-cases.json");
    if std::env::var("UPDATE").is_ok() {
        std::fs::write(path, &text).unwrap();
    }
    assert!(std::fs::read_to_string(path).unwrap_or_default() == text, "run UPDATE=1 cargo test, then npm test in web/");
}

/// Agents ask where they are while White looks whether anybody is still there. Each needs the list of pages and the page.
#[test]
fn asking_for_the_place_and_for_idleness_never_wait_for_each_other() {
    let d = folder("locks");
    let house = crate::house::House::new(crate::home::Home { boards: d.join("boards"), data: d.join("data") }, "key".into());
    let hub = house.open_file(&d.join("one.board.json")).unwrap();
    let (tell, done) = std::sync::mpsc::channel();
    for side in 0..4 {
        let (house, hub, tell) = (house.clone(), hub.clone(), tell.clone());
        std::thread::spawn(move || {
            for _ in 0..20_000 {
                if side % 2 == 0 { drop(crate::tools::place(&house, &hub)) } else { house.is_idle(); }
            }
            let _ = tell.send(());
        });
    }
    for _ in 0..4 {
        done.recv_timeout(Duration::from_secs(20)).expect("two locks are taken in different orders");
    }
}

/// Large pictures are drawn in strips. Where two of them meet, nobody may see it, not even in a soft shadow.
#[test]
fn a_picture_in_strips_is_the_same_as_in_one_piece() {
    let h = hub("strips");
    h.person_change(1, 1, &[json!({ "add": { "id": "a", "kind": "box", "text": "Across the edge", "x": 0, "y": 0, "w": 400, "h": 900 } })], None);
    let s = h.state();
    let p = crate::draw::svg_on(&s.board, None, crate::paint::paint("night"), false, Path::new(""), crate::draw::Ground::Nothing);
    let tree = crate::draw::tree_of(&p).unwrap();
    let mut whole = resvg::tiny_skia::Pixmap::new(p.area.w as u32, p.area.h as u32).unwrap();
    resvg::render(&tree, Default::default(), &mut whole.as_mut());
    let strips = resvg::tiny_skia::Pixmap::decode_png(&crate::draw::png(&p, 1.0, 16_000.0).unwrap()).unwrap();
    assert_eq!((strips.width(), strips.height()), (whole.width(), whole.height()));
    let far = strips.data().iter().zip(whole.data()).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
    assert!(far <= 3, "{far}");
}

/// Every font of ours goes into a PDF once, words can be read back, and letters of other fonts are at least drawn.
#[test]
fn a_pdf_of_a_board_can_be_read_again() {
    let h = hub("pdf");
    let long = "Words with a much longer line under them";
    h.person_change(1, 1, &[
        json!({ "add": { "id": "a", "kind": "box", "text": format!("Caf\u{e9}\n{long}"), "x": 0, "y": 0, "w": 400, "h": 72 } }),
        json!({ "add": { "id": "b", "kind": "box", "text": "\u{5317}\u{4eac}", "x": 0, "y": 200, "w": 200, "h": 72 } }),
        json!({ "add": { "id": "c", "kind": "arrow", "from": "a", "to": "b", "text": "then" } }),
    ], None);
    let s = h.state();
    let p = crate::draw::svg_on(&s.board, None, crate::paint::paper(), false, Path::new(""), crate::draw::Ground::Nothing);
    let pdf = crate::pdf::write(&[p.clone(), p], "Two pages \u{2713}").unwrap();
    let d = folder("pdf-out");
    let kept = crate::files::keep(&d, &pdf, "out.pdf").unwrap();
    assert_eq!((kept.kind, kept.pages.len()), ("pdf", 2));
    let words = crate::files::words(&d, &format!("{}#2", kept.src)).unwrap();
    assert!(words.contains("Caf\u{e9}") && words.contains(long) && words.contains("then"), "{words}");
    // The name, the line under it and the words at the arrow: three weights, each there once for both pages.
    assert_eq!(pdf.windows(10).filter(|w| w == b"/FontFile2").count(), 3);
    assert!(crate::files::picture(&d, &kept.src, 800.0).unwrap().len() > 4000);
}
