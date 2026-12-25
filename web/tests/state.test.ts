// How far things are, small icons, and the legend that makes itself.
import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import type { Browser, Page } from "playwright-core";
import { type AgentHands, type Running, browser, open, overHttp, pause, spot, start, stopAll } from "./kit.ts";

let s: Running, b: Browser, p: Page, claude: AgentHands;
const all = (): Promise<any[]> => p.evaluate(() => [...(window as any).whiteboard.items.values()].map((i: any) => ({ ...i })));
before(async () => {
  [s, b] = await Promise.all([start(), browser()]);
  [p, claude] = await Promise.all([open(b, s.address, { w: 1440, h: 900 }), overHttp(s.address)]);
});
after(stopAll);
/** What the board explains, as it is drawn beside a heading. */
const legend = () => p.evaluate(async () => (window as any).whiteboard.legends().flatMap((l: any) => l.list.map(([, t]: string[]) => t)));
const click = async (t: string) => {
  const at = await spot(p, (await all()).find((i) => i.text === t).id);
  await p.mouse.click(at.x, at.y);
};

test("state and icon by button, and the legend explains only what is there", async () => {
  await claude.call("draw", { lines: "Shop -> Bank -> Later on" });
  await p.waitForFunction(() => (window as any).whiteboard.items.size === 5);
  await pause(900);
  assert.deepEqual(await legend(), []);
  await click("Shop");
  await p.click('#bar [aria-label^="Meaning"]');
  await p.click('#pop .row:has-text("Works today")');
  await click("Bank");
  await p.click('#bar [aria-label^="Meaning"]');
  await p.click('#pop .row:has-text("Later")');
  await p.click('#bar [aria-label^="Meaning"]');
  await p.click('#pop .row:has-text("Give it an icon")');
  await p.keyboard.type("payment");
  await p.click('#pop [aria-label="card"]');
  const bank = (await all()).find((i) => i.text === "Bank");
  assert.deepEqual([bank.state, bank.icon], ["later", "card"]);
  assert.deepEqual(await legend(), ["Works today", "Later"]);
  assert.match((await claude.call("look")).text, /Shop \[works\] -> Bank \[later, icon card\]/);
});

test("somebody says what a colour means, agents read it, and it is in the picture", async () => {
  await click("Shop");
  await p.click('#bar [aria-label^="Colour"]');
  await p.click('#pop [aria-label="green"]');
  await p.click('#bar [aria-label^="Colour"]');
  await p.fill('[aria-label="What green means"]', "earns money");
  await p.keyboard.press("Enter");
  await p.waitForFunction(() => (window as any).whiteboard.items.get("legend")?.text === "green: earns money");
  assert.match((await claude.call("look")).text, /\[green\] means earns money/);
  await claude.call("draw", { lines: "[later] means next year\nBank [hurts]" });
  await p.waitForFunction(() => (window as any).whiteboard.items.get("bank").meaning === "pain");
  assert.deepEqual(await legend(), ["Works today", "next year", "earns money", "Hurts"]);
  // The page and the program put it in the same place.
  const svg = await (await s.ask("/export.svg")).text(), at = await p.evaluate(() => (window as any).whiteboard.legends()[0].at);
  for (const t of ["earns money", "Works today", "next year", "Hurts"]) assert.ok(svg.includes(`>${t}<`), t);
  assert.ok(Math.abs(Number(svg.match(/<text x="([\d.-]+)"[^>]*>Works today</)![1]) - at[0] - 25) < 0.1);
  // It takes no room and cannot be chosen by accident.
  await p.locator("#board").focus();
  await p.keyboard.press("ControlOrMeta+a");
  assert.equal(await p.evaluate(() => (window as any).whiteboard.selection.has("legend")), false);
  await p.keyboard.press("Backspace");
  await p.waitForFunction(() => !document.querySelector<HTMLElement>("#empty")!.hidden);
  assert.deepEqual(await legend(), []);
});
