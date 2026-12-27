//! The compact way (COMPACT.md): nothing lies on anything, everything fills its row, words can be read in every palette, what a person has
//! put somewhere stays there, and the page draws the same.

use crate::chalk::{Show, write};
use crate::chalk_tests::{item, scribble};
use crate::hub::Hub;
use crate::model::{Board, Item, Kind, Rect, Style};
use crate::paint::{Paint, contrast, mix};
use crate::tests::{claude, hub, no_overlaps};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;

pub const PARCEL: &str = include_str!("../web/tests/parcel.chalk");
const WEEK: &str = "# The week before the move: What happens when [boxes 42, days 6]\nMonday:\n  Pack the kitchen: all but two plates [Sam]\n  Call the electrician [Mira]\nTuesday:\n  Books and records: small boxes, they get heavy [Sam]\n  Take the plants to grandma [Mira]\nWednesday:\n  ! The lift is broken until noon\n  Sell the old sofa [Sam]\nThursday:\n  Bedrooms: leave the beds for last [both]\n  Pay the last rent [Mira]\nFriday:\n  The van comes at eight [both]\n  Load, drive, unload [both]\n  Pizza [icon food]\nSaturday:\n  Clean the old flat [Sam]\n  Hand over the keys [icon key, Mira]\nStill open:\n  ? Who takes the cat for the day\n  ? Do we need a second van\n  [ ] Change the address at the bank\n";
const NETWORK: &str = "# The servers behind the shop\nBrowser [icon globe] -> Load balancer\nLoad balancer -> Web 1\nLoad balancer -> Web 2\nLoad balancer -> Web 3\nWeb 1 -> API\nWeb 2 -> API\nWeb 3 -> API\nAPI -> Orders [db]\nAPI -> Products [db]\nAPI -> Cache: first look here\nAPI -> Mail queue -> Mail worker\nOrders -> Backup: every night\nProducts -> Backup\n";
const OVENS: &str = "# Three ovens: heat and price\nHeat in degrees, higher is better:\n  | Oven | Stone | Steel | Clay |\n  | Ours (new) | 410 | 380 | 402 |\n  | Old one | 390 | 384 | not told |\n  | Loan | 401 | 350 | 377 |\nHow each does it:\n  | Oven | Fire | Floor | Door |\n  | Ours (new) | gas 4 kW | stone | glass |\n  | Old one | wood | stone 3 cm | none |\n  | Loan | gas 6 kW | steel | iron |\nAgainst last year:\n  | Month | Bread | Change |\n  | May | 210 | +12 |\n  | June | 190 | -8 |\n  | July | 260 | +31 |\n- The new one needs an hour\n- The loan goes back in May\n- Clay cracks when it is wet\nSold [chart]:\n  | May | 21 |\n  | June | 19 |\n  | July | 26 |\n= Keep the new one\n";
const BOARDS: [&str; 7] = [PARCEL, WEEK, NETWORK, OVENS, ALLOTMENT, CHECKOUT, BAKERIES];
const CHECKOUT: &str = "Checkout:
  Browser -> Shop: sends order
  Shop -> Bank: charge the card
  Bank -> Shop: answer in 2 to 40 s
  Shop -> Save order and mail
What goes wrong:
  - Something that is long enough to need its room
  - Something else that is long enough as well
Kitchen -> Cellar: bring up the flour for tomorrow
Cellar -> Kitchen: empty crates, only on Sundays
Cellar -> Bank: 4 kg
";
const BAKERIES: &str = "# Six bakeries: how each one works
Mill Lane: sold out by ten [40 people]
Harbour: always some left [12 people]
Station: early and late [9 people]
Old Town: the best rolls [21 people]
Hill: small and dear [3 people]
Park: only in summer [5 people]
| Bakery | Loaves |
| Mill Lane | 900 |
| Harbour | 410 |
inside Mill Lane:
  # Mill Lane: three ovens and a cellar [bread 900 a day, since 1920]
  Dough -> Oven -> Shop
  ! No room for a fourth oven
inside Harbour:
  Mixer -> Stove
inside Hill:
  One table
";
const ALLOTMENT: &str = "# Allotment
January:
  [ ] Order seeds
February:
  [ ] Mend the shed
  [ ] Sharpen the spade
March:
  [ ] Dig
April:
  Open day [12 April]
May:
  [ ] Plant beans
January -> February -> March: no frost
March -> April -> May
Pump [memory size not told]: in the well
Plot [price unknown, 2024]
";

/// A board that begins now.
pub fn fresh(name: &str) -> Arc<Hub> {
    let h = hub(name);
    h.state().board.snug = true;
    h
}
fn drawn(name: &str, lines: &str) -> Board {
    let h = fresh(name);
    let d = scribble(&h, lines);
    assert_eq!(d.problems, [], "{lines}");
    h.state().board.clone()
}
/// Everything has a place of its own, sections hold what is in them, and words fit.
fn neat(b: &Board, about: &str) {
    no_overlaps(b);
    for i in b.solids().filter(|i| i.kind != Kind::Pen) {
        assert!(i.h + 0.6 >= crate::look::height_for(i), "{} is too low for its words: {} and {}\n{about}", i.id, i.h, crate::look::height_for(i));
        if let Some(p) = b.parent(&i.id) {
            assert!(p.rect().grow(0.5).contains(&i.rect()), "{} sticks out of {}\n{about}", i.id, p.id);
            assert!(i.y >= p.y + crate::snug::title(p).bottom() - p.y - 0.5, "{} lies on the name of {}\n{about}", i.id, p.id);
        }
    }
}

