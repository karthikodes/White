//! LANGUAGE.md, rule by rule, and then everything people and models write instead.

use crate::chalk::{Reader, Show, write};
use crate::hub::{Draw, Drawn, Hub, Mood, Who};
use crate::model::{Board, Heads, Item, Kind, Meaning, Rect, Shape, Style};
use crate::tests::{hub, no_overlaps};
use serde_json::json;
use std::sync::Arc;

fn agent() -> Who {
    Who { key: "pipe:1".into(), name: "Claude".into(), agent: true }
}
pub fn draw(h: &Arc<Hub>, lines: &str) -> Drawn {
    let d = scribble(h, lines);
    no_overlaps(&h.state().board);
    d
}
pub fn scribble(h: &Arc<Hub>, lines: &str) -> Drawn {
    h.agent(&agent(), Mood::Working, "");
    let mut r = Reader::default();
    r.snug = h.state().board.snug;
    let n = r.number(lines);
    h.draw(&agent(), &mut r, n, Draw::default())
}
/// The board after some lines, which must all be fine.
pub fn board(name: &str, lines: &str) -> Board {
    let h = hub(name);
    let d = draw(&h, lines);
    assert_eq!(d.problems, [], "{lines}");
    h.state().board.clone()
}
pub fn item<'a>(b: &'a Board, words: &str) -> &'a Item {
    let all: Vec<&Item> = b.solids().filter(|i| i.text == words).collect();
    assert_eq!(all.len(), 1, "\"{words}\" in {:?}", b.items.values().map(|i| &i.text).collect::<Vec<_>>());
    all[0]
}
fn arrow<'a>(b: &'a Board, from: &str, to: &str) -> &'a Item {
    let (f, t) = (&item(b, from).id, &item(b, to).id);
    b.arrows().find(|a| a.from.as_ref() == Some(f) && a.to.as_ref() == Some(t)).unwrap_or_else(|| panic!("no {from} -> {to}"))
}
fn home(b: &Board, words: &str) -> String {
    b.parent(&item(b, words).id).map_or(String::new(), |p| p.text.clone())
}
fn text(b: &Board) -> String {
    write(b, &Show::default())
}
fn told(h: &Arc<Hub>) -> String {
    h.news("pipe:1").1.join("\n")
}

const SHOP: &str = "\
# Web shop
// Drawing the backend
Customer -> Storefront
Backend:
  API -> Orders [db]
  API -> Products [db]
  API -> Order queue: new order
  Order queue -> Worker -> Payments
Storefront -> API: HTTPS
Payments -> Card provider: charge
Still open:
  ! Checkout is slow at noon
  ? Do we need stock per city?
  = One database or two?
  [ ] Ask three shops
";

#[test]
fn the_example_becomes_what_it_says() {
    let h = hub("c-example");
    let d = draw(&h, SHOP);
    assert_eq!((d.items, d.arrows, d.problems.len(), d.notes.len()), (15, 8, 0, 0), "{:?}", d.notes);
    let s = h.state();
    let b = &s.board;
    assert_eq!(s.title, "Web shop");
    assert_eq!(s.lines.last().unwrap().said.text, "Drawing the backend");
    assert_eq!((item(b, "Orders").shape, item(b, "Backend").kind), (Shape::Cylinder, Kind::Section));
    assert_eq!(arrow(b, "API", "Order queue").text, "new order");
    assert_eq!((home(b, "Payments"), home(b, "Card provider"), home(b, "One database or two?")), ("Backend".into(), "".into(), "Still open".into()));
    let task = item(b, "Ask three shops");
    assert_eq!((task.kind, task.meaning, task.done, task.is_open()), (Kind::Note, Some(Meaning::Task), None, true));
    assert!(item(b, "Customer").x < item(b, "Storefront").x && item(b, "Storefront").x < item(b, "API").x && item(b, "API").x < item(b, "Payments").x);
}

#[test]
fn rule_1_good_lines_are_drawn_and_bad_ones_come_back_with_number_and_hint() {
    let h = hub("c-1");
    let d = draw(&h, "A -> B\n -> C\nD [databse]\nremove Worker\nE");
    assert_eq!(d.problems.iter().map(|p| p.0).collect::<Vec<_>>(), [2, 3, 4], "{:?}", d.problems);
    assert!(d.problems[0].1.contains("nothing before the arrow"));
    assert!(d.problems[1].1.contains("Did you mean \"database\"?"), "{}", d.problems[1].1);
    assert!(d.problems[2].1.contains("there is no \"Worker\""));
    let b = h.state().board.clone();
    assert_eq!(b.solids().count(), 3);
    // One undo step, whatever it contains.
    h.person_undo(1, true, Some(d.step));
    assert!(h.state().board.items.is_empty());
}

#[test]
fn rule_2_words_are_names_and_saying_it_again_does_no_harm() {
    let h = hub("c-2");
    draw(&h, SHOP);
    let before = h.state().board.clone();
    let d = draw(&h, SHOP);
    assert_eq!((d.step, d.items, d.arrows), (0, 0, 0), "{:?}", d.report);
    assert_eq!(h.state().board, before);
    draw(&h, "  api  ->   ORDER   queue: each new order\nWorker [red]");
    let b = h.state().board.clone();
    assert_eq!(b.items.len(), before.items.len());
    assert_eq!((arrow(&b, "API", "Order queue").text.as_str(), item(&b, "Worker").color.as_str()), ("each new order", "red"));
}

#[test]
fn rule_3_arrows() {
    let b = board("c-3", "A -> B\nB -> C: with words\nC -> D -> E\nF <-> G\nG -- H\nH ..> I\nI --> J\nJ->K\nL <- K\nK <..> M: both\nM -> N: 10:30, daily [red]\nN -> O: [blue]\nO -> P [db]: x -> Q: y");
    assert_eq!(arrow(&b, "B", "C").text, "with words");
    assert_eq!((arrow(&b, "F", "G").heads, arrow(&b, "G", "H").heads), (Heads::Both, Heads::None));
    assert_eq!((arrow(&b, "H", "I").style, arrow(&b, "I", "J").style), (Style::Dashed, Style::Fill));
    arrow(&b, "J", "K");
    arrow(&b, "K", "L");
    let m = arrow(&b, "K", "M");
    assert_eq!((m.heads, m.style, m.text.as_str()), (Heads::Both, Style::Dashed, "both"));
    let n = arrow(&b, "M", "N");
    assert_eq!((n.text.as_str(), n.color.as_str()), ("10:30, daily", "red"));
    assert_eq!((arrow(&b, "N", "O").text.as_str(), arrow(&b, "N", "O").color.as_str()), ("", "blue"));
    assert_eq!((arrow(&b, "O", "P").text.as_str(), arrow(&b, "P", "Q").text.as_str(), item(&b, "P").shape), ("x", "y", Shape::Cylinder));
    // The way back is an arrow of its own, but "both ways" is the same from either side.
    let h = hub("c-3b");
    draw(&h, "A -> B\nB -> A\nC <-> D\nD <-> C\nC -- E\nE -- C\nF -> G\nF <-> G");
    assert_eq!(h.state().board.arrows().count(), 5);
}

#[test]
fn rule_4_sections_hold_what_is_first_named_in_them_and_nest() {
    let b = board("c-4", "Shop -> Web\nEurope:\n  Berlin:\n    Rack 1\n    Rack 2\n  Office\nWeb -> Rack 1\nAsia [green]:\n\tTokyo\nOutside");
    assert_eq!((home(&b, "Rack 2"), home(&b, "Berlin"), home(&b, "Office"), home(&b, "Tokyo")), ("Berlin".into(), "Europe".into(), "Europe".into(), "Asia".into()));
    assert_eq!((home(&b, "Web"), home(&b, "Outside")), ("".into(), "".into()));
    assert_eq!(item(&b, "Asia").color, "green");
    // Named by an arrow first, listed in a section later: the list counts.
    let b = board("c-4b", "Web -> API\nBackend:\n  API\n  API -> Email");
    assert_eq!((home(&b, "API"), home(&b, "Email"), home(&b, "Web")), ("Backend".into(), "Backend".into(), "".into()));
    // An arrow outside leads to something that the section then goes on with. What is listed outside stays there.
    let b = board("c-4e", "Shop -> API: HTTPS\nMail\nBackend:\n  API -> Worker\n  Worker -> Mail");
    assert_eq!((home(&b, "API"), home(&b, "Worker"), home(&b, "Mail"), home(&b, "Shop")), ("Backend".into(), "Backend".into(), "".into(), "".into()));
    // A later call adds to a section that is there.
    let h = hub("c-4c");
    draw(&h, "Backend:\n  API");
    draw(&h, "Backend:\n  API -> Cache [db]\nCache -> Browser");
    let b = h.state().board.clone();
    assert_eq!((home(&b, "Cache"), home(&b, "Browser"), b.solids().filter(|i| i.kind == Kind::Section).count()), ("Backend".into(), "".into(), 1));
    // A forgotten colon.
    let b = board("c-4d", "Backend\n  API\n  Worker\nWeb");
    assert_eq!((item(&b, "Backend").kind, home(&b, "Worker"), home(&b, "Web")), (Kind::Section, "Backend".into(), "".into()));
}

#[test]
fn rule_5_signs() {
    let b = board("c-5", "! P\n? Q\n= D\n* I\n[ ] T\n[x] X\n- N\nPaid?\n!important\n5 * 3\n- [ ] T2\n! Slow -> API");
    let meaning = |w: &str| (item(&b, w).kind, item(&b, w).meaning, item(&b, w).done);
    assert_eq!(meaning("P"), (Kind::Note, Some(Meaning::Pain), None));
    assert_eq!(meaning("Q").1, Some(Meaning::Question));
    assert_eq!(meaning("D").1, Some(Meaning::Decision));
    assert_eq!(meaning("I").1, Some(Meaning::Idea));
    assert_eq!((meaning("T"), meaning("X")), ((Kind::Note, Some(Meaning::Task), None), (Kind::Note, Some(Meaning::Task), Some(true))));
    assert_eq!(meaning("N"), (Kind::Note, None, None));
    for plain in ["Paid?", "!important", "5 * 3"] {
        assert_eq!(meaning(plain), (Kind::Box, None, None), "{plain}");
    }
    assert_eq!((meaning("T2").1, meaning("Slow").1), (Some(Meaning::Task), Some(Meaning::Pain)));
    // Ticking a task off, and taking that back.
    let h = hub("c-5b");
    draw(&h, "[ ] Ask");
    draw(&h, "[x] Ask");
    assert_eq!(item(&h.state().board, "Ask").done, Some(true));
    draw(&h, "[ ] Ask");
    assert!(item(&h.state().board, "Ask").is_open());
}

#[test]
fn rule_6_details_in_any_order() {
    let b = board(
        "c-6",
        "A [diamond, green]\nB [Red, FILL]\nC [db, dashed, small]\nD [note]\nE [text, huge]\nF [system]\nG [pain, done]\nH [#ff8800]\nI [purple]\nJ [right of A]\nK [below J, pill]\nBack:\n  L\nM [in Back]\nN [between A and J]\nO [rectangle, large, open]\nP [at 2000,1500, 300x120]",
    );
    let a = item(&b, "A");
    assert_eq!((a.shape, a.color.as_str(), a.kind), (Shape::Diamond, "green", Kind::Box));
    assert_eq!((item(&b, "B").color.as_str(), item(&b, "B").style), ("red", Style::Fill));
    assert_eq!((item(&b, "D").kind, item(&b, "E").kind, item(&b, "F").meaning), (Kind::Note, Kind::Text, Some(Meaning::System)));
    assert_eq!((item(&b, "G").done, item(&b, "H").color.as_str(), item(&b, "I").color.as_str()), (Some(true), "#ff8800", "violet"));
    assert!(item(&b, "J").x > a.rect().right() && item(&b, "K").y > item(&b, "J").rect().bottom());
    assert_eq!((home(&b, "M"), item(&b, "O").done), ("Back".into(), Some(false)));
    let p = item(&b, "P");
    assert_eq!((p.x, p.y, p.w, p.h), (2000.0, 1500.0, 300.0, 120.0));
    // Placing it there again, or beside something it is already beside, moves nothing.
    let h = hub("c-6b");
    draw(&h, "A\nJ [right of A]");
    let before = h.state().board.clone();
    assert_eq!(draw(&h, "J [right of A]").step, 0);
    assert_eq!(h.state().board, before);
    draw(&h, "J [below A]");
    let b = h.state().board.clone();
    assert!(item(&b, "J").y > item(&b, "A").rect().bottom());
}

