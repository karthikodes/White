// The file survives whatever happens to the program.
import assert from "node:assert/strict";
import { readFileSync, readdirSync, statSync } from "node:fs";
import { dirname } from "node:path";
import { afterEach, test } from "node:test";
import { browser, open, overHttp, pause, start, stopAll } from "./kit.ts";

afterEach(stopAll);

test("killed at any moment, the file is whole and holds a recent state", async () => {
  let s = await start();
  let most = 0;
  for (let round = 0; round < 8; round++) {
    const a = await overHttp(s.address);
    const add = Array.from({ length: 60 }, (_, k) => ({ id: `r${round}-${k}`, text: `Round ${round}, item ${k}` }));
    for (let k = 0; k < 60; k += 10) await a.call("change", { add: add.slice(k, k + 10) });
    // Somewhere between "just changed" and "just saved".
    await pause(180 + round * 25);
    const gone = new Promise((done) => s.child.once("exit", done));
    s.child.kill("SIGKILL");
    // Its lock is free when it is really gone. On a busy computer that takes longer than one would think.
    await gone;
    const file = JSON.parse(readFileSync(s.file, "utf8"));
    assert.ok(file.items.length >= most, `${file.items.length} after ${most}`);
    most = file.items.length;
    s = await start(s.file, undefined, [], s.env);
  }
  assert.ok(most >= 240, `${most} items`);
  await s.stop();
});

test("a normal stop saves the last change, and leaves nothing else in the folder", async () => {
  const s = await start();
  const a = await overHttp(s.address);
  await a.call("change", { add: [{ id: "last", text: "At the last moment" }] });
  await s.stop();
  assert.equal(JSON.parse(readFileSync(s.file, "utf8")).items[0].id, "last");
  assert.deepEqual(readdirSync(dirname(s.file)), ["web-shop.json"]);
  assert.ok(statSync(s.file).size > 100);
});

test("with reduced motion everything is there at once", async () => {
  const s = await start();
  const b = await browser();
  const p = await open(b, s.address, { calm: true });
  const a = await overHttp(s.address);
  await a.call("change", { add: Array.from({ length: 30 }, (_, k) => ({ text: `Item ${k}` })) });
  await p.waitForFunction(() => (window as any).whiteboard.items.size === 30);
  await pause(80);
  const at = await p.evaluate(() => { const { items, view } = (window as any).whiteboard; const i = [...items.values()].pop(); return [(i.x + 20 - view.x) * view.zoom, (i.y + 20 - view.y) * view.zoom]; });
  await p.mouse.click(at[0]!, at[1]!);
  assert.equal(await p.evaluate(() => (window as any).whiteboard.selection.size), 1);
});
