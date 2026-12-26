// The quick ways: growing a map from the keyboard, pasting, pointing, finding, tidying, pictures, before and after.
import assert from "node:assert/strict";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { after, before, beforeEach, test } from "node:test";
import type { Browser, Page } from "playwright-core";
import { type AgentHands, type Running, browser, open, overHttp, pause, spot, start, stopAll } from "./kit.ts";

let s: Running, b: Browser, p: Page, claude: AgentHands;
const all = () => p.evaluate(() => [...(window as any).whiteboard.items.values()].map((i: any) => ({ ...i })));
const byText = async (t: string) => (await all()).find((i) => i.text === t);
const until = (n: number) => p.waitForFunction((n) => (window as any).whiteboard.items.size === n, n);
const selected = () => p.evaluate(() => [...(window as any).whiteboard.selection]);
const clip = (text: string) => p.evaluate((text) => {
  const d = new DataTransfer();
  d.setData("text/plain", text);
  document.dispatchEvent(new ClipboardEvent("paste", { clipboardData: d, bubbles: true, cancelable: true }));
}, text);
const click = async (text: string) => {
  const i = await byText(text), at = await spot(p, i.id);
  await p.mouse.click(at.x, at.y);
};
before(async () => {
  b = await browser();
});
beforeEach(async () => {
  await stopFirst?.();
  s = await start();
  p = await open(b, s.address);
  claude = await overHttp(s.address);
  stopFirst = async () => {
    await p.context().close();
    await claude.close();
    await s.stop();
  };
});
let stopFirst: (() => Promise<void>) | undefined;
after(stopAll);

test("Tab grows the next item, Enter one beside it, and typing never waits", async () => {
  await p.keyboard.press("b");
  await p.mouse.click(500, 400);
  await p.keyboard.type("Shop");
  await p.keyboard.press("Escape");
  await p.keyboard.press("Tab");
  // At once, as somebody types who does not look.
  await p.keyboard.type("Pay");
  await p.keyboard.press("Enter");
  await p.keyboard.press("Enter");
  await p.keyboard.type("Ship");
  await p.keyboard.press("Tab");
  await p.keyboard.type("Track");
  await p.keyboard.press("Enter");
  await until(7);
  // The box is there a moment before its words are, on a slow machine.
  await p.waitForFunction(() => [...(window as any).whiteboard.items.values()].some((i: any) => i.text === "Track"));
  const [shop, pay, ship, track] = await Promise.all(["Shop", "Pay", "Ship", "Track"].map(byText));
  const arrows = (await all()).filter((i) => i.kind === "arrow").map((a) => `${a.from}>${a.to}`);
  assert.deepEqual(arrows.sort(), [`${shop.id}>${pay.id}`, `${shop.id}>${ship.id}`, `${ship.id}>${track.id}`].sort());
  assert.ok(pay.x > shop.x + shop.w && ship.x === pay.x && ship.y >= pay.y + pay.h && track.x > ship.x + ship.w);
  // One with nothing in it leaves nothing behind, and undo takes an item with its words and arrow.
  await p.keyboard.press("Tab");
  await until(9);
  await p.keyboard.press("Escape");
  await until(7);
  assert.deepEqual(await selected(), [track.id]);
  await p.keyboard.press("ControlOrMeta+z");
  await until(5);
});

test("Tab still walks through the buttons when nothing on the board is chosen", async () => {
  await p.locator("#board").focus();
  await p.keyboard.press("Tab");
  assert.notEqual(await p.evaluate(() => document.activeElement!.id), "board");
  assert.equal((await all()).length, 0);
});

test("a Mermaid chart, our own lines and a list become items where the pointer is, words become a note", async () => {
  await p.mouse.move(700, 450);
  await clip("flowchart LR\n  A[Shop] -->|pays| B{Paid?}\n  B -- yes --> C[(Orders)]");
  await until(5);
  await p.waitForFunction(() => (window as any).whiteboard.selection.size === 5);
  assert.equal((await byText("Paid?")).shape, "diamond");
  await p.keyboard.press("ControlOrMeta+z");
  await until(0);
  await clip("Backend:\n  API <-> Cache\n! Slow");
  await until(5);
  assert.equal((await all()).find((i) => i.kind === "arrow").heads, "both");
  await p.keyboard.press("ControlOrMeta+z");
  await until(0);
  await clip("- Fruit\n  - Apple\n  - Pear");
  await until(5);
  await p.keyboard.press("ControlOrMeta+z");
  await until(0);
  await clip("Just a thought: call Ana at 10:30.");
  await until(1);
  assert.equal((await all())[0].kind, "note");
  await clip("graph TD\nA --> B\n???");
  await p.getByText("One line could not be read.").waitFor();
});