#[test]
fn rule_6_two_with_the_same_words() {
    let h = hub("c-6c");
    draw(&h, "Orders\nOrders [db, id=o2]\nWeb -> o2");
    let b = h.state().board.clone();
    assert_eq!(b.solids().filter(|i| i.text == "Orders").count(), 2);
    assert_eq!(b.arrows().next().unwrap().to.as_deref(), Some("o2"));
    let d = draw(&h, "API -> Orders\no2 [red]");
    assert!(d.problems[0].1.contains("several items say \"Orders\"") && d.problems[0].1.contains("o2"), "{:?}", d.problems);
    let b = h.state().board.clone();
    assert_eq!((b.items["o2"].color.as_str(), b.items["orders"].color.as_str()), ("red", "ink"));
    assert!(text(&b).contains("Orders [id=orders]") && text(&b).contains("Web -> Orders [db, red, id=o2]"), "{}", text(&b));
    // In different sections the section decides.
    let h = hub("c-6d");
    draw(&h, "Shop:\n  Log [id=l1]\nBank:\n  Log [id=l2]\n");
    draw(&h, "Bank:\n  Log [red]");
    assert_eq!(h.state().board.items["l2"].color, "red");
}

#[test]
fn rule_7_changes() {
    let h = hub("c-7");
    draw(&h, SHOP);
    let place = item(&h.state().board, "Order queue").rect();
    let d = draw(
        &h,
        "Order queue => Orders queue\nOne database or two? [done]\nWorker [red, fill]\nremove Storefront -> API\nremove Card provider\nOrders queue -> Log",
    );
    assert_eq!(d.problems, []);
    let b = h.state().board.clone();
    let q = item(&b, "Orders queue");
    assert_eq!((q.x, q.y, item(&b, "One database or two?").done), (place.x, place.y, Some(true)));
    assert_eq!((item(&b, "Worker").color.as_str(), item(&b, "Worker").shape), ("red", Shape::Rounded));
    assert!(!b.solids().any(|i| i.text == "Card provider"));
    assert!(!b.arrows().any(|a| a.from.as_deref() == Some("storefront")));
    arrow(&b, "Orders queue", "Log");
    // Said again: nothing to do, and no harm.
    let d = draw(&h, "Order queue => Orders queue\nOne database or two? [done]");
    assert_eq!((d.step, d.problems.len()), (0, 0));
    let d = draw(&h, "Worker => Payments\nWorkr => X\nremove Products, Orders\nremove API -> Payments");
    assert_eq!(d.problems.iter().map(|p| p.0).collect::<Vec<_>>(), [1, 2, 4], "{:?}", d.problems);
    assert!(d.problems[1].1.contains("Did you mean \"Worker\"?"));
    assert!(!h.state().board.solids().any(|i| i.text == "Products" || i.text == "Orders"));
}

#[test]
fn something_drawn_between_two_goes_between_them_and_the_rest_moves_along() {
    let h = hub("c-between");
    draw(&h, SHOP);
    let was = item(&h.state().board, "Payments").rect();
    let d = draw(&h, "Backend:\n  Worker -> Fraud check -> Payments\nremove Worker -> Payments");
    assert_eq!(d.problems, []);
    let b = h.state().board.clone();
    let (w, f, p) = (item(&b, "Worker").rect(), item(&b, "Fraud check").rect(), item(&b, "Payments").rect());
    assert!(w.right() < f.x && f.right() < p.x && f.cy() == w.cy(), "{w:?} {f:?} {p:?}");
    assert!(p.x > was.x && home(&b, "Fraud check") == "Backend");
    assert!(item(&b, "Card provider").x > item(&b, "Backend").rect().right());
}

#[test]
fn rule_9_quotes() {
    let b = board("c-9", "\"Ratio 3 -> 4\" -> \"A: b\": \"x -> y\"\n\"remove this\"\n\"Say \\\"hi\\\"\"\n\"Two\\nlines\"\n\"[db]\"\n5\" pipe\n\"! not a pain\"\n\"Ends:\"\n\"Section: one\":\n  In it");
    assert_eq!(arrow(&b, "Ratio 3 -> 4", "A: b").text, "x -> y");
    for w in ["remove this", "Say \"hi\"", "Two\nlines", "[db]", "5\" pipe", "! not a pain", "Ends:", "Section: one"] {
        item(&b, w);
    }
    assert_eq!((home(&b, "In it"), item(&b, "! not a pain").kind), ("Section: one".into(), Kind::Box));
}

#[test]
fn odd_lines_are_read_kindly_or_refused_clearly() {
    let b = board("c-odd", "```\nArray [int]\nEmail: sent daily\nhttp://a.b/c -> Page\n#1 priority\n## A heading\nA→B\ne-mail -> pre--view\nDone 10:30\nwait... what\n```\n\n   \n");
    for w in ["Array [int]", "Email\nsent daily", "http://a.b/c", "Page", "#1 priority", "A heading", "A", "B", "e-mail", "pre--view", "Done 10:30", "wait... what"] {
        item(&b, w);
    }
    assert_eq!(b.items.len(), 15);
    let h = hub("c-odd2");
    let d = draw(&h, "A ->\n->\nA -> A\n[db]\nremove \nremove old files\nB [right of Nowhere]\nBox\nBox:\n  C\n");
    let at: Vec<usize> = d.problems.iter().map(|p| p.0).collect();
    assert_eq!(at, [1, 2, 3, 4, 6, 7], "{:?}", d.problems);
    assert!(d.problems[4].1.contains("write \"remove old files\" in quotes"), "{:?}", d.problems[4]);
    // A box that is there, written like a section: what is in it.
    assert!(d.notes.iter().any(|n| n.0 == 9 && n.1.contains("read as `inside Box:`")), "{:?}", d.notes);
    assert_eq!(item(&h.state().board, "C").inside.as_deref(), Some("box"));
    // Nothing at all is not an error either.
    assert_eq!(draw(&h, "\n// just thinking\n").step, 0);
    // A name that is nearly one that is there is drawn, but said.
    let h = hub("c-odd3");
    draw(&h, "Order queue");
    let d = draw(&h, "Worker -> Orders queue");
    assert!(d.notes[0].1.contains("\"Orders queue\" is new. Did you mean \"Order queue\"?"), "{:?}", d.notes);
}

#[test]
fn nothing_that_can_be_typed_makes_it_fall_over() {
    let bits = ["A", "B b", " -> ", "->", ": ", ":", "[", "]", "[db]", "[x] ", "\"", "\\", "\\n", "! ", "remove ", " => ", "inside ", " / ", "[in A]", "[on the page]", "\t", "  ", "é", "日本", "# ", "// ", ",", "id=", "[id=q]", "[at 1,2]", " -- ", "<->", "=", "."];
    let mut seed = 3u64;
    let mut random = move |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    };
    let h = hub("c-fuzz");
    for _ in 0..250 {
        let mut lines = String::new();
        for _ in 0..1 + random(4) {
            (0..1 + random(7)).for_each(|_| lines.push_str(bits[random(bits.len())]));
            lines.push('\n');
        }
        scribble(&h, &lines);
    }
    assert!(h.state().board.items.len() > 50);
}

// Writing

#[test]
fn look_and_draw_speak_the_same_language() {
    let b = board("c-write", SHOP);
    assert_eq!(
        text(&b),
        "\
Customer -> Storefront
Card provider
Backend:
  API -> Orders [db]
  API -> Products [db]
  API -> Order queue: new order
  Order queue -> Worker -> Payments
Still open:
  ! Checkout is slow at noon
  ? Do we need stock per city?
  = One database or two?
  [ ] Ask three shops
Storefront -> API: HTTPS
Payments -> Card provider: charge
"
    );
}

/// The same things in the same sections with the same looks. Places may differ.
fn alike(a: &Board, b: &Board) {
    assert_eq!(text(a), text(b));
    assert_eq!(a.items.len(), b.items.len());
}

#[test]
fn a_board_written_and_read_again_is_the_same_board() {
    let odd = "\"Ratio 3 -> 4\" [diamond, green]\nA <-> B: \"x -> y\"\nB -- C: [red]\nC ..> D [db]: slow [blue]\nIn:\n  \"Deep: er\":\n    ! Pain [done]\n    [x] Old task\n    - Plain [blue]\n  Same [id=s1]\n  Same [id=s2, red]\n  s1 -> s2\nD -> \"Deep: er\"\nBig [text, huge]\n\"Two\\nlines\" [pill, fill, small, step]\n? Asked [dashed]\nW [decision, open]";
    for (n, lines) in [SHOP, odd].iter().enumerate() {
        let a = board(&format!("c-rt-{n}-a"), lines);
        let b = board(&format!("c-rt-{n}-b"), &text(&a));
        alike(&a, &b);
    }
    // And random ones.
    let mut seed = 11u64;
    let mut random = move |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    };
    let words = ["API", "Orders", "Order queue", "a: b", "x -> y", "Paid?", "! bang", "[db]", "Say \"hi\"", "End:", "5\" pipe", "remove me", "é 日本", "- dash", "back\\slash", "10:30", "a -- b", "C++", "#tag", "=> go"];
    let details = ["", "", "", " [db]", " [red]", " [diamond, fill]", " [text, large]", " [note]", " [pain, done]", " [#3366cc, dashed, small]"];
    for round in 0..80 {
        let mut lines = String::new();
        let q = |w: &str| format!("\"{}\"", w.replace('\\', "\\\\").replace('"', "\\\""));
        let mut indent = "";
        for _ in 0..4 + random(12) {
            match random(6) {
                0 => {
                    lines.push_str(&format!("\"S {}\":\n", random(3)));
                    indent = "  ";
                }
                1 | 2 => lines.push_str(&format!("{indent}{}{}\n", q(words[random(words.len())]), details[random(details.len())])),
                n => {
                    let op = ["->", "->", "..>", "<->", "--"][random(5)];
                    let label = ["", "", ": says", ": \"a -> b\"", ": 10:30 [red]"][random(5)];
                    let (a, b) = (random(words.len()), random(words.len()));
                    if a != b {
                        lines.push_str(&format!("{indent}{} {op} {}{label}\n", q(words[a]), q(words[b])));
                    }
                    if n == 3 {
                        indent = "";
                    }
                }
            }
        }
        let a = board(&format!("c-rr-{round}-a"), &lines);
        let written = text(&a);
        let b = board(&format!("c-rr-{round}-b"), &written);
        alike(&a, &b);
    }
}

#[test]
fn look_can_show_less_or_more() {
    let h = hub("c-look");
    draw(&h, SHOP);
    let s = h.state();
    let b = &s.board;
    let open = write(b, &Show { only_open: true, ..Default::default() });
    assert_eq!(open, "! Checkout is slow at noon\n? Do we need stock per city?\n= One database or two?\n[ ] Ask three shops\n");
    let section = item(b, "Backend").id.clone();
    let inside = write(b, &Show { inside: Some(&section), ..Default::default() });
    assert!(inside.starts_with("Backend:\n  API -> Orders [db]") && inside.contains("Storefront -> API: HTTPS") && !inside.contains("noon"), "{inside}");
    let api = item(b, "API").rect();
    let places = write(b, &Show { places: true, ..Default::default() });
    assert!(places.contains(&format!("API [at {:.0},{:.0}, {:.0}x{:.0}] -> Orders [db, at ", api.x, api.y, api.w, api.h)), "{places}");
    // With places it comes back exactly where it was.
    let again = board("c-look-b", &places);
    for i in b.solids() {
        assert_eq!(item(&again, &i.text).rect(), i.rect(), "{}", i.text);
    }
}

// The person comes first here too

