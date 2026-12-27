use super::*;
use crate::model::{Item, Kind, Rect};
use std::collections::HashMap;

fn board(file: &str) -> Page {
    let (_, saved) = crate::store::Keeper::open(&std::path::absolute(file).unwrap()).unwrap();
    Page { title: saved.title.clone(), board: saved.board, from: None, files: "/nowhere".into() }
}
/// Every kind of thing at once, some of it nasty.
fn all_kinds(name: &str) -> Page {
    let text = r##"{"format":"board 1","title":"A & B <c>","items":[
      {"id":"h","kind":"text","size":"l","x":0,"y":0,"w":200,"h":30,"text":"First \"part\""},
      {"id":"a","kind":"box","x":0,"y":60,"w":160,"h":56,"text":"Shop & <Co>\nsells **bread** and [more](https://example.com/?a=1&b=2)"},
      {"id":"b","kind":"box","shape":"cylinder","x":300,"y":20,"w":160,"h":90,"text":"Orders","state":"later"},
      {"id":"c","kind":"box","shape":"diamond","x":300,"y":200,"w":180,"h":110,"text":"Paid?","color":"green"},
      {"id":"d","kind":"box","shape":"ellipse","x":600,"y":60,"w":140,"h":60,"text":"مرحبا"},
      {"id":"r1","kind":"arrow","from":"a","to":"b","text":"asks for & gets"},
      {"id":"r2","kind":"arrow","from":"a","to":"c","style":"dashed"},
      {"id":"r3","kind":"arrow","from":"c","to":"a","heads":"none"},
      {"id":"r4","kind":"arrow","from":"b","to":"d","heads":"both"},
      {"id":"free","kind":"arrow","start":[10,900],"end":[200,950]},
      {"id":"n","kind":"note","x":0,"y":400,"w":200,"h":120,"text":"1. One\n2. Two\n[x] Done\n- ==Dot== `code`","meaning":"pain"},
      {"id":"k","kind":"note","x":240,"y":400,"w":200,"h":70,"text":"=1+1","meaning":"task","done":true},
      {"id":"t","kind":"table","x":0,"y":560,"w":400,"h":160,"text":"Prices\nWhat | Cost {green} | Share\nBread \\| rolls | $1,250.50 | 12%\n=cmd() | 007 | -3"},
      {"id":"s","kind":"section","x":-20,"y":760,"w":500,"h":160,"text":"Later: [x]*"},
      {"id":"u","kind":"box","x":0,"y":800,"w":160,"h":56,"text":"In it"},
      {"id":"pen","kind":"pen","x":600,"y":400,"w":60,"h":40,"points":[0,0,20,40,60,10]},
      {"id":"pic","kind":"image","x":600,"y":500,"w":60,"h":40,"src":"0000000000000000.png","text":"Gone"},
      {"id":"in1","kind":"box","inside":"a","x":0,"y":0,"w":160,"h":56,"text":"Deep"},
      {"id":"in2","kind":"box","inside":"a","x":240,"y":0,"w":160,"h":56,"text":"Deeper"},
      {"id":"r5","kind":"arrow","from":"in1","to":"in2","inside":"a"}]}"##;
    let d = std::env::temp_dir().join(format!("white-office-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("all.board.json"), text).unwrap();
    let p = board(d.join("all.board.json").to_str().unwrap());
    std::fs::remove_dir_all(&d).unwrap();
    assert_eq!(p.board.items.len(), 20);
    p
}

/// Reads a zip back, and checks what a strict reader would.
fn parts(zip: &[u8]) -> HashMap<String, Vec<u8>> {
    let n = |at: usize, k: usize| (0..k).fold(0usize, |v, i| v | (zip[at + i] as usize) << (8 * i));
    let end = zip.len() - 22;
    assert_eq!(&zip[end..end + 4], b"PK\x05\x06");
    let (mut at, mut out) = (n(end + 16, 4), HashMap::new());
    for _ in 0..n(end + 10, 2) {
        assert_eq!(&zip[at..at + 4], b"PK\x01\x02");
        let (how, sum, packed, full, long, first) = (n(at + 10, 2), n(at + 16, 4), n(at + 20, 4), n(at + 24, 4), n(at + 28, 2), n(at + 42, 4));
        let name = String::from_utf8(zip[at + 46..at + 46 + long].to_vec()).unwrap();
        assert_eq!(&zip[first..first + 4], b"PK\x03\x04");
        assert_eq!(&zip[first + 30..first + 30 + long], name.as_bytes());
        let body = &zip[first + 30 + long..first + 30 + long + packed];
        let data = if how == 8 { miniz_oxide::inflate::decompress_to_vec(body).unwrap() } else { body.to_vec() };
        assert_eq!((data.len(), crc(&data) as usize), (full, sum), "{name}");
        assert!(out.insert(name, data).is_none());
        at += 46 + long;
    }
    assert_eq!(at, end);
    out
}
/// Every tag closed in its order, no letter that must be written differently, no attribute twice.
fn sound(name: &str, xml: &str) {
    let mut open: Vec<&str> = vec![];
    let mut rest = xml;
    while let Some(at) = rest.find('<') {
        let words = &rest[..at];
        for (k, _) in words.match_indices('&') {
            assert!(["&amp;", "&lt;", "&gt;", "&quot;", "&#"].iter().any(|e| words[k..].starts_with(e)), "{name}: {words}");
        }
        let end = at + rest[at..].find('>').unwrap_or_else(|| panic!("{name}: a tag without an end"));
        let tag = &rest[at + 1..end];
        rest = &rest[end + 1..];
        if tag.starts_with('?') {
            continue;
        }
        assert!(!tag.contains('<'), "{name}: {tag}");
        if let Some(t) = tag.strip_prefix('/') {
            assert_eq!(open.pop(), Some(t), "{name}");
            continue;
        }
        assert_eq!(tag.matches('"').count() % 2, 0, "{name}: {tag}");
        let mut keys: Vec<&str> = tag.split('"').step_by(2).filter_map(|k| k.trim().strip_suffix('=')).map(|k| k.rsplit(' ').next().unwrap()).collect();
        let all = keys.len();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), all, "{name}: {tag}");
        if !tag.ends_with('/') {
            open.push(tag.split([' ', '\n']).next().unwrap());
        }
    }
    assert!(open.is_empty(), "{name}: {open:?}");
}
/// Everything that points somewhere finds something there. Returns the texts.
fn whole(zip: &[u8]) -> HashMap<String, String> {
    let all = parts(zip);
    let texts: HashMap<String, String> = all.iter().filter(|(n, _)| n.ends_with(".xml") || n.ends_with(".rels")).map(|(n, d)| (n.clone(), String::from_utf8(d.clone()).unwrap())).collect();
    texts.iter().for_each(|(n, t)| sound(n, t));
    for (name, links) in texts.iter().filter(|(n, _)| n.ends_with(".rels")) {
        let folder = name.split("_rels/").next().unwrap();
        for l in links.split("<Relationship ").skip(1).filter(|l| !l.contains("External")) {
            let target = l.split("Target=\"").nth(1).unwrap().split('"').next().unwrap();
            let path = match target.strip_prefix("../") {
                Some(t) => format!("{}/{t}", folder.trim_end_matches('/').rsplit_once('/').unwrap().0),
                None => format!("{folder}{target}"),
            };
            assert!(all.contains_key(&path), "{name} points to {path}");
        }
        let of = format!("{folder}{}", name.rsplit('/').next().unwrap().trim_end_matches(".rels"));
        if let Some(text) = texts.get(&of) {
            for used in text.split("\"rId").skip(1) {
                let id = format!("Id=\"rId{}\"", used.split('"').next().unwrap());
                assert!(links.contains(&id), "{of} uses {id}");
            }
        }
    }
    for part in texts["[Content_Types].xml"].split("PartName=\"/").skip(1) {
        assert!(all.contains_key(part.split('"').next().unwrap()));
    }
    texts
}