/// All words of a picture, and where they stand on the board.
fn words_of(b: &Board) -> Vec<(String, Rect)> {
    use resvg::usvg::{Group, Node};
    fn collect(g: &Group, out: &mut Vec<(String, Rect)>) {
        for n in g.children() {
            match n {
                Node::Group(g) => collect(g, out),
                Node::Text(t) => {
                    let (r, words) = (t.abs_bounding_box(), t.chunks().iter().map(|c| c.text()).collect::<String>());
                    if !words.trim().is_empty() { out.push((words, Rect::new(r.x() as f64, r.y() as f64, r.width() as f64, r.height() as f64))) }
                }
                _ => {}
            }
        }
    }
    let p = crate::draw::svg(b, None, crate::paint::of(b, "day"), true, Path::new("/nowhere"));
    let mut all = vec![];
    collect(crate::draw::tree(&p.svg).unwrap().root(), &mut all);
    all.iter_mut().for_each(|t| (t.1.x, t.1.y) = (t.1.x + p.area.x, t.1.y + p.area.y));
    all
}
/// In the picture itself: no word touches another one, and none leaves the thing it stands in.
fn words_apart(b: &Board, about: &str) {
    let b = &b.level(&b.tree(), None);
    let all = words_of(b);
    assert!(all.len() >= b.solids().filter(|i| !i.text.trim().is_empty()).count(), "{about}");
    for (k, (words, r)) in all.iter().enumerate() {
        for (other, o) in &all[k + 1..] {
            let (w, h) = (r.right().min(o.right()) - r.x.max(o.x), r.bottom().min(o.bottom()) - r.y.max(o.y));
            assert!(w < 1.0 || h < 2.5, "\"{words}\" and \"{other}\" touch: {r:?} {o:?}\n{about}");
        }
        // The smallest thing its middle is in.
        let holder = b.solids().filter(|i| i.rect().contains(&Rect::new(r.cx(), r.cy(), 0.1, 0.1))).min_by(|a, b| (a.w * a.h).total_cmp(&(b.w * b.h)));
        // How often something is there stands on its corner.
        if let Some(i) = holder.filter(|_| !words.starts_with('\u{d7}')).filter(|_| !b.arrows().any(|a| a.text == *words)) {
            let e = crate::look::outer(i).grow(1.0);
            assert!(r.x >= e.x && r.right() <= e.right() && r.y >= e.y - 2.0 && r.bottom() <= e.bottom() + 1.0, "\"{words}\" leaves {}: {r:?} {e:?}\n{about}", i.id);
        }
    }
}
/// Every word of every line is in the picture of some level, or the answer says that it is not.
fn nothing_lost(h: &Hub, lines: &str) -> Vec<String> {
    let mut said = String::new();
    let plain = |t: &str| t.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect::<String>();
    let whole = |t: &str| plain(t).replace(' ', "");
    let b = h.state().board.clone();
    let tree = b.tree();
    let sums = crate::facts::sums(&b);
    for l in b.levels() {
        let mut one = b.level(&tree, l.as_deref());
        one.sums = sums.clone();
        words_of(&one).iter().for_each(|t| { said += &t.0; said.push('\n') });
    }
    said += &h.state().title;
    let (tokens, all) = (plain(&said).split_whitespace().map(str::to_string).chain(said.split_whitespace().map(whole)).collect::<std::collections::HashSet<_>>(), whole(&said));
    // The numbers of a chart are drawn, and along a line not every name stands.
    let charts: Vec<(bool, String)> = b.items.values().filter(|i| i.kind == Kind::Table && crate::chart::is(i)).map(|i| (crate::chart::read(i).kind == Style::Line, i.text.clone())).collect();
    let drawn = |l: &str| l.starts_with('|').then(|| charts.iter().find(|c| c.1.contains(l.trim_matches(['|', ' '])))).flatten();
    let mut lost = vec![];
    for l in lines.lines().map(str::trim) {
        if l.is_empty() || l.starts_with("remove ") || l.starts_with("inside ") || l.starts_with("[palette") || l.contains("] means ") || l.starts_with("drawing ") { continue }
        let l = l.split_once(" => ").map_or(l, |r| r.1);
        if drawn(l).is_some_and(|c| c.0) { continue }
        // Details one by one: what White has a word for is drawn in its own way.
        let (words, details) = l.trim_end_matches(':').rsplit_once('[').filter(|(_, d)| d.contains(']')).map_or((l.to_string(), ""), |(a, d)| { let (d, after) = d.split_once(']').unwrap(); (format!("{a} {after}"), d) });
        // `memory size not told` is drawn without its first word.
        let own = crate::chalk::parts_of(details).into_iter().map(|p| p.strip_prefix("memory ").unwrap_or(&p).to_string()).filter(|p| !crate::chalk::is_known(p));
        for w in own.collect::<Vec<_>>().iter().map(String::as_str).chain([words.trim_start_matches("[ ]").trim_start_matches("[x]")]) {
            for t in w.split(|c: char| c.is_whitespace() || "|/(){}\"*`_".contains(c)).filter(|t| t.chars().any(char::is_alphanumeric)) {
                let t = whole(t);
                if !tokens.contains(&t) && !(t.chars().count() > 1 && !t.chars().all(|c| c.is_ascii_digit()) && all.contains(&t)) { if !(drawn(l).is_some() && t.chars().all(|c| c.is_ascii_digit())) { lost.push(format!("{t} in \"{l}\"")) } }
            }
        }
    }
    lost
}
#[test]
fn no_word_is_lost_without_a_word() {
    let look = |h: &Hub, lines: &str, d: &crate::hub::Drawn, about: &str| {
        let answer = d.problems.iter().chain(&d.notes).map(|n| n.1.to_lowercase()).collect::<Vec<_>>().join(" ");
        // A line that White refuses is named in the answer with its reason.
        let refused: std::collections::HashSet<usize> = d.problems.iter().map(|p| p.0).collect();
        let lines = lines.lines().enumerate().map(|(k, l)| if refused.contains(&(k + 1)) { "" } else { l }).collect::<Vec<_>>().join("\n");
        let lost: Vec<String> = nothing_lost(h, &lines).into_iter().filter(|w| !answer.contains(w.split(" in \"").next().unwrap())).collect();
        assert!(lost.is_empty(), "{lost:#?}\n{:?}\n{about}", d.notes);
    };
    for lines in BOARDS {
        let h = fresh("compact-lost");
        look(&h, lines, &scribble(&h, lines), lines);
    }
    // By hand over other texts: MORE=folder. Several drawings after each other have `---` between them.
    for f in std::env::var("MORE").ok().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten().filter(|f| f.path().extension().is_some_and(|e| e == "chalk")) {
        let (h, lines) = (fresh("compact-lost-more"), std::fs::read_to_string(f.path()).unwrap());
        for part in lines.split("---\n").filter(|p| !p.trim().is_empty()) {
            let d = scribble(&h, part);
            let answer = d.problems.iter().chain(&d.notes).map(|n| n.1.to_lowercase()).collect::<Vec<_>>().join(" ");
            for w in nothing_lost(&h, part).into_iter().filter(|w| !answer.contains(w.split(" in \"").next().unwrap())) {
                eprintln!("LOST {}: {w}", f.path().file_name().unwrap().display());
            }
            d.problems.iter().chain(&d.notes).for_each(|n| eprintln!("SAID {}: {} {}", f.path().file_name().unwrap().display(), n.0, n.1));
        }
    }
    let many: u64 = std::env::var("SEEDS").map_or(200, |n| n.parse().unwrap());
    let one = |seed: u64| {
        // Every third text has the same names again, and what is said again takes the place of what was.
        let (h, lines) = (fresh(&format!("compact-lost-{seed}")), random_lines(seed + seed / 2 + 1));
        look(&h, &lines, &scribble(&h, &lines), &lines);
    };
    std::thread::scope(|s| for k in 0..8 { s.spawn(move || (k..many).step_by(8).for_each(one)); });
}
/// The words of arrows lie on no other words, on no head of an arrow, on no box and on no name, on any level of a board.
fn labels_free(b: &Board, about: &str) {
    let tree = b.tree();
    for level in b.levels() {
        let b = b.level(&tree, level.as_deref());
        let routes = crate::route::routes(&b);
        let labels: Vec<(String, Rect)> = routes.iter().filter_map(|(id, r)| { let l = crate::look::label(b.get(id)?)?; Some((id.clone(), Rect::new(r.label.0 - l.w / 2.0, r.label.1 - l.h / 2.0, l.w, l.h))) }).collect();
        for (k, (id, r)) in labels.iter().enumerate() {
            let words = &b.items[id].text;
            for (o, q) in &labels[..k] {
                assert!(!q.touches(r), "\"{words}\" and \"{}\"\n{about}", b.items[o].text);
            }
            for (o, way) in &routes {
                assert!(!crate::label::heads(&b.items[o], &way.points).iter().any(|h| h.touches(r)), "\"{words}\" on the head of {o}\n{about}");
            }
            for i in b.solids().filter(|i| i.w > 0.0 && i.kind != Kind::Pen) {
                let q = if i.kind == Kind::Section { crate::snug::name_room(i) } else { i.rect() };
                assert!(!q.touches(r) || q.w == 0.0, "\"{words}\" on {} {q:?} {r:?}\n{about}", i.id);
            }
        }
    }
}
/// Two arrows between the same two boxes, there and back, each with its words.
#[test]
fn there_and_back_have_their_words_beside_them() {
    let one = "Checkout:\n  Browser -> Shop: sends order\n  Shop -> Bank: charge card\n  Bank -> Shop: answer in 2 to 40 s\n  Shop -> Save order and mail\nWhat goes wrong:\n  - Something that is long enough to need its room\n  - Something else that is long enough as well\nOptions:\n  Wait longer [5 minutes]: fast, removes the cause for now\n  Send a number [1 day]: a real cure\n";
    let b = drawn("compact-both-ways", one);
    labels_free(&b, one);
    let wide = "Shop -> Bank: charge card\nBank -> Shop: answer in 2 to 40 s\n";
    let b = drawn("compact-both-ways-wide", wide);
    labels_free(&b, wide);
    let ways = crate::route::routes(&b);
    let [there, back] = ["shop-bank", "bank-shop"].map(|i| &ways[i]);
    // Each stands on its own outer side, or both are on the outer sides of two arrows that run across.
    let down = there.points[0].1 != there.points[1].1;
    let at = |r: &crate::route::Route| if down { (r.points[0].0, r.label.0) } else { (r.points[0].1, r.label.1) };
    let ((a, la), (b, lb)) = (at(there), at(back));
    assert!((a - b).abs() >= 11.0 && (a < b) == (la < a) && (b < a) == (lb < b), "{there:?} {back:?}");
}
#[test]
fn no_words_touch_or_leave_their_card() {
    for lines in BOARDS {
        words_apart(&drawn("compact-words", lines), lines);
    }
    // And over any others, by hand: MORE=folder with .chalk files.
    for f in std::env::var("MORE").ok().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten().filter(|f| f.path().extension().is_some_and(|e| e == "chalk")) {
        let (h, lines) = (fresh("compact-words-more"), std::fs::read_to_string(f.path()).unwrap());
        scribble(&h, &lines);
        eprintln!("{}", f.path().display());
        words_apart(&h.state().board.clone(), &format!("{}", f.path().display()));
        labels_free(&h.state().board.clone(), &format!("{}", f.path().display()));
    }
    let many: u64 = std::env::var("SEEDS").map_or(200, |n| n.parse().unwrap());
    let one = |seed: u64| {
        let lines = random_lines(seed);
        let h = fresh(&format!("compact-words-{seed}"));
        scribble(&h, &lines);
        words_apart(&h.state().board.clone(), &lines);
        labels_free(&h.state().board.clone(), &lines);
        // And with a second text that goes into the same parts.
        scribble(&h, "Part 0:\n  - 871 ms on the old machine (2048 x 1024), 2026\n  Till: three men and a very long word like Donaudampfschiff\nPart 1 [2.4 GB, only on the large machine in the cellar, 2026]:\n  - 52 ms on this laptop (1080p), Dec 2026\n  ! It is loud\n");
        words_apart(&h.state().board.clone(), &format!("{lines}--- and then more"));
        labels_free(&h.state().board.clone(), &format!("{lines}--- and then more"));
    };
    // All of them are tried, so that one sees how many are wrong.
    let wrong: Vec<u64> = std::thread::scope(|s| (0..8).map(|k| s.spawn(move || (k..many).step_by(8).filter(|n| std::panic::catch_unwind(|| one(*n)).is_err()).collect::<Vec<_>>())).collect::<Vec<_>>().into_iter().flat_map(|t| t.join().unwrap()).collect());
    assert!(wrong.is_empty(), "{} of {many}: {wrong:?}", wrong.len());
    // The test sees what it should see.
    let mut b = drawn("compact-words-low", PARCEL);
    b.items.get_mut("depot").unwrap().w = 120.0;
    assert!(std::panic::catch_unwind(|| words_apart(&b, "")).is_err());
}

/// Lines as somebody writes them, by a number.
fn random_lines(seed: u64) -> String {
    let mut s = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut random = move |n: u64| { s ^= s << 13; s ^= s >> 7; s ^= s << 17; (s >> 11) % n.max(1) };
    let names = ["Shop", "Bank", "Mail", "Garden gate", "Night train to the coast", "API", "Kitchen", "A rather long name for one small box", "Till", "Orders", "Van", "Cellar"];
    let subs = ["", ": weighs it and prints the label", ": small", ": where both ways end, and where somebody waits until all of it is there"];
    let more = ["", " [14 km]", " [new]", " [green]", " [icon mail]", " [db]", " [weights 3.1 M]", " [cost $40, time 3 days]", " [dashed]", " [ellipse]", " [frame]"];
    let mut out = String::new();
    // Every third time the parts have the same names inside.
    let alike = seed % 3 == 0;
    if random(2) == 0 { out += "# A plan: for spring [cost $1,200]\n"; }
    let mut said: Vec<String> = vec![];
    for k in 0..1 + random(4) {
        let deep = random(3) > 0;
        if deep { out += &format!("Part {k}{}:\n", ["", " [list]", " (in weeks)", " [blue]", " [in a row]"][random(5) as usize]); }
        for _ in 0..1 + random(5) {
            let n = if alike && deep { names[random(6) as usize].to_string() } else { format!("{} {}", names[random(12) as usize], said.len()) };
            let pad = if deep { "  " } else { "" };
            out += &match random(11) {
                0 => format!("{pad}- {n} is only a note about it\n"),
                1 => format!("{pad}! {n} does not work\n"),
                2 if !deep => format!("{n} table:\n  | Oven | Heat | Change |\n  | Ours (new) | 410 | +3 |\n  | Old | 380 | -12 |\n"),
                3 if !said.is_empty() => { let from = &said[random(said.len() as u64) as usize]; let l = format!("{pad}{from} -> {n}{}\n", ["", ": yes", ": when it is dark"][random(3) as usize]); said.push(n); l }
                4 if said.len() > 1 => { let (a, b) = (random(said.len() as u64) as usize, random(said.len() as u64) as usize); if a == b { String::new() } else { format!("{} -> {}\n", said[a], said[b]) } }
                // There and back again, with a lot of words.
                5 | 6 if !said.is_empty() => {
                    let words = ["yes", "charge the card of the customer", "an answer in 2 to 40 s", "when it is dark", "only on Sundays, and never in August", "4 kg"];
                    let from = said[random(said.len() as u64) as usize].clone();
                    let to = if random(2) == 0 { said.push(n.clone()); n } else { said[random(said.len() as u64) as usize].clone() };
                    if from == to { String::new() } else { format!("{pad}{from} -> {to}: {}\n{pad}{to} -> {from}: {}\n", words[random(6) as usize], words[random(6) as usize]) }
                }
                _ => { let l = format!("{pad}{n}{}{}\n", subs[random(4) as usize], more[random(11) as usize]); said.push(n); l }
            };
        }
    }
    out
}

