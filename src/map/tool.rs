//! The `map` tool: an agent names a folder, the picture is on the board, and the answer says what the boxes are.

use super::levels;
use super::notes::what_to_read;
use crate::chalk::Reader;
use crate::hub::{Draw, Mood, Who};
use crate::inside::can_hold;
use crate::model::{Fields, Item, Kind};
use crate::tools::{Hands, remarks};
use rmcp::model::{CallToolResult, ContentBlock, Tool, ToolAnnotations};
use serde_json::{Value, json};
use std::path::PathBuf;

/// The form that shows a whole project.
const PROJECT: &str = "project-map";

pub fn tool() -> Tool {
    let schema = json!({
        "type": "object",
        "required": ["folder"],
        "properties": {
            "folder": { "type": "string", "description": "full path" },
            "level": { "type": "integer", "description": "2: also inside each part" },
            "deeper": { "type": "string", "description": "one part, by name or folder, into its box" }
        }
    });
    Tool::new(
        "map",
        "For code only: draws which files use which, in a second. To show or explain a project, call `look` with framework \
         \"project map\": people want to see what it does, not its folders.",
        std::sync::Arc::new(schema.as_object().cloned().unwrap_or_default()),
    )
    .with_annotations(ToolAnnotations::new().read_only(false).destructive(false))
}

impl Hands {
    pub async fn map(&self, who: &Who, args: &Fields) -> CallToolResult {
        let word = |k: &str| args.get(k).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
        let text = |s: String| CallToolResult::success(vec![ContentBlock::text(s)]);
        let wrong = |s: String| CallToolResult::error(vec![ContentBlock::text(s)]);
        let Some(folder) = word("folder") else { return wrong("Give `folder`, the full path of the project.".into()) };
        let deeper = word("deeper");
        self.hub.agent(who, Mood::Working, "Reading the project");
        // Who fills in the map of a project needs what people wrote about it, not its files. A picture beside the form would be in the way.
        let forms = self.hub.state().agents.get(&who.key).map(|a| a.forms.clone()).unwrap_or_default();
        let plain = deeper.is_none() && args.get("draw").is_none();
        if plain && forms.iter().any(|f| f == PROJECT) {
            let at = PathBuf::from(&folder);
            if !at.is_dir() {
                return wrong(format!("There is no folder {folder}"));
            }
            let read = tokio::task::spawn_blocking(move || what_to_read(&at)).await.unwrap_or_default();
            return text(format!("Nothing is drawn yet: the form shows what the project does, not its files.\n{read}"));
        }
        let level = args.get("level").and_then(|l| l.as_u64().or(l.as_str()?.parse().ok())).unwrap_or(1).clamp(1, 4) as usize;
        // If the box of that part is on the board, it goes in there.
        let within = deeper.as_ref().and_then(|name| {
            let s = self.hub.state();
            let name = name.trim_matches('/').to_lowercase();
            let is = |i: &&Item| can_hold(i.kind) && (i.id == name || i.text.to_lowercase().split('\n').any(|l| l == name));
            let found = s.board.solids().find(is).map(|i| i.id.clone());
            found
        });
        let part = within.clone();
        let read = tokio::task::spawn_blocking(move || levels(&PathBuf::from(folder), deeper.as_deref(), level, part.as_deref())).await;
        let picture = match read {
            Ok(Ok(p)) => p,
            Ok(Err(e)) => return wrong(e),
            Err(e) => return wrong(format!("Could not read the code: {e}")),
        };
        if args.get("draw") == Some(&json!(false)) {
            return text(format!("{}\n\n{}", picture.chalk, picture.report));
        }
        // Other forms, for a system or its parts, do need the code. They get it in words.
        if plain && !forms.is_empty() {
            return text(format!(
                "Not drawn, because you are filling in a form: this is what the code says. Names on the board say what a thing does, never its folder. \
                 With `draw: true` the picture of the code comes on the board.\n{}",
                picture.report
            ));
        }
        if within.is_some() {
            let mut reader = Reader::default();
            let lines = reader.number(&picture.chalk);
            let drawn = self.hub.draw(who, &mut reader, lines, Draw::default());
            let first = if drawn.step == 0 { "All of it was in its box already.".into() } else { format!("{} boxes are inside it.", picture.boxes) };
            return text([vec![first, picture.report], remarks(&drawn)].concat().join("\n"));
        }
        let (other, known) = {
            let s = self.hub.state();
            let known = s.board.items.values().any(|i| i.kind == Kind::Section && i.text == picture.title);
            (!s.board.items.is_empty() && s.title != picture.title, known)
        };
        if other && known {
            return text(format!("It is on the board already, in the section \"{}\".\n{}", picture.title, picture.report));
        }
        // On a board with something else it stands on its own: a box called Core there is another Core.
        let (mut reader, lines) = if other { (Reader::apart(), framed(&picture.chalk, &picture.title)) } else { (Reader::default(), picture.chalk) };
        let lines = reader.number(&lines);
        let drawn = self.hub.draw(who, &mut reader, lines, Draw::default());
        let first = if drawn.step == 0 { "All of it was on the board already.".into() } else { format!("{} boxes are on the board.", picture.boxes) };
        text([vec![first, picture.report], remarks(&drawn)].concat().join("\n"))
    }
}

/// For a board that has something else on it: the picture gets a section of its own and the board keeps its title.
fn framed(chalk: &str, title: &str) -> String {
    let rest = chalk.lines().filter(|l| !l.starts_with("# ") && !l.ends_with("[text, small]")).map(|l| format!("  {l}"));
    [format!("\"{title}\":")].into_iter().chain(rest).collect::<Vec<_>>().join("\n")
}
