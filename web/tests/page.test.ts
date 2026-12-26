// What a person can do on the page, done with a real mouse, keyboard and fingers.
import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import { after, before, beforeEach, test } from "node:test";
import type { Browser, Page } from "playwright-core";
import { type Running, browser, enter, item, open, overHttp, pause, run, spot, start, stopAll } from "./kit.ts";

let s: Running, b: Browser, p: Page;
before(async () => {
  // A port of its own: one test stops the program and starts it there again, while other tests start theirs.
  s = await start(undefined, 5700 + Math.floor(Math.random() * 400));
  b = await browser();
});
after(stopAll);
beforeEach(async () => {
  await p?.context().close();
  p = await open(b, s.address);
  await p.keyboard.press("ControlOrMeta+a");
  await p.keyboard.press("Backspace");
  await p.waitForFunction(() => (window as any).whiteboard.items.size === 0);
  await p.keyboard.press("0");
  await pause(500);
});
const all = () => p.evaluate(() => [...(window as any).whiteboard.items.values()].map((i: any) => ({ ...i })));
const chosen = () => p.evaluate(() => [...(window as any).whiteboard.selection]);
const drag = async (x: number, y: number, x2: number, y2: number, steps = 8) => {
  await p.mouse.move(x, y);
  await p.mouse.down();
  await p.mouse.move(x2, y2, { steps });
  await p.mouse.up();
};
const box = async (x: number, y: number, words: string) => {
  await p.keyboard.press("b");
  await p.mouse.click(x, y);
  await p.keyboard.type(words);
  await p.keyboard.press("Escape");
  const id = (await chosen())[0];
  await p.keyboard.press("Escape");
  return id as string;
};

test("double click writes, and an empty text leaves nothing behind", async () => {
  await p.mouse.dblclick(500, 300);
  await p.keyboard.type("An idea worth keeping");
  await p.keyboard.press("Escape");
  const [i] = await all();
  assert.deepEqual([i.kind, i.text], ["text", "An idea worth keeping"]);
  await p.mouse.dblclick(900, 600);
  await p.keyboard.press("Escape");
  assert.equal((await all()).length, 1);
});

test("a box grows with its words and can be reworded, coloured, reshaped and marked", async () => {
  const id = await box(600, 400, "Pay");
  const small = await item(p, id);
  const at = await spot(p, id);
  await p.mouse.dblclick(at.x, at.y);
  await p.keyboard.press("ControlOrMeta+a");
  await p.keyboard.type("Payments, refunds, chargebacks and everything the bank wants to know about them");
  await p.keyboard.press("Escape");
  const big = await item(p, id);
  assert.ok(big.h > small.h && big.w === small.w);
  await p.click('[aria-label="Colour and fill"]');
  await p.click('#pop [aria-label="green"]');
  await p.click('[aria-label="Colour and fill"]');
  await p.click('#pop .ways button:has-text("Filled")');
  await p.click('[aria-label="Shape"]');
  await p.click('#pop [aria-label="cylinder"]');
  await p.click('[aria-label^="Meaning"]');
  await p.click('#pop .row:has-text("Hurts")');
  await p.keyboard.press("x");
  const i = await item(p, id);
  assert.deepEqual([i.color, i.style, i.shape, i.meaning, i.done], ["green", "fill", "cylinder", "pain", true]);
});

test("typing is one undo step, and a drag is one undo step", async () => {
  const id = await box(600, 400, "First");
  const at = await spot(p, id), before = await item(p, id);
  await p.mouse.dblclick(at.x, at.y);
  await p.keyboard.type(" and some more words", { delay: 40 });
  await p.keyboard.press("Escape");
  await p.keyboard.press("Escape");
  await drag(at.x - 60, at.y - 20, at.x + 200, at.y + 90, 20);
  assert.notEqual((await item(p, id)).x, before.x);
  await p.keyboard.press("ControlOrMeta+z");
  await p.waitForFunction(([id, x]) => (window as any).whiteboard.items.get(id).x === x, [id, before.x] as const);
  assert.equal((await item(p, id)).text, "First and some more words");
  await p.keyboard.press("ControlOrMeta+z");
  await p.waitForFunction((id) => (window as any).whiteboard.items.get(id).text === "First", id);
  await p.keyboard.press("ControlOrMeta+Shift+z");
  await p.waitForFunction((id) => (window as any).whiteboard.items.get(id).text !== "First", id);
});

