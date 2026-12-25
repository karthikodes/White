// One-off, in Node because the icons are JavaScript data: picks the icons White comes with out of Lucide, and turns each into one path.
//   npm pack lucide-static   (then unpack it)
//   node tools/icons.mjs <unpacked package folder>
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
const from = process.argv[2], root = fileURLToPath(new URL("../", import.meta.url));
/** The shapes in one icon: [tag, attributes]. */
const shapes = (name) => {
  const file = `${from}/icons/${name}.svg`;
  if (!existsSync(file)) throw new Error(`Lucide has no ${name}`);
  const inside = readFileSync(file, "utf8").match(/<svg[^>]*>([^]*)<\/svg>/)[1];
  return [...inside.matchAll(/<(\w+)([^>]*?)\/?>/g)].map(([, tag, a]) => [tag, Object.fromEntries([...a.matchAll(/([\w-]+)="([^"]*)"/g)].map((m) => [m[1], m[2]]))]);
};
// Our name, then Lucide's when it is another one, then words people use for it.
const LIST = `user,user-round,person
users,users-round,people team customers
chat,message-circle,message comment
mail,,email letter post
phone,,call
send
bell,,notification
calendar,,date
clock,,time
server
database,,db storage
cloud
globe,,web browser internet website
cpu,,chip processor
wifi,,network
smartphone,,mobile app
laptop,,computer
monitor,,screen desktop
plug,,api connector integration
lock,,private
key,,password login token
shield,,security secure
card,credit-card,payment pay
money,dollar-sign,price cost dollar
cart,shopping-cart,checkout basket
package,,parcel box product
truck,,delivery shipping
store,,shop
pin,map-pin,location place map
house,,home
briefcase,,work business
file,file-text,document doc page
sheet,file-spreadsheet,spreadsheet excel csv
slides,presentation,powerpoint keynote deck
music,,audio sound song
archive,file-archive,zip
folder
image,,picture photo
camera
video
mic,,voice speech
book,,docs manual
link
download
upload
code
terminal,,console shell
bug,,error
branch,git-branch,git github gitlab repo
flow,workflow,process pipeline
layers,,queue stack
settings,,gear config
wrench,,tool repair
search,,find
rocket,,launch ship
zap,,fast speed event
flame,,hot urgent
star,,favourite
heart,,love
flag,,milestone
target,,goal
bulb,lightbulb,idea
brain,,model thinking
bot,,ai robot agent
sparkles,,magic new
alert,triangle-alert,warning danger risk
check,,yes ok
x,,no
eye,,view watch
trash,trash-2,delete bin
chart,chart-column,stats analytics graph
gift,,present
bike,,bicycle rider
plant,sprout,leaf farm nature
coffee,,drink cafe
food,utensils,restaurant meal
building,,office company
school,graduation-cap,student learn education
health,stethoscope,doctor hospital
law,scale,legal justice balance
split,,fork choice
award,,prize quality
puzzle,,piece extension`;
const n = (v) => String(+(+v).toFixed(2));
const path = ([tag, a]) => {
  const v = Object.fromEntries(Object.entries(a).filter(([k]) => k !== "key").map(([k, x]) => [k, tag === "path" || k === "points" ? x : +x]));
  // A path of its own may begin with a small m, which means something else after another path.
  if (tag === "path") return v.d.replace(/^m\s*(-?[\d.]+)[\s,]*(-?[\d.]+)\s*(?=([-\d.])?)/, (_, x, y, more) => `M${x} ${y}${more ? "l" : ""}`);
  if (tag === "line") return `M${n(v.x1)} ${n(v.y1)}L${n(v.x2)} ${n(v.y2)}`;
  if (tag === "polyline" || tag === "polygon") return `M${v.points.trim().split(/[\s,]+/).map(n).join(" ")}${tag === "polygon" ? "z" : ""}`;
  if (tag === "circle" || tag === "ellipse") {
    const [rx, ry] = [v.rx ?? v.r, v.ry ?? v.r];
    return `M${n(v.cx - rx)} ${n(v.cy)}a${n(rx)} ${n(ry)} 0 1 0 ${n(2 * rx)} 0a${n(rx)} ${n(ry)} 0 1 0 ${n(-2 * rx)} 0`;
  }
  if (tag === "rect") {
    const [w, h, r] = [v.width, v.height, Math.min(v.rx ?? v.ry ?? 0, v.width / 2, v.height / 2)], x = v.x ?? 0, y = v.y ?? 0, c = r ? (dx, dy) => `a${n(r)} ${n(r)} 0 0 1 ${n(dx)} ${n(dy)}` : () => "";
    return `M${n(x + r)} ${n(y)}h${n(w - 2 * r)}${c(r, r)}v${n(h - 2 * r)}${c(-r, r)}h${n(2 * r - w)}${c(-r, -r)}v${n(2 * r - h)}${c(r, -r)}z`;
  }
  throw new Error(`no path for <${tag}>`);
};
const icons = {}, words = {};
for (const l of LIST.split("\n")) {
  const [name, theirs, also] = l.split(",");
  icons[name] = shapes(theirs || name).map(path).join("");
  for (const w of (also ?? "").split(" ").filter(Boolean)) words[w] = name;
}
const lines = (o) => Object.entries(o).map(([k, v]) => `    ${JSON.stringify(k)}: ${JSON.stringify(v)}`).join(",\n");
writeFileSync(`${root}shared/icons.json`, `{\n  "paths": {\n${lines(icons)}\n  },\n  "words": {\n${lines(words)}\n  }\n}\n`);
writeFileSync(`${root}assets/LUCIDE.txt`, `The icons in shared/icons.json come from Lucide (https://lucide.dev), turned into single paths.\n\n${readFileSync(`${from}/LICENSE`, "utf8")}`);
console.log(Object.keys(icons).length, "icons");
