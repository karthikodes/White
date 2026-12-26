// What a part gives back is HTML from anybody. Only what is on these lists is made anew, element by element. Everything else is
// left out with all that is in it. The policy of the frame's page stands behind this wall, and the policy of White behind that.

const HTML = new Set(("abbr article aside b blockquote br button caption code col colgroup dd del details div dl dt em fieldset figcaption figure footer h1 h2 h3 h4 h5 h6 header hr i img input ins " +
  "kbd label legend li main mark meter ol optgroup option output p pre progress q s section select small span strong sub summary sup table tbody td textarea tfoot th thead time tr u ul").split(" "));
const SVG = new Set("svg g path rect circle ellipse line polyline polygon text tspan defs linearGradient radialGradient stop clipPath mask pattern symbol use title desc marker".split(" "));
const ANY = new Set("class id title style role dir lang hidden data-on data-value".split(" "));
const MORE: Record<string, Set<string>> = Object.fromEntries(Object.entries({
  button: "disabled type", col: "span", colgroup: "span", details: "open", img: "src alt width height", input: "type value min max step checked disabled placeholder readonly maxlength", label: "for", li: "value", meter: "value min max low high optimum",
  ol: "start reversed type", optgroup: "label disabled", option: "value selected disabled label", progress: "value max", select: "disabled", td: "colspan rowspan", textarea: "rows cols placeholder disabled readonly maxlength", th: "colspan rowspan scope", time: "datetime", use: "href",
}).map(([k, v]) => [k, new Set(v.split(" "))]));
const DRAWN = new Set(("viewBox preserveAspectRatio x y x1 y1 x2 y2 dx dy cx cy r rx ry fx fy width height d points pathLength transform fill fill-opacity fill-rule stroke stroke-width stroke-linecap stroke-linejoin stroke-dasharray stroke-dashoffset " +
  "stroke-opacity stroke-miterlimit opacity offset stop-color stop-opacity gradientUnits gradientTransform spreadMethod patternUnits patternTransform patternContentUnits clip-path clip-rule clipPathUnits mask maskUnits text-anchor dominant-baseline " +
  "alignment-baseline font-size font-weight font-family letter-spacing rotate textLength lengthAdjust markerWidth markerHeight marker-start marker-mid marker-end refX refY orient vector-effect paint-order").split(" "));
/** Fields to type in. Nothing for passwords or files, and nothing the browser would fill in by itself. */
const TYPES = ["text", "number", "range", "checkbox", "radio", "color", "date", "time", "button"];
const SPACE = "http://www.w3.org/2000/svg";
/** More than this is no small thing on a board any more. */
export const MOST = { letters: 200_000, elements: 5_000, deep: 60 };

/** Words of a field come with these in the place of the letters that mean something in HTML, so they are words wherever a part puts them. */
const SAFE = "\uE000\uE001\uE002\uE003\uE004\uE005", MEAN = `&<>"'\``;
export const asWords = (t: string) => t.replace(/[\uE000-\uE005]/g, "").replace(/[&<>"'`]/g, (c) => SAFE[MEAN.indexOf(c)]!);
export const plain = (t: string) => t.replace(/[\uE000-\uE005]/g, (c) => MEAN[SAFE.indexOf(c)]!);

function value(tag: string, name: string, v: string): string | null {
  if (v.length > 20_000 && name !== "src") return null;
  // A colour or a mask can be something in this drawing, and nothing else that has an address.
  if (name !== "style" && /url|image|\\|\/\*/i.test(v) && DRAWN.has(name)) return /^url\(["']?#[\w-]+["']?\)$/.test(v) ? v : null;
  if (name === "src") return /^data:image\/(png|jpeg|gif|webp|svg\+xml)[;,]/i.test(v) ? v : null;
  if (name === "href") return /^#[\w-]+$/.test(v) ? v : null;
  if (name === "type" && tag === "input") return TYPES.includes(v) ? v : "text";
  if (name === "type" && tag === "button") return "button";
  return v;
}

/** The same thing made of allowed pieces only. Nothing of the original goes on living. */
export function clean(html: string): Node[] | null {
  if (html.length > MOST.letters) return null;
  // A document of its own, in which nothing is fetched and nothing runs.
  const from = new DOMParser().parseFromString(html, "text/html");
  let left = MOST.elements;
  const make = (n: Node, deep: number): Node | null => {
    if (n.nodeType === 3) return document.createTextNode(plain((n as Text).data));
    if (n.nodeType !== 1) return null;
    if (--left < 0 || deep > MOST.deep) throw new RangeError();
    const e = n as Element, svg = e.namespaceURI === SPACE, tag = e.localName;
    if (!(svg ? SVG : e.namespaceURI === "http://www.w3.org/1999/xhtml" ? HTML : new Set()).has(tag)) return null;
    const out = svg ? document.createElementNS(SPACE, tag) : document.createElement(tag);
    for (const { name, value: v } of [...e.attributes]) {
      if (!(ANY.has(name) || /^aria-[a-z]+$/.test(name) || (svg ? DRAWN.has(name) : false) || MORE[tag]?.has(name))) continue;
      const fine = value(tag, name, plain(v));
      if (fine !== null) out.setAttribute(name, fine);
    }
    if (tag === "input" || tag === "textarea") out.setAttribute("autocomplete", "off"), out.setAttribute("spellcheck", "false");
    if (tag === "input" && !out.hasAttribute("type")) out.setAttribute("type", "text");
    for (const c of e.childNodes) {
      const m = make(c, deep + 1);
      if (m) out.append(m);
    }
    return out;
  };
  try {
    return [...from.body.childNodes].map((n) => make(n, 0)).filter((n) => n !== null);
  } catch (e) {
    if (e instanceof RangeError) return null;
    throw e;
  }
}

/** Changes what is there into what is wanted, so that a field somebody types in or a slider in the hand stays the same one. */
export function morph(at: Element, wanted: Node[]): void {
  wanted.forEach((w, k) => {
    const have = at.childNodes[k];
    if (!have) return void at.append(w);
    if (have.nodeType !== w.nodeType || have.nodeName !== w.nodeName || (have as Element).getAttribute?.("type") !== (w as Element).getAttribute?.("type")) return void have.replaceWith(w);
    if (w.nodeType === 3) return void ((have as Text).data !== (w as Text).data && ((have as Text).data = (w as Text).data));
    const h = have as HTMLInputElement, n = w as HTMLInputElement, busy = document.activeElement === h;
    for (const a of h.getAttributeNames()) if (!n.hasAttribute(a)) h.removeAttribute(a);
    for (const a of n.getAttributeNames()) if (h.getAttribute(a) !== n.getAttribute(a)) h.setAttribute(a, n.getAttribute(a)!);
    if (!busy && ["INPUT", "TEXTAREA"].includes(h.tagName)) h.value = n.value, h.checked = n.checked;
    if (h.tagName !== "TEXTAREA") morph(h, [...n.childNodes]);
    if (!busy && h.tagName === "SELECT") h.value = n.value;
  });
  while (at.childNodes.length > wanted.length) at.lastChild!.remove();
}