#[test]
fn boards_are_neat_whatever_is_written() {
    for lines in BOARDS {
        neat(&drawn("compact-neat", lines), lines);
    }
    for seed in 0..std::env::var("SEEDS").map_or(40, |n| n.parse().unwrap()) {
        let lines = random_lines(seed);
        let h = fresh("compact-random");
        scribble(&h, &lines);
        let b = h.state().board.clone();
        neat(&b, &lines);
        // The same lines come out the same, and what `look` writes changes nothing.
        let again = write(&b, &Show { title: None, places: false, only_open: false, inside: None, level: 9, only: None });
        let d = scribble(&h, &again);
        let now = h.state().board.clone();
        assert!(d.step == 0 && now.items == b.items, "{lines}\n---\n{again}\n{:?}", b.items.values().filter(|i| now.get(&i.id) != Some(i)).map(|i| (&i.id, i.difference(&now.items[&i.id]).1)).collect::<Vec<_>>());
        // More of it later is as neat.
        scribble(&h, "Later part:\n  One more: with words\n  Two more [5 kg]\n");
        neat(&h.state().board.clone(), &lines);
    }
}

#[test]
fn the_parcel_is_a_page_of_thirty_lines_with_short_arrows() {
    assert!(PARCEL.lines().count() <= 30 && !PARCEL.contains("[at ") && !PARCEL.contains("right of"));
    let b = drawn("compact-parcel", PARCEL);
    assert_eq!(b.palette, "night");
    // Every arrow is short, and each thing it joins is a neighbour.
    let short = crate::snug::short_ways(&b);
    assert_eq!(short.len(), b.arrows().count());
    for (id, (points, _)) in &short {
        let long: f64 = points.windows(2).map(|p| (p[0].0 - p[1].0).abs() + (p[0].1 - p[1].1).abs()).sum();
        assert!(long < 260.0, "{id} is {long} long");
    }
    // About the shape of a screen, and what stands below each other ends at the same edge.
    let all = Rect::around(&b.solids().map(|i| i.rect()).collect::<Vec<_>>()).unwrap();
    assert!((1.2..1.7).contains(&(all.w / all.h)), "{all:?}");
    let (stop, time) = (item(&b, "Inside every stop").rect(), crate::look::outer(b.solids().find(|i| i.text.starts_with("On time")).unwrap()));
    assert!((stop.right() - all.right()).abs() < 1.0 && (time.right() + crate::compact::CARD.0 - all.right()).abs() < 1.0, "{stop:?} {time:?} {all:?}");
    let steps: Vec<&str> = ["depot", "night-train", "town-van-north", "town-van-south"].iter().map(|i| b.items[*i].no.as_str()).collect();
    assert_eq!(steps, ["1", "2", "3", "4"]);
    // A way keeps its colour to the end.
    let color = |f: &str, t: &str| b.arrows().find(|a| a.from.as_deref() == Some(f) && a.to.as_deref() == Some(t)).unwrap().hue.clone();
    assert_eq!([color("how-heavy-is-the-parce", "small-parcels"), color("small-parcels", "at-your-door")], ["orange", "orange"]);
    assert_eq!([color("how-heavy-is-the-parce", "large-parcels"), color("large-parcels", "at-your-door")], ["blue", "blue"]);
}

#[test]
fn a_wrong_word_costs_only_itself() {
    let h = fresh("compact-wrong");
    let d = scribble(&h, "# Plan [palette marzipan, cost 4 euro]\nShop [blinking and otherwise strange things, 14 km]\nBank [purple, list]\n");
    let b = h.state().board.clone();
    assert_eq!((b.palette.as_str(), item(&b, "Shop").tag.as_str(), item(&b, "Bank").color.as_str()), ("", "14 km", "violet"), "{:?} {:?}", d.problems, d.notes);
    assert_eq!(b.items["title"].facts, [("cost".to_string(), "4 euro".to_string())], "the rest of the line counts");
}

/// What somebody writes in brackets is shown, also when White has no word for it.
#[test]
fn short_words_in_brackets_are_never_left_out() {
    let h = fresh("compact-said");
    let d = scribble(&h, "Old oven [5.7 M, 34 ms on this laptop, 2022]:\n  Fire: wood [memory 5.66 M, 72 percent, card not told]\n  Door [47.31 M weights, 72 percent, hurts]\n  - A note [about 0.6 s on a phone]\nLoan [size not told, about 0.6 s on a phone (at noon), 1/64 size]\nHeat [compare, measured twice, 2022]:\n  | May | 21 | 19 |\n  | June | 19 | 18 |\nLoan -> Shop [2 km/h]\nLater [heading, only if it rains]\nlist[0] is empty\n");
    let b = h.state().board.clone();
    assert_eq!((d.problems.clone(), d.notes.clone()), (vec![], vec![]));
    let tag = |n: &str| b.solids().find(|i| i.text.lines().next() == Some(n)).unwrap().tag.clone();
    assert_eq!([tag("Old oven"), tag("Fire"), tag("Door"), tag("Loan")], ["5.7 M, 34 ms on this laptop, 2022", "72 percent, card not told", "47.31 M weights, 72 percent", "size not told, about 0.6 s on a phone (at noon), 1/64 size"]);
    let seen = write(&b, &Show { title: None, places: false, only_open: false, inside: None, level: 9, only: None });
    for words in ["34 ms on this laptop", "measured twice", "2 km/h", "only if it rains", "list[0] is empty", "memory 5.66 M"] {
        assert!(seen.contains(words), "{words}: {seen}");
    }
    // Said again with another number it takes the place of the old one, other words stand beside it.
    scribble(&h, "Loan [about 0.7 s on a phone (at noon), 2024]\n");
    assert_eq!(item(&h.state().board, "Loan").tag, "size not told, about 0.7 s on a phone (at noon), 1/64 size, 2024");
    // What looks like a misspelt word of ours is asked about, common words are not.
    let d = scribble(&h, "Sun [ornage]\n");
    assert!(d.problems.iter().chain(&d.notes).any(|p| p.1.contains("orange")), "{:?}", d.problems);
    let common = "ours theirs old free paid late early draft final main backup daily weekly optional required beta alpha stable spare core extra medium rome paris berlin madrid monday sunday morning first second third half double mine cheap fast slow hard easy hot cold warm dark light wide narrow heavy north south east west inner outer upper lower public private local remote manual automatic fixed broken missing ready planned booked rented bought sold sent received internal external urgent whole single hourly parts places works well needs hello";
    for w in common.split(' ') {
        let d = scribble(&h, &format!("Thing {w} [{w}]\n"));
        assert_eq!(d.problems, [], "{w}");
    }
}

/// A name counts inside its section first.
#[test]
fn three_ovens_have_a_door_each() {
    let look = |b: &Board| write(b, &Show { title: None, places: false, only_open: false, inside: None, level: 9, only: None });
    let within = |b: &Board, section: &str| { let s = item(b, section).id.clone(); let mut l: Vec<String> = b.solids().filter(|i| b.parent(&i.id).is_some_and(|p| p.id == s)).map(|i| i.text.replace('\n', ": ")).collect(); l.sort(); l };
    let ways = |b: &Board| { let mut l: Vec<String> = b.arrows().map(|a| { let n = |e: &Option<String>| { let i = b.get(e.as_deref().unwrap()).unwrap(); format!("{}/{}", b.parent(&i.id).map_or("", |p| p.text.as_str()), i.text.split('\n').next().unwrap()) }; format!("{} > {}", n(&a.from), n(&a.to)) }).collect(); l.sort(); l };
    let said = "Clay:\n  Fire -> Floor -> Door\n  Fire: wood\n  Floor: stone\nSteel:\n  Fire: gas\n  Fire -> Floor -> Door\n  Floor: steel\nLoan:\n  Door: glass\n  Floor -> Door\n  Floor: clay\n";
    let h = fresh("compact-names");
    let d = scribble(&h, said);
    assert_eq!((d.problems, d.notes), (vec![], vec![]));
    let b = h.state().board.clone();
    assert_eq!([within(&b, "Clay"), within(&b, "Steel"), within(&b, "Loan")], [["Door", "Fire: wood", "Floor: stone"].map(String::from).to_vec(), ["Door", "Fire: gas", "Floor: steel"].map(String::from).to_vec(), ["Door: glass", "Floor: clay"].map(String::from).to_vec()]);
    assert_eq!(ways(&b), ["Clay/Fire > Clay/Floor", "Clay/Floor > Clay/Door", "Loan/Floor > Loan/Door", "Steel/Fire > Steel/Floor", "Steel/Floor > Steel/Door"]);
    // From outside it goes by both names, and a change in a section is about that one.
    let d = scribble(&h, "Steel / Fire -> Loan / Floor: heats\nSteel / Door [green]\nLoan:\n  Door [red]\n  Fire: none yet\nremove Clay / Fire\n");
    assert_eq!(d.problems, []);
    let b = h.state().board.clone();
    let of = |s: &str, n: &str| { let s = item(&b, s).id.clone(); b.solids().find(|i| i.text.starts_with(n) && b.parent(&i.id).is_some_and(|p| p.id == s)).cloned() };
    assert_eq!([of("Clay", "Door"), of("Steel", "Door"), of("Loan", "Door")].map(|i| i.unwrap().color), ["ink", "green", "red"]);
    assert!(of("Clay", "Fire").is_none() && of("Loan", "Fire").is_some() && ways(&b).contains(&"Steel/Fire > Loan/Floor".to_string()));
    // What nobody can know is asked, with names that can be sent back.
    let d = scribble(&h, "Door [blue]\n");
    assert!(d.problems[0].1.contains("Clay / Door") && d.problems[0].1.contains("Loan / Door"), "{:?}", d.problems);
    // `look` writes no ids, and what it writes changes nothing here and makes the same on a new board.
    let seen = look(&b);
    assert!(!seen.contains("id=") && seen.contains("Steel / Fire -> Loan / Floor"), "{seen}");
    assert!(scribble(&h, &seen).step == 0 && h.state().board.items == b.items, "{seen}");
    let other = drawn("compact-names-2", &seen);
    assert_eq!(ways(&other), ways(&b), "{seen}");
    assert_eq!(look(&other), seen);
}
/// Parts that do not say the same are one picture: their arrows lead from one to the other.
#[test]
fn arrows_still_lead_to_another_section() {
    let h = fresh("compact-between");
    let d = scribble(&h, "Front:\n  Page -> Till\nBack:\n  Till: takes the money\n  Till -> Safe\nStore:\n  Safe: one key\n  Shelf\nWay:\n  Page -> Shelf\n");
    assert_eq!((d.problems, d.notes), (vec![], vec![]));
    let b = h.state().board.clone();
    let home = |n: &str| { let i = b.solids().filter(|i| i.text.split('\n').next() == Some(n)).collect::<Vec<_>>(); assert_eq!(i.len(), 1, "{n}"); b.parent(&i[0].id).unwrap().text.clone() };
    assert_eq!([home("Page"), home("Till"), home("Safe"), home("Shelf")], ["Front", "Back", "Store", "Store"]);
}

