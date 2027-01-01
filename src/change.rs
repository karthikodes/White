//! What an agent sends to `change`, read forgivingly, and worked out on a desk. All or nothing.

use crate::arrange::{Mode, arrange, label_width};
use crate::desk::{Desk, Dir, PAD};
use crate::inside::{Level, Tree, can_hold};
use crate::look::{fit, font_size, height_for, up};
use crate::arrange::{ABOVE, BELOW};
use crate::model::{Board, Fields, Heads, Item, Kind, Meaning, PLACE, Rect, Shape, Size, WORDS, check_id};
use crate::words::Untold;
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};

pub const MOST: usize = 3000;
const AGAIN: &str = "Send it again if you still want that.";

#[derive(Debug, Default)]
pub struct Report {
    pub added: Vec<String>,
    pub edited: Vec<String>,
    pub removed: Vec<String>,
    /// What was not done, and why, in words for the agent.
    pub refused: Vec<String>,
    pub notes: Vec<String>,
    /// Items that stepped aside to make room.
    pub pushed: Vec<String>,
    /// Where an agent wants new things beside others.
    pub hints: Vec<(String, Dir, String)>,
}

#[derive(Debug, Default, Clone, PartialEq)]
struct Place {
    inside: Option<String>,
    next_to: Option<(Dir, String)>,
    around: Vec<String>,
    between: Option<(String, String)>,
    /// Not in any section, also when it hangs on something in one.
    outside: bool,
}

/// Lists arrive as lists, as one single thing, or as JSON text, depending on the model. Take them all.
fn list(input: &Fields, names: &[&str]) -> Result<Vec<Value>, String> {
    let Some(v) = names.iter().find_map(|n| input.get(*n)).filter(|v| !v.is_null()) else { return Ok(vec![]) };
    match v {
        Value::Array(a) => Ok(a.clone()),
        Value::Object(_) => Ok(vec![v.clone()]),
        Value::String(s) if s.trim_start().starts_with(['[', '{']) => match serde_json::from_str::<Value>(s) {
            Ok(Value::Array(a)) => Ok(a),
            Ok(v) => Ok(vec![v]),
            Err(e) => Err(format!("`{}` is not valid JSON: {e}", names[0])),
        },
        Value::String(s) => Ok(s.lines().filter(|l| !l.trim().is_empty()).map(|l| json!(l.trim())).collect()),
        _ => Err(format!("`{}` must be a list", names[0])),
    }
}

/// "a -> b: words" or "a -> b".
fn read_arrow(line: &str) -> Option<Fields> {
    let (from, rest) = line.split_once("->").or_else(|| line.split_once('→'))?;
    let (to, text) = rest.split_once(':').map_or((rest, ""), |(a, b)| (a, b));
    let clean = |s: &str| s.trim().trim_matches('"').trim().to_string();
    let mut out = Map::new();
    out.insert("kind".into(), json!("arrow"));
    out.insert("from".into(), json!(clean(from)));
    out.insert("to".into(), json!(clean(to)));
    if !text.trim().is_empty() {
        out.insert("text".into(), json!(clean(text)));
    }
    Some(out)
}

/// Other names models use for the same thing.
fn tidy_names(raw: &Fields, notes: &mut Vec<String>, who: &str) -> Fields {
    let mut out = Map::new();
    for (key, v) in raw {
        let field = match key.as_str() {
            "label" | "title" | "name" | "words" | "content" | "body" => "text",
            "type" => "kind",
            "colour" => "color",
            "position" | "where" | "at" => "place",
            "width" => "w",
            "height" => "h",
            "section" | "parent" | "in" | "group" => "inside",
            "source" => "from",
            "same_as" | "same_inside" | "shares" => "same",
            "target" => "to",
            "text_size" | "font_size" => "size",
            "meanings" | "role" => "meaning",
            other => other,
        };
        if v.is_null() && !matches!(field, "meaning" | "done" | "maybe" | "text" | "level" | "same" | "facts" | "exact" | "fill" | "line" | "letters" | "round" | "opacity" | "align" | "tag" | "lay") {
            continue;
        }
        const KNOWN: &[&str] = &[
            "id", "kind", "shape", "x", "y", "w", "h", "from", "to", "start", "end", "text", "color", "style", "size",
            "font", "align", "cols", "goal", "with", "from_row", "to_row", "state", "icon", "times", "facts", "meaning", "done", "maybe", "points", "heads", "place", "inside", "same", "level", "rule",
            "exact", "fill", "line", "letters", "round", "opacity", "path", "sent", "tag", "lay", "src", "z",
        ];
        if !KNOWN.contains(&field) {
            notes.push(format!("{who}: ignored `{key}`, there is no such field."));
            continue;
        }
        out.entry(field.to_string()).or_insert(v.clone());
    }
    let kind = out.get("kind").and_then(Value::as_str).unwrap_or("").to_lowercase().replace([' ', '-'], "_");
    let (kind, shape) = match kind.as_str() {
        "rect" | "rectangle" | "square" => ("box", Some("rectangle")),
        "rounded" | "rounded_rectangle" | "node" | "shape" => ("box", None),
        "ellipse" | "circle" | "oval" => ("box", Some("ellipse")),
        "diamond" => ("box", Some("diamond")),
        "pill" => ("box", Some("pill")),
        "layer" => ("box", Some("layer")),
        "block" => ("box", Some("block")),
        "neurons" => ("box", Some("neurons")),
        "cylinder" | "database" | "db" => ("box", Some("cylinder")),
        "sticky" | "sticky_note" | "stickynote" | "postit" => ("note", None),
        "frame" | "area" | "zone" | "container" => ("section", None),
        "line" | "connector" | "edge" | "link" => ("arrow", None),
        "" => ("", None),
        other => (other, None),
    };
    if !kind.is_empty() {
        out.insert("kind".into(), json!(kind));
    }
    if let Some(s) = shape {
        out.entry("shape".to_string()).or_insert(json!(s));
    }
    let shape = out.get("shape").and_then(Value::as_str).map(str::to_lowercase);
    if let Some(s) = shape {
        let known = match s.as_str() {
            "rect" | "square" => "rectangle",
            "circle" | "oval" => "ellipse",
            "database" | "db" => "cylinder",
            "round" | "rounded_rectangle" | "rounded-rectangle" => "rounded",
            other => other,
        };
        out.insert("shape".into(), json!(known));
    }
    if let (Some(t), Some(kind)) = (out.get("tag").and_then(Value::as_str), out.get("kind").and_then(Value::as_str).and_then(Kind::read)) {
        if let Some(text) = with_tags(kind, out.get("size").and_then(Value::as_str) == Some("xl"), out.get("text").and_then(Value::as_str).unwrap_or(""), t) {
            out.insert("text".into(), json!(text));
            out.shift_remove("tag");
        }
    }
    out
}

pub fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut last = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let next = (last + usize::from(ca != *cb)).min(row[j] + 1).min(row[j + 1] + 1);
            last = row[j + 1];
            row[j + 1] = next;
        }
    }
    row[b.len()]
}

/// Finds an item by id, or by its exact words when only one item has them.
fn find(items: &HashMap<String, String>, name: &str) -> Result<String, String> {
    let name = name.trim().trim_matches(['"', '\'', '`']);
    if items.contains_key(name) {
        return Ok(name.into());
    }
    let low = name.to_lowercase();
    let same: Vec<&String> =
        items.iter().filter(|(id, text)| id.to_lowercase() == low || text.to_lowercase() == low).map(|i| i.0).collect();
    if let [one] = same[..] {
        return Ok(one.clone());
    }
    // A file goes by its whole name, and by its name without the end.
    let bare = |t: &str| t.rsplit_once('.').filter(|(n, e)| !n.is_empty() && e.len() <= 8 && e.chars().all(|c| c.is_ascii_alphanumeric())).map(|(n, _)| n.to_string());
    if same.is_empty() {
        let near: Vec<&String> = items.iter().filter(|(_, t)| { let t = t.to_lowercase(); bare(&t).is_some_and(|b| b == low) || bare(&low).is_some_and(|b| b == t) }).map(|i| i.0).collect();
        if let [one] = near[..] {
            return Ok(one.clone());
        }
    }
    if same.len() > 1 {
        let mut ids: Vec<&str> = same.iter().map(|s| s.as_str()).collect();
        ids.sort();
        return Err(format!("\"{name}\" fits several items ({}), use the id", ids.join(", ")));
    }
    let mut close: Vec<(usize, &String)> = items.keys().map(|id| (distance(&low, &id.to_lowercase()), id)).collect();
    close.sort();
    let hint = match close.first() {
        Some((d, id)) if *d <= 2.max(low.chars().count() / 3) => format!(". Did you mean \"{id}\"?"),
        _ => ". Call look to see the ids".into(),
    };
    Err(format!("there is no item \"{name}\"{hint}"))
}

/// The same on a board: an id, the words of one item, or the way to it, as in "Map / Town". One may leave out boxes on the way.
pub fn find_on(board: &Board, name: &str) -> Result<String, String> {
    let names: HashMap<String, String> = board.items.values().map(|i| (i.id.clone(), if i.is_solid() { crate::chalk::called(i).to_string() } else { String::new() })).collect();
    let whole = find(&names, name);
    if whole.is_ok() {
        return whole;
    }
    let same = |id: &str, words: &str| crate::chalk::norm(&names[id]) == crate::chalk::norm(words);
    let mut way = crate::chalk::steps(name.trim());
    let last = way.pop().unwrap_or_default();
    let fits = |id: &&String| {
        // The boxes around it, the nearest first, are searched for the names before it.
        let mut around = board.around(id).flat_map(|b| [b].into_iter().chain(board.parent(b).map(|p| p.id.as_str())));
        let mut sections = std::iter::successors(board.parent(id), |p| board.parent(&p.id)).map(|p| p.id.as_str()).collect::<Vec<_>>().into_iter().chain(std::iter::from_fn(|| around.next()));
        same(id, &last) && way.iter().rev().all(|w| sections.any(|b| same(b, w) || board.sharers(b).iter().any(|s| same(&s.id, w))))
    };
    let mut there: Vec<&String> = names.keys().filter(|id| board.items[*id].is_solid()).filter(fits).collect();
    there.sort();
    match there.as_slice() {
        [one] => Ok((*one).clone()),
        [] => whole,
        many => {
            let mut ways: Vec<String> = many.iter().map(|id| crate::chalk::whole_way(board, id)).collect();
            ways.sort();
            ways.dedup();
            if ways.len() == many.len() {
                return Err(format!("several items say \"{}\". Say which: {}", name.trim(), ways.join(", ")));
            }
            // On one level only the ids tell them apart.
            let ids: Vec<&str> = many.iter().map(|i| i.as_str()).collect();
            Err(format!("\"{}\" fits several items ({}), use the id", name.trim(), ids.join(", ")))
        }
    }
}

fn read_place(v: &Value, inside: Option<&Value>, items: &HashMap<String, String>) -> Result<Place, String> {
    let mut place = Place::default();
    let find = |name: &str| find(items, name);
    if let Some(s) = inside {
        place.inside = Some(find(s.as_str().ok_or("`inside` must be the id of a section")?)?);
    }
    const WAYS: &[(&str, Dir)] = &[
        ("to the right of ", Dir::Right), ("right of ", Dir::Right), ("right_of ", Dir::Right), ("after ", Dir::Right),
        ("to the left of ", Dir::Left), ("left of ", Dir::Left), ("left_of ", Dir::Left), ("before ", Dir::Left),
        ("above ", Dir::Above), ("over ", Dir::Above), ("on top of ", Dir::Above),
        ("below ", Dir::Below), ("under ", Dir::Below), ("beneath ", Dir::Below), ("underneath ", Dir::Below),
        ("near ", Dir::Any), ("next to ", Dir::Any), ("beside ", Dir::Any), ("next_to ", Dir::Any),
    ];
    let clauses: Vec<String> = match v {
        Value::Null => vec![],
        Value::String(s) => s.split(',').map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).collect(),
        Value::Object(o) => o
            .iter()
            .filter(|(k, _)| !matches!(k.as_str(), "gap" | "x" | "y"))
            .flat_map(|(k, v)| {
                let key = k.replace("Of", "_of").replace('_', " ").to_lowercase();
                let names: Vec<String> = match v {
                    Value::Array(a) => a.iter().filter_map(Value::as_str).map(str::to_string).collect(),
                    Value::String(s) => vec![s.clone()],
                    _ => vec![],
                };
                if key == "between" { vec![format!("between {}", names.join(" and "))] } else {
                    names.into_iter().enumerate().map(|(i, n)| if i == 0 { format!("{key} {n}") } else { n }).collect()
                }
            })
            .collect(),
        _ => return Err("`place` must be words like \"right of api\"".into()),
    };
    for clause in clauses {
        let low = clause.to_lowercase();
        let after = |start: &str| clause[start.len()..].trim().to_string();
        if low == "outside" {
            place.outside = true;
        } else if let Some((w, dir)) = WAYS.iter().find(|(w, _)| low.starts_with(w)) {
            place.next_to = Some((*dir, find(&after(w))?));
        } else if low.starts_with("inside ") {
            place.inside = Some(find(&after("inside "))?);
        } else if low.starts_with("in ") {
            place.inside = Some(find(&after("in "))?);
        } else if low.starts_with("around ") {
            place.around.push(find(&after("around "))?);
        } else if low.starts_with("between ") {
            let names = after("between ");
            let (a, b) = names.split_once(" and ").ok_or("write \"between a and b\"")?;
            place.between = Some((find(a)?, find(b)?));
        } else if !place.around.is_empty() {
            place.around.push(find(clause.trim_start_matches("and "))?);
        } else {
            return Err(format!(
                "cannot read the place \"{clause}\". Use right of, left of, above, below, inside, around, near or between, then an id"
            ));
        }
    }
    Ok(place)
}