#[test]
fn stale_and_held_things_are_left_alone_and_told_by_name() {
    let h = hub("c-stale");
    draw(&h, "API -> Orders [db]");
    told(&h);
    let id = item(&h.state().board, "API").id.clone();
    h.person_change(1, 1, &[json!({ "set": id, "to": { "text": "Shop API", "x": 900 } })], None);
    let d = draw(&h, "Shop API => API v2\nShop API [red, at 0,0]");
    let said = crate::tools::told(&d).join("\n");
    assert!(said.contains("\"Shop API\": Sam moved it to 900") && said.contains("so x, y, text was left alone"), "{said}");
    let i = item(&h.state().board, "Shop API").clone();
    assert_eq!((i.x, i.color.as_str()), (900.0, "red"));
    told(&h);
    draw(&h, "Shop API => API v2");
    item(&h.state().board, "API v2");
    h.hold(1, [id].into());
    let d = draw(&h, "remove API v2");
    assert!(crate::tools::told(&d).join("\n").contains("\"API v2\" was not removed: Sam is holding it"));
}

// Lines that come bit by bit

#[test]
fn lines_that_come_one_by_one_end_up_as_one_step_and_the_same_board() {
    let whole = board("c-whole", SHOP);
    let h = hub("c-bits");
    h.agent(&agent(), Mood::Working, "");
    let mut r = Reader::default();
    let mut steps = std::collections::HashSet::new();
    let mut moved = None;
    for (n, line) in SHOP.lines().enumerate() {
        let numbered = r.number(line);
        assert_eq!(numbered[0].0, n + 1);
        let how = Draw { more: Some("d1".into()), ..Default::default() };
        let d = h.draw(&agent(), &mut r, numbered, how);
        assert_eq!(d.problems, []);
        if d.step != 0 {
            steps.insert(d.step);
        }
        no_overlaps(&h.state().board);
        // Half way the person moves something. It stays there.
        if n == 9 {
            let c = item(&h.state().board, "Customer").clone();
            h.person_change(1, 1, &[json!({ "set": c.id, "to": { "x": c.x - 700.0, "y": c.y - 400.0 } })], None);
            moved = Some((c.x - 700.0, c.y - 400.0));
        }
    }
    assert_eq!(steps.len(), 1);
    let b = h.state().board.clone();
    let c = item(&b, "Customer");
    assert_eq!(Some((c.x, c.y)), moved);
    assert_eq!(b.items.len(), whole.items.len());
    assert_eq!(home(&b, "Worker"), "Backend");
    assert_eq!(h.state().lines.iter().filter(|l| l.step.is_some()).count(), 1);
    h.person_undo(1, true, steps.into_iter().next());
    assert!(h.state().board.items.values().all(|i| i.text == "Customer"), "what the person moved goes too, or stays alone");
}

// Pasting

fn paste(name: &str, text: &str) -> (Arc<Hub>, Drawn) {
    let h = hub(name);
    let p = crate::paste::read(text, false).unwrap_or_else(|| panic!("just words? {text}"));
    let mut r = Reader::apart();
    let d = h.draw(&agent(), &mut r, p.lines, Draw { down: p.down, ..Default::default() });
    no_overlaps(&h.state().board);
    (h, d)
}

#[test]
fn a_mermaid_flowchart_becomes_real_items() {
    let chart = "```mermaid\n---\ntitle: x\n---\n%% a comment\nflowchart LR\n  A[Shop front] -->|HTTPS| B(Gateway)\n  B --> C{In stock?}; C -- yes --> D[(Orders)]\n  C -. no .-> A\n  subgraph back [Our servers]\n    direction TB\n    B\n    E([Worker]) ==> D\n    subgraph Inner\n      F((Timer))\n    end\n  end\n  G & H --> E & D\n  D --- I[\"Say #quot;hi#quot; (now)<br/>or later\"]\n  I <--> J:::big\n  style A fill:#f9f\n  classDef big font-size:20px\n  K[[Sub]] --o L>Flag]\n  my-node.1 --x M{{Six}}\n  click A href \"x\"\n```\n";
    let (h, d) = paste("p-mermaid", chart);
    assert_eq!(d.problems, []);
    let b = h.state().board.clone();
    assert_eq!(arrow(&b, "Shop front", "Gateway").text, "HTTPS");
    assert_eq!((item(&b, "In stock?").shape, item(&b, "Orders").shape, item(&b, "Worker").shape, item(&b, "Timer").shape), (Shape::Diamond, Shape::Cylinder, Shape::Pill, Shape::Ellipse));
    assert_eq!((arrow(&b, "In stock?", "Orders").text.as_str(), arrow(&b, "In stock?", "Shop front").text.as_str()), ("yes", "no"));
    assert_eq!(arrow(&b, "In stock?", "Shop front").style, Style::Dashed);
    assert_eq!((home(&b, "Gateway"), home(&b, "Worker"), home(&b, "Timer"), home(&b, "Inner")), ("Our servers".into(), "Our servers".into(), "Inner".into(), "Our servers".into()));
    for (f, t) in [("G", "Worker"), ("G", "Orders"), ("H", "Worker"), ("H", "Orders"), ("Worker", "Orders"), ("Sub", "Flag"), ("my-node.1", "Six")] {
        arrow(&b, f, t);
    }
    let said = "Say \"hi\" (now)\nor later";
    assert_eq!((arrow(&b, "Orders", said).heads, arrow(&b, said, "J").heads), (Heads::None, Heads::Both));
    assert!(item(&b, "Shop front").x < item(&b, "In stock?").x);
    // From top to bottom, and with a line that makes no sense.
    let (h, d) = paste("p-mermaid2", "graph TD\nA-->B-->C\nB-->D\n???\nX---Y");
    assert_eq!((d.problems.len(), d.problems[0].0), (1, 4));
    let b = h.state().board.clone();
    assert!(item(&b, "A").rect().bottom() < item(&b, "B").y && item(&b, "B").rect().bottom() < item(&b, "C").y);
    assert_eq!(item(&b, "C").y, item(&b, "D").y);
}

#[test]
fn lists_become_notes_trees_and_steps() {
    let (h, _) = paste("p-list", "- One\n- Two\n- Two");
    let b = h.state().board.clone();
    assert_eq!((b.solids().count(), b.arrows().count(), item(&b, "One").kind), (2, 0, Kind::Note), "{}", text(&b));
    let (h, _) = paste("p-tree", "* Plan\n  * **Talk**\n    * Ask\n    * [x] Listen\n  * Build\n* Other\n  * Ask");
    let b = h.state().board.clone();
    arrow(&b, "Plan", "**Talk**");
    arrow(&b, "**Talk**", "Listen");
    assert_eq!((b.solids().count(), b.arrows().count(), item(&b, "Listen").done), (7, 5, Some(true)));
    let (h, _) = paste("p-steps", "1. Buy\n2. Cook\n   - salt\n3) Eat");
    let b = h.state().board.clone();
    arrow(&b, "Buy", "Cook");
    arrow(&b, "Cook", "Eat");
    arrow(&b, "Cook", "salt");
}

#[test]
fn our_own_language_is_known_and_prose_is_left_alone() {
    let (h, _) = paste("p-own", SHOP);
    assert_eq!(h.state().board.items.len(), 23);
    for words in ["Just a sentence.", "Dear all,\nPlease note: we meet at 10:30.\nBring cake.", "https://example.com/a?b=c", "Name: Bob", "first line\nsecond line", "a - b"] {
        assert!(crate::paste::read(words, false).is_none(), "{words}");
    }
    // A copy of things that are there becomes new things.
    let h = hub("p-apart");
    draw(&h, "A -> B");
    let p = crate::paste::read("A -> B: again", false).unwrap();
    let mut r = Reader::apart();
    h.draw(&agent(), &mut r, p.lines, Draw::default());
    assert_eq!(h.state().board.items.len(), 6);
}

#[test]
fn what_is_written_first_comes_first_also_in_a_loop() {
    let b = board("c-loop", "Idea -> Build -> Ship\nShip -> Idea: learn\nAgency -> Build");
    let x = |w: &str| item(&b, w).x;
    assert!(x("Idea") < x("Build") && x("Build") < x("Ship"));
}

// What a page asks for

fn answers(feed: &mut tokio::sync::broadcast::Receiver<crate::hub::Out>) -> Vec<serde_json::Value> {
    let mut all = vec![];
    while let Ok(o) = feed.try_recv() {
        all.push(serde_json::from_str(&o.text).unwrap());
    }
    all.into_iter().filter(|m: &serde_json::Value| m["t"] == "answer").collect()
}

#[test]
fn a_person_pastes_a_chart_where_they_are_as_one_step_and_words_stay_words() {
    let h = hub("q-paste");
    let mut feed = h.join(1, "k", "Sam", json!([]));
    h.person_paste(1, 7, "graph LR\nA[One]-->B[Two]", Some((1000.0, 500.0)));
    h.person_paste(1, 8, "Just words", None);
    let a = answers(&mut feed);
    assert_eq!((a[0]["n"].as_u64(), a[0]["made"].as_array().unwrap().len(), &a[1]["words"]), (Some(7), 3, &json!(true)));
    let b = h.state().board.clone();
    let all = crate::model::Rect::around(&b.solids().map(Item::rect).collect::<Vec<_>>()).unwrap();
    // As near as the grid of the board allows.
    assert!((all.cx() - 1000.0).abs() <= 6.0 && (all.cy() - 500.0).abs() <= 6.0 && item(&b, "One").by == "Sam");
    h.person_undo(1, true, None);
    assert!(h.state().board.items.is_empty());
}

#[test]
fn branches_grow_in_the_way_the_arrows_run_and_make_room() {
    let h = hub("q-branch");
    let mut feed = h.join(1, "k", "Sam", json!([]));
    draw(&h, "Backend:\n  API [db, red]");
    let api = item(&h.state().board, "API").id.clone();
    let made = |a: Vec<serde_json::Value>| a[0]["made"][0].as_str().unwrap().to_string();
    h.person_branch(1, 1, &api, false, "", "g1");
    let one = made(answers(&mut feed));
    h.person_change(1, 1, &[json!({ "set": one, "to": { "text": "One" } })], Some("g1".into()));
    h.person_branch(1, 2, &one, true, "", "g2");
    let two = made(answers(&mut feed));
    let b = h.state().board.clone();
    no_overlaps(&b);
    let (a, o, t) = (&b.items[&api], &b.items[&one], &b.items[&two]);
    assert!(o.x > a.rect().right() && t.y >= o.rect().bottom() && t.x == o.x);
    assert_eq!((o.shape, o.color.as_str(), t.text.as_str()), (Shape::Cylinder, "red", ""));
    assert_eq!(b.arrows().filter(|w| w.from.as_ref() == Some(&api)).count(), 2);
    assert_eq!(b.parent(&two).map(|p| p.text.as_str()), Some("Backend"));
    // The new item and its words are one step.
    h.person_undo(1, true, None);
    h.person_undo(1, true, None);
    assert_eq!(h.state().board.items.len(), 2);
}

#[test]
fn tidying_is_shown_before_anything_moves() {
    let h = hub("q-tidy");
    let mut feed = h.join(1, "k", "Sam", json!([]));
    draw(&h, "A [at 0,0]\nB [at 900,700]\nC [at -500,300]\nA -> B -> C");
    let before = h.state().board.clone();
    h.person_tidy(1, 3, &[], "flow");
    let a = answers(&mut feed);
    assert!(a[0]["places"].as_object().unwrap().len() >= 2, "{a:?}");
    assert_eq!(h.state().board, before);
}

#[test]
fn a_new_title_can_be_undone_and_is_told_and_pointing_reaches_the_agent() {
    let h = hub("q-title");
    h.join(1, "k", "Sam", json!([]));
    draw(&h, "# Shop\nAPI -> Orders");
    told(&h);
    let api = item(&h.state().board, "API").id.clone();
    h.set_title(1, "Shop 2");
    h.person_says(1, "why?", &[api], None);
    h.person_says(1, "and here", &[], Some((40.2, 9.0)));
    let (lines, changes) = h.news("pipe:1");
    assert_eq!(changes, ["Sam named the board \"Shop 2\""]);
    assert_eq!(lines, ["Sam: why? (pointing at API)", "Sam: and here (pointing at an empty spot at 40,9)"]);
    h.person_undo(1, true, None);
    assert_eq!(h.state().title, "Shop");
}

