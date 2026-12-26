use crate::chalk::{Show, write};
use crate::chalk_tests::{draw, item, scribble};
use crate::chart::{self, Format, number, read, say, ticks};
use crate::model::{Item, Kind, Style};
use crate::tests::hub;

pub fn table(style: &str, text: &str) -> Item {
    let mut i = Item::new("t", Kind::Table);
    (i.style, i.text) = (Style::read(style).unwrap(), text.into());
    (i.w, i.h) = crate::plot::usual(&i);
    i
}

#[test]
fn numbers_are_read_as_people_write_them() {
    let of = |w: &str| number(w, false).map(|n| n.v);
    for (words, v) in [
        ("$2,140", 2140.0), ("3.5k", 3500.0), ("12 %", 12.0), ("1.284,50", 1284.5), ("1,284.50", 1284.5), ("1 284", 1284.0), ("1\u{202f}284\u{a0}000", 1_284_000.0), ("1'284", 1284.0),
        ("-3", -3.0), ("\u{2212}3.5", -3.5), ("(1,200)", -1200.0), ("+60", 60.0), ("-$20", -20.0), ("\u{20ac} 5", 5.0), ("5 \u{20ac}", 5.0), ("about 5 people", 5.0), ("~7", 7.0), ("0.125", 0.125), (".5", 0.5),
        ("1.284", 1.284), ("1,284", 1284.0), ("0,284", 0.284), ("$3m", 3e6), ("5 m", 5.0), ("5m", 5.0), ("1.2M", 1.2e6), ("4 bn", 4e9), ("2 million", 2e6), ("2:30", 2.5), ("**12**", 12.0), ("USD 1,000,000", 1e6), ("24/30", 24.0),
        ("12-15", 12.0), ("007", 7.0), ("3 kg", 3.0),
    ] {
        assert_eq!(of(words), Some(v), "{words}");
    }
    for words in ["", "none", "Q3", "Week 5", "v2", "1.2.3", "01.02.2025", "2026-12-01", "closed (2 days)", "-", "$", "n/a", "\u{2026}"] {
        assert_eq!(of(words), None, "{words}");
    }
    assert_eq!(number("1.284", true).unwrap().v, 1284.0);
    assert_eq!(number("1,284", true).unwrap().v, 1.284);
    // One cell can show how the others are meant.
    let c = read(&table("columns", "\nA | 1.284\nB | 3,5\nC | 1.000.000"));
    assert_eq!(c.rows.iter().map(|r| r.values[0].unwrap()).collect::<Vec<_>>(), [1284.0, 3.5, 1e6]);
    let c = read(&table("columns", "\nA | 1.284\nB | 3.5"));
    assert_eq!(c.rows[0].values[0], Some(1.284));
}

#[test]
fn sums_and_axes_are_said_like_the_numbers_beside_them() {
    let f = Format { lead: "$".into(), group: ",".into(), decimals: 2, ..Default::default() };
    assert_eq!(["0", "$1,284.5", "$12.3K", "$1M", "$2.5M", "-$3"], [0.0, 1284.5, 12_345.0, 999_960.0, 2_500_000.0, -3.0].map(|v| say(v, &f)).map(|t| if t == "$0" { "0".to_string() } else { t }).each_ref().map(String::as_str));
    let plain = Format { group: ",".into(), ..Default::default() };
    assert_eq!(ticks(&[0.0, 500.0, 1000.0, 1500.0], 500.0, &plain), ["0", "500", "1,000", "1,500"]);
    assert_eq!(ticks(&[0.0, 0.25, 0.5], 0.25, &plain), ["0", "0.25", "0.50"]);
    assert_eq!(ticks(&[0.0, 2.5e6, 5e6], 2.5e6, &plain), ["0", "2.5M", "5.0M"]);
    let german = Format { tail: " \u{20ac}".into(), group: ".".into(), comma: true, ..Default::default() };
    assert_eq!(ticks(&[0.0, 2500.0], 2500.0, &german), ["0 \u{20ac}", "2.500 \u{20ac}"]);
}

