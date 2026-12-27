// A board that cannot be saved. Nobody may hear "Done" without hearing that too, and nothing of it may be lost.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import type { Browser } from "playwright-core";
import { browser, open, overStdio, ownFolders, pause, run, start, stopAll } from "./kit.ts";

let b: Browser;
const undo: (() => void)[] = [];
before(async () => (b = await browser()));
after(async () => (await stopAll(), undo.forEach((u) => u())));

const NOT = /^NOT SAVED\. This board is not being saved\. /;
const folder = (name: string) => realpathSync(mkdtempSync(join(tmpdir(), `white-${name}-`)));
const words = (file: string) => JSON.parse(readFileSync(file, "utf8")).items.map((i: any) => i.text).filter(Boolean).sort();
const until = async (what: () => boolean, why: string, ms = 9000) => {
  for (let k = 0; k < ms / 50; k++) if (what()) return; else await pause(50);
  assert.fail(why);
};
/** A file with a picture, open in a White of its own, with an agent on it. */
async function shop(at = folder("shop"), env = ownFolders()) {
  const file = join(at, "shop.board.json");
  mkdirSync(join(at, "shop.files"));
  writeFileSync(join(at, "shop.files/cat.png"), "cat");
  const s = await start(file, undefined, [], env);
  const first = await run(["draw", file], ["# Shop", "Bread -> Oven"], 0, env);
  assert.ok(first.code === 0 && !NOT.test(first.out), first.out);
  const agent = await overStdio(file, "claude-code", env), tool = async (name: string, args = {}) => (await agent.call(name, args)).text, draw = (lines: string) => tool("draw", { lines });
  return { at, file, env, s, draw, tool, copy: join(at, "shop (not saved).board.json") };
}
/** What a White of next year writes: one field that this one does not know. */
const newer = (file: string) => writeFileSync(file, readFileSync(file, "utf8").replace('"text": "Bread"', '"text": "Bread", "goal": "warm"'));

test("a newer White has written the file: everybody hears it, a copy lies beside it, and one goes on in a new board", async () => {
  const c = await shop(), p = await open(b, c.s.address), other = await open(b, c.s.address);
  newer(c.file);
  const theirs = readFileSync(c.file, "utf8");
  // The very first answer says it.
  const said = await c.draw("Oven -> Shelf");
  assert.match(said, NOT);
  assert.match(said, /A newer White has written its file\. .* kept in "shop \(not saved\)\.board\.json" beside it\. Update White.*"Save as a new board".*\n.*Done/s);
  const line = await run(["draw", c.file], ["Shelf -> Customer"], 0, c.env);
  assert.ok(line.code !== 0 && line.out.split("\n").some((l) => NOT.test(l)) && /not saved\.\s*$/.test(line.out), line.out);
  assert.match(await c.tool("say", { text: "Hello" }), NOT);
  assert.match(await c.tool("look"), NOT);
  assert.deepEqual([readFileSync(c.file, "utf8"), words(c.copy), readFileSync(join(c.at, "shop (not saved).files/cat.png"), "utf8")], [theirs, ["Bread", "Customer", "Oven", "Shelf"], "cat"]);
  const bar = p.locator("#unsaved");
  await bar.waitFor();
  assert.match(await bar.innerText(), /not being saved\. A newer White/);
  // On in a new board, with everybody.
  await bar.getByRole("button", { name: "Save as a new board" }).click();
  for (const q of [p, other]) {
    await q.waitForFunction(() => (window as any).whiteboard?.app.file?.endsWith("Shop 2.board.json") && (window as any).whiteboard.app.linked);
    assert.ok(await q.locator("#unsaved").isHidden());
  }
  const on = await c.draw("Customer -> Coin");
  assert.ok(!NOT.test(on) && /page Shop 2/.test(on), on);
  assert.deepEqual([words(join(c.at, "Shop 2.board.json")), readFileSync(c.file, "utf8"), existsSync(c.copy), existsSync(join(c.at, "Shop 2.files/cat.png"))], [["Bread", "Coin", "Customer", "Oven", "Shelf"], theirs, false, true]);
});

test("when the file can be read again, both come together and the copy goes, also after a new start", async () => {
  const c = await shop(), old = readFileSync(c.file, "utf8"), readable = old.replace('"text": "Bread"', '"text": "Rye bread"');
  newer(c.file);
  assert.match(await c.draw("Oven -> Shelf"), NOT);
  writeFileSync(c.file, readable);
  await until(() => words(c.file).join() === "Oven,Rye bread,Shelf" && !existsSync(c.copy), "both in the file");
  assert.ok(!NOT.test(await c.draw("Shelf -> Customer")));
  // The same, but White ends in between.
  writeFileSync(c.file, readFileSync(c.file, "utf8").replace('"text": "Oven"', '"text": "Oven", "goal": "hot"'));
  assert.match(await c.draw("Customer -> Coin"), NOT);
  assert.ok(existsSync(c.copy));
  assert.equal((await run(["stop"], [], 0, c.env)).code, 0);
  writeFileSync(c.file, readFileSync(c.file, "utf8").replace(', "goal": "hot"', ""));
  const again = await run(["draw", c.file], ["Coin -> Till"], 0, c.env);
  assert.equal(again.code, 0, again.out);
  assert.deepEqual([words(c.file), existsSync(c.copy)], [["Coin", "Customer", "Oven", "Rye bread", "Shelf", "Till"], false]);
});

