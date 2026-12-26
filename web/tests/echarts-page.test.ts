// Charts that the program draws with ECharts: the page shows what every picture of the board shows.
import assert from "node:assert/strict";
import { after, test } from "node:test";
import { browser, open, overHttp, pause, start, stopAll } from "./kit.ts";

const b = await browser();
after(async () => { await b.close(); await stopAll(); });

test("a funnel, a flow and one of an agent's own appear on the page, change, and say what is wrong", async () => {
  const s = await start(), p = await open(b, s.address, { w: 1400, h: 900 }), claude = await overHttp(s.address);
  const asked: string[] = [];
  p.on("response", (r) => { if (r.url().includes("/chart")) asked.push(`${r.status()}`); });
  const lines = `Who becomes a customer [funnel]:
  | Visits | 4,200 |
  | Baskets | 1,900 |
  | Orders | 1,100 |
Where the beans go [sankey]:
  | From | To | Bags |
  | Peru | Roastery | 60 |
  | Peru | Shop | 10 |
  | Roastery | Shop | 50 |
  with {"series":[{"nodeGap":20}]}
Own [chart custom]:
  with {
    "xAxis": {"type": "category", "data": ["a", "b"]},
    "yAxis": {},
    "series": [{"type": "bar", "data": [3, 5]}]
  }
`;
  const r = await claude.call("draw", { lines });
  assert.equal(r.wrong, false, r.text);
  assert.ok(!/cannot be drawn|Line \d/.test(r.text), r.text);
  await p.waitForFunction(() => (window as any).whiteboard.items.size === 3);
  await pause(1500);
  if (process.env.SHOTS) await p.screenshot({ path: `${process.env.SHOTS}/echarts.png` });
  assert.deepEqual(asked, ["200", "200", "200"]);
  // What `look` says can be drawn again, and changes nothing.
  const said = (await claude.call("look")).text;
  assert.match(said, /with \{"series":\[\{"nodeGap":20\}\]\}/);
  // Two flows from one place are two rows, and one of them changes.
  await claude.call("draw", { lines: "Where the beans go:\n  | Peru | Shop | 25 |" });
  const text = await p.waitForFunction(() => { const i = [...(window as any).whiteboard.items.values()].find((i: any) => i.style === "sankey"); return i.text.includes("25") && i.text; });
  assert.equal(await text.jsonValue(), "Where the beans go\nFrom | To | Bags\nPeru | Roastery | 60\nPeru | Shop | 25\nRoastery | Shop | 50");
  // In a circle there is none, and the agent and the board say so.
  const bad = await claude.call("draw", { lines: "Where the beans go:\n  | Shop | Peru | 5 |" });
  assert.match(bad.text, /Where the beans go" cannot be drawn: its flows go in a circle/);
  await pause(600);
  assert.ok(asked.includes("422"));
  // `with` is not for the charts that White draws itself, and has to be JSON.
  assert.match((await claude.call("draw", { lines: "Bags [columns]:\n  | Jan | 3 |\n  with {\"a\": 1}" })).text, /Line 3: `with` is for charts that ECharts draws/);
  assert.match((await claude.call("draw", { lines: "Own:\n  with {\"a\": 1" })).text, /Line 2: a bracket in the JSON/);
  await claude.close();
  await p.context().close();
});
