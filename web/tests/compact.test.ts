// Boards of the compact way (COMPACT.md): the page comes to the same places and colours as the program, and what a person does by hand.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { after, before, test } from "node:test";
import type { Browser, Page } from "playwright-core";
import { isChart } from "../src/chart.ts";
import { blank, heightFor, outer, sidesOf, title, type Fields, type Item } from "../src/look.ts";
import { LOOKS, bodyOf, paneOf, setPaint, type Paint } from "../src/paint.ts";
import { usualSize } from "../src/plot.ts";
import { routes } from "../src/route.ts";
import { shortWays } from "../src/snug.ts";
import { grid, usual } from "../src/table.ts";
import { browser, compactFile, open, pause, rest, run, spot, start, stopAll } from "./kit.ts";

interface Case { items: Fields[]; routes: Record<string, [boolean, number[][], number[]]>; things: Record<string, any> }
const { cases, worn, paints } = JSON.parse(readFileSync(new URL("./compact-cases.json", import.meta.url), "utf8")) as { cases: Case[]; worn: Fields[]; paints: Record<string, { look: Paint; bodies: object[]; panes: string[][] }> };
const PARCEL = readFileSync(new URL("./parcel.chalk", import.meta.url), "utf8");
const n = (v: number) => (Math.sign(v) * Math.round(Math.abs(v) * 100)) / 100;
const real = (f: Fields) => ({ ...blank(f.id!, f.kind!), ...f }) as Item;

test("things, tables and arrows have the same places in the page and in the program", () => {
  let short = 0, tables = 0;
  for (const [k, c] of cases.entries()) {
    const items = new Map(c.items.map((f) => [f.id!, real(f)])), found = routes(items), ways = shortWays(items, new Set(), () => false);
    assert.deepEqual([...found.keys()].sort(), Object.keys(c.routes).sort(), `case ${k}`);
    for (const [id, [is, points, label]] of Object.entries(c.routes)) {
      const r = found.get(id)!;
      assert.equal(ways.has(id), is, `case ${k}, arrow ${id}`);
      assert.deepEqual([r.points.map((p) => p.map(n)), r.label.map(n)], [points, label], `case ${k}, arrow ${id}`);
      short += Number(is);
    }
    for (const [id, t] of Object.entries(c.things)) {
      const i = items.get(id)!, o = outer(i), about = `case ${k}, ${id}`;
      assert.deepEqual([heightFor(i), sidesOf(i).map(n), [o.x, o.y, o.w, o.h].map(n)], [t.high, t.sides, t.outer], about);
      if (t.title) { const r = title(i); assert.deepEqual([r.x, r.y, r.w, r.h].map(n), t.title, about); }
      if (i.kind === "table") assert.deepEqual(isChart(i) ? usualSize(i) : usual(i), t.usual, about);
      if (!t.grid) continue;
      const g = grid(i), w = g.wise!;
      tables++;
      assert.deepEqual({ xs: g.xs.map(n), ys: g.ys.map(n), quiet: w.quiet, best: w.best, right: w.right, bars: w.bars, own_rows: w.own_rows, own_column: w.own_column < 0 ? null : w.own_column, tiles: w.tiles, sides: g.sides }, t.grid, about);
    }
  }
  assert.ok(short > 40 && tables > 10, `${short} short arrows, ${tables} tables`);
});

test("a palette paints the same in the page and in the program", () => {
  const sorted = (o: object) => Object.fromEntries(Object.entries(o).sort());
  for (const [name, p] of Object.entries(paints)) {
    setPaint({ ...p.look, key: "night" });
    worn.forEach((f, k) => assert.deepEqual(sorted(bodyOf(real(f))), sorted(p.bodies[k]!), `${name}, ${JSON.stringify(f)}`));
    assert.deepEqual(["ink", "red", "#8A5A36"].map(paneOf), p.panes, name);
  }
  setPaint(LOOKS.day);
});

let b: Browser;
before(async () => void (b = await browser()));
after(stopAll);
const all = (p: Page): Promise<Item[]> => p.evaluate(() => [...(window as any).whiteboard.items.values()].map((i: object) => ({ ...i }))) as Promise<Item[]>;