test("arrows: from a dot to an item, from a dot to a new box, and they follow", async () => {
  const [a, c] = [await box(400, 300, "A"), await box(900, 500, "C")];
  const at = await spot(p, a), to = await spot(p, c);
  await p.mouse.click(at.x, at.y);
  await drag(at.x + at.w / 2 + 20, at.y, to.x, to.y);
  const arrow = (await all()).find((i) => i.kind === "arrow")!;
  assert.deepEqual([arrow.from, arrow.to], [a, c]);
  await p.keyboard.press("Escape");
  await p.mouse.click(at.x, at.y);
  await drag(at.x, at.y + at.h / 2 + 20, at.x, at.y + 260);
  await p.keyboard.type("Next");
  await p.keyboard.press("Escape");
  const next = (await all()).find((i) => i.text === "Next")!;
  assert.ok((await all()).some((i) => i.kind === "arrow" && i.from === a && i.to === next.id));
  // Removing an item takes its arrows with it.
  await p.keyboard.press("Escape");
  await p.mouse.click(at.x, at.y);
  await p.keyboard.press("Backspace");
  assert.deepEqual((await all()).map((i) => [i.kind, i.text]).sort(), [["box", "C"], ["box", "Next"]]);
});

test("a section carries what is in it, and resizing keeps to its corner", async () => {
  await p.keyboard.press("s");
  await drag(300, 200, 800, 560);
  await p.keyboard.type("Backend");
  await p.keyboard.press("Enter");
  const section = (await all())[0]!;
  // As large as it was drawn, to the next step of the grid.
  assert.deepEqual([section.kind, section.text, section.w, section.h], ["section", "Backend", 504, 360]);
  assert.deepEqual([section.x % 12, section.y % 12].map(Math.abs), [0, 0]);
  await p.keyboard.press("Escape");
  const inside = await box(500, 400, "Inside"), out = await box(1100, 400, "Outside");
  const [i0, o0] = [await item(p, inside), await item(p, out)];
  await p.keyboard.down("ControlOrMeta");
  // By its name, which stands above the line.
  const name = await p.evaluate((i) => { const v = (window as any).whiteboard.view; return [(i.x - v.x) * v.zoom + 24, (i.y - v.y) * v.zoom - 12]; }, section) as [number, number];
  await p.mouse.move(...name);
  await p.keyboard.up("ControlOrMeta");
  await p.mouse.down();
  await p.keyboard.down("ControlOrMeta");
  await p.mouse.move(name[0] + 40, name[1] + 60, { steps: 6 });
  await p.mouse.up();
  await p.keyboard.up("ControlOrMeta");
  const [i1, o1, s1] = [await item(p, inside), await item(p, out), await item(p, section.id)];
  assert.deepEqual([i1.x - i0.x, i1.y - i0.y, o1.x - o0.x, s1.x - section.x], [40, 60, 0, 40]);
  await p.keyboard.down("ControlOrMeta");
  const corner = await p.evaluate((i) => { const v = (window as any).whiteboard.view; return [(i.x + i.w - v.x) * v.zoom + 4, (i.y + i.h - v.y) * v.zoom + 4]; }, s1) as [number, number];
  await drag(...corner, corner[0] + 100, corner[1] + 40);
  await p.keyboard.up("ControlOrMeta");
  const s2 = await item(p, section.id);
  assert.deepEqual([s2.x, s2.y, s2.w, s2.h], [s1.x, s1.y, 604, 400]);
});

test("items line up with others while dragged", async () => {
  const [a, c] = [await box(400, 300, "A"), await box(800, 500, "B")];
  const at = await spot(p, c);
  const far = (await item(p, c)).y - (await item(p, a)).y;
  await drag(at.x, at.y, at.x + 50, at.y - far + 4, 12);
  assert.equal((await item(p, c)).y, (await item(p, a)).y);
  // Where there is nothing to line up with, things stand on the grid of the board.
  await drag(at.x + 50, at.y - far, at.x + 137, at.y - far + 171, 12);
  assert.deepEqual([(await item(p, c)).x % 12, (await item(p, c)).y % 12].map(Math.abs), [0, 0]);
});

test("select with a frame, duplicate, copy, paste, nudge and delete", async () => {
  await p.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  await box(400, 300, "A");
  await box(700, 300, "B");
  await drag(250, 200, 900, 420);
  assert.equal((await chosen()).length, 2);
  await p.keyboard.press("ControlOrMeta+d");
  assert.equal((await all()).length, 4);
  await p.mouse.move(700, 600);
  await p.keyboard.press("ControlOrMeta+c");
  await p.keyboard.press("ControlOrMeta+v");
  assert.equal((await all()).length, 6);
  const [first] = await chosen();
  const before = await item(p, first);
  await p.keyboard.press("Shift+ArrowRight");
  assert.equal((await item(p, first)).x, before.x + 20);
  await p.keyboard.press("Backspace");
  assert.equal((await all()).length, 4);
});