test("copying gives other programs lines, and this page the exact items", async () => {
  await claude.call("draw", { lines: "API [red] -> Orders [db]: saves\nOther" });
  await until(4);
  await pause(700);
  await click("API");
  await p.keyboard.down("Shift");
  await click("Orders");
  await p.keyboard.up("Shift");
  const got = await p.evaluate(() => {
    const d = new DataTransfer();
    document.dispatchEvent(new ClipboardEvent("copy", { clipboardData: d, bubbles: true, cancelable: true }));
    return { plain: d.getData("text/plain"), html: d.getData("text/html") };
  });
  assert.equal(got.plain, "API [red] -> Orders [db]: saves");
  assert.match(got.html, /board-items:/);
});

test("hold K, circle something, and the next line in the chat carries it", async () => {
  await claude.call("draw", { lines: "API -> Orders [db]\nFar away [at 900,500]" });
  await until(4);
  await pause(900);
  const a = await spot(p, (await byText("API")).id), o = await spot(p, (await byText("Orders")).id);
  const [x0, y0, x1, y1] = [a.x - a.w / 2 - 20, a.y - 70, o.x + o.w / 2 + 20, o.y + 80];
  await p.mouse.move(x0, y0);
  await p.keyboard.down("k");
  await p.mouse.down();
  for (const [x, y] of [[x1, y0], [x1, y1], [x0, y1], [x0, y0]] as const) await p.mouse.move(x, y, { steps: 6 });
  await p.mouse.up();
  await pause(400);
  await p.keyboard.up("k");
  assert.equal(await p.locator("#pointed").textContent(), "API, Orders");
  await p.keyboard.type("Why two of these?");
  await p.keyboard.press("Enter");
  assert.match((await claude.call("wait", { seconds: 5 })).text, /Person: Why two of these\? \(pointing at API, Orders\)/);
  assert.equal(await p.locator("#pointed").isHidden(), true);
  // A tap on an empty spot says where.
  await p.locator("#board").focus();
  await p.keyboard.press("k");
  await p.mouse.click(x1 + 60, y1 + 60);
  await p.keyboard.type("Put it here");
  await p.keyboard.press("Enter");
  assert.match((await claude.call("wait", { seconds: 5 })).text, /Put it here \(pointing at an empty spot at -?\d+,-?\d+\)/);
});

test("one key finds an item by its words or does something by its name, also among a thousand", async () => {
  const lines = Array.from({ length: 1000 }, (_, k) => `Station ${k} [at ${(k % 40) * 220},${Math.floor(k / 40) * 120}]`);
  lines[777] = "! Nobody knows the password [at 9000,3000]";
  await claude.call("draw", { lines: lines.join("\n") });
  await until(1000);
  await pause(300);
  await p.keyboard.press("ControlOrMeta+k");
  await p.keyboard.type("password");
  assert.equal(await p.locator("#found li").first().textContent(), "Nobody knows the passwordpain");
  await p.keyboard.press("Enter");
  assert.deepEqual(await selected(), [(await byText("Nobody knows the password")).id]);
  await pause(600);
  const at = await spot(p, (await selected())[0]);
  assert.ok(at.x > 200 && at.x < 1240 && at.y > 100 && at.y < 800, JSON.stringify(at));
  const took = await p.evaluate(() => {
    const t = performance.now();
    for (let k = 0; k < 50; k++) (window as any).whiteboard.search(`station ${k}`);
    return (performance.now() - t) / 50;
  });
  console.log(`      1,000 items: one search takes ${took.toFixed(2)} ms`);
  assert.ok(took < 8, `${took}`);
  await p.keyboard.press("ControlOrMeta+k");
  await p.keyboard.type("new note");
  await p.keyboard.press("Enter");
  assert.equal(await p.locator('[data-tool="note"]').getAttribute("aria-pressed"), "true");
});

