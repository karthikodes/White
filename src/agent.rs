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
    home: Home,
    /// One agent for as long as this program runs, also for a White that was started again.
    key: String,
    start: Start,
    /// How long the client lets a call take, if somebody said so.
    wait: Option<f64>,
    more: Vec<String>,
    page: Arc<Mutex<Option<String>>>,
    here: Arc<Mutex<Option<tokio::task::JoinHandle<()>>>>,
}

pub async fn serve(home: Home, start: Start, wait: Option<f64>, more: Vec<String>) -> Result<(), String> {
    let agent = Agent { home, key: format!("mcp:{}", &door::secret()[..16]), start, wait, more, page: Arc::default(), here: Arc::default() };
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
            let r = door::reach(&self.home, None, &self.more).await?;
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
        tools::info()
    }

    async fn list_tools(&self, _: Option<PaginatedRequestParams>, _: RequestContext<RoleServer>) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(tools::list()))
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
