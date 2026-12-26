// Writing to the agent, what it answers, and what it is doing. Everything here opens above the dock.
import { isOpen, type Item } from "./look.ts";
import { canvas, overlay } from "./draw.ts";
import { asking, called, chooseWho, soLong, stopButton } from "./ask.ts";
import { $, copyRow, h, close, icon, narrow, note, pop } from "./dom.ts";
import { ART, LINES } from "./icons.ts";
import { extraKeys, pick, pointing, tool } from "./input.ts";
import { forget, lastStep as stepBefore, pointed, showBefore } from "./more.ts";
import { showThem } from "./levels.ts";
import { fit, follow, isDrawing, pointer, takeView } from "./motion.ts";
import { post } from "./key.ts";
import { SERVER } from "./name.ts";
import { goTo } from "./pages.ts";
import { agentNews, app, around, boundsOf, isEmpty, items, me, on, selection, send, tell, toScreen, type Line } from "./state.ts";

const talk = $("#talk"), form = $<HTMLFormElement>("#talk form"), input = $<HTMLInputElement>("#say"), lines = $("#lines"), ready = $("#ready");
$("#send").append(icon(LINES.send));
$("#mic").append(icon(ART.talk!));

/** Whether somebody is about to write, or to talk. */
export const isWriting = () => !!input.value || !!form.dataset.voice;
/** The agent that matters: whoever did something last. */
export const here = () => app.agents.find((a) => a.mood !== "idle" || a.ago < 3 * 3600);

let openedAt = -1e9;
export const chat = {
  isOpen: false,
  open(to: boolean, write = true): void {
    if (to !== chat.isOpen) {
      chat.isOpen = to;
      if (to) openedAt = performance.now();
      form.hidden = !to;
      talk.classList.toggle("open", to);
      tell("chat");
    }
    if (to && write) input.focus({ preventScroll: true });
    else if (!to) canvas.focus({ preventScroll: true });
  },
  /** Opens with these items pinned to the next words. */
  about(ids: string[]): void {
    const r = around(ids.map((id) => boundsOf(items.get(id)!)).filter((r) => r !== null));
    overlay.pointed = ids;
    pointed.at = r && [Math.round(r.x + r.w / 2), Math.round(r.y + r.h / 2)];
    pointed.changed();
    tell("paint");
  },
};

/** One agent at a time: what to copy, and nothing else. */
function connectPop(by: HTMLElement): void {
  const quoted = /^[\w/.:-]+$/.test(app.program) ? app.program : `"${app.program}"`, hello = "Look at the whiteboard, then wait for me there.";
  const then = () => [h("p", {}, h("b", {}, "2. "), "Start it and say:"), copyRow(hello)];
  const ways: Record<string, () => HTMLElement[]> = {
    "Claude Code": () => [h("p", {}, h("b", {}, "1. "), "Once, in a terminal. It asks before it adds anything:"), copyRow(`${quoted} connect`), ...then()],
    Codex: () => [h("p", {}, h("b", {}, "1. "), "Once, into ~/.codex/config.toml:"), copyRow(`[mcp_servers.${SERVER}]\ncommand = ${JSON.stringify(app.program)}\nargs = ["mcp", "--wait", "3500"]\ntool_timeout_sec = 3600`), ...then()],
    Others: () => [h("p", {}, "One that speaks MCP starts this program:"), copyRow(`${quoted} mcp`), h("p", {}, "One that only has a terminal reads and draws with:"), copyRow(`${quoted} look`), copyRow(`${quoted} draw`)],
  };
  const body = h("div", { class: "way" }), tabs = h("div", { class: "ways", role: "group", "aria-label": "Which agent" });
  const show = (name: string) => {
    tabs.replaceChildren(...Object.keys(ways).map((n) => h("button", { "aria-pressed": String(n === name), on: () => show(n) }, n)));
    body.replaceChildren(...ways[name]!());
  };
  show("Claude Code");
  const other = called.name && h("p", { class: "soft" }, `When nobody listens, ${called.name} is called. `, h("button", { type: "button", class: "turn", on: () => (close(), chat.open(true), void chooseWho()) }, "Change"));
  pop(by, [h("h2", {}, "Connect an agent"), tabs, body, ...(other ? [other] : [])], "above");
}
export const connectHelp = () => connectPop($("#ask"));

// What is written