#[test]
fn pictures_are_kept_once_by_what_they_are() {
    let folder = std::env::temp_dir().join(format!("board-test-{}-pictures", std::process::id()));
    let png = b"\x89PNG\r\n\x1a\nabc";
    let a = crate::files::keep(&folder, png, "one.png").unwrap().src;
    assert_eq!(a, crate::files::keep(&folder, png, "two.jpg").unwrap().src);
    assert!(a.ends_with(".png"));
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
    let mut i = Item::new("p", Kind::Image);
    for bad in ["../x.png", "a/b.png", ".x.png", "", "x.pdf#../y", "x.pdf#1#2"] {
        assert!(i.set("src", &json!(bad)).is_err(), "{bad}");
    }
    assert!(i.set("src", &json!(a)).is_ok());
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn forgotten_brackets_are_understood_where_nothing_else_can_be_meant() {
    // Exactly what Claude Sonnet, Opus and Haiku wrote in a test.
    for (n, edit) in [
        "Order queue => Orders queue\nOne database or two? [decision] done\nFraud check [rectangle] in Backend\nremove Worker -> Payments\nWorker -> Fraud check -> Payments\nCard provider red",
        "Order queue => Orders queue\nOne database or two? done\nremove Worker -> Payments\nWorker -> Fraud check -> Payments\nCard provider red",
        "Order queue => Orders queue\nOne database or two? [decision, done]\nFraud check in Backend\nremove Worker -> Payments\nWorker -> Fraud check -> Payments\nCard provider [red]",
    ]
    .iter()
    .enumerate()
    {
        let h = hub(&format!("c-bare-{n}"));
        draw(&h, SHOP);
        let count = h.state().board.items.len();
        let d = draw(&h, edit);
        let b = h.state().board.clone();
        assert_eq!((d.problems.len(), b.items.len()), (0, count + 2), "{}", text(&b));
        assert_eq!((item(&b, "Card provider").color.as_str(), item(&b, "One database or two?").done, home(&b, "Fraud check")), ("red", Some(true), "Backend".into()));
        arrow(&b, "Worker", "Fraud check");
    }
    let h = hub("c-bare-notes");
    draw(&h, "Team\nBackend:\n  API");
    let d = draw(&h, "Team red\nTeam system\n\"Team green\"\n! Bug in Backend\nBlue sky\nLogin in Backend");
    assert_eq!(d.notes, [(1, "read as Team [red]. Details go in square brackets".to_string()), (6, "read as Login [in Backend]. Details go in square brackets".to_string())]);
    let b = h.state().board.clone();
    for w in ["Team system", "Team green", "Bug in Backend", "Blue sky", "Login"] {
        item(&b, w);
    }
}

#[test]
fn a_box_can_have_a_line_under_its_name_and_goes_by_the_name() {
    let h = hub("named");
    let draw = |lines: &str| {
        assert_eq!(draw(&h, lines).problems, [], "{lines}");
        write(&h.state().board, &Show::default())
    };
    assert_eq!(draw("API [db]: takes **orders** from the shop\nAPI -> Bank\nLunch at 12:30"), "API: takes **orders** from the shop [db]\nAPI -> Bank\nLunch at 12:30\n");
    assert_eq!(draw("API: gives them back"), "API: gives them back [db]\nAPI -> Bank\nLunch at 12:30\n");
    // The line stays when the name changes, and saying nothing about it leaves it alone.
    assert_eq!(draw("API => Gateway\nGateway -> Shop"), "Gateway: gives them back [db]\nGateway -> Bank\nGateway -> Shop\nLunch at 12:30\n");
    // Prose with a colon in a note is not a name.
    assert!(draw("- Remember: buy milk").contains("- \"Remember: buy milk\""));
    let shown = draw("Shop [heading, hand, left]");
    assert!(shown.contains("Shop [heading, hand, left]"), "{shown}");
}

#[test]
fn a_table_is_named_without_a_colon_too() {
    // All of these were written by models.
    for (n, lines) in ["Now:\n  Size of it [table]\n  | Part | Lines |\n  | Core | 12 |\nNext:\n  ! Slow", "Now:\n  Size of it\n    | Part | Lines |\n    | Core | 12 |\nNext:\n  ! Slow", "Now:\n  Size of it:\n  | Part | Lines |\n  | Core | 12 |\nNext:\n  ! Slow"].iter().enumerate() {
        let h = hub(&format!("c-named-{n}"));
        assert_eq!(draw(&h, lines).problems, [], "{lines}");
        let b = h.state().board.clone();
        let t = b.solids().find(|i| i.kind == Kind::Table).unwrap();
        assert_eq!(t.text, "Now: Size of it\nPart | Lines\nCore | 12", "{lines}");
        // And one that is there gets more rows the same way.
        assert_eq!(draw(&h, "Size of it\n  | Page | 30 |\n  | Core | 14 |").problems, []);
        assert_eq!(h.state().board.items[&t.id].text, "Now: Size of it\nPart | Lines\nCore | 14\nPage | 30");
        assert_eq!(h.state().board.solids().filter(|i| i.kind == Kind::Table).count(), 1);
    }
}

#[test]
fn numbers_that_change_and_dull_names_of_tables_are_understood() {
    let h = hub("c-real");
    let d = draw(&h, "In short:\n  Smoother: turns 24/30 \u{2192} 60 frames, then 60 -> 120\n  Goal: be faster than the others\n  Load -> Speed: 24 -> 60 a second\nNow:\n  Result [table]:\n    | What | Now |\n    | Time | 54 |");
    assert_eq!(d.problems, []);
    let b = h.state().board.clone();
    let arrows: Vec<(&str, &str)> = b.arrows().map(|a| (a.from.as_deref().unwrap(), a.text.as_str())).collect();
    assert_eq!(arrows, [("load", "24 -> 60 a second")]);
    assert!(b.solids().any(|i| i.text == "Smoother\nturns 24/30 \u{2192} 60 frames, then 60 -> 120"), "{}", text(&b));
    // One title is enough, and whoever wrote the other one hears about it.
    assert!(b.solids().any(|i| i.kind == Kind::Table && i.text == "Now\nWhat | Now\nTime | 54"), "{}", text(&b));
    assert!(d.notes.iter().any(|n| n.1.contains("goes by the name of its part")));
    // An item is found by its name and its line together, as `look` shows them.
    assert_eq!(draw(&h, "remove Goal: be faster than the others").problems, []);
    assert!(!h.state().board.solids().any(|i| i.text.starts_with("Goal")));
}

#[test]
fn what_models_write_in_a_hurry_is_understood() {
    let h = hub("c-hurry");
    let d = draw(&h, "In short:\n  Goal: ? What is it measured by\n  [ ] ? The next step\nHow:\n  Install: one line -> Set up: in a minute -> Run it: every day [fill] -> See: the result\n  Look: closely -> Go: right\nNow:\n  Map: | Town | Now |\n  | Streets | 12 |\n  | Houses | 90 |");
    assert_eq!(d.problems, []);
    let b = h.state().board.clone();
    let said: Vec<(&str, Option<&str>)> = b.solids().filter(|i| i.kind == Kind::Note).map(|i| (i.text.as_str(), i.meaning.map(|m| m.word()))).collect();
    assert_eq!(said, [("Goal: What is it measured by", Some("question")), ("The next step", Some("question"))]);
    // Four names with a line each, and no words on the arrows between them. With two it stays a label.
    for t in ["Install\none line", "Set up\nin a minute", "Run it\nevery day", "See\nthe result"] {
        assert!(b.solids().any(|i| i.text == t), "{t:?} in {}", text(&b));
    }
    assert_eq!(b.arrows().map(|a| a.text.as_str()).filter(|t| !t.is_empty()).collect::<Vec<_>>(), ["right"]);
    assert!(b.solids().any(|i| i.text == "Now: Map\nTown | Now\nStreets | 12\nHouses | 90"), "{}", text(&b));
    let h = hub("c-hurry-2");
    assert_eq!(draw(&h, "Now:\n  Release: | Version | 1.5 |\n  Mac: | Old systems | no more |\n\nNext:\n  ! Wait").problems, []);
    assert!(h.state().board.solids().any(|i| i.text == "Now\nRelease | Version | 1.5\nMac | Old systems | no more"), "{}", text(&h.state().board));
    // A dull name for a table in a part that is there already.
    let h = hub("c-hurry-3");
    draw(&h, "Then:\n  ! Wait");
    let d = draw(&h, "remove Wait\nThen:\n  Numbers:\n    | Town | Now |\n    | Streets | 14 |");
    assert!(d.notes.iter().any(|n| n.1.contains("goes by the name of its part")), "{:?}", d.notes);
    assert!(h.state().board.solids().any(|i| i.kind == Kind::Table && i.text == "\nTown | Now\nStreets | 14"), "{}", text(&h.state().board));
}

#[test]
fn a_table_shares_its_part_with_a_note_and_needs_no_outer_strokes() {
    for (n, lines) in ["Now:\n  | Part | Lines |\n  | Core | 12 |\n  ? Which version\n  | Page | 30 |\nNext:\n  ! Slow", "Now:\n  Part | Lines\n  Core | 12\n  Page | 30\n  ? Which version\nNext:\n  ! Slow"].iter().enumerate() {
        let h = hub(&format!("c-shared-{n}"));
        assert_eq!(draw(&h, lines).problems, [], "{lines}");
        let b = h.state().board.clone();
        let t = b.solids().find(|i| i.kind == Kind::Table).unwrap();
        assert_eq!(t.text, "\nPart | Lines\nCore | 12\nPage | 30", "{lines}");
        for i in [t, item(&b, "Which version")] {
            assert_eq!(b.parent(&i.id).map(|p| p.text.as_str()), Some("Now"));
        }
        assert_eq!(b.solids().count(), 5);
        // The same lines again change nothing.
        assert_eq!(draw(&h, lines).problems, []);
        assert_eq!(h.state().board.solids().count(), 5, "{lines}: {}", text(&h.state().board));
    }
    // A stroke in the words of a box that stands among others is only a stroke.
    let h = hub("c-stroke");
    draw(&h, "Now:\n  First\n  This | that");
    assert!(h.state().board.solids().any(|i| i.kind == Kind::Box && i.text == "This | that"));
}

#[test]
fn tables_are_lines_with_strokes_and_change_row_by_row() {
    let h = hub("table");
    let draw = |lines: &str| {
        assert_eq!(draw(&h, lines).problems, [], "{lines}");
        write(&h.state().board, &Show::default())
    };
    let first = "Prices [blue]:\n  | What | Per kilo |\n  |---|:-:|\n  | Apples {green} | 3 |\n  | Pears | 4, or **5** in winter |\nShop -> Prices | Apples: sells\n";
    let with_dashes = first.replace("Per kilo |\n", "Per kilo |\n  |---|:--:|\n");
    assert_eq!(draw(&with_dashes), first);
    // Sent again nothing changes, also without the indent.
    assert_eq!(draw(&first.replace("\n  |", "\n|")), first);
    // One row changes and keeps its colour, one is new, one goes.
    assert_eq!(draw("Prices:\n| Apples | 2 |\n| Plums | 6 |").matches('|').count(), first.matches('|').count() + 3);
    let now = draw("remove Prices | Pears\nPrices | Plums -> Market");
    assert_eq!(now, "Prices [blue]:\n  | What | Per kilo |\n  |---|:-:|\n  | Apples {green} | 2 |\n  | Plums | 6 |\nShop -> Prices | Apples: sells\nPrices | Plums -> Market\n");
    let s = h.state();
    let table = s.board.solids().find(|i| i.kind == Kind::Table).unwrap();
    let arrow = s.board.arrows().find(|a| a.to_row == "Apples").unwrap();
    let ways = crate::route::routes(&s.board);
    let row = crate::table::row_rect(table, "apples").unwrap();
    let end = ways[&arrow.id].points.last().unwrap().1;
    assert!(end > row.y && end < row.bottom() && row.h < table.h / 2.0, "{end} {row:?}");
    assert_eq!(table.cols.len(), 2);
    drop(s);
    // A name again, or a row that is not there, is said.
    let said = |lines: &str| scribble(&h, lines).problems.first().map(|p| p.1.clone()).unwrap_or_default();
    assert!(said("Shop -> Prices | Kiwis").contains("has no row \"Kiwis\". Its rows: Apples, Plums"));
    assert!(said("Prices: cheap").contains("a table changes by its rows"));
    // The name of a box with a colon means what is in it, so the table goes there.
    assert!(said("Shop:\n| a | b |").is_empty());
    let s = h.state();
    assert_eq!(s.board.solids().find(|i| i.kind == Kind::Table && i.text.contains("a | b")).unwrap().inside.as_deref(), Some("shop"));
}

#[test]
fn a_table_without_a_name_and_one_from_a_spreadsheet() {
    let h = hub("table2");
    let lines = "| Name | Age |\n| Ann | 30 |\n| Ann | 31 |\n";
    draw(&h, lines);
    draw(&h, lines);
    let shown = write(&h.state().board, &Show::default());
    assert_eq!(shown, "\"\" [id=table]:\n  | Name | Age |\n  | Ann | 30 |\n  | Ann | 31 |\n");
    assert_eq!(draw(&h, &shown).step, 0);
    let (h, _) = paste("p-sheet", "City\tPeople\n\"New \"\"York\"\"\"\t8\nDelhi\t33\n");
    let b = h.state().board.clone();
    assert_eq!(item(&b, "\nCity | People\nNew \"York\" | 8\nDelhi | 33").kind, Kind::Table);
    let (name, rows) = crate::table::read("T\na \\| b | c<br>d\ne");
    assert_eq!((name.as_str(), rows.clone()), ("T", vec![vec!["a | b".to_string(), "c\nd".into()], vec!["e".into(), "".into()]]));
    assert_eq!(crate::table::text(&name, &rows), "T\na \\| b | c<br>d\ne | ");
}

#[test]
fn state_icons_and_what_looks_mean() {
    let h = hub("state");
    let draw = |lines: &str| {
        assert_eq!(draw(&h, lines).problems, [], "{lines}");
        write(&h.state().board, &Show::default())
    };
    let lines = "Shop [works, icon store, green] -> Bank [later, icon card, red]\nMap [suggested]\n[green] means paid\n[suggested] means my pick\n";
    assert_eq!(draw(lines), lines);
    assert_eq!(draw(lines), lines);
    assert_eq!(draw("Bank [works today, hurts]\n[green] means free"), "Shop [works, icon store, green] -> Bank [pain, works, icon card, red]\nMap [suggested]\n[suggested] means my pick\n[green] means free\n");
    assert!(draw("Map [not built]").contains("Map [later]"));
    // Other words for an icon are understood, and one that is not there is said.
    assert!(draw("Bank [icon security]").contains("icon shield"));
    let said = format!("{:?}", scribble(&h, "Cat [icon wifii]").problems);
    assert!(said.contains("Did you mean \\\"wifi\\\"?"), "{said}");
    // Only what is used is explained, and nothing takes up room for it.
    let mut b = h.state().board.clone();
    let words = |b: &crate::model::Board| crate::draw::legends(b).iter().flat_map(|l| l.list.iter().map(|(_, t)| t.clone())).collect::<Vec<String>>();
    assert_eq!(words(&b), ["Works today", "Later", "free", "Hurts"]);
    b.items.get_mut("shop").unwrap().color = "ink".into();
    assert_eq!(words(&b), ["Works today", "Later", "Hurts"]);
    // The cat is there, without its icon.
    assert_eq!(b.solids().count(), 4);
    assert_eq!(crate::rich::bare("a :cloud: b :nothing: c"), "a  b :nothing: c");
}

#[test]
fn a_board_in_parts_with_a_line_across_a_table_and_bars() {
    let h = hub("parts");
    let lines = "How it works [heading]\nWays in:\n  Website: for most people [works]\n  App [later]\nWays in -> Shop\nShop:\n  Cart\n  Pay: card or cash\nTo choose [heading]\nBikes [suggested]\nCars\n---\nPrices:\n  | What | Euro |\n  | Beans | ! too dear |\nA month [bars]:\n  | Now | $2,140 |\n  | Goal {aim} | 3.5k |\n";
    assert_eq!(draw(&h, lines).problems, []);
    let b = h.state().board.clone();
    let at = |id: &str| b.items[id].rect();
    // Each heading stands above its own part, and the parts beside each other.
    assert!(at("how-it-works").bottom() < at("ways-in").y && at("ways-in").right() < at("shop").x && at("shop").right() < at("to-choose").x);
    assert!((at("to-choose").x - at("bikes").x).abs() < 1.0 && at("to-choose").bottom() < at("bikes").y);
    // The line goes across everything, and what comes after it is below.
    let line = &b.items["line-prices"];
    let y = line.start.unwrap()[1];
    assert!(at("shop").bottom() < y && y < at("prices").y && (at("prices").y - at("a-month").y).abs() < 1.0 && at("prices").right() < at("a-month").x);
    // Boxes that come together are equally large, and everything stands on the grid of the board.
    assert_eq!((at("website").w, at("website").h), (at("app").w, at("app").h));
    for i in b.solids().filter(|i| i.kind != Kind::Text) {
        assert!([i.x, i.y, i.w, i.h].iter().all(|v| v % 12.0 == 0.0), "{} {:?}", i.id, i.rect());
    }
    assert_eq!((crate::table::number("$2,140"), crate::table::number("3.5k"), crate::table::number("none")), (2140.0, 3500.0, 0.0));
    // Sent again, nothing changes, and it can be read back.
    let before = b.items.len();
    assert_eq!(draw(&h, lines).problems, []);
    let now = write(&h.state().board, &Show::default());
    assert_eq!(h.state().board.items.len(), before);
    assert!(now.contains("---\nPrices:\n") && now.contains("A month [bars]:\n  | Now | $2,140 |\n  | Goal {aim} | 3.5k |\n") && now.contains("| Beans | ! too dear |"), "{now}");
}

// Boxes inside boxes

const DEEP: &str = "\
# Web shop
Customer -> Shop -> Payments -> Bank
inside Shop:
  Catalogue -> Cart -> Pay
  Pay -> Payments: amount
  ! Cart is lost after an hour
inside Payments:
  Card check -> Payout -> Bank
  inside Card check:
    Rules -> Score
    Backend:
      Model
";

fn lives(b: &Board, words: &str) -> String {
    item(b, words).inside.as_ref().map_or("page".into(), |i| b.items[i].text.clone())
}
fn deep(b: &Board) -> String {
    write(b, &Show { level: 1000, ..Default::default() })
}

#[test]
fn an_inside_is_a_board_of_its_own() {
    let h = hub("c-in");
    let d = draw(&h, DEEP);
    assert_eq!((d.problems.len(), d.notes.len()), (0, 0), "{:?} {:?}", d.problems, d.notes);
    let b = h.state().board.clone();
    for (words, home) in [("Shop", "page"), ("Bank", "page"), ("Cart", "Shop"), ("Cart is lost after an hour", "Shop"), ("Payout", "Payments"), ("Score", "Card check"), ("Model", "Card check"), ("Backend", "Card check")] {
        assert_eq!(lives(&b, words), home, "{words}");
    }
    assert_eq!(home(&b, "Model"), "Backend");
    // The ends of an arrow in a box may be around it. There is one Bank and one Payments.
    arrow(&b, "Pay", "Payments");
    arrow(&b, "Payout", "Bank");
    assert_eq!(b.solids().count(), 14);
    // A closed box is one line, however much is in it.
    let first = "Customer -> Shop [4 inside, 1 open] -> Payments [5 inside] -> Bank\nShop / Pay -> Payments: amount\nPayments / Payout -> Bank\n";
    assert_eq!(text(&b), first);
    let two = write(&b, &Show { level: 2, ..Default::default() });
    assert!(two.contains("inside Shop:\n  Catalogue -> Cart -> Pay\n  ! Cart is lost after an hour\n") && two.contains("  Card check [3 inside] -> Payout\n"), "{two}");
    assert!(!two.contains("Score"), "{two}");
    let one = write(&b, &Show { inside: Some("payments"), ..Default::default() });
    assert_eq!(one, "inside Payments:\n  Card check [3 inside] -> Payout\nPayments / Payout -> Bank\n");
    let one = write(&b, &Show { inside: Some("card-check"), ..Default::default() });
    assert_eq!(one, "inside Payments / Card check:\n  Rules -> Score\n  Backend:\n    Model\n");
    assert!(deep(&b).contains("inside Payments:\n  Card check [3 inside] -> Payout\n  inside Card check:\n    Rules -> Score\n    Backend:\n      Model\n"), "{}", deep(&b));
    // What `look` gives can be sent back and changes nothing, at any level.
    for lines in [text(&b), two, one, deep(&b), DEEP.into()] {
        let d = draw(&h, &lines);
        assert_eq!((d.step, d.problems.len()), (0, 0), "{lines}\n{:?}", d.problems);
    }
    // On an empty board it makes the same again.
    let again = board("c-in-2", &deep(&b));
    assert_eq!(deep(&again), deep(&b));
}

#[test]
fn a_name_means_what_is_near_and_a_way_leads_anywhere_else() {
    let h = hub("c-names");
    draw(&h, "Search -> Checkout\ninside Search:\n  API -> Index\ninside Checkout:\n  API -> Cart");
    let b = h.state().board.clone();
    assert_eq!(b.solids().filter(|i| i.text == "API").count(), 2);
    assert_eq!(text(&b), "Search [2 inside] -> Checkout [2 inside]\n");
    // Here it is a new one, and the answer says so.
    let d = draw(&h, "API -> Search");
    assert!(d.notes.iter().any(|n| n.1.contains("\"API\" is new here. The other one is ")), "{:?}", d.notes);
    // With the way there it is that one.
    let d = draw(&h, "Checkout / API [red]\nSearch / Index -> Checkout / Cart: finds\nCart => Basket\ninside Search / Index:\n  Words");
    assert_eq!(d.problems, [], "{:?}", d.problems);
    let b = h.state().board.clone();
    assert_eq!(b.solids().filter(|i| i.text == "API" && i.color == "red").map(|i| i.inside.clone().unwrap()).collect::<Vec<_>>(), ["checkout"]);
    arrow(&b, "Index", "Basket");
    assert_eq!(lives(&b, "Words"), "Index");
    // A line of its own on the page is a new item there.
    draw(&h, "Index [done]");
    assert_eq!(h.state().board.solids().filter(|i| i.text == "Index").count(), 2);
    // Words with a slash are words.
    draw(&h, "Input / Output -> Search");
    item(&h.state().board, "Input / Output");
    let d = draw(&h, "remove API\nCart -> Nothing / Here");
    assert_eq!(d.problems, []);
    let d = draw(&h, "API => Gateway");
    assert!(d.problems[0].1.contains("Search / API") && d.problems[0].1.contains("Checkout / API"), "{:?}", d.problems);
}

#[test]
fn things_move_in_and_out_and_everything_in_them_goes_along() {
    let h = hub("c-move");
    draw(&h, "A -> B -> C\nPart:\n  X -> Y\ninside B:\n  One -> Two");
    let d = draw(&h, "A [in B]\nPart [in C]");
    assert_eq!(d.problems, [], "{:?}", d.problems);
    let b = h.state().board.clone();
    assert_eq!([lives(&b, "A"), lives(&b, "Part"), lives(&b, "X"), home(&b, "X")], ["B", "C", "C", "Part"]);
    // An arrow from what is inside to its own box says nothing. The other ones hold.
    arrow(&b, "X", "Y");
    // Again changes nothing.
    assert_eq!(draw(&h, "A [in B]\nPart [in C]").step, 0);
    let d = draw(&h, "A [on the page]\nB [in A]\nC / X [in A / B, red]");
    assert_eq!(d.problems, [], "{:?}", d.problems);
    let b = h.state().board.clone();
    assert_eq!([lives(&b, "A"), lives(&b, "B"), lives(&b, "One"), lives(&b, "X"), item(&b, "X").color.clone()], ["page", "A", "B", "B", "red"]);
    let d = scribble(&h, "A [in B]\nB [in B]");
    assert!(d.problems.len() == 2 && d.problems.iter().all(|p| p.1.contains("itself")), "{:?}", d.problems);
    let d = scribble(&h, "A / B / One -> A");
    assert!(d.problems[0].1.contains("\"one\" is inside \"a\" already"), "{:?}", d.problems);
    // Gone with all that is in it, and back with one undo.
    let before = h.state().board.clone();
    let d = draw(&h, "remove A");
    assert!(h.state().board.get("one").is_none() && h.state().board.get("x").is_none());
    h.person_undo(1, true, Some(d.step));
    assert_eq!(deep(&h.state().board), deep(&before));
    assert_eq!(h.state().board.items.len(), before.items.len());
    h.person_undo(1, false, Some(d.step));
    assert!(h.state().board.get("two").is_none());
}

#[test]
fn many_arrows_into_closed_boxes_become_one_line() {
    let mut lines = "Shop -> Store\ninside Shop:\n".to_string();
    (0..30).for_each(|n| lines.push_str(&format!("  S{n}\n")));
    lines.push_str("inside Store:\n");
    (0..30).for_each(|n| lines.push_str(&format!("  T{n}\n")));
    (0..30).for_each(|n| lines.push_str(&format!("Shop / S{n} -> Store / T{n}\n")));
    let b = board("c-many", &lines);
    let (text, below) = crate::chalk::written(&b, &Show::default());
    assert_eq!(text, "Shop [30 inside] -> Store [30 inside]\n");
    assert_eq!(below.unwrap(), "Shop -> Store (30)");
    assert!(deep(&b).contains("Shop / S7 -> Store / T7\n"));
}

#[test]
fn a_line_under_a_name_comes_back_as_that_also_where_arrows_are() {
    let h = hub("c-under");
    draw(&h, "Check stock: before every order [diamond] -> Confirm: Reserve: until noon\nPay\nPay: card or cash\nConfirm -> Pay");
    let b = h.state().board.clone();
    assert_eq!((item(&b, "Check stock\nbefore every order").shape, item(&b, "Confirm").text.as_str()), (crate::model::Shape::Diamond, "Confirm"));
    assert_eq!(text(&b), "Check stock: before every order [diamond]\nCheck stock -> Confirm: Reserve: until noon\nPay: card or cash\nConfirm -> Pay\n");
    // What `look` says can be sent back, whole or a line of it, and makes nothing new.
    assert_eq!(draw(&h, &text(&b)).step, 0);
    assert_eq!(draw(&h, "Check stock -> Confirm: Reserve: until noon").step, 0);
    assert_eq!(draw(&h, "Check stock: before every order -> Confirm").step, 0);
}

#[test]
fn random_boards_with_insides_written_and_read_again_are_the_same() {
    let mut seed = 5u64;
    let mut random = move |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    };
    let words = ["API", "Orders", "Queue / Topic", "a: b", "Bank", "! bang", "Say \"hi\"", "Same", "x -> y"];
    let q = |w: &str| format!("\"{}\"", w.replace('"', "\\\""));
    for round in 0..60 {
        let (mut lines, mut depth) = (String::new(), 0);
        for _ in 0..6 + random(16) {
            let indent = "  ".repeat(depth);
            match random(7) {
                6 => lines.push_str(&format!("{indent}{}: {}\n", q(words[random(9)]), ["takes orders", "once a day: at noon", "\"a -> b\""][random(3)])),
                0 | 1 if depth < 4 => {
                    lines.push_str(&format!("{indent}{}\n{indent}inside {}:\n", q(words[random(9)]), "").replace("inside :", &format!("inside {}:", q(words[random(9)]))));
                    depth += 1;
                }
                2 if depth > 0 => depth -= 1,
                3 => lines.push_str(&format!("{indent}{}\n", q(words[random(9)]))),
                _ => {
                    let (a, b) = (random(9), random(9));
                    if a != b {
                        lines.push_str(&format!("{indent}{} -> {}\n", q(words[a]), q(words[b])));
                    }
                }
            }
        }
        let h = hub(&format!("c-ri-{round}"));
        // An arrow to a box around is refused, which is right.
        draw(&h, &lines);
        let a = h.state().board.clone();
        let written = deep(&a);
        let d = draw(&h, &written);
        assert_eq!((d.step, d.problems.len()), (0, 0), "{written}\n{:?} {:?}", d.problems, d.report);
        let b = board(&format!("c-ri-{round}-b"), &written);
        assert_eq!(deep(&b), written);
        assert_eq!(a.items.len(), b.items.len());
    }
}