#[test]
fn every_office_file_is_sound_and_holds_every_word() {
    let mut pages: Vec<Page> = std::fs::read_dir("bench/order").unwrap().map(|f| board(f.unwrap().path().to_str().unwrap())).collect();
    pages.push(all_kinds("sound"));
    for kind in ["docx", "xlsx", "pptx"] {
        for p in &pages {
            let one = whole(&make(kind, std::slice::from_ref(p), &p.title).unwrap());
            let text: String = one.values().cloned().collect();
            for i in p.board.items.values().filter(|i| matches!(i.kind, Kind::Box | Kind::Note)) {
                for w in outline::plain(&outline::line(i.text.split('\n').next().unwrap())).split(' ').filter(|w| !w.is_empty()) {
                    assert!(text.contains(&esc(w)), "{kind} of {}: {w}", p.title);
                }
            }
        }
        whole(&make(kind, &pages, "All").unwrap());
    }
    assert!(make("doc", &pages, "").is_err());
    let none = Page { title: "Empty".into(), board: Board::default(), from: None, files: "/nowhere".into() };
    assert!(make("xlsx", std::slice::from_ref(&none), "").is_err() && make("pptx", std::slice::from_ref(&none), "").is_err());
    whole(&make("docx", &[none], "Empty").unwrap());
}