test("the parcel is drawn from its lines, a palette is one click for everybody, and one step to undo", async () => {
  const s = await start(compactFile());
  assert.match((await run(["draw", s.file], PARCEL.split("\n"))).out, /22 new items, 8 new arrows/);
  const p = await open(b, s.address, { w: 1300, h: 900, dark: false }), q = await open(b, s.address, { w: 1300, h: 900, dark: true });
  const ground = (p: Page) => p.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue("--board"));
  assert.deepEqual([await ground(p), await ground(q)], ["#0F1224", "#0F1224"], "the lines say night");
  await p.click("#look");
  await p.click('#pop .palettes button:has-text("Sunset")');
  await pause(500);
  assert.deepEqual([await ground(p), await ground(q)], ["#2A1030", "#2A1030"]);
  assert.match(await (await s.ask("/export.svg?look=day")).text(), /#2A1030/i);
  assert.match((await run(["look", s.file], [])).out, /palette sunset/);
  await p.keyboard.press("Escape");
  await p.click("#undo");
  await pause(500);
  assert.equal(await ground(q), "#0F1224");
  await p.click("#look");
  await p.click('#pop .palettes button:has-text("None")');
  await pause(500);
  // Without a palette everybody sees their own light again.
  assert.deepEqual([await ground(p), await ground(q)], ["#FBFAF8", "#0F1224"]);
  await Promise.all([p, q].map((p) => p.context().close()));
});

test("what one moves by hand stays there when an agent draws on, and Tidy puts it back in its row", async () => {
  const s = await start(compactFile());
  await run(["draw", s.file], ["# Plan", "Shop -> Bank -> Mail", "Garden", "Kitchen"]);
  const p = await open(b, s.address, { w: 1300, h: 900 });
  await rest(p);
  const id = (await all(p)).find((i) => i.text === "Garden")!.id, at = await spot(p, id);
  await p.mouse.move(at.x, at.y);
  await p.mouse.down();
  await p.mouse.move(at.x + 260, at.y + 170, { steps: 6 });
  await p.mouse.up();
  await pause(500);
  const moved = (await all(p)).find((i) => i.id === id)!;
  assert.equal(moved.by_hand, true);
  await run(["draw", s.file], ["Cellar", "Shop -> Cellar"]);
  await pause(700);
  const later = await all(p), now = later.find((i) => i.id === id)!;
  assert.deepEqual([now.x, now.y], [moved.x, moved.y]);
  assert.ok(later.some((i) => i.text === "Cellar" && !i.by_hand));
  await p.keyboard.press("Escape");
  await p.click('#dock [aria-label^="Tidy"], #dock button:has-text("Tidy")');
  await pause(600);
  await p.locator("button:has-text(\"Keep\")").first().click();
  await pause(600);
  assert.ok((await all(p)).every((i) => !i.by_hand));
  await p.context().close();
});

test("a new box by hand is one of the compact kind, and words are written where they stand", async () => {
  const s = await start(compactFile()), p = await open(b, s.address, { w: 1200, h: 800 });
  await p.keyboard.press("b");
  await p.mouse.click(900, 200);
  await pause(300);
  await p.keyboard.type("Shop\nwhere it begins");
  const field = await p.locator("#words").boundingBox();
  await p.keyboard.press("Escape");
  await pause(400);
  const i = (await all(p)).find((i) => i.text.startsWith("Shop"))!;
  assert.ok(i.snug && i.by_hand, JSON.stringify(i));
  // The field stood over the words, which begin at the left.
  const at = await p.evaluate((id) => { const w = (window as any).whiteboard, i = w.items.get(id); return { x: (i.x - w.view.x) * w.view.zoom, y: (i.y - w.view.y) * w.view.zoom, zoom: w.view.zoom }; }, i.id);
  assert.ok(Math.abs(field!.x - at.x - 16 * at.zoom) < 3, `${field!.x} and ${at.x}`);
  await p.context().close();
});

