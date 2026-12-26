// Charts are read and laid out in the same way by the page and by the program. The cases are written by the Rust test
// `the_page_reads_and_lays_out_charts_in_the_same_way`; here the page has to come to the same answers.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { chartOf, isChart, isTime, number } from "../src/chart.ts";
import { blank, type Fields, type Item } from "../src/look.ts";
import { leastHigh, planOf, usualSize } from "../src/plot.ts";

interface Case { item: Fields; chart: boolean; kind: string; usual: [number, number]; least: number; plan: { marks: [string, string, number, number, number[]][]; labels: unknown[][]; scale: unknown[] | null } }
type Cell = [number, string, string, number, string | null] | null;
const { numbers, times, cases } = JSON.parse(readFileSync(new URL("./chart-cases.json", import.meta.url), "utf8")) as { numbers: [string, Cell, Cell][]; times: [string, boolean, boolean][]; cases: Case[] };
/** Two decimals are enough to be at the same place. The last one may be rounded either way. */
const near = (a: unknown, b: unknown): boolean => (typeof a === "number" && typeof b === "number" ? Math.abs(a - b) < 0.011 + Math.abs(b) * 1e-9 : Array.isArray(a) && Array.isArray(b) ? a.length === b.length && a.every((v, k) => near(v, b[k])) : a === b);
const same = (got: unknown[], want: unknown[], what: string) => {
  const k = Array.from({ length: Math.max(got.length, want.length) }, (_, k) => k).find((k) => !near(got[k], want[k]));
  assert.ok(k === undefined, `${what}, number ${k}: ${JSON.stringify(got[k!])} and not ${JSON.stringify(want[k!])}`);
};

test("numbers and times are read in the same way", () => {
  for (const [words, ...want] of numbers) {
    const got = [false, true].map((comma) => number(words, comma)).map((r) => r && [r.v, r.lead, r.tail, r.decimals, r.group]);
    assert.ok(near(got, want), `"${words}": ${JSON.stringify(got)} and not ${JSON.stringify(want)}`);
  }
  for (const [words, ...want] of times) assert.deepEqual([false, true].map((c) => isTime(words, c)), want, words);
});

test("every mark and every word of a chart stands at the same place", () => {
  assert.ok(cases.length > 200);
  for (const [k, { item, chart, kind, usual, least, plan }] of cases.entries()) {
    const i = { ...blank("t", "table"), ...item } as Item, what = `case ${k}, ${kind} ${i.w}x${i.h}: ${i.text.slice(0, 160)}`;
    assert.equal(isChart(i), chart, what);
    assert.equal(chartOf(i).kind, kind, what);
    assert.deepEqual([usualSize(i), leastHigh(i)], [usual, least], what);
    const got = planOf(i);
    same(got.marks.map((m) => [m.what, m.ink, m.row, m.series, m.at]), plan.marks, `${what}, marks`);
    same(got.labels.map((l) => [l.text, l.x, l.y, l.side, l.size, l.role, l.bold, l.ink, l.w]), plan.labels, `${what}, labels`);
    same(got.scale ? [got.scale.across, got.scale.zero, got.scale.per * 1000, got.scale.step * 1000, got.scale.from, got.scale.slot] : [], plan.scale ?? [], `${what}, scale`);
  }
});