export function say(text: string, ids = overlay.pointed): boolean {
  if (!app.linked) return note("Not connected to the board program. Your words are still here."), false;
  send({ t: "say", text, ids, ...(pointed.at ? { x: pointed.at[0], y: pointed.at[1] } : {}) });
  forget();
  return true;
}
form.addEventListener("submit", (e) => {
  e.preventDefault();
  const text = input.value.trim();
  if (!text || !say(text)) return;
  input.value = "";
  agentLine();
});
input.addEventListener("input", agentLine);
input.addEventListener("keydown", (e) => {
  if (e.key !== "Escape") return;
  forget();
  chat.open(false);
});
extraKeys["/"] = () => chat.open(true);
/** The board was pressed: it wants its room back, unless something is half written. */
export function letGo(): void {
  if (chat.isOpen && !input.value && !pointed.at && tool.now !== "point" && !form.dataset.voice) chat.open(false);
}

// Ready questions: one click asks. Which ones depends on what is chosen and what is on the board.

const ASK: Record<string, string[]> = {
  pain: ["What causes this?", "How can we fix it?", "Who does it hurt most?"],
  question: ["What do you think?", "Which answers are there?", "How do we find out?"],
  decision: ["Compare the options", "What would you pick?", "Argue against this"],
  idea: ["What would this take?", "Argue against this", "Take it one step further"],
  task: ["Split it into steps", "What can go wrong?", "Do this one"],
  section: ["Sum this up", "What is missing here?", "Turn it into tasks"],
  arrow: ["What goes along here?", "What if this breaks?"],
  image: ["What do you see here?", "Draw this as boxes"],
  one: ["Explain this", "What can go wrong here?", "Break it into parts"],
  many: ["Compare these", "What do these have in common?", "Turn these into tasks"],
  empty: ["Ask me about my idea", "Draw the code you are in"],
  board: ["What is missing?", "Argue against this", "Turn it into tasks", "Sum it up"],
};
function questions(): string[] {
  const ids = overlay.pointed.length ? overlay.pointed : [...selection], list = ids.map((id) => items.get(id)).filter((i): i is Item => !!i);
  if (list.length > 1) return ASK.many!;
  if (list[0]) return ASK[list[0].meaning ?? ""] ?? ASK[list[0].kind] ?? ASK.one!;
  if (isEmpty()) return here() ? ASK.empty! : ASK.empty!.slice(0, 1);
  const open = [...items.values()].filter((i) => isOpen(i) && (i.meaning === "question" || i.meaning === "decision")).length;
  return open > 1 ? ["Which question first?", ...ASK.board!.slice(0, 3)] : ASK.board!;
}
let readyKey = "";
function drawReady(): void {
  const last = app.lines.findLast((l) => !l.step);
  // Answers the agent offers come before questions of ours.
  const list = !chat.isOpen || input.value || form.dataset.voice || last?.choices.length || asking() || called.since ? [] : here() || called.id ? questions() : ["connect"];
  const key = list.join("|");
  if (key === readyKey) return;
  readyKey = key;
  ready.hidden = !list.length;
  ready.replaceChildren(...(list[0] === "connect"
    ? [h("span", {}, "No AI is here yet."), h("button", { type: "button", id: "connect", on: () => connectPop($("#connect")) }, "Connect one")]
    : list.map((q) => h("button", { type: "button", on: () => say(q, overlay.pointed.length ? overlay.pointed : [...selection]) }, q))));
}

// What the person points at waits next to the words they are about to write.

const chip = $("#pointed"), aim = $("#point");
aim.append(icon(LINES.aim));
aim.title = "Show the agent something (hold K)";
aim.onclick = () => (tool.now === "point" ? pick("select") : pick("point"));
chip.onclick = () => (forget(), input.focus());
pointed.changed = () => {
  const names = overlay.pointed.map((id) => items.get(id)).filter((i): i is Item => !!i).map((i) => i.text.split("\n")[0] || (i.kind === "arrow" ? "an arrow" : i.kind === "image" ? "a picture" : "a drawing"));
  chip.hidden = !pointed.at;
  chip.textContent = !names.length ? "This spot" : names.length > 2 ? `${names[0]} and ${names.length - 1} more` : names.join(", ");
  if (pointed.at && !pointing()) chat.open(true);
  drawReady();
};

// What was said and done

