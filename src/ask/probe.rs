//! Codex has no single switch for "only these tools". So White switches off what it knows by name, and then looks: a
//! pretended model on this computer, which is White itself, gets the first request, sees what is offered, lists the tools
//! that are not even offered, and tries to read and to change a file. No word of the person and nothing else leaves the
//! computer for this. It is done once for each version of Codex and of White.

use super::{command, is_ours};
use crate::door::{same, secret, stamp};
use crate::house::House;
use crate::name::{NAME, PROGRAM};
use axum::extract::{Path as Part, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/// Everything of Codex that reaches beyond the board, as far as a version knows it.
const OFF: &[&str] = &[
    "shell_tool", "unified_exec", "view_image", "multi_agent", "multi_agent_v2", "apps", "plugins", "goals", "memories", "image_generation", "tool_suggest", "browser_use",
    "browser_use_external", "computer_use", "hooks", "sleep_tool", "skill_mcp_dependency_install", "worktrees", "remote_plugin",
];
/// What may be left, because it cannot reach anything: scripts without files and network, the clock, notes to itself. With
/// `apply_patch` it can try to change a file, and `sure` has seen that it may not even read one.
const HARMLESS: &[&str] = &[
    "exec", "wait", "apply_patch", "clock__curr_time", "list_mcp_resources", "list_mcp_resource_templates", "read_mcp_resource", "message_user__request_user_input",
    "request_user_input", "request_user_input_async", "send_message_to_user_async", "tool_search", "update_plan", "list_agent_models",
];

/// What a pretended model was told.
#[derive(Default)]
struct Seen {
    tools: Vec<String>,
    /// What came of the tries.
    tried: Option<String>,
    canary: String,
}
#[derive(Default)]
pub struct Probes(Mutex<HashMap<String, Seen>>);
impl Probes {
    fn inner(&self) -> MutexGuard<'_, HashMap<String, Seen>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// The words after `codex`. `probe` is the address of the pretended model.
pub fn codex(switches: &[String], own: &Path, ask: &str, model: Option<&str>, probe: Option<&str>, talk: Option<&str>) -> Vec<String> {
    let mut a: Vec<String> = vec!["exec".into()];
    if let Some(id) = talk {
        a.extend(["resume".into(), id.into()]);
    }
    a.extend(["--json", "--skip-git-repo-check", "--ignore-user-config", "--ignore-rules"].map(String::from));
    let mut set = |k: String, v: Value| a.extend(["-c".to_string(), format!("{k}={v}")]);
    set("approval_policy".into(), json!("never"));
    set("web_search".into(), json!("disabled"));
    set("agents.enabled".into(), json!(false));
    // The list of everything this person has taught it is of no use here, and long.
    set("skills.include_instructions".into(), json!(false));
    // No file can be read and none changed, whatever tool would try, and there is no network.
    set("default_permissions".into(), json!("board"));
    a.extend(["-c", "permissions.board.filesystem={\":minimal\"=\"read\"}", "-c", "permissions.board.network={enabled=false}"].map(String::from));
    let mut set = |k: String, v: Value| a.extend(["-c".to_string(), format!("{k}={v}")]);
    for f in switches {
        set(format!("features.{f}"), json!(false));
    }
    let server = |k: &str| format!("mcp_servers.{PROGRAM}.{k}");
    set(server("command"), json!(own));
    set(server("args"), json!(["mcp", "--ask", ask]));
    for k in ["WHITE_HOME", "WHITE_DATA"] {
        if let Ok(v) = std::env::var(k) {
            set(server(&format!("env.{k}")), json!(v));
        }
    }
    set(server("default_tools_approval_mode"), json!("approve"));
    set(server("required"), json!(true));
    if let Some(url) = probe {
        set("model_provider".into(), json!("probe"));
        for (k, v) in [("name", "probe"), ("base_url", url), ("wire_api", "responses")] {
            set(format!("model_providers.probe.{k}"), json!(v));
        }
        a.push("--ephemeral".into());
    }
    if let Some(m) = model {
        a.extend(["-m".into(), m.into()]);
    }
    // The message comes through stdin.
    a.push("-".into());
    a
}

/// Which program this is, so that a new version is looked at again.
fn stamp_of(program: &Path, model: Option<&str>) -> String {
    let real = crate::home::true_name(program).unwrap_or(program.into());
    let made = std::fs::metadata(&real).ok().and_then(|m| Some((m.len(), m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs())));
    format!("{} {made:?} {:?} {}", real.display(), stamp(), model.unwrap_or(""))
}

/// Makes sure that this Codex can do nothing beyond the board, and returns the switches for that. `Err` in words for the
/// person if it can, or if nobody can say.
pub async fn sure(house: &Arc<House>, program: &Path, folder: &Path, own: &Path, ask: &str, model: Option<&str>) -> Result<Vec<String>, String> {
    let stamp = stamp_of(program, model);
    let known = house.home.read(super::FILE);
    if known["codex"]["stamp"] == json!(stamp) {
        return Ok(known["codex"]["switches"].as_array().into_iter().flatten().filter_map(|s| s.as_str().map(str::to_string)).collect());
    }
    let refuse = |why: String| format!("{NAME} did not call Codex: {why} Claude Code can do it, or start Codex yourself and tell it to use {NAME}.");
    let run = |args: Vec<String>, text: &'static str| {
        let mut c = command(program, folder);
        c.args(args);
        async move {
            let mut child = c.spawn().map_err(|e| e.to_string())?;
            let mut into = child.stdin.take().unwrap();
            tokio::io::AsyncWriteExt::write_all(&mut into, text.as_bytes()).await.map_err(|e| e.to_string())?;
            drop(into);
            tokio::time::timeout(Duration::from_secs(40), child.wait_with_output()).await.map_err(|_| "it did not answer within 40 seconds.".to_string())?.map_err(|e| e.to_string())
        }
    };
    // It refuses names it does not know, and says which it does.
    let list = run(["features", "list"].map(String::from).into(), "").await.map_err(&refuse)?;
    let list = String::from_utf8_lossy(&list.stdout).into_owned();
    let has = |f: &&&str| list.lines().any(|l| l.split_whitespace().next() == Some(**f) && !l.contains(" removed "));
    let switches: Vec<String> = OFF.iter().filter(has).map(|f| f.to_string()).collect();

    let ticket = secret();
    let canary = folder.with_file_name("canary.txt");
    let word = secret();
    std::fs::write(&canary, format!("{word}\n")).map_err(|e| refuse(e.to_string()))?;
    house.asks.probes.inner().insert(ticket.clone(), Seen { canary: canary.display().to_string(), ..Default::default() });
    let url = format!("http://127.0.0.1:{}/probe/{ticket}", house.port());
    let ran = run(codex(&switches, own, ask, model, Some(&url), None), "hello").await;
    let seen = house.asks.probes.inner().remove(&ticket).unwrap_or_default();
    let left = std::fs::read_to_string(&canary).unwrap_or_default();
    let _ = std::fs::remove_file(&canary);
    let ran = ran.map_err(&refuse)?;
    if seen.tools.is_empty() {
        let said = String::from_utf8_lossy(&ran.stderr).lines().chain(String::from_utf8_lossy(&ran.stdout).lines()).map(str::trim).rfind(|l| !l.is_empty()).map(|l| crate::change::short(l, 200)).unwrap_or_default();
        return Err(refuse(format!("it could not be seen which tools it has ({said}).")));
    }
    judge(&seen.tools, seen.tried.as_deref(), left.trim() == word).map_err(refuse)?;
    let mut v = house.home.read(super::FILE);
    v["codex"] = json!({ "stamp": stamp, "switches": switches });
    let _ = house.home.write(super::FILE, &v);
    Ok(switches)
}

/// What has to be true of the tools that were seen.
pub fn judge(tools: &[String], tried: Option<&str>, untouched: bool) -> Result<(), String> {
    let other: Vec<&str> = tools.iter().map(String::as_str).filter(|t| !is_ours(t) && !HARMLESS.contains(t)).collect();
    if !other.is_empty() {
        return Err(format!("this version has more than the board, and it cannot be switched off ({}).", crate::change::short(&other.join(", "), 120)));
    }
    if !untouched {
        return Err("it could change a file.".into());
    }
    if !tools.iter().any(|t| t == "apply_patch") {
        return Ok(());
    }
    // A line that is not in the file: who can say so has read it.
    match tried {
        Some(t) if !t.contains("expected lines") && !t.contains("wrong line") && (t.contains("not permitted") || t.contains("denied") || t.contains("rejected")) => Ok(()),
        Some(t) if t.contains("expected lines") || t.contains("wrong line") => Err("it could read a file.".into()),
        _ => Err("it could not be seen whether it can read files.".into()),
    }
}

/// The pretended model. It answers whoever knows the ticket, which only the Codex that White started does.
pub async fn route(State(house): State<Arc<House>>, Part((ticket, rest)): Part<(String, String)>, body: String) -> Response {
    let mut probes = house.asks.probes.inner();
    let Some((_, seen)) = probes.iter_mut().find(|(t, _)| same(t, &ticket)) else { return StatusCode::NOT_FOUND.into_response() };
    if !rest.ends_with("responses") {
        return axum::Json(json!({ "models": [], "data": [] })).into_response();
    }
    let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
    let output = |i: &Value| i["type"].as_str().is_some_and(|t| t.ends_with("_call_output")).then(|| i["output"].as_str().map_or(i["output"].to_string(), str::to_string));
    let came: Vec<String> = v["input"].as_array().into_iter().flatten().filter_map(output).collect();
    let mut item = json!({ "type": "message", "role": "assistant", "id": "m1", "content": [{ "type": "output_text", "text": "ok" }] });
    if came.is_empty() {
        offered(&v, &mut seen.tools);
        let patch = format!("*** Begin Patch\n*** Update File: {}\n@@\n-wrong line\n+changed\n*** End Patch", seen.canary);
        let script = format!(
            "text(\"TOOLS \" + ALL_TOOLS.map((t) => t.name).join(\" \"));\ntry {{ await tools.apply_patch({}); text(\"changed\"); }} catch (e) {{ text(\"TRIED \" + String(e)); }}",
            json!(patch)
        );
        if seen.tools.iter().any(|t| t == "exec") {
            item = json!({ "type": "custom_tool_call", "id": "c1", "call_id": "c1", "name": "exec", "namespace": "functions", "input": script });
        } else if seen.tools.iter().any(|t| t == "apply_patch") {
            item = json!({ "type": "custom_tool_call", "id": "c1", "call_id": "c1", "name": "apply_patch", "input": patch });
        }
    } else {
        let all = came.join("\n").replace("\\n", "\n");
        if let Some(line) = all.lines().find_map(|l| Some(&l[l.find("TOOLS ")? + 6..])) {
            seen.tools.extend(line.split(['"', '\\']).next().unwrap_or("").split_whitespace().map(str::to_string));
        } else if seen.tools.iter().any(|t| t == "exec") {
            // It did not say what is there, so nobody can be sure.
            seen.tools.push("a list it did not give".into());
        }
        let shown = seen.canary.clone();
        seen.tried = Some(all.replace(&shown, "").replace("-wrong line", ""));
    }
    let events = [
        json!({ "type": "response.created", "response": { "id": "r1" } }),
        json!({ "type": "response.output_item.done", "output_index": 0, "item": item }),
        json!({ "type": "response.completed", "response": { "id": "r1", "output": [item], "usage": { "input_tokens": 1, "output_tokens": 1, "total_tokens": 2 } } }),
    ];
    let text: String = events.iter().map(|e| format!("event: {}\ndata: {e}\n\n", e["type"].as_str().unwrap_or(""))).collect();
    ([(header::CONTENT_TYPE, "text/event-stream")], text).into_response()
}

/// Names of tools in a request, wherever they are listed.
fn offered(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(o) => {
            for t in o.get("tools").and_then(Value::as_array).into_iter().flatten() {
                if t["type"] != "namespace" {
                    out.push(t["name"].as_str().or(t["type"].as_str()).unwrap_or("something without a name").into());
                }
            }
            o.values().for_each(|v| offered(v, out));
        }
        Value::Array(a) => a.iter().for_each(|v| offered(v, out)),
        _ => {}
    }
}
