import { advance } from "./motion.ts";
import { gliding } from "./draw-chart.ts";
import { doors, render, resize } from "./draw.ts";
import "./input.ts";
import { enter } from "./key.ts";
import "./pages.ts";
import "./voice.ts";
import { rememberBefore } from "./more.ts";
import { search } from "./palette.ts";
import { legends } from "./legend.ts";
import { enter as goInside, onScreen, toLevel } from "./levels.ts";
import { placePointer, rememberStep } from "./chat.ts";
import { faceOf } from "./paint.ts";
import { dress } from "./ui.ts";
import "./shell.ts";
import { cage } from "./cage.ts";
import "./walk.ts";
import "./map.ts";
import { pace } from "./hints.ts";
import { greet } from "./welcome.ts";
import { all, app, commit, connect, hooks, items, on, selection, tell, view } from "./state.ts";

let asked = false;
function ask(): void {
  if (asked) return;
  asked = true;
  requestAnimationFrame(frame);
}
function frame(now: number): void {
  asked = false;
  const moving = advance(now);
  render(now);
  placePointer(now);
  if (moving || gliding()) ask();
}

const change = hooks.agentChange;
hooks.agentChange = (c, before) => {
  if (c.agent && c.step) rememberBefore(c, before);
  if (c.agent && c.step) rememberStep(c.step, c.ops.flatMap((op) => ("add" in op ? [op.add.id!] : "set" in op ? [op.set] : [])));
  change(c, before);
};

on(["items", "select", "view", "paint", "agents"], ask);
addEventListener("resize", () => {
  resize();
  tell("view", "agents");
});
// The agent's pointer fades out after a while, also when nothing else happens.
setInterval(() => placePointer(performance.now()), 1000);

resize();
dress();
// Letters first, so nothing is drawn in the wrong ones.
await Promise.all((["name", "under", "heading", "label"] as const).map((r) => document.fonts.load(faceOf("plain", r, false)[0].css(16)))).catch(() => {});
const may = await enter();
document.querySelector<HTMLElement>("#locked")!.hidden = may !== "locked";
if (may === "in") {
  connect();
  void greet();
}
ask();

// For the browser tests.
Object.assign(window, { whiteboard: { doors, pace, cage, items, all, selection, view, app, search, render, legends, onScreen, level: toLevel, enter: (id: string) => goInside(all.get(id)!), put: (list: object[]) => commit(list.map((add) => ({ add }))), drop: (id: string) => commit([{ remove: id }]) } });