#[test]
fn heads_series_and_empty_cells() {
    let of = |text: &str| read(&table("columns", text));
    let c = of("Two shops\n | Downtown | Harbour {green}\nJan | 12 | 5\nFeb | | 8\nMar {aim} | 13 | closed");
    assert_eq!((c.head, c.series.iter().map(|s| (s.name.as_str(), s.tint.as_deref())).collect::<Vec<_>>()), (true, vec![("Downtown", None), ("Harbour", Some("green"))]));
    assert_eq!(c.rows.iter().map(|r| r.values.clone()).collect::<Vec<_>>(), [vec![Some(12.0), Some(5.0)], vec![None, Some(8.0)], vec![Some(13.0), None]]);
    assert_eq!((c.rows[2].aim(), c.rows[2].at), (true, 3));
    // Years over the columns are a head, also with a word in the corner. A row of years is not.
    assert!(of("\n | 2025 | 2026\nQ1 | 420 | 610").head && of("\nQuarter | 2025 | 2026\nQ1 | 420 | 610").head);
    assert!(!of("\nNow | 2,140\nGoal | 3.5k").head && !of("\nBorn | 1984\nMoved | 2003").head);
    // A column of words is none of the series.
    let c = of("\nWhat | Euro | Note\nBeans | 5 | dear\nMilk | 3 | fine");
    assert_eq!((c.series.len(), c.series[0].column), (1, 1));
    assert_eq!(of("").rows.len(), 0);
}

#[test]
fn white_picks_a_kind() {
    for (kind, text) in [
        (Style::Line, "Sales\nMonth | Bags\nJan | 210\nFeb | 248\nMar | 236\nApr | 310"),
        (Style::Line, "\n2021 | 5\n2022 | 7\n2023 | 9"),
        (Style::Line, "\nDay | Cups\n1 | 5\n2 | 7\n3 | 9"),
        (Style::Line, "\n | Shop | Web\nQ1 2025 | 5 | 6\nQ2 2025 | 7 | 6\nQ3 2025 | 9 | 7"),
        (Style::Columns, "\nThis month | 120\nLast month | 90"),
        (Style::Share, "\nBeans | 42\nPay | 31\nRent | 19\nMachines | 8"),
        (Style::Share, "\nBeans | 42.3%\nPay | 31.1%\nRent | 27%"),
        // Percentages that are no parts of one whole.
        (Style::Columns, "\nBerlin | 42%\nPune | 80%\nLyon | 27%"),
        (Style::Dots, "\n | Price | Stars\nHouse | 7 | 3.6\nKenya | 14 | 4.7\nDecaf | 9 | 2.9\nPeru | 11 | 4.1"),
        // The same thing twice stands side by side.
        (Style::Columns, "\n | Downtown | Harbour\nTea | 12 | 5\nCake | 14 | 8\nMilk | 9 | 11"),
        (Style::Columns, "\n | 2025 | 2026\nTea | 12 | 50\nCake | 14 | 80\nMilk | 9 | 110"),
        (Style::Bars, "\nFlat white with oat milk | 1840\nFilter | 1210"),
        (Style::Bars, "\na | 1\nb | 2\nc | 3\nd | 4\ne | 5\nf | 6\ng | 7"),
        (Style::Number, "\nOrders | 1,284"),
        (Style::Waterfall, "\nSales | 900\nBeans | -320\nPay | -280\nRent | -90\nGrant | +60\nProfit | 270"),
        (Style::Waterfall, "\nSales | 900\nBeans | 320\nPay | 280\nRent | 90\nGrant | 60\nProfit | 270"),
        (Style::Columns, "\nTea | 5\nCake | 3\nMilk | 2"),
        (Style::Columns, ""),
    ] {
        assert_eq!(read(&table("chart", text)).kind, kind, "{text}");
    }
    // What was named stays, unless it would say something wrong.
    let of = |style: &str, text: &str| read(&table(style, text)).kind;
    assert_eq!(of("ring", "\nA | 5\nB | -3"), Style::Bars);
    assert_eq!(of("share", "\n | X | Y\nA | 5 | 3\nB | 4 | 3"), Style::Stacked);
    assert_eq!(of("line", "\nA | 5\nB | -3"), Style::Line);
}

