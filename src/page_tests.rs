//! What a page promises: rows from one edge, equally far apart, in the order things were written, and that it stays one.

use crate::chalk::Reader;
use crate::hub::{Draw, Hub, Who};
use crate::model::{Board, Item, Kind, Rect};
use crate::tests::{hub, no_overlaps};

fn draw(h: &Hub, lines: &str) {
    let who = Who { key: "pipe:1".into(), name: "Claude".into(), agent: true };
    let mut r = Reader::default();
    let n = r.number(lines);
    let d = h.draw(&who, &mut r, n, Draw::default());
    assert_eq!(d.problems, [], "{lines}");
}
fn board(name: &str, lines: &str) -> Board {
    let h = hub(name);
    draw(&h, lines);
    let b = h.state().board.clone();
    no_overlaps(&b);
    b
}
fn at(b: &Board, name: &str) -> Rect {
    b.solids().find(|i| i.text.split('\n').next() == Some(name)).unwrap_or_else(|| panic!("no {name}")).rect()
}
/// The rows of a page: names of what begins at the same height, from top to bottom and left to right.
fn rows(b: &Board) -> Vec<Vec<String>> {
    let mut tops: Vec<&Item> = b.solids().filter(|i| b.parent(&i.id).is_none()).collect();
    // With its name, which a table has inside and a section above.
    let top = |i: &Item| crate::look::outer(i).y;
    tops.sort_by(|a, b| top(a).total_cmp(&top(b)).then(a.x.total_cmp(&b.x)));
    let mut out: Vec<(f64, Vec<&Item>)> = vec![];
    for i in tops {
        match out.last_mut().filter(|r| (r.0 - top(i)).abs() < 1.5) {
            Some(r) => r.1.push(i),
            None => out.push((top(i), vec![i])),
        }
    }
    out.iter_mut().for_each(|r| r.1.sort_by(|a, b| a.x.total_cmp(&b.x)));
    // All rows begin at the same edge, and are equally far apart.
    let left = out[0].1[0].x;
    assert!(out.iter().all(|r| (r.1[0].x - left).abs() < 1.0), "{:?}", out.iter().map(|r| r.1[0].x).collect::<Vec<_>>());
    let ends: Vec<f64> = out.iter().map(|r| r.1.iter().map(|i| i.rect().bottom()).fold(0.0, f64::max)).collect();
    let gaps: Vec<f64> = out.iter().skip(1).zip(&ends).map(|(r, e)| r.1.iter().map(|i| crate::look::outer(i).y).fold(f64::INFINITY, f64::min) - e).collect();
    assert!(gaps.iter().all(|g| (g - 72.0).abs() < 1.5), "{gaps:?}");
    out.into_iter().map(|r| r.1.iter().map(|i| i.text.split('\n').next().unwrap().to_string()).collect()).collect()
}

const PROJECT: &str = "# Parcels
In short:
  Send anything: Picked up at the door
  Goal: There on the next day
How it works:
  Order -> Pick up -> Sort -> Drive -> Hand over -> Tell the sender
How it gets better:
  Watch the vans -> Try a new way -> Count late parcels -> Keep the best
Where it stands:
  | What | Now | Goal |
  | Late | 4 | 1 |
  | Lost | 2 | 0 |
Next and open:
  ! Towers without names
  [ ] Try it in one town
Keep the best -> Drive: every month";

#[test]
fn a_project_stands_in_rows_and_the_second_flow_leads_straight_into_the_first() {
    let b = board("page-1", PROJECT);
    let want = [vec!["In short"], vec!["How it works"], vec!["How it gets better"], vec!["Where it stands", "Next and open"]];
    assert_eq!(rows(&b), want);
    // The arrow between the two flows has no corner.
    assert_eq!(at(&b, "Keep the best").cx(), at(&b, "Drive").cx());
    let way = &crate::route::routes(&b)[&b.arrows().find(|a| a.text == "every month").unwrap().id];
    assert_eq!(way.points.len(), 2, "{:?}", way.points);
    // Where somebody says how sections stand to each other, it comes to the same.
    let said = PROJECT.replace("How it works:", "How it works [below In short]:").replace("Next and open:", "Next and open [right of Where it stands]:");
    assert_eq!(rows(&board("page-2", &said)), want);
}

