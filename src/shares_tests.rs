//! One inside for several boxes: `Step two [same as Step]`.

use crate::chalk::{Show, write};
use crate::chalk_tests::{board, draw, item};
use crate::hub::Hub;
use crate::model::Board;
use crate::tests::{hub, person};
use serde_json::json;
use std::sync::Arc;

const STEPS: &str = "Step -> Step two [same as Step] -> Step three [same as Step]\ninside Step:\n  Read -> Think -> Write\n  Note it";
fn now(h: &Arc<Hub>) -> Board {
    h.state().board.clone()
}
fn text(b: &Board) -> String {
    write(b, &Show { level: 9, ..Default::default() })
}
/// What is in a box, by its words.
fn within(b: &Board, words: &str) -> Vec<String> {
    let id = &item(b, words).id;
    let mut all: Vec<String> = b.solids().filter(|i| i.inside.as_deref() == Some(id)).map(|i| i.text.clone()).collect();
    all.sort();
    all
}
fn same(b: &Board, words: &str) -> Option<String> {
    item(b, words).same.clone()
}
const ALL: [&str; 4] = ["Note it", "Read", "Think", "Write"];

#[test]
fn the_inside_is_there_once_and_every_box_says_whose_it_is() {
    let h = hub("shares");
    let r = draw(&h, STEPS);
    assert_eq!(r.problems, vec![]);
    let b = now(&h);
    assert_eq!((within(&b, "Step"), within(&b, "Step two"), same(&b, "Step two"), same(&b, "Step")), (ALL.map(String::from).to_vec(), vec![], Some("step".into()), None));
    let said = text(&b);
    assert!(said.contains("Step [4 inside] -> Step two [same as Step, 4 inside] -> Step three [same as Step, 4 inside]"), "{said}");
    assert_eq!(said.matches("Think").count(), 1, "{said}");
    // Sent back it changes nothing, and in the file it is one field.
    draw(&h, &said);
    assert_eq!(now(&h), b);
    let file = h.state().saved("p").text();
    assert_eq!((file.matches("\"same\": \"step\"").count(), file.matches("\"same\"").count()), (2, 2), "{file}");
    assert_eq!(crate::store::read(&file).unwrap().board, b);
}

#[test]
fn whatever_goes_into_one_goes_into_the_real_one() {
    let h = hub("shares-into");
    draw(&h, STEPS);
    let r = draw(&h, "inside Step two:\n  Check -> Think\nLater [in Step three]\nStep two / Read [green]");
    assert_eq!(r.problems, vec![]);
    assert!(r.notes.iter().any(|n| n.1.contains("Step two has the same inside as Step, so this counts for both")), "{:?}", r.notes);
    let b = now(&h);
    assert_eq!(within(&b, "Step"), ["Check", "Later", "Note it", "Read", "Think", "Write"]);
    assert_eq!(item(&b, "Read").color, "green");
    // In one go, before the box is on the board.
    let b = board("shares-at-once", "A -> B [same as A]\ninside B:\n  Deep");
    assert_eq!((within(&b, "A"), within(&b, "B")), (vec!["Deep".to_string()], vec![]));
    // A person's page may send it to the box they see.
    person(&h, json!([{ "add": { "id": "p", "kind": "box", "x": 0, "y": 900, "w": 100, "h": 48, "text": "Mine", "inside": "step-two" } }]));
    assert_eq!(item(&now(&h), "Mine").inside.as_deref(), Some("step"));
    // Both ways to say where something is lead there.
    let b = now(&h);
    assert_eq!([ "Step / Think", "Step two / Think"].map(|w| crate::change::find_on(&b, w)), [Ok("think".to_string()), Ok("think".to_string())]);
}

#[test]
fn when_the_real_one_goes_the_inside_stays() {
    let h = hub("shares-gone");
    draw(&h, STEPS);
    let before = now(&h);
    // By an agent, by a person, and with the box around it.
    let gone = draw(&h, "remove Step");
    let b = now(&h);
    assert_eq!((within(&b, "Step two"), same(&b, "Step two"), same(&b, "Step three")), (ALL.map(String::from).to_vec(), None, Some("step-two".into())));
    assert!(text(&b).contains("inside Step two:"));
    h.person_undo(1, true, Some(gone.step));
    let b = now(&h);
    for id in before.items.keys().chain(b.items.keys()) {
        // Who touched it last is not taken back, here as everywhere.
        let of = |b: &Board| b.get(id).map(|i| crate::model::Item { edited_by: String::new(), ..i.clone() });
        assert_eq!(of(&b), of(&before), "{id}");
    }
    person(&h, json!([{ "remove": "step" }, { "remove": "step-two" }]));
    let b = now(&h);
    assert_eq!((within(&b, "Step three"), same(&b, "Step three")), (ALL.map(String::from).to_vec(), None));
    person(&h, json!([{ "remove": "step-three" }]));
    assert!(now(&h).items.is_empty(), "{:?}", now(&h).items.keys());
    let h = hub("shares-gone-around");
    draw(&h, "Around\ninside Around:\n  Step -> Other\n  inside Step:\n    Read -> Think\nOutside [same as Step]");
    draw(&h, "remove Around");
    let b = now(&h);
    assert_eq!((within(&b, "Outside"), b.solids().count()), (vec!["Read".to_string(), "Think".into()], 3));
}

