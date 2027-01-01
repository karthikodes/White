//! What is on a board: items, their fields, and the rules for changing one field at a time.

use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

pub type Fields = Map<String, Value>;

macro_rules! words {
    ($name:ident { $($variant:ident = $word:literal),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum $name { $($variant),+ }
        impl $name {
            pub const ALL: &'static [&'static str] = &[$($word),+];
            pub fn word(self) -> &'static str { match self { $($name::$variant => $word),+ } }
            pub fn read(word: &str) -> Option<Self> { match word { $($word => Some($name::$variant),)+ _ => None } }
        }
    };
}

words!(Kind { Box = "box", Text = "text", Note = "note", Section = "section", Arrow = "arrow", Pen = "pen", Image = "image", Table = "table", Legend = "legend", Drawing = "drawing" });
words!(Shape { Rounded = "rounded", Rectangle = "rectangle", Ellipse = "ellipse", Diamond = "diamond", Pill = "pill", Cylinder = "cylinder", Frame = "frame", Layer = "layer", Block = "block", Neurons = "neurons" });
words!(Style {
    Fill = "fill", Outline = "outline", Dashed = "dashed", Bare = "bare",
    // How a table is shown as a chart.
    Bars = "bars", Columns = "columns", Stacked = "stacked", Line = "line", Share = "share", Ring = "ring", Dots = "dots", Waterfall = "waterfall", Number = "number", Compare = "compare", Chart = "chart",
    // These are drawn by ECharts.
    Funnel = "funnel", Sankey = "sankey", Heatmap = "heatmap", Radar = "radar", Treemap = "treemap", Sunburst = "sunburst", Candles = "candles", Boxplot = "boxplot", Gauge = "gauge", Custom = "custom",
});
words!(Heads { End = "end", Both = "both", None = "none" });
words!(Size { S = "s", M = "m", L = "l", Xl = "xl" });
words!(Font { Plain = "plain", Hand = "hand", Code = "code" });
words!(Align { Left = "left", Center = "center", Right = "right" });
words!(Status { Works = "works", Partly = "partly", Suggested = "suggested", Later = "later" });
words!(Meaning { Idea = "idea", Step = "step", System = "system", Pain = "pain", Decision = "decision", Question = "question", Task = "task" });

pub const LIMIT: f64 = 1_000_000.0;
pub const MAX_TEXT: usize = 4000;
/// A table holds the words of many cells.
pub const MAX_TABLE: usize = 40_000;

/// Fields that say where an item is, and fields that hold its words.
/// These are the ones a person protects by holding the item.
pub const LAYS: &[&str] = &["list", "row", "column", "grid"];
pub const PLACE: &[&str] = &["x", "y", "w", "h", "from", "to", "start", "end", "points", "cols", "from_row", "to_row", "inside", "path"];
pub const WORDS: &[&str] = &["text"];