#[test]
fn a_waterfall_knows_its_totals_and_which_way_steps_go() {
    let of = |text: &str| read(&table("waterfall", text)).rows.iter().map(|r| (r.values[0].unwrap(), r.total)).collect::<Vec<_>>();
    let want = [(900.0, true), (-320.0, false), (-280.0, false), (-90.0, false), (60.0, false), (270.0, true)];
    assert_eq!(of("\nSales | 900\nBeans | -320\nPay | -280\nRent | -90\nGrant | 60\nProfit | 270"), want);
    assert_eq!(of("\nSales | 900\nBeans | 320\nPay | 280\nRent | 90\nGrant | 60\nProfit | 270"), want);
    // A total in between, one that is marked, and one that White works out.
    let c = read(&table("waterfall", "\nSales | 900\nBeans | -300\n= Left over | 600\nPay | -200\nTotal | "));
    assert_eq!(c.rows.iter().map(|r| (r.name.as_str(), r.values[0], r.total)).collect::<Vec<_>>()[2..], [("Left over", Some(600.0), true), ("Pay", Some(-200.0), false), ("Total", Some(400.0), true)]);
    assert_eq!(c.rows[4].said[0], "400");
    // Two ways lead there, so it is taken as it is written.
    assert_eq!(of("\nA | 5\nB | 2\nC | 2\nD | 5")[1..], [(2.0, false), (2.0, false), (5.0, false)]);
}

