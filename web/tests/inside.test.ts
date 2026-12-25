// The page and the program put the same things at the same places on every level. The cases are written by the Rust test
// `the_page_and_the_program_agree_on_insides`.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { room, unfold, type Rect, type Thing } from "../src/unfold.ts";

type Four = [number, number, number, number];
const cases = JSON.parse(readFileSync(new URL("./inside-cases.json", import.meta.url), "utf8")) as {
  room: { box: Four; inside: Four | null; scale: number; x: number; y: number }[];
  unfold: { items: Thing[]; inside: string | null; level: number; chosen: Record<string, boolean>; open: string[]; places: Record<string, Four>; arrows: Record<string, [unknown, unknown, string, number]> }[];
};
const rect = ([x, y, w, h]: Four): Rect => ({ x, y, w, h });
const near = (a: number, b: number, what: string) => assert.ok(Math.abs(a - b) < 0.002, `${what}: ${a} and ${b}`);

test("the inside of a box is drawn at the same place by both", () => {
  for (const c of cases.room) {
    const r = room(rect(c.box), c.inside && rect(c.inside));
    for (const k of ["scale", "x", "y"] as const) near(r[k], c[k], k);
  }
});

test("levels open to the same places in the page and in the program", () => {
  let places = 0, open = 0, broken = 0;
  for (const [n, c] of cases.unfold.entries()) {
    const got = unfold(new Map(c.items.map((i) => [i.id, i])), c.inside, c.level, new Map(Object.entries(c.chosen)));
    assert.deepEqual([...got.open].sort(), c.open, `case ${n}`);
    assert.deepEqual([...got.places.keys()].sort(), Object.keys(c.places).sort(), `case ${n}`);
    for (const [id, at] of Object.entries(c.places)) {
      const r = got.places.get(id)!;
      [r.x, r.y, r.w, r.h].forEach((v, k) => near(v, at[k]!, `case ${n}, ${id}`));
    }
    const arrows = Object.fromEntries(got.arrows.map((a) => [a.item.id, [a.from ?? got.ends.get(a.item.id)![0], a.to ?? got.ends.get(a.item.id)![1], a.text, a.count]]));
    assert.deepEqual(arrows, c.arrows, `case ${n}`);
    places += got.places.size;
    open += got.open.size;
    broken += Number(got.shape[0] < Infinity || got.shape[1] < Infinity);
    // With the widths it found, it comes to the same without looking for them.
    const again = unfold(new Map(c.items.map((i) => [i.id, i])), c.inside, c.level, new Map(Object.entries(c.chosen)), got.shape);
    assert.deepEqual(again.places, got.places, `case ${n}`);
  }
  assert.ok(places > 300 && open > 30 && broken > 2, `${places} places, ${open} open, ${broken} with broken rows`);
  console.log(`# ${broken} of ${cases.unfold.length} boards have rows that go on below`);
});

test("five thousand items on sixty levels open quickly", () => {
  const items = new Map<string, Thing>();
  let inside: string | null = null;
  for (let level = 0; level < 60; level++) {
    for (let n = 0; n < 84; n++) items.set(`i${level}-${n}`, { id: `i${level}-${n}`, kind: "box", inside, x: (n % 12) * 220, y: Math.floor(n / 12) * 120, w: 160, h: 70 });
    inside = `i${level}-${(level * 7) % 84}`;
  }
  unfold(items, null, 1000, new Map());
  const from = performance.now(), got = unfold(items, null, 1000, new Map()), took = performance.now() - from;
  assert.equal(got.places.size, 5040);
  console.log(`# 5,040 items on 60 levels: ${took.toFixed(1)} ms`);
  // Usually 12 ms.
  assert.ok(took < 250, `${took} ms`);
});
