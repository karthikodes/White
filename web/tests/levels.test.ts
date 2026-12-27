// Boxes inside boxes on the page: what one sees, going in and out, opening where they stand, and moving things between them.
import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import type { Browser, Page } from "playwright-core";
import { browser, open, overHttp, pause, rest, run, start, stopAll } from "./kit.ts";

let b: Browser;
before(async () => {
  b = await browser();
});
after(stopAll);

const COFFEE = ["# Coffee", "Customer -> Shop: picks beans", "Shop -> Orders -> Roastery", "Shop -> Bank: pays",
  "inside Shop:", "  Landing -> Plan -> Checkout", "  ? Can people pause?", "inside Orders:", "  Queue -> Worker", "inside Shop / Checkout:", "  Basket -> Address -> Payment", "  ! Card refused"];
const board = async () => {
  const s = await start();
  await run(["draw", s.file], COFFEE);
  return s;
};
/** What this person sees, by name, and what is stored. */
const seen = (p: Page): Promise<Record<string, any>> => p.evaluate(() => Object.fromEntries([...(window as any).whiteboard.items.values()].filter((i: any) => i.kind !== "arrow").map((i: any) => [i.text.split("\n")[0], { ...i }])));
const stored = (p: Page): Promise<Record<string, any>> => p.evaluate(() => Object.fromEntries([...(window as any).whiteboard.all.values()].filter((i: any) => i.kind !== "arrow").map((i: any) => [i.text.split("\n")[0], { ...i }])));
const names = async (p: Page) => Object.keys(await seen(p)).sort().join(", ");
const at = (p: Page, name: string, dx = 0.5, dy = 0.5) => p.evaluate(([n, dx, dy]) => {
  const w = (window as any).whiteboard, i: any = [...w.items.values()].find((i: any) => i.kind !== "arrow" && i.text.split("\n")[0] === n);
  return [(i.x + i.w * (dx as number) - w.view.x) * w.view.zoom, (i.y + i.h * (dy as number) - w.view.y) * w.view.zoom] as [number, number];
}, [name, dx, dy] as const);
const where = (p: Page) => p.locator("#path").isHidden().then((h) => (h ? [] : p.locator("#path button:not(.up)").allInnerTexts()));
const twice = async (p: Page, name: string) => (await p.mouse.dblclick(...await at(p, name)), await rest(p));
const tapTwice = async (p: Page, name: string) => {
  const [x, y] = await at(p, name);
  await p.touchscreen.tap(x, y);
  await p.touchscreen.tap(x, y);
  await rest(p);
};
const drag = async (p: Page, from: [number, number], to: [number, number]) => {
  await p.mouse.move(...from);
  await p.mouse.down();
  await p.mouse.move((from[0] + to[0]) / 2, (from[1] + to[1]) / 2, { steps: 4 });
  await p.mouse.move(...to, { steps: 4 });
  await p.mouse.up();
  await pause(120);
};
const PAGE = "Bank, Customer, Orders, Roastery, Shop";

test("a closed box is a name, a double click or Enter goes in, every Escape comes out once", async () => {
  const s = await board(), p = await open(b, s.address);
  assert.equal(await names(p), PAGE);
  await twice(p, "Shop");
  assert.equal(await names(p), "Can people pause?, Checkout, Landing, Plan");
  assert.deepEqual(await where(p), ["Shop"]);
  await p.mouse.click(...await at(p, "Checkout"));
  await p.keyboard.press("Enter");
  await rest(p);
  assert.equal(await names(p), "Address, Basket, Card refused, Payment");
  assert.deepEqual(await where(p), ["Shop", "Checkout"]);
  // One level by its name, and in again.
  await p.click('#path button:text-is("Shop")');
  await rest(p);
  assert.deepEqual(await where(p), ["Shop"]);
  await twice(p, "Checkout");
  // Twice quickly, while it is still on its way.
  await p.keyboard.press("Escape");
  await pause(60);
  await p.keyboard.press("Escape");
  await rest(p);
  assert.equal(await names(p), PAGE);
  assert.deepEqual(await where(p), []);
  // The sign with the number goes in with one click.
  const [x, y] = await at(p, "Orders", 1, 1);
  await p.mouse.click(x - 24, y + 3);
  await rest(p);
  assert.equal(await names(p), "Queue, Worker");
  // And the title goes back to the page.
  await p.click("#title");
  await rest(p);
  assert.equal(await names(p), PAGE);
});