#[test]
fn boxes_nested_without_end_do_no_harm_and_what_is_left_out_is_said() {
    let mut board = Board::default();
    for n in 0..300 {
        let mut i = Item::new(&format!("b{n}"), Kind::Box);
        (i.w, i.h, i.text, i.inside) = (160.0, 56.0, format!("Box {n}"), (n > 0).then(|| format!("b{}", n - 1)));
        board.items.insert(i.id.clone(), i);
    }
    let p = Page { title: "Nested".into(), board, from: None, files: "/nowhere".into() };
    let md = markdown::write(std::slice::from_ref(&p), "Nested");
    assert!(md.contains("\nBox 63\n") || md.contains("- Box 63\n"));
    assert!(md.contains("236 more inside, deeper than this document goes."), "{}", &md[md.len() - 300..]);
    for kind in ["docx", "xlsx", "pptx", "mmd"] {
        assert!(!make(kind, std::slice::from_ref(&p), "Nested").unwrap().is_empty());
    }
}

#[test]
fn lists_in_word_count_as_on_the_board() {
    let mut board = Board::default();
    for (n, words) in ["1. One\n2. Two\nthen\n1. Again", "Steps\n3. Three\n4. Four"].iter().enumerate() {
        let mut i = Item::new(&format!("n{n}"), Kind::Note);
        (i.y, i.w, i.h, i.text) = (n as f64 * 300.0, 200.0, 160.0, words.to_string());
        board.items.insert(i.id.clone(), i);
    }
    let one = whole(&make("docx", &[Page { title: "Lists".into(), board, from: None, files: "/nowhere".into() }], "Lists").unwrap());
    let numbering = &one["word/numbering.xml"];
    assert!(!numbering.contains("lowerLetter"));
    let starts: Vec<&str> = numbering.split("<w:num w:numId=").skip(2).map(|n| n.split("startOverride w:val=\"").nth(2).unwrap().split('"').next().unwrap()).collect();
    assert_eq!(starts, ["1", "1", "3"]);
    let used: Vec<&str> = one["word/document.xml"].split("<w:numId w:val=\"").skip(1).map(|n| n.split('"').next().unwrap()).filter(|n| *n != "1").collect();
    assert_eq!(used, ["2", "2", "3", "4", "4"]);
    // No point without words above a note that is only a list.
    assert!(!one["word/document.xml"].contains("</w:numPr></w:pPr></w:p>"));
}

#[test]
fn numbers_are_numbers_and_nothing_else_is() {
    let number = excel::as_number;
    for (w, v, f) in [("3", 3.0, "General"), ("-3.5", -3.5, "0.0"), ("7.00", 7.0, "0.00"), ("7.52", 7.52, "0.00"), ("1,204", 1204.0, "#,##0"), ("1,204.5", 1204.5, "#,##0.0"), ("12%", 0.12, "0%"), ("25.80%", 0.258, "0.00%"), ("$8", 8.0, "\"$\"0"), ("$1,250.50", 1250.5, "\"$\"#,##0.00"), ("\u{20AC}3.20", 3.2, "\"\u{20AC}\"0.00"), ("\u{A3} 5", 5.0, "\"\u{A3}\"0"), ("0", 0.0, "General"), ("0.5", 0.5, "0.0")] {
        let (got, how) = number(w).unwrap_or_else(|| panic!("{w}"));
        assert!((got - v).abs() < 1e-9 && how == f, "{w}: {got} {how}");
    }
    for w in ["007", "", "-", "$", "1,20", "1,2045", "+49 30 123", "2026-12-25", "3 boxes", "1.2.3", ".5", "1.", "12345678901234567", "=1+1", "NaN", "inf", "1e5", "0x10", "$5%"] {
        assert_eq!(number(w), None, "{w}");
    }
    let x = whole(&make("xlsx", &[all_kinds("numbers")], "x").unwrap());
    let all: String = x.values().cloned().collect();
    // Never something that Excel would work out.
    assert!(!all.contains("<f>"));
    for w in [">=1+1<", ">=cmd()<", "<v>1250.5</v>", "<v>0.12</v>", ">007<", "<v>-3</v>", "formatCode=\"&quot;$&quot;#,##0.00\""] {
        assert!(all.contains(w), "{w}");
    }
    assert!(x["xl/workbook.xml"].contains("name=\"Prices\""));
}

