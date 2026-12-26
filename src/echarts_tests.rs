use crate::echarts::{KINDS, svg};
use crate::model::{Item, Kind, Style};
use crate::paint::paint;

fn chart(style: &str, text: &str, with: &str) -> Item {
    let mut i = Item::new("t", Kind::Table);
    (i.style, i.text) = (Style::read(style).unwrap(), text.into());
    i.with = crate::echarts::read_with(&serde_json::json!(with)).unwrap();
    (i.w, i.h) = crate::plot::usual(&i);
    i
}
/// One example of each kind.
pub const TEN: &[(&str, &str, &str)] = &[
    ("funnel", "Who becomes a customer\nVisits | 4,200\nBaskets | 1,900\nOrders | 1,100\nRegulars | 420", ""),
    ("sankey", "Where the beans go\nFrom | To | Bags\nPeru | Roastery | 60\nKenya | Roastery | 40\nRoastery | Shop | 55\nRoastery | Web | 38\nRoastery | Waste | 7", ""),
    ("heatmap", "Busy hours\n | 8 h | 9 h | 10 h | 11 h | 12 h | 13 h\nMon | 12 | 34 | 60 | 81 | 95 | 70\nTue | 8 | 30 | 52 | 77 | 90 | 64\nWed | 15 | 41 | 66 | 85 | 99 | 73\nThu | 9 | 28 | 49 | 70 | 88 | 61\nFri | 20 | 55 | 80 | 97 | 100 | 92", ""),
    ("radar", "Two roasts\n | House | Kenya\nBody | 8 | 4\nAcid | 4 | 8\nSweet | 6 | 7\nFruit | 3 | 9\nSmoke | 8 | 2", ""),
    ("treemap", "Costs by kind\nBeans | $4,200\nPay | $3,100\nRent | $1,900\nMachines | $800\nCups | $600\nPhone | $90", ""),
    ("sunburst", "Costs by team\nTeam | What | Euro\nShop | Beans | 42\nShop | Pay | 31\nShop | Cups | 6\nRoastery | Gas | 12\nRoastery | Pay | 19\nOffice | Rent | 14\nOffice | Phone | 3", ""),
    ("candles", "Bean price\nDay | Open | High | Low | Close\nMon | 20 | 26 | 18 | 24\nTue | 24 | 27 | 20 | 22\nWed | 22 | 30 | 21 | 28\nThu | 28 | 31 | 25 | 27\nFri | 27 | 34 | 26 | 33\nSat | 33 | 35 | 29 | 30", ""),
    ("boxplot", "Waiting time\nMon | 1 min | 3 min | 4 min | 6 min | 9 min\nTue | 2 min | 3 min | 5 min | 6 min | 8 min\nWed {red} | 1 min | 2 min | 4 min | 7 min | 11 min\nThu | 3 min | 4 min | 6 min | 8 min | 12 min", ""),
    ("gauge", "This month\nSold | 372", ""),
    ("custom", "Who knows whom", r#"{"series":[{"type":"graph","layout":"force","force":{"repulsion":260,"edgeLength":70},"label":{"show":true,"position":"right"},"symbolSize":16,"data":[{"name":"Anna"},{"name":"Ben"},{"name":"Carla"},{"name":"Dora"},{"name":"Emil"}],"links":[{"source":"Anna","target":"Ben"},{"source":"Anna","target":"Carla"},{"source":"Ben","target":"Dora"},{"source":"Carla","target":"Dora"},{"source":"Dora","target":"Emil"}]}]}"#),
];

/// `CHART_OUT=folder cargo test echarts_pictures -- --ignored` draws all of them in all looks.
#[test]
#[ignore]
fn echarts_pictures() {
    let out = std::path::PathBuf::from(std::env::var("CHART_OUT").unwrap());
    let mut b = crate::model::Board::default();
    let (mut x, mut y, mut high) = (0.0, 0.0, 0.0f64);
    let more = [
        ("treemap", "Costs by team\nTeam | What | Euro\nShop | Beans | 42\nShop | Pay | 31\nShop | Cups | 6\nRoastery | Gas | 12\nRoastery | Pay | 19\nOffice | Rent | 14\nOffice | Phone | 3", ""),
        ("custom", "Rain and warmth", r#"{"legend":{"top":0,"left":0},"grid":{"left":0,"right":0,"top":40,"bottom":0,"containLabel":true},"xAxis":{"type":"category","data":["Jan","Feb","Mar","Apr","May"]},"yAxis":[{"type":"value"},{"type":"value"}],"series":[{"name":"Rain","type":"bar","data":[49,71,106,129,144]},{"name":"Warmth","type":"line","yAxisIndex":1,"data":[7,7,9.5,14.5,18.4]}]}"#),
        ("funnel", "Tuned: words outside\nVisits | 4,200\nBaskets | 1,900\nOrders | 1,100", r#"{"series":{"width":260,"data":[{"label":{"position":"right","color":"inherit"}}]}}"#),
        ("sankey", "In a circle\nA | B | 3\nB | A | 2", ""),
    ];
    for (n, (style, text, with)) in TEN.iter().chain(&more).enumerate() {
        let mut i = chart(style, text, with);
        if *style == "gauge" { i.goal = "500".into(); }
        i.id = format!("i{n}");
        if x + i.w > 1500.0 { (x, y, high) = (0.0, y + high + 48.0, 0.0); }
        (i.x, i.y) = (x, y);
        x += i.w + 48.0;
        high = high.max(i.h);
        b.items.insert(i.id.clone(), i);
    }
    for look in crate::paint::ALL {
        let p = crate::draw::svg_on(&b, None, paint(look), false, std::path::Path::new("/nowhere"), crate::draw::Ground::Whole);
        std::fs::write(out.join(format!("e-{look}.svg")), &p.svg).unwrap();
        std::fs::write(out.join(format!("e-{look}.png")), crate::draw::png(&p, 1.5, 4000.0).unwrap()).unwrap();
    }
}
#[test]
fn it_draws_every_kind() {
    assert_eq!(TEN.len(), KINDS.len());
    for (style, text, with) in TEN {
        let made = svg(&chart(style, text, with), paint("day"));
        let s = made.as_ref().as_ref().unwrap_or_else(|e| panic!("{style}: {e}"));
        assert!((s.contains("<path") || s.contains("<polygon")) && !s.contains("ecmeta") && !s.contains("NaN"), "{style}: {s}");
    }
}
#[test]
fn names_that_have_room_are_whole() {
    for (style, text, with) in TEN {
        for look in crate::paint::ALL {
            let i = chart(style, text, with);
            let said = words(&i, look).unwrap();
            assert!(!said.iter().any(|w| w.0.contains('\u{2026}')), "{style} {look}: {said:?}");
            for name in text.lines().skip(if matches!(*style, "funnel" | "gauge" | "treemap" | "boxplot") { 1 } else { 2 }).flat_map(|l| l.split(" | ").take(if *style == "sankey" { 2 } else { 1 })).map(|n| n.split(" {").next().unwrap()) {
                // A field that is too small for its name has none.
                assert!(said.iter().any(|w| w.0.contains(name)) || name == "Phone", "{style} {look}: no {name} in {said:?}");
            }
        }
    }
}
/// Where all words of a chart are, as the library that draws them sees it.
fn words(i: &Item, look: &str) -> Result<Vec<(String, crate::model::Rect)>, String> {
    let made = svg(i, paint(look));
    let body = made.as_ref().as_ref().map_err(Clone::clone)?;
    let svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{0}\" height=\"{1}\" viewBox=\"0 0 {0} {1}\">{body}</svg>", i.w, i.h);
    let tree = crate::draw::tree_of(&crate::draw::Picture { svg, area: crate::model::Rect::new(0.0, 0.0, i.w, i.h), solid: false })?;
    let (mut out, mut groups) = (vec![], vec![tree.root().clone()]);
    while let Some(g) = groups.pop() {
        for n in g.children() {
            match n {
                resvg::usvg::Node::Group(g) => groups.push((**g).clone()),
                resvg::usvg::Node::Text(t) => {
                    let b = t.abs_bounding_box();
                    let said: String = t.chunks().iter().map(|c| c.text()).collect();
                    if !said.trim().is_empty() { out.push((said, crate::model::Rect::new(b.x().into(), b.y().into(), b.width().into(), b.height().into()))); }
                }
                _ => {}
            }
        }
    }
    Ok(out)
}
#[test]
fn no_word_leaves_its_chart_or_lies_on_another() {
    let mut seed = 11u64;
    let mut random = move |n: usize| { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (seed >> 33) as usize % n };
    let names = ["Tea", "Flat white", "Oat milk and beans from Peru", "Berlin", "Machines", "A", "Rent <5 & more", "Supercalifragilistic", "Q4", "\u{5317}\u{4eac}", "{x} | y"];
    let (mut bad, mut seen) = (vec![], 0);
    for n in 0..220 {
        let style = ["funnel", "sankey", "heatmap", "radar", "treemap", "sunburst", "candles", "boxplot", "gauge"][n % 9];
        let rows = [1, 2, 3, 5, 8, 12][random(6)] + if style == "radar" { 2 } else { 0 };
        let most = [9, 900, 120_000][random(3)];
        let mut text = ["", "Sales", "What people order in our two shops by the harbour, and when"][random(3)].to_string();
        let columns = match style { "heatmap" | "radar" => 1 + random(5), "candles" => 4, "boxplot" => 5 + random(6), _ => 1 };
        if matches!(style, "heatmap" | "radar") { text += "\n"; (0..columns).for_each(|k| text += &format!(" | {} {k}", names[random(4)])); }
        for r in 0..rows {
            let name = format!("{} {r}", names[random(names.len())].replace('|', "\\|"));
            text += &match style {
                "sankey" => format!("\nFrom {} | To {} | {}", ["Peru", "Kenya and the hills around it", "C"][random(3)], names[random(7)], 1 + random(most)),
                "sunburst" => format!("\n{} | {name} | {}", ["Shop", "Roastery by the harbour", "Office"][random(3)], 1 + random(most)),
                _ => (0..columns).fold(format!("\n{name}"), |t, _| format!("{t} | {}", 1 + random(most))),
            };
        }
        let mut i = chart(style, &text, "");
        i.size = crate::model::Size::read(["m", "m", "s", "l"][random(4)]).unwrap();
        (i.w, i.h) = crate::plot::usual(&i);
        if random(4) == 0 { (i.w, i.h) = (240.0 + random(700) as f64, 200.0 + random(400) as f64); }
        i.h = i.h.max(crate::plot::least(&i).1);
        for look in crate::paint::ALL {
            let all = match words(&i, look) { Ok(w) => w, Err(e) => { bad.push(format!("{n} {style}: {e}: {text:?}")); continue } };
            seen += all.len();
            for (k, (t, r)) in all.iter().enumerate() {
                if r.x < -1.5 || r.y < -1.5 || r.right() > i.w + 1.5 || r.bottom() > i.h + 1.5 { bad.push(format!("{n} {style} {look} {}x{}: \"{t}\" leaves it: {r:?}", i.w, i.h)); }
                for (o, q) in &all[k + 1..] {
                    if r.grow(-1.5).touches(&q.grow(-1.5)) && style != "sunburst" { bad.push(format!("{n} {style} {look} {}x{}: \"{t}\" lies on \"{o}\"", i.w, i.h)); }
                }
            }
        }
    }
    let count = |s: &str| bad.iter().filter(|b| b.contains(&format!(" {s} "))).count();
    assert!(bad.is_empty(), "{} times in {seen}: {}\n{}", bad.len(), ["funnel", "sankey", "heatmap", "radar", "treemap", "sunburst", "candles", "boxplot", "gauge"].iter().map(|s| format!("{s} {}", count(s))).collect::<Vec<_>>().join(", "), bad.iter().step_by((bad.len() / 40).max(1)).cloned().collect::<Vec<_>>().join("\n"));
}

#[test]
fn what_is_laid_over_wins_and_nothing_comes_from_elsewhere() {
    let day = paint("day");
    let has = |i: &Item, w: &str| svg(i, day).as_ref().as_ref().unwrap_or_else(|e| panic!("{e}")).contains(w);
    let funnel = "Steps\nVisits | 4,200\nBaskets | 1,900";
    assert!(!has(&chart("funnel", funnel, ""), "#123456"));
    assert!(has(&chart("funnel", funnel, r##"{"series":{"data":[{"itemStyle":{"color":"#123456"}}]}}"##), "#123456"));
    // Pictures from elsewhere, movement and styles are taken out, wherever they stand.
    let own = |with: &str| chart("custom", "Own", with);
    let bad = own(r##"{"backgroundColor":{"image":"file:///etc/hosts.png"},"animation":true,"toolbox":{"show":true},"graphic":[{"type":"image","style":{"image":"https://example.com/a.png","width":50,"height":50}}],"xAxis":{"type":"category","data":["<b>\"&"]},"yAxis":{},"series":[{"type":"scatter","symbol":"image://https://example.com/b.png","animationDuration":300,"data":[3]}]}"##);
    let made = svg(&bad, day);
    let s = made.as_ref().as_ref().unwrap();
    for w in ["example.com", "<image", "<style", "@keyframes", "hosts", "<b>"] {
        assert!(!s.contains(w), "{w}: {s}");
    }
    assert!(words(&bad, "day").unwrap().iter().any(|w| w.0 == "<b>\"&"));
    // The rows of a chart of one's own are its dataset, so a number changes as in every table.
    let rows = |n: u32| { let i = chart("custom", &format!("Own\nDay | Bags\nMon | {n}\nTue | 5"), r#"{"xAxis":{"type":"category"},"yAxis":{"max":10},"series":[{"type":"bar"}]}"#); svg(&i, day).as_ref().as_ref().unwrap().clone() };
    assert!(rows(3) != rows(4) && rows(3) == rows(3));
    // Faults are said in words.
    let why = |i: Item| svg(&i, day).as_ref().as_ref().err().unwrap().clone();
    assert!(why(own("{}")).contains("needs a `series`"));
    assert!(why(own(r#"{"series":[{"type":"map","map":"world"}]}"#)).contains("\"map\" is no type of series that works here"));
    assert!(why(chart("sankey", "A\nPeru | 5", "")).contains("| from | to | how much |"));
    assert!(why(chart("sankey", "A\nX | Y | 5\nY | X | 1", "")).contains("circle"));
    assert!(why(chart("candles", "A\nMon | 5", "")).contains("| when | open | close | low | high |"));
    assert!(crate::echarts::read_with(&serde_json::json!("{a: 1}")).is_err() && crate::echarts::read_with(&serde_json::json!("[1]")).is_err());
    assert_eq!(crate::echarts::read_with(&serde_json::json!({"a": 1})).unwrap(), "{\"a\":1}");
}
#[test]
fn one_that_takes_too_long_is_stopped_and_the_next_one_is_drawn() {
    // A net of so many things that push each other away.
    let data: Vec<_> = (0..1500).map(|k| serde_json::json!({ "name": format!("n{k}") })).collect();
    let i = chart("custom", "Net", &serde_json::json!({ "series": [{ "type": "graph", "layout": "force", "force": { "repulsion": 100 }, "data": data, "links": [] }] }).to_string());
    let t = std::time::Instant::now();
    assert!(svg(&i, paint("day")).as_ref().as_ref().err().unwrap().contains("longer than two seconds"));
    assert!(t.elapsed().as_secs() < 30, "{:?}", t.elapsed());
    assert!(svg(&chart("gauge", "Next\nSold | 7", ""), paint("day")).is_ok());
}
#[test]
fn lines_with_json_come_back_as_they_were_drawn() {
    let h = crate::tests::hub("echarts-lines");
    let lines = "Own [chart custom]:\n  | Day | Bags |\n  | Mon | 3 |\n  with {\"xAxis\": {\"type\": \"category\"},\n    \"yAxis\": {}, \"series\": [{\"type\": \"bar\", \"name\": \"a } b\"}]}\nWay [sankey, green]:\n  | Peru | Shop | 3 |\n  | Peru | Web | 4 |\n";
    let d = crate::chalk_tests::draw(&h, lines);
    assert!(d.problems.is_empty() && d.notes.is_empty(), "{:?} {:?}", d.problems, d.notes);
    let look = || crate::chalk::write(&h.state().board, &Default::default());
    let was = look();
    assert!(was.contains("Own [custom]:\n  | Day | Bags |\n  | Mon | 3 |\n  with {\"xAxis\":{\"type\":\"category\"},\"yAxis\":{},\"series\":[{\"type\":\"bar\",\"name\":\"a } b\"}]}\n"), "{was}");
    let again = crate::chalk_tests::draw(&h, &was);
    assert!(again.report.edited.is_empty() && again.report.added.is_empty() && look() == was, "{:?}", again.report);
    // `with {}` takes it away. Shown as columns it has no use for it any more.
    crate::chalk_tests::draw(&h, "Way:\n  with {\"series\": {\"nodeGap\": 3}}");
    assert!(look().contains("nodeGap"));
    crate::chalk_tests::draw(&h, "Way:\n  with {}");
    assert!(!look().contains("nodeGap"));
}
