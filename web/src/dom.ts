// Small helpers for the controls around the board: elements, the window next to a button, short notes.
export const $ = <T extends HTMLElement>(s: string) => document.querySelector<T>(s)!;
export const mac = /Mac|iPhone|iPad/.test(navigator.platform);
export const CMD = mac ? "⌘" : "Ctrl ";
/** A phone, or a window as narrow as one. The same width as in app.css. */
export const narrow = () => innerWidth < 720;
export const finger = matchMedia("(pointer: coarse)");

export type Child = Node | string | null | false | undefined;
export function h(tag: string, props: Record<string, unknown> = {}, ...children: Child[]): HTMLElement {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (k === "on") e.addEventListener("click", v as () => void);
    else if (k in e && k !== "style") (e as unknown as Record<string, unknown>)[k] = v;
    else if (v !== null && v !== undefined) e.setAttribute(k, String(v));
  }
  e.append(...children.filter((c): c is Node | string => !!c));
  return e;
}
export function html(text: string): Node {
  const t = document.createElement("template");
  t.innerHTML = text;
  return t.content.firstChild!;
}
export const icon = (d: string, box = 20) => html(`<svg class="i" viewBox="0 0 ${box} ${box}" aria-hidden="true">${d.startsWith("<") ? d : `<path d="${d}"/>`}</svg>`);

export const kept = (key: string): string | null => {
  try {
    return localStorage.getItem(`whiteboard-${key}`);
  } catch {
    return null;
  }
};
export const keep = (key: string, value: string): void => {
  try {
    localStorage.setItem(`whiteboard-${key}`, value);
  } catch { /* private window */ }
};

// A small window next to a button

const popped = $("#pop");
let owner: HTMLElement | null = null;
export function close(): void {
  popped.hidden = true;
  owner?.setAttribute("aria-expanded", "false");
  owner = null;
}
export type Side = "above" | "below";
/** Opens next to `by`. Asked for again by the same button it closes, unless it `stays`. */
export function pop(by: HTMLElement, content: HTMLElement | HTMLElement[], side: Side = "below", stays = false): void {
  if (owner === by && !popped.hidden && !stays) return close();
  close();
  owner = by;
  by.setAttribute("aria-expanded", "true");
  popped.replaceChildren(...[content].flat());
  popped.hidden = false;
  popped.classList.toggle("beside", !!by.closest("#dock") && !narrow());
  // The dock stands at the left of a wide window, so what belongs to it opens beside it.
  if (by.closest("#dock") && !narrow()) {
    const d = by.closest("#dock")!.getBoundingClientRect(), b = by.getBoundingClientRect(), high = popped.offsetHeight;
    popped.style.left = `${d.right + 12}px`;
    popped.style.top = `${Math.max(12, Math.min(innerHeight - high - 12, b.top + b.height / 2 - high / 2))}px`;
    popped.style.bottom = "auto";
    return;
  }
  // From the edge of the bar the button sits in, so the window never lies on it.
  const b = by.getBoundingClientRect(), p = popped.getBoundingClientRect(), bar = (by.closest("#dock, #bar, #talk form") ?? by).getBoundingClientRect();
  let y = side === "above" ? bar.top - p.height - 12 : bar.bottom + 12;
  if (y < 12) y = bar.bottom + 12;
  if (y + p.height > innerHeight - 12) y = bar.top - p.height - 12;
  popped.style.left = `${Math.max(12, Math.min(innerWidth - p.width - 12, b.left + b.width / 2 - p.width / 2))}px`;
  y = Math.max(12, Math.min(innerHeight - p.height - 12, y));
  // One that stands on its button stays there when what is in it becomes less or more.
  const stands = side === "above" && y < bar.top;
  popped.style.top = stands ? "auto" : `${y}px`;
  popped.style.bottom = stands ? `${innerHeight - y - p.height}px` : "auto";
}
addEventListener("keydown", (e) => {
  if (e.key === "Escape" && !popped.hidden) {
    const by = owner;
    close();
    by?.focus();
  }
}, true);
addEventListener("pointerdown", (e) => {
  const t = e.target as Node;
  if (!popped.hidden && !popped.contains(t) && !owner?.contains(t)) close();
}, true);

export function note(text: string, ms = 5000, act?: [string, () => unknown]): void {
  const p = h("p", {}, text, act && h("button", { on: () => { p.remove(); act[1](); } }, act[0]));
  $("#notes").append(p);
  setTimeout(() => p.remove(), ms);
}
export const row = (label: string, act: () => void, key = "", ...more: Child[]) =>
  h("button", { class: "row", on: () => { close(); act(); } }, ...more, label, key && h("kbd", {}, key));

export async function copyText(text: string): Promise<void> {
  try {
    await navigator.clipboard.writeText(text);
  } catch {
    const t = Object.assign(document.createElement("textarea"), { value: text });
    document.body.append(t);
    t.select();
    document.execCommand("copy");
    t.remove();
  }
}
export function copyRow(text: string): HTMLElement {
  const b = h("button", { type: "button" }, "Copy");
  b.addEventListener("click", async () => {
    await copyText(text);
    b.textContent = "Copied";
    setTimeout(() => (b.textContent = "Copy"), 1600);
  });
  return h("div", { class: "copy" }, h("code", {}, text), b);
}
