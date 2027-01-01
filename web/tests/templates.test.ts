// The dock at the left, templates, the small map, the eraser and lining up, used as a person does it.
import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import type { Browser, Page } from "playwright-core";
import { browser, enter, pause, start, stopAll } from "./kit.ts";

let b: Browser;
before(async () => {
  b = await browser();
});
after(stopAll);

const all = (p: Page): Promise<any[]> => p.evaluate(() => [...(window as any).whiteboard.items.values()].map((i: any) => ({ ...i })));
async function open(w = 1280, h = 800): Promise<Page> {
  const s = await start(), c = await b.newContext({ viewport: { width: w, height: h } }), p = await c.newPage();
  await enter(p, s.address);
  await p.waitForFunction(() => (window as any).whiteboard?.app.ready);
  return p;
}
const box = async (p: Page, what: string) => (await p.locator(what).boundingBox())!;
/** Adds things as the page itself does. */
const put = (p: Page, list: object[]) => p.evaluate((list) => (window as any).whiteboard.put(list), list);

test("the dock stands at the left, whole in every window, and what it opens stands beside it", async () => {
  for (const [w, h] of [[1440, 900], [1280, 720], [1000, 600], [760, 480]] as const) {
    const p = await open(w, h), dock = await box(p, "#dock");
    assert.ok(dock.x < 30 && dock.y >= 0 && dock.y + dock.height <= h && dock.height > dock.width, `${w} x ${h}: ${JSON.stringify(dock)}`);
    for (const name of ["Box", "Pen", "Insert"]) {
      await p.click(`#dock [aria-label="${name}"]`);
      const pop = await box(p, "#pop");
      assert.ok(pop.x >= dock.x + dock.width && pop.y >= 0 && pop.y + pop.height <= h, `${name} at ${w} x ${h}: ${JSON.stringify(pop)}`);
      await p.keyboard.press("Escape");
    }
    await p.context().close();
  }
});

test("a template is found by what it is for, lies whole in the window, and goes away with one undo", async () => {
  const p = await open();
  await p.click("#forms");
  await p.waitForFunction(() => document.querySelectorAll("#pop .thing").length >= 30);
  await p.keyboard.type("strong and weak");
  await p.waitForFunction(() => document.querySelectorAll("#pop .thing").length === 1);
  await p.keyboard.press("Enter");
  await p.waitForFunction(() => (window as any).whiteboard.items.size === 6);
  assert.equal((await p.locator("#title").innerText()).trim(), "SWOT");
  await pause(900);
  const inside = await p.evaluate(() => {
    const { items, view } = (window as any).whiteboard, l = [...items.values()];
    return l.filter((i: any) => !((i.x - view.x) * view.zoom > 80 && (i.y - view.y) * view.zoom > 50 && (i.x + i.w - view.x) * view.zoom < innerWidth && (i.y + i.h - view.y) * view.zoom < innerHeight)).map((i: any) => [i.text, (i.x - view.x) * view.zoom, (i.y - view.y) * view.zoom, i.h * view.zoom].join(" ")).join("; ") + "";
  });
  assert.equal(inside, "");
  await p.click("#undo");
  await p.waitForFunction(() => (window as any).whiteboard.items.size === 0);
  await p.context().close();
});

test("a second template goes below what is there and covers nothing", async () => {
  const p = await open();
  await put(p, [{ id: "mine", kind: "box", text: "Mine", x: 0, y: 0, w: 168, h: 72 }]);
  await p.waitForFunction(() => (window as any).whiteboard.items.size === 1);
  await p.click('#dock [aria-label="Insert"]');
  await p.click('#pop .thing:has-text("Template")');
  await p.click('#pop .forms .thing:has-text("Retrospective")');
  await p.waitForFunction(() => (window as any).whiteboard.items.size > 3);
  const list = await all(p), mine = list.find((i) => i.text === "Mine");
  assert.ok(list.filter((i) => i !== mine).every((i) => i.y > mine.y + mine.h), JSON.stringify(list.map((i) => [i.text, i.y])));
  await p.context().close();
});

