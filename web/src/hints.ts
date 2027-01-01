// Three hints for the first minutes, one at a time and only where it fits. They take no click and go with the next one. What
// somebody has done once is never explained again, and nothing is explained more than three times.
import { $, finger, keep, kept, narrow } from "./dom.ts";
import { chat, here as agent } from "./chat.ts";
import { DOT_AWAY, doorOf, dotsOf, dotted, plusAt } from "./draw.ts";
import { tool } from "./input.ts";
import { pageId } from "./key.ts";
import type { Rect } from "./look.ts";
import { fetchAll } from "./pages.ts";
import { app, here, hooks, inOrder, on, pieceOf, toScreen, touches, view } from "./state.ts";
import { walking } from "./walk.ts";

type Name = "join" | "inside" | "ask";
const MOST = 3;
/** So long nothing has happened before one appears, so long it stays, and so long it is quiet after it. */
export const pace = { rest: 1500, stays: 9000, pause: 25_000 };
const times: Record<Name, number> = { join: 0, inside: 0, ask: 0 };
try {
  Object.assign(times, JSON.parse(kept("hints") ?? "{}"));
} catch { /* somebody else wrote there */ }
const save = () => keep("hints", JSON.stringify(times));
const known = (n: Name) => times[n] >= MOST;
function learned(n: Name): void {
  if (known(n)) return;
  times[n] = MOST;
  save();
}

const rect = (e: Element): Rect => (({ x, y, width: w, height: h }) => ({ x, y, w, h }))(e.getBoundingClientRect());
/** On the screen, and clear of the bars at its edges. */
const free = (r: Rect): Rect | null => (r.x > (narrow() ? 8 : 100) && r.y > 60 && r.x + r.w < innerWidth - 8 && r.y + r.h < innerHeight - (narrow() ? 110 : 20) ? r : null);
const things = () => inOrder().filter((i) => !["arrow", "pen", "legend"].includes(i.kind) && !pieceOf(i.id));
/** What each is about, on the screen, if it fits now. */
const PLACES: Record<Name, () => Rect | null> = {
  join: () => {
    const one = dotted();
    if (!one || one.kind === "section" || things().length < 2 || inOrder().some((i) => i.kind === "arrow")) return null;
    const k = dotsOf(one, one)[0];
    if (k === undefined) return null;
    const [x, y] = toScreen(...plusAt(one, one, k));
    return free({ x: x - DOT_AWAY / 2, y: y - DOT_AWAY / 2, w: DOT_AWAY, h: DOT_AWAY });
  },
  inside: () => {
    if (!here.inside) for (const i of inOrder()) {
      const d = doorOf(i);
      if (!d) continue;
      const [x, y] = toScreen(d.x, d.y), r = free({ x, y, w: d.w * view.zoom, h: d.h * view.zoom });
      if (r) return r;
    }
    return null;
  },
  ask: () => (things().length > 3 && !chat.isOpen ? rect($("#ask")) : null),
};
const WORDS: Record<Name, () => string> = {
  join: () => "Drag this to connect two boxes",
  inside: () => `${finger.matches ? "Tap twice" : "Double click"} to go inside`,
  ask: () => (agent() ? "Write to your AI here" : "Ask an AI about this board"),
};

const box = $("#hint");
let shown = false, gone = 0, wait = 0, last = -Infinity, asked = false;
function hide(): void {
  clearTimeout(gone);
  if (!shown) return;
  shown = false;
  box.hidden = true;
  last = performance.now();
}
/** Somebody is only looking: nothing is open, in hand or being said, and no AI is at work. */
const quiet = () => app.linked && !document.hidden && !hooks.busy() && !app.editing && tool.now === "select" && !walking() && !document.querySelector("dialog[open]")
  && ["#pop", "#trial", "#maybes", "#lines", "#unsaved"].every((s) => $(s).hidden) && !$("#notes").childElementCount && document.activeElement?.tagName !== "INPUT" && !app.agents.some((a) => a.mood === "working");
async function look(): Promise<void> {
  const left = (Object.keys(PLACES) as Name[]).filter((n) => !known(n));
  if (shown || !left.length) return;
  const pause = pace.pause - (performance.now() - last);
  if (pause > 0) return void (wait = window.setTimeout(look, pause));
  const n = quiet() ? left.find((n) => PLACES[n]()) : undefined;
  if (!n) return;
  if (!asked && kept("hints") === null) {
    asked = true;
    // Whoever has other boards knows their way, also when these hints are new.
    const all = await fetchAll().catch(() => null);
    if (all?.projects.some((p) => p.pages.some((p) => p.items && p.id !== pageId))) return (Object.keys(times) as Name[]).forEach(learned);
  }
  const at = !shown && quiet() && PLACES[n]();
  if (at) show(n, at);
}
function show(n: Name, at: Rect): void {
  shown = true;
  times[n]++;
  save();
  box.textContent = WORDS[n]();
  box.hidden = false;
  const { offsetWidth: w, offsetHeight: high } = box, middle = at.x + at.w / 2,
    // Beside a box it runs away from it, so it covers neither the box nor its other plus signs.
    x = Math.max(10, Math.min(innerWidth - w - 10, middle - (n === "join" ? 16 : w / 2)));
  const above = touches({ x, y: at.y + at.h + 10, w, h: high }, rect($("#dock"))) || at.y + at.h + high + 20 > innerHeight;
  box.style.left = `${x}px`;
  box.style.top = `${above ? at.y - high - 11 : at.y + at.h + 11}px`;
  box.style.setProperty("--at", `${Math.max(12, Math.min(w - 12, middle - x))}px`);
  box.toggleAttribute("data-above", above);
  // The dock stands at the left of a wide window, so a word about one of its buttons stands beside it.
  const beside = n === "ask" && !narrow();
  box.toggleAttribute("data-beside", beside);
  if (beside) box.style.left = `${at.x + at.w + 18}px`, box.style.top = `${at.y + at.h / 2 - high / 2}px`;
  gone = window.setTimeout(hide, pace.stays);
}

/** Something happened: whatever is shown goes, and it has to be quiet again first. */
function stir(): void {
  hide();
  clearTimeout(wait);
  wait = window.setTimeout(look, pace.rest);
}
for (const e of ["pointerdown", "pointerup", "keydown", "wheel"]) addEventListener(e, stir, { capture: true, passive: true });
on(["items", "select", "view", "level"], stir);
on("level", () => here.inside && learned("inside"));
on("chat", () => app.lines.some((l) => !l.agent && !l.step) && learned("ask"));
hooks.mine = (ops) => ops.some((op) => "add" in op && op.add.kind === "arrow") && learned("join");
