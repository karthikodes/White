// The page and the program draw the same board. The cases are written by the Rust test
// `the_page_and_the_program_agree`; here the page has to come to the same answers.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { blank, heightFor, type Fields, type Item } from "../src/look.ts";
import { LOOKS, badgeOf, bodyOf, full, inLine, inWords, setPaint, tone, wash, type LookName } from "../src/paint.ts";
import { neurons, plates } from "../src/layers.ts";
import { rows } from "../src/rich.ts";
import { routes } from "../src/route.ts";

interface Case {
  items: Fields[];
  routes: Record<string, [number, number][]>;
  pauses: Record<string, [number, number, number][]>;
  heights: Record<string, number>;
  open: string[];
}
const { cases, paints, parts, rich } = JSON.parse(readFileSync(new URL("./shared-cases.json", import.meta.url), "utf8")) as { cases: Case[]; parts: { w: number; h: number; times: number; plates: number[]; dots: [number, number][][]; r: number }[]; rich: { item: Fields; room: number; rows: [number, number, number, number, string, [string, number, number, string | null][]][] }[]; paints: { items: Fields[]; looks: Record<LookName, { inks: Record<string, string[]>; worn: unknown[][] }> } };
const n = (v: number) => (Math.sign(v) * Math.round(Math.abs(v) * 100)) / 100;

test("two items that almost touch still have an arrow with two ends", () => {
  for (let gap = 0; gap < 12; gap += 0.05) {
    const box = (id: string, x: number, y: number) => ({ ...blank(id, "box"), x, y, w: 100, h: 60 }) as Item;
    for (const b of [box("b", 100 + gap, 0), box("b", 0, 60 + gap), box("b", -100 - gap, 0.2), box("b", 0.2, -60 - gap)]) {
      const l = { ...blank("l", "arrow"), from: "a", to: "b" } as Item;
      const r = routes(new Map([box("a", 0, 0), b, l].map((i) => [i.id, i]))).get("l")!;
      assert.ok(r.points.length > 1, `gap ${gap}`);
    }
  }
});

test("arrows take the same way, and carry their words at the same place, in the page and in the program", () => {
  let count = 0;
  for (const [k, c] of cases.entries()) {
    const items = new Map(c.items.map((f) => [f.id!, { ...blank(f.id!, f.kind!), ...f } as Item]));
    const found = routes(items, new Map(), new Set(c.open));
    assert.equal(found.size, Object.keys(c.routes).length, `case ${k}`);
    for (const [id, points] of Object.entries(c.routes)) {
      const r = found.get(id)!;
      assert.deepEqual([...r.points, r.label].map((p) => [n(p[0]), n(p[1])]), points, `case ${k}, arrow ${id}`);
      assert.deepEqual(r.pauses.map((p) => p.map(n)), c.pauses[id] ?? [], `case ${k}, pauses of arrow ${id}`);
      count++;
    }
  }
  assert.ok(count > 500);
});

test("words break into lines at the same places", () => {
  for (const c of cases) {
    for (const f of c.items) {
      if (f.kind !== "box" && f.kind !== "table") continue;
      assert.equal(heightFor({ ...blank(f.id!, f.kind), ...f } as Item), c.heights[f.id!]);
    }
  }
});

test("the parts of a neural network look the same in the page and in the program", () => {
  for (const p of parts) {
    const q = plates(p.w, p.h, p.times), [dots, r] = neurons(p.w, p.h);
    assert.deepEqual([...[q.high, q.thick, q.back, q.up].map(n), q.count], p.plates);
    assert.deepEqual([dots.map((c) => c.map((d) => d.map(n))), n(r)], [p.dots, p.r]);
  }
});

test("every look gives the same colours in the page and in the program", () => {
  const sorted = (o: object) => Object.fromEntries(Object.entries(o).sort());
  assert.deepEqual(Object.keys(paints.looks).sort(), Object.keys(LOOKS).sort());
  for (const [name, want] of Object.entries(paints.looks)) {
    setPaint(LOOKS[name as LookName]);
    for (const [color, list] of Object.entries(want.inks)) assert.deepEqual([tone(color), inWords(color), inLine(color), full(color), wash(color)], [list[0], list[1], list[2], list[3], list[4]], `${name}, ${color}`);
    paints.items.forEach((f, k) => {
      const i = { ...blank("i", f.kind!), ...f } as Item;
      assert.deepEqual([bodyOf(i), badgeOf(i)].map(sorted), want.worn[k]!.map((o) => sorted(o as object)), `${name}, ${JSON.stringify(f)}`);
    });
  }
});

test("words with Markdown in them stand at the same places", () => {
  assert.ok(rich.length > 100);
  for (const { item, room, rows: want } of rich) {
    const got = rows({ ...blank("i", item.kind!), ...item } as Item, room).map((r) => [n(r.y), n(r.indent), n(r.w), r.size, r.role, r.runs.map((q) => [q.text, n(q.x), n(q.w), q.mark.link])]);
    assert.deepEqual(got, want, `${item.kind}, ${room}: ${item.text}`);
  }
});