test("a folder one may no longer write to: the copy lies among the boards, and all of it is saved as soon as one may", { skip: process.platform === "win32" || process.getuid?.() === 0 ? "needs file permissions" : false }, async () => {
  const c = await shop(), copy = join(c.env.WHITE_HOME!, "shop (not saved)/shop (not saved).board.json");
  chmodSync(c.at, 0o555);
  undo.push(() => chmodSync(c.at, 0o755));
  const said = await c.draw("Oven -> Shelf");
  assert.match(said, NOT);
  assert.ok(said.includes(`White may not write in ${c.at}. Everything on it is kept in "shop (not saved).board.json" in ${realpathSync(join(copy, ".."))}.`), said);
  assert.deepEqual([words(copy), words(c.file)], [["Bread", "Oven", "Shelf"], ["Bread", "Oven"]]);
  chmodSync(c.at, 0o755);
  await until(() => words(c.file).length === 3 && !existsSync(copy), "saved by itself");
  assert.deepEqual(readdirSync(c.env.WHITE_HOME!), []);
  assert.ok(!NOT.test(await c.draw("Shelf -> Customer")));
});

test("a file that was deleted is written again with the next change, and that is saved", async () => {
  const c = await shop();
  rmSync(c.file);
  const said = await c.draw("Oven -> Shelf");
  assert.ok(!NOT.test(said), said);
  assert.deepEqual(words(c.file), ["Bread", "Oven", "Shelf"]);
  // Also if the whole folder went.
  rmSync(c.at, { recursive: true });
  assert.ok(!NOT.test(await c.draw("Shelf -> Customer")));
  assert.deepEqual([words(c.file).length, readdirSync(c.at)], [4, ["shop.board.json"]]);
});

test("a full disk: White says so, does not end with it, and saves as soon as there is room", { skip: process.platform === "darwin" ? false : "makes a small disk with the tools of a Mac" }, async () => {
  const at = folder("disk"), image = join(at, "small.dmg"), disk = join(at, "disk");
  mkdirSync(disk);
  const disks = (...a: string[]) => spawnSync("hdiutil", a, { encoding: "utf8" });
  assert.equal(disks("create", "-size", "4m", "-fs", "HFS+", "-volname", "small", "-quiet", image).status, 0);
  assert.equal(disks("attach", image, "-nobrowse", "-quiet", "-mountpoint", disk).status, 0);
  undo.push(() => void disks("detach", disk, "-force", "-quiet"));
  const env = { ...ownFolders(), WHITE_HOME: join(disk, "boards"), WHITE_DATA: join(disk, "data") };
  mkdirSync(env.WHITE_DATA);
  writeFileSync(join(env.WHITE_DATA, "setup.json"), '{"done":true}');
  mkdirSync(join(disk, "work"));
  const c = await shop(join(disk, "work"), env);
  // Until nothing goes in any more, also no single small file.
  const full = () => {
    for (let size = 1 << 20, n = 0; size >= 512; n++) {
      try {
        writeFileSync(join(disk, `fill${n}`), Buffer.alloc(size));
      } catch { size >>= 1; }
    }
  };
  const room = () => readdirSync(disk).filter((f) => f.startsWith("fill")).forEach((f) => rmSync(join(disk, f)));
  full();
  const lines = Array.from({ length: 300 }, (_, k) => `Loaf number ${k} with quite a long name -> Shelf`).join("\n");
  const said = await c.draw(lines);
  assert.match(said, NOT);
  assert.match(said, /The disk is full\. What is new is only in the memory of White, so leave White running/);
  const stop = await run(["stop"], [], 0, env);
  assert.ok(stop.code !== 0 && /White goes on, because this would be lost:\n"Shop": The disk is full/.test(stop.out), stop.out);
  assert.match(stop.out, /To end it all the same, and lose that: white stop --anyway/);
  const pid = () => JSON.parse(readFileSync(join(env.WHITE_DATA, "running.json"), "utf8")).pid as number;
  const alive = (n: number) => { try { process.kill(n, 0); return true; } catch { return false; } };
  // One Ctrl+C asks, like `white stop`.
  process.kill(pid(), "SIGINT");
  await pause(700);
  assert.ok(alive(pid()));
  assert.deepEqual(words(c.file), ["Bread", "Oven"], "the file from before is whole");
  room();
  await until(() => words(c.file).length === 303, "saved by itself");
  assert.equal((await run(["stop"], [], 0, env)).code, 0);
  assert.deepEqual(readdirSync(c.at).sort(), ["shop.board.json", "shop.files"]);
  // Whoever wants to end it can: with a word more, with a second Ctrl+C, and the system at once.
  const ways: [string, (n: number) => Promise<unknown>][] = [
    ["--anyway", () => run(["stop", "--anyway"], [], 0, env)],
    ["Ctrl+C twice", async (n) => { process.kill(n, "SIGINT"); await pause(500); assert.ok(alive(n)); process.kill(n, "SIGINT"); }],
    ["the system", async (n) => process.kill(n, "SIGTERM")],
  ];
  for (const [name, end] of ways) {
    assert.equal((await run(["draw", c.file], ["Bread -> Oven"], 0, env)).code, 0);
    const n = pid();
    full();
    const { out } = await run(["draw", c.file], lines.replaceAll("Loaf", "Roll").split("\n"), 0, env);
    assert.match(out, /^NOT SAVED.* only in the memory/m, `${name}: ${out}`);
    const from = Date.now();
    await end(n);
    await until(() => !alive(n), name, 7000);
    assert.ok(Date.now() - from < 6500, name);
    assert.equal(words(c.file).length, 303, name);
    room();
  }
});
