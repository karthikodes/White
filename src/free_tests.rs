//! Drawing freely (FREE.md): what the reader takes and what it refuses, drawings sent again, places as said, and colours of one's own.

use crate::chalk_tests::{board, item, scribble};
use crate::model::{Board, Item, Kind};
use crate::tests::hub;

const PARCEL: &str = include_str!("../web/tests/parcel.svg");

fn svg(lines: &str) -> String {
    format!("drawing Sketch [at 0,0]:\n{}", lines.lines().map(|l| format!("  {l}\n")).collect::<String>())
}
fn pieces(b: &Board) -> Vec<&Item> {
    b.items.values().find(|i| i.kind == Kind::Drawing).map_or(vec![], |d| b.pieces_of(&d.id))
}
fn picture(b: &Board) -> String {
    crate::draw::svg(b, None, crate::paint::paint("day"), false, std::path::Path::new("/nowhere")).svg
}
/// What is drawn, and all that was said about it.
fn try_(lines: &str) -> (Board, String) {
    let h = hub("free");
    let d = scribble(&h, &svg(lines));
    let b = h.state().board.clone();
    (b, format!("{:?} {:?} {:?} {:?}", d.problems, d.notes, d.report.notes, d.report.refused))
}

#[test]
fn what_is_drawn_stands_where_it_was_said() {
    let (b, said) = try_("<g transform=\"translate(10 20)\"><rect id=\"a\" x=\"1.5\" y=\"2\" width=\"3\" height=\"4\" rx=\"1\" fill=\"#123456\" stroke=\"red\" stroke-width=\"2\"/></g>\n<circle cx=\"50\" cy=\"50\" r=\"5\" fill=\"green\"/>\n<text x=\"50\" y=\"90\" text-anchor=\"middle\" font-size=\"20\" font-weight=\"700\">Hi  there</text>\n<path d=\"M0 0h10v10\" fill=\"none\" stroke=\"blue\"/>");
    let p = pieces(&b);
    assert_eq!(p.iter().map(|i| i.kind).collect::<Vec<_>>(), [Kind::Box, Kind::Box, Kind::Text, Kind::Pen], "{said}");
    assert_eq!((p[0].x, p[0].y, p[0].w, p[0].h, p[0].round), (11.5, 22.0, 3.0, 4.0, Some(1.0)));
    assert_eq!((p[0].fill.as_str(), p[0].line.as_str()), ("#123456", "red 2"));
    assert!((p[2].x + p[2].w / 2.0 - 50.0).abs() < 0.06, "it hangs in the middle: {:?}", p[2]);
    assert_eq!((p[2].text.as_str(), p[2].letters.as_str()), ("Hi  there", "20 700"));
    assert!(p.iter().all(|i| i.exact));
}

#[test]
fn nothing_that_runs_or_reaches_out_gets_in() {
    let bad = "<rect id=\"ok\" width=\"10\" height=\"10\" fill=\"#fff\" onclick=\"alert(1)\" onload=\"x()\"/>\n<script>alert(2)</script>\n<style>@import url(http://evil.test/a.css); rect { fill: red }</style>\n<foreignObject width=\"9\" height=\"9\"><iframe src=\"http://evil.test\"></iframe></foreignObject>\n<use href=\"http://evil.test/x.svg#a\"/>\n<image href=\"http://evil.test/spy.png\" width=\"5\" height=\"5\"/>\n<image href=\"file:///etc/passwd\" width=\"5\" height=\"5\"/>\n<image href=\"../../secret.png\" width=\"5\" height=\"5\"/>\n<image href=\"data:image/svg+xml;base64,PHN2Zy8+\" width=\"5\" height=\"5\"/>\n<image href=\"data:text/html;base64,PHN2Zy8+\" width=\"5\" height=\"5\"/>\n<circle r=\"5\" fill=\"url(http://evil.test/p.svg#a)\"/>\n<a href=\"javascript:alert(3)\"><circle id=\"dot\" r=\"5\" fill=\"#fff\"/></a>\n<animate attributeName=\"x\"/><set/><filter/><mask/><pattern/>\n<text x=\"0\" y=\"9\" fill=\"#fff\" style=\"background:url(javascript:1);fill:expression(1)\">fine</text>";
    let (b, said) = try_(bad);
    let all = format!("{:?}", b.items);
    for word in ["evil", "alert", "javascript", "passwd", "secret", "onclick", "expression", "svg+xml", "text/html", "http"] {
        assert!(!all.contains(word), "{word} in {all}");
    }
    for word in ["script", "foreignObject", "onclick", "use"] {
        assert!(said.contains(word), "nobody was told of {word}: {said}");
    }
    assert!(pieces(&b).iter().any(|i| i.id == "ok") && pieces(&b).iter().any(|i| i.text == "fine"));
    let picture = picture(&b);
    assert!(!picture.contains("evil") && !picture.contains("javascript"));
}