/// More than that is a number to write in words.
pub const MOST_TIMES: u64 = 9999;
const FIELDS: &[&str] = &[
    "kind", "shape", "inside", "same", "exact", "fill", "line", "letters", "round", "opacity", "path", "sent", "snug", "by_hand", "no", "hue", "tag", "lay", "x", "y", "w", "h", "cols", "goal", "with", "from", "to", "from_row", "to_row", "start", "end", "heads", "src", "text", "color", "style", "size", "font", "align", "state", "icon", "times", "facts", "meaning",
    "done", "maybe", "points", "z", "by", "edited_by",
];

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: String,
    pub kind: Kind,
    pub shape: Shape,
    /// The box this lives in, with places of its own. `None`: on the page. An arrow between two items has no say in it.
    pub inside: Option<String>,
    /// The box whose inside this one has, too. The inside is there only once.
    pub same: Option<String>,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub text: String,
    pub color: String,
    pub style: Style,
    pub size: Size,
    pub font: Font,
    /// `None` is the usual one: centred in a box, on the left elsewhere.
    pub align: Option<Align>,
    pub meaning: Option<Meaning>,
    /// How far it is: works today, partly, not built, suggested, later.
    pub state: Option<Status>,
    /// The name of a small icon at its corner.
    pub icon: String,
    /// How often it is there, in a row: six layers that are all alike. 0 where nobody says so.
    pub times: u32,
    /// Numbers about it, by name, as they are written: size, 4 GB.
    pub facts: Vec<(String, String)>,
    pub done: Option<bool>,
    /// Only suggested by an agent. It is not part of the board until the person keeps it.
    pub maybe: bool,
    pub from: Option<String>,
    pub to: Option<String>,
    pub start: Option<[f64; 2]>,
    pub end: Option<[f64; 2]>,
    pub points: Vec<f64>,
    /// How wide the columns of a table are, compared with each other.
    pub cols: Vec<f64>,
    /// A line across a chart: `20`, or `20: Break even`.
    pub goal: String,
    /// For a chart that ECharts draws: what is laid over its description, as JSON.
    pub with: String,
    /// For an arrow at a row of a table: the words of its first cell.
    pub from_row: String,
    pub to_row: String,
    /// Its place and size are as somebody said: nothing moves it or makes it larger, and it may lie on other things. See FREE.md.
    pub exact: bool,
    /// The colour inside, or `none`. Empty: as `color` and the look have it. A colour by name follows the look, `#rrggbb` stays as it is.
    pub fill: String,
    /// The edge, or the stroke of a path: `none`, or colour, width, dashes and `round`, as in `#5B9DFF 3 12 10`.
    pub line: String,
    /// Size of the letters in pixels, and their weight: `35 700`. Empty: by `size`.
    pub letters: String,
    /// The corner in pixels.
    pub round: Option<f64>,
    /// From 0 to 1.
    pub opacity: f64,
    /// Straight and curved lines from the corner of the item: `M0 0L10 0C...Z`. A pen stroke has either this or `points`.
    pub path: String,
    /// For a piece of a drawing: what an agent last sent for it, as a short sum, and where that was. So the same line sent again is known,
    /// whatever somebody has done to the piece since.
    pub sent: String,
    /// Laid out and drawn the compact way: words at the left, a number at the right, the name of a section in its frame. See COMPACT.md.
    pub snug: bool,
    /// A person has put it where it is, so the compact way lets it stand there.
    pub by_hand: bool,
    /// Its number among steps, `3`, or `3/5` in a list, where a line leads from one to the next. White works it out.
    pub no: String,
    /// The colour White gives it on a compact board as long as nobody has said one: steps have one each, and so have the parts of a plan.
    /// Only for the eyes: `look` does not tell it, and it is worked out anew when something is drawn.
    pub hue: String,
    /// A word or a number at the right: `new`, `14 km`.
    pub tag: String,
    /// How a section lays out what is in it: `list`, `row`, `column` or `grid`. Empty: as fits.
    pub lay: String,
    /// Which ends of an arrow have a head.
    pub heads: Heads,
    /// The name of a file in the folder next to the board: of a picture, of a page as in "plan.pdf#3", or behind a box.
    pub src: String,
    pub z: i64,
    pub by: String,
    pub edited_by: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Rect { x, y, w, h }
    }
    pub fn right(&self) -> f64 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f64 {
        self.y + self.h
    }
    pub fn cx(&self) -> f64 {
        self.x + self.w / 2.0
    }
    pub fn cy(&self) -> f64 {
        self.y + self.h / 2.0
    }
    pub fn grow(&self, by: f64) -> Rect {
        Rect::new(self.x - by, self.y - by, self.w + 2.0 * by, self.h + 2.0 * by)
    }
    pub fn touches(&self, o: &Rect) -> bool {
        self.x < o.right() && o.x < self.right() && self.y < o.bottom() && o.y < self.bottom()
    }
    pub fn contains(&self, o: &Rect) -> bool {
        o.x >= self.x && o.y >= self.y && o.right() <= self.right() && o.bottom() <= self.bottom()
    }
    pub fn has(&self, x: f64, y: f64) -> bool {
        x >= self.x && x <= self.right() && y >= self.y && y <= self.bottom()
    }
    pub fn union(&self, o: &Rect) -> Rect {
        let (x, y) = (self.x.min(o.x), self.y.min(o.y));
        Rect::new(x, y, self.right().max(o.right()) - x, self.bottom().max(o.bottom()) - y)
    }
    pub fn around<'a>(rects: impl IntoIterator<Item = &'a Rect>) -> Option<Rect> {
        rects.into_iter().fold(None, |all: Option<Rect>, r| Some(all.map_or(*r, |a| a.union(r))))
    }
}

/// A number without a pointless ".0", rounded so files and messages stay readable.
pub fn number(n: f64) -> Value {
    let n = (n * 10.0).round() / 10.0;
    if n.fract() == 0.0 { json!(n as i64) } else { json!(n) }
}

fn read_number(field: &str, v: &Value) -> Result<f64, String> {
    let n = match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().trim_end_matches("px").parse().ok(),
        _ => None,
    };
    match n {
        Some(n) if n.is_finite() && n.abs() <= LIMIT => Ok(n),
        Some(_) => Err(format!("`{field}` must be between -1000000 and 1000000")),
        None => Err(format!("`{field}` must be a number, not {v}")),
    }
}