struct New {
    item: Item,
    place: Place,
    spot: Option<(f64, f64)>,
    sized: bool,
    /// A line across the board goes above it.
    rule: bool,
}

pub struct Context<'a> {
    pub agent: &'a str,
    pub person: &'a str,
    pub held: &'a HashSet<String>,
    /// What people did since this agent was last told. It cannot have meant to undo that, so it is asked once.
    pub untold: &'a HashMap<String, Untold>,
    /// The part of the board the person is looking at.
    pub view: Option<Rect>,
    /// Items that were drawn a moment ago by the same hand, while its lines are still coming. They are laid out again.
    pub again: HashSet<String>,
    /// Lay new things out downwards instead of to the right.
    pub down: bool,
    /// Where new things should go, for pasting.
    pub at: Option<(f64, f64)>,
    /// The box the person is in: `view` and `at` are places in it, and new things go there if nobody says otherwise.
    pub level: Level,
    /// The person wants an AI to draw its ideas right away, so its word that something is only one does not count.
    pub firm: bool,
    /// Somebody pressed Tidy. That makes an old board a compact one.
    pub by_person: bool,
    /// Rows of forms this board may follow.
    pub forms: &'a [crate::page::Rows],
}

/// Nobody did anything yet.
pub static NOTHING_UNTOLD: std::sync::LazyLock<HashMap<String, Untold>> = std::sync::LazyLock::new(HashMap::new);
pub static NOTHING_HELD: std::sync::LazyLock<HashSet<String>> = std::sync::LazyLock::new(HashSet::new);

impl Default for Context<'_> {
    fn default() -> Self {
        Context { by_person: false, firm: false, agent: "", person: "the person", held: &NOTHING_HELD, untold: &NOTHING_UNTOLD, view: None, again: HashSet::new(), down: false, at: None, level: None, forms: &[] }
    }
}

impl Context<'_> {
    /// For one level. Where the person looks counts only on the level they are on.
    fn on(&self, level: &Level) -> Context<'_> {
        let there = *level == self.level;
        Context { view: self.view.filter(|_| there), at: self.at.filter(|_| there), again: self.again.clone(), level: None, ..*self }
    }

    /// The board to work on, with what has to stay as people left it.
    fn desk(&self, board: &Board) -> Desk<'_> {
        let with = |fields: &[&str]| self.untold.iter().filter(|(_, u)| u.any_of(fields)).map(|(id, _)| id.clone()).collect();
        Desk { forms: self.forms.to_vec(), ..Desk::new(board, self.held, with(&["x", "y", "start", "end"]), with(&["w", "h"])) }
    }

    /// Why an item, or something in it, stays where it is.
    fn why_fixed(&self, desk: &Desk, id: &str) -> String {
        let unit = desk.unit(id);
        let what = |i: &str| if i == id { "it".into() } else { format!("\"{i}\", which is in it") };
        if let Some(i) = unit.iter().find(|i| self.held.contains(*i)) {
            return format!("{} is holding {}", self.person, what(i));
        }
        let moved = unit.iter().find(|i| desk.kept.contains(*i)).and_then(|i| Some((i, self.untold.get(i)?)));
        moved.map_or("a person moved it".into(), |(i, u)| {
            let did = if i == id { u.did.clone() } else { format!("for \"{i}\", which is in it: {}", u.did) };
            format!("{did} since you last looked")
        })
    }
}

/// The same without any `maybe: true`. Saying that something is no suggestion still counts.
fn without_maybe(v: &Value) -> Value {
    match v {
        Value::Object(m) => Value::Object(m.iter().filter(|(k, v)| *k != "maybe" || !(**v == true || **v == "true")).map(|(k, v)| (k.clone(), without_maybe(v))).collect()),
        Value::Array(a) => Value::Array(a.iter().map(without_maybe).collect()),
        v => v.clone(),
    }
}

pub fn change(board: &Board, input: &Fields, ctx: &Context) -> Result<(Board, Report), Vec<String>> {
    let firm: Fields;
    let input = if ctx.firm {
        firm = input.iter().map(|(k, v)| (k.clone(), without_maybe(v))).collect();
        &firm
    } else {
        input
    };
    let done = work_out(board, input, ctx).map(|(mut after, mut report)| {
        after.suggest_along(board);
        // Something pasted at a place stays there, laid out by itself.
        if let (true, Some(at)) = (after.snug, ctx.at) {
            crate::compact::settle_at(board, &mut after, at);
        } else if after.snug {
            let stay: HashSet<String> = ctx.held.iter().cloned().chain(ctx.untold.iter().filter(|(_, u)| u.any_of(&["x", "y", "start", "end"])).map(|(id, _)| id.clone())).collect();
            crate::compact::settle(board, &mut after, &stay, &report.hints, &ctx.again, &HashSet::new());
            report.pushed.clear();
        }
        (after, report)
    });
    done.map_err(|mut errors| {
        for e in &mut errors {
            let gone = ctx.untold.iter().find(|(id, u)| u.gone && e.contains(&format!("there is no item \"{id}\"")));
            if let Some((_, u)) = gone {
                *e += &format!(". {} since you last looked", u.did);
            }
        }
        errors
    })
}

/// What one call asks for on one level, with every name already found.
#[derive(Default)]
struct Job {
    /// New things: id, how to call it in a message, and its fields.
    add: Vec<(String, String, Fields)>,
    edit: Vec<(String, Fields)>,
    remove: Vec<String>,
    /// Things from another level that come here, with where they should go.
    come: Vec<(Item, Place)>,
}

/// Everything on the board and in this call, by id, with its words and its level.
struct Names {
    words: HashMap<String, String>,
    tree: Tree,
    /// How new things lie on each other, in the order of the call.
    z: HashMap<String, i64>,
    /// Boxes that have the inside of another one, and which.
    same: HashMap<String, String>,
    /// Drawings, where nothing makes room for anything.
    drawings: HashSet<String>,
}
impl Names {
    /// Where the inside of a box really is.
    fn real(&self, id: String) -> String {
        self.same.get(&id).cloned().unwrap_or(id)
    }
    fn find(&self, name: &str) -> Result<String, String> {
        find(&self.words, name)
    }
    /// What stands for an item on a level: itself, or the box there that it is in.
    fn seen(&self, id: &str, level: Option<&str>) -> Result<String, String> {
        self.tree.seen_on(id, level).ok_or_else(|| match self.tree.home(id) {
            Some(b) => format!("\"{id}\" is somewhere else, inside \"{b}\""),
            None => format!("\"{id}\" is somewhere else, on the page"),
        })
    }
    /// The end of an arrow, which is an item or another arrow's mistake.
    fn end(&self, id: &str, level: Option<&str>) -> Result<String, String> {
        if self.tree.has(id) { self.seen(id, level) } else { Ok(id.into()) }
    }
    fn place(&self, fields: &Fields, level: Option<&str>) -> Result<Place, String> {
        let mut p = read_place(fields.get("place").unwrap_or(&Value::Null), fields.get("inside"), &self.words)?;
        // The level itself, said in words.
        p.inside = p.inside.filter(|b| Some(b.as_str()) != level);
        self.lift(p, level)
    }
    fn lift(&self, mut p: Place, level: Option<&str>) -> Result<Place, String> {
        let all = p.next_to.iter_mut().map(|n| &mut n.1).chain(&mut p.around).chain(&mut p.inside).chain(p.between.iter_mut().flat_map(|(a, b)| [a, b]));
        for id in all {
            *id = self.seen(id, level)?;
        }
        Ok(p)
    }
}

fn work_out(board: &Board, input: &Fields, ctx: &Context) -> Result<(Board, Report), Vec<String>> {
    let mut errors: Vec<String> = vec![];
    let mut report = Report::default();
    let mut take = |names: &[&str]| list(input, names).unwrap_or_else(|e| { errors.push(e); vec![] });
    let mut adds = take(&["add", "items", "create"]);
    adds.extend(take(&["arrows", "connect", "edges"]));
    let edits = take(&["edit", "edits", "update", "set"]);
    let removes = take(&["remove", "delete"]);
    if errors.is_empty() && adds.len() + edits.len() + removes.len() == 0 {
        errors.push("nothing to do: give `add`, `arrows`, `edit` or `remove`".into());
    }
    if adds.len() + edits.len() + removes.len() > MOST {
        errors.push(format!("that is more than {MOST} things at once, split it into several calls"));
    }
    if !errors.is_empty() {
        return Err(errors);
    }

    // Names first, so places and arrows may point at anything in the same call.
    let mut names = Names { words: board.items.iter().map(|(k, i)| (k.clone(), i.text.clone())).collect(), tree: board.tree(), z: HashMap::new(), same: board.items.values().filter(|i| i.same.is_some()).map(|i| (i.id.clone(), board.source(&i.id).to_string())).collect(), drawings: board.items.values().filter(|i| i.kind == Kind::Drawing).map(|i| i.id.clone()).collect() };
    let mut raw: Vec<(String, String, Fields)> = vec![];
    let mut used: HashSet<String> = names.words.keys().cloned().collect();
    let top = board.top();
    for (n, v) in adds.iter().enumerate() {
        let fields = match v {
            Value::Object(o) => {
                let who = o.get("id").and_then(Value::as_str).map_or(format!("add {}", n + 1), |i| format!("\"{i}\""));
                tidy_names(o, &mut report.notes, &who)
            }
            Value::String(s) => match read_arrow(s) {
                Some(f) => f,
                None => {
                    errors.push(format!("add {}: \"{s}\" is not an item. Write arrows as \"a -> b: words\"", n + 1));
                    continue;
                }
            },
            _ => {
                errors.push(format!("add {}: must be an object", n + 1));
                continue;
            }
        };
        let text = fields.get("text").and_then(Value::as_str).unwrap_or("").to_string();
        let given = fields.get("id").and_then(|v| v.as_str().map(str::to_string).or(v.as_i64().map(|n| n.to_string())));
        let id = match given {
            Some(id) => {
                if let Err(e) = check_id(&id) {
                    errors.push(format!("add {}: {e}", n + 1));
                    continue;
                }
                if used.contains(&id) && !ctx.again.contains(&id) {
                    errors.push(format!("add {}: the id \"{id}\" is taken. Use edit to change it, or another id", n + 1));
                    continue;
                }
                id
            }
            None => {
                let base = match (fields.get("from").and_then(Value::as_str), fields.get("to").and_then(Value::as_str)) {
                    (Some(a), Some(b)) => format!("{}-{}", slug(a), slug(b)),
                    _ => slug(&text),
                };
                let mut id = base.clone();
                let mut k = 2;
                while used.contains(&id) {
                    id = format!("{base}-{k}");
                    k += 1;
                }
                id
            }
        };
        used.insert(id.clone());
        let who = if text.is_empty() { format!("\"{id}\"") } else { format!("\"{id}\" ({})", short(&text, 24)) };
        // Arrows are not found by their words: "HTTPS" on an arrow must not shadow an item.
        names.words.insert(id.clone(), if fields.contains_key("from") { String::new() } else { text });
        names.z.insert(id.clone(), top + 1 + n as i64);
        if fields.get("kind") == Some(&json!("drawing")) {
            names.drawings.insert(id.clone());
        }
        raw.push((id, who, fields));
    }

    let mut edits: Vec<(String, Fields)> = edits.iter().filter_map(|v| found_edit(board, &names, v, &mut report.notes).map_err(|e| errors.push(e)).ok()).collect();
    for (id, f) in raw.iter_mut().map(|(id, _, f)| (id, f)).chain(edits.iter_mut().map(|(id, f)| (id, f))) {
        match find_shares(board, &names, f) {
            Err(e) => errors.push(format!("\"{id}\": {e}")),
            Ok(()) => match f.get("same") {
                Some(Value::String(with)) => drop(names.same.insert(id.clone(), with.clone())),
                Some(_) => drop(names.same.remove(id.as_str())),
                None => {}
            },
        }
    }
    let removes: Vec<String> = removes.iter().filter_map(|v| found_remove(board, &names, v).map_err(|e| errors.push(e)).ok()).collect();
    let mut after = board.clone();
    // Goes on after a mistake, so that all of them are said at once.
    place_new(board, &mut names, &raw, ctx, &mut errors);
    // What changes its level goes there first, so that new things can be placed by it. If its box is new, it goes last.
    let (edits, moves) = moves(board, &names, edits, &mut errors);
    let (early, late): (Vec<Move>, Vec<Move>) = moves.into_iter().partition(|m| m.to.as_ref().is_none_or(|b| board.items.contains_key(b) && !ctx.again.contains(b)));
    early.into_iter().for_each(|m| errors.extend(go(&mut after, &mut names, m, ctx, &mut report).err().unwrap_or_default()));
    let mut jobs = split(&after, &names, raw, edits, removes, ctx, &mut errors);
    // From the outside in, so a box is there before something goes into it.
    let mut levels: Vec<Level> = jobs.keys().cloned().collect();
    levels.sort_by_cached_key(|l| (l.as_ref().map_or(0, |b| 1 + names.tree.depth(b)), l.clone()));
    for level in levels {
        let job = jobs.remove(&level).unwrap();
        let real = |f: &Fields, end: &str| f.get(end).and_then(Value::as_str).and_then(|n| names.find(n).ok());
        let ends = job.add.iter().filter(|a| is_arrow(&a.2)).map(|(id, _, f)| (id.clone(), [real(f, "from"), real(f, "to")])).collect();
        let flat = after.level(&names.tree, level.as_deref());
        match on_level(&flat, &names, level.as_deref(), job, &ctx.on(&level)) {
            Ok((done, more)) => {
                bring_back(&mut after, &flat, done, &level, ends);
                report.added.extend(more.added);
                report.edited.extend(more.edited);
                report.removed.extend(more.removed);
                report.refused.extend(more.refused);
                report.notes.extend(more.notes);
                report.pushed.extend(more.pushed);
                report.hints.extend(more.hints);
            }
            Err(e) => errors.extend(e),
        }
    }
    if errors.is_empty() {
        late.into_iter().for_each(|m| errors.extend(go(&mut after, &mut names, m, ctx, &mut report).err().unwrap_or_default()));
    }
    // Now that everything is where it goes: nothing may be inside itself, and nothing has two insides.
    let wrong: Vec<String> = after.items.values().filter_map(|i| Some((i, after.no_share(&i.id, i.same.as_deref()?)?))).map(|(i, why)| {
        let name = |id: &str| after.get(id).map_or(id.into(), |i| short(crate::chalk::called(i), 60));
        format!("\"{}\" cannot have the same inside as \"{}\": {why}", name(&i.id), name(i.same.as_deref().unwrap()))
    }).collect();
    errors.extend(wrong);
    if !errors.is_empty() {
        let mut said = HashSet::new();
        errors.retain(|e| said.insert(e.clone()));
        return Err(errors);
    }
    let new: HashSet<&String> = report.added.iter().collect();
    report.pushed.retain(|p| !new.contains(p));
    Ok((after, report))
}