#[test]
fn chalk_knows_charts_and_old_words_stay_words() {
    let h = hub("chart-chalk");
    let see = || write(&h.state().board, &Show::default());
    let lines = "Two shops [line, goal 20: Break even]:\n  |  | Downtown | Harbour |\n  | Jan | 12 | 5 |\n  | Feb | 14 | 8 |\n  | Mar | 13 | 11 |\n";
    assert_eq!(draw(&h, lines).problems, []);
    assert_eq!(see(), lines);
    assert_eq!(draw(&h, lines).step, 0);
    let (style, goal, w) = { let s = h.state(); let i = s.board.items.values().next().unwrap(); (i.style, i.goal.clone(), i.w) };
    assert_eq!((style, goal.as_str(), w), (Style::Line, "20: Break even", 408.0));
    // Another kind, one row, no goal, and back to a table, each in one line.
    for (say, want) in [("Two shops [stacked]", "[stacked, goal 20: Break even]"), ("Two shops [ring]", "[ring, goal 20"), ("Two shops [area]:", "[line, goal 20"), ("Two shops [column chart, goal 1,500]", "[columns, goal 1,500]"), ("Two shops [no goal]", "[columns]:")] {
        assert_eq!(draw(&h, say).problems, [], "{say}");
        assert!(see().contains(want), "{say}: {}", see());
        assert_eq!(h.state().board.items.len(), 1);
    }
    draw(&h, "Two shops:\n  | Feb | 15 | 8 |");
    assert!(see().contains("| Feb | 15 | 8 |"));
    draw(&h, "Two shops [table]");
    assert!(see().starts_with("Two shops:\n"), "{}", see());
    let s = h.state();
    let i = s.board.items.values().next().unwrap();
    assert_eq!((i.cols.len(), i.h), (3, crate::look::height_for(i)));
    drop(s);
    // Models write the brackets without a colon, too, and with other names.
    for (n, (say, kind)) in [("Sales [line]\n  | Jan | 5 |\n  | Feb | 6 |", Style::Line), ("Sales [pie chart]:\n  | a | 5 |\n  | b | 6 |", Style::Ring), ("Sales [graph]:\n  | a | 5 |\n  | b | 6 |", Style::Chart), ("Sales [goal 9]:\n  | a | 5 |\n  | b | 6 |", Style::Chart), ("Sales [bar chart, red]:\n  |  | cups |\n  | b | 6 |", Style::Bars)].into_iter().enumerate() {
        let h = hub(&format!("chart-say-{n}"));
        assert_eq!(draw(&h, say).problems, [], "{say}");
        let b = h.state().board.clone();
        let i = b.solids().next().unwrap();
        assert_eq!((i.style, i.text.split('\n').next().unwrap(), b.items.len()), (kind, "Sales", 1), "{say}");
        // It goes by its name.
        assert_eq!(draw(&h, "Shop -> Sales").problems, []);
        assert_eq!(h.state().board.items.len(), 3);
    }
    // One who only said `[chart]` hears what it became, one who named a kind does not.
    let h = hub("chart-told");
    let d = draw(&h, "Sales [chart]:\n  | Jan | 210 |\n  | Feb | 248 |\n  | Mar | 236 |\nCups [ring]:\n  | Tea | 5 |\n  | Milk | 3 |");
    assert_eq!(d.notes.iter().map(|n| n.1.as_str()).collect::<Vec<_>>(), ["Sales is drawn as [line]. Other words there: columns, stacked, bars, share, ring, waterfall, dots, number, goal 20. For more: funnel, sankey, heatmap, radar, treemap, sunburst, candles, boxplot, gauge, chart custom"]);
    assert_eq!(draw(&h, "Sales [chart]:\n  | Feb | 250 |").notes, []);
    // A chart in one line, as agents write it.
    let one = |line: &str| { let h = hub("chart-line"); draw(&h, line); let b = h.state().board.clone(); b.items.values().map(|i| format!("{} {}: {}", i.kind.word(), i.style.word(), i.text.replace('\n', " / "))).collect::<Vec<_>>() };
    assert_eq!(one("Steps [funnel]: Visitors 4,200, Filled basket: 1900, Ordered = 1100"), ["table funnel: Steps / Visitors | 4,200 / Filled basket | 1900 / Ordered | 1100"]);
    assert_eq!(one("Steps [chart]: more on this later, 3 things"), ["box outline: Steps / more on this later, 3 things"]);
    assert_eq!(one("Steps [chart]: where we lose them\n| Visits | 4200 |\n| Orders | 1100 |"), ["table chart: Steps / Visits | 4200 / Orders | 1100"]);
    assert_eq!(one("Steps [chart]:\n  Visits: 4200\n  Orders: 1,100"), ["table chart: Steps / Visits | 4200 / Orders | 1,100"]);
    assert_eq!(one("Steps [chart]:\n  | Visits | 4200 |\n  | Orders | 1100 |\nAPI: 3"), ["box outline: API / 3", "table chart: Steps / Visits | 4200 / Orders | 1100"]);
    let h = hub("chart-goal");
    let d = draw(&h, "Bags [chart]\n| Jan | 210 |\n| Feb | 248 |\nGoal: 350 per month");
    assert_eq!((d.items, h.state().board.items["bags"].goal.as_str()), (1, "350"));
    let d = draw(&h, "Bags [ring]");
    assert_eq!((d.notes, h.state().board.items["bags"].style), (vec![], Style::Ring));
    // A column of goals is the goal.
    let g = |goal: &str| { let mut i = table("chart", "Sales\nMonth | Bags | Goal\nJan | 210 | 350\nFeb | 248 | 350"); i.text = i.text.replacen("| 350\nFeb", &format!("| {goal}\nFeb"), 1); let c = read(&i); (c.series.len(), c.goal) };
    assert_eq!(g("350"), (1, Some((350.0, "Goal 350".into()))));
    assert_eq!(g("300"), (2, None));
    // Names with such words in brackets are still names.
    let h = hub("chart-words");
    draw(&h, "price [number]\nroute [line] -> stock [area]\nring [ring]");
    let b = h.state().board.clone();
    for w in ["price [number]", "route [line]", "stock [area]", "ring [ring]"] {
        assert_eq!(item(&b, w).kind, Kind::Box, "{w}");
    }
    assert!(scribble(&h, "Goal [goal soon]").problems.is_empty());
    assert_eq!(item(&h.state().board.clone(), "Goal [goal soon]").kind, Kind::Box);
}

