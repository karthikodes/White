// Tables: made by picking a size, by pasting, and by an agent; written cell by cell; grown at the edges; joined by row.
import assert from "node:assert/strict";
import { after, before, beforeEach, test } from "node:test";
import type { Browser, Page } from "playwright-core";
import { type AgentHands, type Running, browser, open, overHttp, pause, rest, spot, start, stopAll } from "./kit.ts";

let s: Running, b: Browser, p: Page, claude: AgentHands;
const all = (): Promise<any[]> => p.evaluate(() => [...(window as any).whiteboard.items.values()].map((i: any) => ({ ...i })));
const table = async () => (await all()).find((i) => i.kind === "table");
const words = (t: string) => p.waitForFunction((t) => [...(window as any).whiteboard.items.values()].some((i: any) => i.text === t), t, { timeout: 4000 }).catch(async () => assert.equal((await table())?.text, t));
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

test("pick a size, write from cell to cell with Tab and Enter, and grow it with the plus at its edges", async () => {
  await p.click('#dock [aria-label="Insert"]');
  await p.click('#pop .thing:has-text("Table")');
  await p.hover('#pop [aria-label="2 columns, 2 rows"]');
  await p.getByText("2 columns, 2 rows").waitFor();
  await p.click('#pop [aria-label="2 columns, 2 rows"]');
  await p.keyboard.type("Fruit");
  await p.keyboard.press("Tab");
  await p.keyboard.type("Price");
  await p.keyboard.press("Tab");
  await p.keyboard.type("Apples | red");
  await p.keyboard.press("Tab");
  await p.keyboard.type("3");
  // Tab after the last cell starts a new row, Enter goes down.
  await p.keyboard.press("Tab");
  await p.keyboard.type("Pears");
  await p.keyboard.press("Enter");
  await p.keyboard.type("Plums");
  await p.keyboard.press("Shift+Enter");
  await p.keyboard.type("- [x] sweet");
  await p.keyboard.press("Escape");
  await words("\nFruit | Price\nApples \\| red | 3\nPears | \nPlums<br>- [x] sweet | ");
  let t = await table();
  await pause(450);
  // The plus on the right adds a column and starts writing in its head.
  let at = await spot(p, t.id);
  await p.mouse.click(at.x + at.w / 2 + 24, at.y);
  await p.keyboard.type("Shop");
  await p.keyboard.press("Escape");
  await words("\nFruit | Price | Shop\nApples \\| red | 3 | \nPears |  | \nPlums<br>- [x] sweet |  | ");
  t = await table();
  assert.equal(t.cols.length, 3);
  await pause(450);
  at = await spot(p, t.id);
  await p.mouse.click(at.x, at.y + at.h / 2 + 24);
  await p.keyboard.type("Kiwis");
  await p.keyboard.press("Escape");
  assert.match((await claude.call("look")).text, /\| Apples \\\| red \| 3 \| {2}\|\n[^]*\| Kiwis \| {2}\| {2}\|/);
  // All of it is undone in steps.
  await p.keyboard.press("ControlOrMeta+z");
  await words("\nFruit | Price | Shop\nApples \\| red | 3 | \nPears |  | \nPlums<br>- [x] sweet |  | ");
});

test("cells from a spreadsheet become a table, a row gets a colour, a column goes, a border is pulled", async () => {
  await p.mouse.move(640, 300);
  await p.evaluate(() => {
    const d = new DataTransfer();
    d.setData("text/plain", "City\tPeople\tRain\nDelhi\t33\t790\nPune\t7\t720\n");
    document.dispatchEvent(new ClipboardEvent("paste", { clipboardData: d, bubbles: true, cancelable: true }));
  });
  await words("\nCity | People | Rain\nDelhi | 33 | 790\nPune | 7 | 720");
  let t = await table();
  await pause(500);
  const at = await spot(p, t.id), left = at.x - at.w / 2, top = at.y - at.h / 2;
  // The last row, then its button.
  await p.mouse.click(left + 20, top + at.h - 12);
  await p.click('#bar [aria-label^="This row"]');
  await p.click('#pop [aria-label="green"]');
  await words("\nCity | People | Rain\nDelhi | 33 | 790\nPune {green} | 7 | 720");
  await p.mouse.click(left + at.w - 12, top + 12);
  await p.click('#bar [aria-label^="This column"]');
  await p.click('#pop .row:has-text("Delete this column")');
  await words("\nCity | People\nDelhi | 33\nPune {green} | 7");
  t = await table();
  const old = t.cols[0], x = await spot(p, t.id);
  await p.mouse.move(x.x - x.w / 2 + (x.w * t.cols[0]) / (t.cols[0] + t.cols[1]), x.y);
  await p.mouse.down();
  await p.mouse.move(x.x - x.w / 2 + (x.w * t.cols[0]) / (t.cols[0] + t.cols[1]) + 60, x.y, { steps: 5 });
  await p.mouse.up();
  t = await table();
  assert.ok(Math.abs(t.cols[0] - old - 60) < 3 && Math.abs(t.w - t.cols[0] - t.cols[1]) < 1, JSON.stringify(t.cols));
});