/// `same` names a box, which may be new in this call, and what is meant is the one that really has the inside.
fn find_shares(board: &Board, names: &Names, f: &mut Fields) -> Result<(), String> {
    let Some(name) = f.get("same").and_then(Value::as_str) else { return Ok(()) };
    let id = names.find(name).map_err(|e| format!("`same`: {e}"))?;
    f.insert("same".into(), json!(board.source(&id)));
    Ok(())
}

fn is_arrow(f: &Fields) -> bool {
    f.get("kind") == Some(&json!("arrow")) || !f.contains_key("kind") && (f.contains_key("from") || f.contains_key("to"))
}

/// Puts what was worked out on one level back into the board. Arrows keep their real ends: on the level they may only
/// have been drawn to the box around one.
fn bring_back(board: &mut Board, before: &Board, after: Board, level: &Level, mut ends: HashMap<String, [Option<String>; 2]>) {
    for id in before.items.keys().filter(|id| !after.items.contains_key(*id)) {
        board.hand_over(id);
        remove(board, id);
    }
    for (id, mut item) in after.items {
        match (before.get(&id), board.items.get_mut(&id)) {
            (Some(old), Some(real)) => {
                for (field, v) in old.difference(&item).1 {
                    let _ = real.set(&field, &v);
                }
            }
            _ => {
                if let Some([from, to]) = ends.remove(&id) {
                    (item.from, item.to) = (from, to);
                }
                item.inside = level.clone().filter(|_| item.from.is_none() || item.to.is_none());
                board.items.insert(id, item);
            }
        }
    }
}

fn found_edit(board: &Board, names: &Names, v: &Value, notes: &mut Vec<String>) -> Result<(String, Fields), String> {
    let o = v.as_object().ok_or("edit: each entry must be an object with an `id`")?;
    let mut fields = tidy_names(o, notes, "edit");
    let id = fields.get("id").and_then(Value::as_str).ok_or("edit: each entry needs an `id`")?;
    let id = names.find(id).map_err(|e| format!("edit: {e}"))?;
    if !board.items.contains_key(&id) {
        return Err(format!("edit \"{id}\": it is not on the board yet or is removed in this call"));
    }
    fields.shift_remove("id");
    Ok((id, fields))
}
fn found_remove(board: &Board, names: &Names, v: &Value) -> Result<String, String> {
    let id = v.as_str().or(v.get("id").and_then(Value::as_str)).ok_or("remove: must be a list of ids")?;
    let id = names.find(id).map_err(|e| format!("remove: {e}"))?;
    if board.items.contains_key(&id) { Ok(id) } else { Err(format!("remove: \"{id}\" is being added in this same call")) }
}

/// Says of every new thing on which level it is.
fn place_new(board: &Board, names: &mut Names, raw: &[(String, String, Fields)], ctx: &Context, errors: &mut Vec<String>) {
    let new: HashMap<&str, &Fields> = raw.iter().filter(|(_, _, f)| !is_arrow(f)).map(|(id, _, f)| (id.as_str(), f)).collect();
    // The level somebody named, or the section something is in, which has a level too.
    let mut homes: HashMap<&str, Result<Level, String>> = HashMap::new();
    for (id, who, f) in raw.iter().filter(|(_, _, f)| !is_arrow(f)) {
        let home = match f.get("level") {
            Some(Value::String(b)) => names.find(b).map(|b| Some(names.real(b))).map_err(|e| format!("{who}: {e}")),
            Some(_) => Ok(None),
            None => read_place(f.get("place").unwrap_or(&Value::Null), f.get("inside"), &names.words).map(|p| p.inside.map(|b| names.real(b))).map_err(|e| format!("{who}: {e}")),
        };
        homes.insert(id, home);
    }
    let kind = |id: &str| match new.get(id) {
        Some(f) => f.get("kind").and_then(Value::as_str).and_then(|k| Kind::read(&k.to_lowercase())).unwrap_or(Kind::Box),
        None => board.get(id).map_or(Kind::Section, |i| i.kind),
    };
    for (id, who, _) in raw.iter().filter(|(_, _, f)| !is_arrow(f)) {
        let mut at = id.as_str();
        let mut steps = 0;
        // Out of the sections, to the first box.
        let level = loop {
            steps += 1;
            match homes.get(at) {
                Some(Err(e)) => break Err(e.clone()),
                _ if steps > homes.len() + 1 => break Err(format!("{who}: it cannot be placed next to or inside itself")),
                Some(Ok(None)) if new[at].contains_key("level") => break Ok(None),
                Some(Ok(None)) => break Ok(ctx.level.clone()),
                Some(Ok(Some(b))) if kind(b) != Kind::Section => break Ok(Some(b.clone())),
                Some(Ok(Some(s))) => at = s,
                None => break Ok(names.tree.home(at).map(str::to_string)),
            }
        };
        match level {
            Ok(Some(b)) if !can_hold(kind(&b)) || board.is_piece(&b) => errors.push(format!("{who}: \"{b}\" cannot have anything inside")),
            Ok(level) => names.tree.put(id, level),
            Err(e) => {
                errors.push(e);
                names.tree.put(id, None);
            }
        }
    }
    // Two new boxes, each in the other.
    let round: Vec<String> = new.keys().filter(|id| names.tree.is_within(id, id)).map(|id| format!("\"{id}\" cannot be inside itself")).collect();
    errors.extend(round);
}

/// Something that goes to another level.
struct Move {
    id: String,
    to: Level,
    place: Place,
}

/// Takes out of the edits what changes a level.
fn moves(
    board: &Board, names: &Names, edits: Vec<(String, Fields)>, errors: &mut Vec<String>,
) -> (Vec<(String, Fields)>, Vec<Move>) {
    let mut stay = vec![];
    let mut out = vec![];
    for (id, mut f) in edits {
        let said = match f.shift_remove("level") {
            Some(Value::String(b)) => Some(names.find(&b).map(|b| Some(names.real(b)))),
            Some(_) => Some(Ok(None)),
            None => None,
        };
        let place = read_place(f.get("place").unwrap_or(&Value::Null), f.get("inside"), &names.words);
        let (mut place, said) = match (place, said.transpose()) {
            (Ok(p), Ok(s)) => (p, s),
            (Err(e), _) | (_, Err(e)) => {
                errors.push(format!("edit \"{id}\": {e}"));
                continue;
            }
        };
        place.inside = place.inside.map(|b| names.real(b));
        let now = names.tree.home(&id).map(str::to_string);
        let section = |s: &String| board.get(s).is_some_and(|i| i.kind == Kind::Section);
        let to = said.or(match &place.inside {
            Some(s) if section(s) => Some(names.tree.home(s).map(str::to_string)),
            Some(b) if names.tree.has(b) => Some(Some(b.clone())),
            _ => None,
        });
        let Some(to) = to.filter(|_| names.tree.has(&id)) else {
            stay.push((id, f));
            continue;
        };
        if place.inside == to {
            // Being on the level is all of it.
            place.inside = None;
        } else if to == now {
            stay.push((id, f));
            continue;
        }
        f.shift_remove("inside");
        f.shift_remove("place");
        if to != now {
            ["x", "y"].iter().for_each(|k| drop(f.shift_remove(*k)));
            out.push(Move { id: id.clone(), to, place });
        }
        if !f.is_empty() {
            stay.push((id, f));
        }
    }
    (stay, out)
}

/// Takes something to another level, with what is in it if it is a section.
fn go(board: &mut Board, names: &mut Names, m: Move, ctx: &Context, report: &mut Report) -> Result<(), Vec<String>> {
    let Some(item) = board.get(&m.id).cloned() else { return Ok(()) };
    if let Some(why) = may_go(board, names, &m.id, &m.to, ctx).map_err(|e| vec![format!("edit \"{}\": {e}", m.id)])? {
        report.refused.push(why);
        return Ok(());
    }
    let with = board.contents(&m.id);
    for i in [&m.id].into_iter().chain(&with) {
        if board.items[i].is_solid() {
            names.tree.put(i, m.to.clone());
        }
        if let Some(i) = board.items.get_mut(i) {
            i.inside = m.to.clone();
        }
    }
    let mut flat = board.level(&names.tree, m.to.as_deref());
    [&m.id].into_iter().chain(&with).for_each(|i| drop(flat.items.remove(i)));
    let was = item.rect();
    let job = Job { come: vec![(Item { inside: None, ..item }, m.place)], ..Default::default() };
    let (done, more) = on_level(&flat, names, m.to.as_deref(), job, &ctx.on(&m.to))?;
    bring_back(board, &flat, done, &m.to, HashMap::new());
    let now = board.items[&m.id].rect();
    with.iter().for_each(|i| board.shift(i, now.x - was.x, now.y - was.y));
    report.pushed.extend(more.pushed);
    report.edited.push(m.id);
    Ok(())
}

