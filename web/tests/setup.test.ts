// What stands behind the welcome: the answers, and connecting AI programs. The programs are made up and write down how they were
// called. The two real ones, if they are here, get folders of their own and are asked nothing that an AI would answer.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import type { Browser } from "playwright-core";
import { browser, newFile, pause, program, run, start, stopAll, surroundings, type Running } from "./kit.ts";

let b: Browser;
before(async () => (b = await browser()));
after(stopAll);

/** A Claude Code that knows `mcp add`, `mcp get` and `auth status`, and takes its time for the last one. */
const claude = (signedIn: boolean, slow = 0) => `#!/usr/bin/env node
import { appendFileSync, existsSync, readFileSync, writeFileSync } from "node:fs";
const a = process.argv.slice(2), file = process.env.CLAUDE_CONFIG_DIR + "/.claude.json";
appendFileSync("LOG", JSON.stringify(a) + "\\n");
const all = existsSync(file) ? JSON.parse(readFileSync(file, "utf8")) : {}, servers = (all.mcpServers ??= {});
if (a[0] === "auth") setTimeout(() => (console.log(JSON.stringify({ loggedIn: ${signedIn} }, null, 2)), process.exit(${signedIn ? 0 : 1})), ${slow});
else if (a[1] === "add") {
  if (servers.white) { console.error("MCP server white already exists in user config"); process.exit(1); }
  const [command, ...args] = a.slice(a.indexOf("--") + 1);
  servers.white = { type: "stdio", command, args, env: {} };
  writeFileSync(file, JSON.stringify(all));
} else if (a[1] === "get") servers.white ? console.log("Command: " + servers.white.command) : process.exit(1);
`;
function own(programs: Record<string, string>, real: string[] = []) {
  const s = surroundings(programs, real), env = s.env;
  for (const f of [env.CLAUDE_CONFIG_DIR!, env.CODEX_HOME!]) mkdirSync(f, { recursive: true });
  return { env, called: () => s.log().filter((a: string[]) => a[0] === "mcp") as string[][] };
}
const get = async (s: Running) => (await s.ask("/setup", { page: null })).json() as Promise<any>;
const post = async (s: Running, path: string, body: object) => (await s.ask(path, { body, page: null })).json() as Promise<any>;

test("it answers at once, and what a slow program says about itself comes later", async () => {
  const { env } = own({ claude: claude(true, 900) }), s = await start(newFile(), undefined, [], env), p = await b.newPage();
  const told: any[] = [];
  p.on("websocket", (w) => w.on("framereceived", (f) => { const m = JSON.parse(String(f.payload)); if (["hello", "setup"].includes(m.t)) told.push(m); }));
  await p.goto((await run([s.file, "--no-open"], [], 0, env)).out.match(/http\S+/)![0]);
  await p.waitForFunction(() => (window as any).whiteboard?.app.ready);
  for (let k = 0; k < 3; k++) {
    const from = performance.now(), v = await get(s), took = performance.now() - from;
    assert.ok(took < 400, `${took} ms`);
    const [c, x] = v.programs;
    assert.deepEqual([c.id, c.found, c.signed_in, c.connected, x.id, x.found, x.does], ["claude", true, null, "no", "codex", false, []]);
    assert.equal(x.needs, "Not on this computer. Get it at github.com/openai/codex");
  }
  for (let k = 0; k < 60 && !told.some((m) => m.t === "setup"); k++) await pause(50);
  assert.equal(told.find((m) => m.t === "setup").programs[0].signed_in, true);
  assert.equal((await get(s)).programs[0].signed_in, true);
  // Nobody has chosen a look yet. When somebody does, every open page hears it, and the next one begins with it.
  assert.deepEqual([(await get(s)).look, told[0].look], [null, null]);
  assert.equal((await post(s, "/setup", { look: "night" })).look, "night");
  for (let k = 0; k < 40 && told.at(-1).look !== "night"; k++) await pause(25);
  assert.equal(told.at(-1).look, "night");
  await p.reload();
  await p.waitForFunction(() => (window as any).whiteboard?.app.ready);
  assert.equal(told.filter((m) => m.t === "hello").at(-1).look, "night");
  // Nobody without the key gets an answer or changes one.
  assert.deepEqual([(await fetch(`${s.base}/setup`)).status, (await fetch(`${s.base}/setup/connect`, { method: "POST", body: "{}" })).status], [401, 401]);
});

