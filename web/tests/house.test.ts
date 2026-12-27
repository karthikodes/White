// One White for all boards: who gets in, what happens when others touch the files, and that nothing is ever lost.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, renameSync, rmSync, statSync, symlinkSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { basename, dirname, join } from "node:path";
import { after, before, test } from "node:test";
import type { Browser, Page } from "playwright-core";
import { browser, enter, newFile, note, open, overHttp, overStdio, ownFolders, pause, program, run, spot, start, stopAll } from "./kit.ts";

let b: Browser;
before(async () => {
  b = await browser();
});
after(stopAll);
const words = (p: Page) => p.evaluate(() => [...(window as any).whiteboard.items.values()].filter((i: any) => i.kind !== "arrow").map((i: any) => i.text).sort());
const has = (p: Page, text: string) => p.waitForFunction((t) => [...(window as any).whiteboard.items.values()].some((i: any) => i.text === t), text);
const linked = (p: Page) => p.waitForFunction(() => (window as any).whiteboard?.app.linked);
const read = (file: string) => JSON.parse(readFileSync(file, "utf8"));
const write = async (p: Page, x: number, y: number, text: string) => {
  // Beside the starts on an empty board, which come with the next picture.
  await p.waitForFunction(() => (window as any).whiteboard.app.ready && new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => done(true)))));
  await p.mouse.dblclick((await p.locator("#empty").isVisible()) ? 130 : x, y);
  await p.keyboard.type(text);
  await p.keyboard.press("Escape");
  await p.keyboard.press("Escape");
};
/** The words of what is in a file, once they are what they should be, or after four seconds whatever they are then. */
const saved = async (file: string, text: string) => {
  let now: string[] = [];
  for (let k = 0; k < 40 && now.join() !== text; k++) {
    if (k) await pause(100);
    now = existsSync(file) ? read(file).items.map((i: any) => i.text) : [];
  }
  return now;
};
const list = async (p: Page) => {
  await p.locator("#title").click();
  await p.locator("#pop .pages").waitFor();
};

/** All boards. */
const wall = async (p: Page) => {
  await p.locator("#board").focus();
  await p.keyboard.press("g");
  await p.locator("#wall .card").first().waitFor();
};

// Who gets in

test("a page from somewhere else can neither read nor draw, whatever it tries", async () => {
  const s = await start();
  await run(["draw", s.file], ["Secret plan"]);
  const evil = createServer((_, r) => r.setHeader("content-type", "text/html").end("<h1>Hello</h1>"));
  await new Promise<void>((done) => evil.listen(0, "127.0.0.1", done));
  const c = await b.newContext(), p = await c.newPage();
  // Not even with the right key: it is still a foreign page.
  for (const host of ["127.0.0.1", "localhost"]) {
    await p.goto(`http://${host}:${(evil.address() as { port: number }).port}`);
    const got = await p.evaluate(async ([base, id, key]) => {
      const out: Record<string, unknown> = {};
      const say = (r: Promise<Response>) => r.then(async (r) => `${r.type} ${r.status} ${await r.text().catch(() => "")}`, () => "refused");
      out.read = await say(fetch(`${base}/look?page=${id}`));
      out.keyed = await say(fetch(`${base}/chalk?page=${id}`, { method: "POST", headers: { "x-key": key!, "content-type": "application/json" }, body: "{}" }));
      out.blind = await say(fetch(`${base}/mcp`, { method: "POST", mode: "no-cors", body: "{}" }));
      out.stop = await say(fetch(`${base}/stop`, { method: "POST", mode: "no-cors" }));
      for (const [name, protocols] of [["live", undefined], ["liveKeyed", ["white", `key.${key}`]]] as const) {
        out[name] = await new Promise((done) => {
          const w = new WebSocket(`${base!.replace("http", "ws")}/ws?page=${id}&me=x&name=Evil`, protocols as string[] | undefined);
          w.onopen = () => w.send(JSON.stringify({ t: "change", n: 1, ops: [{ add: { id: "evil", kind: "box", text: "Evil" } }] }));
          w.onmessage = (e) => done(`got ${String(e.data).slice(0, 40)}`);
          w.onclose = () => done("refused");
        });
      }
      out.picture = await new Promise((done) => {
        const i = new Image();
        i.onload = () => done("loaded");
        i.onerror = () => done("refused");
        i.src = `${base}/export.png?page=${id}`;
      });
      return out;
    }, [s.base, s.address.split("/p/")[1]!, s.key]);
    assert.deepEqual(got, { read: "refused", keyed: "refused", blind: "opaque 0 ", stop: "opaque 0 ", live: "refused", liveKeyed: "refused", picture: "refused" });
  }
  evil.close();
  assert.equal((await run(["look", s.file])).out, "# Web shop\nSecret plan\n");
});

