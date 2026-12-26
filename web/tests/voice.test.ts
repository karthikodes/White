// Talking to the board, from sound to an agent that waits. The voice is macOS's `say`, played into Chrome's pretend
// microphone, so no real one is used. The words are made by whisper.cpp on this computer.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import type { Browser, Page } from "playwright-core";
import { type AgentHands, browser, open, overHttp, ownFolders, pause, type Running, spot, start, stopAll } from "./kit.ts";

const here = process.platform === "darwin" && ["/opt/homebrew/bin/whisper-server", "/usr/local/bin/whisper-server"].some(existsSync);
const skip = here ? false : "needs macOS and whisper.cpp";
const folder = mkdtempSync(join(tmpdir(), "white-voice-"));

/** A sentence as a sound file, with a little quiet around it. Gives its length in ms. */
function spoken(name: string, words: string, quiet = 2000): { file: string; ms: number } {
  const at = (end: string) => join(folder, `${name}${end}`);
  execFileSync("say", ["-v", "Samantha", "-o", at(".aiff"), words]);
  execFileSync("afconvert", ["-f", "WAVE", "-d", "LEI16@48000", "-c", "1", at(".aiff"), at("-raw.wav")]);
  const raw = readFileSync(at("-raw.wav"));
  const sound = raw.subarray(raw.indexOf("data") + 8);
  const lead = Buffer.alloc(48 * 200 * 2), tail = Buffer.alloc(48 * quiet * 2);
  const all = Buffer.concat([lead, sound, tail]);
  const head = Buffer.alloc(44);
  head.write("RIFF");
  head.writeUInt32LE(36 + all.length, 4);
  head.write("WAVEfmt ", 8);
  head.writeUInt32LE(16, 16);
  head.writeUInt16LE(1, 20);
  head.writeUInt16LE(1, 22);
  head.writeUInt32LE(48_000, 24);
  head.writeUInt32LE(96_000, 28);
  head.writeUInt16LE(2, 32);
  head.writeUInt16LE(16, 34);
  head.write("data", 36);
  head.writeUInt32LE(all.length, 40);
  writeFileSync(at(".wav"), Buffer.concat([head, all]));
  return { file: at(".wav"), ms: 200 + sound.length / 96 };
}
const talker = (file: string) => browser(["--use-fake-device-for-media-stream", "--use-fake-ui-for-media-stream", `--use-file-for-fake-audio-capture=${file}%noloop`]);

const words = (p: Page) => p.evaluate(() => document.querySelector<HTMLInputElement>("#say")!.value);
const voice = (p: Page) => p.evaluate(() => document.querySelector<HTMLElement>("#talk form")!.dataset.voice ?? "off");
const lines = (p: Page) => p.evaluate(() => (window as any).whiteboard.app.lines.map((l: any) => l.text) as string[]);
/** Notes when the key comes up and when the words show, by the page's own clock. */
const clock = (p: Page) => p.evaluate(() => {
  const w = window as any;
  w.took = null;
  addEventListener("keyup", (e) => {
    if (e.key !== "m") return;
    const from = performance.now(), say = document.querySelector<HTMLInputElement>("#say")!, form = document.querySelector<HTMLElement>("#talk form")!;
    const look = () => {
      if (say.value && form.dataset.voice === "showing") w.took = performance.now() - from;
      else requestAnimationFrame(look);
    };
    look();
  }, { capture: true, once: true });
});
async function sayIt(p: Page, ms: number): Promise<number> {
  await clock(p);
  await p.locator("#board").focus();
  await p.keyboard.down("m");
  await p.waitForFunction(() => document.querySelector<HTMLElement>("#talk form")!.dataset.voice === "listening");
  await pause(ms);
  await p.keyboard.up("m");
  await p.waitForFunction(() => (window as any).took !== null, undefined, { timeout: 15_000 });
  return p.evaluate(() => (window as any).took as number);
}

/** Not the usual ports: a page somebody forgot in a browser connects again to whatever board comes up there. */
const port = 5100 + Math.floor(Math.random() * 400);
let board: Running, agent: AgentHands, b: Browser, p: Page;
const sentence = here ? spoken("sentence", "Put a queue between the order service and the payment worker, then mark checkout as slow at noon.") : { file: "", ms: 0 };
before(async () => {
  if (skip) return;
  [board, b] = await Promise.all([start(undefined, port, [], { ...ownFolders(), HOME: process.env.HOME }), talker(sentence.file)]);
  [agent, p] = await Promise.all([overHttp(board.address), open(b, board.address)]);
});
after(stopAll);

