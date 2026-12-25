// The key to the boards, and everything that goes to the program with it. White opens this page with a ticket in
// the address, which works once. The page trades it for the key and keeps that for this browser.
const KEY = "white-key";
const read = () => {
  try {
    return localStorage.getItem(KEY) ?? "";
  } catch {
    return "";
  }
};
let key = read();

/** The page this tab shows. It is in the address, so back, reload and bookmarks do what they always do. */
export const pageId = location.pathname.match(/^\/p\/([a-z0-9-]+)/)?.[1] ?? "";
const about = (path: string, more: Record<string, string> = {}) => `${path}?${new URLSearchParams({ page: pageId, ...more })}`;

export const api = (path: string, how: RequestInit = {}, more: Record<string, string> = {}): Promise<Response> =>
  fetch(about(path, more), { ...how, headers: { "x-key": key, ...how.headers } });
export async function post(path: string, body: object = {}): Promise<Record<string, any>> {
  const r = await api(path, { method: "POST", body: JSON.stringify(body), headers: { "content-type": "application/json" } });
  if (!r.ok) throw new Error(await r.text());
  return (r.headers.get("content-type") ?? "").includes("json") ? r.json() : {};
}
/** A browser cannot send the key in a header here, so it goes along as the name of a protocol, not in the address. */
export const live = (path: string, more: Record<string, string> = {}): WebSocket =>
  new WebSocket(`ws://${location.host}${about(path, more)}`, ["white", `key.${key}`]);

/** An answer at once, for the clipboard, which does not wait. */
export function now(path: string, body: object): string | null {
  try {
    const r = new XMLHttpRequest();
    r.open("POST", about(path), false);
    r.setRequestHeader("content-type", "application/json");
    r.setRequestHeader("x-key", key);
    r.send(JSON.stringify(body));
    return r.status === 200 ? r.responseText : null;
  } catch {
    return null;
  }
}

/** True when this tab may stay. Otherwise it is on its way to its page, or has to wait for the key. */
export async function enter(): Promise<"in" | "locked" | "away"> {
  const ticket = location.hash.match(/^#t=(\w+)/)?.[1];
  if (ticket) {
    history.replaceState(null, "", location.pathname);
    const r = await fetch("/enter", { method: "POST", body: ticket }).catch(() => null);
    if (r?.ok) {
      key = (await r.json()).key;
      try {
        localStorage.setItem(KEY, key);
      } catch { /* private window: good for this tab */ }
    }
  }
  if (!key) return "locked";
  if (pageId) return "in";
  const r = await api("/open", { method: "POST", body: "{}", headers: { "content-type": "application/json" } }).catch(() => null);
  if (!r?.ok) return "locked";
  location.replace(`/p/${(await r.json()).page}`);
  return "away";
}

/** White was started again and has a new key. Another tab may bring it. */
export function onNewKey(act: () => void): void {
  addEventListener("storage", (e) => {
    if (e.key !== KEY || !e.newValue || e.newValue === key) return;
    key = e.newValue;
    act();
  });
}
/** What is wrong when the live connection does not come back. */
export async function whyNot(): Promise<"away" | "locked" | "gone" | "ok"> {
  const r = await api("/versions").catch(() => null);
  return !r ? "away" : r.status === 401 ? "locked" : r.status === 404 ? "gone" : "ok";
}
