// How far things are, small icons, and the legend that makes itself.
import assert from "node:assert/strict";
import { writeFileSync } from "node:fs";
import { after, before, test } from "node:test";
import type { Browser, Page } from "playwright-core";
import { type AgentHands, type Running, browser, newFile, open, overHttp, pause, rest, run, spot, start, stopAll } from "./kit.ts";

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

test("how often a box is there is one field, and an agent reads and writes it as [x6]", async () => {
  const s = await start();
  await run(["draw", s.file], ["Attention -> Norm"], 0, s.env);
  const p = await open(b, s.address), a = await overHttp(s.address), at = (t: string) => p.evaluate((t) => [...(window as any).whiteboard.items.values()].find((i: any) => i.text === t), t);
  await rest(p);
  const spot_ = await spot(p, (await at("Attention")).id);
  await p.mouse.click(spot_.x, spot_.y);
  await p.click('#bar [aria-label^="Meaning"]');
  await p.fill('[aria-label="How often it is there"]', "6");
  await p.keyboard.press("Enter");
  assert.match((await a.call("look")).text, /Attention \[x6\] -> Norm/);
  await a.call("draw", { lines: "Attention [x24]" });
  await p.waitForFunction(() => [...(window as any).whiteboard.items.values()].some((i: any) => i.times === 24));
  await p.click('#bar [aria-label^="Meaning"]');
  await p.fill('[aria-label="How often it is there"]', "1");
  await p.keyboard.press("Enter");
  assert.match((await a.call("look")).text, /Attention -> Norm/);
  assert.equal((await at("Attention")).times, 0);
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

test("a box called Legend is no legend, also on the page", async () => {
  const file = newFile("old.board.json"), item = (id: string, text: string, x: number, more = {}) => ({ id, kind: "box", text, x, y: 0, w: 140, h: 60, ...more });
  writeFileSync(file, JSON.stringify({ format: "board 1", title: "Old", items: [item("legend", "Legend\ngreen: old", 0), item("shop", "Shop", 300, { color: "green" })], chat: [] }));
  const old = await start(file), q = await open(b, old.address);
  const at = await spot(q, "shop");
  await q.mouse.click(at.x, at.y);
  await q.click('#bar [aria-label^="Colour"]');
  await q.fill('[aria-label="What green means"]', "earns money");
  await q.keyboard.press("Enter");
  await q.waitForFunction(() => [...(window as any).whiteboard.items.values()].some((i: any) => i.kind === "legend" && i.text === "green: earns money"));
  assert.equal(await q.evaluate(() => (window as any).whiteboard.items.get("legend").text), "Legend\ngreen: old");
  assert.match((await run(["look", file])).out, /^\[green\] means earns money$/m);
});

test("inside a box the legend is in its picture as well, and does not lie under the buttons", async () => {
  const s = await start(), steps = ["Flour", "Dough", "Rest", "Bake", "Cool", "Slice", "Pack"];
  await run(["draw", s.file], ["[green] means made fresh every day", "inside Kitchen:", ...steps.map((t, k) => `  ${t} [${k === 1 ? "green, " : ""}at 0,${k * 120}]`), `  ${steps.join(" -> ")}`], 0, s.env);
  const p = await open(b, s.address, { w: 1200, h: 760, calm: true });
  const id: string = await p.evaluate(() => { const w = (window as any).whiteboard, k = [...w.all.values()].find((i: any) => i.text === "Kitchen"); w.enter(k.id); return k.id; });
  await rest(p);
  const at = await p.evaluate(() => { const w = (window as any).whiteboard; return (w.legends()[0].at[1] - 12 - w.view.y) * w.view.zoom; });
  const under = await p.evaluate(() => Math.max(...["#title", "#path", "#actions"].map((q) => document.querySelector(q)?.getBoundingClientRect().bottom ?? 0)));
  assert.ok(under > 20 && at > under + 8, `the legend begins at ${at}, the buttons end at ${under}`);
  assert.match(await (await s.ask(`/export.svg?inside=${id}`)).text(), /fresh/);
  // And nothing changes where no colour has a meaning.
  assert.doesNotMatch(await (await s.ask("/export.svg")).text(), /fresh/);
});