test("hold, talk, let go: the words are in the chat and a waiting agent has them, with what is selected", { skip }, async () => {
  await agent.call("draw", { lines: "Order service -> Payment worker" });
  await p.waitForFunction(() => (window as any).whiteboard.items.size === 3);
  // The view still moves to what was drawn.
  await pause(1500);
  const worker = await p.evaluate(() => [...(window as any).whiteboard.items.values()].find((i: any) => i.text === "Payment worker").id as string);
  const at = await spot(p, worker);
  await p.mouse.click(at.x, at.y);
  assert.deepEqual(await p.evaluate(() => [...(window as any).whiteboard.selection]), [worker]);
  const heard = agent.call("wait_for_person", { seconds: 40 }, 50_000);
  const cold = await sayIt(p, sentence.ms);
  const shown = await words(p);
  assert.match(shown, /queue between the order service and the payment worker/i);
  const got = await heard;
  assert.ok(got.text.includes(shown), got.text);
  assert.match(got.text, /Selected now: .*Payment worker/);
  assert.deepEqual((await lines(p)).slice(-1), [shown]);
  assert.equal(await words(p), "");
  // Again, with everything warm. Each hold opens the microphone anew, and the sound file starts over.
  const warm: number[] = [];
  for (let n = 0; n < 5; n++) {
    warm.push(await sayIt(p, sentence.ms));
    await p.waitForFunction(() => !document.querySelector("#talk form")!.hasAttribute("data-voice"));
  }
  const middle = warm.sort((x, y) => x - y)[2]!;
  console.log(`from letting go to words, ${(sentence.ms / 1000).toFixed(1)} s of speech: first time ${cold.toFixed(0)} ms, then ${warm.map((w) => w.toFixed(0)).join(", ")} ms`);
  // How fast it is depends on the computer. This only finds out that something is badly wrong.
  assert.ok(middle < 3000, `${middle} ms`);
});

test("it shows that it listens, with a level, and Escape cancels", { skip }, async () => {
  const before = (await lines(p)).length;
  await p.locator("#board").focus();
  assert.equal(await voice(p), "off");
  await p.keyboard.down("m");
  await p.waitForFunction(() => document.querySelector<HTMLElement>("#talk form")!.dataset.voice === "listening");
  await p.waitForFunction(() => [...document.querySelectorAll<HTMLElement>("#level i")].some((i) => Number(i.style.transform.match(/[\d.]+/)?.[0]) > 0.3));
  assert.match(await p.locator("#hear").textContent() ?? "", /Let go to send, Esc to cancel/);
  await p.keyboard.press("Escape");
  await p.keyboard.up("m");
  assert.equal(await voice(p), "off");
  await pause(1500);
  assert.equal((await lines(p)).length, before);
  assert.equal(await words(p), "");
});

test("words that were already typed stay, and are not sent without asking", { skip }, async () => {
  const before = (await lines(p)).length;
  await p.locator("#say").fill("About the queue:");
  await p.locator("#board").focus();
  await p.keyboard.down("m");
  await p.waitForFunction(() => document.querySelector<HTMLElement>("#talk form")!.dataset.voice === "listening");
  await pause(sentence.ms);
  await p.keyboard.up("m");
  await p.waitForFunction(() => /^About the queue: Put a queue/i.test(document.querySelector<HTMLInputElement>("#say")!.value) && !document.querySelector("#talk form")!.hasAttribute("data-voice"));
  await pause(900);
  assert.equal((await lines(p)).length, before);
  await p.locator("#say").fill("");
});

test("M is only a letter while somebody writes", { skip }, async () => {
  await p.locator("#say").focus();
  await p.keyboard.type("mmm");
  assert.equal(await words(p), "mmm");
  assert.equal(await voice(p), "off");
  await p.locator("#say").fill("");
});

test("the button works like the key, and a click shows the choices", { skip }, async () => {
  const before = (await lines(p)).length;
  const at = (await p.locator("#mic").boundingBox())!;
  await p.mouse.move(at.x + 10, at.y + 10);
  await p.mouse.down();
  await p.waitForFunction(() => document.querySelector<HTMLElement>("#talk form")!.dataset.voice === "listening");
  await pause(sentence.ms);
  await p.mouse.up();
  await p.waitForFunction((n) => (window as any).whiteboard.app.lines.length > n, before, { timeout: 15_000 });
  await p.mouse.down();
  await p.mouse.up();
  await p.getByText("Hands-free: listen until I stop it").waitFor();
  assert.equal(await voice(p), "off");
  await p.keyboard.press("Escape");
});

test("hands-free sends each sentence by itself, until it is switched off", { skip }, async () => {
  const before = (await lines(p)).length;
  // The microphone is where one writes.
  await p.locator("#ask").click();
  await p.locator("#mic").click();
  await p.getByText("Hands-free: listen until I stop it").click();
  await p.waitForFunction((n) => (window as any).whiteboard.app.lines.length > n, before, { timeout: 20_000 });
  assert.match((await lines(p)).at(-1)!, /queue between/i);
  assert.equal(await voice(p), "listening");
  await p.keyboard.press("Escape");
  assert.equal(await voice(p), "off");
});

test("without a model it says what to type, and what the browser's own way means", { skip }, async () => {
  const other = await start(undefined, port + 500, ["--voice-model", join(folder, "none.bin")], { ...ownFolders(), HOME: process.env.HOME });
  const q = await open(b, other.address);
  await q.locator("#board").focus();
  await q.keyboard.down("m");
  await q.getByText(/There is no speech model at/).waitFor();
  await q.keyboard.up("m");
  assert.equal(await voice(q), "off");
});

test("the speech program goes when the board goes, also when it is killed", { skip }, async () => {
  const all = () => execFileSync("ps", ["-axo", "pid=,ppid=,args="]).toString().trim().split("\n").map((l) => l.trim().split(/\s+/));
  const below = (pid: string): string[] => all().filter((l) => l[1] === pid).flatMap((l) => [l[0]!, ...below(l[0]!)]);
  const own = below(String(board.child.pid));
  assert.ok(own.some((pid) => all().some((l) => l[0] === pid && l[2]!.endsWith("whisper-server"))));
  board.child.kill("SIGKILL");
  await pause(800);
  assert.deepEqual(all().filter((l) => own.includes(l[0]!)), []);
});