test("zooming goes in and out by itself, and the picture does not jump", async () => {
  const s = await board(), p = await open(b, s.address), [x, y] = await at(p, "Shop", 0.5, 0.6);
  /** Where Plan is on the screen, on whatever level it is. */
  const plan = () => p.evaluate(async () => {
    const w = (window as any).whiteboard, i: any = [...w.all.values()].find((i: any) => i.text === "Plan");
    return w.onScreen(i.id) as [number, number, number];
  });
  await p.mouse.move(x, y);
  let was = await plan(), inside = false;
  for (let k = 0; k < 60; k++) {
    await p.keyboard.down("ControlOrMeta");
    await p.mouse.wheel(0, k < 30 ? -30 : 30);
    await p.keyboard.up("ControlOrMeta");
    await pause(20);
    const now = await plan(), grown = now[2] / was[2];
    assert.ok(Math.abs(Math.log(grown)) < 0.4, `${k}: ${grown}`);
    // Every point keeps its place around the pointer.
    for (const n of [0, 1] as const) assert.ok(Math.abs(now[n]! - ([x, y][n]! + (was[n]! - [x, y][n]!) * grown)) < 1.5, `${k}: ${was} ${now}`);
    was = now;
    if (k === 29) inside = (await where(p)).join() === "Shop";
  }
  assert.ok(inside, "zooming in goes in");
  assert.deepEqual(await where(p), [], "and out");
});

test("two fingers go in and out on a phone, in one go", async () => {
  const s = await board(), p = await open(b, s.address, { w: 390, h: 780, touch: true }), [x, y] = (await at(p, "Shop", 0.5, 0.6)).map(Math.round) as [number, number];
  const cdp = await p.context().newCDPSession(p);
  const touch = (type: string, ...pts: [number, number][]) => cdp.send("Input.dispatchTouchEvent", { type: type as "touchStart", touchPoints: pts.map(([x, y], id) => ({ x, y, id })) });
  const spread = (d: number): [number, number][] => [[x, y - Math.round(d)], [x, y + Math.round(d)]], size = () => p.evaluate(() => { const w = (window as any).whiteboard, i: any = [...w.all.values()].find((i: any) => i.text === "Plan"); return w.onScreen(i.id)[2] as number; });
  await touch("touchStart", ...spread(20));
  const start = await size();
  for (let d = 24; d <= 330; d *= 1.12) await touch("touchMove", ...spread(d));
  await rest(p);
  // Still the same two fingers.
  assert.deepEqual(await where(p), ["Shop"]);
  const far = await size();
  assert.ok(far > start * 8, `${start} ${far}`);
  for (let d = 320; d >= 20; d /= 1.12) await touch("touchMove", ...spread(d));
  await touch("touchMove", ...spread(20));
  await rest(p);
  assert.deepEqual(await where(p), []);
  assert.ok(Math.abs((await size()) / start - 1) < 0.02, `as large as before: ${start} ${await size()}`);
  await touch("touchEnd");
  // Two quick taps do it, too.
  await rest(p);
  await tapTwice(p, "Shop");
  assert.deepEqual(await where(p), ["Shop"]);
});

test("what is written, dropped and drawn in a box stays in it, for everybody", async () => {
  const s = await board(), p = await open(b, s.address), q = await open(b, s.address);
  await twice(p, "Orders");
  const [x, y] = await at(p, "Queue");
  await p.mouse.dblclick(x, y + 190);
  await p.keyboard.type("Mails wait here");
  await p.keyboard.press("Escape");
  await p.waitForFunction(() => [...(window as any).whiteboard.items.values()].some((i: any) => i.text === "Mails wait here"));
  // Lines are pasted where one is.
  await p.evaluate(() => {
    const d = new DataTransfer();
    d.setData("text/plain", "Packer -> Van");
    document.dispatchEvent(new ClipboardEvent("paste", { clipboardData: d, bubbles: true, cancelable: true }));
  });
  await p.waitForFunction(() => [...(window as any).whiteboard.items.values()].some((i: any) => i.text === "Van"));
  await q.waitForFunction(() => [...(window as any).whiteboard.all.values()].some((i: any) => i.text === "Van"));
  const all = await stored(q);
  for (const n of ["Mails wait here", "Packer", "Van"]) assert.equal(all[n].inside, all.Orders.id, n);
  assert.equal(await names(q), PAGE, "the other one sees the page");
  // An agent works on the page meanwhile. Here nothing moves.
  const view = await p.evaluate(() => JSON.stringify((window as any).whiteboard.view)), agent = await overHttp(s.address);
  await agent.call("draw", { lines: "Roastery -> Packing" });
  await q.waitForFunction(() => [...(window as any).whiteboard.items.values()].some((i: any) => i.text === "Packing"));
  await pause(500);
  assert.equal(await p.evaluate(() => JSON.stringify((window as any).whiteboard.view)), view);
  assert.ok(!(await names(p)).includes("Packing"));
  // The box one is in is taken away: one stands on the page, and not in nothing.
  await q.mouse.click(...await at(q, "Orders"));
  await q.keyboard.press("Delete");
  await p.waitForFunction(() => [...(window as any).whiteboard.items.values()].some((i: any) => i.text === "Customer"));
  assert.deepEqual(await where(p), []);
  assert.match((await q.locator("#notes p").allInnerTexts()).join(), /Deleted, with the 5 things inside/);
  await q.locator("#notes").getByRole("button", { name: "Undo" }).last().click();
  await q.waitForFunction(() => [...(window as any).whiteboard.all.values()].some((i: any) => i.text === "Van"));
  // One comes back to where one was.
  await twice(p, "Shop");
  await pause(300);
  await p.reload();
  await p.waitForFunction(() => (window as any).whiteboard?.app.ready);
  assert.deepEqual(await where(p), ["Shop"]);
});