#[test]
fn bars_without_a_head_are_what_they_were() {
    for (old, text) in [(true, "A month\nNow | $2,140\nGoal {aim} | 3.5k"), (true, "\nNames only"), (false, "\nWhat | Cups\nFilter | 5"), (false, "\nUp | 5\nDown | -3"), (false, "\nFilter | 5 | 6")] {
        let i = table("bars", text);
        assert_eq!(chart::classic(&i), old, "{text}");
        assert_eq!(chart::is(&i), !old, "{text}");
    }
}

/// The ten kinds with the same small tables as in the drawing they were made after.
pub const TEN: &[(&str, &str, &str)] = &[
    ("columns", "", "Bags sold each month\n | Bags\nJan | 210\nFeb | 248\nMar | 236\nApr | 310\nMay {aim} | 372"),
    ("line", "20", "Two shops\n | Downtown | Harbour\nJan | 12 | 5\nFeb | 14 | 8\nMar | 13 | 11\nApr | 18 | 12\nMay | 21 | 13"),
    ("bars", "", "What people order\n | Cups\nFlat white | 1,840\nFilter | 1,210\nEspresso | 960\nIced latte | 640\nTea | 210"),
    ("share", "", "Where the money goes\n | Euro\nBeans | 4,200\nPay | 3,100\nRent | 1,900\nMachines | 800"),
    ("stacked", "", "Orders by day\n | Shop | Web | Post\nMon | 32 | 18 | 6\nTue | 28 | 22 | 8\nWed | 35 | 20 | 11\nThu | 40 | 26 | 9\nFri | 52 | 31 | 14"),
    ("dots", "", "Price and stars\n | Price | Stars\nHouse | 7 | 3.6\nKenya | 14 | 4.7\nDecaf | 9 | 2.9\nPeru | 11 | 4.1"),
    ("ring", "", "Pay by team\n | a month\nBaristas | 9200\nRoastery | 5400\nRiders | 4100\nOffice | 2300"),
    ("columns", "", "This year and last\n | 2025 | 2026\nQ1 | 420 | 610\nQ2 | 510 | 720\nQ3 | 480 | 890\nQ4 | 690 | 1040"),
    ("number", "", "Orders this week\n | Orders\nweek 1 | 820\nweek 2 | 870\nweek 3 | 850\nweek 4 | 960\nweek 5 | 1010\nlast week | 1120\nthis week | 1,284"),
    ("waterfall", "", "From sales to profit\nSales | 900\nBeans | -320\nPay | -280\nRent | -90\nGrant | +60\nProfit | 270"),
    ("columns", "350", "Sales and the goal\nJan | 210\nFeb | 248\nMar | 236\nApr | 310\nMay | 372"),
    ("line", "", "Visitors\nMon | 120\nTue | 180\nWed | 150\nThu | 240\nFri | 310\nSat | 290"),
];

/// `CHART_OUT=folder cargo test chart_pictures -- --ignored` draws them all in every look, to be looked at.
#[test]
#[ignore]
fn chart_pictures() {
    let out = std::path::PathBuf::from(std::env::var("CHART_OUT").expect("CHART_OUT"));
    let size: Option<(f64, f64)> = std::env::var("CHART_SIZE").ok().and_then(|s| s.split_once('x').map(|(w, h)| (w.parse().unwrap(), h.parse().unwrap())));
    let own = std::env::var("CHART_TABLES").ok().map(|f| std::fs::read_to_string(f).unwrap());
    let all: Vec<(String, String, String)> = match &own {
        // Each table begins with a line such as `== line goal 20`.
        Some(t) => t.split("== ").skip(1).map(|t| t.trim_end().split_once('\n').unwrap()).map(|(k, t)| (k.split(' ').next().unwrap().into(), k.split_once(" goal ").map_or("", |g| g.1).into(), t.into())).collect(),
        None => TEN.iter().map(|t| (t.0.into(), t.1.into(), t.2.into())).collect(),
    };
    let mut b = crate::model::Board::default();
    let (mut x, mut y, mut high) = (0.0, 0.0, 0.0f64);
    for (n, (style, goal, text)) in all.iter().enumerate() {
        let mut i = Item::new(&format!("t{n}"), Kind::Table);
        (i.style, i.text, i.goal) = (Style::read(style).unwrap(), text.clone(), goal.clone());
        (i.w, i.h) = size.unwrap_or_else(|| crate::plot::usual(&i));
        if x + i.w > 1500.0 && x > 0.0 {
            (x, y, high) = (0.0, y + high + 48.0, 0.0);
        }
        (i.x, i.y) = (x, y);
        (x, high) = (x + i.w + 72.0, high.max(i.h));
        b.items.insert(i.id.clone(), i);
    }
    for kind in ["pptx", "xlsx", "docx", "md", "mmd"] {
        let page = crate::office::Page { title: "All charts".into(), board: b.clone(), from: None, files: "/nowhere".into() };
        std::fs::write(out.join(format!("charts.{kind}")), crate::office::make(kind, &[page], "All charts").unwrap()).unwrap();
    }
    for look in crate::paint::ALL {
        let p = crate::draw::svg_on(&b, None, crate::paint::paint(look), false, std::path::Path::new(""), crate::draw::Ground::Whole);
        std::fs::write(out.join(format!("{look}.png")), crate::draw::png(&p, 1.0, 16_000.0).unwrap()).unwrap();
        std::fs::write(out.join(format!("{look}.svg")), &p.svg).unwrap();
    }
}