test("the map shows the board, goes where one presses, and is remembered", async () => {
  const p = await open();
  await put(p, [{ id: "a", kind: "box", text: "Here", x: 0, y: 0, w: 168, h: 72 }, { id: "z", kind: "box", text: "Far", x: 6000, y: 3000, w: 168, h: 72 }]);
  await p.waitForFunction(() => (window as any).whiteboard.items.size === 2);
  assert.ok(await p.locator("#map").isHidden());
  await p.click("#where");
  const at = await box(p, "#map canvas"), was = await p.evaluate(() => (window as any).whiteboard.view.x);
  await p.mouse.move(at.x + 20, at.y + 20);
  await p.mouse.down();
  await p.mouse.move(at.x + at.width - 14, at.y + at.height - 14, { steps: 6 });
  await p.mouse.up();
  const now = await p.evaluate(() => (window as any).whiteboard.view.x);
  assert.ok(now > was + 2000, `${was} to ${now}`);
  await p.reload();
  await p.waitForFunction(() => (window as any).whiteboard?.app.ready);
  assert.ok(await p.locator("#map").isVisible());
  await p.click("#where");
  assert.ok(await p.locator("#map").isHidden());
  await p.context().close();
});

test("the eraser takes pen lines and nothing else, and one undo brings all of them back", async () => {
  const p = await open();
  await put(p, [{ id: "keep", kind: "box", text: "Stays", x: 0, y: 0, w: 168, h: 72 }]);
  await p.waitForFunction(() => (window as any).whiteboard.items.size === 1);
  await p.keyboard.press("1");
  await pause(600);
  await p.keyboard.press("p");
  for (const y of [150, 230, 650]) {
    await p.mouse.move(400, y);
    await p.mouse.down();
    await p.mouse.move(700, y + 10, { steps: 8 });
    await p.mouse.up();
  }
  await p.waitForFunction(() => (window as any).whiteboard.items.size === 4);
  await p.click('#dock [aria-label="Pen"]');
  await p.click('#pop [aria-label="Eraser"]');
  // Down through the two upper lines and over the box, in few large steps as a quick hand does.
  await p.mouse.move(550, 110);
  await p.mouse.down();
  await p.mouse.move(550, 300, { steps: 2 });
  await p.mouse.move(640, 420, { steps: 2 });
  await p.mouse.up();
  await p.waitForFunction(() => (window as any).whiteboard.items.size === 2);
  assert.deepEqual((await all(p)).map((i) => i.kind).sort(), ["box", "pen"]);
  await p.click("#undo");
  await p.waitForFunction(() => (window as any).whiteboard.items.size === 4);
  await p.context().close();
});

test("lining up: edges, equal gaps, and what is in a section goes along", async () => {
  const p = await open();
  await put(p, [
    { id: "s", kind: "section", text: "Part", x: 60, y: 300, w: 300, h: 200 }, { id: "in", kind: "box", text: "In it", x: 90, y: 360, w: 120, h: 60 },
    { id: "a", kind: "box", text: "A", x: 0, y: 0, w: 120, h: 60 }, { id: "b", kind: "box", text: "B", x: 500, y: 100, w: 120, h: 60 }, { id: "c", kind: "box", text: "C", x: 180, y: 160, w: 120, h: 60 },
  ]);
  await p.waitForFunction(() => (window as any).whiteboard.items.size === 5);
  const pick = (...ids: string[]) => p.evaluate((ids) => { const w = (window as any).whiteboard; w.selection.clear(); ids.forEach((i) => w.selection.add(i)); dispatchEvent(new Event("resize")); }, ids);
  const use = async (name: string) => {
    await p.click('#bar [aria-label^="Line them up"]');
    await p.click(`#pop [aria-label="${name}"]`);
    // The same button closes it. Escape would also let go of what is chosen.
    await p.click('#bar [aria-label^="Line them up"]');
    await pause(200);
    return Object.fromEntries((await all(p)).map((i) => [i.id, [i.x, i.y]]));
  };
  await pick("a", "b", "c");
  let at = await use("Equal gaps across");
  assert.deepEqual([at.a![0], at.c![0], at.b![0]], [0, 250, 500]);
  at = await use("Top edges");
  assert.deepEqual([at.a![1], at.b![1], at.c![1]], [0, 0, 0]);
  await pick("a", "s", "in");
  at = await use("Left edges");
  assert.deepEqual([at.a![0], at.s![0], at.in![0]], [0, 0, 30]);
  // One thing alone has nothing to be lined up with.
  await pick("a");
  assert.equal(await p.locator('#bar [aria-label^="Line them up"]').count(), 0);
  await p.context().close();
});