fn read_word<T>(field: &str, v: &Value, read: fn(&str) -> Option<T>, all: &[&str]) -> Result<T, String> {
    let word = v.as_str().unwrap_or("").trim().to_lowercase();
    read(&word).ok_or_else(|| format!("`{field}` must be one of {}, not {v}", all.join(", ")))
}

fn read_point(field: &str, v: &Value) -> Result<Option<[f64; 2]>, String> {
    match v {
        Value::Null => Ok(None),
        Value::Array(a) if a.len() == 2 => Ok(Some([read_number(field, &a[0])?, read_number(field, &a[1])?])),
        _ => Err(format!("`{field}` must be [x, y]")),
    }
}

/// Palette names, common other names for them, or a hex colour.
pub fn read_color(v: &Value) -> Result<String, String> {
    let word = v.as_str().unwrap_or("").trim().to_lowercase();
    let look = crate::look::look();
    if look.colors.contains(&word) {
        return Ok(word);
    }
    if let Some(known) = look.aliases.get(&word) {
        return Ok(known.clone());
    }
    let hex = word.trim_start_matches('#');
    if word.starts_with('#') && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        if hex.len() == 6 {
            return Ok(format!("#{hex}"));
        }
        if hex.len() == 3 {
            return Ok(hex.chars().fold("#".into(), |s, c| format!("{s}{c}{c}")));
        }
    }
    Err(format!("`color` must be one of {} or a hex colour like #3366cc, not {v}", look.colors.join(", ")))
}

impl From<bool> for Align {
    fn from(centre: bool) -> Self {
        if centre { Align::Center } else { Align::Left }
    }
}

impl Item {
    pub fn new(id: &str, kind: Kind) -> Self {
        let (w, h) = match kind {
            Kind::Section => (432.0, 288.0),
            Kind::Note => (192.0, 120.0),
            Kind::Arrow => (0.0, 0.0),
            _ => (144.0, 72.0),
        };
        Item {
            id: id.into(),
            kind,
            shape: Shape::Rounded,
            inside: None,
            same: None,
            x: 0.0,
            y: 0.0,
            w,
            h,
            text: String::new(),
            color: "ink".into(),
            style: if matches!(kind, Kind::Box | Kind::Note) { Style::Outline } else { Style::Fill },
            size: Size::M,
            font: Font::Plain,
            align: None,
            meaning: None,
            state: None,
            icon: String::new(),
            done: None,
            maybe: false,
            from: None,
            to: None,
            start: None,
            end: None,
            points: vec![],
            cols: vec![],
            times: 0,
            facts: vec![],
            goal: String::new(),
            with: String::new(),
            from_row: String::new(),
            to_row: String::new(),
            exact: false,
            fill: String::new(),
            line: String::new(),
            letters: String::new(),
            round: None,
            opacity: 1.0,
            path: String::new(),
            sent: String::new(),
            snug: false,
            by_hand: false,
            no: String::new(),
            hue: String::new(),
            tag: String::new(),
            lay: String::new(),
            heads: if kind == Kind::Pen { Heads::None } else { Heads::End },
            src: String::new(),
            z: 0,
            by: String::new(),
            edited_by: String::new(),
        }
    }

    pub fn rect(&self) -> Rect {
        Rect::new(self.x, self.y, self.w, self.h)
    }

    /// Everything except arrows takes up room of its own. What the colours mean is kept as an item, but it is not on the board.
    pub fn is_solid(&self) -> bool {
        !matches!(self.kind, Kind::Arrow | Kind::Legend)
    }

    /// Exact things may be as thin as a line.
    fn least(&self) -> f64 {
        if self.exact || self.kind == Kind::Drawing { 0.0 } else { 8.0 }
    }

    /// Painted plainly: what it says itself and nothing of the look. Everything that White places itself keeps the depth of the look.
    pub fn is_plain(&self) -> bool {
        !self.path.is_empty() || self.exact && !(self.fill.is_empty() && self.line.is_empty())
    }
    /// Letters as large as somebody said, in lines that do not break, and with no sign in them that means something.
    pub fn is_literal(&self) -> bool {
        self.exact && self.kind == Kind::Text && !self.letters.is_empty()
    }

    /// Still waiting for somebody: marked `done: false`, or a kind of thing that stays open until done.
    pub fn is_open(&self) -> bool {
        // What is only suggested waits for a Keep or a Drop, not for its answer.
        if self.maybe {
            return false;
        }
        match self.done {
            Some(done) => !done,
            None => self.meaning.is_some_and(|m| crate::look::look().open.iter().any(|o| o == m.word())),
        }
    }

