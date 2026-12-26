// The page in a window of its own on a Mac (src/shell.rs), and what the web engine of macOS and Safari does differently.
import { h, note } from "./dom.ts";
import { add } from "./pages.ts";
import { items } from "./state.ts";
import { openExport } from "./takeout.ts";
import { openWall } from "./wall.ts";

/** Said by the window before anything here runs. */
const shell = (window as { shell?: string }).shell;
const tell = (words: string) => (window as unknown as { ipc?: { postMessage(words: string): void } }).ipc?.postMessage(words);

if (shell) {
  document.documentElement.classList.add("shell", shell);
  // The strip at the top holds the window, as the bar of any other one does.
  const strip = h("div", { id: "strip", "aria-hidden": "true" });
  document.body.append(strip);
  document.addEventListener("mousedown", (e) => {
    const on = e.target as Element, bar = on === strip || (on.closest("#wall header, #welcome .top") && !on.closest("button, input, a"));
    // Once it is held, macOS keeps the mouse to itself, so the second click has to be known by its press.
    if (bar && e.button === 0) tell(e.detail > 1 ? "twice" : "hold");
  });
  addEventListener("shell", (e) => {
    const what = (e as CustomEvent<string>).detail;
    if (what === "boards") void openWall();
    else if (what === "new") void add();
    else if (what === "export") items.size ? void openExport() : note("There is nothing on the board yet.");
    else if (what.startsWith("say ")) note(what.slice(4), 7000);
  });
}

// Whether there is something to copy is asked beforehand here, and without an answer the keys do nothing on the board.
for (const n of ["beforecopy", "beforecut", "beforepaste"]) document.addEventListener(n, (e) => {
  if (!(e.target instanceof Element && e.target.closest("input, textarea, [contenteditable]"))) e.preventDefault();
});

// Two fingers that spread come as events of their own here. In other browsers they are a wheel with Ctrl held.
let size = 1;
const canvas = document.querySelector<HTMLCanvasElement>("#board")!;
document.addEventListener("gesturestart", () => (size = 1));
document.addEventListener("gesturechange", (e) => {
  const { scale, clientX, clientY } = e as Event & { scale: number; clientX: number; clientY: number };
  if (!(scale > 0)) return;
  canvas.dispatchEvent(new WheelEvent("wheel", { ctrlKey: true, deltaY: -Math.log(scale / size) / 0.011, clientX, clientY, cancelable: true }));
  size = scale;
});