#[test]
fn a_missing_part_leaves_no_hole_and_an_unplanned_one_goes_where_there_is_room() {
    let less = PROJECT.split("\nHow it gets better:").next().unwrap().to_string() + "\nWhere it stands:" + PROJECT.split("Where it stands:").nth(1).unwrap().split("\nKeep the best").next().unwrap();
    assert_eq!(rows(&board("page-3", &less)), [vec!["In short"], vec!["How it works"], vec!["Where it stands", "Next and open"]]);
    // Written behind the flow, but never out to its right.
    let more = PROJECT.replace("How it gets better:", "Vans:\n  Small van\n  Big van\nHow it gets better:");
    assert_eq!(rows(&board("page-4", &more)), [vec!["In short"], vec!["How it works"], vec!["How it gets better"], vec!["Where it stands", "Next and open", "Vans"]]);
}

#[test]
fn sections_that_a_form_does_not_know_do_not_make_the_page_a_tower() {
    // Written by a model like this: two more sections with arrows, tied to the first flow.
    let b = board("page-10", &PROJECT.replace("Where it stands:", "Partners:\n  Corner shops -> Night buses\n  Corner shops -> Bike riders\nSafety:\n  Locked vans -> Cameras\nWhere it stands:").replace("Keep the best -> Drive: every month", "Keep the best -> Drive: every month\nNight buses -> Hand over\nCorner shops -> Locked vans"));
    let rows = rows(&b);
    assert!(rows.len() <= 5 && rows[..3] == [vec!["In short"], vec!["How it works"], vec!["How it gets better"]], "{rows:?}");
    let all = Rect::around(&b.solids().map(crate::look::outer).collect::<Vec<_>>()).unwrap();
    assert!(all.w / all.h > 1.2, "{all:?}");
}

#[test]
fn a_flow_that_is_too_long_goes_on_below_and_reads_from_the_left_again() {
    let steps: Vec<String> = (1..=11).map(|n| format!("Step number {n}")).collect();
    let b = board("page-5", &format!("Before:\n  Read this\nSteps:\n  {}\nAfter:\n  Tell the team", steps.join(" -> ")));
    let (first, last) = (at(&b, "Step number 1"), at(&b, "Step number 11"));
    let second: Vec<&String> = steps.iter().filter(|s| at(&b, s).y > first.bottom()).collect();
    assert_eq!((second.len(), at(&b, second[0]).x), (5, first.x), "{second:?}");
    assert!(last.right() < 1700.0);
    // A short one stays in one line.
    let b = board("page-6", &format!("Before:\n  Read this\nSteps:\n  {}", steps[..5].join(" -> ")));
    assert_eq!(at(&b, "Step number 5").y, at(&b, "Step number 1").y);
}

#[test]
fn a_page_stays_one_while_an_agent_adds_to_it_until_a_person_moves_something() {
    let h = hub("page-7");
    draw(&h, PROJECT);
    let corner = at(&h.state().board, "In short");
    draw(&h, "Next and open:\n  ? Who pays for towers\n  ! Vans are old\n  [ ] Ask the drivers\nHow it works:\n  Sort -> Weigh -> Drive");
    let b = h.state().board.clone();
    no_overlaps(&b);
    assert_eq!(rows(&b)[1..], [vec!["How it works"], vec!["How it gets better"], vec!["Where it stands", "Next and open"]]);
    assert_eq!((at(&b, "In short").x, at(&b, "In short").y), (corner.x, corner.y));
    // A new section comes in the next row, or at the end of the last one.
    draw(&h, "People:\n  Two drivers");
    let b = h.state().board.clone();
    assert!(rows(&b).last().unwrap().contains(&"People".to_string()), "{:?}", rows(&b));
    // Now a person puts a section where they want it. From then on nothing of what is there moves.
    let id = b.solids().find(|i| i.text == "People").unwrap().id.clone();
    let ops: Vec<_> = b.contents(&id).into_iter().chain([id.clone()]).map(|i| serde_json::json!({ "set": i, "to": { "x": b.items[&i].x + 900.0, "y": b.items[&i].y + 500.0 } })).collect();
    crate::tests::person(&h, serde_json::json!(ops));
    let before = h.state().board.clone();
    draw(&h, "Costs:\n  Fuel");
    let b = h.state().board.clone();
    no_overlaps(&b);
    for i in before.solids() {
        assert_eq!(b.items[&i.id].rect(), i.rect(), "{}", i.text);
    }
}