/// "Harbour" is "The Harbour", as long as only one of them is there.
#[test]
fn the_harbour_is_harbour() {
    let h = fresh("compact-the");
    scribble(&h, "The Harbour:\n  Price: 140\n  Way: 9 h\nIsland:\n  Price: 120\n  Way: 4 h\nHills\nIsland -- Harbour -- The Hills\nharbour [green]\n");
    let b = h.state().board.clone();
    assert_eq!((b.solids().count(), b.arrows().count(), item(&b, "The Harbour").color.as_str()), (7, 2, "green"));
    let d = scribble(&h, "Harbour [id=other, blue]\nHarbour -> Hills\n");
    assert_eq!((d.problems, h.state().board.arrows().find(|a| a.from.as_deref() == Some("other")).is_some()), (vec![], true));
}

/// Years minus euros are nothing, 2.20 is no 2.2, and less can be better.
#[test]
fn differences_say_something_or_are_not_drawn() {
    let h = fresh("compact-units");
    let d = scribble(&h, "Price and life (in years) [compare]:\n  | | Lasts | Costs in thousands |\n  | Oak | 25 | 9.4 |\n  | Pine | 12 | 6.2 |\nRoast [compare]:\n  | A | 25 min | 9 kg |\n  | B | 12 min | 6 kg |\n");
    assert_eq!(d.problems, []);
    assert_eq!(d.notes.iter().filter(|n| n.1.contains("same unit")).count(), 2, "{:?}", d.notes);
    assert!(h.state().board.solids().all(|i| i.kind == Kind::Table && i.style == Style::Fill));
    let fine = "Heat in degrees [compare]:\n  | | This year | Last year |\n  | Oak | 35.23 | 37.43 |\n  | Pine | 31.05 | 30.45 |\nTime per loaf in min, lower is better [compare]:\n  | Oak | 12 | 14 |\n  | Pine | 9 | 8 |\nCost [compare]:\n  | Sales in May | 3 | 4 |\n";
    let b = drawn("compact-units-2", fine);
    let plan = |n: &str| crate::plot::plan(b.solids().find(|i| i.text.starts_with(n)).unwrap());
    assert!(b.solids().all(|i| i.style == Style::Compare), "{fine}");
    let label = |n: &str, t: &str| plan(n).labels.iter().find(|l| l.text == t).unwrap_or_else(|| panic!("{t}: {:?}", plan(n).labels.iter().map(|l| l.text.clone()).collect::<Vec<_>>())).ink.clone();
    assert_eq!([label("Heat", "-2.20"), label("Heat", "+0.60"), label("Time", "-2"), label("Time", "+1")], ["down words", "up words", "up words", "down words"]);
}
/// What a heading says about more and less counts for the table below it.
#[test]
fn a_heading_speaks_for_its_table() {
    let rows = "  | Oven | Stone | Steel |\n  | Old | 390 | 384 |\n  | New | 410 | 380 |\n";
    let b = drawn("compact-aim", &format!("Heat, higher is better [heading]\nScores\n{rows}Smoke, lower is better:\n  - by nose\n  Taste:\n    | Oven | Stone |\n    | Old | 3 |\n    | New | 4 |\nOther [heading]\nMore\n{rows}"));
    let aim = |n: &str| b.solids().find(|i| i.kind == Kind::Table && i.text.contains(n)).unwrap().no.clone();
    assert_eq!([aim("Scores"), aim("Taste"), aim("More")], ["1", "2", ""]);
    assert!(!write(&b, &Show { title: None, places: false, only_open: false, inside: None, level: 9, only: None }).contains("[1"));
}

/// Parts that have the same names in them are there to be compared.
#[test]
fn what_is_compared_stands_side_by_side() {
    let within = |b: &Board, part: &str| { let s = item(b, part).id.clone(); let mut l: Vec<Item> = b.solids().filter(|i| b.parent(&i.id).is_some_and(|p| p.id == s)).cloned().collect(); l.sort_by(|a, b| a.y.total_cmp(&b.y)); l };
    let at = |l: &[Item], name: &str| l.iter().find(|i| i.text.starts_with(name)).unwrap_or_else(|| panic!("{name}")).y;
    let trip = "Hills [heading]\nIsland:\n  Flight: 210 euro, 4 h, one stop\n  House: 95 a night for all, 71 each for 3 nights\n  About 21 degrees, seldom rain\n  + Best paths\n  ! Two of us do not like cliffs\n  Total: 281 euro\nThe Lakes:\n  Train: 140 euro, 9 h\n  Hut: 60 per person and night with breakfast, 180 for 3 nights\n  About 12 degrees\n  ! Snow is possible\n  Total: 320 euro\nCoast:\n  Flight: 120 euro\n  House: 130 a night for all, 98 each for 3 nights\n  About 23 degrees\n  + Not crowded in May\n  Total: 218 euro\n- Four people, three nights\nStill open [heading]\n[ ] Who books\n[ ] One car or none\n";
    // Also with lines from one to the next.
    for more in ["", "Island -- Lakes -- Coast\n"] {
        let b = drawn("compact-trip", &format!("{trip}{more}"));
        neat(&b, more);
        let [a, l, c] = ["Island", "The Lakes", "Coast"].map(|n| item(&b, n).rect());
        assert!(a.y == l.y && l.y == c.y && a.h == l.h && l.h == c.h && (a.w - l.w).abs() <= 1.0 && (l.w - c.w).abs() <= 1.0 && a.right() < l.x && l.right() < c.x, "{a:?} {l:?} {c:?}");
        let [a, l, c] = ["Island", "The Lakes", "Coast"].map(|n| within(&b, n));
        for name in ["About", "Total"] { assert!(at(&a, name) == at(&l, name) && at(&l, name) == at(&c, name), "{name}") }
        assert!(at(&a, "House") == at(&c, "House") && at(&a, "House") == at(&l, "Hut") && at(&a, "Flight") == at(&l, "Train") && at(&l, "Snow") == at(&c, "Not crowded"));
    }
    // Ten machines: a grid, and a colour for each, also beside those that somebody has given one.
    let mut ten = "# Ten ovens\n".to_string();
    for k in 1..=10 {
        ten += &format!("Oven {}{}:\n  Fire: gas, {k} kW\n  Floor: stone\n{}  - Bakes {k} loaves an hour\n", ["ash", "birch", "cedar", "elm", "fir", "hazel", "larch", "maple", "oak", "pine"][k - 1], if k < 3 { " [green]" } else { "" }, if k % 2 == 0 { "  Door: glass\n" } else { "" });
    }
    let b = drawn("compact-ten", &ten);
    neat(&b, &ten);
    let mut parts: Vec<&Item> = b.solids().filter(|i| i.kind == Kind::Section).collect();
    parts.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
    assert!(parts[..5].iter().all(|p| p.y == parts[0].y) && parts[5..].iter().all(|p| p.y == parts[5].y) && parts[5].y > parts[0].y);
    assert!(parts[..5].iter().zip(&parts[5..]).all(|(a, b)| a.x == b.x && a.w == b.w));
    assert!(parts.iter().all(|p| p.color == "green" || !p.hue.is_empty() && p.hue != "green"), "{:?}", parts.iter().map(|p| (&p.color, &p.hue)).collect::<Vec<_>>());
    assert_eq!(at(&within(&b, "Oven birch"), "- Bakes".trim_start_matches("- ")), at(&within(&b, "Oven cedar"), "Bakes"));
}
/// Several things together have about the shape of a screen, and nothing is wide or high only to fill it.
#[test]
fn a_board_is_no_tower_and_no_box_a_bar() {
    let tall = "# Bread: from flour to shop\nFlour -> Dough -> Rest -> Oven -> Shop\nDough: a small machine [0.4 kW]\n  - water first\nRest: two hours [warm]\n  - under a cloth\n  - not near the door\nOven: stone and gas [6 kW]\n  - 240 degrees\nSalt: none [dashed]\nHeat [chart]:\n  | May | 24 |\n  | June | 21 |\n  | July | 26 |\n| Oven | Loaves |\n| Old | 20 |\n| New | 35 |\n- The old one is slow\n- The new one needs an hour\n";
    let b = drawn("compact-shape", tall);
    neat(&b, tall);
    let all = Rect::around(&b.solids().map(crate::look::outer).collect::<Vec<_>>()).unwrap();
    assert!((1.1..1.8).contains(&(all.w / all.h)), "{all:?}");
    assert!(item(&b, "Salt\nnone").h < 90.0 && b.solids().filter(|i| i.kind == Kind::Table).all(|i| i.h < 260.0 && i.w < 520.0));
    assert!(["Dough", "Rest", "Oven"].iter().all(|n| !b.solids().find(|i| i.text.starts_with(n)).unwrap().hue.is_empty()), "steps have a colour each");
    // One word is no bar over the whole board.
    let b = drawn("compact-bar", NETWORK);
    let all = Rect::around(&b.solids().map(|i| i.rect()).collect::<Vec<_>>()).unwrap();
    assert!(["Browser", "Backup", "API"].iter().all(|n| item(&b, n).w < all.w * 0.7));
    // Steps in parts beside each other all run the same way.
    let b = drawn("compact-way", "Farm:\n  Pick -> Dry -> Rest -> Mill -> Pack -> Load\nShip:\n  Export -> Sea -> Store\nShop:\n  Roast -> Sell\nFarm -> Ship\nShip -> Shop\n");
    assert!(b.arrows().filter(|a| b.parent(a.from.as_deref().unwrap()).is_some()).all(|a| { let r = |e: &Option<String>| b.get(e.as_deref().unwrap()).unwrap().rect(); r(&a.from).bottom() <= r(&a.to).y }));
}