test("somebody else on this computer, without the key, gets nothing, and an address opens the board once", async () => {
  const s = await start();
  const id = s.address.split("/p/")[1]!;
  for (const [path, method] of [["/ws", "GET"], ["/list", "GET"], ["/look", "GET"], ["/chalk", "POST"], ["/open", "POST"], ["/ticket", "POST"], ["/stop", "POST"], ["/agent", "POST"], ["/mcp", "POST"], ["/files/a.png", "GET"], ["/export.svg", "GET"], ["/version", "GET"], ["/trash", "POST"], ["/voice", "GET"], ["/lines", "GET"], ["/agent/here", "GET"], ["/trash/empty", "POST"], ["/frameworks", "GET"], ["/frameworks/board", "GET"], ["/frameworks/start", "POST"], ["/frameworks/save", "POST"]] as const) {
    for (const key of ["", "0".repeat(48)]) {
      const r = await fetch(`${s.base}${path}?page=${id}`, { method, headers: { "x-key": key } });
      assert.equal(r.status, 401, `${method} ${path}`);
    }
  }
  // A program could send any Origin it likes, but a browser says the truth, and a wrong one is refused with the key too.
  assert.equal((await fetch(`${s.base}/list?page=${id}`, { headers: { "x-key": s.key, origin: "http://127.0.0.1:1" } })).status, 403);
  if (process.platform !== "win32") {
    assert.equal(statSync(join(s.env.WHITE_DATA!, "running.json")).mode & 0o777, 0o600);
    assert.equal(statSync(s.env.WHITE_DATA!).mode & 0o777, 0o700);
  }
  // What `ps` shows of the browser is this address. It is used up when the page is open.
  const ticket = await (await s.ask("/ticket", { method: "POST" })).text();
  const p = await (await b.newContext()).newPage();
  await p.goto(`${s.address}#t=${ticket}`);
  await linked(p);
  assert.equal(p.url(), s.address);
  const q = await (await b.newContext()).newPage();
  await q.goto(`${s.address}#t=${ticket}`);
  await q.locator("#locked h1").waitFor();
  assert.equal(await q.evaluate(() => (window as any).whiteboard.items.size), 0);
  assert.ok(!(await q.content()).includes(s.key));
});

test("no name leads out of a project, and links that do are not followed", async () => {
  const env = ownFolders(), repo = realpathSync(mkdtempSync(join(tmpdir(), "white-repo-")));
  mkdirSync(join(repo, ".white"));
  const outside = newFile("outside.board.json");
  writeFileSync(outside, JSON.stringify({ format: "board 1", id: "outside-1", title: "Outside", items: [], chat: [] }));
  symlinkSync(outside, join(repo, ".white/inviting.board.json"));
  writeFileSync(join(repo, ".white/odd.board.json"), JSON.stringify({ format: "board 1", id: "../../../evil", title: "Odd", items: [], chat: [] }));
  const s = await start(join(repo, ".white/plan.board.json"), undefined, [], env, true);
  const a = await overStdio(null, "codex", env, [], repo);
  for (const name of ["../../escape", "/etc/hosts", "..", ".hidden"]) {
    const r = await a.call("draw", { page: name, new: true, lines: `In ${name}` });
    assert.ok(!r.wrong, r.text);
  }
  await pause(500);
  const made = readdirSync(join(repo, ".white")).sort();
  assert.deepEqual(made, ["Board.board.json", "escape.board.json", "etc hosts.board.json", "hidden.board.json", "inviting.board.json", "odd.board.json"]);
  assert.deepEqual(readdirSync(repo), [".white"]);
  assert.equal(existsSync(join(dirname(repo), "escape.board.json")), false);
  const titles = (await (await s.ask("/list")).json()).projects.flatMap((x: any) => x.pages).map((x: any) => x.title);
  assert.ok(titles.includes("Odd") && !titles.includes("Outside"), `${titles}`);
  const missing = await a.call("look", { page: "Inviting" });
  assert.match(missing.text, /There is no page "Inviting"\. Pages here: /);
  const kept = join(s.env.WHITE_DATA!, "pages");
  assert.ok(!existsSync(kept) || readdirSync(kept).every((n) => /^[a-z0-9-]+$/.test(n)));
  await a.close();
});

// One program

test("eight starts at once end in one White, and it stops when it is told to", async () => {
  const env = ownFolders(), file = newFile("plan.board.json");
  const all = await Promise.all(Array.from({ length: 8 }, () => run([file, "--no-open"], [], 0, env)));
  const ports = new Set(all.map((r) => r.out.match(/127\.0\.0\.1:(\d+)/)?.[1]));
  assert.ok(all.every((r) => r.code === 0) && ports.size === 1, JSON.stringify(all));
  assert.match(spawnSync(program, ["serve"], { env, encoding: "utf8" }).stderr, /running already/);
  const { pid } = note(env);
  process.kill(pid, 0);
  assert.equal((await run(["stop"], [], 0, env)).code, 0);
  assert.throws(() => process.kill(pid, 0));
  assert.match((await run(["stop"], [], 0, env)).out, /not running/);
  // Told to stop right after eight came at once: none of the slower ones takes its place.
  for (let k = 0; k < 6; k++) {
    await Promise.all(Array.from({ length: 8 }, () => run([file, "--no-open"], [], 0, env)));
    assert.equal((await run(["stop"], [], 0, env)).code, 0);
    await pause(120);
    assert.match((await run(["stop"], [], 0, env)).out, /not running/);
  }
});

test("it ends by itself when nobody needs it any more, and not before", async () => {
  const env = { ...ownFolders(), WHITE_IDLE: "2" };
  const s = await start(newFile(), undefined, [], env);
  const p = await open(b, s.address);
  await pause(4500);
  assert.equal(s.child.exitCode, null, "a tab is open");
  await write(p, 700, 400, "Before the end");
  await p.context().close();
  await pause(4500);
  assert.equal(s.child.exitCode, 0);
  assert.equal(read(s.file).items[0].text, "Before the end");
});

test("a newer version takes over: tabs and a waiting agent go on, and nothing is lost", async () => {
  const env = ownFolders();
  const s = await start(newFile(), undefined, [], { ...env, WHITE_STAMP: "0.1.9 5" });
  const p = await open(b, s.address);
  const a = await overStdio(s.file, "claude-code", { ...env, WHITE_STAMP: "0.1.10 1" });
  // The agent is of the newer version, so its first call already brings the new program.
  const old = note(env).pid;
  await write(p, 700, 400, "Just before");
  assert.match((await a.call("look")).text, /Just before/);
  const now = note(env);
  assert.notEqual(now.pid, old);
  assert.deepEqual([now.port, now.key], [Number(new URL(s.base).port), s.key]);
  await linked(p);
  const waiting = a.call("wait", { seconds: 30 });
  await pause(300);
  await run(["look", s.file], [], 0, { ...env, WHITE_STAMP: "0.2.0 1" });
  assert.notEqual(note(env).pid, now.pid);
  await linked(p);
  await write(p, 700, 600, "And after");
  assert.match((await waiting).text, /added And after/);
  // An older one that is started later leaves the newer one alone.
  await run(["look", s.file], [], 0, { ...env, WHITE_STAMP: "0.1.0 9" });
  assert.deepEqual((await run(["look", s.file], [], 0, env)).out.split("\n").slice(1, 3).sort(), ["And after [text]", "Just before [text]"]);
  await a.close();
  await run(["stop"], [], 0, { ...env, WHITE_STAMP: "0.1.0 9" });
});