#[test]
fn numbers_depth_and_size_have_an_end() {
    for n in ["NaN", "1e300", "-1e300", "inf", "Infinity", "1e-300", "99999999999", "", "x", "0x10", "1e999999"] {
        for line in [
            format!("<rect x=\"{n}\" y=\"{n}\" width=\"{n}\" height=\"{n}\" fill=\"#fff\"/>"),
            format!("<circle cx=\"{n}\" r=\"{n}\" fill=\"#fff\"/>"),
            format!("<path d=\"M{n} {n}L{n} 4C1 2 3 4 {n} 6A{n} {n} {n} 1 1 5 5z\" stroke=\"#fff\" stroke-width=\"{n}\" stroke-dasharray=\"{n} {n}\"/>"),
            format!("<polygon points=\"{n},{n} 3,4 {n}\" fill=\"#fff\"/>"),
            format!("<g transform=\"scale({n}) rotate({n}) matrix({n} 0 0 {n} {n} 0)\"><rect width=\"5\" height=\"5\" fill=\"#fff\"/></g>"),
            format!("<text x=\"{n}\" y=\"{n}\" font-size=\"{n}\" font-weight=\"{n}\" opacity=\"{n}\" fill=\"#fff\">w</text>"),
            format!("<svg width=\"{n}\" height=\"{n}\" viewBox=\"{n} {n} {n} {n}\"><rect width=\"50%\" height=\"50%\" fill=\"#fff\"/></svg>"),
        ] {
            let (b, said) = try_(&line);
            for i in b.items.values() {
                assert!([i.x, i.y, i.w, i.h, i.opacity].iter().all(|v| v.is_finite() && v.abs() <= crate::model::LIMIT), "{line}: {i:?} {said}");
                assert!(!i.path.contains("NaN") && !i.path.contains("inf") && !i.line.contains("inf"), "{line}: {i:?}");
            }
            picture(&b);
        }
    }
    let deep = |n: usize| format!("{}<rect width=\"5\" height=\"5\" fill=\"#fff\"/>{}", "<g>".repeat(n), "</g>".repeat(n));
    assert_eq!(pieces(&try_(&deep(20)).0).len(), 1);
    assert!(try_(&deep(200)).1.contains("nested deeper") && try_(&deep(100_000)).0.items.is_empty());
    let many = "<rect width=\"5\" height=\"5\" fill=\"#fff\"/>\n".repeat(2500);
    let (b, said) = try_(&many);
    assert!(b.items.is_empty() && said.contains("2000 pieces at most"), "{said}");
    let bomb = "<!DOCTYPE svg [<!ENTITY a \"aaaaaaaaaa\"><!ENTITY b \"&a;&a;&a;&a;&a;&a;&a;&a;\">]>\n<svg><text x=\"0\" y=\"9\">&b;</text></svg>";
    assert!(try_(bomb).0.items.is_empty());
    let (b, _) = try_(&format!("<path d=\"M0 0{}\" stroke=\"#fff\"/>", "L1 1".repeat(200_000)));
    assert!(b.items.values().all(|i| i.path.len() < 1_000_000));
    for broken in ["<rect", "<rect>", "</svg>", "<text>a</rect>", "<rect width=5>", "<<<>>>", "&&&;", "<g><g></g>", "\u{0}\u{1}<rect/>", "<rect id=\"a\" id=\"b\"/>", "<x:rect y:z=\"1\"/>"] {
        try_(broken);
    }
}