#[test]
fn a_person_in_a_box_pastes_branches_and_tidies_there_while_others_are_elsewhere() {
    let h = hub("c-there");
    let mut feed = h.join(2, "k2", "Ben", json!([]));
    draw(&h, "Shop -> Bank\ninside Shop:\n  Cart -> Pay\n  Loose");
    h.view(1, Rect::new(0.0, 0.0, 800.0, 600.0), Some("shop".into()));
    h.person_paste(1, 1, "One -> Two\nTwo -> Three", Some((900.0, 400.0)));
    let b = h.state().board.clone();
    assert_eq!([lives(&b, "One"), lives(&b, "Three")], ["Shop", "Shop"]);
    let r = item(&b, "Two").rect();
    assert!((r.cx() - 900.0).abs() < 60.0 && (r.cy() - 400.0).abs() < 60.0, "{r:?}");
    no_overlaps(&b);
    let pay = item(&b, "Pay").id.clone();
    h.person_branch(1, 2, &pay, false, "", "g");
    assert_eq!(h.state().board.get("g-1").unwrap().inside.as_deref(), Some("shop"));
    // Ben is on the page. What he tidies is the page, and an agent draws there too, wherever Ana is.
    h.view(2, Rect::new(5000.0, 0.0, 800.0, 600.0), None);
    let _ = answers(&mut feed);
    h.person_tidy(2, 3, &[], "flow");
    h.person_tidy(1, 4, &[], "flow");
    let all = answers(&mut feed);
    let mine = all.iter().find(|v| v["n"] == 3).unwrap();
    assert!(mine["places"].as_object().unwrap().keys().all(|k| k == "shop" || k == "bank" || k == "shop-bank"), "{mine}");
    h.view(1, Rect::new(0.0, 0.0, 800.0, 600.0), Some("shop".into()));
    draw(&h, "Post office");
    let b = h.state().board.clone();
    assert_eq!(lives(&b, "Post office"), "page");
    // An agent hears what was put where, by its way.
    h.person_change(1, 5, json!([{ "set": "bank", "to": { "inside": "shop", "x": 0, "y": 900 } }, { "set": "shop", "to": { "inside": "cart" } }]).as_array().unwrap(), None);
    let b = h.state().board.clone();
    assert_eq!([lives(&b, "Bank"), lives(&b, "Shop")], ["Shop", "page"], "a box never goes into itself");
    assert!(told(&h).contains("changed \"Shop / Bank\": put it inside Shop"), "{}", told(&h));
}