/// Sorts a call by the levels it is about.
fn split(
    board: &Board, names: &Names, raw: Vec<(String, String, Fields)>, edits: Vec<(String, Fields)>, removes: Vec<String>, ctx: &Context,
    errors: &mut Vec<String>,
) -> HashMap<Level, Job> {
    let mut jobs: HashMap<Level, Job> = HashMap::new();
    for (id, f) in edits {
        jobs.entry(board.home(&names.tree, &id)).or_default().edit.push((id, f));
    }
    for id in removes {
        jobs.entry(board.home(&names.tree, &id)).or_default().remove.push(id);
    }
    for (id, who, mut f) in raw {
        let level = if is_arrow(&f) {
            let end = |k: &str| f.get(k).and_then(Value::as_str).and_then(|n| names.find(n).ok()).filter(|i| names.tree.has(i));
            match (end("from"), end("to")) {
                (Some(a), Some(b)) => {
                    if a != b && (names.tree.is_within(&a, &b) || names.tree.is_within(&b, &a)) {
                        let (inner, outer) = if names.tree.is_within(&a, &b) { (a, b) } else { (b, a) };
                        errors.push(format!("{who}: \"{inner}\" is inside \"{outer}\" already, that needs no arrow"));
                        continue;
                    }
                    names.tree.meet(&a, &b)
                }
                // The arrow says itself what is wrong with its ends.
                (a, b) => a.or(b).map_or(ctx.level.clone(), |i| names.tree.home(&i).map(str::to_string)),
            }
        } else {
            let level = names.tree.home(&id).map(str::to_string);
            // On the level, `inside` can only mean a section there.
            if level.is_some() && f.get("inside").and_then(Value::as_str).and_then(|n| names.find(n).ok()).map(|b| names.real(b)) == level {
                f.shift_remove("inside");
            }
            level
        };
        f.shift_remove("level");
        jobs.entry(level).or_default().add.push((id, who, f));
    }
    jobs
}

/// Whether something can go to another level. `Ok(Some)` is a refusal, because a person comes first.
fn may_go(board: &Board, names: &Names, id: &str, to: &Level, ctx: &Context) -> Result<Option<String>, String> {
    if let Some(b) = to {
        if b == id || names.tree.is_within(b, id) {
            return Err("it cannot be inside itself".into());
        }
        if board.get(b).is_some_and(|b| !can_hold(b.kind)) || board.is_piece(b) {
            return Err(format!("\"{b}\" cannot have anything inside"));
        }
    }
    let with: Vec<String> = [id.to_string()].into_iter().chain(board.contents(id)).collect();
    if with.iter().any(|i| ctx.held.contains(i)) {
        return Ok(Some(format!("\"{id}\" stayed where it is: {} is holding it.", ctx.person)));
    }
    let moved = with.iter().filter_map(|i| ctx.untold.get(i)).find(|u| u.any_of(&["x", "y", "inside"]));
    Ok(moved.map(|u| format!("\"{id}\" stayed where it is: {} since you last looked. {AGAIN}", u.did)))
}

/// Works out one level, which is a flat board.
fn on_level(board: &Board, names: &Names, level: Option<&str>, job: Job, ctx: &Context) -> Result<(Board, Report), Vec<String>> {
    let mut errors: Vec<String> = vec![];
    let mut report = Report::default();
    let mut desk = ctx.desk(board);
    for id in &ctx.again {
        desk.board.items.remove(id);
        desk.parent.remove(id);
    }
    let mut fresh: Vec<New> = vec![];
    let mut arrows: Vec<Item> = vec![];
    for (id, who, fields) in job.add {
        match new_item(&id, &fields, names, level) {
            Ok(mut new) => {
                new.item.z = fields.get("z").and_then(Value::as_i64).filter(|_| board.snug || names.drawings.contains(level.unwrap_or(""))).unwrap_or_else(|| board.get(&id).filter(|_| ctx.again.contains(&id)).map_or(names.z[&id], |i| i.z));
                new.item.by = ctx.agent.into();
                if new.item.kind == Kind::Arrow { arrows.push(new.item) } else { fresh.push(new) }
            }
            Err(e) => errors.push(format!("{who}: {e}")),
        }
    }

    for (item, place) in job.come {
        match names.lift(place, level) {
            Ok(place) => fresh.push(New { item, place, spot: None, sized: true, rule: false }),
            Err(e) => errors.push(e),
        }
    }

    let before = (desk.board.items.len() <= crate::page::MANY).then(|| desk.clone());

    // Removing, before adding, so freed room can be used.
    for id in job.remove {
        if ctx.held.contains(&id) {
            report.refused.push(format!("\"{id}\" was not removed: {} is holding it right now.", ctx.person));
            continue;
        }
        // The item itself, or an arrow a person has drawn to it, which would go with it.
        let arrows = board.arrows().filter(|a| a.from.as_ref() == Some(&id) || a.to.as_ref() == Some(&id)).map(|a| &a.id);
        if let Some((i, u)) = [&id].into_iter().chain(arrows).find_map(|i| Some((i, ctx.untold.get(i)?))) {
            let about = if *i == id { u.did.clone() } else { format!("for the arrow \"{i}\" on it: {}", u.did) };
            report.refused.push(format!("\"{id}\" was not removed: {about} since you last looked. {AGAIN}"));
            continue;
        }
        remove(&mut desk.board, &id);
        desk.parent.retain(|c, p| *c != id && *p != id);
        report.removed.push(id);
    }
    for a in &arrows {
        for end in [&a.from, &a.to].into_iter().flatten() {
            if report.removed.contains(end) {
                errors.push(format!("\"{}\": it points at \"{end}\", which this call removes", a.id));
            }
        }
    }

    let moves = job.edit.iter().any(|(_, f)| ["place", "x", "y"].iter().any(|k| f.contains_key(*k)));
    for (id, fields) in job.edit {
        if !desk.board.items.contains_key(&id) {
            errors.push(format!("edit \"{id}\": it is not on the board yet or is removed in this call"));
            continue;
        }
        if let Err(e) = edit(&mut desk, &id, fields, names, level, ctx, &mut report) {
            errors.push(format!("edit \"{id}\": {e}"));
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }

    // In a drawing everything lies where it says, on whatever is there.
    if names.drawings.contains(level.unwrap_or("")) {
        report.added = fresh.iter().map(|n| n.item.id.clone()).chain(arrows.iter().map(|a| a.id.clone())).collect();
        for i in fresh.into_iter().map(|n| Item { exact: true, ..n.item }).chain(arrows) {
            desk.board.items.insert(i.id.clone(), i);
        }
        return Ok((desk.board, report));
    }
    // Somebody who says where a thing goes gets it there, and then the page is not made anew.
    let part = |i: &Item| matches!(i.kind, Kind::Section | Kind::Table);
    let placed = |n: &New| n.spot.is_some() || !n.place.around.is_empty() || n.place.between.is_some() || n.place.next_to.as_ref().is_some_and(|x| {
        n.place.inside.is_some() || !part(&n.item) || !fresh.iter().map(|f| &f.item).chain(desk.board.get(&x.1)).any(|i| i.id == x.1 && part(i))
    });
    let page = before.as_ref().filter(|b| !ctx.agent.is_empty() && !b.board.snug && !moves && !fresh.iter().any(placed) && is_page(b)).cloned();
    // What something has left gets smaller, unless a person has made it as large as it is.
    let left: Vec<String> = report.removed.iter().filter_map(|i| Some(board.parent(i)?.id.clone())).filter(|s| desk.board.get(s).is_some() && !desk.is_fixed(s)).collect();
    for s in left {
        // If it was as the program lays things out, the others close up.
        let plain: HashSet<String> = desk.parent.keys().cloned().collect();
        let ours = before.as_ref().is_some_and(|b| {
            let mut again = b.clone();
            follow_arrows(&mut again, &s, &b.parent.keys().cloned().collect(), true);
            b.unit(&s).iter().all(|i| again.board.items[i].rect() == b.board.items[i].rect())
        });
        if ours { follow_arrows(&mut desk, &s, &plain, true) } else { desk.shrink_wrap(&s) }
    }
    // Where somebody said the place itself, it stays there.
    let said: Vec<String> = fresh.iter().filter(|n| n.spot.is_some() && ctx.at.is_none() && n.item.is_solid()).map(|n| n.item.id.clone()).collect();
    report.hints = fresh.iter().filter_map(|n| { let (way, other) = n.place.next_to.clone()?; Some((n.item.id.clone(), way, other)) }).collect();
    put(&mut desk, fresh, arrows, &mut report, ctx);
    if desk.board.snug {
        said.iter().for_each(|id| if let Some(i) = desk.board.items.get_mut(id) { i.by_hand = true });
    }
    // A page that nobody has touched stays one, and keeps its corner.
    if let Some(before) = page {
        as_page(&mut desk);
        let corner = |d: &Desk| Rect::around(&tops(d).iter().map(|i| d.rect(i)).collect::<Vec<_>>()).map_or((0.0, 0.0), |r| (r.x, r.y));
        let (was, is) = (corner(&before), corner(&desk));
        tops(&desk).iter().for_each(|i| { let r = desk.rect(i); desk.move_unit(i, r.x + was.0 - is.0, r.y + was.1 - is.1); });
        desk.pushed.clear();
    }
    let new: HashSet<&String> = report.added.iter().collect();
    report.pushed = desk.pushed.iter().filter(|p| !new.contains(p)).cloned().collect();
    Ok((desk.board, report))
}

/// Takes an item off the board, with what is in it and the arrows that hang on any of it. Returns all of it in an order in
/// which it can go: arrows first, and a box after what is in it.
/// If other boxes share its inside, that stays: see `Board::hand_over`, which has to be asked first.
pub fn remove(board: &mut Board, id: &str) -> Vec<Item> {
    let mut all = vec![id.to_string()];
    all.extend(board.deep(id));
    let gone: HashSet<&String> = all.iter().collect();
    let hangs = |i: &Item| !gone.contains(&i.id) && [&i.from, &i.to].into_iter().flatten().any(|e| gone.contains(e));
    let arrows: Vec<String> = board.arrows().filter(|a| hangs(a)).map(|a| a.id.clone()).collect();
    arrows.iter().chain(all.iter().rev()).filter_map(|i| board.items.remove(i)).collect()
}

/// The start of an id, for ids made from two others.
pub fn shorter(id: &str) -> String {
    id.chars().take(24).collect::<String>().trim_end_matches('-').into()
}

pub fn slug(text: &str) -> String {
    let mut out = String::new();
    for c in text.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
        if out.len() >= 22 {
            break;
        }
    }
    let out = out.trim_matches('-');
    match out {
        "" => "item".into(),
        // What the colours mean has this one.
        crate::chalk::LEGEND => "a-legend".into(),
        _ => out.into(),
    }
}

pub fn short(text: &str, most: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= most { flat } else { flat.chars().take(most).collect::<String>().trim_end().to_string() + "..." }
}

fn new_item(id: &str, fields: &Fields, names: &Names, level: Option<&str>) -> Result<New, String> {
    let has = |f: &str| fields.contains_key(f);
    let mut probe = Item::new(id, Kind::Box);
    if let Some(m) = fields.get("meaning") {
        probe.set("meaning", m)?;
    }
    let kind = match fields.get("kind") {
        Some(k) => {
            probe.set("kind", k)?;
            probe.kind
        }
        None if has("from") || has("to") => Kind::Arrow,
        None if has("points") => Kind::Pen,
        None if matches!(probe.meaning, Some(Meaning::Idea | Meaning::Pain | Meaning::Question)) => Kind::Note,
        None => Kind::Box,
    };
    let mut item = Item::new(id, kind);
    // How small it may be depends on this one.
    item.exact = fields.get("exact") == Some(&json!(true));
    let mut wrong = vec![];
    for (field, v) in fields {
        if matches!(field.as_str(), "id" | "kind" | "place" | "inside" | "level" | "from" | "to" | "rule") {
            continue;
        }
        if let Err(e) = item.set(field, v) {
            wrong.push(e);
        }
    }
    if !wrong.is_empty() {
        return Err(wrong.join("; "));
    }
    if kind == Kind::Legend {
        return Ok(New { item, place: Place::default(), spot: Some((0.0, 0.0)), sized: true, rule: false });
    }
    if kind == Kind::Arrow {
        for (field, point) in [("from", item.start), ("to", item.end)] {
            match fields.get(field) {
                Some(v) => {
                    let id = names.find(v.as_str().ok_or(format!("`{field}` must be an id"))?).and_then(|i| names.end(&i, level)).map_err(|e| format!("`{field}`: {e}"))?;
                    item.set(field, &json!(id))?;
                }
                None if point.is_none() => return Err(format!("an arrow needs `{field}`")),
                None => {}
            }
        }
        if item.from.is_some() && item.from == item.to {
            return Err("an arrow needs two different items".into());
        }
        return Ok(New { item, place: Place::default(), spot: None, sized: true, rule: false });
    }
    if matches!(kind, Kind::Box | Kind::Note | Kind::Text | Kind::Table) && !has("text") && !item.is_plain() {
        return Err("needs `text`, the words to show".into());
    }
    if kind == Kind::Pen {
        if !item.path.is_empty() {
            let spot = Some((item.x, item.y));
            return Ok(New { item, place: Place::default(), spot, sized: true, rule: false });
        }
        if item.points.len() < 4 {
            return Err("a pen stroke needs `points`: [x1, y1, x2, y2, ...]".into());
        }
        settle_pen(&mut item);
        let spot = Some((item.x, item.y));
        return Ok(New { item, place: Place::default(), spot, sized: true, rule: false });
    }
    let sized = has("w") || has("h");
    with_goal(&mut item);
    if kind == Kind::Section {
        if !has("w") {
            item.w = 240.0;
        }
        if !has("h") {
            item.h = 90.0;
        }
    } else if item.exact && has("w") && has("h") || kind == Kind::Drawing {
        // As large as it says, whatever its words need.
    } else if item.is_literal() {
        crate::free::refit(&mut item);
    } else {
        let h = item.h;
        fit(&mut item, has("w"));
        if has("h") {
            item.h = if crate::chart::is(&item) { h.max(crate::plot::least(&item).1) } else { item.h.min(height_for(&item)).max(h) };
        }
    }
    let place = names.place(fields, level)?;
    for near in place.next_to.iter().map(|n| &n.1).chain(&place.around).chain(&place.inside) {
        if near == id {
            return Err("it cannot be placed next to or inside itself".into());
        }
    }
    let spot = (has("x") || has("y")).then_some((item.x, item.y));
    Ok(New { item, place, spot, sized, rule: fields.get("rule") == Some(&json!(true)) })
}