/// What a line of Office with these corners looks like, as the standard says it is drawn.
fn drawn_by_office(shape: &str, turn: &str, area: &Rect) -> Vec<(f64, f64)> {
    let n: usize = shape.split("bentConnector").nth(1).map_or(1, |s| s[..1].parse().unwrap());
    let adj: Vec<f64> = shape.split("fmla=\"val ").skip(1).map(|s| s.split('"').next().unwrap().parse::<f64>().unwrap() / 100_000.0).collect();
    let local: Vec<(f64, f64)> = match n {
        1 => vec![(0.0, 0.0), (1.0, 1.0)],
        2 => vec![(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)],
        3 => vec![(0.0, 0.0), (adj[0], 0.0), (adj[0], 1.0), (1.0, 1.0)],
        4 => vec![(0.0, 0.0), (adj[0], 0.0), (adj[0], adj[1]), (1.0, adj[1]), (1.0, 1.0)],
        _ => vec![(0.0, 0.0), (adj[0], 0.0), (adj[0], adj[1]), (adj[2], adj[1]), (adj[2], 1.0), (1.0, 1.0)],
    };
    let quarter = turn.split("rot=\"").nth(1).map_or(0, |r| r.split('"').next().unwrap().parse::<i64>().unwrap() / 5_400_000);
    let (w, h) = if quarter % 2 == 1 { (area.h, area.w) } else { (area.w, area.h) };
    local
        .into_iter()
        .map(|(x, y)| {
            // Flipped first, then turned with the clock around the middle.
            let (x, y) = (if turn.contains("flipH") { 1.0 - x } else { x }, if turn.contains("flipV") { 1.0 - y } else { y });
            let (mut x, mut y) = ((x - 0.5) * w, (y - 0.5) * h);
            for _ in 0..quarter {
                (x, y) = (-y, x);
            }
            (area.cx() + x, area.cy() + y)
        })
        .collect()
}
#[test]
fn arrows_with_corners_are_the_same_in_office_whichever_way_they_go() {
    let mut seen = [0; 7];
    let mut roll = 7u64;
    let mut dice = |n: u64| {
        roll = roll.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (roll >> 33) % n
    };
    for _ in 0..20_000 {
        let (mut p, mut flat) = (vec![(dice(900) as f64, dice(900) as f64)], dice(2) == 0);
        for _ in 0..1 + dice(5) {
            let l = p[p.len() - 1];
            let to = dice(900) as f64;
            p.push(if flat { (to, l.1) } else { (l.0, to) });
            flat = !flat;
        }
        // Steps of no length are taken out before.
        if p.windows(2).any(|w| w[0] == w[1]) {
            continue;
        }
        let Some((shape, turn)) = slides::bent(&p) else { continue };
        let (a, b) = (p[0], p[p.len() - 1]);
        let area = Rect::new(a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs());
        let got = drawn_by_office(&shape, &turn, &area);
        seen[got.len()] += 1;
        assert_eq!(got.len(), p.len(), "{p:?}");
        for (g, w) in got.iter().zip(&p) {
            assert!((g.0 - w.0).abs() < 0.1 && (g.1 - w.1).abs() < 0.1, "{p:?}\n{got:?}\n{shape} {turn}");
        }
    }
    assert!(seen[2..].iter().all(|n| *n > 500), "{seen:?}");
}

