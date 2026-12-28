// What a person made never goes by itself. Each of these lost something once, or could have.
import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import type { Browser, Page } from "playwright-core";
import { browser, enter, open, pause, run, spot, start, stopAll } from "./kit.ts";

let b: Browser;
const words = (p: Page) => p.evaluate(() => [...(window as any).whiteboard.items.values()].filter((i: any) => i.kind !== "arrow").map((i: any) => i.text).sort());
const inFile = async (file: string) => (await run(["look", file])).out.split("--- ")[0]!;
const click = async (p: Page, id: string) => {
  const at = await spot(p, id);
  await p.mouse.click(at.x, at.y);
};
before(async () => {
  b = await browser();
});
after(stopAll);

test("words that come at once after Tab, as dictation and input methods send them, end up in the new box", async () => {
  const s = await start();
  await run(["draw", s.file], ["Customer -> Shop"]);
  const p = await open(b, s.address);
  await pause(300);
  await click(p, "customer");
  // No waiting anywhere: all of this arrives before the program has answered.
  await p.keyboard.press("Tab");
  await p.keyboard.insertText("Tells a friend");
  await p.keyboard.press("Enter");
  await p.keyboard.press("Enter");
  await p.keyboard.insertText("Comes back");
  await p.keyboard.press("Tab");
  await p.keyboard.type("Buys again");
  await p.keyboard.press("Enter");
  await p.keyboard.press("Escape");
  await p.keyboard.press("1");
  await p.waitForFunction(() => [...(window as any).whiteboard.items.values()].filter((i: any) => i.kind !== "arrow").length === 5, null, { timeout: 4000 }).catch(() => {});
  await pause(500);
  assert.deepEqual(await words(p), ["Buys again", "Comes back", "Customer", "Shop", "Tells a friend"]);
  const lines = await inFile(s.file);
  assert.match(lines, /Customer -> Tells a friend/);
  assert.match(lines, /Comes back -> Buys again/);
});

test("a program that answers late, or not at all, takes nothing away", async () => {
  const s = await start();
  await run(["draw", s.file], ["Customer -> Shop"]);
  const p = await open(b, s.address);
  await pause(300);
  await click(p, "customer");
  s.child.kill("SIGSTOP");
  await p.keyboard.press("Tab");
  await p.keyboard.type("Tells a friend");
  await pause(1800);
  await p.keyboard.press("Enter");
  s.child.kill("SIGCONT");
  await pause(600);
  assert.deepEqual(await words(p), ["Customer", "Shop", "Tells a friend"]);
  assert.match(await inFile(s.file), /Customer -> Tells a friend/);
  assert.equal((await inFile(s.file)).match(/Tells a friend/g)!.length, 1);
});

test("an empty new item is taken back without touching what the same person did in another tab", async () => {
  const s = await start();
  await run(["draw", s.file], ["Customer -> Shop"]);
  const p = await open(b, s.address);
  const q = await p.context().newPage();
  await enter(q, s.address);
  await q.waitForFunction(() => (window as any).whiteboard?.app.ready);
  await p.bringToFront();
  await pause(300);
  await click(p, "customer");
  await p.keyboard.press("Tab");
  await p.waitForFunction(() => (window as any).whiteboard.items.size === 5);
  await q.bringToFront();
  await q.mouse.dblclick(700, 700);
  await q.keyboard.type("From the other tab");
  await q.keyboard.press("Escape");
  await p.bringToFront();
  await p.keyboard.press("Escape");
  await p.waitForFunction(() => (window as any).whiteboard.items.size === 4);
  assert.deepEqual(await words(p), ["Customer", "From the other tab", "Shop"]);
});

test("a forgotten tab brings nothing onto another board that has its address now, and loses nothing itself", async () => {
  const first = await start();
  const port = Number(new URL(first.address).port);
  await run(["draw", first.file], ["Mine"]);
  const p = await open(b, first.address);
  await pause(300);
  await click(p, "mine");
  await first.stop();
  await p.waitForFunction(() => !(window as any).whiteboard.app.linked);
  await p.keyboard.press("ControlOrMeta+d");
  // Another person's White, or another project's, starts at the same address. The same browser even gets its key.
  const second = await start(undefined, port);
  await run(["draw", second.file], ["Theirs"]);
  const q = await p.context().newPage();
  await enter(q, second.address);
  await q.waitForFunction(() => (window as any).whiteboard.app.linked);
  await p.waitForFunction(() => (window as any).whiteboard.app.why === "gone");
  await p.keyboard.press("ControlOrMeta+z");
  await pause(300);
  assert.equal(await inFile(second.file), "# Web shop\nTheirs\n");
  assert.deepEqual(await words(p), ["Mine", "Mine"]);
  // Even when the tab is closed, what it made waits in the browser and arrives where it belongs.
  await p.close();
  await second.stop();
  const again = await start(first.file, port, [], first.env);
  const r = await q.context().newPage();
  await enter(r, again.address);
  await r.waitForFunction(() => (window as any).whiteboard?.items.size === 2);
  await pause(300);
  assert.equal((await inFile(first.file)).match(/^Mine/gm)!.length, 2);
});

test("words written into something new before the program has confirmed it are never taken back, not even for a moment", async () => {
  const s = await start(), p = await open(b, s.address);
  await pause(300);
  // The program is slow to answer.
  s.child.kill("SIGSTOP");
  await p.click('#dock [aria-label="Insert"]');
  await p.click('#pop .thing:has-text("Table")');
  await p.click('#pop [aria-label="2 columns, 2 rows"]');
  await p.keyboard.type("Fruit");
  await p.keyboard.press("Tab");
  await p.evaluate(() => {
    const i = [...(window as any).whiteboard.items.values()][0], seen: string[] = ((window as any).seen = []);
    let text = i.text;
    Object.defineProperty(i, "text", { get: () => text, set: (t) => seen.push((text = t)), enumerable: true });
  });
  s.child.kill("SIGCONT");
  await p.waitForFunction(() => (window as any).seen.length > 0);
  await pause(300);
  // Whoever writes on in between would build on the older words, and the newer ones would be gone.
  assert.deepEqual(await p.evaluate(() => (window as any).seen.filter((t: string) => !t.includes("Fruit"))), []);
});
