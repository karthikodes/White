// One inside for several boxes: what one sees of it, where one comes out, and what stays when a box goes.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { after, before, test } from "node:test";
import type { Browser, Page } from "playwright-core";
import { browser, newFile, open, overHttp, rest, run, start, stopAll } from "./kit.ts";

let b: Browser;
before(async () => {
  b = await browser();
});
after(stopAll);

const STEPS = ["# Steps", "Shop -> Step -> Step two [same as Step] -> Bank", "inside Step:", "  Read -> Think -> Write", "inside Bank:", "  Vault -> Check [same as Step]"];
const board = async (lines = STEPS) => {
  const s = await start(newFile("steps.board.json"));
  await run(["draw", s.file], lines);
  return s;
};
const names = (p: Page): Promise<string> => p.evaluate(() => [...(window as any).whiteboard.items.values()].filter((i: any) => i.kind !== "arrow").map((i: any) => i.text).sort().join(", "));
const stored = (p: Page): Promise<Record<string, any>> => p.evaluate(() => Object.fromEntries([...(window as any).whiteboard.all.values()].filter((i: any) => i.kind !== "arrow").map((i: any) => [i.text, { inside: i.inside, same: i.same }])));
const at = (p: Page, name: string): Promise<[number, number]> => p.evaluate((n) => {
  const w = (window as any).whiteboard, i: any = [...w.items.values()].find((i: any) => i.kind !== "arrow" && i.text === n);
  return [(i.x + i.w * 0.5 - w.view.x) * w.view.zoom, (i.y + i.h * 0.5 - w.view.y) * w.view.zoom];
}, name);
const twice = async (p: Page, name: string) => (await p.mouse.dblclick(...await at(p, name)), await rest(p));
const where = async (p: Page) => (await p.locator("#path").isHidden()) ? [] : [...await p.locator("#path button:not(.up)").allInnerTexts(), ...await p.locator("#path .everywhere").allInnerTexts()];
const PAGE = "Bank, Shop, Step, Step two", STEP = "Read, Think, Write";

test("one goes in by the box that shares, sees where that really is, and comes out where one went in", async () => {
  const s = await board(), p = await open(b, s.address);
  assert.equal(await names(p), PAGE);
  await twice(p, "Step two");
  assert.equal(await names(p), STEP);
  assert.deepEqual(await where(p), ["Step", "also in Step two and 1 more"]);
  await p.keyboard.press("Escape");
  await rest(p);
  assert.deepEqual([await names(p), await where(p)], [PAGE, []]);
  // Deeper: out of Check one is in the Bank again, and not beside Step.
  await twice(p, "Bank");
  await twice(p, "Check");
  assert.deepEqual([await names(p), (await where(p))[0]], [STEP, "Step"]);
  await p.keyboard.press("Escape");
  await rest(p);
  assert.deepEqual([await names(p), await where(p)], ["Check, Vault", ["Bank"]]);
  await p.keyboard.press("Escape");
  await rest(p);
  assert.equal(await names(p), PAGE);
  // The one that has it says who else does, and leads out as ever.
  await twice(p, "Step");
  assert.deepEqual(await where(p), ["Step", "also in Step two and 1 more"]);
  await p.keyboard.press("Escape");
  await rest(p);
  assert.equal(await names(p), PAGE);
  assert.deepEqual((await s.ask("/look")).status, 200);
});

test("coming near with the wheel leads in by that very box, and away out of it again", async () => {
  const s = await board(), p = await open(b, s.address);
  for (const name of ["Step two", "Step"]) {
    await p.keyboard.press("Shift+1");
    await rest(p);
    const [x, y] = await at(p, name), inside = () => p.evaluate(() => (window as any).whiteboard.here?.inside ?? document.querySelector("#path button:not(.up)")?.textContent ?? null);
    await p.mouse.move(x, y);
    const wheel = async (dy: number, want: (now: string) => boolean) => {
      for (let k = 0; k < 60 && !want(await names(p)); k++) {
        await p.keyboard.down("Control");
        await p.mouse.wheel(0, dy);
        await p.keyboard.up("Control");
        await rest(p);
      }
    };
    await wheel(-120, (n) => n === STEP);
    assert.equal(await names(p), STEP, name);
    assert.ok(await inside());
    await wheel(120, (n) => n === PAGE);
    assert.equal(await names(p), PAGE, name);
    // The box one came out of is the one in the middle of what one sees.
    const [a, c] = [await at(p, name), await p.evaluate(() => [innerWidth / 2, innerHeight / 2])];
    assert.ok(Math.hypot(a[0] - c[0]!, a[1] - c[1]!) < 420, `${name}: ${a}`);
  }
});

test("a change in there counts for all, and nothing is lost when the box that has it goes", async () => {
  const s = await board(), p = await open(b, s.address), a = await overHttp(s.address);
  await twice(p, "Step two");
  const [x, y] = await at(p, "Think");
  await p.mouse.click(x, y + 170);
  await p.keyboard.press("b");
  await p.mouse.click(x, y + 200);
  await p.keyboard.type("Mine");
  await p.keyboard.press("Escape");
  await p.keyboard.press("Escape");
  await p.waitForFunction(() => [...(window as any).whiteboard.all.values()].some((i: any) => i.text === "Mine"));
  assert.equal((await stored(p)).Mine.inside, "step");
  while ((await where(p)).length) await p.keyboard.press("Escape"), await rest(p);
  assert.match((await a.call("look")).text, /Step \[4 inside\] -> Step two \[same as Step, 4 inside\]/);
  // Here at once, and on the other side the same.
  await p.mouse.click(...await at(p, "Step"));
  await p.keyboard.press("Delete");
  const here = await stored(p);
  assert.deepEqual([here["Step two"].same, here.Think.inside, here.Mine.inside, here.Check.same, "Step" in here], [null, "step-two", "step-two", "step-two", false]);
  assert.match((await a.call("look")).text, /Step two \[4 inside\]/);
  await p.waitForFunction(() => (window as any).whiteboard.app.saved !== false);
  const file = () => JSON.parse(readFileSync(s.file, "utf8")).items.filter((i: any) => i.inside === "step-two" && i.kind === "box").map((i: any) => i.text).sort();
  for (let k = 0; k < 50 && file().length !== 4; k++) await new Promise((r) => setTimeout(r, 100));
  assert.deepEqual(file(), ["Mine", "Read", "Think", "Write"]);
  await p.keyboard.press("ControlOrMeta+z");
  await p.waitForFunction(() => (window as any).whiteboard.all.get("think")?.inside === "step" && (window as any).whiteboard.all.get("step-two")?.same === "step");
});