/// A goal only means something in a chart.
fn with_goal(item: &mut Item) {
    if item.kind == Kind::Table && !item.goal.is_empty() && !crate::chart::is_style(item.style) {
        item.style = crate::model::Style::Chart;
    }
}

/// Pen points are kept relative to the stroke's own top left corner.
fn settle_pen(item: &mut Item) {
    let at = |k: usize| item.points.iter().skip(k).step_by(2).copied();
    let (x, y) = (at(0).fold(f64::INFINITY, f64::min), at(1).fold(f64::INFINITY, f64::min));
    let (r, b) = (at(0).fold(f64::NEG_INFINITY, f64::max), at(1).fold(f64::NEG_INFINITY, f64::max));
    item.points = item.points.iter().enumerate().map(|(i, p)| p - if i % 2 == 0 { x } else { y }).collect();
    (item.x, item.y, item.w, item.h) = (item.x + x, item.y + y, (r - x).max(1.0), (b - y).max(1.0));
}

fn edit(
    desk: &mut Desk, id: &str, mut fields: Fields, names: &Names, level: Option<&str>, ctx: &Context, report: &mut Report,
) -> Result<(), String> {
    if fields.is_empty() {
        return Err("nothing to change".into());
    }
    let place = names.place(&fields, level)?;
    let had_place = place != Place::default();
    fields.shift_remove("place");
    fields.shift_remove("inside");
    if desk.held.contains(id) {
        let mine: Vec<&str> = PLACE.iter().chain(WORDS).filter(|f| fields.contains_key(**f)).copied().collect();
        if !mine.is_empty() || had_place {
            let what = if had_place { [&["place"][..], &mine].concat() } else { mine.clone() }.join(", ");
            report.refused.push(format!(
                "\"{id}\": {} is moving or writing in it right now, so {what} was left alone. The person's version stays.",
                ctx.person
            ));
            mine.iter().for_each(|f| {
                fields.shift_remove(*f);
            });
            if fields.is_empty() {
                return Ok(());
            }
        }
    }
    let before = desk.board.get(id).unwrap().clone();
    let mut had_place = had_place;
    if let Some(u) = ctx.untold.get(id) {
        // Whole groups: a new x with an old y would be a place nobody chose.
        let mut left = vec![];
        for group in [&["x", "y"][..], &["w", "h"], &["from", "to", "start", "end"], &["points"], WORDS] {
            let sent: Vec<&str> = group.iter().filter(|f| fields.contains_key(**f)).copied().collect();
            let placed = group[0] == "x" && had_place;
            if !u.any_of(group) || (sent.is_empty() && !placed) {
                continue;
            }
            // The same as what is there is no quarrel.
            let mut wish = before.clone();
            let same = !placed && sent.iter().all(|f| wish.set(f, &fields[*f]).is_ok()) && wish == before;
            if placed {
                had_place = false;
                left.push("place");
            }
            for f in sent {
                fields.shift_remove(f);
                if !same {
                    left.push(f);
                }
            }
        }
        if !left.is_empty() {
            report.refused.push(format!("\"{id}\": {} since you last looked, so {} was left alone. {AGAIN}", u.did, left.join(", ")));
        }
        if fields.is_empty() && !had_place {
            return Ok(());
        }
    }
    let mut item = before.clone();
    for (field, v) in &fields {
        match field.as_str() {
            "from" | "to" => item.set(field, &json!(names.end(&names.find(v.as_str().unwrap_or(""))?, level)?))?,
            _ => item.set(field, v)?,
        }
    }
    if item.kind == Kind::Arrow {
        for field in ["from", "to"] {
            // Ends may point at items this same call is adding, so only check the obvious mistake here.
            if fields.contains_key(field) && item.get("from") == item.get("to") {
                return Err("an arrow needs two different items".into());
            }
        }
    }
    if item.exact && item.kind != Kind::Section {
        if !fields.contains_key("w") && ["text", "letters", "font", "align"].iter().any(|f| fields.contains_key(*f)) && !desk.held.contains(id) {
            crate::free::refit(&mut item);
        }
        desk.board.items.insert(id.into(), item);
        report.edited.push(id.into());
        return Ok(());
    }
    let resized = fields.contains_key("w") || fields.contains_key("h");
    let retyped = ["text", "size", "shape", "kind", "font", "facts", "letters"].iter().any(|f| fields.contains_key(*f));
    let shown = fields.contains_key("style") || fields.contains_key("goal");
    if fields.contains_key("goal") {
        with_goal(&mut item);
    }
    if item.kind == Kind::Table && (retyped || shown) && !desk.held.contains(id) {
        let was = crate::chart::is(&before);
        if crate::chart::is(&item) {
            if !resized {
                crate::plot::refit(&before, &mut item);
            }
        } else {
            if was {
                item.cols.clear();
            }
            fit(&mut item, resized);
        }
    }
    if item.is_solid() && retyped && matches!(item.kind, Kind::Box | Kind::Note | Kind::Text) && !desk.held.contains(id) {
        if item.kind == Kind::Text && !resized {
            fit(&mut item, ctx.untold.get(id).is_some_and(|u| u.any_of(&["w"])));
        } else {
            item.h = item.h.max(height_for(&item));
        }
    }
    let moved = (item.x, item.y);
    (item.x, item.y) = (before.x, before.y);
    let grew = (item.w, item.h) != (before.w, before.h);
    desk.board.items.insert(id.into(), item);
    if desk.held.contains(id) {
        report.edited.push(id.into());
        return Ok(());
    }
    let place_wanted = if had_place { spot_for(desk, id, &place, 0.0, None) } else { None };
    let to = place_wanted.unwrap_or(moved);
    let mut moved = true;
    if to != (before.x, before.y) {
        moved = desk.move_as_said(id, to.0, to.1);
        if moved {
            let r = desk.rect(id);
            let home = match &place.inside {
                Some(s) => Some(s.clone()),
                None => desk.board.section_at(&r, desk.board.get(id)).map(|s| s.id.clone()),
            };
            match home {
                Some(s) if s != id => desk.parent.insert(id.into(), s),
                _ => desk.parent.remove(id),
            };
        } else {
            report.refused.push(format!("\"{id}\" was not moved: {}. {AGAIN}", ctx.why_fixed(desk, id)));
        }
    }
    if grew || (had_place && moved) {
        desk.settle(id);
    }
    report.edited.push(id.into());
    Ok(())
}

/// Turns a relative place into numbers. `None` when what it refers to has no spot yet.
/// `line_up` is a pair of items, the first beside the new one and the second in it, that an arrow joins.
fn spot_for(desk: &mut Desk, id: &str, place: &Place, label: f64, line_up: Option<(String, String)>) -> Option<(f64, f64)> {
    let (w, h) = (desk.rect(id).w, desk.rect(id).h);
    let skip: HashSet<String> = desk.unit(id).into_iter().collect();
    if !place.around.is_empty() {
        let rects: Vec<Rect> = place.around.iter().map(|i| desk.rect(i)).collect();
        let r = Rect::around(&rects)?;
        return Some((r.x - PAD, r.y - PAD));
    }
    let near = |other: &str| desk.parent.get(other).cloned();
    if let Some((dir, other)) = &place.next_to {
        let o = desk.rect(other);
        let level = place.inside.clone().or_else(|| near(other));
        // Room for the arrow between the two, or for none.
        let arrow = line_up.is_some() || label > 0.0;
        let (gx, gy) = if arrow { (96f64.max(up(label + 34.0, 24.0)), 72.0) } else if desk.board.get(id).is_some_and(|i| i.kind == Kind::Section) { (72.0, 48.0) } else { (24.0, 24.0) };
        // Middle to middle, or so that the arrow between the two runs straight.
        let (mut x, mut y) = (o.cx() - w / 2.0, o.cy() - h / 2.0);
        if let Some((beside, within)) = &line_up {
            let (a, b, me) = (desk.bare(beside), desk.bare(within), desk.rect(id));
            (x, y) = (a.cx() - (b.cx() - me.x), a.cy() - (b.cy() - me.y));
        } else if desk.board.get(other).is_some_and(|o| o.kind == Kind::Text) {
            // Words start at the left, and so does what stands under them.
            x = o.x;
        }
        let part = |i: &Item| i.kind == Kind::Section || i.kind == Kind::Table && !crate::chalk::called(i).is_empty();
        if desk.board.get(id).is_some_and(|i| i.kind == Kind::Section || part(i) && line_up.is_none()) && desk.board.get(other).is_some_and(|o| matches!(o.kind, Kind::Section | Kind::Table)) {
            // Sections and charts begin where the one over them begins, and those beside each other at the same height.
            if matches!(dir, Dir::Below | Dir::Above) { x = o.x } else { y = o.y }
        }
        let want = match dir {
            Dir::Right => (o.right() + gx, y),
            Dir::Left => (o.x - gx - w, y),
            Dir::Above => (x, o.y - gy - h),
            Dir::Below => (x, o.bottom() + gy),
            Dir::Any => (x, o.bottom() + 36.0),
        };
        return Some(whole(desk.free_spot(w, h, want, *dir, level.as_deref(), &skip)));
    }
    if let Some((a, b)) = &place.between {
        let (a_, b_) = (desk.rect(a), desk.rect(b));
        let want = ((a_.cx() + b_.cx() - w) / 2.0, (a_.cy() + b_.cy() - h) / 2.0);
        let level = place.inside.clone().or_else(|| near(a).filter(|p| near(b).as_ref() == Some(p)));
        return Some(whole(desk.free_spot(w, h, want, Dir::Any, level.as_deref(), &skip)));
    }
    place.inside.as_ref().map(|s| whole(desk.spot_inside(s, w, h, &skip)))
}

fn whole(p: (f64, f64)) -> (f64, f64) {
    (p.0.round(), p.1.round())
}
/// The nearest place on the grid of the board.
fn round(p: (f64, f64)) -> (f64, f64) {
    ((p.0 / 12.0).round() * 12.0, (p.1 / 12.0).round() * 12.0)
}

/// Boxes that come together are equally large, as somebody would draw them. In a section that is there they are as large as their neighbours.
fn even(desk: &Desk, fresh: &mut [New], arrows: &[Item]) {
    let usual = |i: &Item| i.kind == Kind::Box && matches!(i.shape, Shape::Rounded | Shape::Rectangle | Shape::Pill) && i.size == Size::M;
    let home = |n: &New| n.place.inside.clone().or_else(|| n.place.next_to.as_ref().and_then(|x| desk.parent.get(&x.1).cloned()));
    // Sections with flows in them stand over each other, so their boxes are of one size on the whole board.
    let inside: HashMap<String, String> = fresh.iter().filter_map(|n| Some((n.item.id.clone(), n.place.inside.clone()?))).collect();
    let within = |e: &Option<String>| e.as_ref().and_then(|e| inside.get(e));
    let flows: HashSet<String> = arrows.iter().filter(|a| within(&a.from).is_some() && within(&a.to).is_some()).flat_map(|a| [within(&a.from), within(&a.to)]).flatten().cloned().collect();
    const FLOWS: &str = "\u{1}";
    let level = |n: &New| home(n).map(|h| if flows.contains(&h) { FLOWS.to_string() } else { h });
    let mut groups: Vec<(Option<String>, Vec<usize>)> = vec![];
    for (k, n) in fresh.iter().enumerate().filter(|(_, n)| usual(&n.item) && !n.sized) {
        let l = level(n);
        match groups.iter_mut().find(|g| g.0 == l) {
            Some(g) => g.1.push(k),
            None => groups.push((l, vec![k])),
        }
    }
    for (level, members) in groups {
        let there = level.iter().flat_map(|s| desk.board.solids().filter(move |i| usual(i) && desk.parent.get(&i.id) == Some(s))).map(|i| (i.w, i.h));
        let (mut wide, mut high) = there.filter(|s| s.0 <= 250.0).fold((0.0f64, 0.0f64), |a, b| (a.0.max(b.0), a.1.max(b.1)));
        wide = members.iter().map(|k| fresh[*k].item.w).fold(wide, f64::max);
        for k in &members {
            let i = &mut fresh[*k].item;
            i.w = wide;
            fit(i, true);
        }
        high = members.iter().map(|k| fresh[*k].item.h).fold(high, f64::max);
        // One with much to say does not make all others tall.
        members.iter().for_each(|k| if high <= 80.0 { fresh[*k].item.h = high });
    }
}