/// Tables as people have them, and worse: a few hundred, always the same ones.
pub fn random_charts(count: usize) -> Vec<Item> {
    let mut seed = 7u64;
    let mut random = move |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    };
    let words = ["Tea", "Flat white", "Oat milk and beans from Peru", "Berlin", "Machines", "A", "The large flat white with oat milk and one more shot of it", "Supercalifragilisticexpialidocious", "", "R&D <5", "\u{5317}\u{4eac}", "Q4 {green}", "! Rent", "Now {aim}", "Total"];
    (0..count).map(|n| {
        let style = chart::STYLES[n % chart::STYLES.len()];
        let rows = [1, 2, 3, 4, 5, 6, 7, 9, 12, 24, 40, 120, 500][random(13)];
        let series = [1, 1, 1, 2, 2, 3, 4, 6, 7, 9][random(10)];
        let (shape, large, time) = (random(9), [3.0, 40.0, 900.0, 12_000.0, 4_300_000.0][random(5)], random(3) == 0);
        let mut text = ["", "Sales", "What people order in our two shops by the harbour, and when"][random(3)].to_string();
        if random(4) > 0 {
            text += &format!("\n{}", ["", "Month", "What"][random(3)]);
            (0..series).for_each(|k| text += &format!(" | {}", [format!("Shop {k}"), format!("{}", 2019 + k), "Downtown and around {teal}".into(), String::new()][random(4)]));
        }
        for r in 0..rows {
            let name = if time { ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][r % 12].to_string() } else { words[random(words.len())].to_string() };
            text += &format!("\n{name}");
            for _ in 0..series {
                let v = random(1000) as f64 / 1000.0 * large * if shape == 1 && random(2) == 0 { -1.0 } else { 1.0 };
                text += &match shape {
                    2 => " | 0".to_string(),
                    3 if random(3) == 0 => " | ".into(),
                    3 if random(4) == 0 => " | closed".into(),
                    4 => format!(" | ${v:.2}"),
                    5 => format!(" | {v:.0} %"),
                    6 => format!(" | {v:.1}k"),
                    7 => format!(" | {:.2}", 1000.0 + v / large).replace('.', ","),
                    8 => format!(" | {v:.1} {{{}}}", ["red", "#8A5A36", "aim"][random(3)]),
                    _ => format!(" | {v:.0}"),
                };
            }
        }
        let mut i = Item::new("t", Kind::Table);
        (i.style, i.text) = (style, text);
        i.size = crate::model::Size::read(["m", "m", "m", "s", "l"][random(5)]).unwrap();
        i.font = crate::model::Font::read(["plain", "plain", "hand", "code"][random(4)]).unwrap();
        if random(3) == 0 {
            i.goal = [format!("{:.0}", large * 0.7), format!("{:.0}: Break even", large * 1.2), format!("-{large:.0}")][random(3)].clone();
        }
        let usual = crate::plot::usual(&i);
        (i.w, i.h) = match random(5) {
            0 => (120.0, 168.0),
            1 => (2000.0, 420.0),
            2 => (120.0 + random(500) as f64, 100.0 + random(400) as f64),
            _ => usual,
        };
        i.h = i.h.max(crate::plot::least(&i).1);
        i
    }).collect()
}

