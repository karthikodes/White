//! Two hundred made-up flows with branches, skips and parts, always the same ones: does any arrow run through a box it has
//! nothing to do with? What comes out is counted, so a change of the layout or of the arrows can be judged.

use crate::model::{Board, Item, Kind, Rect};
use crate::route::{crosses, routes};

/// The same row of numbers for the same start, everywhere.
struct Dice(u64);
impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn to(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn chance(&mut self, percent: usize) -> bool {
        self.to(100) < percent
    }
}

/// One to four parts of three to seven steps, or loose steps only. Some steps are skipped, some arrows lead from part to part.
pub fn flow(n: u64) -> String {
    const WORDS: [&str; 12] = ["Check", "Pack", "Send", "Weigh", "Reserve stock", "Ask the manager", "Write bill", "Print", "Sort", "Count again", "Close", "Tell the customer"];
    let d = &mut Dice(0x9E37_79B9_7F4A_7C15 ^ (n + 1).wrapping_mul(0xBF58_476D_1CE4_E5B9));
    let parts = d.to(4) + usize::from(n % 5 != 0);
    let mut lines = vec![];
    let mut names: Vec<Vec<String>> = vec![];
    for p in 0..parts.max(1) {
        let steps: Vec<String> = (0..3 + d.to(5)).map(|k| format!("{} {}{}", WORDS[d.to(WORDS.len())], (b'A' + p as u8) as char, k + 1)).collect();
        let tab = if parts > 0 { "  " } else { "" };
        if parts > 0 {
            lines.push(format!("Part {}:", p + 1));
        }
        let shape = |d: &mut Dice, s: &str| if d.chance(15) { format!("{s} [diamond]") } else { s.to_string() };
        lines.push(format!("{tab}{}", steps.iter().map(|s| shape(d, s)).collect::<Vec<_>>().join(" -> ")));
        for from in 0..steps.len() - 2 {
            if d.chance(35) {
                let to = from + 2 + d.to(steps.len() - from - 2);
                let label = if d.chance(40) { ": no" } else { "" };
                lines.push(format!("{tab}{} -> {}{label}", steps[from], steps[to]));
            }
        }
        names.push(steps);
    }
    if parts > 0 {
        lines.push(format!("Start -> {}", names[0][0]));
        for p in 1..names.len() {
            lines.push(format!("{} -> {}", names[p - 1].last().unwrap(), names[p][0]));
            if d.chance(50) {
                let (a, b) = (d.to(names[p - 1].len()), d.to(names[p].len()));
                lines.push(format!("{} ..> {}: also", names[p - 1][a], names[p][b]));
            }
        }
        for (p, steps) in names.iter().enumerate() {
            if p + 1 == names.len() || d.chance(40) {
                lines.push(format!("{} -> End", steps.last().unwrap()));
            }
            if d.chance(40) {
                lines.push(format!("{} -> End: no", steps[d.to(steps.len() - 1)]));
            }
        }
    }
    lines.join("\n")
}

/// Arrows that go through a box, a note or the name of a part, arrows that lie on another one so that one cannot tell them
/// apart, and all arrows.
#[derive(Default, Debug, PartialEq)]
pub struct Count {
    pub through: usize,
    pub names: usize,
    pub on_others: usize,
    /// Heads with less of a straight line before them than they are long.
    pub squeezed: usize,
    /// Lines with a step so small that it looks like a slip.
    pub steps: usize,
    pub arrows: usize,
}
/// How much of the last piece is straight, as it is drawn.
fn before_head(p: &[(f64, f64)]) -> f64 {
    let (a, b) = (p[p.len() - 2], p[p.len() - 1]);
    let last = (a.0 - b.0).hypot(a.1 - b.1);
    if p.len() < 3 { last } else { last - crate::draw::corner(p, p.len() - 2, crate::model::Heads::End, 14.0) }
}
pub fn count(b: &Board) -> Count {
    let ways = routes(b);
    let mut out = Count { arrows: ways.len(), ..Default::default() };
    let things: Vec<&Item> = b.solids().filter(|i| i.kind != Kind::Pen).collect();
    for (id, way) in &ways {
        let a = b.get(id).unwrap();
        let own = |i: &Item| a.from.as_ref() == Some(&i.id) || a.to.as_ref() == Some(&i.id);
        let cuts = |r: Rect| way.points.windows(2).any(|w| crosses(w[0], w[1], &r));
        out.through += usize::from(things.iter().any(|i| i.kind != Kind::Section && !own(i) && cuts(i.rect().grow(-2.0))));
        out.names += usize::from(things.iter().any(|i| i.kind == Kind::Section && !i.text.is_empty() && !own(i) && cuts(crate::look::title(i))));
        out.squeezed += usize::from(a.heads != crate::model::Heads::None && before_head(&way.points) < 11.5);
        out.steps += usize::from(way.points.windows(2).any(|w| (w[0].0 - w[1].0).hypot(w[0].1 - w[1].1) < 6.0));
        let lies = |o: &[(f64, f64)]| way.points.windows(2).any(|w| {
            let shared = |a: f64, b: f64, c: f64, d: f64| a.max(b).min(c.max(d)) - a.min(b).max(c.min(d)) > 24.0;
            let flat = |w: &[(f64, f64)]| (w[0].1 - w[1].1).abs() < 0.5;
            if flat(w) != flat(o) { false } else if flat(w) { (w[0].1 - o[0].1).abs() < 4.0 && shared(w[0].0, w[1].0, o[0].0, o[1].0) } else { (w[0].0 - o[0].0).abs() < 4.0 && shared(w[0].1, w[1].1, o[0].1, o[1].1) }
        });
        out.on_others += usize::from(ways.iter().any(|(o, other)| {
            let o = b.get(o).unwrap();
            // Two that begin or end together may share a piece.
            let apart = o.id != a.id && a.from != o.from && a.to != o.to;
            apart && other.points.windows(2).any(&lies)
        }));
    }
    out
}

