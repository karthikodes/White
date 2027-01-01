// The basics, with mouse and keys as a person does them, in all looks and at phone size. Silence is a failure too: each
// drop, paste and click must do something or say why not.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { after, before, test } from "node:test";
import type { Browser, Page } from "playwright-core";
import { browser, enter, pause, spot, start, stopAll } from "./kit.ts";

let b: Browser;
before(async () => {
  b = await browser();
});
after(stopAll);

const all = (p: Page): Promise<any[]> => p.evaluate(() => [...(window as any).whiteboard.items.values()].map((i: any) => ({ ...i })));
const one = async (p: Page, text: string) => (await all(p)).find((i) => i.text === text);
/** Something new on the board, or words for the person. */
const speaks = (p: Page) => p.locator("#notes p").allInnerTexts();
const overlaps = (list: any[]) => {
  const l = list.filter((i) => !["arrow", "section", "legend"].includes(i.kind));
  return l.flatMap((a, k) => l.slice(k + 1).filter((c) => a.x < c.x + c.w && c.x < a.x + a.w && a.y < c.y + c.h && c.y < a.y + a.h).map((c) => `${a.text} and ${c.text}`));
};
const drop = (p: Page, files: [name: string, type: string, b64: string][], x: number, y: number) => p.evaluate(([files, x, y]) => {
  const d = new DataTransfer();
  for (const [name, type, b64] of files as [string, string, string][]) d.items.add(new File([Uint8Array.from(atob(b64), (c) => c.charCodeAt(0))], name, { type }));
  for (const k of ["dragenter", "dragover", "drop"]) document.querySelector("canvas")!.dispatchEvent(new DragEvent(k, { dataTransfer: d, bubbles: true, cancelable: true, clientX: x as number, clientY: y as number }));
}, [files, x, y] as const);
const DOT = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