const shownSteps = new Map<number, string[]>();
let count = -1;
/** At rest the board has the room. Only the newest words show, for a while. */
let newest: { line: Line; until: number } | null = null;
/** The agent's last step, offered with an undo next to what the agent is doing. */
let lastStep: { line: Line; until: number } | null = null;

let linesKey = "";
function drawLines(): void {
  const now = performance.now();
  if (count >= 0) {
    for (const l of app.lines.slice(count)) {
      if (l.step) lastStep = { line: l, until: now + 20_000 };
      else newest = { line: l, until: now + (l.choices.length ? 60_000 : l.agent ? 9_000 + 45 * l.text.length : 9_000) };
      const next = l.step ? lastStep! : newest!;
      setTimeout(() => { drawLines(); agentLine(); }, next.until - now + 50);
    }
  }
  count = app.lines.length;
  const l = newest && newest.until > now && (newest.line.agent || !newest.line.heard) ? newest.line : null;
  const list = asking() ? [] : chat.isOpen ? app.lines.slice(-120) : l && !isDrawing() ? [l] : [];
  lines.hidden = !list.length;
  const last = app.lines.findLast((x) => !x.step);
  const key = JSON.stringify([list.map((x) => [x.n, x.heard, x.undone, x.text]), last?.n, !!here(), stepBefore.step]);
  if (key === linesKey) return agentLine();
  linesKey = key;
  lines.replaceChildren(...list.map((x) => (x.step ? stepRow(x) : sayRow(x, x === last))));
  lines.scrollTop = lines.scrollHeight;
  agentLine();
}
/** The last thing an AI said stays as a bubble for so long, or until somebody presses somewhere. */
export function linger(ms: number): void {
  const l = app.lines.findLast((l) => l.agent && !l.step);
  if (!l) return;
  const mine = (newest = { line: l, until: performance.now() + ms }), over = () => {
    removeEventListener("pointerdown", over, true);
    if (newest === mine) newest.until = 0, drawLines(), agentLine();
  };
  addEventListener("pointerdown", over, true);
  setTimeout(over, ms);
  drawLines();
}
/** On one's own screen one is "You". Agents go on hearing the name. */
const whose = (l: Line) => (!l.agent && l.who === me.name ? "You" : l.who);
function sayRow(l: Line, last: boolean): HTMLElement {
  const p = h("p", {}, h("b", { class: l.agent ? "a" : "" }, whose(l)), l.text);
  if (l.shown) p.append(h("small", {}, `about ${l.shown}`));
  if (!l.agent && !l.heard) p.append(h("small", {}, here() || called.since ? "not read yet" : "waits for an agent"));
  if (last && l.choices.length) {
    return h("div", {}, p, h("div", { class: "choices" }, ...l.choices.map((c) => h("button", { type: "button", on: () => send({ t: "say", text: c }) }, c))));
  }
  return p;
}
function stepRow(l: Line): HTMLElement {
  const where = h("button", { type: "button", title: "Show it on the board", on: () => {
    showThem(shownSteps.get(l.step!) ?? [], 1.15);
  } }, `${whose(l)}: ${l.text}`);
  return h("div", { class: `step${l.undone ? " undone" : ""}` }, where, h("span", { class: "turns" }, beforeButton(l), turnButton(l)));
}
/** Held down, it shows the board as it was before this step. Only the newest one can be compared. */
function beforeButton(l: Line): HTMLElement | null {
  if (l.step !== stepBefore.step || l.undone) return null;
  const b = h("button", { type: "button", class: "turn", title: "Hold to see the board without this step" }, "Before");
  const on = () => showBefore(true), off = () => showBefore(false);
  b.addEventListener("pointerdown", (e) => (b.setPointerCapture(e.pointerId), on()));
  for (const n of ["pointerup", "pointercancel", "blur", "keyup"]) b.addEventListener(n, off);
  b.addEventListener("keydown", (e) => [" ", "Enter"].includes(e.key) && !e.repeat && on());
  b.addEventListener("contextmenu", (e) => e.preventDefault());
  return b;
}
const turnButton = (l: Line) =>
  h("button", { type: "button", class: "turn", on: () => send({ t: l.undone ? "redo" : "undo", step: l.step }) }, l.undone ? "Bring back" : "Undo");
export function rememberStep(step: number, ids: string[]): void {
  shownSteps.set(step, ids);
}

