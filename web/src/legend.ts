// What the looks of things mean. Every heading explains what stands under it, in one line beside it. Only what is used, and only
// when there is something to explain. The words for a colour come from somebody, and are kept in an item that is not on the
// board itself. Mirrors `legends` in src/draw.rs.
import { LOOK, STATES, outer, textWidth, type Item, type Point, type Rect } from "./look.ts";
import { natural } from "./rich.ts";
import { all, around, boundsOfAll, commit, items, on, pieceOf, touches } from "./state.ts";

/** Known by its kind: a box may be called "Legend", too. */
const kept = () => [...all.values()].find((i) => i.kind === "legend");
const named = () => (kept()?.text ?? "").split("\n").filter((l) => l.includes(": ")).map((l) => [l.slice(0, l.indexOf(": ")), l.slice(l.indexOf(": ") + 2)] as [string, string]);
/** What a colour or a state means on this board, if somebody said it. */
export const meansNow = (what: string): string => named().find(([c]) => c === what)?.[1] ?? "";
export function sayMeans(what: string, words: string): void {
  const list = named().filter(([c]) => c !== what);
  if (words.trim()) list.push([what, words.trim()]);
  const text = list.map(([c, w]) => `${c}: ${w}`).join("\n");
  const there = kept();
  let id = "legend";
  for (let k = 2; all.has(id); k++) id = `legend-${k}`;
  commit(there ? [{ set: there.id, to: { text } }] : [{ add: { id, kind: "legend", text } }]);
}

export interface Legend {
  /** The left end, and the middle of the line. */
  at: Point;
  list: [what: string, words: string][];
}
let made: Legend[] | null = null;
on("items", () => (made = null));
export const legends = (): Legend[] => (made ??= legendsOf(items.values()));
/** The same for the things of any level. */
function legendsOf(list: Iterable<Item>): Legend[] {
  const names = named(), every = [...list].filter((i) => i.kind !== "legend" && !pieceOf(i.id)), solids = every.filter((i) => i.kind !== "arrow");
  const heads = solids.filter((i) => i.kind === "text" && (i.size === "l" || i.size === "xl")).sort((a, b) => a.y - b.y || a.x - b.x);
  // A thing belongs to the lowest heading above it, and of several beside each other to the last one that begins before it.
  const headOf = (i: Item) => heads.filter((h) => h.y <= i.y && h.x <= i.x + i.w / 2).reduce<Item | null>((a, b) => (a && (Math.abs(a.y - b.y) < 30 ? a.x > b.x : a.y > b.y) ? a : b), null);
  const groups = new Map<Item | null, Item[]>([[null, []], ...heads.map((h) => [h, []] as [Item, Item[]])]), told = new Set<string>(), out: Legend[] = [];
  for (const i of every) groups.get(headOf(i))!.push(i);
  for (const [head, under] of groups) {
    const words = (key: string, usual: string) => names.find(([c]) => c === key)?.[1] ?? usual;
    let list = STATES.filter((s) => under.some((i) => i.state === s)).map((s) => [s, words(s, LOOK.states[s])] as [string, string]);
    list.push(...names.filter(([c]) => !(c in LOOK.states) && under.some((i) => i.color === c)));
    if (list.length && under.some((i) => i.meaning === "pain" && !i.done)) list.push(["hurts", words("hurts", LOOK.hurts)]);
    // Once is enough.
    list = list.filter(([what]) => !told.has(what) && told.add(what));
    if (!list.length) continue;
    const wide = list.reduce((sum, [, t]) => sum + 49 + textWidth(t, 14.5, "words"), 0), h = head ?? heads[0];
    let at: Point;
    if (h) {
      at = [h.x + Math.min(h.w, natural(h)) + 28, h.y + h.h / 2 + 1];
      const room: Rect = { x: at[0], y: at[1] - 12, w: wide, h: 24 };
      if (solids.some((i) => i !== h && i.kind !== "section" && touches(i, room))) at = [h.x + 2, h.y - 20];
    } else {
      const r = around(solids.map(outer));
      if (!r) continue;
      at = [r.x + 4, r.y - 34];
    }
    out.push({ at, list });
  }
  return out;
}
/** All the room these things take, with what stands over them: names of sections and legends. */
export const seenOf = (list: Iterable<Item>): Rect | null => {
  const all = [...list];
  return around([boundsOfAll(all), ...legendsOf(all).map(({ at, list }) => ({ x: at[0], y: at[1] - 12, w: list.reduce((sum, [, t]) => sum + 49 + textWidth(t, 14.5, "words"), 0), h: 24 }))].filter((r) => r !== null));
};