/// Shared with the page: `web/tests/charts.test.ts` checks that the page reads the same and puts everything at the same places.
#[test]
fn the_page_reads_and_lays_out_charts_in_the_same_way() {
    let cells = ["$2,140", "3.5k", "12 %", "1.284,50", "1 284", "(1,200)", "\u{2212}3.5", "about 5 people", "Q3", "1.2.3", "01.02.2025", "2:30", "8:15:30", "$3m", "5 m", "-$20", "USD 1,000,000", "+60", "1e5", "12-15", "2026-12-01", ".5", "**12** kg", "- 5", "4 bn", "1'284'000", "", "\u{20ac}"];
    let numbers: Vec<_> = cells.iter().map(|c| {
        let of = |comma| number(c, comma).map(|r| serde_json::json!([r.v, r.lead, r.tail, r.decimals, r.group.map(String::from)]));
        serde_json::json!([c, of(false), of(true)])
    }).collect();
    let times: Vec<_> = ["Jan", "Q3 2025", "2025-01-03", "Week 12", "8:30", "9 am", "5", "Room 5", "March", "Marble", "2024", "1 May", "H1", "W07", "May '26", ""].iter().map(|t| serde_json::json!([t, chart::is_time(t, false), chart::is_time(t, true)])).collect();
    let mut items = random_charts(250);
    // Long lists of marks say little more than short ones.
    let mut long = 0;
    items.retain(|i| crate::plot::plan(i).marks.len() < 60 || { long += 1; long < 4 });
    // The ones people make most, at the size they get.
    items.extend(TEN.iter().map(|(style, goal, text)| { let mut i = table(style, text); i.goal = (*goal).into(); i }));
    // Those that ECharts draws have only a size here.
    items.extend(crate::echarts_tests::TEN.iter().map(|(style, text, _)| table(style, text)));
    items.extend(random_charts(60).into_iter().enumerate().map(|(k, mut i)| { i.style = crate::echarts::KINDS[k % 10]; (i.w, i.h) = crate::plot::usual(&i); i }));
    items.push(table("columns", "Sales\nMonth | Bags | Goal\nJan | 210 | 350\nFeb | 248 | 350"));
    items.extend(["", "\n | ", "\nA | 5", "\nA\nB", "X\n | One\n | "].iter().flat_map(|t| chart::STYLES.iter().map(|s| { let mut i = Item::new("t", Kind::Table); (i.style, i.text, i.w, i.h) = (*s, t.to_string(), 300.0, 200.0); i })));
    let cases: Vec<_> = items.iter().map(|i| {
        let (c, usual) = (read(i), crate::plot::usual(i));
        // Colours, totals and signs show in the plan.
        serde_json::json!({ "item": i.fields(), "chart": chart::is(i), "kind": c.kind.word(), "usual": [usual.0, usual.1], "least": crate::plot::least(i).1, "plan": crate::plot::plan(i).table() })
    }).collect();
    let lines = |all: &[serde_json::Value]| all.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",\n");
    let text = format!("{{\"numbers\":[\n{}\n],\n\"times\":[\n{}\n],\n\"cases\":[\n{}\n]}}\n", lines(&numbers), lines(&times), lines(&cases));
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/web/tests/chart-cases.json");
    if std::env::var("UPDATE").is_ok() {
        std::fs::write(path, &text).unwrap();
    }
    assert!(std::fs::read_to_string(path).unwrap_or_default() == text, "run UPDATE=1 cargo test, then npm test in web/");
}