test("tidying is shown first, and put back or kept as one step", async () => {
  await claude.call("draw", { lines: "A [at 0,0]\nB [at 700,420]\nC [at 200,300]\nA -> B -> C" });
  await until(5);
  await pause(900);
  const old = await all();
  const places = (l: any[]) => l.map((i) => [i.id, i.x, i.y]);
  await p.keyboard.press("ControlOrMeta+k");
  await p.keyboard.type("tidy the board");
  await p.keyboard.press("Enter");
  await p.locator("#trial").waitFor();
  await pause(500);
  assert.notDeepEqual(places(await all()), places(old));
  const saved = async () => (await claude.call("look", { places: true })).text.split("--- ")[0];
  const before = await saved();
  assert.match(before!, /A \[at 0,0/);
  await p.getByRole("button", { name: "Put back" }).click();
  assert.deepEqual(places(await all()), places(old));
  await p.keyboard.press("ControlOrMeta+a");
  await p.getByRole("button", { name: "Tidy", exact: true }).click();
  await p.getByRole("button", { name: "Columns" }).click();
  await p.locator('#trial [aria-pressed="true"]', { hasText: "Columns" }).waitFor();
  // Somebody else moves one of them meanwhile: that stays.
  await claude.call("draw", { lines: "C [at 3000,3000]" });
  await p.waitForFunction(() => [...(window as any).whiteboard.items.values()].some((i: any) => i.x === 3000));
  await p.getByRole("button", { name: "Keep" }).click();
  assert.equal((await byText("C")).x, 3000);
  await pause(100);
  assert.notEqual(await saved(), before);
  await p.keyboard.press("ControlOrMeta+z");
  await p.waitForFunction(() => [...(window as any).whiteboard.items.values()].some((i: any) => i.text === "B" && i.x === 700));
});

test("a pasted or dropped picture is a file next to the board, and in the exports", async () => {
  await p.evaluate(async () => {
    const c = Object.assign(document.createElement("canvas"), { width: 900, height: 600 });
    const g = c.getContext("2d")!;
    g.fillStyle = "#c8322b";
    g.fillRect(0, 0, 900, 600);
    const blob = await new Promise<Blob>((r) => c.toBlob((b) => r(b!), "image/png"));
    const d = new DataTransfer();
    d.items.add(new File([blob], "Red sign.png", { type: "image/png" }));
    window.dispatchEvent(new DragEvent("drop", { dataTransfer: d, clientX: 700, clientY: 400, cancelable: true, bubbles: true }));
  });
  await until(1);
  const i = (await all())[0];
  assert.deepEqual([i.kind, i.w, i.h, i.text], ["image", 480, 320, "Red sign.png"]);
  const folder = join(dirname(s.file), readdirSync(dirname(s.file)).find((f) => f.endsWith(".files"))!);
  assert.deepEqual(readdirSync(folder), [i.src]);
  await pause(600);
  assert.ok(readFileSync(s.file, "utf8").length < 1000, "the picture is not in the board file");
  const red = await p.evaluate(() => {
    const c = document.querySelector<HTMLCanvasElement>("#board")!;
    return [...c.getContext("2d")!.getImageData(700 * (c.width / innerWidth), 400 * (c.height / innerHeight), 1, 1).data];
  });
  assert.deepEqual(red.slice(0, 3), [200, 50, 43]);
  const svg = await (await s.ask("/export.svg")).text();
  assert.match(svg, /<image [^>]*data:image\/png;base64,/);
  assert.match((await claude.call("look")).text, /Red sign\.png \[image\]/);
  // Not a picture, whatever it is called: it comes in as a file.
  await p.evaluate(() => {
    const d = new DataTransfer();
    d.items.add(new File(["<svg/>"], "x.png", { type: "image/png" }));
    window.dispatchEvent(new DragEvent("drop", { dataTransfer: d, clientX: 700, clientY: 400, cancelable: true, bubbles: true }));
  });
  await until(2);
  const card = (await all()).find((c) => c.kind === "box");
  assert.match(card.text, /^x\.png\nPicture, 6 bytes$/);
  assert.ok(existsSync(join(folder, i.src)));
});

test("held down, a button shows the board as it was before the agent's last step", async () => {
  await claude.call("draw", { lines: "API -> Orders" });
  await claude.call("draw", { lines: "Orders => Order book\nAPI -> Cache\nremove API -> Order book" });
  await until(4);
  // Waits until it stands still, too.
  await p.getByRole("button", { name: "Before" }).first().hover();
  await p.mouse.down();
  assert.deepEqual((await all()).map((i) => i.text).sort(), ["", "API", "Orders"]);
  // Something new comes in while it is held: the present is back at once.
  await claude.call("draw", { lines: "Late" });
  await until(5);
  await p.mouse.up();
  assert.ok(await byText("Order book"));
});

test("arrows get heads at the end, at both ends or none", async () => {
  await claude.call("draw", { lines: "A -> B" });
  await until(3);
  await pause(1500);
  const [a, c] = [await spot(p, (await byText("A")).id), await spot(p, (await byText("B")).id)];
  await p.mouse.click((a.x + a.w / 2 + c.x - c.w / 2) / 2, a.y);
  const heads = p.getByRole("button", { name: /^Heads/ });
  await heads.click();
  await pause(60);
  assert.match((await claude.call("look")).text, /A <-> B/);
  await heads.click();
  await pause(60);
  assert.match((await claude.call("look")).text, /A -- B/);
});

test("the page can be installed as an app", async () => {
  const m = await (await fetch(`${s.base}/manifest.json`)).json() as { icons: { src: string; sizes: string }[]; display: string };
  assert.equal(m.display, "standalone");
  for (const i of m.icons) assert.equal((await fetch(s.base + i.src)).status, 200, i.src);
  assert.equal(await p.evaluate(() => (document.querySelector("link[rel=manifest]") as HTMLLinkElement).href), `${s.base}/manifest.json`);
});
