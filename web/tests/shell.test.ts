// White in a window of its own on a Mac: what the page does there, and the window itself, tried behind all others.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import type { Browser } from "playwright-core";
import { browser, newFile, ownFolders, program, run, start, stopAll } from "./kit.ts";

let b: Browser;
before(async () => (b = await browser()));
after(stopAll);

test("the page leaves room for the buttons of the window, and its strip and menu work", async () => {
  const s = await start(newFile("shell.board.json")), p = await (await b.newContext({ viewport: { width: 1000, height: 700 } })).newPage();
  // What the window says before anything of the page runs.
  await p.addInitScript(() => {
    Object.assign(window, { shell: "mac", said: [], ipc: { postMessage: (w: string) => (window as any).said.push(w) } });
    Object.defineProperty(navigator, "mediaDevices", { value: undefined });
    for (const n of ["SpeechRecognition", "webkitSpeechRecognition"]) Object.defineProperty(window, n, { value: undefined });
  });
  await p.goto((await run([s.file, "--no-open"], [], 0, s.env)).out.match(/http\S+/)![0]);
  await p.waitForFunction(() => (window as any).whiteboard?.app.ready);
  assert.ok((await p.locator("#logo").boundingBox())!.x >= 90);
  await p.evaluate(() => document.documentElement.classList.add("full"));
  assert.ok((await p.locator("#logo").boundingBox())!.x < 30, "no buttons in full screen");
  await p.evaluate(() => document.documentElement.classList.remove("full"));
  await p.mouse.dblclick(500, 6);
  assert.deepEqual(await p.evaluate(() => (window as any).said), ["hold", "twice"]);
  assert.equal(await p.evaluate(() => (window as any).whiteboard.items.size), 0, "a double click there is not one on the board");
  const menu = (what: string) => p.evaluate((detail) => dispatchEvent(new CustomEvent("shell", { detail })), what);
  await menu("boards");
  await p.locator("#wall header").waitFor();
  assert.ok((await p.locator("#wall header > *").first().boundingBox())!.x >= 90);
  // The top of the wall holds the window too, but not where something can be clicked.
  const top = (await p.locator("#wall header").boundingBox())!;
  await p.mouse.click(top.x + 20, top.y + 8);
  assert.deepEqual(await p.evaluate(() => (window as any).said), ["hold", "twice", "hold"]);
  await p.keyboard.press("Escape");
  await menu("say It could not be saved: no room");
  await p.getByText("It could not be saved: no room").waitFor();
  // Nobody can talk here, and the key for it says so.
  assert.ok(!await p.locator("#mic").isVisible());
  await p.locator("#board").focus();
  await p.keyboard.press("m");
  await p.getByText(/no microphone.*open it in your browser/).waitFor();
});

test("two fingers that spread make the board larger in WebKit too", async () => {
  const s = await start(newFile("pinch.board.json"));
  await run(["draw", s.file], ["One -> Two"], 0, s.env);
  const p = await (await b.newContext()).newPage();
  await p.goto((await run([s.file, "--no-open"], [], 0, s.env)).out.match(/http\S+/)![0]);
  await p.waitForFunction(() => (window as any).whiteboard?.items.size > 2);
  const zoom = () => p.evaluate(() => (window as any).whiteboard.view.zoom as number), was = await zoom();
  await p.evaluate(() => {
    const send = (n: string, scale: number) => document.dispatchEvent(Object.assign(new Event(n, { cancelable: true }), { scale, clientX: 400, clientY: 300 }));
    for (const [n, scale] of [["gesturestart", 1], ["gesturechange", 1.1], ["gesturechange", 1.25]] as const) send(n, scale);
  });
  assert.ok(Math.abs((await zoom()) / was - 1.25) < 0.02, `${was} to ${await zoom()}`);
});

const can = process.platform === "darwin" && /debug/.test(program), skip = !can && "only with a debug build on a Mac";
/** Opens a window behind all others, does these things in it one after the other, and gives back what came of them. */
async function inWindow(env: NodeJS.ProcessEnv, lines: string[], file: string[] = []): Promise<string> {
  const dir = mkdtempSync(join(tmpdir(), "white-window-"));
  writeFileSync(join(dir, "do.txt"), [...lines, "close"].join("\n"));
  const child = spawn(program, ["window", ...file], { env: { ...env, WHITE_WINDOW_TRY: dir }, stdio: "ignore" }), ended = new Promise((done) => child.on("exit", done));
  const late = setTimeout(() => child.kill(), 40_000);
  await ended;
  clearTimeout(late);
  return existsSync(join(dir, "said.txt")) ? readFileSync(join(dir, "said.txt"), "utf8") : "nothing";
}
const linked = "until !!window.whiteboard?.app.linked";

test("the window itself writes, undoes, reloads, saves a picture and sends links to the browser", { skip }, async () => {
  const size = (n: number) => `until whiteboard.app.linked && whiteboard.items.size === ${n}`;
  const said = await inWindow(ownFolders(), [
    linked, "js 'ready ' + [isSecureContext, document.documentElement.className].join(' ')", "click 300 120 2", "type tea", "key esc", "key esc", size(1), "key cmd+z", size(0), "key cmd+shift+z", size(1),
    "key cmd+e", "until [...document.querySelectorAll('#pop button')].some((b) => b.textContent === 'Save')", "js [...document.querySelectorAll('#pop button')].find((b) => b.textContent === 'Save').click()", "wait 2.5",
    "js location.href = 'https://example.invalid/'", "wait 0.5", "js window.before = 1", "key cmd+r", "until !window.before && window.whiteboard?.items.size === 1",
  ]);
  assert.match(said, /= "ready true shell mac/, said);
  // Nothing it waited for took the whole ten seconds.
  const waits = [...said.matchAll(/^until .* after ([\d.]+) s$/gm)].map((m) => Number(m[1]));
  assert.ok(waits.length === 6 && waits.every((w) => w < 9), said);
  assert.match(said, /made \S+\.png, \d{4,} bytes/);
  assert.match(said, /for the browser: https:\/\/example\.invalid\//);
});

test("the next window opens the board that was looked at last, as large as the one before", { skip }, async () => {
  const env = ownFolders(), one = newFile("one.board.json"), two = newFile("two.board.json");
  for (const f of [one, two]) await run(["draw", f], [`# ${f.includes("one.") ? "Bread" : "Salt"}`, "One -> Two"], 0, env);
  // Nobody sees this window, so it is told that somebody looks.
  await inWindow(env, [linked, "js dispatchEvent(new Event('focus'))", "size 900 700", "wait 0.6"], [one]);
  const said = await inWindow(env, [linked, "js [document.title, innerWidth, innerHeight].join()"]);
  assert.match(said, /= "Bread,900,700"/, said);
});

test("a window without White says why, in words", { skip }, async () => {
  const env = ownFolders(), file = newFile("not-a-folder");
  writeFileSync(file, "x");
  const said = await inWindow({ ...env, WHITE_DATA: file }, ["wait 0.5", "js document.body.innerText"]);
  assert.match(said, /could not open your boards.*Cannot use.*Press Command R/, said);
});
