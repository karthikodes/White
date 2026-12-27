// Numbers about a thing, `size 4 GB`, and what those in a box or a section come to. The same as src/facts.rs, which explains it. A test holds
// the two against each other by what stands in a picture.
import { fully, number } from "./chart.ts";
import { amount, factsAside, tagsOf } from "./snug.ts";
import type { Item } from "./look.ts";

const MOST = 6;
const COUNTS = ["amount", "budget", "calls", "cost", "costs", "count", "customers", "days", "files", "hours", "items", "lines", "money", "number", "orders", "parameters", "params", "people", "pieces",
  "points", "price", "requests", "revenue", "rows", "sales", "seats", "steps", "time", "tokens", "total", "users", "visits", "weight", "words"];
const NEVER = ["accuracy", "limit", "page", "port", "rate", "score", "speed", "temperature", "version", "year"];
const RESERVED = ["at", "goal", "id", "icon", "in", "inside", "by", "to", "of", "on", "over", "under", "above", "below", "near", "next", "left", "right", "between", "about", "up", "down", "and", "or", "no", "x"];
const UNITS: Record<string, [kind: string, each: number]> = {
  ns: ["time", 1e-9], us: ["time", 1e-6], "\u00b5s": ["time", 1e-6], "\u03bcs": ["time", 1e-6], ms: ["time", 1e-3], s: ["time", 1], sec: ["time", 1], min: ["time", 60], h: ["time", 3600], d: ["time", 86400], days: ["time", 86400],
  B: ["bytes", 1], KB: ["bytes", 1e3], kB: ["bytes", 1e3], MB: ["bytes", 1e6], GB: ["bytes", 1e9], TB: ["bytes", 1e12], KiB: ["bytes", 1024], MiB: ["bytes", 1048576], GiB: ["bytes", 1073741824], TiB: ["bytes", 1099511627776],
  mg: ["weight", 1e-3], g: ["weight", 1], kg: ["weight", 1e3], t: ["weight", 1e6],
  mm: ["length", 1e-3], cm: ["length", 1e-2], m: ["length", 1], km: ["length", 1e3],
};
export type Facts = Record<string, string>;

const of = (value: string) => {
  const r = number(value, false), unit = r?.tail.trim() ?? "";
  return r && [...unit].length <= 12 && unit.split(" ").length <= 2 && !/[0-9,|\]["]/.test(unit) ? r : null;
};
/** `size 4 GB` as its name and its number, if it is that and nothing else. */
export function readFact(words: string): [name: string, value: string] | null {
  const m = words.trim().match(/^(.*? )(?=[^\p{L}])/su);
  if (!m || RESERVED.includes(m[1]!.toLowerCase().split(" ")[0]!)) return null;
  const name = m[1]!.trim(), value = words.trim().slice(m[1]!.length).trim();
  return [...name].length > 1 && [...name].length <= 24 && name.split(" ").length <= 2 && /^[\p{L} _-]+$/u.test(name) && of(value) ? [name, value] : null;
}
/** `Dec 2026` and `since 2022` are no numbers of something. As `is_date` in src/chalk.rs. */
export function isDate(name: string, value: string): boolean {
  const low = name.toLowerCase(), v = Number(value), months = ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];
  const when = ["since", "from", "until", "till", "before", "after", "spring", "summer", "autumn", "fall", "winter", "early", "late", "mid", "end", "begin", "around", "about"];
  if (/^\d+$/.test(value) && /^\p{Lu}/u.test(name) && !COUNTS.includes(low)) return true;
  if (/^\d+$/.test(value) && v >= 1900 && v <= 2100 && !COUNTS.includes(low) && low !== "year") return true;
  return /^\d+$/.test(value) && (v <= 31 || (v >= 1000 && v <= 2999)) && ((low.length > 2 && months.some((m) => m.startsWith(low))) || low === "sept" || when.includes(low));
}
/** What somebody has written into the field for them: `size 4 GB, cost 1,200`. `null` if something of it is no number with a name. */
export function readFacts(words: string): Facts | null {
  const out: Facts = {};
  for (const p of words.split(/,(?!\d{3}(?!\d))/).map((p) => p.trim()).filter(Boolean)) {
    const f = readFact(p);
    if (!f) return null;
    out[f[0]] = f[1];
  }
  return Object.keys(out).length <= MOST ? out : null;
}
const list = (i: Item) => Object.entries(i.facts ?? {});
export const factLine = (i: Item) => list(i).map(([n, v]) => `${n} ${i.snug ? amount(v) : v}`).join(" \u00b7 ");
/** All words that stand in a thing. A section says its numbers beside its name instead. */
export function shown(i: Item): string {
  if (!["box", "note", "text"].includes(i.kind) || (!i.tag && !list(i).length)) return i.text;
  const words = [factsAside(i) ? "" : factLine(i), i.kind === "text" ? "" : tagsOf(i)[1]].filter(Boolean).join(" \u00b7 ");
  return !words ? i.text : i.text ? `${i.text}\n${words}` : words;
}