/// Nobody may see a word on another word, on a line or cut off at the edge, whatever is in the table.
#[test]
fn no_label_lies_on_another_or_leaves_the_chart() {
    let mut bad = vec![];
    for (n, i) in random_charts(900).iter().enumerate() {
        let p = crate::plot::plan(i);
        let c = read(i);
        let mut say = |what: String| bad.push(format!("{n} {} {}x{} {:?}: {what}", c.kind.word(), i.w, i.h, i.text.chars().take(60).collect::<String>()));
        let title = crate::rich::height(&crate::plot::name_rows(i, &c.name));
        for look in crate::paint::ALL {
            let paint = crate::paint::paint(look);
            // As wide as they are in this look, and as high as their letters.
            let rects: Vec<crate::model::Rect> = p.labels.iter().map(|l| {
                let (f, scale) = paint.face(i.font, l.role, l.bold);
                let w = l.text.chars().map(|c| f.letter(c)).sum::<f64>() * l.size * scale;
                let h = l.size * scale * if l.role == crate::look::Role::Heading { 0.9 } else { 1.0 };
                crate::model::Rect::new(l.x - w * l.side, l.y - h / 2.0, w, h)
            }).collect();
            for (a, (r, l)) in rects.iter().zip(&p.labels).enumerate() {
                if r.x < -0.5 || r.y < title - 1.0 || r.right() > i.w + 0.5 || r.bottom() > i.h + 0.5 {
                    say(format!("{look}: \"{}\" leaves the chart {r:?}", l.text));
                }
                for (b, o) in rects.iter().enumerate().skip(a + 1) {
                    if r.touches(o) {
                        say(format!("{look}: \"{}\" lies on \"{}\"", l.text, p.labels[b].text));
                    }
                }
                for m in &p.marks {
                    let hit = match m.what {
                        // Words in a bar are meant to be there.
                        "bar" if l.ink.starts_with("on ") => false,
                        "bar" | "chip" => { let (w, h) = if m.what == "bar" { (m.at[2], m.at[3]) } else { (m.at[2], m.at[2]) }; crate::model::Rect::new(m.at[0], m.at[1], w, h).grow(-0.5).touches(r) }
                        "dot" => crate::model::Rect::new(m.at[0], m.at[1], 0.0, 0.0).grow(m.at[2]).touches(r),
                        "goal" => crate::model::Rect::new(m.at[0], m.at[1], (m.at[2] - m.at[0]).max(0.1), (m.at[3] - m.at[1]).max(0.1)).touches(r),
                        "line" => m.at.chunks(2).zip(m.at.chunks(2).skip(1)).any(|(a, b)| crate::check::crosses((a[0], a[1]), (b[0], b[1]), *r)),
                        _ => false,
                    };
                    if hit {
                        say(format!("{look}: \"{}\" lies on a {}", l.text, m.what));
                    }
                }
            }
        }
        for m in &p.marks {
            let (x, y): (Vec<f64>, Vec<f64>) = match m.what {
                "bar" => (vec![m.at[0], m.at[0] + m.at[2]], vec![m.at[1], m.at[1] + m.at[3]]),
                "arc" => (vec![m.at[0] - m.at[2], m.at[0] + m.at[2]], vec![m.at[1] - m.at[2], m.at[1] + m.at[2]]),
                "chip" | "arrow" => (vec![m.at[0]], vec![m.at[1]]),
                "dot" => (vec![m.at[0] - m.at[2], m.at[0] + m.at[2]], vec![m.at[1] - m.at[2], m.at[1] + m.at[2]]),
                _ => (m.at.iter().step_by(2).copied().collect(), m.at.iter().skip(1).step_by(2).copied().collect()),
            };
            if m.at.iter().any(|v| !v.is_finite()) || x.iter().any(|x| *x < -1.0 || *x > i.w + 1.0) || y.iter().any(|y| *y < title - 1.0 || *y > i.h + 1.0) {
                say(format!("a {} leaves the chart {:?}", m.what, m.at.iter().take(6).collect::<Vec<_>>()));
            }
        }
    }
    assert!(bad.is_empty(), "{} times, the first:\n{}", bad.len(), bad.iter().step_by((bad.len() / 25).max(1)).cloned().collect::<Vec<_>>().join("\n"));
}
