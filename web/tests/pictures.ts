// Makes the pictures and the clip in docs/ from the running program: `node tests/pictures.ts [clip]`.
// The agent here is a script that uses the real tools over MCP. No model is called.
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type { Page } from "playwright-core";
import { type AgentHands, browser, open, overHttp, pause, spot, start, stopAll } from "./kit.ts";
import { fileURLToPath } from "node:url";

const docs = fileURLToPath(new URL("../../docs/", import.meta.url));

const DELIVERY = `# Same-day delivery
// Drawing how an order travels
Shop app [blue, fill] -> Gateway: HTTPS
Our servers [blue]:
  Gateway -> Orders -> In stock? [diamond, violet]
  Orders -> Order history [db, teal, fill]
  In stock? -> Route planner [dashed]: yes
Orders -> Bank [ellipse, green]: pay
Route planner -> Rider phone [pill, orange, fill]: next stop
In stock? -> Shop app: no, tell them
Still to settle [orange]:
  ! Riders lose signal in basements
  ? Who pays when nobody is home?
  * Let neighbours accept parcels
  = One bank or two?
  [x] Ask 12 shops about Sunday`;

async function pictures(): Promise<void> {
  const s = await start(join(mkdtempSync(join(tmpdir(), "whiteboard-")), "delivery.json"));
  const b = await browser();
  const shot = (p: Page, name: string) => p.screenshot({ path: `${docs}${name}.png` });
  const p = await open(b, s.address);
  await pause(700);
  await shot(p, "empty");
  const a = await overHttp(s.address);
  await a.call("draw", { lines: DELIVERY });
  await pause(2100);
  await shot(p, "agent-at-work");
  await pause(2800);
  await a.call("arrange");
  await a.call("say", { text: "This is how I understand it. What hurts most today?", choices: ["Basements", "Nobody home"] });
  await pause(900);
  await p.keyboard.press("1");
  await pause(700);
  await shot(p, "light");
  const d = await open(b, s.address, { dark: true });
  await pause(500);
  const at = await spot(d, "in-stock");
  await d.mouse.click(at.x, at.y);
  await pause(300);
  await shot(d, "dark");
  const f = await open(b, s.address, { w: 390, h: 844, touch: true, scale: 2 });
  await pause(500);
  await a.call("say", { text: "Shall I draw what happens in a basement?", choices: ["Yes", "Later"] });
  await pause(600);
  await shot(f, "phone");
  // Pointing at two things while writing.
  await f.context().close();
  await d.context().close();
  const [x, y] = [await spot(p, "orders"), await spot(p, "in-stock")];
  const mid = [(x.x + y.x) / 2, (x.y + y.y) / 2] as const;
  await p.keyboard.down("k");
  for (let k = 0; k <= 40; k++) {
    const t = -2.2 + (k / 40) * 6.5;
    await p.mouse.move(mid[0] + Math.cos(t) * (Math.abs(y.x - x.x) / 2 + 92), mid[1] + Math.sin(t) * (Math.abs(y.y - x.y) / 2 + 84));
    if (k === 0) await p.mouse.down();
  }
  await p.mouse.up();
  await pause(400);
  await p.keyboard.up("k");
  await p.keyboard.type("Can this be one step?");
  await p.locator("#lines").evaluate((e) => (e.style.visibility = "hidden"));
  await pause(200);
  await shot(p, "pointing");
}

/** The mouse is not part of a headless picture, so for the clip it is drawn in where it really is. */
const showMouse = (p: Page) => p.evaluate(() => {
  const m = document.createElement("div");
  m.innerHTML = `<svg width="24" height="26" viewBox="0 0 26 28"><path d="M3 2.5 22.5 13 13.6 15.4 9.4 24z" fill="#fff" stroke="#111" stroke-width="2"/></svg>`;
  m.style.cssText = "position:fixed;left:0;top:0;z-index:99;pointer-events:none;transform:translate(-99px,0)";
  document.body.append(m);
  addEventListener("pointermove", (e) => (m.style.transform = `translate(${e.clientX - 3}px,${e.clientY - 2}px)`), true);
});

