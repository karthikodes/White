// The small language from outside: over MCP, on the command line, and through a pipe while somebody watches.
import assert from "node:assert/strict";
import { existsSync, mkdtempSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import type { Browser, Page } from "playwright-core";
import { type AgentHands, type Running, browser, open, overHttp, pause, run, start, stopAll } from "./kit.ts";

const SHOP = `# Web shop
// Drawing the backend
Customer -> Storefront
Backend:
  API -> Orders [db]
  API -> Order queue: new order
  Order queue -> Worker -> Payments
Storefront -> API: HTTPS
! Checkout is slow at noon
? One database or two?`;

let s: Running, b: Browser, p: Page, claude: AgentHands;
const count = () => p.evaluate(() => (window as any).whiteboard.items.size);
before(async () => {
  s = await start();
  b = await browser();
  p = await open(b, s.address);
  claude = await overHttp(s.address);
});
after(stopAll);

test("an agent draws, reads the same lines back, and changes them", async () => {
  assert.equal((await claude.call("look")).text, "# Web shop\n(empty)\n--- [page Web shop]");
  const d = await claude.call("draw", { lines: SHOP });
  assert.equal(d.text, "Done: 10 new items, 6 new arrows.\n--- [page Web shop]");
  const looked = (await claude.call("look")).text;
  assert.match(looked, /^# Web shop\n/);
  assert.match(looked, /\n {2}API -> Order queue: new order\n {2}Order queue -> Worker -> Payments\n/);
  assert.equal((await claude.call("draw", { lines: looked })).text, "Nothing changed, it was already like that.\n--- [page Web shop]");
  const e = await claude.call("draw", { lines: "Order queue => Orders queue\nWorkr [red]\nremove Paymnts\nOne database or two? [done]" });
  assert.equal(e.wrong, false);
  assert.match(e.text, /1 new item, 2 changed/);
  assert.match(e.text, /Line 3: there is no "Paymnts"\. Did you mean "Payments"\?/);
  assert.match(e.text, /Line 2: "Workr" is new\. Did you mean "Worker"\?/);
  const bad = await claude.call("draw", { lines: "remove Nothing here" });
  assert.equal(bad.wrong, true);
  assert.match((await claude.call("look", { in: "Backend", places: true })).text, /Orders queue \[at -?\d+,-?\d+, \d+x\d+\]/);
});

test("the older tool still answers, for agents that know it", async () => {
  const r = await claude.call("change", { add: [{ id: "old", text: "From version 1", place: "below customer" }] });
  assert.match(r.text, /^Done\.\nAdded old \[/);
  await claude.call("draw", { lines: "remove From version 1" });
  await p.waitForFunction(() => ![...(window as any).whiteboard.items.values()].some((i: any) => i.text === "From version 1"));
});

test("a pipe shows items while its lines are still coming, and is one step to undo", async () => {
  const before = await count();
  const lines = ["Later:", "  Search [db]", "  Mail -> Search", "  Nope [databse]", "  Mail -> Phone"];
  const drawing = run(["draw", s.file, "--as", "Robot"], lines, 250);
  await p.waitForFunction((n) => (window as any).whiteboard.items.size === n + 2, before);
  await p.waitForFunction(() => (window as any).whiteboard.app.agents.some((a: any) => a.name === "Robot"));
  const { out, code } = await drawing;
  assert.equal(code, 0);
  assert.equal(out, 'Line 4: I do not know "databse" in brackets. Did you mean "database"?\nDone: 4 new items, 2 new arrows.\n');
  await p.waitForFunction((n) => (window as any).whiteboard.items.size === n + 6, before);
  await p.getByRole("button", { name: /undo/i }).last().click();
  await p.waitForFunction((n) => (window as any).whiteboard.items.size === n, before);
});

test("look on the command line, with the board open and without", async () => {
  const open = await run(["look", s.file, "--open"]);
  assert.match(open.out, /^# Web shop\n! Checkout is slow at noon\n/);
  const section = await run(["look", s.file, "--in", "backend"]);
  assert.match(section.out, /\nBackend:\n/);
  const folder = mkdtempSync(join(tmpdir(), "whiteboard-"));
  const drawn = await run(["draw", join(folder, "plan")], ["Idea -> Try it", "Try it -> Ship it"]);
  assert.equal(drawn.out, "Done: 3 new items, 2 new arrows.\n");
  assert.ok(existsSync(join(folder, "plan.board.json")));
  assert.equal((await run(["look", join(folder, "plan")])).out, "# Plan\nIdea -> Try it -> Ship it\n");
  const none = await run(["look", join(folder, "other")]);
  assert.equal(none.code, 1);
  assert.match(none.out, /There is no board/);
});

test("three hundred items are drawn from lines in a moment", async () => {
  const lines = ["# Many"];
  for (let g = 0; g < 10; g++) {
    lines.push(`Part ${g}:`);
    for (let k = 1; k < 20; k++) lines.push(`  Item ${g}.${k >> 1} -> Item ${g}.${k + 9}${k % 5 ? "" : ": words"}`);
  }
  for (let g = 1; g < 10; g++) lines.push(`Part ${g - 1} -> Part ${g}`);
  const other = await start();
  const q = await open(b, other.address);
  const agent = await overHttp(other.address);
  const from = performance.now();
  const r = await agent.call("draw", { lines: lines.join("\n") });
  const took = performance.now() - from;
  assert.match(r.text, /^Done: \d\d\d new items, \d+ new arrows\.\n--- \[page Many\]$/);
  await q.waitForFunction(() => (window as any).whiteboard.items.size > 390);
  const shown = performance.now() - from;
  console.log(`      300 items: answered after ${took.toFixed(0)} ms, on the page after ${shown.toFixed(0)} ms`);
  // Usually half a second in the debug build.
  assert.ok(took < 5000, `${took} ms`);
  assert.equal(JSON.parse((await pause(600), readFileSync(other.file, "utf8"))).format, "board 1");
});

test("an arrow that has to go through a box is told in the terminal as well, and arranging is offered only where it helps", async () => {
  const s = await start(), lines = ["Left [at 0,0]", "Wall [at 300,-1500, 120x3000]", "Right [at 600,0]", "Left -> Right"];
  const said = (await run(["draw", s.file], lines, 0, s.env)).out;
  assert.match(said, /^Look out: the arrow Left -> Right runs through Wall\. Say where one of them stands, such as \[below X\]\.$/m);
  const t = await start(), a = await overHttp(t.address);
  assert.match((await a.call("draw", { lines: lines.join("\n") })).text, /Left -> Right runs through Wall\. arrange tidies\./);
  await a.call("arrange");
  assert.doesNotMatch((await a.call("draw", { lines: "Right -> End" })).text, /Look out/);
});
