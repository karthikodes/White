// Charts on the real page: drawn as in the pictures of the program, in every look.
import assert from "node:assert/strict";
import { writeFileSync } from "node:fs";
import { after, before, test } from "node:test";
import type { Browser, Page } from "playwright-core";
import { blank, type Item } from "../src/look.ts";
import { planOf, usualSize } from "../src/plot.ts";
import { type Running, browser, open, overHttp, pause, start, stopAll } from "./kit.ts";

let s: Running, b: Browser;
before(async () => {
  b = await browser();
});
after(stopAll);

const TABLES: [style: string, goal: string, text: string][] = [
  ["columns", "", "Bags sold each month\n | Bags\nJan | 210\nFeb | 248\nMar | 236\nApr | 310\nMay {aim} | 372"],
  ["line", "20", "Two shops\n | Downtown | Harbour\nJan | 12 | 5\nFeb | 14 | 8\nMar | 13 | 11\nApr | 18 | 12\nMay | 21 | 13"],
  ["bars", "", "What people order\n | Cups\nFlat white | 1,840\nFilter | 1,210\nEspresso | 960\nIced latte | 640\nTea | 210"],
  ["share", "", "Where the money goes\n | Euro\nBeans | 4,200\nPay | 3,100\nRent | 1,900\nMachines | 800"],
  ["stacked", "", "Orders by day\n | Shop | Web | Post\nMon | 32 | 18 | 6\nTue | 28 | 22 | 8\nWed | 35 | 20 | 11\nThu | 40 | 26 | 9\nFri | 52 | 31 | 14"],
  ["dots", "", "Price and stars\n | Price | Stars\nHouse | 7 | 3.6\nKenya | 14 | 4.7\nDecaf | 9 | 2.9\nPeru | 11 | 4.1"],
  ["ring", "", "Pay by team\n | a month\nBaristas | 9200\nRoastery | 5400\nRiders | 4100\nOffice | 2300"],
  ["columns", "", "This year and last\n | 2025 | 2026\nQ1 | 420 | 610\nQ2 | 510 | 720\nQ3 | 480 | 890\nQ4 | 690 | 1040"],
  ["number", "", "Orders this week\n | Orders\nweek 1 | 820\nweek 2 | 870\nweek 3 | 850\nweek 4 | 960\nlast week | 1120\nthis week | 1,284"],
  ["waterfall", "", "From sales to profit\nSales | 900\nBeans | -320\nPay | -280\nRent | -90\nGrant | +60\nProfit | 270"],
  ["columns", "350: Break even", "Sales and the goal\nJan | 210\nFeb {green} | 248\nMar | -36\nApr | 310\nMay | 372"],
  ["bars", "20", "Two years\n | 2025 | 2026\nBerlin | 12 | 18\nPune | 8 | 14\nLyon | 27 | 22"],
];
/** All of them in rows, each at its usual size. */
export function board(tables = TABLES): Item[] {
  let [x, y, high] = [0, 0, 0];
  return tables.map(([style, goal, text], k) => {
    const i = { ...blank(`t${k}`, "table"), style, goal, text } as Item;
    [i.w, i.h] = usualSize(i);
    if (x + i.w > 1400) [x, y, high] = [0, y + high + 48, 0];
    [i.x, i.y] = [x, y];
    [x, high] = [x + i.w + 48, Math.max(high, i.h)];
    return i;
  });
}
async function show(p: Page, items: Item[]): Promise<void> {
  await p.evaluate((items) => (window as any).whiteboard.put(items), items.map((i) => Object.fromEntries(Object.entries(i).filter(([, v]) => v !== null && v !== ""))));
  await pause(500);
}