test("by hand: another box with this inside, and one gets an inside of its own", async () => {
  const s = await board(["# Hand", "Step", "inside Step:", "  Read -> Think"]), p = await open(b, s.address);
  const more = async (name: string, what: string) => {
    await p.mouse.click(...await at(p, name));
    await p.click('#bar [aria-label^="More"]');
    await p.click(`#pop .row:has-text("${what}")`);
  };
  await more("Step", "Another box with this inside");
  await p.keyboard.press("ControlOrMeta+a");
  await p.keyboard.type("Again");
  await p.keyboard.press("Escape");
  await p.waitForFunction(() => [...(window as any).whiteboard.all.values()].some((i: any) => i.text === "Again" && i.same === "step"));
  await p.keyboard.press("Escape");
  await rest(p);
  await more("Again", "Give it an inside of its own");
  await p.waitForFunction(() => [...(window as any).whiteboard.all.values()].filter((i: any) => i.text === "Read").length === 2);
  const all: any[] = await p.evaluate(() => [...(window as any).whiteboard.all.values()].map((i: any) => ({ ...i })));
  const again = all.find((i) => i.text === "Again");
  assert.deepEqual([again.same, all.filter((i) => i.inside === again.id && i.kind === "box").map((i) => i.text).sort(), all.filter((i) => i.kind === "arrow").length], [null, ["Read", "Think"], 2]);
});

test("on the page and in a picture the sign says the same, as wide as it is", async () => {
  const s = await board(["A very long name of a box that says much", "Other [same as A very long name of a box that says much]", "Third [same as Other]", "inside A very long name of a box that says much:", "  Read"]), p = await open(b, s.address);
  const svg = await (await s.ask("/export.svg")).text(), signs = [...svg.matchAll(/<rect x="([\d.-]+)" y="([\d.-]+)" width="([\d.]+)" height="22"[^>]*>\s*<text[^>]*>(same as [^<]*)</g)].map((m) => [m[4]!, +m[1]!, +m[2]!, +m[3]!]);
  const mine = await p.evaluate(() => (window as any).whiteboard.doors());
  assert.equal(signs.length, 2);
  for (const [words, x, y, w] of signs) {
    const m = mine.find((d: any) => d.words === words && Math.abs(d.x - (x as number)) < 0.2);
    assert.ok(m && Math.abs(m.w - (w as number)) < 0.2 && Math.abs(m.y - (y as number)) < 0.2, `${words}: ${JSON.stringify(mine)}`);
  }
});

test("copied to another board, or after the box that has it is gone, the inside comes along", async () => {
  const s = await board(["# From", "Other", "inside Other:", "  Far", "Step", "inside Step:", "  Read -> Think", "  Deeper [same as Other]", "Two [same as Step]", "Three [same as Step]"]), p = await open(b, s.address);
  const second = await s.ask("/new", { method: "POST", body: {}, page: null }).then((r) => r.json()) as { page: string };
  const q = await open(b, `${s.base}/p/${second.page}`);
  for (const name of ["Two", "Three"]) {
    await p.keyboard.down("Shift");
    await p.mouse.click(...await at(p, name));
    await p.keyboard.up("Shift");
  }
  const copy = () => p.evaluate(() => { const d = new DataTransfer(); document.dispatchEvent(new ClipboardEvent("copy", { clipboardData: d, bubbles: true, cancelable: true })); return d.getData("text/html"); });
  const paste = (o: Page, h: string) => o.evaluate((h) => { const d = new DataTransfer(); d.setData("text/html", h); document.dispatchEvent(new ClipboardEvent("paste", { clipboardData: d, bubbles: true, cancelable: true })); }, h);
  const html = await copy();
  const all = (o: Page): Promise<any[]> => o.evaluate(() => [...(window as any).whiteboard.all.values()].map((i: any) => ({ ...i })));
  const shape = (list: any[]) => {
    const name = (id: string | null) => list.find((i) => i.id === id)?.text ?? null;
    return list.filter((i) => i.kind !== "arrow").map((i) => `${i.text} in ${name(i.inside)} same ${name(i.same)}`).sort();
  };
  await paste(q, html);
  await q.waitForFunction(() => (window as any).whiteboard.all.size === 7);
  assert.deepEqual(shape(await all(q)), ["Deeper in Two same null", "Far in Deeper same null", "Read in Two same null", "Think in Two same null", "Three in null same Two", "Two in null same null"]);
  // The program has the same.
  const kept = await (await s.ask("/look?level=3", { page: second.page })).text();
  assert.match(kept, /Two \[4 inside\]/);
  assert.match(kept, /Three \[same as Two, 4 inside\]/);
  // On the same board they go on sharing, as long as Step is there.
  await paste(p, html);
  await p.waitForFunction(() => (window as any).whiteboard.all.size === 11);
  assert.deepEqual(shape(await all(p)).filter((l) => /same Step/.test(l)).length, 4);
});