test("the pen draws a smooth stroke with few points", async () => {
  await p.keyboard.press("p");
  await p.mouse.move(400, 400);
  await p.mouse.down();
  for (let k = 0; k <= 90; k++) await p.mouse.move(400 + k * 4, 400 + Math.sin(k / 9) * 70);
  await p.mouse.up();
  const [i] = await all();
  assert.equal(i.kind, "pen");
  assert.ok(i.points.length / 2 > 12 && i.points.length / 2 < 80, `${i.points.length / 2} points`);
  assert.ok(Math.abs(i.w - 360) < 6 && Math.abs(i.h - 140) < 6);
});

test("the wheel zooms at the pointer, two fingers move, and 1 shows everything", async () => {
  await box(300, 300, "Left");
  const under = () => p.evaluate(() => { const v = (window as any).whiteboard.view; return [v.x + 500 / v.zoom, v.y + 400 / v.zoom, v.zoom]; });
  await p.mouse.move(500, 400);
  const a = await under();
  await p.keyboard.down("Control");
  await p.mouse.wheel(0, -100);
  await p.keyboard.up("Control");
  await pause(100);
  const c = await under();
  assert.ok(c[2]! > a[2]! && Math.abs(c[0]! - a[0]!) < 0.5 && Math.abs(c[1]! - a[1]!) < 0.5);
  await pause(250);
  await p.mouse.wheel(30, 50);
  await pause(100);
  const d = await under();
  assert.ok(d[2] === c[2] && d[0]! > c[0]!);
  await p.keyboard.press("1");
  await pause(700);
  const [i] = await all();
  const at = await spot(p, i.id);
  assert.ok(at.x > 500 && at.x < 940 && at.y > 250 && at.y < 650);
});

test("pictures of the board can be saved", async () => {
  await box(400, 300, "Café <Queue> & 日本");
  await pause(200);
  const svg = await (await s.ask("/export.svg?look=night")).text();
  for (const part of ["Café &lt;Queue&gt;", "&amp;", "日本", "@font-face"]) assert.ok(svg.includes(part), part);
  const [file] = await Promise.all([
    p.waitForEvent("download"),
    p.click("#export").then(() => p.click("#pop .yes")),
  ]);
  const png = readFileSync((await file.path())!);
  assert.equal(png.subarray(1, 4).toString(), "PNG");
  assert.match(file.suggestedFilename(), /^Web-shop\.png$/);
  if (process.env.SHOTS) writeFileSync(`${process.env.SHOTS}/export.png`, png);
});

test("by finger: tap, drag, pinch, hold and tap twice", async () => {
  const id = await box(200, 300, "Finger");
  await pause(300);
  const f = await open(b, s.address, { w: 390, h: 844, touch: true });
  const cdp = await f.context().newCDPSession(f);
  const touch = (type: string, ...pts: [number, number][]) =>
    cdp.send("Input.dispatchTouchEvent", { type: type as "touchStart", touchPoints: pts.map(([x, y], id) => ({ x, y, id })) });
  let at = await spot(f, id);
  await f.touchscreen.tap(at.x, at.y);
  assert.deepEqual(await f.evaluate(() => [...(window as any).whiteboard.selection]), [id]);
  const before = await item(f, id);
  // Straight after the tap, as people do: this is a drag, not a second tap.
  await touch("touchStart", [at.x, at.y]);
  for (let k = 1; k <= 10; k++) await touch("touchMove", [at.x, at.y + k * 12]);
  await touch("touchEnd");
  assert.ok((await item(f, id)).y > before.y + 50);
  // One finger on the board moves the view, two zoom it.
  const v0 = await f.evaluate(() => ({ ...(window as any).whiteboard.view }));
  await touch("touchStart", [100, 150]);
  for (let k = 1; k <= 6; k++) await touch("touchMove", [100 + k * 10, 150]);
  await touch("touchEnd");
  const v1 = await f.evaluate(() => ({ ...(window as any).whiteboard.view }));
  assert.ok(v1.x < v0.x && v1.zoom === v0.zoom);
  await touch("touchStart", [150, 200], [250, 200]);
  for (let k = 1; k <= 8; k++) await touch("touchMove", [150 - k * 8, 200], [250 + k * 8, 200]);
  await touch("touchEnd");
  const v2 = await f.evaluate(() => ({ ...(window as any).whiteboard.view }));
  assert.ok(v2.zoom > v1.zoom * 1.8);
  await f.keyboard.press("1");
  await pause(600);
  await f.touchscreen.tap(60, 160);
  await pause(450);
  await f.touchscreen.tap(200, 180);
  await f.touchscreen.tap(200, 180);
  await f.keyboard.type("Tapped");
  await f.keyboard.press("Escape");
  await pause(200);
  assert.ok((await all()).some((i) => i.text === "Tapped"), "and the other page sees it");
  await f.context().close();
});