async function clip(): Promise<void> {
  const s = await start(join(mkdtempSync(join(tmpdir(), "whiteboard-")), "web-shop.json"));
  const b = await browser();
  const p = await open(b, s.address, { w: 1280, h: 800, scale: 1.5 });
  await showMouse(p);
  const frames = mkdtempSync(join(tmpdir(), "whiteboard-frames-"));
  const list: { file: string; t: number }[] = [];
  const cdp = await p.context().newCDPSession(p);
  let recording = true;
  cdp.on("Page.screencastFrame", (f) => {
    // One more may be on its way after the end.
    if (!recording) return;
    const file = join(frames, `${String(list.length).padStart(5, "0")}.jpg`);
    writeFileSync(file, Buffer.from(f.data, "base64"));
    list.push({ file, t: f.metadata.timestamp! });
    void cdp.send("Page.screencastFrameAck", { sessionId: f.sessionId });
  });
  await cdp.send("Page.startScreencast", { format: "jpeg", quality: 88, maxWidth: 1920, maxHeight: 1200 });

  const glide = async (x: number, y: number, ms: number) => {
    const from = mouse;
    const n = Math.max(2, Math.round(ms / 16));
    for (let k = 1; k <= n; k++) {
      const t = k / n, e = t < 0.5 ? 2 * t * t : 1 - (2 - 2 * t) ** 2 / 2;
      await p.mouse.move(from[0] + (x - from[0]) * e, from[1] + (y - from[1]) * e);
      await pause(11);
    }
    mouse = [x, y];
  };
  let mouse: [number, number] = [900, 640];
  const grab = async (id: string, dx: number, dy: number, ms: number) => {
    const at = await spot(p, id);
    await glide(at.x + 20, at.y + 6, 380);
    await p.mouse.down();
    await glide(at.x + 20 + dx, at.y + 6 + dy, ms);
    await p.mouse.up();
  };
  await p.mouse.move(...mouse);
  const a: AgentHands = await overHttp(s.address);
  const waiting = a.call("wait", { seconds: 30 });
  await pause(900);
  await glide(560, 757, 500);
  await p.mouse.down();
  await p.mouse.up();
  await p.keyboard.type("Draw how an order gets paid", { delay: 38 });
  await p.keyboard.press("Enter");
  await waiting;
  await pause(700);
  await p.keyboard.press("Escape");
  await a.call("draw", { lines: `# Paying an order
// Drawing how an order gets paid
Storefront [blue, fill] -> Orders API: HTTPS
Backend:
  Orders API -> Job queue [pill]: jobs
  Job queue -> Payment worker
  Payment worker -> Orders [db, teal, fill]: result
  Orders API -> Orders
Payment worker -> Bank [ellipse, green]: charge` });
  // The person moves things while the agent is still drawing.
  await pause(1300);
  await grab("storefront", 0, 150, 900);
  await pause(200);
  const second = a.call("draw", { lines: `// Adding what goes wrong
! Checkout is slow at noon [below Storefront]
! Some cards are charged twice [below Payment worker]
Some cards are charged twice -> Payment worker
? Do we keep card details, or does the bank? [above Bank]` });
  await grab("bank", 20, 150, 1100);
  await second;
  await pause(500);
  await a.call("say", { text: "Two pains and one question are open. Shall I tidy up?", choices: ["Yes, tidy", "Leave it"] });
  const answer = a.call("wait", { seconds: 20 });
  await pause(1300);
  const yes = (await p.locator('.choices button:has-text("Yes, tidy")').boundingBox())!;
  await glide(yes.x + yes.width / 2, yes.y + yes.height / 2, 600);
  await p.mouse.down();
  await p.mouse.up();
  await answer;
  await a.call("arrange");
  await pause(800);
  await p.keyboard.press("Escape");
  await p.keyboard.press("1");
  await pause(1200);
  const open1 = (await p.locator("#open").boundingBox())!;
  await glide(open1.x + 40, open1.y + 18, 700);
  await p.mouse.down();
  await p.mouse.up();
  await pause(1900);
  await p.mouse.down();
  await p.mouse.up();
  await pause(900);
  recording = false;
  await cdp.send("Page.stopScreencast");

  const text = list.map((f, k) => `file '${f.file}'\nduration ${Math.max(0.001, (list[k + 1]?.t ?? f.t + 0.5) - f.t).toFixed(4)}`).join("\n");
  writeFileSync(join(frames, "list.txt"), `${text}\nfile '${list.at(-1)!.file}'\n`);
  execFileSync("ffmpeg", ["-loglevel", "error", "-y", "-f", "concat", "-safe", "0", "-i", join(frames, "list.txt"), "-vf", "fps=30,scale=1440:-2:flags=lanczos,format=yuv420p", "-c:v", "libx264", "-crf", "23", "-preset", "slow", "-movflags", "+faststart", `${docs}clip.mp4`]);
  console.log(`${list.length} frames, ${(list.at(-1)!.t - list[0]!.t).toFixed(1)} s`);
  rmSync(frames, { recursive: true });
}

mkdirSync(docs, { recursive: true });
try {
  await (process.argv[2] === "clip" ? clip() : pictures());
} finally {
  await stopAll();
}
