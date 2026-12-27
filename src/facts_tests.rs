//! Numbers about a thing, and what they come to.

use crate::chalk_tests::{board, draw, item};
use crate::facts::{read, sums};
use crate::model::Board;
use crate::tests::hub;
use serde_json::json;

/// What the sign of a box or a section says.
fn says(b: &Board, words: &str) -> String {
    sums(b).get(&item(b, words).id).map_or(String::new(), |s| crate::facts::ways_to_say(s)[0].clone())
}
fn told(b: &Board) -> String {
    crate::chalk::write(b, &crate::chalk::Show { level: 9, ..Default::default() })
}

#[test]
fn a_number_has_a_name_and_perhaps_a_unit() {
    let f = |w: &str| read(w).map(|(n, v)| format!("{n}|{v}"));
    for (w, is) in [("size 4 GB", "size|4 GB"), ("cost 1,200", "cost|1,200"), ("cost $1,200.50", "cost|$1,200.50"), ("Peak memory 80%", "Peak memory|80%"), ("speed 40 MB/s", "speed|40 MB/s"), ("params 7B", "params|7B")] {
        assert_eq!(f(w).as_deref(), Some(is), "{w}");
    }
    for w in ["at 3", "size", "4 GB", "goal 20", "200x100", "in 3 days", "a much longer name 4", "size 4 GB, 5", "from 24 to 60", "over 9000", "id 4", "x 4", "size 4 of 5 GB each"] {
        assert_eq!(f(w), None, "{w}");
    }
}

#[test]
fn numbers_are_written_read_changed_and_taken_away() {
    let h = hub("facts");
    let r = draw(&h, "Cache [size 4 GB, cost 1,200, db]\nCache [red, time 3 ms]\nParse: reads it [time 3 ms]");
    assert_eq!(r.problems, vec![]);
    let b = h.state().board.clone();
    assert_eq!(item(&b, "Cache").facts, [("size", "4 GB"), ("cost", "1,200"), ("time", "3 ms")].map(|(n, v)| (n.to_string(), v.to_string())));
    let said = told(&b);
    assert!(said.contains("Cache [size 4 GB, cost 1,200, time 3 ms, db, red]") && said.contains("Parse: reads it [time 3 ms]"), "{said}");
    draw(&h, &said);
    assert_eq!(h.state().board, b);
    // Its box has room for the line.
    assert!(item(&b, "Cache").h >= crate::look::height_for(item(&b, "Cache")));
    draw(&h, "Cache [Size 5 GB, cost none]");
    let c = item(&h.state().board, "Cache").facts.clone();
    assert_eq!(c, [("size", "5 GB"), ("time", "3 ms")].map(|(n, v)| (n.to_string(), v.to_string())));
    let mut i = item(&b, "Cache").clone();
    for bad in [json!({ "size": "large" }), json!({ "a b c": "4" }), json!({ "a1": 1 }), json!({ "aa": 1, "bb": 1, "cc": 1, "dd": 1, "ee": 1, "ff": 1, "gg": 1 })] {
        assert!(i.set("facts", &bad).is_err(), "{bad}");
    }
    i.set("facts", &json!({ "size": 4 })).unwrap();
    assert_eq!(i.facts, [("size".to_string(), "4".to_string())]);
}

#[test]
fn a_section_and_a_box_say_what_is_in_them() {
    let b = board("facts-sums", "Backend [size 12 GB]:\n  Cache [size 4 GB, time 3 ms]\n  Index [size 8,400 MB]\n  Deep\ninside Deep:\n  Part [time 500 ms, x6]\n  Other [version 2, speed 40 MB/s, load 80%]\nTwin [same as Deep, x2]\nAll\ninside All:\n  Two of them [same as Deep, x2]\n  Again [time 1 min]\n* Later [maybe, size 90 GB]");
    assert_eq!(says(&b, "Backend"), "size 12.4 of 12 GB, 0.4 over \u{b7} time 3 s");
    assert_eq!((says(&b, "Deep"), says(&b, "Twin"), says(&b, "All")), ("time 3 s".into(), "time 3 s".into(), "time 1.1 min".into()));
    let said = told(&b);
    assert!(said.contains("Backend [size 12 GB, size 12.4 GB inside is 0.4 over, time 3 s inside]:"), "{said}");
    // It is worked out and not kept.
    let file = crate::store::Saved { board: b.clone(), ..Default::default() }.text();
    assert!(!file.contains("12.4") && !file.contains("over"), "{file}");
}

#[test]
fn what_cannot_be_added_is_said_and_not_added() {
    let one = |name: &str, lines: &str| says(&board(name, &format!("S:\n{lines}")), "S");
    assert_eq!(one("facts-mixed", "  A [size 4 GB]\n  B [size 3 pages]"), "size: units differ");
    assert_eq!(one("facts-money", "  A [cost $1,200]\n  B [cost $300.50]"), "cost $1,500.50");
    assert_eq!(one("facts-moneys", "  A [cost $1,200]\n  B [cost \u{20ac}300]"), "cost: units differ");
    assert_eq!(one("facts-none", "  A [version 3]\n  B [version 4]\n  C [share 40%]"), "");
    assert_eq!(one("facts-own-unit", "  A [stock 4 boxes]\n  B [stock 3 boxes]"), "stock 7 boxes");
    // Its own number in another unit is no measure for the sum.
    assert_eq!(says(&board("facts-other", "S [size 3 pages]:\n  A [size 4 GB]"), "S"), "size 4 GB");
    // Exactly full is not too much, whatever the computer makes of tenths.
    assert_eq!(says(&board("facts-full", "S [size 0.3 GB]:\n  A [size 0.1 GB]\n  B [size 0.2 GB]"), "S"), "size 0.3 of 0.3 GB");
    assert_eq!(says(&board("facts-alone", "S [cost 1,200]:\n  A"), "S"), "cost 1,200");
}
