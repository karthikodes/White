// Node: glue code. Two real agents at once in one project, each on a page of its own, while a person goes from page to page and
// writes to one of them after it has been listening for a while. Prints what each did.
// node together.mjs [seconds before the person writes]
import { spawn, spawnSync } from "node:child_process";
import { mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { browser, enter, open, pause, start, stopAll } from "../web/tests/kit.ts";
import { fileURLToPath } from "node:url";
const dir = `${process.cwd()}/out/together`, quiet = Number(process.argv[2] ?? 75) * 1000;
rmSync(dir, { recursive: true, force: true });
mkdirSync(`${dir}/shop/.white`, { recursive: true });
const own = { WHITE_DATA: `${dir}/data`, WHITE_HOME: `${dir}/boards` };
const s = await start(`${dir}/shop/.white/Plan.board.json`, undefined, [], { ...process.env, ...own });
const env = Object.fromEntries(Object.entries({ ...process.env, ...own }).filter(([k]) => !/^CLAUDE|^ANTHROPIC/.test(k))), bin = process.env.WHITE_PROGRAM ?? fileURLToPath(new URL("../target/release/white", import.meta.url));
const b = await browser(), p = await open(b, s.address);
writeFileSync(`${dir}/mcp.json`, JSON.stringify({ mcpServers: { white: { command: bin, args: ["mcp"], env: own } } }));
const set = (k, v) => ["-c", `mcp_servers.white.${k}=${v}`];
const agents = {
  claude: ["claude", ["-p", 'Use the whiteboard tools. Make a page "Backend" and draw on it: API, Orders database, Worker, with arrows. Then wait for the person. Do what they ask, then wait again, until they say they are finished. Do not check with pictures.', "--output-format", "stream-json", "--verbose", "--strict-mcp-config", "--mcp-config", `${dir}/mcp.json`, "--setting-sources", "", "--tools", "", "--allowedTools", "mcp__white", "--no-session-persistence", "--disable-slash-commands", "--model", "sonnet"]],
  codex: ["codex", ["exec", "--ephemeral", "--ignore-user-config", "--skip-git-repo-check", "-s", "read-only", "--json", ...set("command", JSON.stringify(bin)), ...set("args", '["mcp", "--wait", "3500"]'), ...set("tool_timeout_sec", 3600), ...set("env", `{WHITE_DATA=${JSON.stringify(own.WHITE_DATA)}, WHITE_HOME=${JSON.stringify(own.WHITE_HOME)}}`), ...set("default_tools_approval_mode", '"approve"'), 'Use the whiteboard tools. Make a page "Rollout" and draw on it four steps in a row: Test, Pilot, Launch, Review. Then wait for the person. Do what they ask, then wait again, until they say they are finished. Do not check with pictures.']],
};
const t0 = Date.now(), logs = {}, ends = Object.entries(agents).map(([name, [cmd, args]]) => new Promise((done) => {
  const run = spawn(cmd, args, { env, cwd: `${dir}/shop`, stdio: ["ignore", "pipe", "pipe"] });
  logs[name] = "";
  run.stdout.on("data", (d) => (logs[name] += d));
  run.stderr.on("data", (d) => (logs[name] += d));
  const limit = setTimeout(() => run.kill(), quiet + 345_000);
  run.on("close", (code) => { clearTimeout(limit); writeFileSync(`${dir}/${name}.log`, logs[name]); done(console.log(`${name} ended with ${code} after ${((Date.now() - t0) / 1000).toFixed(0)} s`)); });
}));
const pages = async () => (await (await s.ask("/list")).json()).projects.flatMap((x) => x.pages);
const page = async (title) => { for (;;) { const f = (await pages()).find((x) => x.title === title && x.items > 2); if (f) return f; await pause(500); } };
const [back, roll] = [await page("Backend"), await page("Rollout")];
console.log(`both pages drawn after ${((Date.now() - t0) / 1000).toFixed(0)} s`);
await p.waitForFunction(() => window.whiteboard.app.elsewhere.length === 2 && window.whiteboard.app.elsewhere.every((a) => a.listening), undefined, { timeout: 60_000 });
console.log(`both listen after ${((Date.now() - t0) / 1000).toFixed(0)} s`);
// The person looks around. Nobody moves.
for (const x of [roll, back, roll]) { await enter(p, `${s.base}/p/${x.id}`); await p.waitForFunction(() => window.whiteboard?.app.linked); await pause(1500); }
await pause(quiet);
const say = async (id, text) => { await enter(p, `${s.base}/p/${id}`); await p.waitForFunction(() => window.whiteboard?.app.linked); await p.fill("#say", text); await p.keyboard.press("Enter"); return Date.now(); };
const asked = await say(back.id, "Add a Cache next to the API");
for (;;) { const f = (await pages()).find((x) => x.id === back.id); if (f.items > back.items) break; await pause(100); }
console.log(`Claude drew ${((Date.now() - asked) / 1000).toFixed(1)} s after the line was written`);
const again = await say(roll.id, "Put Training between Pilot and Launch");
for (;;) { const f = (await pages()).find((x) => x.id === roll.id); if (f.items > roll.items) break; await pause(100); }
console.log(`Codex drew ${((Date.now() - again) / 1000).toFixed(1)} s after the line was written`);
await pause(3000);
await say(back.id, "Thanks, finished");
await say(roll.id, "Thanks, finished");
await Promise.all(ends);
for (const f of readdirSync(`${dir}/shop/.white`).filter((f) => f.endsWith(".json"))) console.log(`--- ${f}\n${spawnSync(bin, ["look", `${dir}/shop/.white/${f}`], { env, encoding: "utf8" }).stdout}`);
for (const [name, log] of Object.entries(logs)) {
  const calls = log.split("\n").flatMap((l) => { try { const j = JSON.parse(l); return j.type === "assistant" ? j.message.content.filter((c) => c.type === "tool_use").map((c) => c.name.replace("mcp__white__", "")) : j.type === "item.completed" && j.item?.type === "mcp_tool_call" ? [j.item.tool] : []; } catch { return []; } });
  console.log(name, calls.join(" "));
}
await stopAll();
process.exit(0);
