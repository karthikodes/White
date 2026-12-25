//! A model on this computer, such as one in LM Studio or Ollama, over the way OpenAI speaks. Small models are not good at
//! tools, so there are none: they read the board, answer with lines, hear which lines did not work, and may try again.

use crate::chalk::Reader;
use crate::hub::{Draw, Hub, Mood, Who};
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// So often a model may correct itself.
const TRIES: usize = 3;
/// A big model on a small computer thinks for a while.
const PATIENCE: Duration = Duration::from_secs(300);
const MOST: usize = 4 << 20;

/// A page of the language with examples, short enough for a small model.
const LEARN: &str = r##"You draw on a whiteboard that you share with a person. Answer only with lines like these, nothing else.

One line is one thing. The words are the name: a new name makes a box, a known name means the box that is there.

Example 1, boxes with arrows:
Customer -> Shop -> Bank
Shop -> Warehouse: order

Example 2, notes: ! problem, ? question, = decision, * idea, [ ] task
! Riders get lost
? Who pays the fee
[ ] Call the bank

Example 3, a group, with what is in it indented:
Kitchen:
  Oven
  Fridge

Example 4, change what is there:
Shop => Web shop
Bank [red]
remove Warehouse

Example 5, detail inside a box:
inside Shop:
  Cart -> Pay

Example 6, an answer to the person. It is always the last line and starts with //
// The bank now stands behind the shop.

Use two to four words for a box, never a sentence. Only write what should be new or different. If they only ask something, write just the // line."##;

/// Host, port and path of an address on this computer. Anything else is refused: this is for models that are here.
pub fn address(url: &str) -> Result<(String, u16, String), String> {
    let no = || format!("\"{url}\" is not an address on this computer, such as http://127.0.0.1:1234/v1.");
    let rest = url.trim().strip_prefix("http://").ok_or_else(no)?;
    let (host, path) = rest.split_once('/').map_or((rest, String::new()), |(h, p)| (h, format!("/{}", p.trim_end_matches('/'))));
    let (name, port) = host.rsplit_once(':').ok_or_else(no)?;
    let port = port.parse().ok().filter(|p| *p > 0).ok_or_else(no)?;
    if !matches!(name, "127.0.0.1" | "localhost" | "[::1]") || path.contains(char::is_whitespace) {
        return Err(no());
    }
    Ok((name.trim_matches(['[', ']']).into(), port, if path.is_empty() { "/v1".into() } else { path }))
}

/// Models that answer now where LM Studio and Ollama usually are: address and name.
pub async fn running() -> Vec<(String, String)> {
    let mut out = vec![];
    if std::env::var_os("WHITE_ONLY_PATH").is_some() {
        return out;
    }
    for (port, name) in [(1234, "LM Studio"), (11434, "Ollama")] {
        let url = format!("http://127.0.0.1:{port}/v1");
        let there = tokio::time::timeout(Duration::from_millis(250), ask(&url, "GET", "/models", None)).await;
        if there.is_ok_and(|r| r.is_ok_and(|v| v["data"][0]["id"].is_string())) {
            out.push((url, name.into()));
        }
    }
    out
}