/// What stood badly on boards that nobody had laid out for.
#[test]
fn names_words_and_arrows_have_their_room() {
    // A name is never squeezed by what stands beside it.
    let b = drawn("compact-room", "Basic [9 euro a month, no contract]:\n  Data: 5 GB\n  Calls: 200\nPlus [19 euro a month, 12 months]:\n  Data: 40 GB\n  Calls: all\nFamily [55 euro a month for all, 12 months, 5G]:\n  Data: 100 GB\n  Calls: all\n");
    let f = item(&b, "Family");
    assert!(crate::snug::title(f).right() + crate::snug::heading_tag(f) <= f.rect().right());
    // The kind of a chart is no word about it, whether its rows are indented or not.
    let b = drawn("compact-room-2", "Long run [line]\n| Week 1 | 8 |\n| Week 2 | 10 |\n");
    assert_eq!(b.solids().map(|i| (i.kind, i.style)).collect::<Vec<_>>(), [(Kind::Table, Style::Line)]);
    // Words of a way there and back stand beside each other, and long ones leave their arrow to be seen.
    let b = drawn("compact-room-3", "River -> Screens: hold back leaves and branches\nScreens -> Filter: takes out the rest\nFilter -> Screens: washed backwards, once a day\nFilter -> Tap\n");
    let ways = crate::snug::short_ways(&b);
    let spot = |t: &str| { let a = b.arrows().find(|a| a.text.starts_with(t)).unwrap(); let (w, h) = crate::snug::pill(&a.text); let (p, l) = &ways[&a.id]; (p.clone(), Rect::new(l.0 - w / 2.0, l.1 - h / 2.0, w, h)) };
    assert!(!spot("takes").1.touches(&spot("washed").1));
    for t in ["hold", "takes", "washed"] {
        let (way, r) = spot(t);
        assert!(way[0].0 < r.x || way[0].0 > r.right(), "{t} hides its arrow");
    }
    // An arrow into a part goes past its name, where the thing is wider than that.
    let b = drawn("compact-room-4", "Shop -> Till: rings\nShop -> Mail: writes\nShop -> Post: sends\nShop -> Safe\nKept in:\n  Safe [db]\n  Shelf [db]\n");
    let part = crate::snug::title(item(&b, "Kept in"));
    let a = b.arrows().find(|a| a.to.as_deref() == Some("safe")).unwrap();
    for p in crate::snug::short_ways(&b).get(&a.id).map(|w| w.0.clone()).unwrap_or_default().windows(2) {
        assert!((p[0].0 - p[1].0).abs() > 1.0 || p[0].0 < part.x || p[0].0 > part.right(), "{p:?} {part:?}");
    }
}