interface Much { name: string; kind: string; v: number; unit: string; each: number; lead: string; group: boolean; mixed: boolean; many: number }
function much(name: string, value: string): Much | null {
  const r = of(value), low = name.toLowerCase();
  if (!r) return null;
  const unit = r.tail.trim(), known = Object.hasOwn(UNITS, unit) ? UNITS[unit] : undefined;
  if (NEVER.includes(low) || /[%/]/.test(unit) || unit.split(" ").includes("per")) return null;
  if (!known && !unit && !r.lead && !COUNTS.includes(low)) return null;
  const each = known?.[1] ?? 1;
  return { name, kind: known?.[0] ?? `${r.lead.trim()}|${unit}`, v: r.v * each, unit, each, lead: r.lead, group: r.group !== null, mixed: false, many: 1 };
}
const say = (m: Much, v: number, unit = true) => {
  const t = fully(v / m.each, { lead: m.lead, tail: "", group: m.group ? "," : "", comma: false, decimals: 2 });
  // $1,500.50 and not $1,500.5
  return t + (m.lead && /\.\d$/.test(t) ? "0" : "") + (m.unit && unit ? ` ${m.unit}` : "");
};

/** In the next larger unit from a thousand on: 1.5 s and not 1503 ms. */
function larger(m: Much): Much {
  const out = { ...m };
  for (let next; (next = Math.abs(out.v) / out.each >= 1000 ? Object.entries(UNITS).find(([, u]) => u[0] === out.kind && Math.abs(u[1] / out.each - 1000) < 1e-6) : undefined); ) [out.unit, out.each] = [next[0], next[1][1]];
  return out;
}

/** `once`: only one thing in it says such a number, and that is no sum. */
export interface Sum { name: string; words: string; over: boolean; once?: boolean }
/** `home`: the section something is in, or its box. `source`: the box that really has an inside. */
export function sums(all: ReadonlyMap<string, Item>, home: (i: Item) => string | null, source: (id: string) => string): Map<string, Sum[]> {
  const out = new Map<string, Sum[]>(), items = [...all.values()].filter((i) => i.kind !== "arrow" && i.kind !== "legend");
  if (!items.some((i) => i.facts && list(i).length)) return out;
  const kids = new Map<string, Item[]>(), known = new Map<string, Much[]>(), way = new Set<string>();
  for (const i of [...items].sort((a, b) => a.z - b.z || (a.id < b.id ? -1 : 1))) {
    // A headline says about all of it what its things say one by one.
    const h = i.maybe || (i.snug && i.kind === "text" && i.size === "xl") ? null : home(i);
    if (h) kids.get(h)?.push(i) ?? kids.set(h, [i]);
  }
  const inside = (id: string): Much[] => {
    const old = known.get(id);
    if (old || way.has(id)) return old ?? [];
    way.add(id);
    const sum: Much[] = [];
    for (const i of kids.get(id) ?? []) {
      const times = Math.max(1, i.times), own = list(i);
      const mine = [...own.map(([n, v]) => much(n, v)).filter((m) => m !== null), ...inside(source(i.id)).filter((m) => !own.some(([n]) => n.toLowerCase() === m.name.toLowerCase()))];
      for (const m of mine) {
        const o = sum.find((o) => o.name.toLowerCase() === m.name.toLowerCase());
        if (!o) sum.push({ ...m, v: m.v * times, many: Math.max(m.many, times) });
        else {
          o.mixed ||= m.mixed || m.kind !== o.kind;
          o.v += m.v * times;
          o.many += Math.max(m.many, times);
          o.group ||= m.group;
          if (m.each > o.each) [o.each, o.unit] = [m.each, m.unit];
        }
      }
    }
    way.delete(id);
    known.set(id, sum);
    return sum;
  };
  for (const i of items) {
    const real = source(i.id), own = list(i);
    if (real === i.id && !kids.has(real) && !(i.kind === "section" && own.length)) continue;
    const there = inside(real).map(larger), said: Sum[] = there.map((m) => {
      const f = own.find(([n]) => n.toLowerCase() === m.name.toLowerCase()), o = f && much(...f);
      if (m.mixed) return { name: m.name, words: `${m.name}: units differ`, over: false };
      if (!o || o.kind !== m.kind) return { name: m.name, words: `${m.name} ${say(m, m.v)}`, over: false, once: m.many < 2 };
      const over = m.v > o.v * (1 + 1e-9), more = over ? say(o, m.v - o.v, false) : "";
      return { name: m.name, words: `${m.name} ${say(o, m.v, false)} of ${say(o, o.v)}${over ? `, ${more.slice(o.lead.length) === "0" ? "a little" : more} over` : ""}`, over };
    });
    // What it says itself comes first, and before that what is too much.
    const says = (s: Sum) => own.some(([n]) => n.toLowerCase() === s.name.toLowerCase());
    said.sort((a, b) => Number(b.over) - Number(a.over) || Number(says(b)) - Number(says(a)));
    if (i.kind === "section") for (const [n, v] of own) if (!there.some((m) => m.name.toLowerCase() === n.toLowerCase())) said.push({ name: n, words: `${n} ${i.snug ? amount(v) : v}`, over: false });
    if (said.length) out.set(i.id, said);
  }
  return out;
}
/** What a sign says, from the longest to the shortest: all of it, two numbers, one, one without its name, only how much too much it is. */
export function waysToSay(all: Sum[]): string[] {
  const first = all[0];
  if (!first) return [];
  const words = (n: number) => all.slice(0, n).map((s) => s.words).join(" \u00b7 ") + (all.length > n ? " \u00b7 \u2026" : ""), more = all.length > 1 ? " \u00b7 \u2026" : "";
  const brief = (first.words.startsWith(first.name) ? first.words.slice(first.name.length) : first.words).replace(/^[: ]+/, ""), cut = brief.lastIndexOf(", ");
  return [words(all.length), words(2), words(1), brief + more, ...(first.over && cut >= 0 ? [brief.slice(cut + 2) + more] : [])];
}
