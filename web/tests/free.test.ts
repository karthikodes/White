// Drawing freely: SVG as things on the board, moved and written in by hand, and own colours for every box. See FREE.md.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { after, before, beforeEach, test } from "node:test";
import type { Browser, Page } from "playwright-core";
import { type AgentHands, type Running, browser, item, open, overHttp, pause, rest, spot, start, stopAll } from "./kit.ts";

let s: Running, b: Browser, p: Page, claude: AgentHands;
const parcel = `drawing Parcel [at 0,0]:\n${readFileSync(new URL("parcel.svg", import.meta.url), "utf8")}`;
const draw = async (lines: string) => (await claude.call("draw", { lines })).text;
const look = async () => (await claude.call("look", { level: 2 })).text;
const chosen = () => p.evaluate(() => [...(window as any).whiteboard.selection]);
const all = (): Promise<any[]> => p.evaluate(() => [...(window as any).whiteboard.items.values()].map((i: any) => ({ ...i })));
const until = (f: string, about: unknown) => p.waitForFunction(new Function("about", `const { items, selection } = window.whiteboard; return ${f}`) as any, about, { timeout: 4000 });
let stopFirst: (() => Promise<void>) | undefined;
before(async () => { b = await browser(); });
beforeEach(async () => {
  await stopFirst?.();
  s = await start();
  p = await open(b, s.address, { w: 1300, h: 800, calm: true });
  claude = await overHttp(s.address);
  stopFirst = async () => {
    await p.context().close();
    await claude.close();
    await s.stop();
  };
});
after(stopAll);

test("a drawing goes in as it is, a piece is moved and written in by hand, and look says it again", async () => {
  await draw(parcel);
  await until("items.size > 90", null);
  const first = await look();
  assert.match(await draw(first.slice(first.indexOf("drawing Parcel"))), /Nothing changed/);
  const night = (await all()).find((i) => /Night train/.test(i.text));
  await p.waitForTimeout(200);
  await p.keyboard.press("1");
  await rest(p);
  let at = await spot(p, night.id);
  // The first click takes the whole drawing, the second the piece.
  await p.mouse.click(at.x, at.y);
  assert.equal((await item(p, (await chosen())[0]!)).kind, "drawing");
  await pause(450);
  await p.mouse.click(at.x, at.y);
  assert.deepEqual(await chosen(), [night.id]);
  await pause(450);
  await p.mouse.move(at.x, at.y);
  await p.mouse.down();
  await p.mouse.move(at.x + 30, at.y + 2, { steps: 4 });
  await p.mouse.up();
  await until("Math.abs(items.get(about.id).x - about.x) > 5", night);
  const moved = await item(p, night.id), others = (await all()).filter((i) => i.id !== night.id && i.kind !== "drawing");
  assert.ok(others.length > 90);
  await pause(450);
  at = await spot(p, night.id);
  await p.mouse.dblclick(at.x, at.y);
  await p.waitForSelector("#words:not([hidden])");
  await p.keyboard.press("ControlOrMeta+a");
  await p.keyboard.type("2 Slow boat");
  await p.keyboard.press("Escape");
  await until('items.get(about).text === "2 Slow boat"', night.id);
  // It hangs where it hung.
  assert.ok(Math.abs((await item(p, night.id)).x - moved.x) < 0.2);
  // From the piece to all of it, and then to nothing.
  await p.keyboard.press("Escape");
  assert.equal((await item(p, (await chosen())[0]!)).kind, "drawing");
  await p.keyboard.press("Escape");
  assert.deepEqual(await chosen(), []);
  const now = await look();
  assert.match(now, /2 Slow boat/);
  assert.match(await draw(now.slice(now.indexOf("drawing Parcel"))), /Nothing changed/);
  // The agent draws all of it again, and what the person did stays.
  await draw(parcel);
  assert.equal((await item(p, night.id)).x, moved.x);
  await p.keyboard.press("ControlOrMeta+z");
  await until('items.get(about).text !== "2 Slow boat"', night.id);
  await p.keyboard.press("ControlOrMeta+z");
  await until("items.get(about.id).x === about.x", night);
});

test("a drawing moves as one block, a new box goes beside it, and Delete takes all of it", async () => {
  await draw(parcel);
  await until("items.size > 90", null);
  const d = (await all()).find((i) => i.kind === "drawing"), piece = (await all()).find((i) => i.inside === d.id && i.kind === "text");
  await draw("Post office [below Parcel]");
  await until('[...items.values()].some((i) => i.text === "Post office")', null);
  const post = (await all()).find((i) => i.text === "Post office");
  assert.ok(post.y >= d.y + d.h, `${post.y} is not below ${d.y + d.h}`);
  await p.keyboard.press("1");
  await rest(p);
  const at = await spot(p, piece.id);
  await p.mouse.move(at.x, at.y);
  await p.mouse.down();
  await p.mouse.move(at.x + 60, at.y, { steps: 4 });
  await p.mouse.up();
  await until("items.get(about.id).x !== about.x", d);
  const now = await item(p, d.id), its = await item(p, piece.id);
  assert.equal(Math.round(its.x - piece.x), Math.round(now.x - d.x));
  await pause(450);
  await p.keyboard.press("Delete");
  await until("items.size === 1", null);
  await p.keyboard.press("ControlOrMeta+z");
  await until("items.size > 90", null);
});

test("any colour for one box, by an agent and by hand, and its words can be read", async () => {
  await draw("Depot [fill #113355, line #ff8800 3, corner 4]\nShop [fill #ffee99]\nHome");
  const by = async (t: string) => (await all()).find((i) => i.text === t);
  await until("items.size === 3", null);
  const depot = await by("Depot");
  assert.equal(depot.fill, "#113355");
  assert.equal(depot.line, "#ff8800 3");
  assert.equal(depot.round, 4);
  // White still places it: it has an ordinary size and stands beside the others.
  assert.ok(!depot.exact && depot.w > 100);
  assert.match(await look(), /Depot \[.*fill #113355, line #ff8800 3, corner 4/);
  const home = await by("Home"), at = await spot(p, home.id);
  await rest(p);
  await p.mouse.click(at.x, at.y);
  await p.click('#bar [aria-label="Colour and fill"]');
  await p.fill('#pop [aria-label="Body"]', "#7a1f5c");
  await until('items.get(about).fill === "#7a1f5c"', home.id);
  await p.keyboard.press("Escape");
  await pause(450);
  await p.mouse.click(at.x, at.y);
  await p.click('#bar [aria-label="Colour and fill"]');
  await p.click('#pop :text("Neither")');
  await until('items.get(about).fill === ""', home.id);
});