test("words at the right, the order in a part and a small picture have their buttons", async () => {
  const s = await start(compactFile());
  await run(["draw", s.file], ["Shop: sells bread", "Steps:", "  Open", "  Bake: all night", "  Sell"]);
  const p = await open(b, s.address, { w: 1300, h: 900 });
  await rest(p);
  const id = async (t: string) => (await all(p)).find((i) => i.text.startsWith(t))!.id, item = async (t: string) => (await all(p)).find((i) => i.text.startsWith(t))!;
  const pick = async (t: string) => { const at = await spot(p, await id(t)); await p.keyboard.press("Escape"); await p.mouse.click(at.x, at.y); await pause(250); };
  await pick("Shop");
  await p.click('#bar [aria-label^="Meaning"]');
  const field = p.locator('#pop [aria-label="What stands at its right"]');
  await field.fill("14 km, cost 1,200, since 2022");
  await field.press("Enter");
  await pause(500);
  assert.deepEqual([(await item("Shop")).tag, (await item("Shop")).facts], ["14 km, since 2022", { cost: "1,200" }]);
  assert.match((await run(["look", s.file], [])).out, /Shop: sells bread \[cost 1,200, 14 km, since 2022\]/);
  // A part becomes a list of steps, and boxes again.
  const high = (await item("Steps")).h, place = async () => p.evaluate((id) => { const w = (window as any).whiteboard, i = w.items.get(id); return { x: (i.x + 40 - w.view.x) * w.view.zoom, y: (i.y + 20 - w.view.y) * w.view.zoom }; }, await id("Steps"));
  const order = async (words: string) => {
    await p.keyboard.press("Escape");
    const name = await place();
    await p.mouse.click(name.x, name.y);
    await pause(250);
    await p.click('#bar [aria-label^="How what is in it"]');
    await p.click(`#pop button:has-text("${words}")`);
    await pause(700);
  };
  await order("A list of steps");
  assert.deepEqual([(await item("Bake")).style, (await item("Bake")).no, (await item("Steps")).lay], ["bare", "2/3", "list"]);
  await order("As it fits best");
  assert.deepEqual([(await item("Bake")).style, (await item("Bake")).no, (await item("Steps")).h], ["outline", "", high]);
  await pick("Shop");
  await p.click('#bar [aria-label="Shape"]');
  await p.click('#pop [aria-label="frame"]');
  await pause(500);
  assert.equal((await item("Shop")).shape, "frame");
  await p.screenshot({ path: process.env.SHOT ?? "/dev/null", type: "png" });
  await p.context().close();
});

test("the small words beside the name of a table and of a chart wait while the name is written larger", async () => {
  const s = await start(compactFile());
  await run(["draw", s.file], ["Heat (in degrees):", "  | Oven | Stone | Steel |", "  | Ours | 410 | 380 |", "  | Old one | 390 | 384 |", "Sold (in loaves) [columns]:", "  May | 12", "  June | 19", "  July | 16"]);
  const p = await open(b, s.address, { w: 1300, h: 900, calm: true, dark: false });
  await rest(p);
  /** All words that the canvas writes when the board is seen from so far away. */
  const written = (zoom: number) => p.evaluate((zoom) => {
    const w = (window as any).whiteboard, C = CanvasRenderingContext2D.prototype, old = C.fillText, out: string[] = [];
    Object.assign(w.view, { x: -20 / zoom, y: -90 / zoom, zoom });
    C.fillText = function (t: string, x: number, y: number) { out.push(t); return old.call(this, t, x, y); };
    try { w.render(performance.now()); } finally { C.fillText = old; }
    return out;
  }, zoom);
  const seen = (all: string[]) => ["Heat", "in degrees", "Sold", "in loaves"].filter((t) => all.includes(t));
  assert.deepEqual(seen(await written(1)), ["Heat", "in degrees", "Sold", "in loaves"]);
  assert.deepEqual(seen(await written(0.4)), ["Heat", "Sold"]);
  await p.screenshot({ path: process.env.FAR ?? "/dev/null", type: "png" });
  await p.context().close();
});
