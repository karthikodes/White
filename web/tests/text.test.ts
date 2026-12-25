// Words: Markdown by typing and by buttons, lists that go on, checkboxes, links, sizes and fonts.
import assert from "node:assert/strict";
import { after, before, beforeEach, test } from "node:test";
import type { Browser, Page } from "playwright-core";
import { type AgentHands, type Running, browser, open, overHttp, pause, spot, start, stopAll } from "./kit.ts";

let s: Running, b: Browser, p: Page, claude: AgentHands;
const all = (): Promise<any[]> => p.evaluate(() => [...(window as any).whiteboard.items.values()].map((i: any) => ({ ...i })));
const until = (n: number) => p.waitForFunction((n) => (window as any).whiteboard.items.size === n, n);
const words = (t: string) => p.waitForFunction((t) => [...(window as any).whiteboard.items.values()].some((i: any) => i.text === t), t);
before(async () => {
  b = await browser();
});
beforeEach(async () => {
  await stopFirst?.();
  s = await start();
  p = await open(b, s.address, { w: 1280, h: 720 });
  claude = await overHttp(s.address);
  stopFirst = async () => {
    await p.context().close();
    await claude.close();
    await s.stop();
  };
});
let stopFirst: (() => Promise<void>) | undefined;
after(stopAll);

test("typing Markdown: a title, a list that goes on by itself, and a box with a line under its name", async () => {
  await p.mouse.dblclick(120, 130);
  await p.keyboard.type("# How we ship");
  await p.keyboard.press("Escape");
  await words("How we ship");
  assert.equal((await all())[0].size, "xl");
  await p.click('#dock [aria-label="Note"]');
  await p.mouse.click(400, 330);
  await p.keyboard.type("[ ] pack");
  await p.keyboard.press("Enter");
  await p.keyboard.type("send");
  await p.keyboard.press("Enter");
  // An empty line of the list ends it.
  await p.keyboard.press("Enter");
  await p.keyboard.type("by Friday");
  await p.keyboard.press("Escape");
  await words("[ ] pack\n[ ] send\nby Friday");
  // A click on a checkbox ticks it, wherever the item stands.
  const note = (await all()).find((i) => i.kind === "note");
  await p.keyboard.press("Escape");
  const at = await spot(p, note.id);
  await p.mouse.click(at.x - at.w / 2 + 15 + 9, at.y - 20);
  await words("[x] pack\n[ ] send\nby Friday");
  assert.match((await claude.call("look")).text, /\[x\] pack\\n\[ \] send/);
  await claude.call("draw", { lines: "Shop: sells **everything** [blue, fill]\nShop -> Bank" });
  await until(5);
  const shop = (await all()).find((i) => i.text.startsWith("Shop"));
  assert.equal(shop.text, "Shop\nsells **everything**");
});

test("buttons do the same: marks around a word, a list, a link, the font and the side", async () => {
  await p.click('#dock [aria-label="Box"]');
  await p.mouse.click(500, 330);
  await p.keyboard.type("Orders wait too long");
  await p.keyboard.press("Shift+ArrowLeft");
  await p.keyboard.press("Shift+ArrowLeft");
  await p.keyboard.press("Shift+ArrowLeft");
  await p.keyboard.press("Shift+ArrowLeft");
  await p.click('#bar [aria-label="Highlight"]');
  assert.equal(await p.locator("#words").inputValue(), "Orders wait too ==long==");
  assert.equal(await p.evaluate(() => document.activeElement?.id), "words");
  await p.keyboard.press("Escape");
  await words("Orders wait too ==long==");
  await p.click('#bar [aria-label="Size, font and marks of the words"]');
  await p.click('#pop .row:has-text("Heading")');
  await p.click('#bar [aria-label="Size, font and marks of the words"]');
  await p.click('#pop button:has-text("Hand")');
  await p.click('#bar [aria-label="Size, font and marks of the words"]');
  await p.click('#pop [aria-label="Left"]');
  await p.click('#bar [aria-label="Size, font and marks of the words"]');
  await p.click('#pop [aria-label="Bold"]');
  const [i] = await all();
  assert.deepEqual([i.size, i.font, i.align, i.text], ["l", "hand", "left", "**Orders wait too ==long==**"]);
  // The words on the board really use that font, also in a picture.
  await p.waitForFunction(() => document.fonts.check('500 16px "White Hand"'));
  const svg = await (await s.ask("/export.svg")).text();
  assert.ok(svg.includes("White Hand") && svg.includes("@font-face{font-family:'White Hand'"));
  assert.match((await claude.call("look")).text, /\[heading, hand, left\]/);
});

test("an address pasted on an item is its link, and a click opens it", async () => {
  await claude.call("draw", { lines: "Docs" });
  await until(1);
  await pause(500);
  const at = await spot(p, (await all())[0].id);
  await p.mouse.click(at.x, at.y);
  await p.evaluate(() => {
    const d = new DataTransfer();
    d.setData("text/plain", "https://example.com/docs");
    document.dispatchEvent(new ClipboardEvent("paste", { clipboardData: d, bubbles: true, cancelable: true }));
  });
  await words("[Docs](https://example.com/docs)");
  await p.evaluate(() => { (window as any).opened = []; window.open = ((u: string) => (window as any).opened.push(u)) as any; });
  await pause(450);
  await p.mouse.click(at.x, at.y);
  assert.deepEqual(await p.evaluate(() => (window as any).opened), ["https://example.com/docs"]);
  // The agent can still call it by its name.
  assert.doesNotMatch((await claude.call("draw", { lines: "Docs [green]" })).text, /1 item/);
  assert.equal((await all()).length, 1);
});