/// A page as people draw it: sections one under the other, and a table among them that stands loose.
fn shop() -> Page {
    let mut board = Board::default();
    let mut put = |id: &str, kind: Kind, r: [f64; 4], text: &str, inside: Option<&str>| {
        let mut i = Item::new(id, kind);
        (i.x, i.y, i.w, i.h, i.text, i.inside, i.z) = (r[0], r[1], r[2], r[3], text.into(), inside.map(str::to_string), board.items.len() as i64);
        board.items.insert(id.into(), i);
    };
    // Made in another order than they stand.
    put("t", Kind::Table, [0.0, 600.0, 300.0, 160.0], "Where it stands\nWhat | Goal\nCost | 7.00", None);
    put("s3", Kind::Section, [340.0, 610.0, 300.0, 150.0], "Next", None);
    put("open", Kind::Note, [360.0, 640.0, 200.0, 80.0], "Order tins", None);
    put("s1", Kind::Section, [0.0, 0.0, 400.0, 120.0], "In short", None);
    put("goal", Kind::Box, [20.0, 30.0, 160.0, 60.0], "Goal", None);
    put("s2", Kind::Section, [0.0, 200.0, 1200.0, 120.0], "How it works", None);
    for (k, (id, name)) in [("z", "Checkout"), ("y", "Roastery"), ("x", "Riders")].iter().enumerate() {
        put(id, Kind::Box, [20.0 + 300.0 * k as f64, 230.0, 160.0, 60.0], name, None);
        put(&format!("in-{id}"), Kind::Box, [0.0, 0.0, 160.0, 60.0], &format!("In {name}"), Some(id));
    }
    put("better", Kind::Box, [320.0, 420.0, 160.0, 60.0], "Taste it", None);
    put("loose", Kind::Note, [0.0, 900.0, 200.0, 80.0], "Written later", None);
    for (id, f, t) in [("a1", "z", "y"), ("a2", "y", "x"), ("a3", "better", "y")] {
        let mut a = Item::new(id, Kind::Arrow);
        (a.from, a.to) = (Some(f.into()), Some(t.into()));
        board.items.insert(id.into(), a);
    }
    Page { title: "Coffee".into(), board, from: None, files: "/nowhere".into() }
}
#[test]
fn a_document_follows_the_page_and_each_picture_holds_only_its_own() {
    let p = shop();
    let md = markdown::write(std::slice::from_ref(&p), "Coffee");
    let at = |w: &str| md.find(w).unwrap_or_else(|| panic!("{w}\n{md}"));
    let all = ["## In short", "## How it works", "### Checkout", "### Roastery", "### Riders", "Taste it", "## Where it stands", "## Next", "Written later"].map(at);
    assert!(all.is_sorted(), "{all:?}\n{md}");
    // What stands loose after a section is set apart from it.
    assert_eq!(md.matches("\n---\n").count(), 2);
    let names: Vec<String> = outline::order(&p.board, None).iter().filter(|i| i.inside.is_some()).map(|i| i.text.clone()).collect();
    assert_eq!(names, ["In Checkout", "In Roastery", "In Riders"]);
    // The table and the small section beside it share a slide, and give it its name.
    let titles: Vec<String> = contents("pptx", std::slice::from_ref(&p), "Coffee").into_iter().map(|t| t.1).collect();
    assert_eq!(titles.iter().filter(|t| *t == "Coffee").count(), 1, "{titles:?}");
    assert!(titles.iter().any(|t| t.starts_with("Where it stands, Next")), "{titles:?}");
    let parts = outline::read(std::slice::from_ref(&p), "Coffee");
    let flow = parts[0].parts.iter().flat_map(|q| &q.blocks).find_map(|b| if let outline::Block::Flow { ids, .. } = b { Some(ids.clone()) } else { None }).unwrap();
    let drawn = word::only(&p.board, &flow);
    let mut held: Vec<&str> = drawn.items.keys().map(String::as_str).collect();
    held.sort();
    // Neither the section around them nor the arrow that comes from elsewhere.
    assert_eq!(held, ["a1", "a2", "x", "y", "z"]);
}

#[test]
fn a_flow_is_told_from_its_beginning_and_a_ring_from_its_corner() {
    let mut b = Board::default();
    for (id, x, y) in [("b", 200.0, 0.0), ("a", 0.0, 60.0), ("c", 400.0, 0.0), ("d", 400.0, 120.0), ("e", 0.0, 300.0)] {
        let mut i = Item::new(id, Kind::Box);
        (i.x, i.y, i.w, i.h, i.text) = (x, y, 120.0, 50.0, id.to_uppercase());
        b.items.insert(id.into(), i);
    }
    let join = |b: &mut Board, f: &str, t: &str, words: &str| {
        let mut i = Item::new(&format!("{f}{t}"), Kind::Arrow);
        (i.from, i.to, i.text) = (Some(f.into()), Some(t.into()), words.into());
        b.items.insert(i.id.clone(), i);
    };
    join(&mut b, "a", "b", "orders");
    join(&mut b, "b", "c", "");
    join(&mut b, "b", "d", "");
    let told = |b: &Board| outline::chains(b, &outline::reading(b.solids().filter(|i| i.id != "e").collect()));
    assert_eq!(told(&b), ["A (orders) \u{2192} B \u{2192} C, D"]);
    let order: String = outline::along(&b, &outline::reading(b.solids().collect())).iter().map(|i| i.id.as_str()).collect();
    assert_eq!(order, "abcde");
    join(&mut b, "d", "a", "");
    assert_eq!(told(&b), ["A (orders) \u{2192} B \u{2192} C", "B \u{2192} D \u{2192} A"]);
}

#[test]
fn markdown_and_mermaid_say_the_same_as_the_board() {
    let p = all_kinds("markdown");
    let md = markdown::write(std::slice::from_ref(&p), &p.title);
    for w in ["# A & B \\<c>\n", "\n## First \"part\"\n", "(asks for & gets) \u{2192} Orders", "\u{2194} مرحبا", "[more](https://example.com/?a=1&b=2)", "**bread**", "| Bread \\| rolls | $1,250.50 | 12% |", "\n### Shop & \\<Co>\n", "- Deep \u{2192} Deeper\n", "- [x] =1+1\n", "- **Pain:**\n  1. One\n  2. Two\n  - [x] ~~Done~~\n"] {
        assert!(md.contains(w), "{w}\n{md}");
    }
    for f in ["delivery", "parcel", "bakery"] {
        let b = board(&format!("bench/order/{f}.board.json")).board;
        let chart = markdown::mermaid(&b, None);
        let boxes = chart.lines().map(str::trim_start).filter(|l| l.starts_with("subgraph ") || l.starts_with('n') && l.split_once(['[', '(', '{']).is_some_and(|(id, _)| !id.contains(' '))).count();
        assert_eq!(boxes, b.solids().filter(|i| i.kind != Kind::Legend && i.kind != Kind::Pen).count(), "{f}\n{chart}");
        assert_eq!(chart.lines().filter(|l| l.trim() == "end").count(), chart.matches("subgraph ").count());
        assert_eq!(chart.lines().filter(|l| ["-->", "---", "-.->", "-.-"].iter().any(|a| l.contains(a))).count(), b.arrows().filter(|a| a.from.is_some() && a.to.is_some()).count());
    }
}