/// What an AI writes without knowing any rules: marks with a name, headings with arrows, times, lists.
#[test]
fn names_mean_what_a_reader_takes_them_for() {
    // Indented lines make a part, whatever stands in the brackets. Times are one list in their order.
    let b = drawn("compact-named", "Night -> Trouble\nNight [list]\n  21:30 Ada feeds the sour dough\n  03:00 Bread is shaped\n  05:15 Oven is hot\n! Trouble: sold out by ten\nIdeas\n  * Second mixer [900 euro, no room]\n");
    let at = |b: &Board, t: &str| b.solids().find(|i| i.text.starts_with(t)).unwrap_or_else(|| panic!("{t}: {:?}", b.solids().map(|i| i.text.clone()).collect::<Vec<_>>())).clone();
    let night = at(&b, "Night");
    assert_eq!((night.kind, night.lay.as_str()), (Kind::Section, "list"));
    let times: Vec<Item> = ["21:30", "03:00", "05:15"].iter().map(|t| at(&b, t)).collect();
    assert!(times.windows(2).all(|w| w[0].y < w[1].y) && times.iter().all(|t| !t.no.is_empty()), "{times:?}");
    // An arrow that comes first and the marked line after it speak of one thing.
    assert_eq!(b.solids().filter(|i| i.text.starts_with("Trouble")).count(), 1);
    let trouble = at(&b, "Trouble");
    assert_eq!((trouble.kind, trouble.meaning.map(|m| m.word())), (Kind::Note, Some("pain")));
    assert!(b.arrows().any(|a| a.to.as_ref() == Some(&trouble.id)));
    // Without `[list]`, times say it themselves.
    let b = drawn("compact-times", "Saturday\n  08:00 Doors open\n  12:30 Lunch\n  17:00 Clean up\n");
    assert_eq!(at(&b, "Saturday").lay, "list");

    // An arrow to a heading means what stands below it.
    let b = drawn("compact-heads", "Facts [heading]\nSour dough [12 hours]\nOven [240 loaves]\nIdeas [heading]\n* Mixer [900 euro, no room]\n* Shelf [40 euro, fits the wall]\n* Paint [free, from the neighbour]\nFacts -> Ideas\n? Who pays\nMixer -- Who pays\n");
    let (facts, ideas) = (at(&b, "Facts"), at(&b, "Ideas"));
    assert_eq!((facts.kind, ideas.kind), (Kind::Section, Kind::Section));
    assert_eq!(b.parent(&at(&b, "Shelf").id).unwrap().id, ideas.id);
    // Three ideas look the same, also if a line leads on from one of them.
    let three: Vec<Rect> = ["Mixer", "Shelf", "Paint"].iter().map(|t| at(&b, t).rect()).collect();
    assert!(three.iter().all(|r| (r.w - three[0].w).abs() < 1.5), "{three:?}");
    assert!(three.iter().all(|r| r.y == three[0].y) || three.iter().all(|r| r.x == three[0].x), "{three:?}");
    // And one to a heading that is there already says how to write it.
    let h = fresh("compact-late-head");
    scribble(&h, "Facts [heading]\nSour dough [12 hours]\nOven [240 loaves]\n");
    let d = scribble(&h, "Oven -> Facts\n");
    assert!(d.problems.iter().any(|p| p.1.contains("is a heading")), "{:?}", d.problems);
}
/// The sign of a box with something inside keeps away from the arrow below its middle, and in the section it is in.
#[test]
fn the_sign_of_an_inside_covers_no_arrow() {
    let b = drawn("compact-door", "Berlin [memory 24 GB]:\n  Shop server [x3]\n  Database\n  Second database [same as Database]\n  Shop server -> Database -> Second database\ninside Shop server:\n  Web shop [memory 3 GB]\n  Search [memory 1 GB]\ninside Database:\n  Orders [memory 5 GB]\n  Cache [memory 2 GB]\n");
    let b = crate::unfold::unfold(&b, &b.tree(), None, 1, &Default::default()).board;
    let berlin = b.solids().find(|i| i.kind == Kind::Section).unwrap().rect();
    let signs = crate::draw::all_signs(&b, crate::paint::of(&b, "day"));
    let doors: Vec<_> = signs.iter().filter(|s| b.inner.contains_key(&s.0) && s.1.y > b.get(&s.0).unwrap().rect().cy()).collect();
    assert_eq!(doors.len(), 3);
    for (id, r, words) in doors {
        let i = b.get(id).unwrap();
        assert!(r.x > i.rect().cx() + 6.0 && r.right() < i.rect().right() && r.bottom() < berlin.bottom() - 6.0, "{words}: {r:?}");
    }
}
/// A part keeps its name when its lines have gone, and `inside` it means below it.
#[test]
fn a_part_is_known_by_its_name() {
    let h = fresh("compact-part-name");
    scribble(&h, "Garden: one bed [hurts]\n  Dig it over\nPond: none [dashed]\n  Nobody digs it\n- a\n");
    scribble(&h, "remove Dig it over\nremove Nobody digs it\ninside Garden:\n  Dig it deep\n  Water it\nPond: none, nobody wants one [dashed]\n");
    let b = h.state().board.clone();
    let garden: Vec<&Item> = b.items.values().filter(|i| i.text.starts_with("Garden")).collect();
    assert_eq!((garden.len(), b.items.values().filter(|i| i.text.starts_with("Pond")).count()), (1, 1));
    assert_eq!(b.contents(&garden[0].id).len(), 2, "{:?}", b.items.values().map(|i| &i.text).collect::<Vec<_>>());
}
/// Two lines with the same arrow and other words are one arrow with both.
#[test]
fn an_arrow_said_twice_has_both_words() {
    let h = fresh("compact-twice-said");
    scribble(&h, "Mill -> Shop: letters\nMill -> Shop: parcels\nMill -> Shop: letters\n");
    let words = || h.state().board.arrows().map(|a| a.text.clone()).collect::<Vec<_>>();
    assert_eq!(words(), ["letters, parcels"]);
    // Later it is a change, as ever.
    scribble(&h, "Mill -> Shop: only on Mondays\n");
    assert_eq!(words(), ["only on Mondays"]);
}
/// Several write the name of the part before what is in it. That is the same kind all the same, and so is the smallest of them.
#[test]
fn beginnings_of_names_do_not_count() {
    let part = |name: &str, own: &str, says: &str, what: &[&str]| format!("{name} [{} kg]\n  {says}\n{}", name.len(), what.iter().map(|w| format!("  {own} {w}: as it is here\n")).collect::<String>());
    let lines = [
        part("Stone oven", "Stone", "The one of grandmother", &["fire", "floor", "door", "hood"]), part("Steel oven 12", "Steel", "Bought last year", &["fire", "floor", "door"]),
        part("Clayworks", "Clay", "Bought last year", &["fire", "floor", "door", "hood"]), part("Loan", "Loan", "Goes back in May", &["door"]), part("Gas-Star", "Gas", "Bought last year", &["fire", "floor", "door"]),
    ].concat();
    let b = drawn("compact-beginnings", &lines);
    let at = |t: &str| b.solids().find(|i| i.text.split('\n').next() == Some(t) || i.text.starts_with(t) && i.kind == Kind::Section).unwrap_or_else(|| panic!("{t}")).rect();
    let parts = ["Stone oven", "Steel oven 12", "Clayworks", "Loan", "Gas-Star"].map(at);
    assert!(parts.iter().all(|r| (r.w - parts[0].w).abs() < 1.5 && r.h == parts[0].h && r.y == parts[0].y), "{parts:?}");
    for what in ["fire", "door"] {
        let all: Vec<f64> = ["Stone", "Steel", "Clay", "Loan", "Gas"].iter().filter(|o| what == "door" || **o != "Loan").map(|o| at(&format!("{o} {what}")).y).collect();
        assert!(all.iter().all(|y| *y == all[0]), "{what}: {all:?}");
    }
    // The first words of each stand on one line, whatever they are.
    assert_eq!(at("The one of grandmother").y, at("Bought last year").y);
}
/// `# ...` below `inside X:` is the headline of that inside. The board keeps its own name, and a picture of an inside without one says whose it is.
#[test]
fn an_inside_has_a_headline_of_its_own() {
    let h = fresh("compact-headline");
    scribble(&h, BAKERIES);
    let s = h.state();
    assert_eq!(s.title, "Six bakeries");
    let titles: Vec<(&str, Option<&str>)> = s.board.solids().filter(|i| crate::snug::is_title(i)).map(|i| (i.text.split('\n').next().unwrap(), i.inside.as_deref())).collect();
    assert_eq!(titles, [("Six bakeries", None), ("Mill Lane", Some("mill-lane"))]);
    let tree = s.board.tree();
    let inside = s.board.level(&tree, Some("mill-lane"));
    let top = inside.solids().map(|i| i.y).fold(f64::INFINITY, f64::min);
    assert!(inside.solids().find(|i| crate::snug::is_title(i)).unwrap().y == top);
    // It is no part of what is in there, and `look` writes it back as it was said.
    assert_eq!(s.board.counts(&tree)["mill-lane"].0, 4);
    let said = write(&s.board, &Show { title: Some("Six bakeries"), places: false, only_open: false, inside: None, level: 9, only: None });
    assert!(said.contains("inside Mill Lane:\n  # Mill Lane: three ovens and a cellar") && said.starts_with("# Six bakeries: how each one works\n"), "{said}");
    let mut other = crate::unfold::unfold(&s.board, &tree, Some("harbour"), 1, &Default::default()).board;
    crate::compact::head(&mut other, s.board.get("harbour").unwrap());
    let head = other.get("headline").unwrap();
    assert!(head.text == "Harbour\nalways some left \u{b7} 12 people" && head.rect().bottom() < other.solids().filter(|i| i.id != "headline").map(|i| i.y).fold(f64::INFINITY, f64::min));
    drop(s);
    // Said again it is changed, and there is no second one.
    scribble(&h, "inside Mill Lane:\n  # Mill Lane: four ovens now\n");
    let s = h.state();
    assert_eq!((s.title.as_str(), s.board.get("title-mill-lane").unwrap().text.as_str()), ("Six bakeries", "Mill Lane\nfour ovens now"));
}
/// Boxes of one kind stand in even rows, and nothing touches the sign of an inside.
#[test]
fn boxes_with_an_inside_stand_in_even_rows() {
    let h = fresh("compact-even-boxes");
    scribble(&h, BAKERIES);
    let b = h.state().board.clone();
    let v = crate::unfold::unfold(&b, &b.tree(), None, 1, &Default::default()).board;
    let six: Vec<Rect> = ["mill-lane", "harbour", "station", "old-town", "hill", "park"].iter().map(|i| v.get(i).unwrap().rect()).collect();
    assert!(six.iter().all(|r| (r.w - six[0].w).abs() < 1.5), "{six:?}");
    let columns = six.iter().filter(|r| r.y == six[0].y).count();
    assert_eq!(6 % columns, 0, "{six:?}");
    for (id, r, _) in crate::draw::all_signs(&v, crate::paint::of(&v, "day")).into_iter().filter(|s| v.inner.contains_key(&s.0)) {
        let low = Rect::new(v.get(&id).unwrap().x, r.y, v.get(&id).unwrap().w, r.h.max(v.get(&id).unwrap().rect().bottom() + 10.0 - r.y));
        assert!(!v.solids().any(|i| i.id != id && i.rect().touches(&low)), "{id}");
    }
}
/// Months, each joined with the next, stand in rows of three or four, equally wide, and a row goes on at the start of the next one.
#[test]
fn a_chain_of_parts_stands_in_rows() {
    let months = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
    for many in 3..=7 {
        let mut lines: String = months[..many].iter().enumerate().map(|(k, m)| format!("{m}:\n{}", (0..1 + k % 3).map(|n| format!("  [ ] Job {k} number {n}\n")).collect::<String>())).collect();
        lines += &(months[..many].join(" -> ") + "\n");
        let b = drawn(&format!("compact-chain-{many}"), &lines);
        let r: Vec<Rect> = months[..many].iter().map(|m| b.solids().find(|i| i.text == *m).unwrap().rect()).collect();
        let columns = r.iter().filter(|o| o.y == r[0].y).count();
        assert!(columns == many.min(4) || many > 4 && columns == 3, "{many}: {r:?}");
        for (k, o) in r.iter().enumerate() {
            let first = r[k / columns * columns];
            assert!((o.w - r[0].w).abs() < 1.5 && (o.x - r[k % columns].x).abs() < 1.5 && (o.y, o.h) == (first.y, first.h), "{many}: {r:?}");
        }
        for (id, way) in crate::route::routes(&b) {
            let a = b.get(&id).unwrap();
            let long: f64 = way.points.windows(2).map(|p| (p[0].0 - p[1].0).abs() + (p[0].1 - p[1].1).abs()).sum();
            let (f, t) = (b.get(a.from.as_ref().unwrap()).unwrap().rect(), b.get(a.to.as_ref().unwrap()).unwrap().rect());
            assert!(if f.y == t.y { long < 60.0 } else { way.points.len() == 4 && way.points[0].1 >= f.bottom() - 1.0 }, "{way:?}");
            for p in way.points.windows(2) {
                let line = Rect::new(p[0].0.min(p[1].0), p[0].1.min(p[1].1), (p[0].0 - p[1].0).abs(), (p[0].1 - p[1].1).abs());
                assert!(!r.iter().any(|o| *o != f && *o != t && o.touches(&line)), "{way:?}");
            }
        }
    }
}
/// Four wide parts that lead to each other are no row four screens wide.
#[test]
fn wide_parts_go_down() {
    let b = drawn("compact-wide-chain", "Night [list]:\n  21:30 Ada feeds the sour dough\n  03:00 Bread is shaped\n  05:15 Oven is hot\nTrouble:\n  Weekday: all sold at noon\n  Sunday: forty people went home without any\nNumbers:\n  Oven [240 loaves, 2 rounds]\n  Made [180 loaves]\n  Wanted [250 loaves]\n  Left over [0 loaves]\n  Price [4.10 euro each]\n  Rent [900 euro a month]\nWays out:\n  * Mixer [900 euro, no room]\n  * Shelf [40 euro, fits the wall]\n  ? Who pays for it\n  Mixer -- Who pays for it\nNight -> Trouble -> Numbers -> Ways out\n");
    let r = b.bounds().unwrap();
    assert!(r.w < 1400.0 && r.w / r.h < 2.2, "{r:?}");
}
/// Two parts with nothing but short lines stand beside each other, and a long list in a wide part takes two columns.
#[test]
fn lists_of_short_lines_use_the_width() {
    let list = |name: &str, many: usize| format!("{name}:\n{}", (0..many).map(|n| format!("  - Something short that we know, number {n}\n")).collect::<String>());
    let wide = "Results:\n  | Stall | Monday | Tuesday | Wednesday | Thursday | Friday | Saturday | Sunday |\n  | Bread | 101 | 102 | 103 | 104 | 105 | 106 | 107 |\n  | Fruit | 91 | 92 | 93 | 94 | 95 | 96 | 97 |\n";
    let b = drawn("compact-lists", &format!("{wide}{}{}", list("Good", 7), list("Fair", 10)));
    let at = |t: &str| b.solids().find(|i| i.text == t).unwrap().rect();
    assert_eq!(at("Good").y, at("Fair").y);
    let b = drawn("compact-long-list", &format!("{wide}{}", list("Rules", 12)));
    let lines: Vec<Rect> = b.solids().filter(|i| i.text.starts_with("Something")).map(Item::rect).collect();
    let left = lines.iter().map(|r| r.x).fold(f64::INFINITY, f64::min);
    assert_eq!(lines.iter().filter(|r| r.x > left + 100.0).count(), 6, "{lines:?}");
}
/// `arrange` does what it says for one part, and says so where it does not.
#[test]
fn arrange_follows_or_says_why_not() {
    let h = fresh("compact-arrange");
    scribble(&h, "# Allotment\nJobs:\n  Dig\n  Sow\n  Water\n  Weed\nTools:\n  Spade\n  Rake\nJobs -> Tools\n");
    let refused = |v: Value| h.agent_change(&claude(), "", |b, c| crate::change::tidy(b, v.as_object().unwrap(), c)).unwrap().0.refused.iter().any(|r| r.contains("was not followed"));
    assert!(refused(json!({ "as": "flow", "direction": "right" })) && refused(json!({ "as": "grid" })) && refused(json!({ "as": "grid", "items": ["Jobs", "Tools"] })));
    assert!(!refused(json!({})) && !refused(json!({ "as": "flow" })) && !refused(json!({ "direction": "down", "items": ["Jobs"] })));
    let at = |t: &str| h.state().board.solids().find(|i| i.text == t).unwrap().rect();
    assert!(at("Dig").bottom() < at("Sow").y && at("Water").bottom() < at("Weed").y);
    assert!(!refused(json!({ "direction": "right", "items": ["Dig", "Sow", "Water", "Weed"] })));
    assert!(["Sow", "Water", "Weed"].iter().all(|t| at(t).y == at("Dig").y), "{:?} {:?}", ["Jobs", "Dig", "Sow", "Water", "Weed"].map(at), h.state().board.get("jobs").map(|j| j.lay.clone()));
}
/// That something is not known stands quietly below the name, and `memory` before words says nothing.
#[test]
fn what_is_not_known_is_quiet() {
    let b = drawn("compact-unknown", "Pump [memory size not told]: in the well\nTank [memory 4 GB]\nPond [memory not told]\nShed [new]\n");
    let at = |t: &str| crate::snug::tags(b.solids().find(|i| i.text.starts_with(t)).unwrap());
    let own = |a: &str, b: &str| (a.to_string(), b.to_string());
    assert_eq!([at("Pump"), at("Tank"), at("Pond"), at("Shed")], [own("", "size not told"), own("", ""), own("", "memory not told"), own("new", "")]);
}
/// A picture frame beside other things does not make them as narrow as it is.
#[test]
fn a_frame_makes_nothing_else_narrow() {
    let b = drawn("compact-frame-beside", "Bank: small [frame]\nGarden gate: weighs it and prints the label [weights 3.1 M]\nMill [40 x 2.80]\nNight train to the coast: small\n");
    assert!(b.solids().filter(|i| i.shape != crate::model::Shape::Frame).all(|i| i.w > 120.0), "{:?}", b.solids().map(|i| i.w).collect::<Vec<_>>());
    assert!(b.solids().any(|i| i.tag == "40 x 2.80"));
}
/// `Mill [40 people, since 1920]` is what the board is about, and saying it again makes no second one.
#[test]
fn the_first_line_is_the_title() {
    let lines = "Mill [40 people, since 1920, 2048 x 1024]\n+ Best bread in town\nCorn: from the field\nFlour: ground at night\nCorn -> Flour\n";
    let h = fresh("compact-title");
    scribble(&h, lines);
    scribble(&h, &format!("{lines}! No water in August\n"));
    let b = h.state().board.clone();
    let title: Vec<&Item> = b.solids().filter(|i| i.text.starts_with("Mill")).collect();
    assert_eq!(title.len(), 1);
    assert!(crate::snug::is_title(title[0]) && ["40 people", "since 1920", "2048 x 1024"].iter().all(|w| title[0].text.contains(w)), "{title:?}");
    // One of several, and one that arrows lead to, is none.
    for no in ["Mill [40 people]\nFarm [3 people]\nShop [2 people]\nBank\n", "Mill [40 people]\nFarm -> Mill\nShop -> Mill\nBank\n"] {
        assert!(!drawn("compact-no-title", no).solids().any(crate::snug::is_title), "{no}");
    }
    assert!(drawn("compact-words-title", "Who looks after what\nChair -> Money\nChair -> Youth\nChair -> Letters\n").solids().any(crate::snug::is_title));
}
/// What comes later with the name of a heading goes to it, and a heading without anything takes no room.
#[test]
fn headings_wait_for_what_belongs_below_them() {
    let h = fresh("compact-wait");
    scribble(&h, "Prices [heading]\nPeople [heading]\nAda: bakes\nBen: sells\n");
    let shown = |b: &Board| b.solids().filter(|i| !crate::compact::hidden(i)).map(|i| i.text.split('\n').next().unwrap().to_string()).collect::<Vec<_>>();
    assert!(!shown(&h.state().board).contains(&"Prices".to_string()));
    scribble(&h, "Prices\n  | Bread | Euro |\n  | Rye | 4 |\n  | Oat | 5 |\nPeople\n  | Name | Since |\n  | Ada | 2019 |\n  | Ben | 2021 |\n");
    let b = h.state().board.clone();
    let table = |t: &str| b.solids().find(|i| i.kind == Kind::Table && i.text.contains(t)).unwrap().clone();
    let (prices, people, ada) = (table("Rye"), table("2019"), b.solids().find(|i| i.text.starts_with("Ada\n")).unwrap());
    let head = b.solids().find(|i| i.text == "People" && i.kind == Kind::Text).unwrap();
    assert_eq!(b.solids().filter(|i| i.text.starts_with("Prices")).count(), 1);
    assert!((prices.y < head.y || prices.x + prices.w < head.x) && head.y < people.y && people.y < ada.y, "{} {} {} {}", prices.y, head.y, people.y, ada.y);
}
/// Arrows to all children are one arrow to the part, and both ends of an arrow may have a line of their own.
#[test]
fn arrows_say_it_once() {
    let b = drawn("compact-once", "Club [420 members]\nTeams:\n  Chess: 30 people\n  Rowing: 60 people\n  Choir: 20 people\nClub -> Chess\nClub -> Rowing\nClub -> Choir\n");
    let arrows: Vec<&Item> = b.arrows().collect();
    assert_eq!(arrows.len(), 1);
    assert_eq!(b.get(arrows[0].to.as_ref().unwrap()).unwrap().kind, Kind::Section);
    let b = drawn("compact-both", "Chair: Ada -> Treasurer: Ben\nChair -> Secretary: Cleo\nMill -> Shop: by van\n");
    assert!(b.solids().any(|i| i.text == "Secretary\nCleo"), "{:?}", b.solids().map(|i| &i.text).collect::<Vec<_>>());
    assert_eq!(b.arrows().filter(|a| !a.text.is_empty()).map(|a| a.text.as_str()).collect::<Vec<_>>(), ["by van"]);
}
/// Steps in the only part with steps have a colour each.
#[test]
fn steps_in_a_part_have_their_colours() {
    let b = drawn("compact-hues", "Goes in:\n  Corn: from the field\nThe steps:\n  Clean -> Grind -> Sift -> Pack\nComes out:\n  Flour: in bags\nCorn -> Clean\nPack -> Flour\n");
    let hues: std::collections::HashSet<&str> = b.solids().filter(|i| ["Clean", "Grind", "Sift", "Pack"].contains(&i.text.as_str())).map(|i| i.hue.as_str()).collect();
    assert_eq!(hues.len(), 4, "{hues:?}");
}