    /// Which fields this kind of item has.
    pub fn uses(&self, field: &str) -> bool {
        match field {
            "shape" => self.kind == Kind::Box,
            "inside" => self.from.is_none() || self.to.is_none(),
            "same" => crate::inside::can_hold(self.kind),
            "x" | "y" | "w" | "h" => self.is_solid(),
            // The place in its own numbers where a drawing begins.
            "start" if self.kind == Kind::Drawing => true,
            "from" | "to" | "from_row" | "to_row" | "start" | "end" => self.kind == Kind::Arrow,
            "exact" => self.is_solid() && self.kind != Kind::Drawing,
            "letters" => matches!(self.kind, Kind::Box | Kind::Note | Kind::Text),
            "fill" => matches!(self.kind, Kind::Box | Kind::Note | Kind::Section | Kind::Pen),
            "line" => matches!(self.kind, Kind::Box | Kind::Note | Kind::Section | Kind::Pen | Kind::Text),
            "round" => self.kind == Kind::Box,
            "opacity" => matches!(self.kind, Kind::Box | Kind::Note | Kind::Text | Kind::Pen | Kind::Image),
            "path" => self.kind == Kind::Pen,
            "snug" => !matches!(self.kind, Kind::Legend | Kind::Drawing | Kind::Pen),
            "by_hand" => self.is_solid(),
            "hue" => matches!(self.kind, Kind::Box | Kind::Note | Kind::Section | Kind::Arrow),
            "no" => matches!(self.kind, Kind::Box | Kind::Note) || matches!(self.kind, Kind::Table | Kind::Text) && self.snug,
            "tag" => matches!(self.kind, Kind::Box | Kind::Note | Kind::Section),
            "lay" => self.kind == Kind::Section,
            "cols" | "goal" | "with" => self.kind == Kind::Table,
            "points" => self.kind == Kind::Pen && self.path.is_empty(),
            "facts" => matches!(self.kind, Kind::Box | Kind::Note | Kind::Text | Kind::Section),
            "times" => self.is_solid() && self.kind != Kind::Pen,
            "heads" => self.kind == Kind::Arrow && self.heads != Heads::End || self.kind == Kind::Pen && self.heads != Heads::None,
            "src" => matches!(self.kind, Kind::Image | Kind::Box),
            "font" => self.font != Font::Plain,
            "color" | "style" | "size" => !matches!(self.kind, Kind::Legend | Kind::Drawing),
            _ => true,
        }
    }

    pub fn get(&self, field: &str) -> Value {
        let point = |p: &Option<[f64; 2]>| p.map_or(Value::Null, |p| json!([number(p[0]), number(p[1])]));
        let word = |s: &str| if s.is_empty() { Value::Null } else { json!(s) };
        match field {
            "kind" => json!(self.kind.word()),
            "shape" => json!(self.shape.word()),
            "inside" => self.inside.as_deref().map_or(Value::Null, |s| json!(s)),
            "same" => self.same.as_deref().map_or(Value::Null, |s| json!(s)),
            "x" => number(self.x),
            "y" => number(self.y),
            "w" => number(self.w),
            "h" => number(self.h),
            "text" => word(&self.text),
            "color" => json!(self.color),
            "style" => json!(self.style.word()),
            "size" => json!(self.size.word()),
            "font" => json!(self.font.word()),
            "align" => self.align.map_or(Value::Null, |a| json!(a.word())),
            "meaning" => self.meaning.map_or(Value::Null, |m| json!(m.word())),
            "state" => self.state.map_or(Value::Null, |s| json!(s.word())),
            "icon" => word(&self.icon),
            "facts" if self.facts.is_empty() => Value::Null,
            "facts" => Value::Object(self.facts.iter().map(|(n, v)| (n.clone(), json!(v))).collect()),
            "times" => if self.times > 1 { json!(self.times) } else { Value::Null },
            "done" => self.done.map_or(Value::Null, |d| json!(d)),
            "maybe" => if self.maybe { json!(true) } else { Value::Null },
            "from" => self.from.as_deref().map_or(Value::Null, |s| json!(s)),
            "to" => self.to.as_deref().map_or(Value::Null, |s| json!(s)),
            "start" => point(&self.start),
            "end" => point(&self.end),
            "points" => Value::Array(self.points.iter().map(|n| number(*n)).collect()),
            "cols" => Value::Array(self.cols.iter().map(|n| number(*n)).collect()),
            "goal" => word(&self.goal),
            "with" => word(&self.with),
            "from_row" => word(&self.from_row),
            "to_row" => word(&self.to_row),
            "exact" => if self.exact { json!(true) } else { Value::Null },
            "fill" => word(&self.fill),
            "line" => word(&self.line),
            "letters" => word(&self.letters),
            "round" => self.round.map_or(Value::Null, number),
            "opacity" => if self.opacity >= 1.0 { Value::Null } else { json!((self.opacity * 100.0).round() / 100.0) },
            "path" => word(&self.path),
            "sent" => word(&self.sent),
            "snug" => if self.snug { json!(true) } else { Value::Null },
            "by_hand" => if self.by_hand { json!(true) } else { Value::Null },
            "no" => word(&self.no),
            "hue" => word(&self.hue),
            "tag" => word(&self.tag),
            "lay" => word(&self.lay),
            "heads" => json!(self.heads.word()),
            "src" => word(&self.src),
            "z" => json!(self.z),
            "by" => word(&self.by),
            "edited_by" => word(&self.edited_by),
            _ => Value::Null,
        }
    }