test("an arrow hangs on a row, follows when rows come and when its words change, and an agent sees which one", async () => {
  await claude.call("draw", { lines: "Prices:\n  | What | Euro |\n  | Apples | 3 |\n  | Pears | 4 |\nShop [left of Prices]" });
  await p.waitForFunction(() => (window as any).whiteboard.items.size === 2);
  await pause(600);
  const t = await table(), at = await spot(p, t.id), shop = await spot(p, (await all()).find((i) => i.text === "Shop").id);
  await p.click('#dock [aria-label="Arrow"]');
  await p.mouse.click(shop.x, shop.y);
  await p.mouse.click(at.x, at.y + at.h / 2 - 12);
  const arrow = async () => (await all()).find((i) => i.kind === "arrow");
  assert.equal((await arrow()).to_row, "Pears");
  await claude.call("draw", { lines: "Prices:\n  | Plums | 6 |" });
  await p.mouse.click(1100, 620);
  await p.mouse.dblclick(at.x - at.w / 2 + 20, at.y + at.h / 2 - 12);
  await p.keyboard.press("ControlOrMeta+a");
  await p.keyboard.type("Williams pears");
  await p.keyboard.press("Escape");
  await p.waitForFunction(() => [...(window as any).whiteboard.items.values()].some((i: any) => i.to_row === "Williams pears"));
  const said = (await claude.call("look")).text;
  assert.match(said, /Shop -> Prices \| Williams pears/);
  assert.match(said, /Person changed "Prices": now has \| Williams pears \| 4 \| instead of \| Pears \| 4 \|/);
  const svg = await (await s.ask("/export.svg")).text();
  // The column grew with the longer word, for everybody.
  assert.ok(svg.includes(">Williams"), svg.match(/>[^<>]*<\/text>/g)?.join());
});

test("numbers stand on the right when the line of dashes says so, and stay there when a word changes", async () => {
  await claude.call("draw", { lines: "Prices:\n| What | Price {green} |\n|---|---:|\n| Bread with butter | 3 |\n| Cake | 12 |" });
  await words("Prices\nWhat | Price {right} {green}\nBread with butter | 3\nCake | 12");
  await p.keyboard.press("1");
  await rest(p);
  // Where the ink of a cell begins and ends, from the edges of its column.
  const ink = (row: number, column: number) => p.evaluate(([row, column]) => {
    const w = (window as any).whiteboard, t = [...w.items.values()].find((i: any) => i.kind === "table"), v = w.view, c = document.querySelector("canvas")!, d = c.width / c.clientWidth;
    const from = t.cols.slice(0, column).reduce((a: number, b: number) => a + b, 0), high = 36, top = t.y + t.h - (3 - row!) * high;
    const x = Math.round((t.x + from - v.x) * v.zoom * d), y = Math.round((top + 6 - v.y) * v.zoom * d), wide = Math.round(t.cols[column!] * v.zoom * d), tall = Math.round((high - 12) * v.zoom * d);
    const px = c.getContext("2d")!.getImageData(x, y, wide, tall).data, dark: number[] = [];
    for (let k = 0; k < px.length; k += 4) if (px[k + 3]! > 200 && px[k]! + px[k + 1]! + px[k + 2]! < 420) dark.push((k / 4) % wide);
    return [Math.min(...dark) / d / v.zoom, (wide - Math.max(...dark)) / d / v.zoom] as [number, number];
  }, [row, column] as const);
  for (const [row, column, end] of [[1, 0, 0], [2, 0, 0], [1, 1, 1], [2, 1, 1]] as const) {
    // The table may still be on its way into view when the machine is slow.
    let at = await ink(row, column);
    for (let k = 0; k < 40 && !(at[end] > 11 && at[end] < 18); k++) await pause(250), at = await ink(row, column);
    assert.ok(at[end] > 11 && at[end] < 18, `row ${row}, column ${column}: ${at}`);
  }
  // New words in the head: the column keeps its colour and its side, and an agent reads both.
  const t = await table();
  await p.mouse.dblclick(...await p.evaluate((t: any) => { const v = (window as any).whiteboard.view; return [(t.x + t.cols[0] + 20 - v.x) * v.zoom, (t.y + t.h - 3 * 36 + 18 - v.y) * v.zoom] as [number, number]; }, t));
  await p.keyboard.press("ControlOrMeta+a");
  await p.keyboard.type("Euro");
  await p.keyboard.press("Escape");
  await words("Prices\nWhat | Euro {right} {green}\nBread with butter | 3\nCake | 12");
  assert.match((await claude.call("look")).text, /\| What \| Euro \{green\} \|\n {2}\|---\|---:\|\n/);
});