#[test]
fn arrows_go_round_what_they_skip() {
    let mut all = Count::default();
    let mut worst = vec![];
    let mut time = std::time::Duration::ZERO;
    for n in 0..200 {
        let b = crate::chalk_tests::board(&format!("flow-{n}"), &flow(n));
        let from = std::time::Instant::now();
        let c = count(&b);
        time += from.elapsed();
        if c.through > 0 {
            worst.push((c.through, n));
        }
        all = Count { through: all.through + c.through, names: all.names + c.names, on_others: all.on_others + c.on_others, squeezed: all.squeezed + c.squeezed, steps: all.steps + c.steps, arrows: all.arrows + c.arrows };
    }
    worst.sort_by(|a, b| b.cmp(a));
    // To look at one: FLOWS=folder writes the lines of all that are not right.
    if let Ok(folder) = std::env::var("FLOWS") {
        worst.iter().for_each(|w| std::fs::write(format!("{folder}/{}.txt", w.1), flow(w.1)).unwrap());
    }
    println!("{all:?}, in {} flows, the worst {:?}, {time:?}", worst.len(), &worst[..worst.len().min(12)]);
    // Before arrows went round boxes it was 23 through boxes, 5 through names and 61 on others.
    assert!(all.through <= 2 && all.names <= 4 && all.on_others <= 52 && all.squeezed == 0, "{all:?}");
}