const apart = (list: any[]) => list.flatMap((a, k) => list.slice(k + 1).filter((c) => c.inside === a.inside && a.x < c.x + c.w && c.x < a.x + a.w && a.y < c.y + c.h && c.y < a.y + a.h).map((c) => `${a.text} and ${c.text}`));
test("levels open where they stand, the rest makes room, and what is stored stays", async () => {
  const s = await board(), p = await open(b, s.address), before = await stored(p);
  await p.keyboard.press("2");
  await rest(p);
  let now = await seen(p);
  assert.equal(await names(p), "Bank, Can people pause?, Checkout, Customer, Landing, Orders, Plan, Queue, Roastery, Shop, Worker");
  assert.deepEqual(apart(Object.values(now)), []);
  assert.ok(now.Landing.x > now.Shop.x && now.Landing.x + now.Landing.w < now.Shop.x + now.Shop.w, "in its box");
  await p.keyboard.press("0");
  await rest(p);
  assert.ok((await names(p)).includes("Basket"));
  await p.keyboard.press("1");
  await rest(p);
  assert.equal(await names(p), PAGE);
  // One box alone: with its sign, with a click where others are open already, and all shut again with Escape.
  await p.keyboard.press("2");
  await rest(p);
  await p.mouse.click(...await at(p, "Checkout"));
  await rest(p);
  assert.ok((await names(p)).includes("Payment"));
  // Dragging counts in the numbers of the board.
  now = await seen(p);
  const [x, y] = await at(p, "Landing"), zoom = await p.evaluate(() => (window as any).whiteboard.view.zoom);
  await p.keyboard.press("Escape");
  await drag(p, [x, y], [x, y - 24 * zoom]);
  const after = await stored(p);
  assert.ok(Math.abs(after.Landing.y - (before.Landing.y - 24)) <= 13, `${before.Landing.y} ${after.Landing.y}`);
  for (const n of ["Shop", "Orders", "Bank", "Customer", "Plan"]) assert.deepEqual([after[n].x, after[n].y, after[n].w, after[n].h], [before[n].x, before[n].y, before[n].w, before[n].h], n);
  // Writing in an open view makes the box as large as its words need, and not as large as it looks.
  await p.mouse.dblclick(...await at(p, "Worker"));
  await p.keyboard.type("\nTakes one order after the other and never two at once, day and night");
  await p.keyboard.press("Escape");
  await pause(300);
  const worker = (await stored(p)).Worker;
  assert.ok(worker.h > before.Worker.h && worker.h < 200, `${worker.h}`);
  assert.equal(worker.inside, before.Orders.id);
  await p.mouse.click(8, 400);
  await p.keyboard.press("Escape");
  await p.keyboard.press("Escape");
  await rest(p);
  assert.equal(await names(p), PAGE);
});

