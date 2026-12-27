// Numbers about a thing: written by hand and by an agent, and what they come to, the same on the page and in a picture.
import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import type { Browser, Page } from "playwright-core";
import { browser, newFile, open, overHttp, rest, run, spot, start, stopAll } from "./kit.ts";

let b: Browser;
before(async () => {
  b = await browser();
});
after(stopAll);

const LINES = ["# Numbers", "Backend [size 12 GB]:", "  Cache [size 4 GB, time 3 ms]", "  Index [size 8,400 MB, cost $1,200.50]", "Pipeline -> Report [time 2 s]", "inside Pipeline:", "  Parse [time 3 ms, cost 1,200]",
  "  Layer [x6, time 250 ms]", "  Rest [version 2]", "Second [same as Pipeline]", "Mixed:", "  One [size 4 GB]", "  Two [size 3 pages]", "Whole [cost 1,000]", "inside Whole:", "  Half [cost 700]", "  Other half [cost 700.5]"];
const doors = (p: Page): Promise<any[]> => p.evaluate(() => (window as any).whiteboard.doors());
const says = async (p: Page) => (await doors(p)).map((d) => d.words).sort();

/** Every place a sum can stand: on the line of the name, beside its second line, below it, in an open box, on a frame without a name. */
const PLACES = ["Network [time 12 ms, memory 2 GB]:", "  Frames -> Block [x12] -> Up [time 1 ms, memory 400 MB] -> Second block [same as Block, x4]", "inside Block:", "  Norm [time 0.1 ms, memory 20 MB] -> Attention [time 0.5 ms, memory 80 MB, tokens 1,200]",
  "A part with a long name [size 3 GB]:", "  Small [size 4 GB, x3]", "Two lines of a name that goes on for much longer than the frame [cost $900]:", "  One [cost $400] -> Two [cost $700.5]", "! Repeated part [section, x3, icon cart, cost 10]:", "  Seat [cost 5, x4]"];
test("both sides add up alike and draw the sign at the same place, closed and open", async () => {
  const OVER = ["Hamburg [memory 24 GB]", "  Web 1, Web 2 -> Database [memory 26 GB]", "  Web 1", "  Web 2", "Vienna [same as Hamburg, memory 24 GB]"];
  for (const lines of [LINES, PLACES, OVER]) {
    const s = await start(newFile("numbers.board.json"));
    await run(["draw", s.file], lines);
    const p = await open(b, s.address, { w: 1500, h: 1100, calm: true });
    if (lines === LINES) assert.deepEqual(await says(p), ["2 \u00b7 400.5 over", "3 \u00b7 time 1.5 s \u00b7 \u2026", "same as Pipeline", "size 12.4 of 12 GB, 0.4 over \u00b7 time 3 ms \u00b7 \u2026", "size: units differ"].sort());
    if (lines === OVER) assert.deepEqual(await says(p), ["3 \u00b7 26 of 24 GB, 2 over", "as Hamburg \u00b7 2 over"]);
    for (const level of [1, 2]) {
      await p.evaluate((l) => (window as any).whiteboard.level(l, false), level);
      await rest(p);
      const svg = await (await s.ask(`/export.svg?level=${level}`)).text();
      const theirs = [...svg.matchAll(/<rect x="([\d.-]+)" y="([\d.-]+)" width="([\d.]+)" height="22" rx="11"[^>]*>\s*<text x[^>]*>([^<]*)</g)].map((m) => ({ words: m[4]!, x: +m[1]!, y: +m[2]!, w: +m[3]! })).filter((m) => !/^\u00d7/.test(m.words));
      const mine = await doors(p);
      assert.equal(mine.length, theirs.length, `level ${level}: ${JSON.stringify([mine, theirs])}`);
      for (const t of theirs) assert.ok(mine.some((m) => m.words === t.words && [m.x - t.x, m.y - t.y, m.w - t.w].every((d) => Math.abs(d) < 0.2)), `level ${level}: ${JSON.stringify([t, mine])}`);
    }
  }
});

test("where there is no room for all of it, one sees it when one points there or chooses the box", async () => {
  const s = await start(newFile("point.board.json"));
  await run(["draw", s.file], PLACES);
  const p = await open(b, s.address, { w: 1500, h: 1100, calm: true });
  await rest(p);
  /** All words that the canvas writes now. */
  const written = () => p.evaluate(() => {
    const C = CanvasRenderingContext2D.prototype, old = C.fillText, out: string[] = [];
    C.fillText = function (t: string, x: number, y: number) { out.push(t); return old.call(this, t, x, y); };
    try { (window as any).whiteboard.render(performance.now()); } finally { C.fillText = old; }
    return out;
  });
  const all = "same as Block \u00b7 time 0.6 ms \u00b7 memory 100 MB \u00b7 tokens 1,200", at = await spot(p, "second-block");
  assert.ok(!(await written()).includes(all));
  await p.mouse.move(at.x, at.y);
  assert.ok((await written()).includes(all));
  await p.mouse.move(5, 500);
  assert.ok(!(await written()).includes(all));
  await p.mouse.click(at.x, at.y);
  await p.mouse.move(5, 500);
  assert.ok((await written()).includes(all));
});

test("a person writes numbers into one field, a wrong one stays there with a word, and the sum follows", async () => {
  const s = await start(newFile("hand.board.json"));
  await run(["draw", s.file], ["Team:", "  Cache", "  Index [size 2 GB]"]);
  const p = await open(b, s.address), a = await overHttp(s.address);
  await rest(p);
  const at = await spot(p, "cache"), field = '[aria-label="Numbers about it"]';
  await p.mouse.click(at.x, at.y);
  await p.click('#bar [aria-label^="Meaning"]');
  await p.fill(field, "large");
  await p.keyboard.press("Enter");
  assert.equal(await p.getAttribute(field, "aria-invalid"), "true");
  await p.fill(field, "size 400 MB, cost 1,200");
  await p.keyboard.press("Enter");
  await p.waitForFunction(() => (window as any).whiteboard.doors().some((d: any) => d.words === "size 2.4 GB \u00b7 cost 1,200"));
  assert.match((await a.call("look")).text, /Team \[size 2.4 GB inside, cost 1,200 inside\]:\n {2}Cache \[size 400 MB, cost 1,200\]/);
  await a.call("draw", { lines: "Cache [size none, time 3 ms]" });
  await p.waitForFunction(() => (window as any).whiteboard.doors().some((d: any) => d.words === "cost 1,200 \u00b7 time 3 ms \u00b7 \u2026"));
  await p.click('#bar [aria-label^="Meaning"]');
  assert.equal(await p.inputValue(field), "cost 1,200, time 3 ms");
  await p.fill(field, "");
  await p.keyboard.press("Enter");
  await p.waitForFunction(() => (window as any).whiteboard.all.get("cache").facts === null);
  // The board says it back in the words of a person.
  assert.match((await a.call("look")).text, /took away its cost and time/);
});