async fn ask(url: &str, method: &str, path: &str, body: Option<&Value>) -> Result<Value, String> {
    let (host, port, base) = address(url)?;
    let mut s = TcpStream::connect((host.as_str(), port)).await.map_err(|_| format!("Nothing answers at {url}. Is the model running?"))?;
    let body = body.map(Value::to_string).unwrap_or_default();
    let head = format!(
        "{method} {base}{path} HTTP/1.1\r\nHost: {host}:{port}\r\nContent-Type: application/json\r\nAccept: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let broke = |e: std::io::Error| format!("The connection to the model broke: {e}");
    s.write_all(format!("{head}{body}").as_bytes()).await.map_err(broke)?;
    let mut all = vec![];
    (&mut s).take(MOST as u64).read_to_end(&mut all).await.map_err(broke)?;
    let at = all.windows(4).position(|w| w == b"\r\n\r\n").ok_or("The model gave no answer.")?;
    let head = String::from_utf8_lossy(&all[..at]).to_lowercase();
    let mut rest = all.split_off(at + 4);
    if head.contains("transfer-encoding: chunked") {
        rest = unchunk(&rest);
    }
    let v: Value = serde_json::from_slice(&rest).map_err(|_| format!("I do not understand the answer of the model: {}", crate::change::short(&String::from_utf8_lossy(&rest), 160)))?;
    if !head.split(' ').nth(1).is_some_and(|c| c.starts_with('2')) {
        let why = v["error"]["message"].as_str().or(v["error"].as_str()).unwrap_or("it refused");
        return Err(format!("The model says: {}", crate::change::short(why, 300)));
    }
    Ok(v)
}

fn unchunk(mut b: &[u8]) -> Vec<u8> {
    let mut out = vec![];
    while let Some(end) = b.windows(2).position(|w| w == b"\r\n") {
        let size = std::str::from_utf8(&b[..end]).ok().and_then(|l| usize::from_str_radix(l.split(';').next()?.trim(), 16).ok()).unwrap_or(0);
        if size == 0 || b.len() < end + 2 + size {
            break;
        }
        out.extend(&b[end + 2..end + 2 + size]);
        b = b.get(end + 4 + size..).unwrap_or(&[]);
    }
    out
}

/// The lines in an answer. Models think aloud and wrap things up, although nobody asked for it.
pub fn lines_of(answer: &str) -> String {
    let after = answer.rsplit_once("</think>").map_or(answer, |(_, a)| a);
    let mut parts = after.split("```");
    let (before, inside) = (parts.next().unwrap_or(""), parts.next());
    let text = match inside {
        // The first line may name a language.
        Some(i) => {
            let i = i.strip_prefix(|c: char| c.is_alphabetic()).map_or(i, |_| i.split_once('\n').map_or("", |(_, r)| r));
            let said = parts.collect::<Vec<_>>().join("\n");
            let said = said.lines().map(str::trim).find(|l| l.starts_with("//")).unwrap_or("").to_string();
            format!("{i}\n{said}")
        }
        None => before.into(),
    };
    text.trim_matches('\n').trim_end().into()
}

pub async fn answer(hub: &Arc<Hub>, who: &Who, url: &str, model: Option<&str>, message: &str) -> Result<(), String> {
    let model = match model {
        Some(m) => m.to_string(),
        None => {
            let all = ask(url, "GET", "/models", None).await?;
            all["data"][0]["id"].as_str().ok_or("No model is loaded there.")?.to_string()
        }
    };
    let mut talk = vec![json!({ "role": "system", "content": LEARN }), json!({ "role": "user", "content": message })];
    let mut reader = Reader::default();
    let mut answered = false;
    for round in 0..TRIES {
        hub.agent(who, Mood::Working, if round == 0 { "Thinking" } else { "Correcting" });
        let body = json!({ "model": model, "messages": talk, "temperature": 0.2, "stream": false });
        let v = tokio::time::timeout(PATIENCE, ask(url, "POST", "/chat/completions", Some(&body))).await.map_err(|_| "The model took longer than five minutes.")??;
        let said = v["choices"][0]["message"]["content"].as_str().ok_or("The model gave an empty answer.")?.to_string();
        let lines = lines_of(&said);
        // The last line is for the person, and not a name for the step.
        let (draws, line): (Vec<&str>, Vec<&str>) = lines.lines().partition(|l| !l.trim_start().starts_with("//"));
        let first = reader.number(&draws.join("\n"));
        let drawn = hub.draw(who, &mut reader, first, Draw { more: Some(who.key.clone()), ..Default::default() });
        if let Some(l) = line.last().map(|l| l.trim().trim_start_matches('/').trim()).filter(|l| !l.is_empty() && !answered) {
            hub.agent_says(who, &crate::change::short(l, 600), vec![]);
            answered = true;
        }
        if drawn.problems.is_empty() {
            return Ok(());
        }
        let wrong: Vec<String> = drawn.problems.iter().take(8).map(|(n, e)| format!("Line {n}: {e}")).collect();
        talk.push(json!({ "role": "assistant", "content": said }));
        talk.push(json!({ "role": "user", "content": format!("These lines did not work, all others are drawn:\n{}\nWrite only these again, corrected.", wrong.join("\n")) }));
    }
    Ok(())
}