    pub fn set(&mut self, field: &str, v: &Value) -> Result<(), String> {
        let id = |v: &Value| match v {
            Value::Null => Ok(None),
            Value::String(s) if !s.is_empty() => Ok(Some(s.clone())),
            _ => Err(format!("`{field}` must be the id of an item")),
        };
        match field {
            "kind" => self.kind = read_word(field, v, Kind::read, Kind::ALL)?,
            "shape" => self.shape = read_word(field, v, Shape::read, Shape::ALL)?,
            "x" => self.x = read_number(field, v)?,
            "y" => self.y = read_number(field, v)?,
            "w" => self.w = read_number(field, v)?.max(self.least()),
            "h" => self.h = read_number(field, v)?.max(self.least()),
            "text" => {
                let text = match v {
                    Value::Null => String::new(),
                    Value::String(s) => s.replace("\r\n", "\n").replace('\t', "  "),
                    Value::Number(n) => n.to_string(),
                    _ => return Err("`text` must be words".into()),
                };
                let most = if self.kind == Kind::Table { MAX_TABLE } else { MAX_TEXT };
                if text.chars().count() > most {
                    return Err(format!("`text` is longer than {most} characters, split it over several items"));
                }
                self.text = text;
            }
            "color" => self.color = read_color(v)?,
            "style" => self.style = read_word(field, v, Style::read, Style::ALL)?,
            "size" => self.size = read_word(field, v, Size::read, Size::ALL)?,
            "font" => self.font = read_word(field, v, Font::read, Font::ALL)?,
            "align" => self.align = if v.is_null() { None } else { Some(read_word(field, v, Align::read, Align::ALL)?) },
            "meaning" => {
                self.meaning = match v {
                    Value::Null => None,
                    Value::String(s) if s.is_empty() || s == "none" => None,
                    _ => Some(read_word(field, v, Meaning::read, Meaning::ALL)?),
                }
            }
            "state" => self.state = if v.is_null() || v == "none" { None } else { Some(read_word(field, v, Status::read, Status::ALL)?) },
            "icon" => {
                let name = v.as_str().unwrap_or("");
                self.icon = if name.is_empty() || name == "none" { String::new() } else { crate::icons::find(name).ok_or_else(|| crate::icons::hint(name))?.into() };
            }
            "facts" => {
                let mut all = vec![];
                for (n, v) in v.as_object().into_iter().flatten().filter(|(_, v)| !v.is_null()) {
                    let words = v.as_str().map_or(v.to_string(), str::to_string);
                    all.push(crate::facts::read(&format!("{n} {words}")).ok_or(format!("`facts` are a name and a number each, such as size and 4 GB, not {n} and {words}"))?);
                }
                if all.len() > crate::facts::MOST {
                    return Err(format!("`facts` can be {} at most", crate::facts::MOST));
                }
                self.facts = all;
            }
            "times" => {
                let n = match v {
                    Value::Null => Some(0),
                    Value::String(s) => s.trim().trim_matches(['x', 'X', '\u{d7}']).trim().parse().ok(),
                    _ => v.as_u64(),
                };
                self.times = match n.ok_or("`times` must be a whole number, such as 6")? {
                    0 | 1 => 0,
                    n if n <= MOST_TIMES => n as u32,
                    _ => return Err(format!("`times` can be {MOST_TIMES} at most")),
                }
            }
            "done" => {
                self.done = match v {
                    Value::Null => None,
                    Value::Bool(b) => Some(*b),
                    Value::String(s) if s == "true" => Some(true),
                    Value::String(s) if s == "false" => Some(false),
                    _ => return Err("`done` must be true or false".into()),
                }
            }
            "maybe" => self.maybe = v == true || v == "true",
            "inside" => self.inside = id(v)?.filter(|_| self.uses("inside")),
            "same" => self.same = id(v)?,
            "from" => self.from = id(v)?,
            "to" => self.to = id(v)?,
            "start" => self.start = read_point(field, v)?,
            "end" => self.end = read_point(field, v)?,
            "points" => {
                let list = v.as_array().ok_or("`points` must be a list of numbers")?;
                if list.len() % 2 != 0 || list.len() > 20_000 {
                    return Err("`points` must be pairs of x and y, at most 10000 of them".into());
                }
                self.points = list.iter().map(|n| read_number(field, n)).collect::<Result<_, _>>()?;
            }
            "cols" => {
                let list = v.as_array().ok_or("`cols` must be a list of numbers")?;
                self.cols = list.iter().take(200).map(|n| Ok(read_number(field, n)?.max(24.0))).collect::<Result<_, String>>()?;
            }
            "goal" => {
                let words = match v {
                    Value::Number(n) => n.to_string(),
                    _ => v.as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" "),
                };
                if !words.is_empty() && crate::chart::number(&words, false).is_none() {
                    return Err(format!("`goal` must begin with a number, not {v}"));
                }
                self.goal = words.chars().take(120).collect();
            }
            "with" => self.with = crate::echarts::read_with(v)?,
            "from_row" => self.from_row = v.as_str().unwrap_or("").into(),
            "to_row" => self.to_row = v.as_str().unwrap_or("").into(),
            "exact" => self.exact = v == true || v == "true",
            "fill" => self.fill = crate::free::read_fill(v)?,
            "line" => self.line = crate::free::read_pen(v)?,
            "letters" => self.letters = crate::free::read_letters(v)?,
            "round" => self.round = if v.is_null() { None } else { Some(read_number(field, v)?.clamp(0.0, 10_000.0)) },
            "opacity" => self.opacity = if v.is_null() { 1.0 } else { read_number(field, v)?.clamp(0.0, 1.0) },
            "path" => self.path = crate::free::read_path(v)?,
            "sent" => self.sent = v.as_str().filter(|s| s.len() < 60 && s.chars().all(|c| c.is_ascii_hexdigit() || " -.".contains(c))).unwrap_or("").into(),
            "snug" => self.snug = v == true || v == "true",
            "by_hand" => self.by_hand = v == true || v == "true",
            "no" => self.no = v.as_str().filter(|s| s.len() < 12 && s.chars().all(|c| c.is_ascii_digit() || c == '/')).unwrap_or("").into(),
            "hue" => self.hue = v.as_str().filter(|c| crate::look::look().colors.iter().any(|k| k == c)).unwrap_or("").into(),
            "tag" => self.tag = v.as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ").chars().take(280).collect(),
            "lay" => self.lay = match v.as_str().unwrap_or("") { "" => String::new(), w if LAYS.contains(&w) => w.into(), w => return Err(format!("`lay` must be one of {}, not \"{w}\"", LAYS.join(", "))) },
            "heads" => self.heads = read_word(field, v, Heads::read, Heads::ALL)?,
            "src" => {
                let name = v.as_str().unwrap_or("");
                let (file, page) = name.split_once('#').unwrap_or((name, "1"));
                if !is_file_name(file) || page.parse::<u32>().is_err() {
                    return Err("`src` must be the name of a file next to the board".into());
                }
                self.src = name.into();
            }
            "z" => self.z = v.as_i64().ok_or("`z` must be a whole number")?,
            "by" => self.by = v.as_str().unwrap_or("").into(),
            "edited_by" => self.edited_by = v.as_str().unwrap_or("").into(),
            _ => return Err(format!("there is no field `{field}`")),
        }
        if !self.uses("inside") {
            self.inside = None;
        }
        Ok(())
    }

    pub fn fields(&self) -> Fields {
        let mut out = Map::new();
        out.insert("id".into(), json!(self.id));
        for field in FIELDS {
            let v = self.get(field);
            if self.uses(field) && !v.is_null() {
                out.insert((*field).into(), v);
            }
        }
        out
    }

    pub fn from_fields(fields: &Fields) -> Result<Item, String> {
        let id = fields.get("id").and_then(Value::as_str).unwrap_or("");
        check_id(id)?;
        let kind = read_word("kind", fields.get("kind").unwrap_or(&Value::Null), Kind::read, Kind::ALL)?;
        let mut item = Item::new(id, kind);
        // How small it may be depends on this one.
        if let Some(v) = fields.get("exact") {
            item.set("exact", v)?;
        }
        for (field, v) in fields {
            if field != "id" {
                item.set(field, v).map_err(|e| format!("item \"{id}\": {e}"))?;
            }
        }
        Ok(item)
    }

    /// The fields that differ, as (before, after).
    pub fn difference(&self, after: &Item) -> (Fields, Fields) {
        let (mut old, mut new) = (Map::new(), Map::new());
        for field in FIELDS {
            let (a, b) = (self.get(field), after.get(field));
            if a != b {
                old.insert((*field).into(), a);
                new.insert((*field).into(), b);
            }
        }
        (old, new)
    }
}