test("things go into a box and out of it: by hand, by button, as one step to undo, and copies bring all along", async () => {
  const s = await board(), p = await open(b, s.address), ids = Object.fromEntries(Object.entries(await stored(p)).map(([n, i]) => [n, i.id]));
  const inside = async (n: string) => (await stored(p))[n].inside ?? null;
  await drag(p, await at(p, "Bank"), await at(p, "Orders"));
  assert.equal(await inside("Bank"), ids.Orders);
  assert.ok(!(await names(p)).includes("Bank"));
  await p.locator("#undo").click();
  await p.waitForFunction(() => [...(window as any).whiteboard.items.values()].some((i: any) => i.text === "Bank"));
  assert.equal(await inside("Bank"), null, "one step");
  // Out of an open box onto the page.
  await p.keyboard.press("2");
  await rest(p);
  const shop = await at(p, "Shop", 0.5, 1);
  await drag(p, await at(p, "Can people pause?"), [shop[0], shop[1] + 70]);
  assert.equal(await inside("Can people pause?"), null);
  assert.deepEqual(apart(Object.values(await seen(p))), []);
  await p.keyboard.press("Escape");
  await p.keyboard.press("Escape");
  await rest(p);
  // By button: two things into a new box, and one of them out again.
  await p.mouse.click(...await at(p, "Bank"));
  await p.keyboard.down("Shift");
  await p.mouse.click(...await at(p, "Can people pause?"));
  await p.keyboard.up("Shift");
  await p.locator("#bar").getByRole("button", { name: "More" }).click();
  await p.locator("#pop").getByRole("button", { name: "Put in a box" }).click();
  await p.keyboard.type("Money");
  await p.keyboard.press("Escape");
  await p.waitForFunction(() => [...(window as any).whiteboard.items.values()].some((i: any) => i.text === "Money"));
  const money = (await stored(p)).Money.id;
  assert.deepEqual([await inside("Bank"), await inside("Can people pause?")], [money, money]);
  await twice(p, "Money");
  await p.mouse.click(...await at(p, "Bank"));
  await p.locator("#bar").getByRole("button", { name: "More" }).click();
  await p.locator("#pop").getByRole("button", { name: "Take out of Money" }).click();
  assert.equal(await inside("Bank"), null);
  await p.keyboard.press("Escape");
  await p.keyboard.press("Escape");
  await rest(p);
  // A copy has everything inside, too, and it is its own.
  const n = Object.keys(await p.evaluate(() => Object.fromEntries((window as any).whiteboard.all))).length;
  await p.mouse.click(...await at(p, "Shop"));
  await p.keyboard.press("ControlOrMeta+d");
  await pause(300);
  const all = await p.evaluate(() => [...(window as any).whiteboard.all.values()].map((i: any) => ({ ...i }))), shops = all.filter((i) => i.text.startsWith("Shop"));
  assert.equal(shops.length, 2);
  assert.ok(all.length > n + 6);
  assert.deepEqual(all.filter((i) => i.text === "Checkout").map((i) => i.inside).sort(), shops.map((i) => i.id).sort());
  assert.equal(all.filter((i) => i.text === "Payment").length, 2);
  await p.reload();
  await p.waitForFunction(() => (window as any).whiteboard?.app.ready);
  assert.equal(await p.evaluate(() => (window as any).whiteboard.all.size), all.length, "and the program has it all");
});

test("what lies deep inside is found, shown, and exported as one sees it", async () => {
  const s = await board(), p = await open(b, s.address);
  await p.keyboard.press("ControlOrMeta+k");
  await p.keyboard.type("Payment");
  await p.keyboard.press("Enter");
  await rest(p);
  assert.deepEqual(await where(p), ["Shop", "Checkout"]);
  assert.equal(await p.evaluate(() => { const w = (window as any).whiteboard; return w.items.get([...w.selection][0]).text; }), "Payment");
  const file = async () => {
    await p.click("#export");
    await p.locator('#pop .ways button:text-is("SVG")').click();
    const [d] = await Promise.all([p.waitForEvent("download"), p.locator("#pop .yes").click()]), chunks: Buffer[] = [];
    for await (const c of await d.createReadStream()) chunks.push(c as Buffer);
    return Buffer.concat(chunks).toString();
  };
  const svg = await file();
  assert.ok(svg.includes("Basket") && !svg.includes("Customer"));
  // One can begin in any box.
  await p.click("#title");
  await rest(p);
  await p.mouse.click(...await at(p, "Roastery"));
  await p.locator("#bar").getByRole("button", { name: "More" }).click();
  await p.locator("#pop").getByRole("button", { name: "Go inside" }).click();
  await rest(p);
  assert.deepEqual(await where(p), ["Roastery"]);
  assert.equal(await p.locator("#empty h1").isVisible(), false);
  await p.mouse.dblclick(500, 300);
  await p.keyboard.type("Roast on Mondays");
  await p.keyboard.press("Escape");
  await pause(200);
  assert.equal((await stored(p))["Roast on Mondays"].inside, (await stored(p)).Roastery.id);
});