/// Finds a place for every new item and puts it there.
/// A new section around things that say where they are is as large as it takes to hold them, if nobody gave it a size.
fn hold_them(fresh: &mut [New]) {
    let sections: Vec<String> = fresh.iter().filter(|n| n.item.kind == Kind::Section && !n.sized).map(|n| n.item.id.clone()).collect();
    // Those further in come later in the text, and their size counts for the ones around them.
    for s in sections.iter().rev() {
        let inside: Vec<Rect> = fresh.iter().filter(|n| n.place.inside.as_ref() == Some(s)).filter_map(|n| n.spot.map(|p| crate::look::outer(&Item { x: p.0, y: p.1, ..n.item.clone() }))).collect();
        let Some(all) = Rect::around(&inside) else { continue };
        let n = fresh.iter_mut().find(|n| n.item.id == *s).unwrap();
        let mut r = crate::desk::around(&all, &n.item);
        if let Some((x, y)) = n.spot {
            r = r.union(&Rect::new(x, y, 0.0, 0.0));
        }
        (n.item.x, n.item.y, n.item.w, n.item.h) = (r.x, r.y, r.w, r.h);
        (n.spot, n.sized) = (Some((r.x, r.y)), true);
    }
}

fn put(desk: &mut Desk, mut fresh: Vec<New>, arrows: Vec<Item>, report: &mut Report, ctx: &Context) {
    hold_them(&mut fresh);
    even(desk, &mut fresh, &arrows);
    // Where the parts of a page stand to each other is for the page to work out, all of them together. A table with a name is one too.
    let part = |i: &Item| i.kind == Kind::Section || i.kind == Kind::Table && !crate::chalk::called(i).is_empty();
    let parts: HashSet<String> = fresh.iter().filter(|n| part(&n.item) && n.spot.is_none() && n.place.inside.is_none()).map(|n| n.item.id.clone()).collect();
    let paged = crate::page::can_be(fresh.iter().filter(|n| n.place.inside.is_none()).map(|n| &n.item), ctx.down) && !fresh.iter().any(|n| n.rule);
    let there: HashSet<String> = desk.board.solids().filter(|i| part(i) && !desk.parent.contains_key(&i.id)).map(|i| i.id.clone()).collect();
    for n in fresh.iter_mut().filter(|n| parts.contains(&n.item.id) && n.place.around.is_empty() && n.place.between.is_none()) {
        let Some((way, other)) = n.place.next_to.clone().filter(|x| paged && (parts.contains(&x.1) || there.contains(&x.1))) else { continue };
        if parts.contains(&other) {
            n.place = Place { outside: true, ..Default::default() };
        }
        desk.hints.push((n.item.id.clone(), way, other));
    }
    desk.rules = fresh.iter().filter(|n| n.rule).map(|n| n.item.id.clone()).collect();
    let order: Vec<String> = fresh.iter().map(|n| n.item.id.clone()).collect();
    let unsized_ones: Vec<String> =
        fresh.iter().filter(|n| n.item.kind == Kind::Section && !n.sized).map(|n| n.item.id.clone()).collect();
    let is_new: HashSet<String> = order.iter().cloned().collect();
    let old_bounds = Rect::around(&desk.board.solids().map(crate::look::outer).collect::<Vec<_>>());
    // Only put inside something, without saying where: these follow their arrows.
    let plain: HashSet<String> = fresh
        .iter()
        .filter(|n| n.spot.is_none() && n.place.inside.is_some() && n.place == Place { inside: n.place.inside.clone(), ..Default::default() })
        .map(|n| n.item.id.clone())
        .collect();
    let mut open: Vec<String> = fresh.iter().filter(|n| n.item.kind == Kind::Section).map(|n| n.item.id.clone()).collect();
    // An item without a place that hangs on an existing item by an arrow goes next to that one,
    // and one that comes between two that are there goes between them.
    let mut squeeze: HashSet<String> = HashSet::new();
    for n in &mut fresh {
        if n.spot.is_some() || n.place.next_to.is_some() || n.place.between.is_some() || !n.place.around.is_empty() {
            continue;
        }
        let there = |id: Option<&str>| id.filter(|id| desk.board.get(id).is_some_and(Item::is_solid)).map(str::to_string);
        let from = arrows.iter().filter(|a| a.to.as_ref() == Some(&n.item.id)).find_map(|a| there(a.from.as_deref()));
        let to = arrows.iter().filter(|a| a.from.as_ref() == Some(&n.item.id)).find_map(|a| there(a.to.as_deref()));
        // Between two in the same section it belongs in there too, if nobody said otherwise.
        let home = |i: &Option<String>| i.as_ref().and_then(|i| desk.parent.get(i).cloned());
        if n.place.outside && home(&from).is_some() && home(&from) == home(&to) {
            n.place = Place { inside: home(&from), ..Default::default() };
        }
        // The level it belongs on: the section it was put in, none, or that of what it hangs on.
        let level = match (&n.place.inside, n.place.outside) {
            (Some(s), _) => Some(s.clone()),
            (_, true) => None,
            _ => from.as_ref().or(to.as_ref()).and_then(|i| desk.parent.get(i).cloned()),
        };
        let up = |id: Option<String>| id.and_then(|id| desk.at_level(&id, level.as_deref()));
        match (up(from), up(to)) {
            (Some(f), Some(t)) if f != t => {
                n.place.between = Some((f, t));
                squeeze.insert(n.item.id.clone());
            }
            (Some(f), _) => n.place.next_to = Some((Dir::Right, f)),
            (_, Some(t)) => n.place.next_to = Some((Dir::Left, t)),
            _ => continue,
        }
        if n.place.inside.is_none() && !n.place.outside {
            n.place.inside = level;
        }
    }
    let label = |a: &str, b: &str| {
        arrows
            .iter()
            .filter(|w| {
                let ends = (w.from.as_deref(), w.to.as_deref());
                ends == (Some(a), Some(b)) || ends == (Some(b), Some(a))
            })
            .map(|w| label_width(&w.text, font_size(Kind::Arrow, w.size)))
            .fold(0.0, f64::max)
    };
    // Arrows may be on the desk before the items they join: placing ignores them, tidying follows them.
    for a in &arrows {
        desk.board.items.insert(a.id.clone(), a.clone());
    }
    // The two items an arrow of this call joins, one in each of two units.
    let joined = |desk: &Desk, beside: &str, id: &str| {
        let (there, mine) = (desk.unit(beside), desk.unit(id));
        arrows.iter().find_map(|w| {
            let (f, t) = (w.from.clone()?, w.to.clone()?);
            if there.contains(&f) && mine.contains(&t) { Some((f, t)) } else if there.contains(&t) && mine.contains(&f) { Some((t, f)) } else { None }
        })
    };
    // Things nobody placed start far away, each with what is placed relative to it, and are laid out last.
    let far = 200_000.0;
    let mut scattered: Vec<String> = vec![];
    let mut waiting: Vec<New> = fresh;
    let mut roots = 0.0;
    // Sections that are being filled in this call wait far away too, and are set down when their size is known.
    let mut parked: Vec<(String, Place)> = vec![];
    while !waiting.is_empty() || !parked.is_empty() {
        let needs = |n: &New| -> Vec<String> {
            let p = &n.place;
            let between = p.between.iter().flat_map(|(a, b)| [a, b]);
            p.next_to.iter().map(|x| &x.1).chain(&p.inside).chain(&p.around).chain(between).cloned().collect()
        };
        let ready = |n: &New| needs(n).iter().all(|i| desk.board.get(i).is_some());
        let beside_parked = |n: &New| {
            let p = &n.place;
            let mut near = p.next_to.iter().map(|x| &x.1).chain(&p.around).chain(p.between.iter().flat_map(|(a, b)| [a, b]));
            near.any(|i| parked.iter().any(|(s, _)| s == i))
        };
        let next = waiting.iter().position(|n| ready(n) && !beside_parked(n));
        if next.is_none() && !parked.is_empty() {
            let (id, place) = parked.remove(0);
            open.retain(|s| *s != id);
            follow_arrows(desk, &id, &plain, unsized_ones.contains(&id));
            let other = place.next_to.as_ref().map(|x| x.1.clone());
            let line_up = other.as_ref().and_then(|o| joined(desk, o, &id));
            let gap = line_up.as_ref().map_or(0.0, |(a, b)| label(a, b));
            if let Some((x, y)) = spot_for(desk, &id, &place, gap, line_up) {
                desk.move_as_said(&id, x, y);
            }
            settle_in(desk, &id, &place);
            continue;
        }
        // Two items placed relative to each other would wait for ever: let the first one go free.
        let at = next.unwrap_or(0);
        let mut n = waiting.remove(at);
        if !ready(&n) {
            report.notes.push(format!("\"{}\": its place goes round in a circle, so I chose one.", n.item.id));
            n.place = Place::default();
        }
        let id = n.item.id.clone();
        let placed = n.spot.is_some() || n.place != (Place { outside: n.place.outside, ..Default::default() });
        let gap = n.place.next_to.as_ref().map_or(0.0, |(_, o)| label(&id, o));
        desk.board.items.insert(id.clone(), n.item.clone());
        if !placed {
            let i = desk.board.items.get_mut(&id).unwrap();
            (i.x, i.y) = (far, far + roots * 20_000.0);
            roots += 1.0;
            scattered.push(id);
            continue;
        }
        // What the colours mean lies nowhere.
        if matches!(n.item.kind, Kind::Pen | Kind::Legend) {
            continue;
        }
        let filled = n.item.kind == Kind::Section && waiting.iter().any(|w| w.place.inside.as_ref() == Some(&id));
        if filled && n.spot.is_none() && n.place.around.is_empty() {
            let i = desk.board.items.get_mut(&id).unwrap();
            (i.x, i.y) = (far, far + roots * 20_000.0);
            roots += 1.0;
            parked.push((id, n.place));
            continue;
        }
        let spot = match n.spot {
            Some(want) => {
                let r = Rect::new(want.0, want.1, n.item.w, n.item.h);
                let level = n.place.inside.clone().or_else(|| desk.board.section_at(&r, desk.board.get(&id)).map(|s| s.id.clone()));
                let mut skip = HashSet::from([id.clone()]);
                if n.item.kind == Kind::Section {
                    // A section may be drawn around things that are already there.
                    let inside = desk.board.solids().filter(|i| i.id != id && r.contains(&i.rect()));
                    let inside: Vec<String> = inside.map(|i| i.id.clone()).collect();
                    for i in &inside {
                        if desk.parent.get(i) == level.as_ref() {
                            desk.parent.insert(i.clone(), id.clone());
                        }
                    }
                    skip.extend(inside);
                }
                if let Some(s) = &level {
                    desk.parent.insert(id.clone(), s.clone());
                }
                if skip.len() > 1 || n.item.exact { want } else { desk.free_spot(n.item.w, n.item.h, want, Dir::Any, level.as_deref(), &skip) }
            }
            None => {
                let between = n.place.between.clone().filter(|_| squeeze.contains(&id));
                if let Some(spot) = between.and_then(|(f, t)| insert(desk, &id, &f, &t, &label)) {
                    desk.set_down(&id, spot);
                    settle_in(desk, &id, &n.place);
                    continue;
                }
                let line_up = n.place.next_to.as_ref().and_then(|(_, o)| joined(desk, o, &id));
                spot_for(desk, &id, &n.place, gap, line_up).unwrap_or((0.0, 0.0))
            }
        };
        if n.spot.is_some() || !n.place.around.is_empty() {
            let i = desk.board.items.get_mut(&id).unwrap();
            (i.x, i.y) = spot;
        } else {
            desk.set_down(&id, spot);
        }
        if !n.place.around.is_empty() {
            let level = desk.parent.get(&n.place.around[0]).cloned();
            let r = Rect::around(&n.place.around.iter().map(|i| desk.rect(i)).collect::<Vec<_>>()).unwrap();
            if let Some(i) = desk.board.items.get_mut(&id) {
                (i.w, i.h) = (r.w + 2.0 * PAD, r.h + 2.0 * PAD);
            }
            for i in &n.place.around {
                desk.parent.insert(i.clone(), id.clone());
            }
            if let Some(l) = level.filter(|l| *l != id) {
                desk.parent.insert(id.clone(), l);
            }
            desk.settle(&id);
        } else if n.spot.is_none() {
            settle_in(desk, &id, &n.place);
        } else if !n.item.exact {
            desk.settle(&id);
        }
        // Its spot was taken: what is in it goes along.
        if let (Some(want), Kind::Section) = (n.spot, n.item.kind) {
            let r = desk.bare(&id);
            let (dx, dy) = (r.x - want.0, r.y - want.1);
            let mut around = HashSet::from([id.clone()]);
            for _ in 0..if dx == 0.0 && dy == 0.0 { 0 } else { waiting.len() } {
                let more: Vec<String> = waiting.iter().filter(|w| w.place.inside.as_ref().is_some_and(|i| around.contains(i)) && !around.contains(&w.item.id)).map(|w| w.item.id.clone()).collect();
                if more.is_empty() { break }
                around.extend(more);
            }
            for w in waiting.iter_mut().filter(|w| w.item.id != id && around.contains(&w.item.id)) {
                w.spot = w.spot.map(|p| (p.0 + dx, p.1 + dy));
            }
        }
        if let Some(want) = n.spot {
            let r = desk.bare(&id);
            if (r.x, r.y) != want {
                report.notes.push(format!("\"{id}\": that spot was taken, so it is at {},{}.", r.x, r.y));
            }
        }
    }
    for s in open {
        follow_arrows(desk, &s, &plain, unsized_ones.contains(&s));
    }
    report.added = arrows.iter().map(|a| a.id.clone()).collect();
    // Sections that nothing was put into get a useful empty size.
    for id in unsized_ones.iter().filter(|id| !desk.parent.values().any(|p| p == *id)).cloned().collect::<Vec<_>>() {
        if let Some(i) = desk.board.items.get_mut(&id) {
            (i.w, i.h) = (432.0, 288.0);
        }
        desk.settle(&id);
    }
    if !scattered.is_empty() {
        let laid = |s: &String| unsized_ones.contains(s) && desk.parent.iter().filter(|(_, p)| *p == s).all(|(c, _)| plain.contains(c));
        let own: HashSet<String> = scattered.iter().filter(|s| laid(s)).cloned().collect();
        lay_out(desk, scattered, &is_new, old_bounds, ctx, &own, &mut report.added);
    }
    // Items first, in the order given, then the arrows.
    let arrows = std::mem::take(&mut report.added);
    report.added = order.into_iter().filter(|i| is_new.contains(i)).chain(arrows).collect();
}