#[test]
fn dates_and_sums_are_right() {
    assert_eq!(crc(b"123456789"), 0xCBF4_3926);
    assert_eq!([0, 59, 19_782, 20_812].map(date), [(1970, 1, 1), (1970, 3, 1), (2024, 2, 29), (2026, 12, 25)]);
}

/// The cells of a sheet, by their names.
fn cells(sheet: &str) -> HashMap<String, String> {
    let doc = resvg::usvg::roxmltree::Document::parse(sheet).unwrap();
    doc.descendants().filter(|n| n.has_tag_name("c") || n.tag_name().name() == "c").map(|c| {
        let of = |tag: &str| c.descendants().find(|n| n.tag_name().name() == tag).and_then(|n| n.text()).unwrap_or("").to_string();
        (c.attribute("r").unwrap().to_string(), if c.attribute("t").is_some() { of("t") } else { of("v") })
    }).collect()
}
#[test]
fn charts_are_real_ones_whose_numbers_are_the_ones_in_their_sheets() {
    let ten = crate::chart_tests::TEN.iter().map(|(style, goal, text)| { let mut i = crate::chart_tests::table(style, text); i.goal = (*goal).into(); i });
    let (mut seen, mut empty) = (0, 0);
    let drawn = crate::echarts_tests::TEN.iter().map(|(style, text, with)| { let mut i = crate::chart_tests::table(style, text); i.with = (*with).into(); i });
    for (n, mut i) in ten.chain(drawn).chain(crate::chart_tests::random_charts(60)).enumerate() {
        i.id = "t".into();
        (i.w, i.h) = crate::plot::usual(&i);
        let page = Page { title: "One".into(), board: Board { items: [(i.id.clone(), i.clone())].into(), ..Default::default() }, from: None, files: "/nowhere".into() };
        for kind in ["pptx", "docx", "xlsx"] {
            let file = make(kind, std::slice::from_ref(&page), "One").unwrap();
            let texts = whole(&file);
            let Some((name, chart)) = texts.iter().find(|(name, _)| name.contains("/charts/chart1.xml") && !name.ends_with(".rels")) else {
                assert!(!chart::real(&i), "{kind}: {}", i.text);
                // What ECharts draws is a picture there, except in a workbook, which has the numbers.
                assert!(!crate::echarts::is(&i) || kind == "xlsx" || texts.values().any(|t| t.contains("media/image1.png")), "{kind}: {}", i.text);
                empty += 1;
                continue;
            };
            let numbers = if kind == "xlsx" { cells(&texts["xl/worksheets/sheet1.xml"]) } else {
                let folder = name.split('/').next().unwrap();
                cells(&whole(&parts(&file)[&format!("{folder}/embeddings/numbers1.xlsx")])["xl/worksheets/sheet1.xml"])
            };
            // What a chart says it has from a cell is in that cell.
            let doc = resvg::usvg::roxmltree::Document::parse(chart).unwrap();
            for r in doc.descendants().filter(|n| matches!(n.tag_name().name(), "strRef" | "numRef")) {
                let of = |tag: &str| r.descendants().find(|n| n.tag_name().name() == tag).unwrap();
                let (_, range) = of("f").text().unwrap().rsplit_once('!').unwrap();
                let range = range.replace('$', "");
                let first = range.split(':').next().unwrap();
                let letters: String = first.chars().take_while(char::is_ascii_alphabetic).collect();
                let row: usize = first[letters.len()..].parse().unwrap();
                for p in r.descendants().filter(|n| n.tag_name().name() == "pt") {
                    let at = format!("{letters}{}", row + p.attribute("idx").unwrap().parse::<usize>().unwrap());
                    let (said, there) = (p.descendants().find(|n| n.tag_name().name() == "v").and_then(|n| n.text()).unwrap_or(""), numbers.get(&at).map_or("", String::as_str));
                    assert_eq!(said, there, "{kind} {n}, {at}: {}", i.text);
                    seen += 1;
                }
            }
            // Every colour is one, and nothing is drawn that is no number.
            assert!(!chart.contains("NaN") && !chart.contains("inf<"), "{chart}");
        }
    }
    assert!(seen > 3_000 && empty < 90, "{seen} {empty}");
}