#[test]
fn a_drawing_sent_again_changes_only_what_is_new_in_it() {
    let h = hub("free-again");
    scribble(&h, &svg(PARCEL));
    let count = h.state().board.items.len();
    assert!(count > 95, "{count}");
    let again = scribble(&h, &svg(PARCEL));
    assert_eq!((h.state().board.items.len(), again.report.edited.len()), (count, 0));
    // A person moves one piece and rewords another. Then the lines come with a new number.
    let (night, home) = { let s = h.state(); (item(&s.board, "2  Night train").id.clone(), item(&s.board, "Your home").id.clone()) };
    let x = h.state().board.items[&night].x;
    h.person_change(1, 1, &[serde_json::json!({ "set": night, "to": { "x": x + 40.0 } }), serde_json::json!({ "set": home, "to": { "text": "Our home" } })], None);
    scribble(&h, &svg(&PARCEL.replace("420 km", "430 km")));
    let s = h.state();
    assert_eq!(s.board.items.len(), count);
    assert_eq!(s.board.items[&night].x, x + 40.0);
    assert_eq!(s.board.items[&home].text, "Our home");
    assert!(s.board.items.values().any(|i| i.text == "430 km") && !s.board.items.values().any(|i| i.text == "420 km"));
}

#[test]
fn a_piece_has_no_inside_and_a_drawing_is_no_level() {
    let h = hub("free-inside");
    scribble(&h, &svg("<rect id=\"box\" width=\"90\" height=\"40\" fill=\"#fff\"/>"));
    let d = scribble(&h, "inside box:\n  Cellar");
    assert!(!h.state().board.items.values().any(|i| i.inside.as_deref() == Some("box")), "{:?}", d.problems);
}

#[test]
fn places_and_sizes_are_kept_where_somebody_wants_that() {
    let h = hub("exact");
    scribble(&h, "Tiny [exact, at 10,10, 30x12]\nOver [exact, at 15,12, 40x20]");
    let b = h.state().board.clone();
    let (t, o) = (item(&b, "Tiny"), item(&b, "Over"));
    assert_eq!((t.x, t.y, t.w, t.h), (10.0, 10.0, 30.0, 12.0));
    assert_eq!((o.x, o.y, o.w, o.h), (15.0, 12.0, 40.0, 20.0));
}

#[test]
fn a_section_with_a_place_and_no_size_holds_what_is_in_it() {
    let b = board("held", "section Town [at 400,300]:\n  Baker\n  Butcher\n  Baker -> Butcher");
    let s = b.items.values().find(|i| i.kind == Kind::Section).unwrap();
    assert_eq!((s.x, s.y), (400.0, 300.0));
    for w in ["Baker", "Butcher"] {
        assert_eq!(b.parent(&item(&b, w).id).map(|p| p.id.clone()), Some(s.id.clone()), "{w} is outside of its section");
    }
}