/// What stands on the level itself, in the order in which it was written.
fn tops(desk: &Desk) -> Vec<String> {
    let mut all: Vec<&Item> = desk.board.solids().filter(|i| i.kind != Kind::Pen && !desk.parent.contains_key(&i.id)).collect();
    all.sort_by_key(|i| i.z);
    all.iter().map(|i| i.id.clone()).collect()
}
/// Lays out the whole level as if all of it had just been drawn.
fn as_page(desk: &mut Desk) {
    let mut sections: Vec<(f64, String)> = desk.board.solids().filter(|i| i.kind == Kind::Section).map(|i| (i.w * i.h, i.id.clone())).collect();
    sections.sort_by(|a, b| a.0.total_cmp(&b.0));
    let own: HashSet<String> = sections.into_iter().map(|s| s.1).collect();
    let plain: HashSet<String> = desk.parent.keys().cloned().collect();
    for s in &own {
        follow_arrows(desk, s, &plain, true);
    }
    let mut units: Vec<(Vec<String>, Rect)> = tops(desk).into_iter().map(|i| { let r = desk.rect(&i); (vec![i], r) }).collect();
    let places = crate::page::page(desk, &mut units, &own, false);
    // Far from where they are now, so nothing is in the way of anything.
    for ((ids, _), p) in units.iter().zip(places) {
        desk.move_unit(&ids[0], p.0, p.1);
    }
}
/// Whether this level still is as the program laid it out: doing it again changes nothing. A thing that somebody has moved,
/// or an agent has put somewhere, says no.
fn is_page(desk: &Desk) -> bool {
    let held = desk.board.solids().any(|i| desk.held.contains(&i.id) || desk.kept.contains(&i.id) || desk.sized.contains(&i.id));
    if held || desk.board.solids().filter(|i| i.kind == Kind::Section && !desk.parent.contains_key(&i.id)).count() < 2 {
        return false;
    }
    // Loose boxes in a flow would jump about for a small change. Only whole sections move.
    let loose = |e: &Option<String>| e.as_ref().is_some_and(|e| !desk.parent.contains_key(e) && desk.board.get(e).is_some_and(|i| i.kind != Kind::Section));
    if desk.board.arrows().any(|a| loose(&a.from) || loose(&a.to)) {
        return false;
    }
    let mut new = desk.clone();
    as_page(&mut new);
    let mut shift: Option<(f64, f64)> = None;
    desk.board.solids().filter(|i| i.kind != Kind::Pen).all(|i| {
        let (a, b) = (i.rect(), new.board.items[&i.id].rect());
        let (dx, dy) = *shift.get_or_insert((b.x - a.x, b.y - a.y));
        (b.x - a.x - dx).abs() <= 2.0 && (b.y - a.y - dy).abs() <= 2.0 && (a.w - b.w).abs() <= 2.0 && (a.h - b.h).abs() <= 2.0
    })
}

/// Lays out a new section along its arrows or in even rows, if nobody said where the things in it go, and makes it as
/// large as they need.
fn follow_arrows(desk: &mut Desk, section: &str, plain: &HashSet<String>, wrap: bool) {
    let mut inside: Vec<String> =
        desk.board.solids().filter(|i| desk.parent.get(&i.id).is_some_and(|p| p == section)).map(|i| i.id.clone()).collect();
    inside.sort_by_key(|i| desk.board.items[i].z);
    if wrap && !inside.is_empty() && !desk.is_fixed(section) {
        let was = desk.rect(section);
        desk.shrink_wrap(section);
        // Its name may be longer than what is in it, and then it is wider than the room it was given.
        if !was.contains(&desk.rect(section)) {
            desk.settle(section);
        }
    }
    if inside.len() < 2 || !inside.iter().all(|i| plain.contains(i)) {
        return;
    }
    let units: Vec<(Vec<String>, Rect)> = inside.iter().map(|i| (vec![i.clone()], desk.rect(i))).collect();
    if !crate::arrange::edges_between(desk, &units).is_empty() {
        arrange(desk, inside, Mode::Flow, None, None, Some(section));
    } else if let Some(first) = desk.board.get(&inside[0]).map(|i| (i.kind, i.w)).filter(|f| matches!(f.0, Kind::Box | Kind::Note)) {
        if inside.iter().all(|i| desk.board.get(i).is_some_and(|i| (i.kind, i.w) == first)) {
            let columns = match inside.len() {
                _ if crate::page::steps(desk, section).is_some() => 1,
                n @ 1..=3 => n,
                4 => 2,
                5 | 6 | 9 => 3,
                n => (n as f64 * 1.4).sqrt().ceil() as usize,
            };
            // They are read in the order they were written, wherever each of them found room at first.
            let (x, y) = inside.iter().map(|i| desk.rect(i)).fold((f64::INFINITY, f64::INFINITY), |m, r| (m.0.min(r.x), m.1.min(r.y)));
            for (k, i) in inside.iter().enumerate() {
                let i = desk.board.items.get_mut(i).unwrap();
                (i.x, i.y) = (x, y + k as f64 * 1000.0);
            }
            arrange(desk, inside, Mode::Grid, None, Some(columns), Some(section));
        }
    }
}

/// A place between two items that an arrow already joins. If there is too little room, the second one and
/// everything beyond it moves along, as a person would do it.
fn insert(desk: &mut Desk, id: &str, f: &str, t: &str, label: &dyn Fn(&str, &str) -> f64) -> Option<(f64, f64)> {
    let level = desk.parent.get(f).cloned();
    if desk.parent.get(t) != level.as_ref() {
        return None;
    }
    let (a, b, me) = (desk.rect(f), desk.rect(t), desk.rect(id));
    // Work as if everything ran to the right: turn and mirror where it does not.
    let far = |a0: f64, a1: f64, b0: f64, b1: f64| if b0 >= a1 { b0 - a1 } else if a0 >= b1 { b1 - a0 } else { 0.0 };
    let (dx, dy) = (far(a.x, a.right(), b.x, b.right()), far(a.y, a.bottom(), b.y, b.bottom()));
    let flat = dx.abs() >= dy.abs();
    let apart = if flat { dx } else { dy };
    if apart == 0.0 {
        return None;
    }
    let way = apart.signum();
    let size = if flat { me.w } else { me.h };
    let gap = |l: f64| if flat { 96f64.max(up(l + 34.0, 24.0)) } else { 72.0 };
    let (before, after) = (gap(label(f, id)), gap(label(id, t)));
    let need = before + size + after - apart.abs();
    let edge = |r: &Rect| match (flat, way > 0.0) {
        (true, true) => r.x,
        (true, false) => -r.right(),
        (false, true) => r.y,
        (false, false) => -r.bottom(),
    };
    if need > 0.0 {
        let line = edge(&b) - 1.0;
        let beyond: Vec<String> = desk
            .board
            .solids()
            .filter(|i| i.id != id && desk.parent.get(&i.id) == level.as_ref() && i.x < 100_000.0 && edge(&i.rect()) >= line)
            .map(|i| i.id.clone())
            .collect();
        if beyond.iter().any(|i| desk.is_fixed(i)) {
            return None;
        }
        for i in beyond {
            let r = desk.rect(&i);
            let (mx, my) = if flat { (need * way, 0.0) } else { (0.0, need * way) };
            desk.move_unit(&i, r.x + mx, r.y + my);
            desk.pushed.insert(i);
        }
    }
    let start = before + (-need).max(0.0) / 2.0;
    let spot = match (flat, way > 0.0) {
        (true, true) => (a.right() + start, a.cy() - me.h / 2.0),
        (true, false) => (a.x - start - me.w, a.cy() - me.h / 2.0),
        (false, true) => (a.cx() - me.w / 2.0, a.bottom() + start),
        (false, false) => (a.cx() - me.w / 2.0, a.y - start - me.h),
    };
    let skip = HashSet::from([id.to_string()]);
    Some(whole(desk.free_spot(me.w, me.h, spot, Dir::Any, level.as_deref(), &skip)))
}

/// Makes an item that was just placed a member of the section it landed in, and makes room.
fn settle_in(desk: &mut Desk, id: &str, place: &Place) {
    let home = place.inside.clone().or_else(|| {
        if place.outside {
            return None;
        }
        let near = place.next_to.as_ref().map(|x| &x.1).or(place.between.as_ref().map(|b| &b.0))?;
        desk.parent.get(near).cloned()
    });
    if let Some(s) = home.filter(|s| s != id) {
        desk.parent.insert(id.into(), s);
    }
    desk.settle(id);
}

