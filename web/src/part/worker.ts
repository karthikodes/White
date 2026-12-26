// What stands before the script of a part in its worker. It has no document there, and only the names on this list: the language
// itself, clocks, and what one draws with. It must not use anything from outside its own braces, because it goes over as text.

const KNOWN = ("Object Function Array Number parseFloat parseInt Infinity NaN undefined Boolean String Symbol Date Promise RegExp Error AggregateError EvalError RangeError ReferenceError SyntaxError TypeError URIError SuppressedError globalThis JSON Math Intl Temporal " +
  "ArrayBuffer SharedArrayBuffer Atomics DataView Uint8Array Int8Array Uint16Array Int16Array Uint32Array Int32Array Float16Array Float32Array Float64Array Uint8ClampedArray BigUint64Array BigInt64Array Map BigInt Set WeakMap WeakSet WeakRef FinalizationRegistry Proxy Reflect " +
  "Iterator DisposableStack AsyncDisposableStack decodeURI decodeURIComponent encodeURI encodeURIComponent escape unescape eval isFinite isNaN console self location constructor setTimeout clearTimeout setInterval clearInterval queueMicrotask requestAnimationFrame cancelAnimationFrame " +
  "performance structuredClone atob btoa TextEncoder TextDecoder OffscreenCanvas OffscreenCanvasRenderingContext2D Path2D ImageData ImageBitmap createImageBitmap CanvasGradient CanvasPattern TextMetrics DOMMatrix DOMMatrixReadOnly DOMPoint DOMPointReadOnly DOMRect DOMRectReadOnly " +
  "WebGLRenderingContext WebGL2RenderingContext").split(" ");

function first(known: string[]): void {
  const g = self as any, post = g.postMessage.bind(g), hear = g.addEventListener.bind(g), keep = new Set(known);
  // Off the thing itself and off everything it comes from, except what every object has.
  for (let o = g; o && o !== Object.prototype; o = Object.getPrototypeOf(o)) {
    for (const n of Object.getOwnPropertyNames(o)) if (!keep.has(n)) try { delete o[n]; } catch { /* not ours to take */ }
  }
  const back = (t: unknown) => String(t ?? "").replace(/[\uE000-\uE005]/g, (c) => `&<>"'\``["\uE000\uE001\uE002\uE003\uE004\uE005".indexOf(c)]!);
  // On a canvas there is no HTML, so the words are the plain ones.
  const pen = g.OffscreenCanvasRenderingContext2D?.prototype;
  for (const n of ["fillText", "strokeText", "measureText"]) {
    const old = pen?.[n];
    if (old) pen[n] = function (t: unknown, ...more: unknown[]) { return old.call(this, back(t), ...more); };
  }
  const part: any = { draw: null, on: null, say: null, every: 0, canvas: null, text: back };
  Object.defineProperty(g, "part", { value: part, enumerable: true });
  let size = { w: 0, h: 0, dark: false };
  hear("message", async ({ data: m }: MessageEvent) => {
    const answer: Record<string, unknown> = { n: m.n };
    try {
      if (m.canvas) part.canvas = m.canvas;
      if (m.size) size = m.size;
      if (m.t === "draw") {
        const html = await part.draw?.({ ...m.fields }, { ...size, now: Date.now() });
        if (typeof html === "string") answer.html = html;
        const say = await part.say?.({ ...m.fields });
        if (say !== undefined && say !== null) answer.say = String(say).slice(0, 1000);
        answer.every = Number(part.every) || 0;
      }
      if (m.t === "on") answer.fields = (await part.on?.(m.name, m.value, { ...m.fields })) ?? null;
      post(answer);
    } catch (e) {
      try { post({ n: m.n, wrong: String((e as Error)?.message ?? e).slice(0, 300) }); } catch { /* it cannot even be said */ }
    }
  });
}

/** The whole script for the worker. The part's own begins on its second line. */
export const script = (code: string) => `(${first.toString()})(${JSON.stringify(KNOWN)});\n${code}`;
