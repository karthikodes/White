// Pictures and pages of PDFs, always as sharp as the screen needs and never larger. Asked for while drawing.
import { api } from "./key.ts";
import { tell } from "./state.ts";

/** The file, and the page in it: "plan-3f2a9c11.pdf#3". */
export const fileOf = (src: string): [name: string, page: number] => {
  const [name, page] = src.split("#");
  return [name!, Number(page ?? 1)];
};
export const isPdf = (src: string) => fileOf(src)[0].endsWith(".pdf");

interface Size {
  img: ImageBitmap | HTMLImageElement;
  points: number;
  used: number;
}
interface Shown {
  file?: Promise<Blob>;
  /** As wide as it is itself. A page of a PDF has no end, and a drawing is sharp at any size, so it has just one. */
  own: number;
  sizes: Map<number, Size>;
  loading: Set<number>;
  wish: number;
  timer: number;
  /** The file is not there, or this browser cannot read it. */
  lost?: boolean;
}
const shown = new Map<string, Shown>();
/** All that is kept unpacked, in points: 240 MB of memory. */
const MOST = 60e6;

const get = async (src: string, more: Record<string, string> = {}): Promise<Blob> => {
  const r = await api(`/files/${fileOf(src)[0]}`, {}, more);
  if (!r.ok) throw new Error(String(r.status));
  return r.blob();
};
async function unpack(src: string, s: Shown, wide: number): Promise<[at: number, img: Size["img"]]> {
  if (isPdf(src)) return [wide, await createImageBitmap(await get(src, { sheet: String(fileOf(src)[1]), wide: String(wide) }))];
  const file = await (s.file ??= get(src));
  if (src.endsWith(".svg")) {
    const img = new Image();
    img.src = URL.createObjectURL(file);
    await img.decode();
    s.own = 1;
    return [1, img];
  }
  const whole = await createImageBitmap(file);
  s.own = whole.width;
  if (wide >= whole.width * 0.75) return [whole.width, whole];
  const less = await createImageBitmap(whole, { resizeWidth: wide, resizeQuality: "high" });
  whole.close();
  return [wide, less];
}
async function load(src: string, s: Shown, wide: number): Promise<void> {
  if (s.loading.has(wide)) return;
  s.loading.add(wide);
  try {
    const [at, img] = await unpack(src, s, wide);
    s.sizes.set(at, { img, points: img.width * img.height, used: performance.now() });
    tidy();
    tell("paint");
  } catch {
    // Tried again when the program is back.
    if (!s.sizes.size) s.lost = true, tell("paint"), setTimeout(() => (s.lost = false), 15_000);
  } finally {
    s.loading.delete(wide);
  }
}
/** The sizes nobody has looked at for the longest time go first. */
function tidy(): void {
  const all = [...shown.values()].flatMap((s) => [...s.sizes].map(([at, size]) => ({ s, at, size }))).sort((a, b) => a.size.used - b.size.used);
  let points = all.reduce((sum, x) => sum + x.size.points, 0);
  const now = performance.now();
  for (const { s, at, size } of all) {
    if (points < MOST || now - size.used < 1000) return;
    points -= size.points;
    if (size.img instanceof ImageBitmap) size.img.close();
    s.sizes.delete(at);
  }
}

/** The picture for a place this many screen points wide. `null` while it is on its way, `false` when there is none. */
export function sharp(src: string, points: number): Size["img"] | null | false {
  if (!src) return false;
  let s = shown.get(src);
  if (!s) shown.set(src, (s = { own: Infinity, sizes: new Map(), loading: new Set(), wish: 0, timer: 0 }));
  if (s.lost) return false;
  const want = Math.min(Math.max(128, Math.min(4096, 2 ** Math.ceil(Math.log2(points * 0.95)))), s.own);
  // A picture whose own size is close is as good.
  const have = s.sizes.get(want) ?? (want >= s.own * 0.75 ? s.sizes.get(s.own) : undefined);
  if (have) {
    have.used = performance.now();
    return have.img;
  }
  if (!s.sizes.size) void load(src, s, want);
  else if (s.wish !== want) {
    // While somebody zooms, the sizes in between are not worth the work.
    s.wish = want;
    clearTimeout(s.timer);
    s.timer = window.setTimeout(() => ((s.wish = 0), void load(src, s, want)), 120);
  }
  const near = [...s.sizes].sort((a, b) => Math.abs(Math.log2(a[0] / want)) - Math.abs(Math.log2(b[0] / want)))[0]?.[1];
  if (near) near.used = performance.now();
  return near?.img ?? null;
}