/// New things without a place: a flow along their arrows, set down in the nearest free area.
#[allow(clippy::too_many_arguments)]
fn lay_out(desk: &mut Desk, roots: Vec<String>, new: &HashSet<String>, old: Option<Rect>, ctx: &Context, own: &HashSet<String>, lines: &mut Vec<String>) {
    // Whatever was placed relative to a root sits near it, and has to travel with it.
    let far = 100_000.0;
    let mut units: Vec<Vec<String>> = roots.iter().map(|r| vec![r.clone()]).collect();
    let tops: Vec<String> = desk
        .board
        .solids()
        .filter(|i| new.contains(&i.id) && i.x > far && !desk.parent.contains_key(&i.id) && !roots.contains(&i.id))
        .map(|i| i.id.clone())
        .collect();
    for id in tops {
        let y = desk.rect(&id).cy();
        let near = (0..roots.len()).min_by(|a, b| {
            (desk.rect(&roots[*a]).cy() - y).abs().total_cmp(&(desk.rect(&roots[*b]).cy() - y).abs())
        });
        units[near.unwrap()].push(id);
    }
    let rects: Vec<Rect> =
        units.iter().map(|u| Rect::around(&u.iter().map(|i| desk.rect(i)).collect::<Vec<_>>()).unwrap()).collect();
    let mut units: Vec<(Vec<String>, Rect)> = units.into_iter().zip(rects).collect();
    // The compact way lays all of it out afterwards. Here things only have to stand apart.
    let places = if desk.board.snug && ctx.at.is_none() {
        let mut y = 0.0;
        units.iter().map(|u| { let at = (0.0, y); y += u.1.h + 60.0; at }).collect()
    } else {
        crate::page::page(desk, &mut units, own, ctx.down)
    };
    let rects: Vec<Rect> = units.iter().map(|u| u.1).collect();
    let sizes: Vec<(f64, f64)> = rects.iter().map(|r| (r.w, r.h)).collect();
    let all: Vec<Rect> = places.iter().zip(&sizes).map(|(p, s)| Rect::new(p.0, p.1, s.0, s.1)).collect();
    let all = Rect::around(&all).unwrap();
    let want = match (old, ctx.view) {
        _ if ctx.at.is_some() => ctx.at.map(|(x, y)| (x - all.w / 2.0, y - all.h / 2.0)).unwrap(),
        (None, Some(v)) => (v.cx() - all.w / 2.0, v.cy() - all.h / 2.0),
        (None, None) => (0.0, 0.0),
        // Beside a tall board, under a wide one.
        (Some(o), _) if desk.rules.contains(&roots[0]) => (o.x, o.bottom() + ABOVE + BELOW),
        // One more section on a page.
        (Some(o), _) if desk.board.get(&roots[0]).is_some_and(|i| i.kind == Kind::Section) && desk.board.solids().any(|i| i.kind == Kind::Section && !new.contains(&i.id)) => {
            crate::page::next_row(desk, new, &o, all.w)
        }
        (Some(o), _) if o.w > o.h * 1.5 => (o.x, o.bottom() + 96.0),
        (Some(o), _) => (o.right() + 120.0, o.y),
    };
    let skip: HashSet<String> = units.iter().flat_map(|u| &u.0).flat_map(|i| desk.unit(i)).collect();
    let at = desk.free_spot(all.w, all.h, round(want), Dir::Any, None, &skip);
    for (n, (unit, _)) in units.iter().enumerate() {
        let (dx, dy) = (at.0 + places[n].0 - all.x - rects[n].x, at.1 + places[n].1 - all.y - rects[n].y);
        for id in unit {
            let r = desk.rect(id);
            let to = if unit[0] == *id { round((r.x + dx, r.y + dy)) } else { (r.x + dx, r.y + dy) };
            // Also what is exact: nobody has said yet where it goes.
            desk.move_as_said(id, to.0, to.1);
        }
    }
    // Lines across, above what they go over.
    let wide = Rect::new(at.0, at.1, all.w, all.h);
    let wide = old.filter(|_| desk.rules.contains(&roots[0])).map_or(wide, |o| o.union(&wide));
    for id in roots.iter().filter(|r| desk.rules.contains(*r)).cloned().collect::<Vec<_>>() {
        let mut line = Item::new(&format!("line-{}", shorter(&id)), Kind::Arrow);
        let y = desk.rect(&id).y - BELOW;
        (line.start, line.end, line.heads) = (Some([wide.x, y]), Some([wide.right(), y]), Heads::None);
        if desk.board.get(&line.id).is_none() {
            lines.push(line.id.clone());
            desk.board.items.insert(line.id.clone(), line);
        }
    }
}

/// Tidies the level the person is on, some items on their own level, or what is in one section or box.
pub fn tidy(board: &Board, input: &Fields, ctx: &Context) -> Result<(Board, Report), Vec<String>> {
    let names: HashMap<String, String> = board.items.iter().map(|(k, i)| (k.clone(), i.text.clone())).collect();
    let word = |keys: &[&str]| keys.iter().find_map(|k| input.get(*k)).and_then(Value::as_str).unwrap_or("").to_lowercase();
    let mode = match word(&["as", "mode", "layout", "how"]).as_str() {
        "" | "flow" | "flowchart" => Mode::Flow,
        "tree" | "mindmap" | "mind map" => Mode::Tree,
        "grid" => Mode::Grid,
        "columns" | "column" => Mode::Columns,
        other => return Err(vec![format!("`as` must be flow, tree, grid or columns, not \"{other}\"")]),
    };
    let down = match word(&["direction"]).as_str() {
        "" => None,
        "right" => Some(false),
        "down" => Some(true),
        other => return Err(vec![format!("`direction` must be right or down, not \"{other}\"")]),
    };
    let columns = input.get("columns").and_then(Value::as_u64).map(|n| n as usize);
    let mut errors = vec![];
    let mut ids: Vec<String> = vec![];
    for v in list(input, &["items", "ids"]).map_err(|e| vec![e])? {
        match find(&names, v.as_str().unwrap_or("")) {
            Ok(id) if board.items[&id].is_solid() => ids.push(id),
            Ok(_) => {}
            Err(e) => errors.push(e),
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let mut again = HashSet::new();
    // The compact way. An old board becomes compact when all of it is tidied, one that is compact stays so, also in a part.
    if board.snug || ctx.by_person && ids.is_empty() && matches!(mode, Mode::Flow) && down.is_none() {
        let mut after = board.clone();
        after.snug = true;
        let part: HashSet<String> = ids.iter().flat_map(|i| board.contents(i).into_iter().chain([i.clone()])).collect();
        let tree = board.tree();
        let levels: HashSet<Level> = if ids.is_empty() { HashSet::from([ctx.level.clone()]) } else { ids.iter().map(|i| tree.home(i).map(str::to_string)).collect() };
        let here = |id: &str| ids.is_empty() && levels.contains(&tree.home(id).map(str::to_string)) || part.contains(id);
        if !board.snug {
            again = board.items.keys().filter(|i| here(i)).cloned().collect();
        }
        // One part is laid out inside as it is said, and several things as the part they fill. For everything else White finds the places.
        let homes = board.homes();
        let target: Option<String> = match &ids[..] {
            [one] => Some(one.clone()).filter(|i| board.items[i].kind == Kind::Section),
            [one, ..] => homes.get(one).filter(|h| homes.iter().filter(|(k, p)| p == h && board.items[*k].is_solid()).all(|(k, _)| ids.contains(k)) && ids.iter().all(|i| homes.get(i) == Some(h))).cloned(),
            [] => None,
        };
        let told = !matches!(mode, Mode::Flow) || down.is_some();
        // What somebody has in hand, or has put somewhere since this agent last looked, stays.
        let stay: HashSet<String> = ctx.held.iter().cloned().chain(ctx.untold.iter().filter(|(_, u)| u.any_of(&["x", "y"])).map(|(id, _)| id.clone())).collect();
        for (id, i) in after.items.iter_mut().filter(|(id, _)| here(id)) {
            i.by_hand &= stay.contains(id);
        }
        if let Some(i) = target.as_ref().and_then(|t| after.items.get_mut(t)) {
            i.lay = match mode { Mode::Grid => "grid", Mode::Columns => "column", _ if down == Some(false) => "row", _ if down == Some(true) => "column", _ => i.lay.as_str() }.into();
        }
        crate::compact::settle(board, &mut after, &stay, &[], &again, &levels);
        let edited = after.items.iter().filter(|(id, i)| board.get(id) != Some(i)).map(|(id, _)| id.clone()).collect();
        let mut left: Vec<&String> = stay.iter().filter(|i| here(i) && board.get(i).is_some_and(|i| i.is_solid()) && board.parent(i).is_none_or(|p| !stay.contains(&p.id))).collect();
        left.sort();
        let mut refused: Vec<String> = left.iter().map(|i| format!("\"{i}\" stayed where it is: {}.", ctx.untold.get(*i).map_or(format!("{} is holding it", ctx.person), |u| format!("{} since you last looked", u.did)))).collect();
        if told && target.is_none() {
            let asked = down.map_or(word(&["as", "mode", "layout", "how"]), |d| format!("direction {}", if d { "down" } else { "right" }));
            refused.push(format!("White chooses how {} stand, so that the board fits a screen: \"{asked}\" was not followed. It works for the inside of one section: name only that section in `items`.", if ids.is_empty() { "the parts of a board" } else { "these" }));
        }
        return Ok((after, Report { edited, refused, ..Default::default() }));
    }
    let how = How { mode, down, columns };
    if !board.has_levels() {
        return tidy_level(board, ids, &how, ctx);
    }
    let tree = board.tree();
    let mut jobs: Vec<(Level, Vec<String>)> = vec![];
    match &ids[..] {
        [] => jobs.push((ctx.level.clone(), vec![])),
        // One box with something in it: the inside, as with a section.
        [one] if board.items.values().any(|i| i.inside.as_ref() == Some(one)) => jobs.push((Some(one.clone()), vec![])),
        _ => {
            for id in ids {
                let level = tree.home(&id).map(str::to_string);
                match jobs.iter_mut().find(|j| j.0 == level) {
                    Some(j) => j.1.push(id),
                    None => jobs.push((level, vec![id])),
                }
            }
        }
    }
    let (mut after, mut report) = (board.clone(), Report::default());
    for (level, ids) in jobs {
        let flat = after.level(&tree, level.as_deref());
        let (done, more) = tidy_level(&flat, ids, &how, &ctx.on(&level))?;
        bring_back(&mut after, &flat, done, &level, HashMap::new());
        report.edited.extend(more.edited);
        report.refused.extend(more.refused);
    }
    Ok((after, report))
}

struct How {
    mode: Mode,
    down: Option<bool>,
    columns: Option<usize>,
}

fn tidy_level(board: &Board, ids: Vec<String>, how: &How, ctx: &Context) -> Result<(Board, Report), Vec<String>> {
    let How { mode, down, columns } = *how;
    let mut desk = ctx.desk(board);
    let children = |desk: &Desk, of: Option<&String>| -> Vec<String> {
        desk.board
            .solids()
            .filter(|i| i.kind != Kind::Pen && desk.parent.get(&i.id) == of)
            .map(|i| i.id.clone())
            .collect()
    };
    let section = |id: &str| board.items[id].kind == Kind::Section;
    let scope: HashSet<String> = match ids.is_empty() {
        true => board.items.keys().cloned().collect(),
        false => ids.iter().flat_map(|i| desk.unit(i)).collect(),
    };
    if ids.is_empty() {
        // Everything: the inside of every section first, smallest first, then the whole.
        let mut all: Vec<&Item> = board.solids().filter(|i| i.kind == Kind::Section).collect();
        all.sort_by(|a, b| (a.w * a.h).total_cmp(&(b.w * b.h)));
        // As columns, each section is one column, with its things under each other.
        let (inner, across) = match mode {
            Mode::Columns if all.len() > 1 => (Mode::Grid, Some(1)),
            _ => (mode, columns),
        };
        for s in all {
            let c = children(&desk, Some(&s.id));
            arrange(&mut desk, c, inner, down, across, Some(&s.id));
        }
        let c = children(&desk, None);
        arrange(&mut desk, c, mode, down, columns, None);
    } else if ids.len() == 1 && section(&ids[0]) {
        let c = children(&desk, Some(&ids[0]));
        if c.is_empty() {
            return Err(vec![format!("there is nothing inside \"{}\" to arrange", ids[0])]);
        }
        arrange(&mut desk, c, mode, down, columns, Some(&ids[0]));
    } else {
        // Items inside a chosen section travel with it. The rest are tidied level by level.
        let chosen: HashSet<String> = ids.iter().cloned().collect();
        let tops: Vec<String> =
            ids.into_iter().filter(|i| desk.parent.get(i).is_none_or(|p| !chosen.contains(p))).collect();
        let mut levels: Vec<(Option<String>, Vec<String>)> = vec![];
        for id in tops {
            let level = desk.parent.get(&id).cloned();
            match levels.iter_mut().find(|l| l.0 == level) {
                Some(l) => l.1.push(id),
                None => levels.push((level, vec![id])),
            }
        }
        for (level, ids) in levels {
            let whole = level.as_ref().filter(|s| children(&desk, Some(s)).len() == ids.len()).cloned();
            arrange(&mut desk, ids, mode, down, columns, whole.as_deref());
        }
    }
    let mut report = Report::default();
    for (id, item) in &board.items {
        let after = &desk.board.items[id];
        if after != item {
            report.edited.push(id.clone());
        }
    }
    // Say what stayed, among the things that were asked for. A section speaks for what is in it.
    let mut stayed: Vec<&String> = scope.iter().filter(|i| ctx.held.contains(*i) || desk.kept.contains(*i)).collect();
    stayed.sort();
    let whole: HashSet<&String> = stayed.iter().copied().filter(|i| section(i)).collect();
    stayed.retain(|i| ctx.held.contains(*i) || desk.parent.get(*i).is_none_or(|p| !whole.contains(p)));
    for i in stayed {
        report.refused.push(format!("\"{i}\" stayed where it is: {}.", ctx.why_fixed(&desk, i)));
    }
    Ok((desk.board, report))
}


/// The words of something that has no place of its own for the short ones about it, with those in them. `None` where they have one.
pub fn with_tags(kind: Kind, title: bool, text: &str, tags: &str) -> Option<String> {
    if tags.is_empty() || matches!(kind, Kind::Box | Kind::Note | Kind::Section) {
        return None;
    }
    let (first, rest) = text.split_at(text.find('\n').unwrap_or(text.len()));
    if first.is_empty() || kind == Kind::Arrow {
        return Some(if text.is_empty() { tags.to_string() } else { format!("{text}, {tags}") });
    }
    if title {
        return Some(if rest.is_empty() { format!("{first}\n{tags}") } else { format!("{text}, {tags}") });
    }
    Some(match first.strip_suffix(')') {
        Some(open) if open.contains(" (") => format!("{open}, {tags}){rest}"),
        _ => format!("{first} ({tags}){rest}"),
    })
}