test("every word and every mark stands where it stands in a picture of the program, in all looks", { timeout: 120_000 }, async () => {
  s = await start();
  const items = board();
  for (const look of ["day", "night", "notebook"]) {
    const p = await open(b, s.address, { w: 1500, h: 1500, scale: 2, dark: look === "night" });
    if (look === "notebook") {
      await p.evaluate(() => localStorage.setItem("whiteboard-look", "notebook"));
      await p.reload();
      await p.waitForFunction(() => (window as any).whiteboard?.app.ready);
    }
    if (look === "day") await show(p, items);
    await p.addStyleTag({ content: "body > *:not(#board) { visibility: hidden !important }" });
    await p.evaluate(() => { const w = (window as any).whiteboard; w.selection.clear(); Object.assign(w.view, { x: -40, y: -40, zoom: 1 }); w.render(performance.now()); });
    await pause(600);
    const mine = await p.screenshot(), svg = await (await s.ask(`/export.svg?look=${look}`)).text(), theirs = Buffer.from(await (await s.ask(`/export.png?look=${look}`)).arrayBuffer());
    if (process.env.SHOTS) writeFileSync(`${process.env.SHOTS}/page-${look}.png`, mine), writeFileSync(`${process.env.SHOTS}/program-${look}.png`, theirs);
    const [ox, oy] = svg.match(/viewBox="(-?[\d.]+) (-?[\d.]+)/)!.slice(1).map(Number) as [number, number];
    // Every label, and every mark that is small enough to have edges on all sides.
    const spots = items.flatMap((i) => {
      const plan = planOf(i), at = (what: string, x: number, y: number, w: number, h: number) => ({ what: `${i.style}: ${what}`, x: i.x + x - 4, y: i.y + y - 4, w: w + 8, h: h + 8 });
      return [
        ...plan.labels.map((l) => at(l.text, l.x - l.w * l.side, l.y - l.size * 0.6, l.w, l.size * 1.2)),
        ...plan.marks.filter((m) => m.what === "bar" && m.at[2]! > 1 && m.at[3]! > 1).map((m) => at(`a bar in row ${m.row}`, m.at[0]!, m.at[1]!, m.at[2]!, m.at[3]!)),
        ...plan.marks.filter((m) => m.what === "dot").map((m) => at(`a dot in row ${m.row}`, m.at[0]! - m.at[2]!, m.at[1]! - m.at[2]!, 2 * m.at[2]!, 2 * m.at[2]!)),
      ];
    });
    const off = await p.evaluate(async ([mine, theirs, spots, ox, oy]) => {
      const load = async (data: string) => {
        const img = await createImageBitmap(new Blob([Uint8Array.from(atob(data), (c) => c.charCodeAt(0))])), c = new OffscreenCanvas(img.width, img.height).getContext("2d", { willReadFrequently: true })!;
        c.drawImage(img, 0, 0);
        return c;
      };
      const [a, b] = [await load(mine as string), await load(theirs as string)], out: [string, number, number, number][] = [];
      const grey = (c: OffscreenCanvasRenderingContext2D, x: number, y: number, w: number, h: number) => {
        const d = c.getImageData(x, y, w, h).data, all = new Float32Array(w * h);
        for (let k = 0; k < all.length; k++) all[k] = d[k * 4]! * 0.3 + d[k * 4 + 1]! * 0.59 + d[k * 4 + 2]! * 0.11;
        return all;
      };
      for (const { what, x, y, w, h } of spots as { what: string; x: number; y: number; w: number; h: number }[]) {
        const W = Math.round(w * 2), H = Math.round(h * 2), M = 5, one = grey(a, Math.round((x + 40) * 2), Math.round((y + 40) * 2), W, H);
        const two = grey(b, Math.round((x - (ox as number)) * 2) - M, Math.round((y - (oy as number)) * 2) - M, W + 2 * M, H + 2 * M);
        let best = [Infinity, 0, 0];
        for (let dy = -M; dy <= M; dy++) for (let dx = -M; dx <= M; dx++) {
          let sum = 0;
          for (let r = 0; r < H; r++) for (let k = 0; k < W; k++) sum += Math.abs(one[r * W + k]! - two[(r + M + dy) * (W + 2 * M) + k + M + dx]!);
          if (sum < best[0]!) best = [sum, dx, dy];
        }
        out.push([what, best[1]! / 2, best[2]! / 2, best[0]! / (W * H)]);
      }
      return out;
    }, [mine.toString("base64"), theirs.toString("base64"), spots, ox, oy] as const);
    // Half a point is the edge of a letter, drawn by another program. More than that somebody would see.
    const bad = off.filter(([, x, y, much]) => Math.abs(x) > 0.5 || Math.abs(y) > 0.5 || much > 26);
    assert.ok(off.length > 180);
    assert.deepEqual(bad, [], `${look}: ${bad.length} of ${off.length}`);
    await p.context().close();
  }
});

const all = (p: Page): Promise<any[]> => p.evaluate(() => [...(window as any).whiteboard.items.values()].map((i: any) => ({ ...i })));
const words = async (p: Page, want: string | RegExp, n = 0) => {
  const same = async () => { const t = (await all(p)).filter((i) => i.kind === "table")[n]?.text ?? "none"; return typeof want === "string" ? t === want : want.test(t); };
  for (let k = 0; k < 30 && !(await same()); k++) await pause(50);
  assert.ok(await same(), `${JSON.stringify((await all(p)).filter((i) => i.kind === "table").map((i) => i.text))} and not ${want}`);
};
/** Where something in a chart is on the screen. */
const screen = (p: Page, id: string, x: number, y: number) => p.evaluate(([id, x, y]) => { const w = (window as any).whiteboard, i = w.items.get(id); return { x: (i.x + (x as number) - w.view.x) * w.view.zoom, y: (i.y + (y as number) - w.view.y) * w.view.zoom }; }, [id, x, y] as const);
const shot = async (p: Page, name: string) => { if (process.env.SHOTS) await p.screenshot({ path: `${process.env.SHOTS}/${name}.png` }); };

test("Insert has a chart with ten pictures, and the first cell is ready to be written over", async () => {
  s = await start();
  const p = await open(b, s.address, { w: 1280, h: 800 });
  await p.click('#dock [aria-label="Insert"]');
  await p.click('#pop .thing:has-text("Chart")');
  assert.deepEqual(await p.locator("#pop .kinds button span").allInnerTexts(), ["Columns", "Bars", "Line", "Stacked", "Share", "Ring", "Waterfall", "Dots", "Number", "Compare"]);
  await pause(200);
  await shot(p, "kinds");
  await p.click('#pop .kinds [aria-label="Columns"]');
  await p.waitForSelector("#numbers");
  await pause(700);
  await shot(p, "sheet");
  await p.keyboard.type("January");
  await words(p, /\nJanuary \| 210\n/);
  // Tab and Enter go as in a spreadsheet, and the chart changes with every key.
  await p.keyboard.press("Tab");
  await p.keyboard.type("30");
  await words(p, /\nJanuary \| 30\nFeb/);
  await p.keyboard.press("Tab");
  await p.keyboard.type("February");
  await p.keyboard.press("Enter");
  await p.keyboard.type("March");
  await p.keyboard.press("ArrowUp");
  await p.keyboard.press("ArrowRight");
  await p.keyboard.type("99");
  await words(p, "Bags sold each month\n | Bags\nJanuary | 30\nFebruary | 99\nMarch | 236\nApr | 310\nMay | 372");
  // A row and a column more, only by writing there.
  for (let k = 0; k < 4; k++) await p.keyboard.press("ArrowDown");
  await p.keyboard.press("ArrowLeft");
  await p.keyboard.type("June");
  await p.keyboard.press("Tab");
  await p.keyboard.type("400");
  await words(p, /\nMay \| 372\nJune \| 400$/);
  // Each cell is a step to undo, and inserting it together with the first words is one.
  await p.keyboard.press("ControlOrMeta+z");
  await words(p, /\nMay \| 372\nJune \| $/);
  await p.keyboard.press("Escape");
  assert.equal(await p.locator("#numbers").isVisible(), false);
  await words(p, /\nMay \| 372\nJune \| $/);
  assert.equal((await all(p)).length, 1);
  for (let k = 0; k < 8; k++) await p.keyboard.press("ControlOrMeta+z");
  await p.waitForFunction(() => (window as any).whiteboard.items.size === 0);
  // Kinds are found by their names.
  await p.click('#dock [aria-label="Insert"]');
  await p.keyboard.type("pie");
  assert.deepEqual(await p.locator("#pop .thing b").allInnerTexts(), ["Ring"]);
  await p.keyboard.press("Enter");
  await p.waitForSelector("#numbers");
  assert.equal((await all(p))[0].style, "ring");
  await p.context().close();
});

test("on a phone the numbers stand below the chart, and a tap on a mark says its number", async () => {
  s = await start();
  const p = await open(b, s.address, { w: 390, h: 844, touch: true });
  await p.tap('#dock [aria-label="Insert"]');
  await p.tap('#pop .thing:has-text("Chart")');
  await p.tap('#pop .kinds [aria-label="Line"]');
  await p.waitForSelector("#numbers.low");
  await pause(700);
  let [i] = await all(p);
  const top = await screen(p, i.id, 0, 0), low = await screen(p, i.id, i.w, i.h), at = (await p.locator("#numbers").boundingBox())!;
  assert.ok(top.x >= 0 && top.y > 60 && low.x <= 390 && low.y <= at.y, JSON.stringify([top, low, at]));
  assert.ok(at.x === 0 && at.width === 390 && Math.abs(at.y + at.height - 844) < 1);
  await p.keyboard.type("January");
  await words(p, /\nJanuary \| 12/);
  await p.tap('#numbers [aria-label="Close the numbers"]');
  await pause(400);
  [i] = await all(p);
  const s2 = planOf(i).scale!, spot = await screen(p, i.id, s2.from + 1.5 * s2.slot, s2.zero + 14 * s2.per);
  await p.touchscreen.tap(spot.x + 3, spot.y - 4);
  await pause(150);
  assert.equal((await p.locator("#tip").innerText()).replace(/\s+/g, " "), "14 Downtown, Feb");
  await shot(p, "tap");
  await p.context().close();
});

test("numbers from a spreadsheet: a table, one button to a chart, another kind and back", async () => {
  s = await start();
  const p = await open(b, s.address, { w: 1280, h: 800 });
  const paste = (text: string, on = "document") => p.evaluate(([text, on]) => {
    const d = new DataTransfer();
    d.setData("text/plain", text!);
    (on === "document" ? document : document.activeElement!).dispatchEvent(new ClipboardEvent("paste", { clipboardData: d, bubbles: true, cancelable: true }));
  }, [text, on]);
  await p.mouse.move(500, 300);
  await paste("Month\tShop\tWeb\nJan\t12\t5\nFeb\t14\t8\nMar\t13\t11\n");
  await words(p, "\nMonth | Shop | Web\nJan | 12 | 5\nFeb | 14 | 8\nMar | 13 | 11");
  await shot(p, "offer");
  await p.click('#notes button:has-text("Show as chart")');
  await p.waitForFunction(() => [...(window as any).whiteboard.items.values()][0].style === "line");
  let [i] = await all(p);
  assert.deepEqual([i.w, i.h], usualSize(i));
  await p.click('#bar [aria-label^="Another kind"]');
  await pause(200);
  await shot(p, "bar");
  await p.click('#pop .kinds [aria-label="Stacked"]');
  await p.waitForFunction(() => [...(window as any).whiteboard.items.values()][0].style === "stacked");
  // Twice on the chart opens its numbers, and cells are pasted there, too.
  await p.keyboard.press("Escape");
  [i] = await all(p);
  const at = await screen(p, i.id, i.w / 2, i.h / 2);
  await p.mouse.dblclick(at.x, at.y);
  await p.waitForSelector("#numbers");
  await p.locator('#numbers [aria-label="Row 4, column 1"]').click();
  await paste("Mar\t20\t30\nApr\t21\t31\n", "cell");
  await words(p, "\nMonth | Shop | Web\nJan | 12 | 5\nFeb | 14 | 8\nMar | 20 | 30\nApr | 21 | 31");
  await p.fill('#numbers .foot input', "40: Break even");
  await p.waitForFunction(() => [...(window as any).whiteboard.items.values()][0].goal === "40: Break even");
  await p.keyboard.press("Escape");
  await p.click('#bar [aria-label^="Another kind"]');
  await p.click('#pop .row:has-text("Table")');
  await p.waitForFunction(() => { const i = [...(window as any).whiteboard.items.values()][0]; return i.style === "fill" && i.cols.length === 3; });
  await words(p, "\nMonth | Shop | Web\nJan | 12 | 5\nFeb | 14 | 8\nMar | 20 | 30\nApr | 21 | 31");
  await p.context().close();
});

test("a mark says its number, and pulling it changes the number in round steps, with undo", async () => {
  s = await start();
  const p = await open(b, s.address, { w: 1500, h: 1000 });
  const tables: [string, string, string][] = [
    ["columns", "", "Sold\n | Bags\nJan | 210\nFeb {aim} | $248\nMar | 236"], ["bars", "", "Cups\n | Cups\nFilter | 1,210\nTea | 0.4k"],
    ["line", "", "Two shops\n | Downtown | Harbour\nJan | 12 | 5\nFeb | 14 | 8\nMar | 13 | 11"], ["waterfall", "", "Down\nSales | 900\nBeans | -320\nPay | 280\nProfit | 300"],
    ["stacked", "", "Orders\n | Shop | Web | Post\nMon | 32 | 18 | 6\nTue | 28 | 22 | 8\nWed | 35 | -20 | 11"],
  ];
  const items = board(tables);
  items[3]!.text = "Down\nSales | 900\nBeans | -320\nGrant | +60\nProfit | 640";
  await show(p, items);
  await p.evaluate(() => Object.assign((window as any).whiteboard.view, { x: -60, y: -90, zoom: 1 }));
  const text = async (k: number) => (await all(p)).find((i) => i.id === `t${k}`).text as string;
  const pull = async (k: number, row: number, series: number, by: [number, number]) => {
    const i = (await all(p)).find((i) => i.id === `t${k}`) as Item, plan = planOf(i), m = plan.marks.find((m) => (m.what === "bar" || m.what === "dot") && m.row === row && m.series === series);
    const [x, y] = !m ? [plan.scale!.from + (row + 0.5) * plan.scale!.slot, plan.scale!.zero + Number(i.text.split("\n")[row + 2]!.split(" | ")[series + 1]) * plan.scale!.per] : m.what === "dot" ? [m.at[0]!, m.at[1]!] : m.at[4] === 2 ? [m.at[0]! + m.at[2]!, m.at[1]! + m.at[3]! / 2] : [m.at[0]! + m.at[2]! / 2, (i.text.includes("Down") && row === 1) || (k === 4 && row === 2) ? m.at[1]! + m.at[3]! : m.at[1]!];
    const mid = await screen(p, i.id, i.w - 6, 8), at = await screen(p, i.id, x!, y!);
    await p.mouse.click(mid.x, mid.y);
    await p.mouse.move(at.x, at.y + 1);
    await pause(60);
    const tip = await p.locator("#tip").innerText();
    await p.mouse.down();
    await p.mouse.move(at.x + by[0] / 2, at.y + by[1] / 2);
    await p.mouse.move(at.x + by[0], at.y + 1 + by[1], { steps: 4 });
    await pause(50);
    if (k === 0) await shot(p, "pull");
    const pulled = await p.locator("#tip").innerText();
    await p.mouse.up();
    await pause(200);
    return [tip, pulled].map((t) => t.replace(/\s+/g, " "));
  };
  const [tip, now] = await pull(0, 1, 0, [0, -40]);
  assert.equal(tip, "$248 Feb");
  const v = Number((await text(0)).match(/Feb \{aim\} \| \$(\d+)/)![1]);
  assert.ok(v > 290 && v < 330 && v % 5 === 0 && now === `$${v} Feb`, `${await text(0)}, ${now}`);
  await p.keyboard.press("ControlOrMeta+z");
  await pause(250);
  assert.equal(await text(0), items[0]!.text);
  // The way a number is written stays.
  await pull(1, 1, 0, [60, 0]);
  assert.match(await text(1), /Tea \| 0\.\d+k$/);
  assert.notEqual(await text(1), items[1]!.text);
  // Any point of a line, also one without a dot of its own.
  const [said] = await pull(2, 1, 1, [0, -30]);
  assert.equal(said, "8 Harbour, Feb");
  assert.match(await text(2), /Feb \| 14 \| (9|1[0-2])\n/);
  // In a waterfall the sum goes along.
  await pull(3, 1, 0, [0, 24]);
  const t = await text(3), [, beans, profit] = t.match(/Beans \| -(\d+)\nGrant \| \+60\nProfit \| (\d+)/)!.map(Number) as [number, number, number];
  assert.ok(beans > 340 && profit === 900 - beans + 60, t);
  // In a stack the part one pulls changes, wherever it lies, and one below zero is pulled at its lower end.
  const [web] = await pull(4, 1, 1, [0, -26]);
  assert.equal(web, "22 Web, Tue");
  const stack = await text(4), [, tue] = stack.match(/Tue \| 28 \| (\d+) \| 8\n/)!.map(Number) as [number, number];
  assert.ok(tue > 34 && tue < 52 && stack.includes("Mon | 32 | 18 | 6") && stack.includes("Wed | 35 | -20 | 11"), stack);
  await pull(4, 2, 1, [0, 20]);
  const out = Number((await text(4)).match(/Wed \| 35 \| (-?\d+) \| 11/)![1]);
  assert.ok(out < -22 && out > -45, await text(4));
  // Moving the chart itself is still a drag anywhere else.
  const i = (await all(p)).find((i) => i.id === "t0"), at = await screen(p, "t0", i.w - 6, 8);
  await p.mouse.move(at.x, at.y);
  await p.mouse.down();
  await p.mouse.move(at.x + 48, at.y + 24, { steps: 4 });
  await p.mouse.up();
  await pause(200);
  assert.ok((await all(p)).find((o) => o.id === "t0").x > i.x + 30);
  await p.context().close();
});

test("an agent draws a chart in lines, changes one number, and that mark glides there", async () => {
  s = await start();
  const p = await open(b, s.address, { w: 1280, h: 800 }), claude = await overHttp(s.address);
  const lines = "Sales [columns, goal 350]:\n  | Jan | 210 |\n  | Feb | 248 |\n  | Mar | 236 |\n";
  await claude.call("draw", { lines });
  await p.waitForFunction(() => (window as any).whiteboard.items.size === 1);
  await pause(1500);
  assert.ok((await claude.call("look")).text.includes(lines.trimEnd()));
  assert.ok((await claude.call("picture")).image!.length > 5000);
  const [i] = await all(p);
  assert.deepEqual([i.w, i.h], usualSize(i));
  // Where the second column ends, some time after its number changed.
  const plan = planOf({ ...i, text: i.text.replace("248", "120") } as Item), m = plan.marks.find((m) => m.what === "bar" && m.row === 1)!, old = planOf(i).marks.find((m) => m.what === "bar" && m.row === 1)!;
  assert.ok(m.at[1]! > old.at[1]! + 30);
  const blue = async (y: number) => { const at = await screen(p, i.id, m.at[0]! + 15, y), png = await p.screenshot({ clip: { x: at.x, y: at.y, width: 1, height: 1 } }); return png.toString("base64"); };
  const full = await blue(m.at[1]! + 20), high = old.at[1]! + 12, low = m.at[1]! - 6;
  assert.equal(await blue(high), full);
  await claude.call("draw", { lines: "Sales:\n  | Feb | 120 |" });
  // On its way it is lower than before and still higher than in the end.
  const seen = new Set<boolean>();
  for (let k = 0; k < 12; k++) seen.add((await blue(low)) === full);
  assert.ok(seen.has(true), "it jumped");
  await pause(700);
  assert.notEqual(await blue(low), full);
  assert.match((await claude.call("look")).text, /\| Feb \| 120 \|/);
  await claude.close();
  await p.context().close();
});

test("a hundred charts on one board stay quick", async () => {
  s = await start();
  const p = await open(b, s.address, { w: 1600, h: 1000 }), a = await overHttp(s.address);
  const kinds = ["columns", "stacked", "bars", "line", "share", "ring", "waterfall", "dots", "number", "chart"];
  for (let r = 0; r < 10; r++) {
    const add = kinds.map((style, k) => {
      const many = ["line", "stacked", "columns", "chart"].includes(style) ? 3 : style === "dots" ? 2 : 1, rows = Array.from({ length: style === "line" ? 24 : 12 }, (_, n) => [`Name ${n}`, ...Array.from({ length: many }, (_, m) => Math.round(200 + 150 * Math.sin(n + m * 2 + k)))].join(" | "));
      return { id: `c${r}x${k}`, kind: "table", style, text: [`Chart ${r}${k}`, ["What", ...Array.from({ length: many }, (_, m) => `Shop ${m}`)].join(" | "), ...rows].join("\n"), x: k * 760, y: r * 760 };
    });
    const said = await a.call("change", { add });
    assert.equal(said.wrong, false, said.text);
  }
  await a.close();
  // Opened anew, all of them are there at once.
  await p.reload();
  await p.waitForFunction(() => (window as any).whiteboard?.items.size >= 100);
  await p.keyboard.press("1");
  await pause(1500);
  const worked = p.evaluate(() => new Promise<number[]>((done) => {
    const t: number[] = [], after = new MessageChannel();
    let began = 0;
    after.port1.onmessage = () => { t.push(performance.now() - began); t.length < 60 ? requestAnimationFrame(f) : done(t.slice(2)); };
    const f = () => { began = performance.now(); after.port2.postMessage(0); };
    requestAnimationFrame(f);
  }));
  for (let k = 0; k < 55; k++) await p.mouse.wheel(4, 6);
  const t = (await worked).sort((x, y) => x - y), half = t[Math.floor(t.length / 2)]!;
  console.log(`# half of the frames within ${half.toFixed(1)} ms, 9 of 10 within ${t[Math.floor(t.length * 0.9)]!.toFixed(1)}`);
  assert.ok(half < (process.env.CI ? 24 : 8));
  await p.context().close();
});