/// A plain name, so it can never point outside the board's own folder.
pub fn is_file_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 120 && !name.starts_with('.') && name.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}

pub fn check_id(id: &str) -> Result<(), String> {
    if id.is_empty() || id.len() > 60 || !id.chars().all(|c| c.is_alphanumeric() || "-_.".contains(c)) {
        return Err(format!("\"{id}\" cannot be an id: use up to 60 letters, digits, - or _"));
    }
    Ok(())
}

/// The items by id. Drawing order is `z`, with sections always underneath.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Board {
    pub items: BTreeMap<String, Item>,
    /// The framework this board follows, by the name of its file. Empty for none.
    pub form: String,
    /// New things are laid out the compact way.
    pub snug: bool,
    /// The palette of the whole board: a name, `#rrggbb`, or empty for the look of whoever sees it.
    pub palette: String,
    /// Boxes that are open in this view of a board. Only `unfold` makes such boards, and nothing of it is kept.
    pub walls: std::collections::BTreeSet<String>,
    /// The closed boxes in it that hold something: how much, and how much of that is open. Also from `unfold`, and not kept.
    pub inner: BTreeMap<String, (usize, usize)>,
    /// Pieces of drawings, with the drawing each belongs to. From `unfold`, where they lie among everything else.
    pub pieces: BTreeMap<String, String>,
    /// The boxes in it that have the inside of another one, with its id and its name. From `unfold` as well.
    pub shares: BTreeMap<String, (String, String)>,
    /// What the numbers in its boxes and sections come to. Also from `unfold`.
    pub sums: BTreeMap<String, Vec<crate::facts::Sum>>,
}