#[test]
fn a_waterfall_is_worked_out_by_its_sheet() {
    let i = crate::chart_tests::table("waterfall", "Profit\nSales | $900\nBeans | -$320\n= Gross |\nPay | -$700\nGrant | $60\n= Left |");
    let d = chart::data(&i).unwrap();
    let said = |c: &excel::Cell| match c { excel::Cell::Words(t) => t.clone(), excel::Cell::Number(v, f) => format!("{v} {f}"), excel::Cell::Sum(f, v, _) => format!("={f} {v}"), excel::Cell::None => String::new() };
    let row = |n: usize| d.rows[n].iter().map(said).collect::<Vec<_>>().join(" | ");
    assert_eq!(row(0), " | Profit | Level | Foot | Sum | Up | Down | Up below zero | Down below zero | Top");
    assert!(row(1).starts_with("Sales | 900 \"$\"0 | =B2 900"), "{}", row(1));
    assert!(row(3).starts_with("Gross | =C3 580 | =B4 580"), "{}", row(3));
    assert!(row(4).starts_with("Pay | -700 \"$\"0 | =C4+B5 -120 | =MAX(0,MIN(C4,C5))+MIN(0,MAX(C4,C5)) 0 | 0 \"$\"0 | "), "{}", row(4));
    assert!(row(4).contains("=IF(B5<0,MAX(0,C4)-MAX(0,C5),0) 580") && row(4).contains("=IF(B5<0,MIN(0,C5)-MIN(0,C4),0) -120"), "{}", row(4));
}

#[test]
fn mermaid_draws_what_it_can_and_a_page_with_more_stays_a_flowchart() {
    let page = |items: Vec<Item>| Board { items: items.into_iter().enumerate().map(|(k, mut i)| { i.id = format!("i{k}"); (i.id.clone(), i) }).collect(), ..Default::default() };
    let t = crate::chart_tests::table;
    let mut sales = t("columns", "Sales\n | Bags\nJan | 210\nFeb | 1,248");
    sales.goal = "350".into();
    assert_eq!(markdown::mermaid(&page(vec![sales.clone()]), None), "xychart-beta\n  title \"Sales\"\n  x-axis [\"Jan\", \"Feb\"]\n  y-axis \"Bags\"\n  bar [210, 1248]\n  line [350, 350]\n");
    assert_eq!(markdown::mermaid(&page(vec![t("ring", "Pay\nShop | 30%\nBar \"B\" | 70%")]), None), "pie showData title Pay\n  \"Shop\" : 30\n  \"Bar 'B'\" : 70\n");
    assert_eq!(markdown::mermaid(&page(vec![t("sankey", "Beans\nFrom | To | Bags\nPeru | Shop, web | 1,200")]), None), "sankey-beta\n\n\"Peru\",\"Shop, web\",1200\n");
    // Mermaid has no steps, no gaps and nothing side by side.
    for other in [t("waterfall", "A\nSales | 9\nPay | -3"), t("columns", "A\n | X | Y\nJan | 1 | 2"), t("line", "A\nJan | 1\nFeb | \nMar | 3")] {
        assert!(markdown::mermaid(&page(vec![other]), None).starts_with("flowchart"));
    }
    assert!(markdown::mermaid(&page(vec![sales, Item::new("b", Kind::Box)]), None).starts_with("flowchart"));
    let md = markdown::write(&[Page { title: "One".into(), board: page(vec![t("waterfall", "Profit\nSales | 9\nPay | -3\n= Left |")]), from: None, files: "/nowhere".into() }], "One");
    assert!(md.contains("| Pay | -3 |\n| Left | 6 |"), "{md}");
}