/// A name never goes missing below a column, and long numbers can be read.
#[test]
fn charts_keep_their_names_and_numbers_their_signs() {
    let b = drawn("compact-long", "Money:\n  Spent [columns]:\n    | Halls | 34000 |\n    | Trainers | 138000 |\n    | Travel | 11000 |\n    | Insurance against rain | 4000 |\n  - a note\nTown [63000 people, 10115 Berlin]\nHall [cost 12500 euro]\nList:\n  | Place | Zip code | People |\n  | North | 10115 | 23500 |\n  | South | 10117 | 1250000 |\n");
    let mut chart = b.solids().find(|i| i.text.starts_with("Spent")).unwrap().clone();
    chart.w = 210.0;
    let words = crate::plot::plan(&chart).labels.iter().map(|l| l.text.clone()).collect::<Vec<_>>().join(" ");
    for w in ["Insurance", "rain", "Trainers", "138,000", "4000"] { assert!(words.contains(w), "{w}: {words}") }
    let seen = words_of(&b).into_iter().map(|w| w.0).collect::<Vec<_>>().join("|");
    for w in ["63,000 people", "10115 Berlin", "12,500 euro", "|10115|", "23,500", "1,250,000"] { assert!(seen.contains(w), "{w}: {seen}") }
    for (t, to) in [("9999", "9999"), ("12345.6", "12,345.6"), ("12,345", "12,345"), ("$45000", "$45,000"), ("v12345", "v12345"), ("2048x10240", "2048x10240"), ("-150000", "-150,000")] { assert_eq!(crate::chart::thousands(t, ","), to) }
}

/// `# Title` said again, or with another line below it, is the same title.
#[test]
fn a_title_is_there_once() {
    let h = fresh("compact-title");
    scribble(&h, "# Plan: for spring [cost $4]\nShop -> Bank\n");
    scribble(&h, "# Plan\nMail\n");
    scribble(&h, "# Plan for summer: a long one [cost $5, time 3 days]\n");
    let b = h.state().board.clone();
    let titles: Vec<&Item> = b.solids().filter(|i| i.kind == Kind::Text).collect();
    assert_eq!(titles.len(), 1);
    assert_eq!((titles[0].text.as_str(), titles[0].facts.len(), h.state().title.as_str()), ("Plan for summer\na long one", 2, "Plan for summer"));
    let look = write(&b, &Show { title: Some("Plan for summer"), places: false, only_open: false, inside: None, level: 1, only: None });
    assert!(look.starts_with("# Plan for summer: a long one [cost $5, time 3 days]\n"), "{look}");
}

#[test]
fn what_a_person_moves_stays_there_and_tidy_brings_it_back() {
    let h = fresh("compact-hand");
    scribble(&h, PARCEL);
    let first = h.state().board.clone();
    h.person_change(1, 1, &[json!({ "set": "inside-every-stop", "to": { "x": 2000, "y": 30 } }), json!({ "set": "depot", "to": { "x": 1500, "y": 900 } })], None);
    let moved = h.state().board.clone();
    assert!(moved.items["depot"].by_hand && moved.items["inside-every-stop"].by_hand && !moved.items["bicycle"].by_hand);
    for (id, i) in &moved.items {
        if !["inside-every-stop", "depot"].contains(&id.as_str()) {
            assert_eq!(i.rect(), first.items[id].rect(), "{id} moved along");
        }
    }
    scribble(&h, "A boat -> At your door");
    let later = h.state().board.clone();
    for id in ["inside-every-stop", "depot"] {
        assert_eq!((later.items[id].x, later.items[id].y), (moved.items[id].x, moved.items[id].y), "{id} jumped back");
    }
    // Undone, it is where White had put it. Tidied, all of it is in order again.
    let ask = crate::model::Fields::new();
    let after = crate::change::tidy(&later, &ask, &crate::change::Context { by_person: true, ..Default::default() }).unwrap().0;
    assert!(after.items.values().all(|i| !i.by_hand));
    neat(&after, "tidied");
    let home = |b: &Board| b.parent("depot").map(|p| p.id.clone());
    assert_eq!(home(&after), home(&later), "it is in the section it lies in, or in none");
}

#[test]
fn an_old_board_changes_only_when_a_person_tidies_it() {
    let h = hub("compact-old");
    scribble(&h, "Shop -> Bank: pays\nRoom:\n  Table\n  Chair\n");
    let old = h.state().board.clone();
    assert!(!old.snug && old.items.values().all(|i| !i.snug && i.hue.is_empty()));
    // Another palette is only paint, and one step to undo.
    h.set_palette(1, "sunset");
    let now = h.state().board.clone();
    assert_eq!((now.palette.as_str(), now.items == old.items), ("sunset", true));
    h.person_undo(1, true, None);
    assert_eq!(h.state().board.palette, "");
    let after = crate::change::tidy(&old, &Default::default(), &crate::change::Context { by_person: true, ..Default::default() }).unwrap().0;
    assert!(after.snug && after.solids().all(|i| i.snug));
    neat(&after, "an old one");
    // An agent that tidies leaves it an old one.
    h.agent_change(&claude(), "", |b, c| crate::change::tidy(b, &Default::default(), c)).unwrap();
    let now = h.state().board.clone();
    assert!(!now.snug && now.items.values().all(|i| !i.snug));
}

#[test]
fn the_file_keeps_it_and_an_old_file_stays_old() {
    let b = drawn("compact-file", &format!("[palette #C2410C]\n{WEEK}"));
    let text = crate::store::write("x", "Week", &b, &[]);
    let back = crate::store::read(&text).unwrap().board;
    assert_eq!((back.snug, back.palette.as_str(), &back.items), (true, "#C2410C", &b.items));
    assert!(!crate::store::read("{\"format\": \"board 1\", \"title\": \"Old\", \"items\": []}").unwrap().board.snug);
}

