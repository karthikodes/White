// Walking through a board: part after part in the order one reads them, into boxes and out again, and nothing is changed by it.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { after, before, test } from "node:test";
import type { Browser, Page } from "playwright-core";
import { browser, open, overHttp, pause, rest, spot, start, stopAll } from "./kit.ts";

let b: Browser;
before(async () => void (b = await browser()));
after(stopAll);
const now = async (p: Page) => (await p.locator("#walk .name").innerText()).replace("\n", " ");
const at = (p: Page, words: string) => p.waitForFunction((w) => document.querySelector("#walk .name")?.textContent?.endsWith(w), words);
const id = (p: Page, words: string) => p.evaluate((w) => [...(window as any).whiteboard.items.values()].find((i: any) => i.text.split("\n")[0] === w)?.id, words);
/** Whether all of an item is in the window. */
const inSight = async (p: Page, words: string) => {
  const s = await spot(p, await id(p, words)), { width, height } = p.viewportSize()!;
  return s.x - s.w / 2 >= 0 && s.x + s.w / 2 <= width && s.y - s.h / 2 >= 0 && s.y + s.h / 2 <= height - 80;
};

test("part after part in the order of the page, into a box and back to the same place", async () => {
  const s = await start(), a = await overHttp(s.address);
  await a.call("draw", { lines: "# Coffee\nIn short:\n  Goal\nHow it works:\n  Shop -> Checkout -> Bank\nWhere it stands:\n  | What | Now |\n  | Bags | 310 |\nNext:\n  ? Do we ship abroad?\ninside Checkout:\n  Basket -> Pay -> Receipt" });
  const p = await open(b, s.address, { w: 1280, h: 760 });
  await pause(600);
  const file = readFileSync(s.file, "utf8"), dock = p.locator("#dock"), walk = p.locator("#walk");
  assert.ok(await walk.isHidden());
  await p.keyboard.press("w");
  await at(p, "Coffee");
  for (const e of ["#dock", "#actions", "header", "#zoom", "#levels", "#talk"]) assert.ok(await p.locator(e).first().isHidden(), e);
  const names = [await now(p)];
  for (let k = 0; k < 4; k++) await p.keyboard.press(["ArrowRight", " ", "PageDown", "Enter"][k]!), names.push(await now(p));
  assert.deepEqual(names, ["1 of 5 Coffee", "2 of 5 In short", "3 of 5 How it works", "4 of 5 Where it stands", "5 of 5 Next"]);
  await p.keyboard.press("ArrowRight");
  await p.getByText("That was the last part").waitFor();
  assert.equal(await now(p), "5 of 5 Next");
  // Any part from the list, and what it is about can be seen.
  await p.click("#walk .name");
  await p.locator("#pop").getByRole("button", { name: /^How it works/ }).click();
  await at(p, "How it works");
  await rest(p);
  assert.ok(await inSight(p, "Shop") && await inSight(p, "Bank"));
  // A click on a box with something in it goes in, and Escape comes back out to here.
  const box = await spot(p, await id(p, "Checkout"));
  await p.mouse.click(box.x, box.y);
  await at(p, "Checkout");
  await p.waitForFunction(() => [...(window as any).whiteboard.items.values()].some((i: any) => i.text === "Receipt"));
  await rest(p);
  assert.ok(await inSight(p, "Basket") && await inSight(p, "Receipt"));
  await p.keyboard.press("ArrowRight");
  assert.equal(await now(p), "2 of 4 Basket");
  await p.keyboard.press("Escape");
  await at(p, "How it works");
  await p.waitForFunction(() => [...(window as any).whiteboard.items.values()].some((i: any) => i.text === "Bank"));
  await rest(p);
  assert.equal(await now(p), "3 of 5 How it works");
  assert.ok(await inSight(p, "Shop") && await inSight(p, "Bank"));
  // Elsewhere a click goes on, on the left side back.
  await p.mouse.click(900, 80);
  await at(p, "Where it stands");
  await p.mouse.click(60, 80);
  await at(p, "How it works");
  // Letters that are tools elsewhere do nothing here, and nothing was changed by all of it.
  await p.keyboard.press("b");
  await p.keyboard.press("Delete");
  await p.keyboard.press("Escape");
  await dock.waitFor();
  assert.ok(await walk.isHidden());
  assert.equal(await p.locator('#dock [data-tool="select"]').getAttribute("aria-pressed"), "true");
  await pause(500);
  assert.equal(readFileSync(s.file, "utf8"), file);
});

test("without sections it goes along the arrows, stays where it is while others draw, and works with a finger", async () => {
  const s = await start(), a = await overHttp(s.address);
  await a.call("draw", { lines: "Order -> Pack -> Send -> Thank" });
  const p = await open(b, s.address, { w: 390, h: 780, touch: true });
  await pause(500);
  // From the menu, because a phone has no keys.
  await p.locator("#menu").tap();
  await p.getByRole("button", { name: /^Walk through it/ }).tap();
  await p.locator("#walk").waitFor();
  const tap = () => p.touchscreen.tap(300, 200);
  await tap();
  await at(p, "Order");
  await tap();
  await at(p, "Pack");
  assert.equal(await now(p), "3 of 5 Pack");
  await rest(p);
  assert.ok(await inSight(p, "Pack"));
  await a.call("draw", { lines: "Pay -> Order" });
  await p.waitForFunction(() => document.querySelector("#walk small")?.textContent?.endsWith("of 6"));
  assert.equal(await now(p), "4 of 6 Pack");
  const bar = (await p.locator("#walk").boundingBox())!;
  assert.ok(bar.x >= 0 && bar.x + bar.width <= 390);
  await p.locator('#walk [aria-label="Next"]').tap();
  await at(p, "Send");
  await p.locator('#walk [aria-label="End"]').tap();
  await p.locator("#dock").waitFor();
});

test("with nothing to walk through it says so", async () => {
  const s = await start(), p = await open(b, s.address);
  await p.keyboard.press("w");
  await p.getByText("There is nothing on the board yet.").waitFor();
  assert.ok(await p.locator("#walk").isHidden());
});