#[test]
fn an_agent_reads_what_a_file_says_and_an_export_shows_its_pages() {
    let h = hub("files");
    let files = h.files();
    let pdf = crate::files::keep(&files, &crate::files::tests::pdf(&["Rent goes up in May", "Signed by both"]), "lease.pdf").unwrap().src;
    let csv = crate::files::keep(&files, b"What,Price\nApples,3", "prices.csv").unwrap().src;
    h.person_change(1, 1, &[
        json!({ "add": { "id": "s", "kind": "section", "text": "lease", "x": 0, "y": 0, "w": 700, "h": 500 } }),
        json!({ "add": { "id": "p2", "kind": "image", "text": "Page 2", "src": format!("{pdf}#2"), "x": 24, "y": 24, "w": 300, "h": 400 } }),
        json!({ "add": { "id": "c", "kind": "box", "text": "prices.csv\nTable, 20 bytes", "src": csv, "x": 900, "y": 0, "w": 192, "h": 72 } }),
    ], None);
    let hands = crate::tools::Hands { hub: h.clone() };
    let look = |v: serde_json::Value| hands.look(&crate::tests::claude(), v.as_object().unwrap()).unwrap();
    let all = look(json!({}));
    assert!(all.contains("lease:\n  Page 2 [pdf]") && all.contains("prices.csv: Table, 20 bytes [file]"), "{all}");
    let page = look(json!({ "in": "Page 2" }));
    assert!(page.contains("Page 2 of the PDF ") && page.contains("Signed by both") && !page.contains("Rent"), "{page}");
    assert!(look(json!({ "in": "prices.csv" })).contains("Apples,3"));
    // Sent back as it was read, nothing changes.
    assert_eq!(draw(&h, "prices.csv: Table, 20 bytes [file]\nlease:\n  Page 2 [pdf]").problems, []);
    let s = h.state();
    assert_eq!((s.board.items.len(), s.board.items["c"].kind, s.board.items["p2"].src.ends_with("#2")), (3, Kind::Box, true));
    let svg = crate::draw::svg(&s.board, None, crate::paint::paint(""), false, &files).svg;
    assert!(svg.contains("href=\"data:image/png;base64,"));
}

#[test]
fn a_suggestion_waits_until_it_is_kept_and_takes_along_what_belongs_to_it() {
    let h = hub("maybe");
    draw(&h, "Shop -> Orders");
    let d = draw(&h, "Loyalty card [maybe] -> Shop: brings people back\nIdeas [maybe]:\n  Gift boxes\n  ? Who packs them?\nIdeas for later [maybe]\ninside Ideas for later:\n  One -> Two\nShop [maybe]");
    let maybe = || {
        let s = h.state();
        let mut all: Vec<String> = s.board.items.values().filter(|i| i.maybe && i.is_solid()).map(|i| i.text.clone()).collect();
        all.sort();
        (all, s.board.arrows().filter(|a| a.maybe).count())
    };
    // The shop was there before, so it stays. Everything else is only suggested, with the arrow and what is inside.
    assert_eq!(maybe(), (["Gift boxes", "Ideas", "Ideas for later", "Loyalty card", "One", "Two", "Who packs them?"].map(String::from).to_vec(), 2), "{:?}", d.problems);
    let said = text(&h.state().board);
    assert!(said.contains("Loyalty card [maybe] -> Shop: brings people back [maybe]") && said.contains("Ideas [maybe]:") && said.contains("  ? Who packs them? [maybe]"), "{said}");
    // It does not count as open, and no document has it.
    let kept = h.state().board.kept();
    assert_eq!((kept.solids().count(), kept.arrows().count()), (2, 1));
    assert_eq!(h.state().board.items.values().filter(|i| i.is_open()).count(), 0);
    // Said again it changes nothing, and what is written can be read.
    let again = draw(&h, &said);
    assert_eq!((maybe().0.len(), again.problems), (7, vec![]), "{said}");
    // An arrow can be suggested alone. One that is there already does not become a suggestion.
    let d = draw(&h, "Orders -> Shop: thanks [maybe]\nShop -> Orders: [maybe]");
    assert_eq!((maybe().1, d.problems), (3, vec![]));
    // It has nothing to do with something else that is kept.
    draw(&h, "Biscuits [maybe]\nBiscuits [keep]");
    draw(&h, "Biscuits 2 [maybe]");
    draw(&h, "Biscuits 2 [keep]");
    assert_eq!(maybe().1, 3);
    draw(&h, "Orders -> Shop: [keep]");
    assert_eq!(maybe().1, 2);
    draw(&h, "Ideas [keep]\nLoyalty card [keep]");
    assert_eq!(maybe(), (["Ideas for later", "One", "Two"].map(String::from).to_vec(), 1));
    draw(&h, "Ideas for later [keep]");
    assert_eq!(maybe(), (vec![], 0));
    assert!(h.state().board.items.values().any(|i| i.is_open()));
    // An agent hears what became of its ideas.
    draw(&h, "Free cup [maybe]\nTea [maybe]");
    told(&h);
    let id = |w: &str| item(&h.state().board, w).id.clone();
    let (cup, tea) = (id("Free cup"), id("Tea"));
    h.person_change(1, 1, &[json!({ "set": cup, "to": { "maybe": null } }), json!({ "remove": tea })], None);
    let news = told(&h);
    assert!(news.contains("changed \"Free cup\": kept it") && news.contains("dropped the suggestion Tea"), "{news}");
}

