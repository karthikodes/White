// Node: glue code. Runs one task with one real agent on a board of its own and prints time, tokens and what landed on the board.
// node run.mjs <label> <agent:model> <task file> [board to start from]
// White runs in folders of its own under out/, so nobody's boards are touched, and no agent's settings are changed.
import { spawn, spawnSync } from "node:child_process";
import { appendFileSync, copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
const [, , label, who, taskFile, from] = process.argv, bin = process.env.BOARD ?? fileURLToPath(new URL("../target/release/white", import.meta.url));
const [agent, model] = who.split(":"), dir = `${process.cwd()}/out`, name = `${label}-${agent}-${model || "default"}-${taskFile.replace(/\..*/, "")}`, board = `${dir}/${name}.board.json`;
mkdirSync(dir, { recursive: true });
if (existsSync(board)) rmSync(board);
if (from) copyFileSync(from, board);
const own = { WHITE_DATA: `${dir}/${name}.data`, WHITE_HOME: `${dir}/${name}.boards` };
const task = readFileSync(taskFile, "utf8"), env = Object.fromEntries(Object.entries({ ...process.env, ...own }).filter(([k]) => !/^CLAUDE|^ANTHROPIC/.test(k)));
spawnSync(bin, [board, "--no-open"], { env });
let cmd, args;
if (agent === "claude") {
  writeFileSync(`${dir}/${name}.mcp.json`, JSON.stringify({ mcpServers: { white: { command: bin, args: ["mcp"], env: own } } }));
  cmd = "claude";
  args = ["-p", task, "--output-format", "stream-json", "--verbose", "--strict-mcp-config", "--mcp-config", `${dir}/${name}.mcp.json`, "--setting-sources", "", "--tools", "", "--allowedTools", "mcp__white", "--no-session-persistence", "--disable-slash-commands", "--model", model];
  if (process.env.EFFORT) args.push("--effort", process.env.EFFORT);
} else {
  const set = (k, v) => ["-c", `mcp_servers.white.${k}=${v}`];
  cmd = "codex";
  args = ["exec", "--ephemeral", "--ignore-user-config", "--skip-git-repo-check", "-s", "read-only", "--json", ...set("command", JSON.stringify(bin)), ...set("args", '["mcp", "--wait", "3500"]'), ...set("tool_timeout_sec", 3600),
    ...set("env", `{WHITE_DATA=${JSON.stringify(own.WHITE_DATA)}, WHITE_HOME=${JSON.stringify(own.WHITE_HOME)}}`), ...set("default_tools_approval_mode", '"approve"'), ...(model ? ["-m", model] : []), task];
}
const t0 = Date.now(), run = spawn(cmd, args, { env, cwd: dir, stdio: ["ignore", "pipe", "pipe"] });
let out = "", err = "";
run.stdout.on("data", (d) => (out += d));
run.stderr.on("data", (d) => (err += d));
const limit = setTimeout(() => run.kill(), Number(process.env.LIMIT ?? 230) * 1000), code = await new Promise((r) => run.on("close", r));
clearTimeout(limit);
const secs = (Date.now() - t0) / 1000;
writeFileSync(`${dir}/${name}.log`, `${out}\n${err}`);
const lines = out.split("\n").filter(Boolean).map((l) => { try { return JSON.parse(l); } catch { return {}; } });
let tokensOut = 0, tokensIn = 0, calls = [], cost;
for (const l of lines) {
  if (l.type === "result") { const u = l.usage ?? {}; tokensOut = u.output_tokens; tokensIn = (u.input_tokens ?? 0) + (u.cache_read_input_tokens ?? 0) + (u.cache_creation_input_tokens ?? 0); cost = l.total_cost_usd; }
  if (l.type === "assistant") for (const c of l.message.content) if (c.type === "tool_use") calls.push(c.name.replace("mcp__white__", "") + ":" + JSON.stringify(c.input).length);
  if (l.type === "turn.completed") { tokensOut += l.usage.output_tokens; tokensIn += l.usage.input_tokens; }
  if (l.type === "item.completed" && l.item?.type === "mcp_tool_call") calls.push(l.item.tool + ":" + JSON.stringify(l.item.arguments ?? {}).length + (l.item.status === "failed" ? "!" : ""));
}
if (!process.env.STAY) spawnSync(bin, ["stop"], { env });
const b = existsSync(board) ? JSON.parse(readFileSync(board, "utf8")) : {}, items = b.items ?? [];
const row = { name, code, secs: +secs.toFixed(1), tokensOut, tokensIn, cost, items: items.filter((i) => i.kind !== "arrow").length, arrows: items.filter((i) => i.kind === "arrow").length, calls };
console.log(JSON.stringify(row));
appendFileSync("results.jsonl", JSON.stringify(row) + "\n");
process.exit(0);
