//! `white mcp`: what an agent program starts. It speaks MCP on stdin and stdout and passes every call on to the
//! running White, starting one if need be. White may stop or be replaced meanwhile: the agent does not notice.

use crate::door::{self, Lost, Running};
use crate::home::Home;
use crate::house::Start;
use crate::tools;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ListToolsResult, PaginatedRequestParams, ProgressNotificationParam, ServerConfig,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler, ServiceExt};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// How long one wait lasts for a client that shows progress and does not mind: an hour, less a little.
const PATIENT: f64 = 3540.0;

#[derive(Clone)]
struct Agent {
    /// It is the second White of this Claude Code, so it has no tools.
    quiet: bool,
    home: Home,
    /// One agent for as long as this program runs, also for a White that was started again.
    key: String,
    start: Start,
    /// How long the client lets a call take, if somebody said so.
    wait: Option<f64>,
    more: Vec<String>,
    /// White itself called this agent for one message. Then it does not start a White, and has fewer tools.
    called: Option<Called>,
    page: Arc<Mutex<Option<String>>>,
    here: Arc<Mutex<Option<tokio::task::JoinHandle<()>>>>,
}

#[derive(Clone, Copy)]
struct Called {
    map: bool,
}

pub async fn serve(home: Home, start: Start, wait: Option<f64>, more: Vec<String>, called: Option<String>, quiet: bool) -> Result<(), String> {
    // "ask-3f2a/page", and "/map" behind it if the board is about a folder.
    let words: Vec<&str> = called.iter().flat_map(|c| c.split('/')).collect();
    let key = words.first().map_or_else(|| format!("mcp:{}", &door::secret()[..16]), |k| format!("mcp:{k}"));
    let page = Arc::new(Mutex::new(words.get(1).map(|p| p.to_string())));
    let called = called.as_ref().map(|_| Called { map: words.get(2) == Some(&"map") });
    let agent = Agent { home, key, start, wait, more, called, page, quiet, here: Arc::default() };
    let running = agent.clone().serve((tokio::io::stdin(), tokio::io::stdout())).await.map_err(|e| e.to_string())?;
    let _ = running.waiting().await;
    if let Some(r) = door::running(&agent.home) {
        let path = format!("/agent/left?key={}", door::encode(&agent.key));
        let _ = tokio::time::timeout(Duration::from_secs(2), door::ask(&r, "POST", &path, None)).await;
    }
    Ok(())
}

impl Agent {
    /// One call to the running White. If White is not there or goes away in the middle, it is started and asked again.
    async fn pass_on(&self, name: &str, client: &str, tool: &str, args: &Value) -> Result<CallToolResult, String> {
        for round in 0.. {
            let r = match self.called {
                Some(_) => door::running(&self.home).ok_or(format!("{} was closed.", crate::name::NAME))?,
                None => door::reach(&self.home, None, &self.more).await?,
            };
            let body = json!({
                "key": self.key, "name": name, "client": client, "tool": tool, "args": args, "page": *self.page.lock().unwrap_or_else(|e| e.into_inner()),
                "folder": self.start.folder, "project": self.start.project, "file": self.start.file,
            });
            match door::ask(&r, "POST", "/agent", Some(&body)).await {
                Ok(answer) => {
                    let v: Value = serde_json::from_slice(&answer).map_err(|e| e.to_string())?;
                    if let Some(p) = v["page"].as_str() {
                        *self.page.lock().unwrap_or_else(|e| e.into_inner()) = Some(p.into());
                    }
                    self.be_here(&r);
                    return serde_json::from_value(v["result"].clone()).map_err(|e| e.to_string());
                }
                Err(Lost::No(why)) => return Err(why),
                // What was said may have arrived. Saying it twice is worse than asking whether it did.
                Err(Lost::Broken) if tool == "say" => return Err("The connection broke. Look whether your line is in the chat.".into()),
                Err(e) if round > 4 => return Err(format!("{} does not answer ({e:?}).", crate::name::NAME)),
                Err(_) => tokio::time::sleep(Duration::from_millis(100 << round)).await,
            }
        }
        unreachable!()
    }

    /// Keeps one quiet connection open, so White notices when this agent is gone, however it ends.
    fn be_here(&self, r: &Running) {
        let mut here = self.here.lock().unwrap_or_else(|e| e.into_inner());
        if here.as_ref().is_some_and(|h| !h.is_finished()) {
            return;
        }
        let (r, path) = (r.clone(), format!("/agent/here?key={}", door::encode(&self.key)));
        *here = Some(tokio::spawn(async move {
            let _ = door::ask(&r, "GET", &path, None).await;
        }));
    }
}

impl ServerHandler for Agent {
    fn get_info(&self) -> ServerConfig {
        let info = tools::info();
        if !self.quiet {
            return info;
        }
        info.with_instructions("White is connected to Claude Code already, as the server `white`: use the tools there. The plugin's own copy has none, so that no tool is there twice. \
            To keep only the plugin, the user can run: claude mcp remove --scope user white")
    }

    async fn list_tools(&self, _: Option<PaginatedRequestParams>, _: RequestContext<RoleServer>) -> Result<ListToolsResult, ErrorData> {
        let mut all = if self.quiet { vec![] } else { tools::list() };
        if let Some(c) = self.called {
            all.retain(|t| t.name != "wait" && (c.map || t.name != "map"));
        }
        Ok(ListToolsResult::with_all_items(all))
    }

    async fn call_tool(&self, request: CallToolRequestParams, ctx: RequestContext<RoleServer>) -> Result<CallToolResponse, ErrorData> {
        let client = ctx.client_info().map(|i| i.title.clone().unwrap_or(i.name.clone())).unwrap_or_default();
        let name = tools::agent_name(&client);
        let mut args = Value::Object(request.arguments.unwrap_or_default());
        let token = ctx.meta.get_progress_token();
        let waits = tools::is_wait(&request.name);
        if waits && args.get("seconds").is_none() {
            let patient = (name == "Claude" && token.is_some()).then_some(PATIENT);
            if let Some(s) = self.wait.or(patient) {
                args["seconds"] = json!(s);
            }
        }
        let progress = async {
            let mut beat = tokio::time::interval(Duration::from_secs(15));
            beat.tick().await;
            for n in 1.. {
                beat.tick().await;
                if let Some(t) = token.as_ref().filter(|_| waits) {
                    let _ = ctx.peer.notify_progress(ProgressNotificationParam::new(t.clone(), n as f64)).await;
                }
            }
        };
        let answer = tokio::select! {
            a = self.pass_on(&name, &client, &request.name, &args) => a,
            () = progress => unreachable!(),
            // The connection to White closes with this, and White sees that nobody listens any more.
            _ = ctx.ct.cancelled() => Ok(CallToolResult::success(vec![ContentBlock::text("Stopped.")])),
        };
        Ok(answer.unwrap_or_else(|e| CallToolResult::error(vec![ContentBlock::text(e)])).into())
    }
}