#[test]
fn words_can_be_read_on_any_colour() {
    let sun = |c: &str| { let n = |k: usize| { let v = u8::from_str_radix(&c[k..k + 2], 16).unwrap() as f64 / 255.0; if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } }; 0.2126 * n(1) + 0.7152 * n(3) + 0.0722 * n(5) };
    for k in 0..512u32 {
        let c = format!("#{:02x}{:02x}{:02x}", (k & 7) * 36, (k >> 3 & 7) * 36, (k >> 6) * 36);
        for look in ["day", "night", "notebook"] {
            let mut i = Item::new("a", Kind::Box);
            i.fill = c.clone();
            let b = crate::paint::paint(look).body(&i);
            assert_eq!(b.top, c);
            for (t, least) in [(&b.text, 4.5), (&b.second, 4.5)] {
                let (p, q) = (sun(t), sun(&c));
                let much = (p.max(q) + 0.05) / (p.min(q) + 0.05);
                assert!(much >= least, "{t} on {c} in {look}: {much}");
            }
        }
    }
}

/// Things that nobody has placed wait far away while the rest is laid out. None may ever stay out there.
#[test]
fn nothing_stays_where_things_wait_for_their_place() {
    let svg = "<svg viewBox=\"0 0 200 100\">\n<rect x=\"0\" y=\"0\" width=\"1080\" height=\"600\" fill=\"#151518\"/>\n</svg>";
    let drawing = |name: &str, by: usize| { let s = " ".repeat(by); format!("{s}drawing {name}:\n{}", svg.lines().map(|l| format!("{s}  {l}\n")).collect::<String>()) };
    let cases = [
        drawing("A", 0), drawing("A", 0) + &drawing("B", 0), "Shop -> Bank\n".to_string() + &drawing("A", 0), drawing("A", 0) + "Shop -> Bank\n",
        "Room:\n".to_string() + &drawing("A", 2), "Room:\n".to_string() + &drawing("A", 2) + &drawing("B", 2) + "Hall:\n" + &drawing("C", 2),
        "Box [exact, 300x200]\n".into(), "Box [exact, 300x200]\nOther [exact, 30x20]\nShop -> Bank\n".into(), "Room:\n  Box [exact, 300x200]\n".into(), "Room:\n  Box [exact, 300x200]\nHall [right of Room]:\n  Box 2 [exact, 30x20]\n".into(),
        "Box [exact, 300x200]\nNote [below Box]\n".into(), "Shop:\n  Bank\nBox [exact, 300x200] -> Bank\n".into(), drawing("A", 0) + "Under it [below A]\n", "Shop [right of Bank]\nBank [right of Shop]\n".into(),
        "inside Shop:\n".to_string() + &drawing("A", 2), "inside Shop:\n  Box [exact, 300x200]\n".into(),
    ];
    for snug in [false, true] {
        for (k, lines) in cases.iter().enumerate() {
            let h = hub(&format!("free-far-{snug}-{k}"));
            h.state().board.snug = snug;
            let check = |what: &str| {
                let b = h.state().board.clone();
                assert!(!b.items.is_empty());
                for i in b.items.values() {
                    let far = [i.x, i.y].into_iter().chain([i.start, i.end].into_iter().flatten().flatten()).fold(0.0, |a: f64, v| a.max(v.abs()));
                    assert!(far < 20_000.0, "{what}, compact {snug}: {} is at {},{}, {:?}\n{lines}", i.id, i.x, i.y, i.start);
                    if i.kind == Kind::Drawing {
                        assert_eq!((crate::free::origin(i), i.start), ((i.x, i.y), Some([0.0, 0.0])), "{what}: its 0,0 goes along");
                    }
                }
            };
            scribble(&h, lines);
            check("drawn");
            // Once more, and with something new beside it.
            scribble(&h, &format!("{lines}Later\n"));
            check("drawn again");
            h.agent_change(&crate::tests::claude(), "", |b, c| crate::change::tidy(b, &Default::default(), c)).unwrap();
            check("tidied");
        }
    }
}
#[test]
fn the_place_of_a_drawing_needs_no_brackets() {
    let rect = "  <rect width=\"10\" height=\"10\" fill=\"red\"/>\n";
    for snug in [false, true] {
        for (head, name, at) in [("Parcel at 40,60", "Parcel", (40.0, 60.0)), ("Parcel [at 40,60]", "Parcel", (40.0, 60.0)), ("Parcel, at 40, -60.5", "Parcel", (40.0, -60.5)), ("Look at me", "Look at me", (0.0, 0.0)), ("\"Meet at 9,30\"", "Meet at 9,30", (0.0, 0.0))] {
            let h = hub("free-head");
            h.state().board.snug = snug;
            scribble(&h, &format!("drawing {head}:\n{rect}"));
            let b = h.state().board.clone();
            let d = b.items.values().find(|i| i.kind == Kind::Drawing).unwrap();
            assert_eq!((d.text.as_str(), d.x, d.y), (name, at.0, at.1), "{head}");
        }
    }
}
/// Agents forget the colon or write a capital. With SVG below it is meant as a drawing all the same.
#[test]
fn a_drawing_is_known_by_the_svg_below_it() {
    let rect = "<rect width=\"10\" height=\"10\" fill=\"red\"/>";
    for head in ["drawing Sign at 0,0", "drawing Sign [at 0,0]", "Drawing Sign at 0,0:", "Drawing Sign"] {
        for space in ["  ", ""] {
            let h = hub("free-loose");
            scribble(&h, &format!("{head}\n\n{space}{rect}\nShop"));
            let b = h.state().board.clone();
            let d = b.items.values().find(|i| i.kind == Kind::Drawing).unwrap_or_else(|| panic!("{head}"));
            assert_eq!((d.text.as_str(), d.x, d.y, b.pieces_of(&d.id).len()), ("Sign", 0.0, 0.0, 1), "{head}");
            assert_eq!(item(&b, "Shop").kind, Kind::Box);
        }
    }
    // Words that only begin like one stay what they are.
    let h = hub("free-words");
    scribble(&h, "Drawing room\nDrawing conclusions -> Report\ndrawing board:\n  Pen\n");
    let b = h.state().board.clone();
    assert!(b.items.values().all(|i| i.kind != Kind::Drawing));
    item(&b, "Drawing room");
}
/// An empty box in the place of a picture is not what anybody wanted, so it is said.
#[test]
fn a_drawing_with_nothing_below_says_so() {
    let all = |h: &std::sync::Arc<crate::hub::Hub>, lines: &str| {
        let mut r = crate::chalk::Reader::default();
        let mut n = r.number(lines);
        n.extend(r.end());
        h.draw(&crate::tests::claude(), &mut r, n, Default::default())
    };
    for head in ["drawing Sign at 0,0:", "drawing Sign [at 0,0]:"] {
        for more in ["", "Shop\n"] {
            let h = hub("free-empty");
            let d = all(&h, &format!("{head}\n{more}"));
            assert!(format!("{:?} {:?}", d.notes, d.report.notes).contains("no SVG lines below"), "{head} {more} {:?} {:?}", d.notes, d.report.notes);
        }
    }
    let h = hub("free-section");
    let d = all(&h, "drawing board:\n  Pen\n");
    assert!(!format!("{:?}", d.notes).contains("no SVG"), "{:?}", d.notes);
}
/// A place that somebody says is one, on a compact board too.
#[test]
fn what_is_exact_or_has_a_place_stays_there_on_a_compact_board() {
    let h = hub("free-said");
    h.state().board.snug = true;
    scribble(&h, "Box [exact, at 40,50, 300x200]\nShop [at 900,700]\nBank -> Post\nBank -> Quay\ndrawing A [at 500,-300]:\n  <rect width=\"10\" height=\"10\" fill=\"red\"/>\n");
    scribble(&h, "Post -> Harbour");
    let b = h.state().board.clone();
    let at = |t: &str| { let i = item(&b, t); (i.x, i.y) };
    assert_eq!([at("Box"), at("Shop"), at("A")], [(40.0, 50.0), (900.0, 700.0), (500.0, -300.0)]);
    crate::tests::no_overlaps(&b);
}
