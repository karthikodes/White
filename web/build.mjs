// Builds the page into assets/page, from where the program serves it.
import { build } from "esbuild";
import { copyFile, readFile, writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";

const [out, src] = ["../assets/page/", "./src/"].map((f) => fileURLToPath(new URL(f, import.meta.url)));
await build({
  entryPoints: [`${src}main.ts`],
  bundle: true,
  minify: true,
  format: "esm",
  target: ["safari17", "chrome120", "firefox121"],
  outfile: `${out}app.js`,
  legalComments: "none",
});
// What runs in the closed frame of a part. It stands in its page as it is, so nothing in it may end a script.
await build({ entryPoints: [`${src}part/shell.ts`], bundle: true, minify: true, charset: "ascii", format: "iife", target: ["safari17", "chrome120", "firefox121"], outfile: `${out}part.js`, legalComments: "none" });
if (/<\/script|<!--/i.test(await readFile(`${out}part.js`, "utf8"))) throw new Error("part.js would end its own script");
await build({ entryPoints: [`${src}app.css`], minify: true, outfile: `${out}app.css` });
const name = (await readFile(`${src}name.ts`, "utf8")).match(/NAME = "(.+)"/)[1];
await writeFile(`${out}index.html`, (await readFile(`${src}index.html`, "utf8")).replaceAll("%NAME%", name));
await copyFile(`${src}icon.svg`, `${out}icon.svg`);
await copyFile(`${src}voice-tap.js`, `${out}voice-tap.js`);
console.log("built", out);