test("killed in the middle, an agent's next call starts it again, on the same page", async () => {
  const env = ownFolders(), s = await start(newFile(), undefined, [], env);
  const a = await overStdio(s.file, "codex", env);
  await a.call("draw", { lines: "One -> Two" });
  await a.call("draw", { lines: "Three", page: "Second page", new: true });
  await pause(150);
  s.child.kill("SIGKILL");
  await pause(100);
  const r = await a.call("draw", { lines: "Three -> Four" });
  assert.match(r.text, /1 new item, 1 new arrow\.\n--- \[page Second page, project /);
  assert.match((await a.call("look", { page: "Web shop" })).text, /One -> Two/);
  await a.close();
  await run(["stop"], [], 0, env);
});

// Files that others change

test("git or an editor changes the file while somebody works on the board: both changes are there", async () => {
  const s = await start(newFile("plan.board.json"));
  await run(["draw", s.file], ["# Plan", "API [red]", "Web", "Old"]);
  const p = await open(b, s.address), a = await overHttp(s.address);
  await a.call("look");
  await pause(500);
  const file = read(s.file), item = (t: string) => file.items.find((i: any) => i.text === t);
  item("API").text = "API v2";
  file.items = file.items.filter((i: any) => i.text !== "Old");
  file.items.push({ ...item("Web"), id: "from-git", text: "From git", x: 900, y: 900 });
  // At the same moment somebody drags the same box that git renames.
  const at = await spot(p, "api");
  await p.mouse.move(at.x, at.y);
  await p.mouse.down();
  await p.mouse.move(at.x + 80, at.y - 120, { steps: 4 });
  writeFileSync(s.file, JSON.stringify(file, null, 1));
  await p.mouse.move(at.x + 90, at.y - 130, { steps: 4 });
  await p.mouse.up();
  await write(p, 300, 700, "Mine");
  await has(p, "From git");
  await pause(1500);
  assert.deepEqual(await words(p), ["API v2", "From git", "Mine", "Web"]);
  const now = read(s.file);
  assert.deepEqual(now.items.map((i: any) => i.text).sort(), ["API v2", "From git", "Mine", "Web"]);
  assert.notEqual(now.items.find((i: any) => i.text === "API v2").x, item("API v2").x);
  // The agent hears of it like of any other change.
  const heard = (await a.call("look")).text;
  assert.match(heard, /Another program added From git/);
  assert.match(heard, /changed "API v2": moved it to .*, changed the words from "API" to "API v2"/);
});

test("where both changed the same words, the board's stay and the other version is kept", async () => {
  const s = await start(newFile("plan.board.json"));
  await run(["draw", s.file], ["Price"]);
  const p = await open(b, s.address);
  await pause(500);
  const file = read(s.file);
  file.items[0].text = "Price 10";
  // The program does not get to look at the file in between.
  s.child.kill("SIGSTOP");
  writeFileSync(s.file, JSON.stringify(file));
  const at = await spot(p, "price");
  await p.mouse.dblclick(at.x, at.y);
  await p.keyboard.press("ControlOrMeta+a");
  await p.keyboard.type("Price 20");
  await p.keyboard.press("Escape");
  s.child.kill("SIGCONT");
  await p.getByText("Yours stayed").waitFor();
  assert.deepEqual(await saved(s.file, "Price 20"), ["Price 20"]);
  const { versions } = await (await s.ask("/versions")).json();
  const other = versions.find((v: any) => v.why === "outside");
  assert.equal((await (await s.ask(`/version?at=${other.at}`)).json()).items[0].text, "Price 10");
});

test("a real git merge conflict: nothing is written over it, work goes on, and survives a crash", async () => {
  const env = ownFolders(), repo = realpathSync(mkdtempSync(join(tmpdir(), "white-repo-"))), file = join(repo, "plan.board.json");
  const git = (...words: string[]) => spawnSync("git", ["-c", "user.name=T", "-c", "user.email=t@example.com", ...words], { cwd: repo, encoding: "utf8" });
  let s = await start(file, undefined, [], env);
  await run(["draw", file], ["# Plan", "Price"]);
  await pause(500);
  git("init", "-b", "main");
  git("add", ".");
  git("commit", "-m", "one");
  const change = (text: string) => writeFileSync(file, readFileSync(file, "utf8").replace(/"text": "Price[^"]*"/, `"text": "${text}"`));
  git("checkout", "-b", "other");
  change("Price 10");
  git("commit", "-am", "two");
  git("checkout", "main");
  change("Price 20");
  git("commit", "-am", "three");
  const p = await open(b, s.address);
  await has(p, "Price 20");
  assert.match(git("merge", "other").stdout, /CONFLICT/);
  const marks = readFileSync(file, "utf8");
  assert.match(marks, /<<<<<<< /);
  await p.waitForFunction(() => /two versions meet/.test((window as any).whiteboard.app.trouble?.text ?? ""));
  await write(p, 300, 700, "Written meanwhile");
  await pause(700);
  assert.equal(readFileSync(file, "utf8"), marks, "the file with the marks is left alone");
  s.child.kill("SIGKILL");
  await pause(100);
  // It cannot be opened now, and says why.
  const refused = await run([file, "--no-open"], [], 0, env);
  assert.equal(refused.code, 1, JSON.stringify(refused));
  assert.match(refused.out, /two versions meet in it that git could not join/);
  git("checkout", "--theirs", "plan.board.json");
  await run([file, "--no-open"], [], 0, env);
  await pause(600);
  const texts = read(file).items.map((i: any) => i.text).sort();
  assert.deepEqual(texts, ["Price 10", "Written meanwhile"]);
  await run(["stop"], [], 0, env);
});

test("a file that is moved is followed, and one that is removed comes back only with a change", async () => {
  const env = ownFolders(), repo = realpathSync(mkdtempSync(join(tmpdir(), "white-repo-")));
  mkdirSync(join(repo, ".white"));
  const file = join(repo, ".white/plan.board.json"), s = await start(file, undefined, [], env);
  await run(["draw", file], ["Here"]);
  const p = await open(b, s.address);
  await pause(400);
  // Windows is not asked which file it is, so there a file with a new name is one that is gone.
  const name = process.platform === "win32" ? "plan.board.json" : "renamed.board.json", there = join(repo, ".white", name);
  // A copy that says the same is never taken for it.
  const copy = join(repo, ".white/a copy.board.json"), before = readFileSync(file);
  writeFileSync(copy, before);
  if (there !== file) renameSync(file, there);
  await p.waitForFunction((name) => (window as any).whiteboard.app.file.endsWith(name), name);
  await write(p, 300, 700, "Still here");
  await pause(400);
  assert.deepEqual(readdirSync(join(repo, ".white")).filter((n) => !n.includes(".tmp-")), ["a copy.board.json", name]);
  rmSync(there);
  await p.waitForFunction(() => /moved or removed/.test((window as any).whiteboard.app.trouble?.text ?? ""));
  await pause(1200);
  assert.deepEqual(readdirSync(join(repo, ".white")).filter((n) => !n.includes(".tmp-")), ["a copy.board.json"]);
  await write(p, 300, 500, "Back again");
  await pause(500);
  assert.equal(read(there).items.length, 3);
  assert.ok(readFileSync(copy).equals(before));
});

test("a board from before pages opens, and looking at it changes no byte", async () => {
  const file = newFile("old.json");
  const old = readFileSync(new URL("../../bench/shop.board.json", import.meta.url));
  writeFileSync(file, old);
  const s = await start(file);
  const p = await open(b, s.address);
  await has(p, "Order queue");
  await pause(1300);
  await s.stop();
  assert.ok(readFileSync(file).equals(old));
});

// Pages

test("a new board is one click, gets its file from its name, and the list finds everything", async () => {
  const env = ownFolders(), s = await start(newFile("shop.board.json"), undefined, [], env);
  await run(["draw", s.file], ["# Shop", "! Slow at noon", "Orders"]);
  const p = await open(b, s.address);
  await pause(300);
  await list(p);
  await p.getByRole("button", { name: "New board" }).click();
  await p.waitForURL((u) => u.pathname.startsWith("/p/") && !s.address.endsWith(u.pathname));
  await linked(p);
  assert.equal(existsSync(env.WHITE_HOME!), false, "nothing is written for an empty board");
  await write(p, 700, 400, "Beach or mountains");
  await list(p);
  // The name is selected already: just type.
  await p.keyboard.type("Holiday: summer / autumn");
  await p.keyboard.press("Enter");
  await p.waitForFunction(() => document.title === "Holiday: summer / autumn");
  const file = join(env.WHITE_HOME!, "Holiday summer autumn", "Holiday summer autumn.board.json");
  for (let k = 0; k < 30 && !existsSync(file); k++) await pause(100);
  assert.deepEqual(readdirSync(env.WHITE_HOME!), ["Holiday summer autumn"]);
  assert.deepEqual(await saved(file, "Beach or mountains"), ["Beach or mountains"]);
  await wall(p);
  await p.getByPlaceholder("Search all boards").fill("noon");
  await p.getByRole("button", { name: /Slow at noon/ }).click();
  await p.waitForURL(s.address);
  await p.waitForFunction(() => (window as any).whiteboard.selection.size === 1);
  assert.ok(await p.locator("#back").isVisible());
  await p.locator("#back").click();
  await p.waitForFunction(() => document.title.startsWith("Holiday"));
  assert.match(await p.locator("#title").textContent() ?? "", /^Holiday/);
  // Started with nothing, White shows the last board.
  const out = (await run(["--no-open"], [], 0, env)).out;
  assert.match(out, /^Holiday: summer \/ autumn, kept in /);
});

test("two new boards after each other are two boards, also when the first has got its name", async () => {
  const env = ownFolders(), s = await start(newFile(), undefined, [], env), p = await open(b, s.address);
  for (const name of ["Holiday", "Water"]) {
    const before = p.url();
    await list(p);
    await p.getByRole("button", { name: "New board" }).click();
    await p.waitForURL((u) => u.href !== before);
    await linked(p);
    await list(p);
    await p.keyboard.type(name);
    await p.keyboard.press("Enter");
    await p.waitForFunction((t) => document.title === t, name);
    await write(p, 700, 400, `${name} idea`);
    await pause(400);
  }
  for (const name of ["Holiday", "Water"]) {
    // The folder follows the name a moment later.
    assert.deepEqual(await saved(join(env.WHITE_HOME!, name, `${name}.board.json`), `${name} idea`), [`${name} idea`]);
  }
  assert.equal(existsSync(join(env.WHITE_HOME!, "New board")), false);
  // The same name in capitals is no second board, also on a disk that does not tell the two apart.
  await list(p);
  await p.locator("#pop input.name").fill("WATER");
  await p.keyboard.press("Enter");
  await p.waitForFunction(() => document.title === "WATER");
  let there: string[] = [];
  for (let k = 0; k < 40 && !there.includes("WATER"); k++) await pause(100), there = readdirSync(env.WHITE_HOME!);
  assert.deepEqual(there.filter((f) => /water/i.test(f)), ["WATER"]);
  assert.deepEqual(readdirSync(join(env.WHITE_HOME!, "WATER")).filter((f) => f.endsWith(".json")), ["WATER.board.json"]);
});

test("emptying the trash says how much it is, asks once, and takes only what was shown", async () => {
  const env = ownFolders(), s = await start(newFile("stay.board.json"), undefined, [], env), p = await open(b, s.address);
  for (const name of ["Old one", "Older one", "Late one"]) {
    mkdirSync(join(env.WHITE_HOME!, name), { recursive: true });
    assert.equal((await run(["draw", join(env.WHITE_HOME!, name, `${name}.board.json`)], [`# ${name}`, "Something"], 0, env)).code, 0);
  }
  const throwAway = async (name: string) => {
    const { page } = await (await s.ask("/open", { body: { path: join(env.WHITE_HOME!, name, `${name}.board.json`) }, page: null })).json() as { page: string };
    assert.equal((await s.ask("/trash", { method: "POST", page })).status, 200);
  };
  await throwAway("Old one");
  await throwAway("Older one");
  const show = async () => {
    await wall(p);
    await p.getByRole("button", { name: /^Trash \(/ }).click();
    await p.getByRole("heading", { name: "Trash" }).waitFor();
  };
  await show();
  assert.match(await p.locator("#pop").textContent() ?? "", /Empty trash2 boards, \d+ (bytes|KB)/);
  await p.getByRole("button", { name: /^Empty trash/ }).click();
  assert.match(await p.getByRole("alert").textContent() ?? "", /^Delete 2 boards for good\? This cannot be undone\.$/);
  // Enter right after that is the harmless one.
  await p.keyboard.press("Enter");
  assert.equal((await (await s.ask("/trash")).json()).length, 2);
  await p.getByRole("button", { name: /^Empty trash/ }).click();
  await throwAway("Late one");
  await p.getByRole("button", { name: "Delete", exact: true }).click();
  await p.getByText(/^2 boards deleted, \d+ (bytes|KB) freed\.$/).waitFor();
  assert.deepEqual((await (await s.ask("/trash")).json()).map((t: any) => t.title), ["Late one"]);
});

test("the trash gives a board back, and an earlier version can be looked at and gone back to", async () => {
  const s = await start(newFile("shop.board.json"));
  await run(["draw", s.file], ["# Shop", "First"]);
  const p = await open(b, s.address);
  await pause(400);
  await run(["draw", s.file], ["Second", "remove First"]);
  await has(p, "Second");
  await pause(400);
  await list(p);
  await p.getByRole("button", { name: "Earlier versions" }).click();
  await p.getByRole("heading", { name: "Earlier versions" }).waitFor();
  await p.locator("#pop .row").first().click();
  await has(p, "First");
  assert.deepEqual(await words(p), ["First"]);
  await p.getByRole("button", { name: "Close" }).click();
  assert.deepEqual(await words(p), ["Second"]);
  await list(p);
  await p.getByRole("button", { name: "Earlier versions" }).click();
  await p.getByRole("heading", { name: "Earlier versions" }).waitFor();
  await p.locator("#pop .row").first().click();
  await p.getByRole("button", { name: "Go back to this" }).click();
  await has(p, "First");
  await p.locator("#board").focus();
  await p.keyboard.press("ControlOrMeta+z");
  await has(p, "Second");
  assert.deepEqual(await words(p), ["Second"]);
  await list(p);
  await p.locator(".add").click();
  await p.waitForFunction(() => document.title === "New page");
  await linked(p);
  await write(p, 700, 400, "Page two");
  await list(p);
  await p.getByRole("button", { name: "Move Shop to the trash" }).click();
  await p.getByRole("button", { name: "Put it back" }).waitFor();
  assert.equal(existsSync(s.file), false);
  await p.getByRole("button", { name: "Put it back" }).click();
  for (let k = 0; k < 30 && !existsSync(s.file); k++) await pause(100);
  assert.equal(read(s.file).items[0].text, "Second");
});

test("what somebody did can still be undone after a restart", async () => {
  const env = ownFolders();
  let s = await start(newFile(), undefined, [], env);
  const p = await open(b, s.address);
  await write(p, 500, 400, "One");
  await write(p, 700, 500, "Two");
  await pause(500);
  const port = Number(new URL(s.base).port);
  await s.stop();
  s = await start(s.file, port, [], env);
  const q = await p.context().newPage();
  await enter(q, s.address);
  await linked(q);
  await q.keyboard.press("ControlOrMeta+z");
  await q.waitForFunction(() => (window as any).whiteboard.items.size === 1);
  assert.deepEqual(await words(q), ["One"]);
});

test("one file is one page, whatever way leads to it", async () => {
  const env = ownFolders(), place = realpathSync(mkdtempSync(join(tmpdir(), "white-real-")));
  mkdirSync(join(place, "boards/Shop"), { recursive: true });
  symlinkSync(place, `${place}-link`);
  env.WHITE_HOME = `${place}-link/boards`;
  const file = join(place, "boards/Shop/Shop.board.json"), s = await start(file, undefined, [], env);
  const p = await open(b, s.address);
  await run(["draw", `${place}-link/boards/Shop/Shop.board.json`], ["One"], 0, env);
  await run(["draw", file], ["Two"], 0, env);
  await write(p, 700, 500, "Three");
  await pause(1300);
  const all = await (await s.ask("/list")).json();
  assert.deepEqual(all.projects.map((x: any) => x.pages.map((y: any) => [y.title, y.items])), [[["Shop", 3]]]);
  assert.equal(await p.locator("#notes p").count(), 0, "nobody else changed the file");
});

// Agents and pages

test("two agents work on two pages, and a person who looks elsewhere moves neither", async () => {
  const env = ownFolders(), repo = realpathSync(mkdtempSync(join(tmpdir(), "white-repo-")));
  mkdirSync(join(repo, ".white"));
  const s = await start(join(repo, ".white/plan.board.json"), undefined, [], env);
  const p = await open(b, s.address);
  const [claude, codex] = [await overStdio(null, "claude-code", env, [], join(repo)), await overStdio(null, "codex", env, [], repo)];
  assert.match((await claude.call("draw", { lines: "# Plan\nAPI -> Orders" })).text, /\[page Plan, project white-repo-/);
  const typo = await codex.call("draw", { page: "Bakend", lines: "X" });
  assert.ok(typo.wrong);
  assert.match(typo.text, /There is no page "Bakend"\. Pages here: "Plan"\. To make it here, add new: true\./);
  assert.match((await codex.call("draw", { page: "Backend", new: true, lines: "Worker" })).text, /\[page Backend, /);
  // The person goes to another board altogether.
  await list(p);
  await p.getByRole("button", { name: "New board" }).click();
  await p.waitForFunction(() => document.title === "New board");
  await linked(p);
  assert.match((await claude.call("draw", { lines: "Orders -> Mail" })).text, /\[page Plan, /);
  assert.match((await codex.call("look")).text, /^# Backend\nWorker\n--- \[page Backend, /);
  // Its name stands there, with where it is.
  const line = p.locator("#doing");
  await p.waitForFunction(() => /is on "/.test(document.querySelector("#doing")?.textContent ?? ""));
  assert.match(await line.textContent() ?? "", /(Claude is on "Plan"|Codex is on "Backend")/);
  // A line written here fetches the one that listens.
  const waiting = claude.call("wait", { seconds: 20 });
  await pause(1300);
  await p.click("#ask");
  await p.locator("#say").fill("Come and help with this one");
  await p.keyboard.press("Enter");
  const heard = (await waiting).text;
  assert.match(heard, /They took you to the page "New board"/);
  assert.match(heard, /Person: Come and help with this one/);
  assert.match((await claude.call("draw", { lines: "Helping" })).text, /\[page New board\]/);
  await has(p, "Helping");
  await claude.close();
  await codex.close();
  await run(["stop"], [], 0, env);
});

test("boards about a folder are found again from inside it, and can be kept in it", async () => {
  const env = ownFolders(), work = realpathSync(mkdtempSync(join(tmpdir(), "white-work-")));
  mkdirSync(join(work, "src"));
  await run([work, "--no-open"], [], 0, env);
  const a = await overStdio(null, "claude-code", env, [], join(work, "src"));
  assert.match((await a.call("draw", { lines: "Core" })).text, new RegExp(`\\[page ${basename(work)}\\]`));
  assert.deepEqual(readdirSync(work), ["src"], "nothing is put into somebody's folder by itself");
  await a.close();
  const other = realpathSync(mkdtempSync(join(tmpdir(), "white-work-")));
  await run([other, "--here", "--no-open"], [], 0, env);
  const c = await overStdio(null, "codex", env, [], other);
  await c.call("draw", { lines: "Kept here" });
  await pause(400);
  assert.equal(readdirSync(join(other, ".white")).length, 1);
  await c.close();
  await run(["stop"], [], 0, env);
});

test("looking at a file, or asking for the forms, leaves nothing behind on the computer", async () => {
  const env = ownFolders(false), file = newFile("plan.board.json");
  writeFileSync(file, JSON.stringify({ format: "board 1", title: "Plan", items: [{ id: "a", kind: "box", text: "Start" }], chat: [] }));
  assert.equal((await run(["look", file], [], 0, env)).out, "# Plan\nStart\n");
  assert.equal((await run(["frameworks", "swot"], [], 0, env)).code, 0);
  assert.match((await run(["stop"], [], 0, env)).out, /not running/);
  assert.ok(!existsSync(env.WHITE_DATA!) && !existsSync(env.WHITE_HOME!));
});

test("White opens the board one had, and a tab from before goes on by itself", async () => {
  const env = ownFolders(), s = await start(newFile("last.board.json"), undefined, [], env), p = await open(b, s.address);
  await write(p, 500, 400, "Before");
  await pause(500);
  const port = new URL(s.base).port;
  await run(["stop"], [], 0, env);
  await p.waitForFunction(() => !(window as any).whiteboard.app.linked);
  await write(p, 700, 300, "While it was away");
  const again = await run(["--no-open", "--port", port], [], 0, env);
  const address = again.out.match(/http\S+/)![0];
  assert.ok(address.startsWith(s.address), again.out);
  // Whatever tab opens that address brings the key for all of them.
  const q = await p.context().newPage();
  await enter(q, address);
  await linked(p);
  await has(q, "While it was away");
  assert.deepEqual(await words(p), ["Before", "While it was away"]);
});

test("a board that nobody has open is let go of and comes back as it was", async () => {
  const env = { ...ownFolders(), WHITE_REST: "1" };
  const s = await start(newFile("rest.board.json"), undefined, [], env), p = await open(b, s.address);
  await write(p, 500, 400, "One");
  await write(p, 700, 500, "Two");
  const other = (await (await s.ask("/new", { body: {} })).json()).page;
  const run1 = await p.evaluate(() => (window as any).whiteboard.items.size);
  await pause(2500);
  // A tab keeps it open, however quiet it is.
  await write(p, 300, 500, "Three");
  await p.goto(`${s.base}/p/${other}`);
  await linked(p);
  const kept = async () => (await (await s.ask("/hello")).json()).boards as number;
  assert.equal(await kept(), 2);
  // Nobody is there now. It is changed by another program, which White only sees when it reads the file again.
  for (let k = 0; k < 60 && await kept() > 1; k++) await pause(100);
  assert.equal(await kept(), 1);
  const file = read(s.file);
  file.items.find((i: { text: string }) => i.text === "One").text = "Uno";
  writeFileSync(s.file, JSON.stringify(file));
  await p.goto(s.address);
  await linked(p);
  assert.deepEqual([run1, await words(p)], [2, ["Three", "Two", "Uno"]]);
  await p.goto(`${s.base}/p/${other}`);
  await linked(p);
  await pause(3500);
  await p.goto(s.address);
  await linked(p);
  // What was done can still be undone. (The change from outside was not one of theirs.)
  assert.deepEqual(await words(p), ["Three", "Two", "Uno"]);
  // An agent that works on it keeps it open as well.
  const a = await overStdio(s.file, "claude-code", env);
  await a.call("look");
  await p.goto(`${s.base}/p/${other}`);
  await pause(2500);
  assert.match((await a.call("draw", { lines: "Four" })).text, /1 new item/);
});

test("the trash says how big it is and is emptied only of what one was shown", async () => {
  const env = ownFolders(), folder = join(env.WHITE_HOME!, "Plans");
  mkdirSync(folder, { recursive: true });
  for (const t of ["First", "Second", "Third"]) writeFileSync(join(folder, `${t}.board.json`), JSON.stringify({ format: "board 1", title: t, items: [{ id: "a", kind: "box", text: `${t} thought` }], chat: [] }));
  const s = await start(join(folder, "Third.board.json"), undefined, [], env);
  const pages = (await (await s.ask("/list")).json()).projects[0].pages as { id: string; title: string }[];
  const ids = ["First", "Second"].map((t) => pages.find((p) => p.title === t)!.id);
  await s.ask("/trash", { page: ids[0]!, body: {} });
  const shown = await (await s.ask("/trash")).json() as { name: string; title: string; size: number }[];
  assert.ok(shown.length === 1 && shown[0]!.size > 150, JSON.stringify(shown));
  assert.equal((await (await s.ask("/list")).json()).trashSize, shown[0]!.size);
  // Something else goes into the trash while the question is on the screen.
  await s.ask("/trash", { page: ids[1]!, body: {} });
  assert.deepEqual(await (await s.ask("/trash/empty", { body: { names: [...shown.map((t) => t.name), "../pages", "..", "."] } })).json(), { gone: 1 });
  const left = await (await s.ask("/trash")).json() as { title: string; name: string }[];
  assert.deepEqual(left.map((t) => t.title), ["Second"]);
  assert.ok(existsSync(env.WHITE_DATA!) && !existsSync(join(env.WHITE_DATA!, "pages", ids[0]!)));
  assert.equal((await s.ask("/restore", { body: { name: left[0]!.name } })).status, 200);
});

// Frameworks

const form = (name: string, part: string) => `---\nname: ${name}\nkind: own\nuse: Plan ${name}\nwords: ${name.toLowerCase()}\n---\n# ${name}\n${part} (2+):\n  // Who?\n`;

test("frameworks come from the project of the page and from the person's own folder, wherever the agent was started", async () => {
  const env = ownFolders(), repo = mkdtempSync(join(realpathSync(tmpdir()), "white-forms-"));
  mkdirSync(join(repo, ".white/frameworks"), { recursive: true });
  mkdirSync(join(env.WHITE_HOME!, "frameworks"), { recursive: true });
  writeFileSync(join(repo, ".white/frameworks/launch.md"), form("Rocket launch", "Crew"));
  writeFileSync(join(env.WHITE_HOME!, "frameworks/picnic.md"), form("Picnic", "Guests"));
  // Shared frameworks alone do not mean that private boards belong into the repository.
  const opened = await run([repo, "--no-open"], [], 0, env);
  assert.equal(opened.code, 0, opened.out);
  const claude = await overStdio(null, "claude-code", env, [], repo);
  assert.match((await claude.call("look", { framework: "rocket launch" })).text, /^Rocket launch: Plan Rocket launch\.[^]*\nCrew:\n/);
  assert.match((await claude.call("draw", { lines: "# Rocket launch\nCrew:\n  Ana" })).text, /Rocket launch: 0 of 1 parts\. Needs more: Crew \(1 of 2\)\./);
  assert.match((await claude.call("look", { framework: "picnic" })).text, /^Picnic: /);
  assert.deepEqual(readdirSync(join(repo, ".white")), ["frameworks"]);
  const folders = readdirSync(env.WHITE_HOME!).sort();
  assert.equal(folders.length, 2);
  // The page knows its framework after a restart, also for an agent that never asked for it.
  await run(["stop"], [], 0, env);
  assert.match((await claude.call("look")).text, /Rocket launch: 0 of 1 parts/);
  const other = await overStdio(null, "codex-mcp-client", env, [], repo);
  assert.match((await other.call("draw", { lines: "Crew:\n  Ben" })).text, /Rocket launch: all 1 parts are there\./);
  // Another project sees the person's own, but not those of this one.
  const elsewhere = mkdtempSync(join(realpathSync(tmpdir()), "white-else-"));
  await run([elsewhere, "--no-open"], [], 0, env);
  const third = await overStdio(null, "claude-code", env, [], elsewhere);
  assert.doesNotMatch((await third.call("look", { framework: "rocket launch" })).text, /^Rocket launch: Plan/);
  assert.match((await third.call("look", { framework: "picnic" })).text, /^Picnic: /);
  // The folder with the person's own is no board, and does not become one for a folder of the same name.
  const same = join(elsewhere, "frameworks");
  mkdirSync(same);
  assert.equal((await run([same, "--no-open"], [], 0, env)).code, 0);
  await (await overStdio(null, "claude-code", env, [], same)).call("draw", { lines: "Here" });
  await run(["stop"], [], 0, env);
  assert.deepEqual(readdirSync(join(env.WHITE_HOME!, "frameworks")), ["picnic.md"]);
  // Kept in the repository once somebody says so.
  assert.equal((await run([repo, "--here", "--no-open"], [], 0, env)).code, 0);
  await (await overStdio(null, "claude-code", env, [], repo)).call("draw", { lines: "Shared idea" });
  await run(["stop"], [], 0, env);
  assert.equal(readdirSync(join(repo, ".white")).filter((f) => f.endsWith(".board.json")).length, 1);
});

test("the page can list frameworks, start one, and make one from a board, always for its own board", async () => {
  const s = await start(), p = await open(b, s.address);
  const all = await (await s.ask("/frameworks?find=strengths and weaknesses")).json();
  assert.equal(all.frameworks[0].key, "swot");
  const other = (await (await s.ask("/new", { body: {} })).json()).page;
  const made = await (await s.ask("/frameworks/start", { body: { key: "swot", me: "k", name: "Ana", x: 0, y: 0 } })).json();
  assert.equal(made.board.of, 6);
  assert.equal((await (await s.ask("/frameworks/board")).json()).key, "swot");
  await has(p, "Strengths");
  assert.equal(await (await s.ask("/frameworks/board", { page: other })).json(), null);
  const saved = await (await s.ask("/frameworks/save", { body: { name: "Our look" } })).json();
  assert.equal(saved.path, join(realpathSync(s.env.WHITE_HOME!), "frameworks/our-look.md"));
  assert.match((await run(["frameworks", "our look"], [], 0, s.env)).out, /^Our look: /);
  assert.equal(read(s.file).framework, "swot");
});

// Boxes inside boxes

test("an agent draws inside boxes, and all of it is there again after a restart, one level at a time", async () => {
  const s = await start(), a = await overStdio(s.file, "claude-code");
  const drawn = await a.call("draw", { lines: "# Shop\nCustomer -> Shop -> Bank\ninside Shop:\n  Cart -> Pay -> Bank\n  ! Cart is lost\n  inside Pay:\n    Check -> Book" });
  assert.match(drawn.text, /^Done: 8 new items, 5 new arrows\./);
  const closed = "# Shop\nCustomer -> Shop [5 inside, 1 open] -> Bank\nShop / Pay -> Bank\n";
  assert.ok((await a.call("look")).text.startsWith(closed), (await a.call("look")).text);
  assert.match((await a.call("look", { in: "Shop" })).text, /^# Shop\ninside Shop:\n  Cart -> Pay \[2 inside\]\n  ! Cart is lost\nShop \/ Pay -> Bank\n/);
  assert.match((await a.call("look", { level: 3 })).text, /inside Pay:\n    Check -> Book/);
  assert.match((await a.call("look", { in: "Bank / Nothing" })).text, /no item/);
  const [small, open, inner] = [await a.call("picture"), await a.call("picture", { level: 3 }), await a.call("picture", { of: "Pay" })].map((p) => p.text.match(/([\d.]+)x([\d.]+)\]/)!.slice(1).map(Number));
  assert.ok(open![0]! > small![0]! + 200 && open![1]! > small![1]! + 100, `${small} ${open}`);
  assert.ok(inner![0]! < small![0]!);
  // Every item is on its own line in the file and says where it lives.
  assert.equal(read(s.file).items.find((i: { text?: string }) => i.text === "Check").inside, "pay");
  await run(["stop"], [], 0, s.env);
  assert.ok((await a.call("look")).text.startsWith(closed));
  assert.match((await a.call("draw", { lines: "remove Shop" })).text, /page/);
  assert.equal((await a.call("look")).text.split("\n---")[0], "# Shop\nCustomer\nBank");
  for (let k = 0; k < 40 && read(s.file).items.length !== 2; k++) await pause(50);
  assert.equal(read(s.file).items.length, 2);
});

test("a file in which boxes are inside each other is put right, and the person is told", async () => {
  const file = newFile("round.board.json"), box = (id: string, inside?: string) => ({ id, kind: "box", text: id.toUpperCase(), x: 0, y: 0, w: 150, h: 66, ...(inside ? { inside } : {}) });
  writeFileSync(file, JSON.stringify({ format: "board 1", title: "Round", items: [box("a", "b"), box("b", "a"), box("c", "gone"), box("d", "a")], chat: [] }));
  const s = await start(file), p = await (await b.newContext()).newPage(), notes: string[] = [];
  p.on("websocket", (w) => w.on("framereceived", (f) => { const m = JSON.parse(String(f.payload)); if (m.t === "note") notes.push(m.text); }));
  await enter(p, s.address);
  await p.waitForFunction(() => (window as any).whiteboard?.app.linked);
  await pause(200);
  assert.match(notes[0] ?? "", /^A and C were in a box that is not there, or in themselves\. They are on the page now\.$/);
  assert.match((await run(["look", file, "--places"], [], 0, s.env)).out, /A \[2 inside, at/);
});

test("one that does not answer any more is ended by `stop`, and nothing that was saved is lost", { skip: process.platform === "win32" }, async () => {
  const s = await start();
  await run(["draw", s.file], ["Kept"]);
  assert.deepEqual(await saved(s.file, "Kept"), ["Kept"]);
  s.child.kill("SIGSTOP");
  const from = Date.now(), { out, code } = await run(["stop"], [], 0, s.env);
  assert.equal(code, 0);
  assert.match(out, /did not answer any more, so it was ended/);
  assert.ok(Date.now() - from < 9000);
  for (let k = 0; k < 20 && s.child.signalCode === null; k++) await pause(50);
  assert.equal(s.child.signalCode, "SIGKILL");
  // The next one starts as if nothing had been.
  assert.match((await run(["look", s.file], [], 0, s.env)).out, /Kept/);
});