test("everything opens at once in every look without a frame that is lost", async () => {
  const s = await board();
  for (const [look, theme] of [["glass", "day"], ["glass", "night"], ["notebook", "auto"]]) {
    const p = await open(b, s.address);
    await p.evaluate(([l, t]) => (localStorage.setItem("whiteboard-look", l!), localStorage.setItem("whiteboard-theme", t!)), [look, theme]);
    await p.reload();
    await p.waitForFunction(() => (window as any).whiteboard?.app.ready);
    const wrong: string[] = [];
    p.on("pageerror", (e) => wrong.push(e.message));
    for (const key of ["0", "1", "3", "0", "1"]) {
      await p.keyboard.press(key);
      await pause(120);
    }
    assert.deepEqual(wrong, [], `${look} ${theme}`);
    await p.close();
  }
});

test("around the box one is in only what fits whole is seen, and nothing jumps on the way in", async () => {
  const s = await start();
  await run(["draw", s.file], ["Farm deliveries [at -400,0]", "Bakery [at 0,0, 240x100]", "Salt [at 80,106, 80x28]", "Shops in the whole city [at 400,0]", "Farm deliveries -> Bakery -> Shops in the whole city", "inside Bakery:", "  Flour -> Dough -> Rest -> Bake"], 0, s.env);
  const p = await open(b, s.address, { w: 1200, h: 760, calm: true });
  /** All words the canvas writes in one picture: how strong, and whether they are whole in the window. */
  const written = () => p.evaluate(() => {
    const w = (window as any).whiteboard, C = CanvasRenderingContext2D.prototype, old = C.fillText, out: { t: string; much: number; whole: boolean }[] = [];
    C.fillText = function (t: string, x: number, y: number) {
      if (this.canvas.id === "board") {
        const m = this.getTransform(), d = this.canvas.width / innerWidth, wide = this.measureText(t).width, left = this.textAlign === "center" ? x - wide / 2 : x;
        const [x0, x1, at] = [(left * m.a + m.e) / d, ((left + wide) * m.a + m.e) / d, (y * m.d + m.f) / d];
        if (x1 > 0 && x0 < innerWidth && at > 0 && at < innerHeight) out.push({ t, much: this.globalAlpha, whole: x0 >= 0 && x1 <= innerWidth });
      }
      return old.call(this, t, x, y);
    };
    try { w.render(performance.now()); } finally { C.fillText = old; }
    return { words: out.filter((o) => o.much > 0.02), inside: !!document.querySelector("#path:not([hidden])") };
  });
  const near = (list: { t: string; much: number }[]) => Math.max(0, ...list.filter((o) => o.t === "Salt").map((o) => o.much));
  const [x, y] = await at(p, "Bakery");
  await p.mouse.move(x, y);
  await p.keyboard.down("Control");
  let last = 1, was = false, steps = 0;
  for (; steps < 90; steps++) {
    const now = await written(), much = near(now.words);
    assert.ok(Math.abs(much - last) < 0.45, `step ${steps}: from ${last} to ${much}, ${was ? "in" : "out"} to ${now.inside ? "in" : "out"}`);
    if (now.inside) assert.deepEqual(now.words.filter((o) => !o.whole), [], `step ${steps}: words that are cut off`);
    [last, was] = [much, now.inside];
    if (was && much === 0) break;
    await p.mouse.wheel(0, -4);
    await rest(p);
  }
  await p.keyboard.up("Control");
  assert.ok(was && last === 0, `after ${steps} steps ${last}`);
  // Moved a little, so that all of the neighbour is in the window: it is there, faintly.
  // Two fingers, so a little sideways as well: a wheel that only goes up and down is that of a mouse, and zooms. And for 180 ms after the
  // last turn all of it still belongs to the zoom before.
  await pause(300);
  await p.mouse.wheel(1, 150);
  await rest(p);
  const moved = await written(), much = near(moved.words);
  assert.ok(moved.inside && much > 0.2 && much < 0.8, `${much}`);
  // One is all the way in. What is in the box is there, and nothing else.
  await p.keyboard.press("1");
  await p.evaluate(() => { const w = (window as any).whiteboard; w.enter([...w.all.values()].find((i: any) => i.text === "Bakery").id); });
  await rest(p);
  assert.deepEqual([...new Set((await written()).words.map((o) => o.t))].sort(), ["Bake", "Dough", "Flour", "Rest"]);
});