test("connecting does what was shown, word for word, and a second time nothing", async () => {
  const { env, called } = own({ claude: claude(true) }), s = await start(newFile(), undefined, [], env);
  const [c] = (await get(s)).programs, page = join(env.CLAUDE_CONFIG_DIR!, "skills/white/SKILL.md");
  assert.deepEqual(c.does, [`claude mcp add --scope user white -- ${program} mcp`, `writes ${page}`]);
  assert.deepEqual([called(), existsSync(page)], [[], false], "only looking changes nothing");
  const both = await Promise.all([1, 2].map(() => post(s, "/setup/connect", { id: "claude" })));
  assert.deepEqual(both.sort((x, y) => y.did.length - x.did.length), [{ ok: true, did: c.does }, { ok: true, did: [] }], "two presses do it once, whichever comes first");
  assert.deepEqual([`claude ${called()[0]!.join(" ")}`, called().length], [c.does[0], 1]);
  const now = (await get(s)).programs[0];
  assert.deepEqual([now.connected, now.does, now.undo], ["yes", [], `claude mcp remove --scope user white && rm -r "${join(page, "..")}"`]);
  assert.match(readFileSync(page, "utf8"), /^---\nname: white\n/);
  // An older page is replaced, and the tool is left alone.
  writeFileSync(page, "older");
  assert.deepEqual((await get(s)).programs[0].does, [`replaces ${page}`]);
  await post(s, "/setup/connect", { id: "claude" });
  assert.equal(called().length, 1);
  // The plugin brings everything.
  writeFileSync(join(env.CLAUDE_CONFIG_DIR!, ".claude.json"), "{}");
  writeFileSync(join(env.CLAUDE_CONFIG_DIR!, "settings.json"), '{"enabledPlugins":{"white@white":true}}');
  assert.deepEqual([(await get(s)).programs[0].connected, await post(s, "/setup/connect", { id: "claude" }), called().length], ["plugin", { ok: true, did: [] }, 1]);
});

test("what goes wrong is said in plain words, with what to paste", async () => {
  const { env } = own({ claude: claude(false) }), s = await start(newFile(), undefined, [], env), file = join(env.CLAUDE_CONFIG_DIR!, ".claude.json");
  writeFileSync(file, JSON.stringify({ mcpServers: { white: { command: "/old/white", args: ["mcp"] } } }));
  const other = await post(s, "/setup/connect", { id: "claude" });
  assert.match(other.wrong, /already exists.*It starts another White now: \/old\/white mcp\. To take this one instead, first remove that/);
  assert.deepEqual([other.next, other.run], ["by hand", `claude mcp remove --scope user white\nclaude mcp add --scope user white -- ${program} mcp`]);
  assert.equal(JSON.parse(readFileSync(file, "utf8")).mcpServers.white.command, "/old/white");
  writeFileSync(file, "{}");
  await get(s);
  const login = await post(s, "/setup/connect", { id: "claude" });
  assert.deepEqual([login.ok, login.next, login.run], [true, "login", "claude auth login"]);
  assert.match((await post(s, "/setup/connect", { id: "codex" })).wrong, /^Codex: Not on this computer/);
  assert.equal((await s.ask("/setup", { body: { look: "pink" }, page: null })).status, 400);
  assert.equal((await s.ask("/setup", { body: { with: "codex" }, page: null })).status, 400);
});

