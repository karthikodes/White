//! Claude Code reports the words of a call while it writes them. Each line of a drawing goes on the board as soon as it is
//! whole, seconds before the call itself comes. The call then draws what is left, and all of it is one step.

use crate::chalk::Reader;
use crate::house::{House, Start};
use crate::hub::{Draw, Drawn, Hub, Who};
use crate::model::{Board, Fields};
use crate::name::PROGRAM;
use serde_json::Value;
use std::sync::{Arc, Mutex};

/// One `draw` that is being written.
pub struct Ahead {
    /// Which part of the answer it is.
    part: u64,
    id: String,
    json: String,
    /// The lines that are on the board already.
    pub text: String,
    pub hub: Option<Arc<Hub>>,
    pub reader: Reader,
    pub all: Drawn,
    pub before: Board,
}
#[derive(Default)]
pub struct Aheads(Mutex<Vec<Ahead>>);

/// The value of `lines` as far as it has come, if that is what is written first.
pub fn lines_in(json: &str) -> Option<String> {
    let t = json.trim_start().strip_prefix('{')?.trim_start().strip_prefix("\"lines\"")?.trim_start().strip_prefix(':')?.trim_start().strip_prefix('"')?;
    // Up to the closing quote. An escape that is not whole yet waits for the rest.
    let mut end = t.len();
    let mut escape: Option<(usize, usize)> = None;
    for (k, c) in t.char_indices() {
        escape = match (escape, c) {
            (None, '"') => {
                end = k;
                break;
            }
            (None, '\\') => Some((k, 1)),
            (Some((from, 1)), 'u') if t.as_bytes()[from + 1] == b'u' && k == from + 1 => Some((from, 4)),
            (Some((from, left)), _) if left > 1 => Some((from, left - 1)),
            _ => None,
        };
    }
    let whole = escape.map_or(end, |(from, _)| from);
    // Two halves of one letter, such as an emoji, may be apart.
    [&t[..whole], t.get(..whole.saturating_sub(6)).unwrap_or("")].iter().find_map(|s| serde_json::from_str(&format!("\"{s}\"")).ok())
}

impl Aheads {
    /// Takes in one message of the stream.
    pub fn hear(&self, house: &Arc<House>, who: &Who, event: &Value) {
        let mut all = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let part = event["index"].as_u64().unwrap_or(0);
        match event["type"].as_str() {
            Some("message_start") => all.clear(),
            Some("content_block_start") if event["content_block"]["name"].as_str() == Some(&format!("mcp__{PROGRAM}__draw")) => {
                let id = event["content_block"]["id"].as_str().unwrap_or("").to_string();
                let hub = house.page_for(who, &Start::default(), &Fields::new(), None).ok();
                let before = hub.as_ref().map(|h| h.state().board.clone()).unwrap_or_default();
                all.push(Ahead { part, id, json: String::new(), text: String::new(), reader: hub.as_ref().map(|h| Reader::on(h)).unwrap_or_default(), hub, all: Drawn::default(), before });
            }
            Some("content_block_delta") => {
                let Some(a) = all.iter_mut().find(|a| a.part == part) else { return };
                a.json.push_str(event["delta"]["partial_json"].as_str().unwrap_or(""));
                let Some(text) = lines_in(&a.json) else { return };
                let whole = text.rfind('\n').map_or(0, |k| k + 1);
                if whole > a.text.len() && text.starts_with(&a.text) {
                    let more = text[a.text.len()..whole].to_string();
                    a.draw(who, &more);
                }
            }
            _ => {}
        }
    }
    /// The call has come. What was drawn of it already is either its beginning, or it goes.
    pub fn take(&self, who: &Who, hub: &Arc<Hub>, args: &Fields) -> Option<Ahead> {
        let mut all = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let lines = args.get("lines").and_then(Value::as_str).unwrap_or("");
        let at = all.iter().position(|a| lines.starts_with(&a.text)).or((!all.is_empty()).then_some(0))?;
        let a = all.remove(at);
        let there = a.hub.as_ref()?;
        if args.len() == 1 && Arc::ptr_eq(there, hub) && lines.starts_with(&a.text) {
            return Some(a);
        }
        there.take_back(who, a.all.step);
        None
    }
    /// It was ended in the middle of a call. What is on the board stays, as a step to undo.
    pub fn clear(&self) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }
}

impl Ahead {
    pub fn draw(&mut self, who: &Who, lines: &str) {
        let Some(hub) = &self.hub else { return };
        let made = self.reader.made();
        let numbered = self.reader.number(lines);
        let d = hub.draw(who, &mut self.reader, numbered, Draw { more: Some(self.id.clone()), ..Default::default() });
        self.all.add(d, &made);
        self.text.push_str(lines);
    }
}
