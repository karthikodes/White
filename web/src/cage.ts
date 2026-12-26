// White's side of a part that runs. The part is in a frame of its own origin, which can go nowhere and load nothing (src/cage.rs),
// and its script in a worker inside that. Nothing that comes from there is taken as it is.

export interface Part {
  name: string;
  /** The whole file of the part. */
  file: string;
  fields: Record<string, string>;
  w: number;
  h: number;
  dark?: boolean;
}
export interface Hears {
  /** Fields that somebody has changed by using the part. Only ones it has, and only words. */
  fields(f: Record<string, string>): void;
  /** Its state in words, for those who cannot see it. */
  say(words: string): void;
  state(is: "runs" | "wrong" | "stopped", why: string): void;
  /** Escape was pressed in it. */
  leave(): void;
}
export interface Caged {
  frame: HTMLIFrameElement;
  set(fields: Record<string, string>, size?: { w: number; h: number; dark?: boolean }): void;
  /** Whether clicks and keys go to the part. Until somebody wants that, it can be looked at only. */
  use(on: boolean): void;
  end(): void;
}
const NOTHING = ["accelerometer", "autoplay", "bluetooth", "camera", "clipboard-read", "clipboard-write", "display-capture", "encrypted-media", "fullscreen", "gamepad", "geolocation", "gyroscope", "hid", "identity-credentials-get",
  "idle-detection", "local-fonts", "magnetometer", "microphone", "midi", "payment", "picture-in-picture", "publickey-credentials-get", "screen-wake-lock", "serial", "storage-access", "usb", "web-share", "xr-spatial-tracking"];

/** Who had the keyboard last, outside of all parts. */
let typing: HTMLElement | null = null;
addEventListener("focusin", (e) => {
  if (!(e.target instanceof HTMLIFrameElement)) typing = e.target as HTMLElement;
});
const takeBack = (frame: HTMLIFrameElement) => {
  frame.blur();
  window.focus();
  if (typing?.isConnected) typing.focus({ preventScroll: true });
};

/** So long nothing is heard of a frame that lives. */
const SILENCE = 4000;

export function cage(host: HTMLElement, part: Part, hears: Hears): Caged {
  const frame = document.createElement("iframe"), { port1: port, port2 } = new MessageChannel();
  let fields = { ...part.fields }, begun = false, over = false, second = 0, many = 0, heard = performance.now();
  frame.setAttribute("sandbox", "allow-scripts");
  frame.setAttribute("allow", NOTHING.map((n) => `${n} 'none'`).join("; "));
  frame.referrerPolicy = "no-referrer";
  frame.title = `Part: ${part.name}`;
  frame.style.cssText = "display:block;width:100%;height:100%;border:0;background:none;color-scheme:normal";
  const use = (on: boolean) => {
    frame.inert = !on;
    frame.tabIndex = on ? 0 : -1;
    frame.style.pointerEvents = on ? "auto" : "none";
    if (!over) port.postMessage({ t: "use", on });
    if (on) frame.focus();
    else if (document.activeElement === frame) frame.blur(), window.focus();
  };
  const end = () => {
    over = true;
    clearInterval(watch);
    port.close();
    removeEventListener("blur", guard);
    frame.remove();
  };
  const stopped = (why: string) => (end(), hears.state("stopped", why));
  // Words go to whoever has the keyboard. A part has it only while somebody uses it.
  const guard = () => {
    if (document.activeElement === frame && frame.inert) takeBack(frame);
  };
  addEventListener("blur", guard);
  // A browser gives the closed frame a process of its own. If that dies, for example because the part has eaten all its memory,
  // nobody says so. The frame says every second that it is there. Behind another tab clocks go slowly, and nothing is counted.
  const watch = setInterval(() => {
    if (document.hidden) heard = performance.now();
    else if (performance.now() - heard > SILENCE) stopped("It has ended by itself.");
  }, 500);
  frame.addEventListener("load", () => {
    if (over) return;
    // It loads once. A second time means that it wanted to go somewhere, and the policy of this page has kept it from that.
    if (begun) return stopped("It tried to go somewhere else.");
    begun = true;
    frame.contentWindow!.postMessage({ file: part.file, fields, size: { w: part.w, h: part.h, dark: !!part.dark } }, "*", [port2]);
  });
  port.onmessage = ({ data: m }) => {
    heard = performance.now();
    const now = Math.floor(performance.now() / 1000);
    [second, many] = now === second ? [second, many + 1] : [now, 1];
    if (many > 200) return stopped("It says too much.");
    if (m?.t === "state" && ["runs", "wrong", "stopped"].includes(m.is)) return hears.state(m.is, String(m.why).slice(0, 300));
    if (m?.t === "say") return hears.say(String(m.words).replace(/\s+/g, " ").trim().slice(0, 300));
    if (m?.t === "leave") return hears.leave();
    if (m?.t !== "fields" || frame.inert || typeof m.fields !== "object" || !m.fields) return;
    // Nothing that the part has not had before, and nothing that is the same.
    const to = Object.fromEntries(Object.entries(m.fields).filter(([k, v]) => Object.hasOwn(fields, k) && typeof v === "string" && v !== fields[k]).map(([k, v]) => [k, (v as string).slice(0, 2000)]));
    if (!Object.keys(to).length) return;
    fields = { ...fields, ...to };
    hears.fields(to);
  };
  use(false);
  frame.src = "/part.html";
  host.append(frame);
  return {
    frame, use, end,
    set(to, size) {
      fields = { ...to };
      if (!over) port.postMessage({ t: "set", fields, ...(size ? { size } : {}) });
    },
  };
}