/// All words of a picture against what is really behind them.
fn hard_to_read(b: &Board, paint: &Paint) -> Vec<String> {
    let p = crate::draw::svg(b, None, paint, false, Path::new(""));
    let mut ground = String::new();
    let mut rest = p.svg.as_str();
    while let Some(k) = rest.find("<text ") {
        ground += &rest[..k];
        rest = &rest[k..];
        rest = &rest[rest.find("</text>").unwrap() + 7..];
    }
    ground += rest;
    let mut behind = crate::draw::svg(b, None, paint, false, Path::new(""));
    behind.svg = ground;
    let png = resvg::tiny_skia::Pixmap::decode_png(&crate::draw::png(&behind, 1.0, 16_000.0).unwrap()).unwrap();
    let doc = roxmltree::Document::parse(&p.svg).unwrap();
    let mut bad = vec![];
    for t in doc.descendants().filter(|n| n.has_tag_name("text")) {
        let get = |a: &str| t.attribute(a).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
        let (mut x, mut y, size) = (get("x") - p.area.x, get("y") - p.area.y, get("font-size"));
        for g in t.ancestors() {
            if let Some((dx, dy)) = g.attribute("transform").and_then(|t| t.strip_prefix("translate(")?.split_once(')')?.0.split_once([' ', ','])) {
                (x, y) = (x + dx.trim().parse::<f64>().unwrap(), y + dy.trim().parse::<f64>().unwrap());
            }
        }
        let words: String = t.descendants().filter_map(|n| n.text()).collect();
        let Some(ink) = t.attribute("fill").filter(|f| f.starts_with('#')) else { continue };
        let much = t.attribute("opacity").or(t.attribute("fill-opacity")).and_then(|o| o.parse().ok()).unwrap_or(1.0);
        let from = if t.attribute("text-anchor") == Some("end") { -1.0 } else if t.attribute("text-anchor") == Some("middle") { 0.0 } else { 1.0 };
        let mut all: Vec<f64> = (0..5).filter_map(|k| {
            let at = (x + from * size * (0.2 + 0.09 * k as f64 * words.chars().count().min(12) as f64), y - size * 0.3);
            let c = png.pixel(at.0.round() as u32, at.1.round() as u32)?;
            let back = format!("#{:02X}{:02X}{:02X}", c.red(), c.green(), c.blue());
            Some(contrast(&mix(&back, &ink[..7], much), &back))
        }).collect();
        all.sort_by(f64::total_cmp);
        // One dot of the ground does not count.
        if all.get(1).is_some_and(|c| *c < 4.45) {
            bad.push(format!("\"{words}\" {ink}: {:.2}", all[1]));
        }
    }
    bad
}

#[test]
fn all_words_can_be_read_in_every_palette_and_on_every_colour() {
    let marks = "Marks:\n  Red [red, 14 km]\n  Blue [blue, new, icon mail]: a line below\n  Full [green, fill]: a line below\n  Own [#D6508F, new]: a line below\n  Pale [#EFE3C0, tag]: a line below\n  Dark [#101820]: a line below\n  ! It hurts\n  = We chose\n  Later [later]: a line below\n  Now [suggested]: a line below\n  - `code` and **bold** and [a page](https://example.com)\nA -> B: words on it [red]\n";
    let mut bad = vec![];
    for name in crate::palette::NAMES.iter().copied().chain(["#C2410C", "#F6D9E4", "#1F6F54", "#808080", "#FFFFFF", "#000000", "#4B2E83", "#FFE600", "#00C2FF"]) {
        let paint = crate::palette::paint(name);
        for (k, lines) in BOARDS.iter().copied().chain([marks]).enumerate() {
            let b = drawn("compact-read", &lines.replace("palette night", "cost 3 euro"));
            let b = b.level(&b.tree(), None);
            bad.extend(hard_to_read(&b, paint).into_iter().map(|w| format!("{name}, board {k}: {w}")));
        }
    }
    assert!(bad.is_empty(), "{} \n{}", bad.len(), bad.join("\n"));
}

#[test]
fn a_thousand_things_are_laid_out_in_no_time() {
    let mut lines = String::from("# Large\n");
    for k in 0..100 {
        lines += &format!("Part {k}:\n");
        (0..9).for_each(|n| lines += &format!("  Thing {k} {n}: with a line [{n} kg]\n"));
        (1..9).for_each(|n| lines += &format!("  Thing {k} {} -> Thing {k} {n}\n", n - 1));
    }
    let h = fresh("compact-large");
    scribble(&h, &lines);
    let b = h.state().board.clone();
    assert!(b.solids().count() > 1000);
    neat(&b, "a large one");
    let t = std::time::Instant::now();
    scribble(&h, "One more -> Thing 50 3\n");
    let took = t.elapsed().as_millis();
    let t = std::time::Instant::now();
    h.person_change(1, 1, &[json!({ "set": "thing-3-3", "to": { "x": 9, "y": 9 } })], None);
    let hand = t.elapsed().as_millis();
    eprintln!("a line on a large board: {took} ms, a move by hand: {hand} ms");
    assert!(took < 6000 && hand < 400, "{took} ms, {hand} ms");
}

/// Where everything leads to everything there is no order to find, and none is looked for long.
#[test]
fn a_tangle_takes_no_time() {
    let mut lines = String::from("Round 1 -> Round 2 -> Round 3 -> Round 1\n");
    for a in 0..45 {
        ((a + 1)..45).rev().for_each(|b| lines += &format!("Node {a} -> Node {b}\n"));
    }
    let t = std::time::Instant::now();
    let h = fresh("compact-tangle");
    scribble(&h, &lines);
    let b = h.state().board.clone();
    neat(&b, "a tangle");
    assert!(t.elapsed().as_secs() < 20, "{:?}", t.elapsed());
    assert!(["round-1", "round-2", "round-3"].iter().all(|i| !b.items[*i].hue.is_empty()), "also what goes round has colours");
}

/// The page has to come to the same places and colours: `web/tests/compact.test.ts` reads what is written here.
#[test]
fn the_page_and_the_program_agree_on_compact_boards() {
    let n = |v: f64| (v * 100.0).round() / 100.0;
    let mut cases = vec![];
    for lines in BOARDS.iter().map(|b| b.to_string()).chain((0..54).map(random_lines)) {
        let h = fresh("compact-cases");
        scribble(&h, &lines);
        let b = h.state().board.clone();
        let short = crate::snug::short_ways(&b);
        let routes: serde_json::Map<String, Value> = crate::route::routes(&b).into_iter().map(|(id, r)| (id.clone(), json!([short.contains_key(&id), r.points.iter().map(|p| [n(p.0), n(p.1)]).collect::<Vec<_>>(), [n(r.label.0), n(r.label.1)]]))).collect();
        let things: serde_json::Map<String, Value> = b.solids().map(|i| {
            let (s, t) = (crate::look::sides(i), crate::look::outer(i));
            let grid = (i.kind == Kind::Table && !crate::chart::is(i)).then(|| {
                let g = crate::table::grid(i);
                let w = g.wise.unwrap();
                let sides: Vec<Vec<&str>> = g.sides.iter().map(|r| r.iter().map(|s| match s { crate::table::Side::Left => "left", crate::table::Side::Center => "center", crate::table::Side::Right => "right" }).collect()).collect();
                json!({ "xs": g.xs.iter().map(|x| n(*x)).collect::<Vec<_>>(), "ys": g.ys.iter().map(|x| n(*x)).collect::<Vec<_>>(), "quiet": w.quiet, "best": w.best, "right": w.right, "bars": w.bars, "own_rows": w.own_rows, "own_column": w.own_column, "tiles": w.tiles, "sides": sides })
            });
            let usual = if crate::chart::is(i) { let u = crate::plot::usual(i); json!([u.0, u.1]) } else if i.kind == Kind::Table { json!(crate::table::usual(i)) } else { Value::Null };
            (i.id.clone(), json!({ "high": crate::look::height_for(i), "sides": [n(s.0), n(s.1), n(s.2), n(s.3)], "outer": [n(t.x), n(t.y), n(t.w), n(t.h)], "card": crate::compact::is_card(&b, i), "grid": grid, "usual": usual,
                "title": (i.kind == Kind::Section).then(|| { let t = crate::snug::title(i); [n(t.x), n(t.y), n(t.w), n(t.h)] }) }))
        }).collect();
        cases.push(json!({ "items": b.in_order().iter().map(|i| i.fields()).collect::<Vec<_>>(), "routes": routes, "things": things }));
    }
    let worn: Vec<Item> = ["ink", "red", "#8A5A36", "#EFE3C0"].iter().flat_map(|c| [Style::Fill, Style::Outline, Style::Dashed].iter().flat_map(move |s| [Kind::Box, Kind::Note].map(|k| Item { color: c.to_string(), style: *s, ..Item::new("i", k) }))).chain([Item { hue: "teal".into(), snug: true, ..Item::new("i", Kind::Box) }]).collect();
    let paints: serde_json::Map<String, Value> = ["night", "sand", "#C2410C"].iter().map(|p| {
        let look = crate::palette::paint(p);
        let seen = |i: &Item| Item { color: if i.color == "ink" && !i.hue.is_empty() { i.hue.clone() } else { i.color.clone() }, ..i.clone() };
        let panes = ["ink", "red", "#8A5A36"].map(|c| look.pane(c));
        (p.to_string(), json!({ "look": crate::palette::value(p), "bodies": worn.iter().map(|i| look.body(&seen(i))).collect::<Vec<_>>(), "panes": panes }))
    }).collect();
    let text = format!("{{\"worn\":{},\n\"paints\":{},\n\"cases\":[\n{}\n]}}\n", json!(worn.iter().map(Item::fields).collect::<Vec<_>>()), json!(paints), cases.iter().map(Value::to_string).collect::<Vec<_>>().join(",\n"));
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/web/tests/compact-cases.json");
    if std::env::var("UPDATE").is_ok() {
        std::fs::write(path, &text).unwrap();
    }
    assert!(std::fs::read_to_string(path).unwrap_or_default() == text, "run UPDATE=1 cargo test, then npm test in web/");
}

/// Programs that do not know the compact way have to see that in the first line of a file. All others stay as they were.
#[test]
fn a_file_says_how_new_it_is() {
    let text = |h: &Hub| crate::store::write("", "Plan", &h.state().board, &[]);
    let (new, old) = (fresh("compact-format"), hub("compact-format-old"));
    for h in [&new, &old] { scribble(h, "Shop -> Bank\n"); }
    assert!(text(&new).starts_with("{\n  \"format\": \"board 2\"") && text(&old).starts_with("{\n  \"format\": \"board 1\""));
    for h in [&new, &old] { assert_eq!(crate::store::read(&text(h)).unwrap().board.items, h.state().board.items); }
}
