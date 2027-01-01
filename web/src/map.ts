// A small map of the whole board, for those who want one: where everything is, and a frame for what the window shows.
// A press or a drag on it goes there.
import { $, h, icon, keep, kept } from "./dom.ts";
import { takeView } from "./motion.ts";
import { paint, tone } from "./paint.ts";
import { more } from "./palette.ts";
import { around, boundsOfAll, inOrder, on, tell, view } from "./state.ts";

const WIDE = 212, HIGH = 138, EDGE = 9;
const canvas = h("canvas", { width: 1, height: 1 }) as HTMLCanvasElement, map = $("#map"), c = canvas.getContext("2d")!;
map.append(canvas);
/** From the board to the map. */
let scale = 1, left = 0, top_ = 0;
let asked = false;

const button = h("button", { id: "where", "aria-label": "Map", title: "Map of the whole board" }, icon("M2.8 5.2 7.6 3l4.8 2.2L17.2 3v11.8L12.4 17l-4.8-2.2L2.8 17zM7.6 3v11.8M12.4 5.2V17"));
$("#zoom").append(button);
function open(to: boolean): void {
  keep("map", to ? "yes" : "no");
  map.hidden = !to;
  button.setAttribute("aria-pressed", String(to));
  ask();
}
button.addEventListener("click", () => open(!!map.hidden));
more.push(() => [{ name: map.hidden ? "Show the map" : "Hide the map", also: "minimap overview where navigate", run: () => open(!!map.hidden) }]);

const window_ = () => ({ x: view.x, y: view.y, w: innerWidth / view.zoom, h: innerHeight / view.zoom });
/** While somebody drags on it, the map stands still under the pointer. */
let held = false;
function draw(): void {
  asked = false;
  if (map.hidden || !map.offsetWidth) return;
  const dense = Math.min(3, devicePixelRatio || 1);
  if (canvas.width !== WIDE * dense) [canvas.width, canvas.height] = [WIDE * dense, HIGH * dense];
  c.setTransform(dense, 0, 0, dense, 0, 0);
  c.clearRect(0, 0, WIDE, HIGH);
  const board = boundsOfAll(), all = around([...(board ? [board] : []), window_()])!;
  if (!held) {
    scale = Math.min((WIDE - 2 * EDGE) / all.w, (HIGH - 2 * EDGE) / all.h);
    left = (WIDE - all.w * scale) / 2 - all.x * scale;
    top_ = (HIGH - all.h * scale) / 2 - all.y * scale;
  }
  for (const i of inOrder()) {
    if (i.kind === "arrow" || i.kind === "legend") continue;
    const w = Math.max(1.5, i.w * scale), high = Math.max(1.5, i.h * scale), x = left + i.x * scale, y = top_ + i.y * scale;
    c.beginPath();
    c.roundRect(x, y, w, high, Math.min(2, w / 3, high / 3));
    if (i.kind === "section") {
      c.globalAlpha = 0.5;
      c.lineWidth = 1;
      c.strokeStyle = tone(i.color);
      c.stroke();
    } else {
      c.globalAlpha = i.kind === "text" || i.kind === "pen" ? 0.4 : 0.8;
      c.fillStyle = tone(i.color);
      c.fill();
    }
  }
  const v = window_();
  c.globalAlpha = 1;
  c.lineWidth = 1.8;
  c.strokeStyle = paint.me;
  c.beginPath();
  c.roundRect(left + v.x * scale, top_ + v.y * scale, v.w * scale, v.h * scale, 3);
  c.stroke();
}
function ask(): void {
  if (asked || map.hidden) return;
  asked = true;
  requestAnimationFrame(draw);
}
/** The middle of the window goes to this point of the map. */
function go(e: PointerEvent): void {
  const r = canvas.getBoundingClientRect(), x = ((e.clientX - r.x) * WIDE) / r.width, y = ((e.clientY - r.y) * HIGH) / r.height;
  takeView();
  view.x = (x - left) / scale - innerWidth / view.zoom / 2;
  view.y = (y - top_) / scale - innerHeight / view.zoom / 2;
  tell("view", "paint");
}
canvas.addEventListener("pointerdown", (e) => {
  if (e.button !== 0) return;
  canvas.setPointerCapture(e.pointerId);
  held = true;
  go(e);
});
canvas.addEventListener("pointermove", (e) => held && go(e));
for (const n of ["pointerup", "pointercancel"]) canvas.addEventListener(n, () => {
  held = false;
  ask();
});
addEventListener("resize", ask);
on(["items", "view", "paint", "level"], ask);
open(kept("map") === "yes");