function agentLine(): void {
  // One that was called comes before others who did something lately.
  const a = (called.since ? app.agents.find((x) => x.name === called.name) : undefined) ?? here(), away = a || called.id ? undefined : app.elsewhere[0], light = $("#agent");
  light.className = a ? `here ${a.mood}` : "";
  $("#ask").title = a ? `${a.name} is ${a.mood === "listening" ? "listening" : a.mood === "working" ? "working" : "connected"}` : "No agent connected yet";
  $("#send").hidden = !input.value.trim();
  input.placeholder = a || called.name ? `Write to ${a?.name ?? called.name}` : away ? (narrow() ? `Write to ${away.name}` : `Write to ${away.name}, and it comes here`) : narrow() ? "Write here" : "Write here. An agent reads it when it comes";
  drawReady();
  const doing = $("#doing"), now = performance.now(), drawing = isDrawing(now) && (!called.since || pointer.name === called.name);
  // An agent that said nothing for a while has stopped, or its program was closed.
  const works = !!a && a.mood === "working" && now - agentNews.at < 120_000 || !!called.since;
  const step = !chat.isOpen && lastStep && lastStep.until > now ? lastStep.line : null;
  doing.hidden = !drawing && !works && !step && !away;
  if (doing.hidden) return;
  if (away && !drawing && !step) {
    const key = `${away.key} ${away.page} ${away.title}`;
    doing.classList.add("still");
    if (doing.dataset.key === key) return;
    doing.dataset.key = key;
    return doing.replaceChildren(h("span", {}, `${away.name} is on "${away.title}"`),
      h("button", { type: "button", class: "turn", on: () => void goTo(away.page) }, "Go there"),
      h("button", { type: "button", class: "turn", on: () => void post("/bring", { agent: away.key }).catch((e) => note(e.message)) }, narrow() ? "Bring here" : "Bring it here"));
  }
  doing.classList.toggle("still", !drawing && !works);
  const words = drawing ? `${pointer.name}: ${pointer.doing}` : works ? `${a?.name ?? called.name}: ${a?.doing || "Working"}` : `${step!.who}: ${step!.text}`;
  const key = `${words}|${!!called.since}|${step?.step}|${step?.undone}|${stepBefore.step}`;
  if (doing.dataset.key !== key) doing.replaceChildren(h("i"), h("span", {}, words), h("em"), ...(called.since ? [stopButton()] : []), ...(step ? [beforeButton(step), turnButton(step)].filter((b) => b !== null) : []));
  doing.dataset.key = key;
  doing.querySelector("em")!.textContent = soLong();
}

// The agent's pointer

const hand = $("#pointer"), there = $("#over-there");
let lastPointer = "";
export function placePointer(now: number): void {
  const a = here();
  const show = pointer.placed && !!a && (now - pointer.seen < 9000 || a.mood === "working");
  const [x, y] = toScreen(pointer.x, pointer.y);
  const out = x < 0 || y < 0 || x > innerWidth || y > innerHeight;
  const key = `${show}${out}${Math.round(x * 4)}|${Math.round(y * 4)}`;
  if (key === lastPointer) return;
  lastPointer = key;
  hand.hidden = !show || out;
  there.hidden = !show || !out;
  if (!hand.hidden) {
    hand.style.transform = `translate(${x}px, ${y}px)`;
    hand.querySelector("span")!.textContent = pointer.name;
    hand.classList.toggle("left", x > innerWidth - 110);
  }
  if (!there.hidden) {
    there.textContent = `${pointer.name} is over here`;
    const w = there.offsetWidth, t = there.offsetHeight;
    there.style.transform = `translate(${Math.max(14, Math.min(innerWidth - w - 14, x - w / 2))}px, ${Math.max(70, Math.min(innerHeight - t - 130, y - t / 2))}px)`;
  }
}
there.onclick = () => {
  takeView();
  fit(true, { x: pointer.x - 400, y: pointer.y - 260, w: 800, h: 520 });
};

on(["chat", "agents"], drawLines);
on(["select", "items"], drawReady);
// The agent's words and answers must not hide what it has drawn. A chat the person opened may.
// The chat grew, and what an agent drew stays in sight. Only when somebody opens the chat the board does not jump.
new ResizeObserver(() => performance.now() - openedAt > 400 && follow()).observe(talk);
setInterval(agentLine, 15_000);
lines.addEventListener("mousedown", (e) => (e.target as Element).closest("button") && e.preventDefault());
ready.addEventListener("mousedown", (e) => e.preventDefault());
