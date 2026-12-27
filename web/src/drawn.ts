// Charts that the program draws with ECharts: funnels, flows, heat maps and all the others. Asked for while drawing. The page
// gets a picture whose letters are outlines, so it is the same as in every picture of the board, and sharp at any size.
import { api } from "./key.ts";
import { hueOf, type Item } from "./look.ts";
import { faceOf, paint } from "./paint.ts";
import { need } from "./draw.ts";
import { height } from "./rich.ts";
import { nameRows } from "./plot.ts";
import { read } from "./table.ts";
import { tell } from "./state.ts";

interface Picture {
  img?: HTMLImageElement;
  /** Why there is none. */
  why?: string;
  /** The same as points, for one size. Drawing a hundred of them anew for each frame would take too long. */
  at: number;
  flat?: HTMLCanvasElement;
}
const all = new Map<string, Picture>();
/** What each chart showed last, and what it waits for. */
const last = new Map<string, Picture>(), wishes = new Map<string, { key: string; timer: number }>();

const parts = (i: Item) => ({ look: paint.key, text: i.text, style: i.style, with: i.with, goal: i.goal, w: i.w, h: i.h, size: i.size, font: i.font, color: hueOf(i) });
async function load(id: string, key: string): Promise<void> {
  const made: Picture = { at: 0 };
  try {
    const r = await api("/chart", { method: "POST", body: key, headers: { "content-type": "application/json" } });
    if (r.status === 422) made.why = await r.text();
    else if (!r.ok) throw new Error(String(r.status));
    else {
      const img = new Image(), url = URL.createObjectURL(await r.blob());
      img.src = url;
      await img.decode();
      URL.revokeObjectURL(url);
      made.img = img;
    }
  } catch {
    // Tried again when the program is back.
    setTimeout(() => (wishes.get(id)?.key === key && wishes.delete(id), tell("paint")), 5000);
    return;
  }
  if (all.size > 200) all.clear();
  all.set(key, made);
  if (wishes.get(id)?.key === key) wishes.delete(id);
  tell("paint");
}
let began = 0, spent = 0, later = 0;
function hasTime(): boolean {
  const now = performance.now();
  if (now - began > 10) [began, spent] = [now, 0];
  if (spent++ < 4) return true;
  later ||= window.setTimeout(() => ((later = 0), tell("paint")), 16);
  return false;
}
/** The picture as points, for how large it is on the screen now. */
function flat(p: Picture, i: Item, scale: number): CanvasImageSource {
  const img = p.img!, want = 2 ** (Math.ceil(Math.log2(Math.max(0.1, scale)) * 2 - 0.01) / 2);
  // Seen from this near, only a part of it is on the screen.
  if (i.w * want > 3000 || i.h * want > 3000) return img;
  // A few of them in each frame. The others stay as they are for a moment, a little soft or a little large.
  if (p.flat && p.at !== want && !hasTime()) return p.flat;
  if (!p.flat || p.at !== want) {
    p.flat ??= document.createElement("canvas");
    p.at = want;
    [p.flat.width, p.flat.height] = [Math.max(1, Math.round(i.w * want)), Math.max(1, Math.round(i.h * want))];
    p.flat.getContext("2d")!.drawImage(img, 0, 0, p.flat.width, p.flat.height);
  }
  return p.flat;
}
/** Draws it from its corner at 0, 0. */
export function drawn(c: CanvasRenderingContext2D, i: Item, w: number, h: number, zoom: number): void {
  const key = JSON.stringify(parts(i)), there = all.get(key);
  if (there) last.set(i.id, there);
  else if (wishes.get(i.id)?.key !== key) {
    // While somebody pulls at it or writes, the steps in between are not worth the work.
    clearTimeout(wishes.get(i.id)?.timer);
    wishes.set(i.id, { key, timer: window.setTimeout(() => void load(i.id, key), last.has(i.id) ? 90 : 0) });
  }
  const p = there ?? last.get(i.id);
  if (p?.img) c.drawImage(flat(p, i, zoom * (devicePixelRatio || 1)), 0, 0, w, h);
  else if (p?.why && zoom > 0.25) fault(c, i, p.why);
}
/** Why there is no chart, in its place. The same as in src/draw/chart.rs. */
function fault(c: CanvasRenderingContext2D, i: Item, why: string): void {
  const top = height(nameRows(i, read(i.text).name)), [f, scale] = faceOf(i.font, "words", false), size = 13.5 * scale, lines = ["This chart cannot be drawn:"];
  const wide = (t: string) => [...t].reduce((sum, l) => sum + f.wide(l), 0) * size;
  for (const w of why.split(/\s+/)) wide(`${lines.at(-1)} ${w}`) > i.w ? lines.push(w) : (lines[lines.length - 1] += ` ${w}`);
  c.font = need(f).css(size);
  c.fillStyle = paint.second;
  lines.slice(0, Math.max(1, Math.floor((i.h - top) / 19))).forEach((l, k) => c.fillText(l, 0, top + 20 + k * 19));
}