#[test]
fn nothing_is_inside_itself_and_nothing_has_two_insides() {
    let h = hub("shares-round");
    draw(&h, STEPS);
    let b = now(&h);
    for (line, why) in [
        ("Step [same as Step]", "cannot share its own inside"),
        ("Step [same as Step two]", "cannot share its own inside"),
        ("Step / Think [same as Step]", "would never end"),
        ("Step / Think [same as Step two]", "would never end"),
        ("Step two [same as Nobody]", "there is no \"Nobody\" whose inside it could share"),
    ] {
        let r = draw(&h, line);
        assert!(r.problems.iter().chain(&r.notes).any(|p| p.1.contains(why)), "{line}: {:?} {:?}", r.problems, r.notes);
        assert_eq!(now(&h), b, "{line}");
    }
    draw(&h, "Own\ninside Own:\n  Something");
    let r = draw(&h, "Own [same as Step, red]");
    assert!(format!("{:?}", r.problems).contains("things of its own inside"), "{:?}", r.problems);
    // The rest of the line is drawn.
    assert_eq!((item(&now(&h), "Own").color.as_str(), same(&now(&h), "Own")), ("red", None));
    // Round a corner: Own is in the inside of Step, and now something in Own wants the inside of Step.
    draw(&h, "Own [in Step]\nOwn / Something [same as Step]");
    assert_eq!(same(&now(&h), "Something"), None);
    // A box that has the inside of Step cannot go into Step, by nobody.
    for to in ["step", "step-two", "own"] {
        person(&h, json!([{ "set": "step-three", "to": { "inside": to } }]));
        assert_eq!(item(&now(&h), "Step three").inside, None, "{to}");
    }
    draw(&h, "Step three [in Step]");
    assert_eq!(item(&now(&h), "Step three").inside, None);
    // It gets an inside of its own again.
    draw(&h, "Step three [own inside]\ninside Step three:\n  Only here");
    assert_eq!((within(&now(&h), "Step three"), same(&now(&h), "Step three")), (vec!["Only here".to_string()], None));
}

#[test]
fn a_wrong_file_is_mended() {
    let of = |items: &str| crate::store::read(&format!("{{\"format\":\"board 1\",\"title\":\"T\",\"items\":[{items}]}}")).unwrap().board;
    let one = |id: &str, more: &str| format!("{{\"id\":\"{id}\",\"kind\":\"box\",\"x\":0,\"y\":0,\"w\":100,\"h\":48,\"text\":\"{id}\"{more}}}");
    let b = of(&[one("a", ",\"same\":\"b\""), one("b", ",\"same\":\"a\""), one("c", ",\"same\":\"gone\""), one("d", ",\"same\":\"d\""), one("e", ",\"same\":\"f\""), one("f", ",\"inside\":\"e\"")].join(","));
    for id in ["a", "b", "c", "d", "e", "f"] {
        // Whatever is left leads to an end.
        assert!(b.source(id) != id || b.items[id].same.is_none(), "{id}");
    }
    assert_eq!([&b.items["c"].same, &b.items["d"].same, &b.items["e"].same], [&None, &None, &None]);
    assert!(b.items["a"].same.is_none() || b.items["b"].same.is_none());
    // One that shares from one that shares has the real one.
    let b = of(&[one("a", ""), one("b", ",\"same\":\"a\""), one("c", ",\"same\":\"b\""), one("x", ",\"inside\":\"a\"")].join(","));
    assert_eq!(b.items["c"].same.as_deref(), Some("a"));
}

#[test]
fn opened_in_place_only_the_real_one_opens() {
    let b = board("shares-level", STEPS);
    let v = crate::unfold::unfold(&b, &b.tree(), None, 2, &Default::default());
    assert_eq!(v.open.iter().collect::<Vec<_>>(), ["step"]);
    assert_eq!((v.board.inner.get("step-two"), v.board.shares.get("step-two").map(|s| s.1.as_str())), (Some(&(4, 0)), Some("Step")));
}
