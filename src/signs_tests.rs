//! Two hundred made-up boards with numbers, repeats and shared insides: does any sign lie on something else?

use crate::flow_tests::Dice;
use crate::model::{Board, Kind, Rect};

/// One to four parts with boxes that have numbers, some of them with an inside, some shared, some repeated.
pub fn numbers(n: u64) -> String {
    const WORDS: [&str; 10] = ["Cache", "Parse", "Ask the manager", "Up", "Norm", "Attention head", "Pay", "Reserve stock", "Log", "Tell the customer"];
    let d = &mut Dice::new(n);
    let fact = |d: &mut Dice| match d.to(5) {
        0 => format!("size {} GB", 1 + d.to(40)),
        1 => format!("time {} ms", 1 + d.to(4000)),
        2 => format!("cost ${},{}50", 1 + d.to(90), d.to(10)),
        3 => format!("memory {}00 MB, time 0.{} s", 1 + d.to(9), 1 + d.to(9)),
        _ => format!("tokens {}00", 1 + d.to(90)),
    };
    let (mut lines, mut insides, mut holds): (Vec<String>, Vec<String>, Vec<String>) = (vec![], vec![], vec![]);
    for p in 0..1 + d.to(4) {
        let own = if d.chance(60) { format!(" [{}]", fact(d)) } else { String::new() };
        let more = if d.chance(15) { " and all that belongs to it in the second year" } else { "" };
        lines.push(format!("Part {}{more}{own}:", p + 1));
        let steps: Vec<String> = (0..1 + d.to(5)).map(|k| {
            let name = format!("{} {}{}", WORDS[d.to(WORDS.len())], (b'A' + p as u8) as char, k + 1);
            let mut details = vec![];
            if d.chance(30) { details.push(format!("x{}", 2 + d.to(200))); }
            if d.chance(15) { details.push(["diamond", "ellipse", "db", "pill"][d.to(4)].into()); }
            if d.chance(10) { details.push("icon cart".into()); }
            if !holds.is_empty() && d.chance(25) {
                details.push(format!("same as {}", holds[d.to(holds.len())]));
            } else if d.chance(40) {
                insides.push(format!("inside {name}:\n  In {name} one [{}]\n  In {name} two [{}]", fact(d), fact(d)));
                holds.push(name.clone());
            }
            if d.chance(50) { details.push(fact(d)); }
            if details.is_empty() { name } else { format!("{name} [{}]", details.join(", ")) }
        }).collect();
        if d.chance(60) { lines.push(format!("  {}", steps.join(" -> "))); } else { lines.extend(steps.iter().map(|s| format!("  {s}"))); }
    }
    lines.extend(insides);
    lines.join("\n")
}

/// Signs that lie on another sign, on another box, on the name of a part or on words in their own box; and all signs.
#[derive(Default, Debug, PartialEq)]
pub struct Count {
    pub signs: usize,
    pub boxes: usize,
    pub names: usize,
    pub words: usize,
    pub all: usize,
}
/// The lines of the name of a part, as high as their letters are.
fn lines_of(s: &crate::model::Item) -> Vec<Rect> {
    let size = crate::look::font_size(s.kind, s.size);
    let all = crate::look::wrap(&s.text, (s.w - 8.0).max(60.0), size, crate::look::Role::Heading);
    let high = size * crate::look::look().line_height;
    all.iter().enumerate().map(|(k, l)| Rect::new(s.x + 4.0, s.y - crate::look::over(s) + (k as f64 + 0.5) * high - size * 0.5, crate::look::text_width(l, size, crate::look::Role::Heading), size)).collect()
}
pub fn count(b: &Board, look: &str, out: &mut Count, worst: &mut Vec<String>) {
    let all = crate::draw::all_signs(b, crate::paint::paint(look));
    for (k, (id, r, words)) in all.iter().enumerate() {
        let hits = |o: &Rect, by: f64| r.grow(-by).touches(o);
        let mut say = |what: &str, n: &mut usize| { *n += 1; worst.push(format!("{words} on {what} {id} {r:?}")); };
        if let Some(o) = all[k + 1..].iter().find(|o| hits(&o.1, 1.0)) { say(&format!("{} {} {:?}", o.2, o.0, o.1), &mut out.signs); }
        if let Some(o) = b.solids().find(|o| o.id != *id && !matches!(o.kind, Kind::Section | Kind::Pen) && hits(&o.rect(), 1.0)) { say(&o.text, &mut out.boxes); }
        if let Some(o) = b.solids().find(|o| o.kind == Kind::Section && !b.walls.contains(&o.id) && !o.text.is_empty() && lines_of(o).iter().any(|l| hits(l, 1.0))) { say(&format!("the name {}", o.text), &mut out.names); }
        out.all += 1;
    }
}

#[test]
fn no_sign_lies_on_something_else() {
    let (mut all, mut worst) = (Count::default(), vec![]);
    for n in 0..200 {
        let b = crate::chalk_tests::board(&format!("signs-{n}"), &numbers(n));
        for level in [1, 2] {
            let v = crate::unfold::unfold(&b, &b.tree(), None, level, &Default::default()).board;
            for look in ["day", "notebook"] {
                count(&v, look, &mut all, &mut worst);
            }
        }
    }
    println!("{all:?}\n{}", worst.iter().take(40).cloned().collect::<Vec<_>>().join("\n"));
    assert_eq!(Count { all: 0, ..all }, Count::default(), "{}", worst.len());
}