impl Board {
    /// With the colours one sees, where nobody has said one.
    pub fn painted(&self) -> std::borrow::Cow<'_, Board> {
        if !self.items.values().any(|i| !i.hue.is_empty() && i.color == "ink") {
            return std::borrow::Cow::Borrowed(self);
        }
        let mut out = self.clone();
        out.items.values_mut().filter(|i| !i.hue.is_empty() && i.color == "ink").for_each(|i| i.color = i.hue.clone());
        std::borrow::Cow::Owned(out)
    }
    pub fn get(&self, id: &str) -> Option<&Item> {
        self.items.get(id)
    }
    pub fn top(&self) -> i64 {
        self.items.values().map(|i| i.z).max().unwrap_or(0)
    }
    /// Stable order for files and for reading: oldest first.
    pub fn in_order(&self) -> Vec<&Item> {
        let mut all: Vec<&Item> = self.items.values().collect();
        all.sort_by(|a, b| a.z.cmp(&b.z).then_with(|| a.id.cmp(&b.id)));
        all
    }
    pub fn solids(&self) -> impl Iterator<Item = &Item> {
        self.items.values().filter(|i| i.is_solid())
    }
    /// Without what is only suggested, and without what hangs on that or is in it.
    pub fn kept(&self) -> Board {
        let mut out = self.clone();
        out.items.retain(|_, i| !i.maybe);
        while out.items.len() < self.items.len() {
            let there: std::collections::HashSet<String> = out.items.keys().cloned().collect();
            let before = out.items.len();
            out.items.retain(|_, i| [&i.inside, &i.from, &i.to].into_iter().flatten().all(|e| there.contains(e)));
            if out.items.len() == before {
                break;
            }
        }
        out
    }
    /// New things in a suggestion, or arrows at one, are part of it. And what is kept is kept with everything in it, and
    /// with the arrows between things that are there now.
    pub fn suggest_along(&mut self, before: &Board) {
        if !self.items.values().chain(before.items.values()).any(|i| i.maybe) {
            return;
        }
        let kept: Vec<String> = self.items.values().filter(|i| !i.maybe && before.get(&i.id).is_some_and(|b| b.maybe)).map(|i| i.id.clone()).collect();
        let now: std::collections::HashSet<String> = kept.iter().cloned().chain(kept.iter().flat_map(|k| before.contents(k).into_iter().chain(before.deep(k)))).collect();
        for id in &now {
            if let Some(i) = self.items.get_mut(id) {
                i.maybe = false;
            }
        }
        if !kept.is_empty() {
            let real = |id: &Option<String>| id.as_deref().is_none_or(|e| self.get(e).is_some_and(|i| !i.maybe));
            let joins: Vec<String> = self.arrows().filter(|a| a.maybe && [&a.from, &a.to].into_iter().flatten().any(|e| now.contains(e)) && real(&a.from) && real(&a.to)).map(|a| a.id.clone()).collect();
            for id in joins {
                self.items.get_mut(&id).unwrap().maybe = false;
            }
        }
        let new: Vec<String> = self.items.keys().filter(|id| !before.items.contains_key(*id)).cloned().collect();
        loop {
            let is = |id: &Option<String>| id.as_deref().and_then(|e| self.get(e)).is_some_and(|i| i.maybe);
            let more: Vec<String> = new.iter().filter(|id| self.get(id).is_some_and(|i| !i.maybe && (is(&i.inside) || is(&i.from) || is(&i.to) || self.parent(id).is_some_and(|s| s.maybe)))).cloned().collect();
            if more.is_empty() {
                return;
            }
            for id in more {
                self.items.get_mut(&id).unwrap().maybe = true;
            }
        }
    }
    pub fn arrows(&self) -> impl Iterator<Item = &Item> {
        self.items.values().filter(|i| i.kind == Kind::Arrow)
    }

    /// The smallest section an item sits in, on its own level.
    pub fn parent(&self, id: &str) -> Option<&Item> {
        let item = self.get(id)?;
        self.section_at(&item.rect(), Some(item))
    }

    pub fn section_at(&self, rect: &Rect, of: Option<&Item>) -> Option<&Item> {
        self.smallest(self.items.values(), rect, of)
    }
    /// The section of each thing that is in one, for whoever needs all of them.
    pub fn homes(&self) -> std::collections::HashMap<String, String> {
        let sections: Vec<&Item> = self.items.values().filter(|s| s.kind == Kind::Section).collect();
        if sections.is_empty() {
            return Default::default();
        }
        self.items.values().filter_map(|i| Some((i.id.clone(), self.smallest(sections.iter().copied(), &i.rect(), Some(i))?.id.clone()))).collect()
    }
    fn smallest<'a>(&'a self, all: impl Iterator<Item = &'a Item>, rect: &Rect, of: Option<&Item>) -> Option<&'a Item> {
        all.filter(|s| s.kind == Kind::Section && of.is_none_or(|i| i.id != s.id && i.inside == s.inside))
            .filter(|s| match of {
                Some(i) if i.kind == Kind::Section => s.w * s.h > i.w * i.h && s.rect().grow(1.0).contains(rect),
                _ => s.rect().has(rect.cx(), rect.cy()),
            })
            .min_by(|a, b| (a.w * a.h).total_cmp(&(b.w * b.h)).then_with(|| a.id.cmp(&b.id)))
    }

    /// What the colours mean. Known by its kind: a box may be called "Legend", too.
    pub fn legend(&self) -> Option<&Item> {
        self.items.values().find(|i| i.kind == Kind::Legend)
    }

    /// Everything a section carries when it moves, nested sections included.
    pub fn contents(&self, section: &str) -> Vec<String> {
        let Some(s) = self.get(section).filter(|s| s.kind == Kind::Section) else { return vec![] };
        let area = s.rect();
        self.items
            .values()
            .filter(|i| i.id != s.id && i.inside == s.inside)
            .filter(|i| match i.kind {
                Kind::Section => i.w * i.h < s.w * s.h && area.grow(1.0).contains(&i.rect()),
                Kind::Arrow => [i.start, i.end].iter().flatten().any(|p| area.has(p[0], p[1])),
                _ => area.has(i.rect().cx(), i.rect().cy()),
            })
            .map(|i| i.id.clone())
            .collect()
    }

    pub fn shift(&mut self, id: &str, dx: f64, dy: f64) {
        if let Some(i) = self.items.get_mut(id) {
            i.x += dx;
            i.y += dy;
            // That of a drawing says where its pieces begin, counted from its own 0,0, and that goes along.
            for p in [&mut i.start, &mut i.end].into_iter().flatten().filter(|_| i.kind != Kind::Drawing) {
                p[0] += dx;
                p[1] += dy;
            }
        }
    }

    pub fn bounds(&self) -> Option<Rect> {
        let mut rects: Vec<Rect> = self.solids().map(crate::look::outer).collect();
        for a in self.arrows() {
            rects.extend([a.start, a.end].iter().flatten().map(|p| Rect::new(p[0], p[1], 0.0, 0.0)));
        }
        Rect::around(&rects)
    }
}