test("`white setup` answers without the page, says what it did, and connects only when it is told to", async () => {
  const { env, called } = own({ claude: claude(true) });
  const r = await run(["setup", "--look", "night", "--ideas", "draw", "--with", "claude", "--first", "plan the opening of our bakery", "--no-open"], [], 0, env);
  assert.equal(r.code, 0, r.out);
  assert.match(r.out, /^The board has its night look\.\nClaude Code answers when you write on a board and nobody listens\.\nAn AI draws its ideas right away\.\nThe board "plan the opening of our bakery" is there\. It is kept in .+\.board\.json\n$/);
  assert.deepEqual(called(), []);
  assert.deepEqual(JSON.parse(readFileSync(join(env.WHITE_DATA!, "setup.json"), "utf8")), { done: true, look: "night", ideas: "draw" });
  // An agent asks for a suggestion, and it is drawn right away.
  const drawn = await run(["draw"], ["Oven -> Bread", "Second oven [maybe]"], 0, env);
  assert.equal(drawn.code, 0, drawn.out);
  assert.doesNotMatch((await run(["look"], [], 0, env)).out, /maybe/);
  const c = await run(["setup", "--connect", "claude"], [], 0, env);
  assert.match(c.out, /^ {2}claude mcp add --scope user white -- \S+ mcp\n {2}writes .+SKILL\.md\nWhite is a tool of Claude Code\. It is there in the next chat\.\n$/);
  assert.equal(called().length, 1);
  for (const [bad, why] of [[["--look", "pink"], /look can be auto, day, night, notebook/], [["--with", "codex"], /not on this computer/], [["--connect", "gpt"], /I do not know "gpt"/]] as const) {
    const w = await run(["setup", ...bad], [], 0, env);
    assert.ok(w.code !== 0 && why.test(w.out), w.out);
  }
  // Alone it opens the page, which shows the welcome.
  assert.match((await run(["setup"], [], 0, env)).out, /^http:\/\/127\.0\.0\.1:\d+\/p\/[0-9a-f]+\?setup$/m);
});

test("White.app goes into the Applications folder of this person", { skip: process.platform === "darwin" ? false : "only a Mac has it" }, async () => {
  const { env } = own({}), s = await start(newFile(), undefined, [], env), at = join(env.HOME!, "Applications/White.app");
  assert.equal((await get(s)).mac, true);
  assert.deepEqual([await post(s, "/setup/app", {}), existsSync(join(at, "Contents/MacOS/White")), (await get(s)).app], [{ ok: true, path: at }, true, true]);
  // Sealed as a whole, so that the system finds it unbroken, and it still starts. Made again, too.
  for (let k = 0; k < 2; k++) {
    const seal = spawnSync("codesign", ["--verify", "--strict", "--verbose=2", at], { encoding: "utf8" });
    assert.ok(seal.status === 0 && /satisfies its Designated Requirement/.test(seal.stderr), seal.stderr);
    assert.match(spawnSync(join(at, "Contents/MacOS/White"), ["--version"], { encoding: "utf8" }).stdout, /^white \d/);
    assert.equal((await post(s, "/setup/app", {})).ok, true);
  }
});

const real = [["claude", "/opt/homebrew/bin/claude", join(homedir(), ".local/bin/claude")], ["codex", "/opt/homebrew/bin/codex", "/usr/local/bin/codex"]].map(([, ...at]) => at.find(existsSync)).filter((x) => x !== undefined);
test("the real Claude Code and Codex take it as it is shown, in folders of their own", { skip: real.length === 2 ? false : "needs Claude Code and Codex" }, async () => {
  const { env } = own({}, real), s = await start(newFile(), undefined, [], env);
  const before = await get(s);
  for (const p of before.programs) {
    assert.deepEqual([p.found, p.connected, p.does.length], [true, "no", 2], p.id);
    assert.deepEqual((await post(s, "/setup/connect", { id: p.id })).did, p.does);
  }
  assert.deepEqual((await get(s)).programs.map((p: any) => [p.connected, p.does.length]), [["yes", 0], ["yes", 0]]);
  for (let k = 0; k < 40 && (await get(s)).programs.some((p: any) => p.signed_in === null); k++) await pause(100);
  assert.deepEqual((await get(s)).programs.map((p: any) => p.signed_in), [false, false]);
});