/// Where each chart and each of its words is on a slide, in thousandths of its width.
fn placed(slide: &str) -> Vec<(String, [i64; 4])> {
    slide.split("<p:graphicFrame>").skip(1).map(|f| {
        let of = |a: &str| f.split(&format!("{a}=\"")).nth(1).unwrap().split('"').next().unwrap().to_string();
        let n = |a: &str| of(a).parse::<i64>().unwrap() / 12_192;
        (of("name"), [n(" x"), n(" y"), n("cx"), n("cy")])
    }).collect()
}
#[test]
fn charts_fill_their_slides_and_no_name_is_said_twice() {
    let t = crate::chart_tests::table;
    let page = |title: &str, items: Vec<(f64, f64, Item)>| Page { title: title.into(), board: Board { items: items.into_iter().enumerate().map(|(k, (x, y, mut i))| {
        i.id = format!("i{k}");
        (i.x, i.y) = (x, y);
        if i.kind == Kind::Table { (i.w, i.h) = crate::plot::usual(&i); }
        (i.id.clone(), i)
    }).collect(), ..Default::default() }, from: None, files: "/nowhere".into() };
    let one = |name: &str| t("columns", &format!("{name}\nJan | 3\nFeb | 5"));
    let slides = |p: &Page| { let x = whole(&make("pptx", std::slice::from_ref(p), &p.title).unwrap()); (1..).map_while(|k| x.get(&format!("ppt/slides/slide{k}.xml")).cloned()).collect::<Vec<_>>() };
    // Alone, and called as the slide: from edge to edge, and without its name.
    let alone = page("Sales", vec![(0.0, 0.0, one("Sales"))]);
    let s = slides(&alone);
    assert_eq!(s.len(), 1);
    let at = &placed(&s[0])[0].1;
    assert!(at[0] == 45 && (at[2] - 908).abs() < 3 && (at[3] - 439).abs() < 3, "{at:?}");
    assert!(whole(&make("pptx", &[alone], "Sales").unwrap())["ppt/charts/chart1.xml"].contains("autoTitleDeleted val=\"1\""));
    assert!(whole(&make("pptx", &[page("Shop", vec![(0.0, 0.0, one("Sales"))])], "Shop").unwrap())["ppt/charts/chart1.xml"].contains("<a:t>Sales</a:t>"));
    // Rows of three, one and five. The slides go by the name of the page, and one chart alone by its own.
    let mut all: Vec<(f64, f64, Item)> = (0..3).map(|k| (k as f64 * 500.0, 0.0, one(&format!("A{k}")))).collect();
    all.push((0.0, 400.0, one("Alone")));
    all.extend((0..5).map(|k| (k as f64 * 500.0, 800.0, one(&format!("B{k}")))));
    let p = page("Year", all);
    let names: Vec<String> = slides::plan(std::slice::from_ref(&p), "Year").into_iter().map(|s| s.title).collect();
    assert_eq!(names, ["Year", "Year, 2", "Alone", "Year, 3", "Year, 4", "B4"]);
    let s = slides(&p);
    assert_eq!(s[1..].iter().map(|s| placed(s).len()).collect::<Vec<_>>(), [3, 1, 2, 2, 1]);
    for s in &s[1..] {
        let at = placed(s);
        assert!(at.iter().all(|a| (a.1[3] - 439).abs() < 3), "{at:?}");
        assert!(at[0].1[0] == 45 && (at.last().unwrap().1[0] + at.last().unwrap().1[2] - 953).abs() < 4, "{at:?}");
        assert!(at.windows(2).all(|w| w[0].1[0] + w[0].1[2] < w[1].1[0]));
    }
    // Beside something else a chart stays where it is.
    let mut b = Item::new("b", Kind::Box);
    (b.w, b.h, b.text) = (160.0, 56.0, "Shop".into());
    let s = slides(&page("Mix", vec![(0.0, 0.0, one("Sales")), (500.0, 0.0, b)]));
    assert!(placed(&s[0])[0].1[2] < 700);
}

#[test]
fn a_document_says_how_often_something_is_there() {
    let mut p = all_kinds("times");
    p.board.items.get_mut("b").unwrap().set("times", &serde_json::json!(6)).unwrap();
    assert!(markdown::mermaid(&p.board, None).contains("[(\"Orders \u{d7}6\")]"));
    let text = String::from_utf8(make("md", &[p], "T").unwrap()).unwrap();
    assert!(text.contains("Orders \u{d7}6"), "{text}");
}

/// What stands at the right of a name, in a disc or in a heading goes along into documents.
#[test]
fn documents_leave_nothing_out() {
    let h = crate::compact_tests::fresh("compact-office");
    crate::chalk_tests::scribble(&h, "# Ovens: which one [cost 40 euro]\nClay oven [2.4 GB, only in summer, 2022]:\n  Price [9,400 euro]\n  Ready [tomorrow, maybe later]\n  - A note\n  ! It is loud\nHeat [compare]:\n  | Oak | 35.20 | 37.40 |\n  | Pine | 31.05 | 30.45 |\nFire -> Floor: with care\n");
    let b = h.state().board.clone();
    let page = || super::Page { title: "Ovens".into(), board: b.painted().into_owned(), from: None, files: h.files() };
    for kind in ["md", "docx", "pptx"] {
        let made = super::make(kind, &[page()], "Ovens").unwrap();
        let all = if kind == "md" { String::from_utf8(made).unwrap() } else { whole(&made).into_values().collect::<Vec<_>>().join("\n") };
        for words in ["9,400 euro", "tomorrow", "maybe later", "2.4 GB", "only in summer", "2022", "It is loud", "with care", "40 euro"] {
            assert!(all.contains(words), "{kind}: {words}");
        }
        assert!(kind != "pptx" || all.contains(">-2.20<") && !all.contains("graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/chart\""));
    }
}