/// From a report: the arrow "no" ran through "Ask manager" and its words.
#[test]
fn what_is_skipped_is_not_crossed_out() {
    let b = crate::chalk_tests::board("skip", "\
Order -> Big order
Order -> Small order
Big orders:
  Big order -> Check stock -> Reserve -> Over limit? [diamond]
  Over limit? -> Ask manager: yes
  Ask manager -> Approve
Small orders:
  Small order -> Pack -> Weigh
Approve -> Ship
Over limit? -> Ship: no
Weigh -> Ship
Pack ..> Ask manager: same people");
    assert_eq!((count(&b).through, count(&b).on_others), (0, 0));
    assert_eq!(crate::check::worse(&Board::default(), &b, true), None);
    // The way out and the way back stay under their row when they are in one part.
    let b = crate::chalk_tests::board("loop", "Making:\n  Mix -> Bake -> Taste -> Sell\n  Taste -> Mix: again\n  Mix -> Sell: raw");
    assert_eq!((count(&b).through, count(&b).on_others), (0, 0));
}

/// From a report: a box stands straight under another one, and the arrow went round the name of the section over it.
#[test]
fn an_arrow_goes_straight_past_a_name_where_it_has_no_words() {
    let lines = |name: &str| format!("Phone [at 24,0, 120x48]\n{name}: [at 0,170, 640x120]\n  Check [at 24,194, 120x48]\n  Send [at 456,194, 120x48]\nPhone -> Check");
    let way = |name: &str| {
        let b = crate::chalk_tests::board("past", &lines(name));
        let title = b.solids().find(|i| i.kind == Kind::Section).map(crate::look::title).unwrap();
        let points = crate::route::routes(&b).into_values().next().unwrap().points;
        assert!(!points.windows(2).any(|w| crosses(w[0], w[1], &title)), "{name}: {points:?}");
        points
    };
    assert_eq!(way("Big orders").len(), 2);
    assert_eq!(way("A").len(), 2);
}

/// Words over all of the box leave no room beside them. The line goes on behind them where the way round is twice as long.
#[test]
fn an_arrow_pauses_behind_a_name_that_is_in_the_way() {
    let way = |lines: &str| routes(&crate::chalk_tests::board("pause", lines)).into_values().next().unwrap();
    let report = "\"Top\" [at 60,0, 160x90]\nA section with a rather long title over the box: [at 0,230, 500x180]\n  \"Below\" [at 60,260, 160x90]\nTop -> Below";
    let r = way(report);
    assert_eq!((r.points.len(), r.pauses.len()), (2, 1));
    let (_, from, to) = r.pauses[0];
    assert!(from > r.points[0].1 + 12.0 && to < r.points[1].1 - 12.0 && to - from < 34.0, "{r:?}");
    // It says something itself and has room for that above the name. Without that room it goes round, so nothing lies on anything.
    assert_eq!(way(&format!("{report}: every day")).points.len(), 2);
    let near = way(&format!("{report}: every day").replace("at 60,0,", "at 60,75,"));
    assert!(near.points.len() > 2 && near.pauses.is_empty(), "{near:?}");
    // Its neighbour does the same, also where the way round would not be that long.
    let b = crate::chalk_tests::board("pauses", "\"Shop\" [at 20,0, 140x60]\n\"Phone\" [at 190,0, 140x60]\nOrders of the whole week, day by day: [at 0,200, 480x150]\n  \"Collect\" [at 20,240, 310x70]\nShop -> Collect\nPhone -> Collect");
    assert!(routes(&b).values().all(|r| r.points.len() == 2 && r.pauses.len() == 1), "{:?}", routes(&b));
    // A box in the way is no name.
    let boxed = way(&format!("{report}\n\"Wall\" [at 40,120, 200x40]"));
    assert!(boxed.points.len() > 2 && boxed.pauses.is_empty(), "{boxed:?}");
}

/// Three boxes above a wide one: three straight lines, and not a bundle in the middle.
#[test]
fn arrows_into_a_wide_side_come_straight() {
    let b = crate::chalk_tests::board("wide", "One [at 0,0, 120x48]\nTwo [at 200,0, 120x48]\nThree [at 400,0, 120x48]\nAll of it [at 0,200, 520x80]\nOne -> All of it\nTwo -> All of it\nThree -> All of it");
    assert!(routes(&b).values().all(|r| r.points.len() == 2), "{:?}", routes(&b));
}

#[test]
fn heads_have_room_in_boxes_that_are_open() {
    let mut all = Count::default();
    let mut worst = vec![];
    for n in 0..200 {
        let lines = format!("Before -> Work -> After\ninside Work:\n{}", flow(n).lines().map(|l| format!("  {l}")).collect::<Vec<_>>().join("\n"));
        let b = crate::chalk_tests::board(&format!("open-{n}"), &lines);
        let c = count(&crate::unfold::unfold(&b, &b.tree(), None, 2, &Default::default()).board);
        if c.squeezed > 0 {
            worst.push((c.squeezed, n));
        }
        all = Count { through: all.through + c.through, names: all.names + c.names, on_others: all.on_others + c.on_others, squeezed: all.squeezed + c.squeezed, steps: all.steps + c.steps, arrows: all.arrows + c.arrows };
    }
    // It was 653: most by half a point, and 49 had 6 to 9 of the 12 a head is long.
    assert!(all.through <= 2 && all.names <= 3 && all.on_others <= 54 && all.squeezed == 0, "{all:?}, the worst {worst:?}");
}

/// The box that is open is wide, and what follows stands under a part of it: straight down, not out at the side and round.
#[test]
fn what_stands_below_is_reached_from_below() {
    let b = crate::chalk_tests::board("below", "\
Order -> Kitchen -> Table
inside Kitchen:
  Hot side:
    Stove -> Oven
  Cold side:
    Salad -> Plate
  Oven -> Plate
  inside Oven:
    Heat first:
      Fire -> Stone
    Stone -> Door");
    let v = crate::unfold::unfold(&b, &b.tree(), None, 3, &Default::default()).board;
    let way = &routes(&v)["oven-plate"].points;
    assert!(way.len() == 2 && way[0].1 < way[1].1 - 40.0 && (way[0].0 - way[1].0).abs() < 0.01, "{way:?}");
}