test("work done while the program was away is not lost", async () => {
  const id = await box(400, 300, "Before");
  await pause(400);
  const port = Number(new URL(s.address).port);
  await s.stop();
  await p.waitForSelector("#state.bad");
  const at = await spot(p, id);
  await drag(at.x, at.y, at.x + 333, at.y + 150);
  const here = await item(p, id);
  s = await start(s.file, port, [], s.env);
  // It has a new key now. This tab waits, and goes on when the person opens White again.
  await p.waitForFunction(() => (window as any).whiteboard.app.why === "locked");
  const again = await p.context().newPage();
  await enter(again, s.address);
  await p.waitForFunction(() => (window as any).whiteboard.app.linked);
  await again.close();
  await pause(600);
  const kept = JSON.parse(readFileSync(s.file, "utf8")).items.find((i: any) => i.id === id);
  assert.deepEqual([kept.x, kept.y], [here.x, here.y]);
});

test("a thousand items stay smooth", async () => {
  const a = await overHttp(s.address);
  for (let c = 0; c < 4; c++) {
    const add = [], arrows = [];
    for (let k = 0; k < 175; k++) {
      const n = c * 175 + k;
      add.push({ id: `n${n}`, text: `Item number ${n}`, x: (n % 28) * 270, y: Math.floor(n / 28) * 150, ...(n % 5 ? {} : { meaning: "task", kind: "box" }) });
      if (n % 7 < 3 && k > 0) arrows.push(`n${n - 1} -> n${n}`);
    }
    const r = await a.call("change", { add, arrows });
    assert.equal(r.wrong, false, r.text);
  }
  await a.close();
  await p.waitForFunction(() => (window as any).whiteboard.items.size >= 990);
  await p.keyboard.press("1");
  await pause(4600);
  // For each picture: how long after the one before, and how much of that time the page itself needed.
  const frames = () => p.evaluate(() => new Promise<[number, number][]>((done) => {
    const t: [number, number][] = [], after = new MessageChannel();
    let last = performance.now(), began = 0, gap = 0;
    after.port1.onmessage = () => { t.push([gap, performance.now() - began]); t.length < 60 ? requestAnimationFrame(f) : done(t.slice(2)); };
    const f = (now: number) => { gap = now - last; last = now; began = performance.now(); after.port2.postMessage(0); };
    requestAnimationFrame(f);
  }));
  const middle = (t: [number, number][], which: 0 | 1) => t.map((x) => x[which]).sort((x, y) => x - y)[Math.floor(t.length * 0.9)]!;
  const at = await spot(p, "n300");
  await p.mouse.move(at.x, at.y);
  await p.mouse.down();
  const moving = frames();
  for (let k = 0; k < 60; k++) await p.mouse.move(at.x + k * 3, at.y + k * 2);
  const drag = await moving, dragging = middle(drag, 0);
  await p.mouse.up();
  const panned = frames();
  for (let k = 0; k < 60; k++) await p.mouse.wheel(4, 6);
  const pan = await panned, panning = middle(pan, 0), own = Math.max(middle(drag, 1), middle(pan, 1));
  console.log(`# 9 of 10 frames within: dragging ${dragging.toFixed(1)} ms, moving the board ${panning.toFixed(1)} ms, of that the page itself ${own.toFixed(1)} ms`);
  // The machines of GitHub have no graphics card and are shared with others: the same page took 6 to 18 ms there on one day. So there
  // only the work of the page itself counts, and the limit finds a mistake that makes it several times slower. Here it is strict.
  assert.ok(process.env.CI ? own < 50 : dragging < 34 && panning < 34);
});

test("what is inside a box is not drawn on top of the page around it", async () => {
  const s = await start(), p = await open(b, s.address);
  await run(["draw", s.file], ["Customer -> Shop", "inside Shop:", "  Cart -> Pay", "Pay [in Shop] -> Customer"]);
  // The arrow from inside is seen as one from the box.
  await p.waitForFunction(() => (window as any).whiteboard.items.size === 4);
  const texts = () => p.evaluate(() => [...(window as any).whiteboard.items.values()].map((i: any) => i.text).filter(Boolean).sort());
  assert.deepEqual(await texts(), ["Customer", "Shop"]);
  await p.reload();
  await p.waitForFunction(() => (window as any).whiteboard?.app.ready);
  assert.deepEqual(await texts(), ["Customer", "Shop"]);
});