for (const [look, w, h] of [["day", 1280, 800], ["night", 1280, 800], ["notebook", 1280, 800], ["day", 390, 780]] as const) {
  const small = w < 700;
  test(`the basics, ${look}, ${w} wide`, async (t) => {
    const s = await start(), c = await b.newContext({ viewport: { width: w, height: h }, hasTouch: small, isMobile: small, permissions: ["clipboard-read", "clipboard-write"] });
    await c.addInitScript((l) => {
      localStorage.setItem("whiteboard-look", l === "notebook" ? l : "glass");
      localStorage.setItem("whiteboard-theme", l === "notebook" ? "auto" : l);
    }, look);
    const p = await c.newPage(), errors: string[] = [];
    p.on("pageerror", (e) => errors.push(e.message));
    await enter(p, s.address);
    await p.waitForFunction(() => (window as any).whiteboard?.app.ready);
    const does = (name: string, f: () => Promise<void>) => t.test(name, f);
    const at = async (text: string) => spot(p, (await one(p, text)).id);
    /** Presses a button in the dock. On a phone the bar of what is chosen stands there, until one lets go of it. */
    const dock = async (name: string) => {
      if (small && !(await p.locator("#bar").isHidden())) await p.keyboard.press("Escape");
      await p.click(`#dock [aria-label="${name}"]`);
    };
    const [x1, y1, x2, y2] = small ? [110, 150, 280, 330] : [300, 200, 760, 220];

    await does("nine buttons in the dock, each with a name", async () => {
      assert.deepEqual((await p.locator("#dock button .word").allInnerTexts()).map((t) => t.trim()), ["Select", "Box", "Note", "Text", "Arrow", "Pen", "Insert", "Tidy", "Ask AI"]);
    });
    await does("double click and write", async () => {
      // Beside the starts, which are in the middle of an empty board.
      await p.mouse.dblclick(small ? 190 : 130, small ? 100 : 300);
      await p.keyboard.type("First idea");
      await p.keyboard.press("Escape");
      await p.waitForFunction(() => (window as any).whiteboard.items.size === 1);
      await p.keyboard.press("ControlOrMeta+a");
      await p.keyboard.press("Backspace");
    });
    await does("a box by its button, click and write, exactly where it was clicked", async () => {
      for (const [x, y, words] of [[x1, y1, "First"], [x2, y2, "Second"]] as const) {
        await dock("Box");
        await p.mouse.click(x, y);
        await p.keyboard.type(words);
        await p.keyboard.press("Escape");
        await p.waitForFunction((t) => [...(window as any).whiteboard.items.values()].some((i: any) => i.text === t), words);
        const m = await at(words);
        assert.ok(Math.abs(m.x - x) < 14 && Math.abs(m.y - y) < 14, `${words}: ${m.x}, ${m.y}`);
      }
    });
    await does("an arrow from one to the other, and it follows", async () => {
      const [m, n] = [await at("First"), await at("Second")];
      await dock("Arrow");
      await p.keyboard.press("Escape");
      await dock("Arrow");
      await p.mouse.move(m.x, m.y);
      await p.mouse.down();
      await p.mouse.move(n.x, n.y, { steps: 8 });
      await p.mouse.up();
      const arrow = (await all(p)).find((i) => i.kind === "arrow"), [a, z] = [await one(p, "First"), await one(p, "Second")];
      assert.deepEqual([arrow?.from, arrow?.to], [a.id, z.id]);
      await p.keyboard.press("Escape");
      await p.mouse.move(n.x, n.y + 6);
      await p.mouse.down();
      await p.mouse.move(n.x + (small ? -20 : 90), n.y + 126, { steps: 8 });
      await p.mouse.up();
      assert.ok((await one(p, "Second")).y - z.y > 100);
    });
    await does("larger at the corner", async () => {
      const m = await at("Second"), was = await one(p, "Second");
      await p.mouse.click(m.x, m.y);
      await pause(120);
      const corner = await p.evaluate((i) => { const v = (window as any).whiteboard.view; return [(i.x + i.w - v.x) * v.zoom + 4, (i.y + i.h - v.y) * v.zoom + 4]; }, was) as [number, number];
      await p.mouse.move(...corner);
      await p.mouse.down();
      await p.mouse.move(corner[0] + 48, corner[1] + 48, { steps: 6 });
      await p.mouse.up();
      const now = await one(p, "Second");
      assert.ok(now.w >= was.w + 36 && now.h >= was.h + 36, `${was.w} to ${now.w}`);
    });
    await does("a chosen thing brings its own buttons, and they cover neither it nor the dock", async () => {
      await p.locator("#bar").waitFor();
      const [bar, m] = [(await p.locator("#bar").boundingBox())!, await at("Second")];
      assert.ok(m.y < bar.y || m.y > bar.y + bar.height, "over the item");
      for (const name of ["Colour", "Copy", "Delete"]) assert.ok(await p.locator(`#bar .word:text-is("${name}")`).count(), name);
    });
    await does("copy beside it, delete, undo, redo", async () => {
      const size = async () => (await all(p)).length, n = await size();
      await p.keyboard.press("ControlOrMeta+d");
      assert.equal(await size(), n + 1);
      await p.keyboard.press("Delete");
      assert.equal(await size(), n);
      await p.keyboard.press("ControlOrMeta+z");
      await p.waitForFunction((n) => (window as any).whiteboard.items.size === n + 1, n);
      await p.keyboard.press("ControlOrMeta+Shift+z");
      await p.waitForFunction((n) => (window as any).whiteboard.items.size === n, n);
    });
    await does("pasted copies lie to the side, each a step further", async () => {
      const m = await at("First");
      await p.mouse.click(m.x, m.y);
      await p.keyboard.press("ControlOrMeta+c");
      const first = (n: number) => p.waitForFunction((n) => [...(window as any).whiteboard.items.values()].filter((i: any) => i.text === "First").length === n, n);
      await p.keyboard.press("ControlOrMeta+v");
      await first(2);
      await p.keyboard.press("ControlOrMeta+v");
      await first(3);
      const places = (await all(p)).filter((i) => i.text === "First").map((i) => [i.x, i.y].join());
      assert.equal(new Set(places).size, 3, places.join(" "));
      await p.keyboard.press("ControlOrMeta+z");
      await p.keyboard.press("ControlOrMeta+z");
      await first(1);
    });
    await does("words from elsewhere come into free room", async () => {
      await p.keyboard.press("Escape");
      const before = await all(p), m = await at("First");
      await p.evaluate(() => navigator.clipboard.writeText("Milk\nBread\nCoffee"));
      await p.mouse.move(m.x, m.y);
      await p.keyboard.press("ControlOrMeta+v");
      await p.waitForFunction((n) => (window as any).whiteboard.items.size > n, before.length);
      await pause(100);
      assert.deepEqual(overlaps(await all(p)), []);
    });
    await does("a picture is there when it is dropped, and what cannot be shown says why", async () => {
      const n = (await all(p)).length;
      await drop(p, [["cat.png", "image/png", DOT]], small ? 195 : 420, 520);
      await p.waitForFunction((n) => (window as any).whiteboard.items.size === n + 1, n);
      for (const [name, type] of [["plan.pdf", "application/pdf"], ["old.xyz", ""]] as const) {
        const [had, said] = [(await all(p)).length, (await speaks(p)).join()];
        await drop(p, [[name, type, "JVBERi0xLjQK"]], 200, 500);
        await pause(300);
        assert.ok((await all(p)).length > had || (await speaks(p)).join() !== said, `silence after ${name}`);
      }
    });
    await does("Insert has the rest, and finds it by a word", async () => {
      const was = overlaps(await all(p));
      await dock("Insert");
      assert.deepEqual(await p.locator("#pop .thing b").allInnerTexts(), ["Template", "File", "Table", "Section", "Heading", "Checklist", "Chart", "Line"]);
      await p.fill('#pop [aria-label="Find something to insert"]', "todo");
      assert.deepEqual(await p.locator("#pop .thing b").allInnerTexts(), ["Checklist"]);
      await p.keyboard.press("Enter");
      await p.keyboard.type("Buy milk");
      await p.keyboard.press("Escape");
      assert.ok(await one(p, "[ ] Buy milk"));
      // A picture stays where it was dropped, everything that finds its own place finds a free one.
      assert.deepEqual(overlaps(await all(p)), was);
    });
    await does("zoom with the wheel, and back to everything", async () => {
      const zoom = () => p.evaluate(() => (window as any).whiteboard.view.zoom), z = await zoom();
      await p.mouse.move(w / 2, h / 2);
      await p.keyboard.down("ControlOrMeta");
      await p.mouse.wheel(0, -300);
      await p.keyboard.up("ControlOrMeta");
      await pause(300);
      assert.ok((await zoom()) > z);
      await p.keyboard.press("1");
      await pause(600);
      // Everything can be seen, and nothing lies under the dock.
      const low = await p.evaluate(() => { const { items, view: v } = (window as any).whiteboard; return Math.max(...[...items.values()].filter((i: any) => i.kind !== "arrow").map((i: any) => (i.y + i.h - v.y) * v.zoom)); });
      assert.ok(low <= (small ? (await p.locator("#dock").boundingBox())!.y : h), `${low}`);
    });
    await does("Tidy shows first, covers nothing, and leaves nothing on top of something else", async () => {
      await dock("Tidy");
      await p.locator("#trial").waitFor();
      await pause(700);
      const trial = (await p.locator("#trial").boundingBox())!, lowest = await p.evaluate(() => { const { items, view: v } = (window as any).whiteboard; return Math.max(...[...items.values()].filter((i: any) => i.kind !== "arrow").map((i: any) => (i.y + i.h - v.y) * v.zoom)); });
      assert.ok(lowest <= trial.y, `${lowest} and ${trial.y}`);
      await p.click("#trial .yes");
      assert.deepEqual(overlaps(await all(p)), []);
    });
    await does("the picture is sharp", async () => {
      await p.click("#export");
      const [d] = await Promise.all([p.waitForEvent("download"), p.click("#pop .yes")]), png = readFileSync((await d.path())!);
      const wide = await p.evaluate(() => { const l = [...(window as any).whiteboard.items.values()].filter((i: any) => i.kind !== "arrow"); return Math.max(...l.map((i: any) => i.x + i.w)) - Math.min(...l.map((i: any) => i.x)); });
      assert.ok(png.readUInt32BE(16) >= wide * 2, `${png.readUInt32BE(16)} points for ${wide}`);
    });
    if (!small) await does("the keys are one key away, and cover the board but not the dock", async () => {
      await p.keyboard.press("?");
      const keys = p.getByRole("dialog", { name: "Shortcuts" });
      await keys.waitFor();
      const [k, dock] = [(await keys.boundingBox())!, (await p.locator("#dock").boundingBox())!];
      assert.ok(k.y > 0 && k.y + k.height <= h && k.x >= dock.x + dock.width, `${k.x} and ${dock.x + dock.width}`);
      assert.equal(await keys.evaluate((e) => e.scrollHeight > e.clientHeight + 1), false);
      await p.keyboard.press("?");
      await keys.waitFor({ state: "hidden" });
    });
    await does("everything is there after a reload", async () => {
      const n = (await all(p)).length;
      await pause(300);
      await p.reload();
      await p.waitForFunction((n) => (window as any).whiteboard?.items.size === n, n);
    });
    assert.deepEqual(errors, []);
    await c.close();
  });
}
