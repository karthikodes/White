// White as a plugin of Claude Code. The real Claude Code, if it is here, installs it into folders of its own. Nobody is signed in there
// and no AI is asked.
import assert from "node:assert/strict";
import { spawn, spawnSync, type ChildProcess } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { after, before, test } from "node:test";
import { newFile, overStdio, ownFolders, pause, program, start, stopAll } from "./kit.ts";
import { all, kind, read, release, root, white } from "./release.ts";

let made: Awaited<ReturnType<typeof release>>;
before(async () => (made = await release()));
after(async () => (made.close(), await stopAll()));

const block = (file: string) => read(file).match(/# >>> ready programs\n([^]*)# <<< ready programs\n/)![1]!;
test("the plugin and install.sh take the same programs, and the page for agents is the same", () => {
  assert.equal(block("plugin/start.sh"), block("install.sh"));
  // Claude Code fetches a plugin anew only when its version changes. So the version changes together with the list, never before.
  const version = block("install.sh").match(/VERSION="([^"]*)"/)![1] || "0.0.0";
  assert.equal(JSON.parse(read("plugin/.claude-plugin/plugin.json")).version, version);
  const missing = /If they are missing, [^]*?\.\n/;
  assert.equal(read("plugin/skills/white/SKILL.md").replace(missing, ""), read("skill/SKILL.md").replace(missing, ""));
  // Its starter gets its folder in words. In the terminal of Claude there can be the folder of another plugin.
  assert.doesNotMatch(read("plugin/start.sh"), /CLAUDE_PLUGIN/);
});

/** A computer with nothing on it, and the starter with a made-up release. */
function computer(version = "9.8.7", text = white(version)) {
  const at = realpathSync(mkdtempSync(join(tmpdir(), "white-plugin-"))), home = join(at, "home"), data = join(at, "data"), file = join(at, "start.sh");
  mkdirSync(home);
  writeFileSync(file, made.script(read("plugin/start.sh"), version, text));
  chmodSync(file, 0o755);
  const go = (...words: string[]): ChildProcess & { said: Promise<{ code: number | null; out: string; err: string }> } => {
    const c = spawn(file, words, { env: { PATH: "/usr/bin:/bin:/usr/sbin:/sbin", HOME: home, CLAUDE_PLUGIN_DATA: join(at, "of-another-plugin") }, detached: true });
    let out = "", err = "";
    c.stdout.on("data", (d) => (out += d));
    c.stderr.on("data", (d) => (err += d));
    return Object.assign(c, { said: new Promise<any>((done) => c.on("close", (code) => done({ code, out, err }))) });
  };
  const put = (path: string, words: string) => (mkdirSync(dirname(join(home, path)), { recursive: true }), writeFileSync(join(home, path), words), chmodSync(join(home, path), 0o755));
  return { at, home, data, go, put, log: () => (existsSync(join(home, "log")) ? readFileSync(join(home, "log"), "utf8") : "") };
}

test("the starter takes a White that is there, or fetches one into the plugin's folder", async () => {
  const c = computer();
  made.asked.length = 0;
  assert.deepEqual(await c.go("--data", c.data, "mcp", "--plugin").said, { code: 0, out: "", err: "" });
  assert.deepEqual([c.log(), all(c.data), made.asked.splice(0)], ["started mcp --plugin\n", ["bin/white", "said"], [`/v9.8.7/white-9.8.7-${kind}.gz`]]);
  await c.go("--data", c.data, "mcp").said;
  assert.deepEqual([made.asked, existsSync(join(c.at, "of-another-plugin"))], [[], false], "the second time it is there");
  // One of the person's own goes first if it is new enough, and an old one does not.
  for (const [version, fetches] of [["9.10.0", 0], ["9.8.7", 0], ["9.8.6", 1], ["", 1]] as const) {
    const o = computer();
    made.asked.length = 0;
    o.put(".local/bin/white", white(version).replace("started", "own"));
    assert.equal((await o.go("--data", o.data, "look").said).code, 0);
    assert.deepEqual([made.asked.length, o.log()], [fetches, `${fetches ? "started" : "own"} look\n`], version);
  }
});

test("what goes wrong is said, and nothing is started", async () => {
  const c = computer("9.8.7", white("1.0.0")), r = await c.go("--data", c.data, "mcp").said;
  assert.deepEqual([r.code, r.out, c.log(), all(c.data)], [1, "", "", ["said"]]);
  assert.match(r.err, /does not run on this computer/);
  assert.match((await c.go("mcp").said).err, /--data <folder>/);
});

test("Claude Code gives up after 30 seconds: the fetching goes on, two starts fetch once, and the next start finds it", async () => {
  const c = computer();
  made.asked.length = 0;
  made.how.slow = 2500;
  const first = c.go("--data", c.data, "mcp");
  await pause(700);
  const second = c.go("--data", c.data, "mcp");
  await pause(300);
  first.kill("SIGKILL");
  assert.deepEqual([(await second.said).code, c.log(), made.asked.length], [0, "started mcp\n", 1]);
  made.how.slow = 0;
  await c.go("--data", c.data, "mcp").said;
  assert.deepEqual([made.asked.length, all(c.data).filter((f) => !/^(said|getting)$/.test(f))], [1, ["bin/white"]]);
});

const claude = ["/opt/homebrew/bin/claude", join(homedir(), ".local/bin/claude")].find(existsSync);
test("the real Claude Code installs it, starts White with it, and White knows", { skip: claude ? false : "needs Claude Code" }, async () => {
  const own = ownFolders(), bin = dirname(program);
  const env: NodeJS.ProcessEnv = { ...own, PATH: `${bin}:/usr/bin:/bin:/usr/sbin:/sbin`, WHITE_ONLY_PATH: `${dirname(claude!)}:/usr/bin:/bin` };
  for (const k of Object.keys(env)) if (/^(CLAUDE_PLUGIN|CLAUDECODE|CLAUDE_CODE|ANTHROPIC)/.test(k)) delete env[k];
  mkdirSync(env.CLAUDE_CONFIG_DIR!, { recursive: true });
  const c = (...words: string[]) => {
    const r = spawnSync(claude!, words, { env, cwd: env.HOME, encoding: "utf8", timeout: 60_000 });
    return `${r.stdout}${r.stderr}`;
  };
  for (const what of [root, join(root, "plugin")]) assert.match(c("plugin", "validate", "--strict", what), /Validation passed\s*$/);
  c("plugin", "marketplace", "add", root);
  assert.match(c("plugin", "install", "white@white"), /Successfully installed plugin: white@white/);
  assert.match(c("mcp", "list"), /plugin:white:white: .*start\.sh .*Connected/);
  const s = await start(newFile(), undefined, [], env), there = async () => ((await (await s.ask("/setup", { page: null })).json()) as any).programs[0];
  assert.deepEqual([(await there()).connected, (await there()).undo], ["plugin", "claude plugin uninstall white@white"]);
  const { ok, did } = (await (await s.ask("/setup/connect", { body: { id: "claude" }, page: null })).json()) as any;
  assert.deepEqual([ok, did], [true, []]);
  // Somebody added White before the plugin: then the plugin's copy has no tools, so that none is there twice.
  const tools = async () => (await (await overStdio(newFile(), "claude-code", env, ["--plugin"])).client.listTools()).tools.length;
  assert.ok((await tools()) > 5);
  c("mcp", "add", "--scope", "user", "white", "--", program, "mcp");
  assert.equal(await tools(), 0);
});