#[test]
fn boxes_of_two_sections_that_belong_together_stand_over_each_other() {
    let b = board("page-8", "Options:\n  Rent\n  Buy\n  Borrow it\nFor and against:\n  Nothing to look after\n  Cheap after two years\n  Free, but not on Sundays\nRent -> Nothing to look after\nBuy -> Cheap after two years\nBorrow it -> Free, but not on Sundays");
    for (a, c) in [("Rent", "Nothing to look after"), ("Buy", "Cheap after two years"), ("Borrow it", "Free, but not on Sundays")] {
        assert_eq!(at(&b, a).cx(), at(&b, c).cx());
    }
    let order = crate::order::order(&b);
    assert!(order.points > 92.0, "{}", order.words());
}

#[test]
fn every_form_with_rows_is_laid_out_like_them() {
    let h = hub("page-9");
    let library = crate::frame::Library::of(None, None);
    assert!(library.forms.iter().filter(|f| !f.rows.is_empty()).count() >= 30);
    drop(h);
    for f in library.forms.iter().filter(|f| !f.rows.is_empty() && !f.rows.iter().flatten().any(|p| p.starts_with('<'))) {
        let parts: Vec<String> = f.parts.iter().map(|p| format!("{}:\n  One of {}\n  Two of {}", p.name, p.name, p.name)).collect();
        let b = board(&format!("page-f-{}", f.key), &parts.join("\n"));
        let kind = |b: &Board| b.solids().filter(|i| i.kind == Kind::Section).count();
        assert_eq!(kind(&b), f.parts.len());
        assert_eq!(rows(&b), f.rows, "{}", f.key);
    }
}

#[test]
fn a_part_shrinks_when_something_leaves_it() {
    let h = hub("page-11");
    draw(&h, "In short:\n  Smoother: from one -> Sixty frames\n  Goal: Be faster than the others\nHow it works:\n  Video in -> Find motion -> Paint -> Watch\nHow it gets better:\n  Train -> Score -> Speed -> Train\n  Speed -> Find motion\nWhere it stands:\n  Result [table]:\n    | What | Now | Goal |\n    | Time | 54 | 34 |\nNext and open:\n  ! Slow");
    draw(&h, "remove Goal: Be faster than the others");
    let b = h.state().board.clone();
    assert!(at(&b, "In short").h < 130.0, "{:?}", at(&b, "In short"));
    // The row with the way back is a row, and that way runs below it.
    let row = ["Train", "Score", "Speed"].map(|n| at(&b, n));
    assert!(row.iter().all(|r| r.cy() == row[0].cy()), "{row:?}");
    let back = b.arrows().find(|a| a.from.as_deref() == Some("speed") && a.to.as_deref() == Some("train")).unwrap();
    let way = &crate::route::routes(&b)[&back.id].points;
    let frame = at(&b, "How it gets better");
    assert!(way.len() == 4 && way[1].1 > row[0].bottom() + 8.0 && way[1].1 < frame.bottom() - 8.0, "{way:?}");
    // Also when a person has moved another part, so that the page is no page any more.
    let h = hub("page-12");
    draw(&h, "In short:\n  One thing\n  Another thing\n  A third one\nLater:\n  Much more");
    let b = h.state().board.clone();
    assert!(at(&b, "One thing").x < at(&b, "Another thing").x && at(&b, "Another thing").x < at(&b, "A third one").x, "in the order they were written");
    let id = b.solids().find(|i| i.text == "Later").unwrap().id.clone();
    let ops: Vec<_> = b.contents(&id).into_iter().chain([id]).map(|i| serde_json::json!({ "set": i, "to": { "x": b.items[&i].x + 900.0, "y": b.items[&i].y + 500.0 } })).collect();
    crate::tests::person(&h, serde_json::json!(ops));
    draw(&h, "remove Another thing");
    let after = h.state().board.clone();
    assert!(at(&after, "In short").w < at(&b, "In short").w - 100.0);
    assert_eq!((at(&after, "One thing"), at(&after, "A third one").x), (at(&b, "One thing"), at(&b, "Another thing").x), "the others close up");
}