#[test]
fn the_way_into_a_box_can_have_details_of_the_box() {
    let b = board("inside-details", "Shop -> Orders\ninside Orders [db, teal]:\n  Table [note]\n  Index -> Table\ninside Backups [dashed]:\n  Nightly\n");
    let orders = item(&b, "Orders");
    assert_eq!((orders.kind, orders.shape, orders.color.as_str()), (Kind::Box, Shape::Cylinder, "teal"));
    for words in ["Table", "Index"] {
        assert_eq!(item(&b, words).inside.as_deref(), Some(orders.id.as_str()), "{words}");
    }
    let backups = item(&b, "Backups");
    assert_eq!((backups.kind, backups.style.word(), item(&b, "Nightly").inside.as_deref()), (Kind::Box, "dashed", Some(backups.id.as_str())));
    // As `look` says it, and one step deeper.
    let b = board("inside-look", "inside Orders [2 inside]:\n  Table\n  inside Table [red]:\n    Row\n");
    assert_eq!((item(&b, "Row").inside.as_deref(), item(&b, "Table").color.as_str()), (Some("table"), "red"));
    assert!(!b.items.values().any(|i| i.text.contains("inside")), "{:?}", b.items.keys());
}

#[test]
fn marks_before_the_colon_count_for_every_kind_of_item() {
    let b = board("colon-marks", "\
Oven [green]: bakes
* Spare oven [maybe]: the old one may fail
! Rent [red]: goes up in May
? Who [done]: opens
[ ] Sign [blue]: before Friday [maybe]
[x] Paint [maybe, red]: two coats
- Note [yellow]: words
- Array [int]: a list
! It is late [again]: every time
* \"Quoted [maybe]: words\"
Team [heading]: who does what");
    let say = |w: &str| { let i = item(&b, w); (i.color.clone(), i.maybe, i.done) };
    assert_eq!(say("Oven\nbakes"), ("green".into(), false, None));
    assert_eq!(say("Spare oven: the old one may fail"), ("ink".into(), true, None));
    assert_eq!(say("Rent: goes up in May"), ("red".into(), false, None));
    assert_eq!(say("Who: opens"), ("ink".into(), false, Some(true)));
    assert_eq!(say("Sign: before Friday"), ("blue".into(), true, None));
    assert_eq!(say("Paint: two coats"), ("red".into(), true, Some(true)));
    assert_eq!(say("Note: words"), ("yellow".into(), false, None));
    // What is no detail belongs to the words, and quotes keep everything.
    assert_eq!(say("Array [int]: a list"), ("ink".into(), false, None));
    assert_eq!(say("It is late [again]: every time"), ("ink".into(), false, None));
    assert_eq!(say("Quoted [maybe]: words"), ("ink".into(), false, None));
    assert_eq!(item(&b, "Team: who does what").kind, Kind::Text);
}

#[test]
fn a_forgotten_colon_is_forgiven_also_after_an_icon_or_a_colour() {
    let b = board("no-colon", "\
Place [icon pin]
  [ ] Shortlist sites
  [ ] Check foot traffic
Money [green]
  Funding
Orders [db]
Budget:
  [ ] Costs
Place -> Budget");
    let kind = |w: &str| item(&b, w).kind;
    assert_eq!([kind("Place"), kind("Money"), kind("Orders"), kind("Budget")], [Kind::Section, Kind::Section, Kind::Box, Kind::Section]);
    assert_eq!((item(&b, "Place").icon.is_empty(), item(&b, "Money").color.as_str()), (false, "green"));
    let (p, s) = (item(&b, "Place"), item(&b, "Shortlist sites"));
    assert!(s.x > p.x && s.y > p.y && s.x + s.w < p.x + p.w && s.y + s.h < p.y + p.h, "it lies in there");
}

#[test]
fn the_steps_of_a_plan_stand_side_by_side_and_what_was_written_between_them_comes_after() {
    let step = |n: &str| format!("{n}:\n  [ ] {n} one\n  [ ] {n} two\n  [ ] {n} three\n");
    let names = ["Place", "Money", "Works", "Team", "Launch"];
    let lines = format!("{}Menu:\n  Food\n  Drinks\n{}Place -> Money -> Works -> Team -> Launch", names[..4].iter().map(|n| step(n)).collect::<String>(), step("Launch"));
    let b = board("steps", &lines);
    let at: Vec<&Item> = names.iter().map(|n| item(&b, n)).collect();
    assert!(at.windows(2).all(|w| w[1].x > w[0].x + w[0].w && w[1].y == w[0].y && w[1].h == w[0].h), "{:?}", at.iter().map(|i| i.rect()).collect::<Vec<_>>());
    let (one, two) = (item(&b, "Team one"), item(&b, "Team two"));
    assert!(one.x == two.x && two.y > one.y + one.h);
    assert!(item(&b, "Menu").y > at[0].y + at[0].h);
    // Where the way divides, or something else is in them, they are parts like any other.
    let b = board("no-steps", &format!("{}{}{}Place -> Money\nPlace -> Works", step("Place"), step("Money"), step("Works")));
    assert_eq!(item(&b, "Place one").y, item(&b, "Place two").y);
}

#[test]
fn a_long_flow_of_loose_boxes_goes_on_in_a_second_line_and_what_divides_stays_together() {
    let names: Vec<String> = (1..=13).map(|n| format!("Step number {n}")).collect();
    let b = board("long", &names.join(" -> "));
    let at: Vec<&Item> = names.iter().map(|n| item(&b, n)).collect();
    let lines: Vec<f64> = at.iter().map(|i| i.y).fold(vec![], |mut l, y| { if l.last() != Some(&y) { l.push(y) }; l });
    assert!((2..=4).contains(&lines.len()) && lines.is_sorted(), "{lines:?}");
    let firsts: Vec<f64> = at.windows(2).filter(|w| w[1].y > w[0].y).map(|w| w[1].x).collect();
    assert!(firsts.iter().all(|x| *x == at[0].x), "each line begins at the left: {firsts:?}");
    // The arrow into the next line leaves at the bottom and arrives at the top, where no other arrow is.
    let ways = crate::route::routes(&b);
    for w in at.windows(2).filter(|w| w[1].y > w[0].y) {
        let a = b.arrows().find(|a| a.from.as_ref() == Some(&w[0].id)).unwrap();
        let way = &ways[&a.id].points;
        assert!((way[0].1 - w[0].rect().bottom()).abs() < 2.0 && (way.last().unwrap().1 - w[1].y).abs() < 4.0, "{way:?}");
    }
    // Six stay in one line, and two ways from one box are never torn apart.
    let b = board("short", "A one -> B two -> C three -> D four -> E five -> F six");
    assert_eq!(item(&b, "A one").y, item(&b, "F six").y);
    let b = board("divided", &format!("{}\nStep number 6 -> Aside -> Step number 8", names.join(" -> ")));
    let (six, eight, aside) = (item(&b, "Step number 6"), item(&b, "Step number 8"), item(&b, "Aside"));
    assert!(six.x < aside.x && aside.x < eight.x);
}

#[test]
fn a_place_that_leads_nowhere_costs_only_the_place() {
    let h = hub("wrong-place");
    let d = draw(&h, "Oven\nNote three [note, green, small, 300x120, below Nothing here]\nOven -> Gift [diamond, violet, right of Nobody]: warm\nBread [db, between Oven and Nobody]\nSelf [pill, below Self]\nIn [green, inside Nowhere]");
    let said: Vec<(usize, &str)> = d.problems.iter().map(|(n, p)| (*n, p.as_str())).collect();
    assert_eq!(said.iter().map(|s| s.0).collect::<Vec<_>>(), [2, 3, 4, 5, 6]);
    assert_eq!(said[0].1, "there is no \"Nothing here\" to place it below. The rest of the line is drawn.");
    let b = h.state().board.clone();
    let note = item(&b, "Note three");
    assert_eq!((note.kind, note.color.as_str(), note.size, note.w, note.h), (Kind::Note, "green", crate::model::Size::S, 300.0, 120.0));
    assert_eq!((item(&b, "Gift").shape, arrow(&b, "Oven", "Gift").text.as_str()), (Shape::Diamond, "warm"));
    assert_eq!((item(&b, "Bread").shape, item(&b, "Self").shape, item(&b, "In").color.as_str()), (Shape::Cylinder, Shape::Pill, "green"));
    // The same for something that is there already: it changes, and it stays where it is.
    let at = item(&b, "Oven").rect();
    let d = draw(&h, "Oven [green, below Ovn]");
    assert_eq!(d.problems[0].1, "there is no \"Ovn\" to place it below. Did you mean \"Oven\"? The rest of the line is drawn.");
    let b = h.state().board.clone();
    assert_eq!((item(&b, "Oven").color.as_str(), item(&b, "Oven").rect()), ("green", at));
}

#[test]
fn a_way_as_look_writes_it_finds_the_box() {
    let h = hub("ways");
    draw(&h, "Map -> Bank\ninside Map:\n  Town -> Harbour\n  \"In / Out\"\ninside Map / Town:\n  Mill -> Barn\ninside Bank:\n  Town -> Vault\ninside Bank / Town:\n  Till\ninside \"In / Out\":\n  Gate");
    let b = h.state().board.clone();
    let find = |w: &str| crate::change::find_on(&b, w).map(|id| crate::chalk::whole_way(&b, &id));
    for way in ["Map / Town", "Bank / Town", "Map / Town / Mill", "Map / \"In / Out\" / Gate"] {
        assert_eq!(find(way).as_deref(), Ok(way));
        // It is what `look` prints.
        let shown = write(&b, &Show { inside: Some(&crate::change::find_on(&b, way.rsplit_once(" / ").unwrap().0).unwrap()), ..Default::default() });
        assert!(shown.contains(&format!("inside {}:", way.rsplit_once(" / ").unwrap().0)), "{shown}");
    }
    assert_eq!((find("map / TOWN").as_deref(), find("Map / Barn").as_deref(), find("In / Out").as_deref()), (Ok("Map / Town"), Ok("Map / Town / Barn"), Ok("Map / \"In / Out\"")));
    // Two with the same words are told apart by their way.
    assert_eq!(find("Town"), Err("several items say \"Town\". Say which: Bank / Town, Map / Town".into()));
    assert!(find("Bank / Mill").unwrap_err().starts_with("there is no item \"Bank / Mill\""));
}

#[test]
fn a_box_called_legend_is_a_box_and_the_legend_is_none() {
    let h = hub("legend-box");
    let d = draw(&h, "Legend: the old story -> Map\nMap [green]");
    assert_eq!((d.items, d.notes.len()), (2, 0));
    let d = draw(&h, "[green] means paid");
    // It is not on the board, so it is not counted and has no place that could be taken.
    assert_eq!((d.items, d.notes, d.report.notes, d.problems), (0, vec![], vec![], vec![]));
    let b = h.state().board.clone();
    assert_eq!((item(&b, "Legend\nthe old story").kind, b.legend().unwrap().text.as_str()), (Kind::Box, "green: paid"));
    assert!(text(&b).ends_with("[green] means paid\n") && text(&b).contains("Legend: the old story"), "{}", text(&b));
    assert_ne!(item(&b, "Legend\nthe old story").id, "legend");
    draw(&h, "[red] means late\nLegend [red]\n[green] means");
    let b = h.state().board.clone();
    assert_eq!((b.legend().unwrap().text.as_str(), item(&b, "Legend\nthe old story").color.as_str(), b.solids().count()), ("red: late", "red", 2));
    // A file from before, in which the box has the id.
    let h = hub("legend-old");
    h.state().board.items.insert("legend".into(), { let mut i = Item::new("legend", Kind::Box); i.text = "Legend\ngreen: old".into(); (i.w, i.h) = (120.0, 60.0); i });
    draw(&h, "Shop [green]\n[green] means new\n[red] means late");
    let b = h.state().board.clone();
    assert_eq!((b.get("legend").unwrap().text.as_str(), b.legend().unwrap().text.as_str()), ("Legend\ngreen: old", "green: new\nred: late"));
    assert_eq!(crate::draw::legends(&b)[0].list, [("green".to_string(), "new".to_string())]);
}

#[test]
fn quotes_work_in_brackets_as_everywhere() {
    let h = hub("comma-names");
    let d = draw(&h, "\"Alpha, first\" -> \"Salt and pepper\" -> Beta\n\"Say \\\"hi\\\", you\"\nNote one [below \"Alpha, first\", green]\nThree [between \"Alpha, first\" and Beta]\nFour [pill, between \"Salt and pepper\" and \"Beta\", 200x60]\nFive [right of \"Say \\\"hi\\\", you\"]\nBox:\n  Six\nSeven [inside \"Box\", db]");
    assert_eq!((d.problems, d.notes), (vec![], vec![]));
    let b = h.state().board.clone();
    let (alpha, one) = (item(&b, "Alpha, first"), item(&b, "Note one"));
    assert!(one.y >= alpha.y + alpha.h && one.color == "green");
    let (salt, beta, four) = (item(&b, "Salt and pepper"), item(&b, "Beta"), item(&b, "Four"));
    assert!((four.w, four.h, four.shape) == (200.0, 60.0, Shape::Pill) && salt.x < beta.x);
    assert!(item(&b, "Five").x >= item(&b, "Say \"hi\", you").x + item(&b, "Say \"hi\", you").w);
    assert_eq!((home(&b, "Seven").as_str(), item(&b, "Seven").shape), ("Box", Shape::Cylinder));
    // Without them the comma ends the name, and the answer says what helps.
    let d = draw(&h, "Eight [below Alpha, first]\nremove \"Alpha, first\", Beta");
    assert_eq!(d.problems[0].1, "there is no \"Alpha\" to place it below. A name with a comma needs quotes, as in below \"alpha, first\". The rest of the line is drawn.");
    assert!(!h.state().board.solids().any(|i| i.text == "Beta" || i.text == "Alpha, first"));
}

#[test]
fn a_line_of_dashes_says_where_the_words_stand() {
    let h = hub("sides");
    let lines = "Prices:\n  | What | Price {green} | Left |\n  |---|---:|:-:|\n  | Bread | 3.50 | 12 |\n  | Butter cake | 12 | 3 {red} |\n";
    let d = draw(&h, lines);
    assert_eq!((d.problems, d.notes), (vec![], vec![]));
    let b = h.state().board.clone();
    let t = b.solids().find(|i| i.kind == Kind::Table).unwrap().clone();
    // The colour comes last, so that an older White reads it as before.
    assert_eq!(t.text, "Prices\nWhat | Price {right} {green} | Left {center}\nBread | 3.50 | 12\nButter cake | 12 | 3 {red}");
    assert_eq!(text(&b), lines);
    assert_eq!((draw(&h, lines).step, draw(&h, "Prices:\n| What | Price | Left |\n|---|---|---|\n| Bread | 3.50 | 12 |").step), (0, 0), "sent again nothing changes");
    let g = crate::table::grid(&t);
    use crate::table::Side::*;
    assert_eq!((&g.sides[0], &g.sides[2]), (&vec![Left, Right, Center], &vec![Left, Right, Center]));
    // The words end where their column ends.
    let end = |word: &str| {
        let svg = crate::draw::svg(&b, None, crate::paint::paint("day"), false, std::path::Path::new(""));
        let at = svg.svg.split("<text ").find(|t| t.contains(&format!(">{word}<"))).unwrap_or_else(|| panic!("no {word}")).split("x=\"").nth(1).unwrap().split('"').next().unwrap().parse::<f64>().unwrap();
        at + g.cells.iter().flatten().flatten().find(|r| r.runs.iter().any(|x| x.text == word)).unwrap().w
    };
    let edge = t.x + g.xs[2] - crate::table::padding(&t, false).0;
    for w in ["Price", "3.50"] {
        assert!((end(w) - edge).abs() < 0.2, "{w}: {} {edge}", end(w));
    }
    // One goes back to the left, a new number keeps its place, and documents say it, too.
    draw(&h, "Prices:\n| What | Cost | Left |\n|---|:---|---|\n| Bread | 4 | 11 |");
    let shown = text(&h.state().board);
    assert_eq!(shown, "Prices:\n  | What | Cost {green} | Left |\n  |---|---|:-:|\n  | Bread | 4 | 11 |\n  | Butter cake | 12 | 3 {red} |\n");
    let page = crate::office::Page { from: None, title: "T".into(), board: b.clone(), files: "".into() };
    let md = String::from_utf8(crate::office::make("md", &[page], "T").unwrap()).unwrap();
    assert!(md.contains("| What | Price | Left |\n| --- | ---: | :-: |\n| Bread | 3.50 | 12 |"), "{md}");
    // A table without a name is still the same one.
    let h = hub("sides-bare");
    let lines = "| Name | Age |\n|---|---:|\n| Ann | 30 |";
    draw(&h, lines);
    assert_eq!((draw(&h, lines).step, h.state().board.solids().count()), (0, 1));
}

#[test]
fn language_md_says_all_that_there_is() {
    let md = include_str!("../LANGUAGE.md");
    let missing: Vec<String> = crate::chalk::known_details().into_iter().chain(crate::icons::names().map(str::to_string)).filter(|w| !md.contains(&format!("`{w}`")) && !md.contains(&format!("[{w}]")) && !md.contains(&format!("`{w} "))).collect();
    assert_eq!(missing, Vec::<String>::new());
    // And all that every agent is told in the text of the tool.
    let rules = crate::tools::RULES;
    let bracket = rules.split_once("details, also of known items: ").unwrap().1.split_once('\n').unwrap().0;
    for w in bracket.split([',', ' ']).filter(|w| w.len() > 2 && !["colour", "Backend", "right", "page", "the", "same", "size", "(inside)"].contains(w)) {
        assert!(md.contains(&format!("`{w}")) || md.contains(&format!("{w}`")), "{w}");
    }
    for said in ["] means ", "`---`", "[maybe]", "[heading]", "inside Checkout:", "remove A -> B", "=>", "[chart]", "**bold**", "[link](", "icon cart", "|---|---:|", "[same as Step]", "[x6]"] {
        assert!(md.contains(said), "{said}");
    }
    assert!(!md.contains(['\u{2013}', '\u{2014}']));
}

// How often something is there

#[test]
fn a_box_says_how_often_it_is_there() {
    let h = hub("times");
    let r = draw(&h, "Attention [x6] -> Norm [\u{d7}12, pill] -> Store [db, 3 times]\nEncoder [2x]:\n  Block\n! Slow [x4]\nSmall one [200x90]\nPrice: 3x more");
    assert!(r.problems.is_empty(), "{:?}", r.problems);
    let b = h.state().board.clone();
    assert_eq!(["Attention", "Norm", "Store", "Encoder", "Block", "Slow", "Small one"].map(|t| item(&b, t).times), [6, 12, 3, 2, 0, 4, 0]);
    assert_eq!((item(&b, "Small one").w, item(&b, "Price\n3x more").times), (200.0, 0));
    // What `look` says can be sent back, and changes nothing.
    let said = text(&b);
    assert!(said.contains("Attention [x6] -> Norm [x12, pill] -> Store [x3, db]") && said.contains("Encoder [x2]:"), "{said}");
    draw(&h, &said);
    assert_eq!(h.state().board, b);
    draw(&h, "Attention [x1]");
    assert_eq!(item(&h.state().board, "Attention").times, 0);
    assert!(told(&h).contains("says that it is there once") || !item(&h.state().board, "Attention").fields().contains_key("times"));
    // In a file it is one number, and only where somebody said so.
    let file = h.state().saved("p").text();
    assert_eq!((file.matches("\"times\"").count(), file.contains("\"times\": 12")), (4, true), "{file}");
    let mut i = item(&b, "Norm").clone();
    for bad in [json!(0.5), json!("often"), json!(-2), json!(10_000)] {
        assert!(i.set("times", &bad).is_err(), "{bad}");
    }
}

#[test]
fn a_box_with_a_second_line_is_found_by_all_its_words() {
    // In one call and in two, and in every way in which agents write it.
    for (n, how) in ["inside Two:", "inside Two: tokens x 768:", "inside \"Two: tokens x 768\":", "Two:", "Two: tokens x 768:", "inside Two: Tokens x 768 [db]:"].into_iter().enumerate() {
        for apart in [false, true] {
            let h = hub(&format!("lines-{n}-{apart}"));
            let (first, then) = ("One -> Three\nTwo: tokens x 768", format!("{how}\n  Deep"));
            let r = if apart { draw(&h, first); draw(&h, &then) } else { draw(&h, &format!("{first}\n{then}")) };
            assert_eq!(r.problems, vec![], "{how}");
            let b = h.state().board.clone();
            let mut all: Vec<&str> = b.solids().map(|i| i.text.as_str()).collect();
            all.sort();
            assert_eq!(all.iter().map(|t| t.to_lowercase()).collect::<Vec<_>>(), ["deep", "one", "three", "two\ntokens x 768"], "{how}, apart: {apart}");
            assert_eq!(item(&b, "Deep").inside.as_deref(), Some("two"), "{how}, apart: {apart}");
        }
    }
    // The line comes with the way in, if there was none. Another line is another thing.
    let b = board("lines-new", "Two\ninside Two: tokens x 768:\n  Deep");
    assert_eq!((b.items["two"].text.as_str(), b.solids().count()), ("Two\ntokens x 768", 2));
    let b = board("lines-section", "Phase 1: plan\nPhase 1: build:\n  Walls");
    assert_eq!((home(&b, "Walls"), b.solids().count()), ("Phase 1: build".into(), 3));
}

#[test]
fn what_agents_wrote_in_blind_runs_is_understood() {
    // An icon that is not there costs only the icon.
    let h = hub("blind-icon");
    let r = draw(&h, "Trip [cost 3200 EUR]:\n  Flights [x4, cost 145 EUR, icon plane]\n  Train [x4, cost 25 EUR, icon train]\nTrain -> Flights");
    assert!(r.problems.len() == 1 && r.problems[0].1.contains("there is no icon \"train\"") && r.problems[0].1.ends_with("The rest of the line is drawn."), "{:?}", r.problems);
    let b = h.state().board.clone();
    assert_eq!((item(&b, "Flights").icon.as_str(), item(&b, "Train").times, b.arrows().count()), ("send", 4, 1));
    // A place that others have the same inside as is a box, whatever its line looks like.
    for head in ["Hamburg [memory 24 GB]", "Hamburg [memory 24 GB]:", "inside Hamburg [memory 24 GB]:"] {
        let b = board("blind-same", &format!("{head}\n  Balancer -> Web 1, Web 2\n  Web 1 [memory 4 GB]\n  Web 2 [memory 4 GB]\n  Web 1, Web 2 -> Database\nVienna [same as Hamburg]"));
        assert_eq!((item(&b, "Hamburg").kind, item(&b, "Vienna").same.as_deref(), item(&b, "Database").inside.as_deref()), (Kind::Box, Some("hamburg"), Some("hamburg")), "{head}");
        assert_eq!((b.arrows().count(), b.solids().count()), (4, 6), "{head}");
    }
    // Whoever shares it can stand before it, also deeper, in a chain, and in a section.
    let b = board("blind-later", "Part:\n  Two [same as Step, x4] -> End\nStep\ninside Step:\n  Read\n  Deeper [same as Other]\nOther\ninside Other:\n  Far");
    assert_eq!((item(&b, "Two").same.as_deref(), item(&b, "Two").times, item(&b, "Part").kind, item(&b, "Deeper").same.as_deref()), (Some("step"), 4, Kind::Section, Some("other")));
    assert_eq!((item(&b, "Deeper").inside.as_deref(), b.solids().count(), b.arrows().count()), (Some("step"), 8, 1));
    // Without anybody who shares it, it is a section as before, also with numbers.
    let b = board("blind-section", "Hamburg [memory 24 GB]\n  Web 1 [memory 4 GB]");
    assert_eq!((item(&b, "Hamburg").kind, item(&b, "Hamburg").facts.len()), (Kind::Section, 1));
    // A name with a comma that nobody else has is one name.
    let b = board("blind-comma", "A -> Red, green and blue");
    assert_eq!(b.solids().count(), 2);
}
