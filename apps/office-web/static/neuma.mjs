// neuma 30ac67123b7c6ff7c25b9d54da68c2f8dcacc47a (GABC and a page-supplied metrics table, external wasm); scripts/build-neuma-web.sh
const WASM_GZIP_BASE64 = "";
const wasmUrl = () => new URL("./neuma.wasm", import.meta.url);
let module = null;
let wasm = null;
let generation = 0;
let crashed = null;
const encoder = new TextEncoder();
const decoder = new TextDecoder();
function fail(Kind, code, message, cause) {
  const e = new Kind(`neuma: ${message}`, cause === undefined ? undefined : { cause });
  e.code = code;
  return e;
}
const engineErrors = new WeakSet();
function exportsOf(instance) {
  const out = {};
  for (const [name, value] of Object.entries(instance.exports)) {
    out[name] = typeof value !== "function" ? value : (...args) => {
      try {
        return value(...args);
      } catch (e) {
        if (e !== null && typeof e === "object") engineErrors.add(e);
        throw e;
      }
    };
  }
  return out;
}
function instantiate() {
  wasm = exportsOf(new WebAssembly.Instance(module, {}));
  generation += 1;
  crashed = null;
  if (layoutBudget.current !== DEFAULT_LAYOUT_BUDGET.current || layoutBudget.stale !== DEFAULT_LAYOUT_BUDGET.stale) {
    wasm.neuma_set_layout_budget(layoutBudget.current, layoutBudget.stale);
  }
  if (lyricMetrics) {
    try {
      sendMetrics(lyricMetrics);
    } catch (error) {
      lyricMetrics = null;
      throw error;
    }
  }
}
export function initSync(bytes) {
  if (wasm) return;
  if (!module) module = new WebAssembly.Module(bytes);
  instantiate();
}
export async function init(bytes) {
  if (wasm) return;
  if (module) return instantiate();
  if (bytes) return initSync(bytes);
  const url = wasmUrl();
  if (url) {
    let response;
    try {
      response = await fetch(url);
    } catch (e) {
      const hint = url.protocol === "file:" ? "; this runtime can't fetch a file: URL, so pass the bytes: init(readFileSync(<path to neuma.wasm>))" : "";
      throw fail(Error, "fetch", `fetching ${url} failed${hint}`, e);
    }
    if (!response.ok) throw fail(Error, "fetch", `fetching ${url} failed: ${response.status}`);
    return initSync(new Uint8Array(await response.arrayBuffer()));
  }
  const packed = Uint8Array.from(atob(WASM_GZIP_BASE64), (c) => c.charCodeAt(0));
  const stream = new Blob([packed]).stream().pipeThrough(new DecompressionStream("gzip"));
  initSync(new Uint8Array(await new Response(stream).arrayBuffer()));
}
function ready() {
  if (crashed) throw fail(Error, "engine-stopped", "the engine stopped on an internal error; call init() again", crashed);
  if (!wasm) throw fail(Error, "not-initialized", "call init() first");
  return wasm;
}
function need(w, name, what) {
  if (typeof w[name] !== "function") throw fail(Error, "unsupported", `this build of the module has no ${what}`);
  return w[name];
}
function engineResult(out) {
  if (out.error) throw fail(Error, "tone", out.error);
  return out;
}
const invalid = (message) => fail(TypeError, "invalid-option", message);
function options(given, defaults, what) {
  const out = { ...defaults };
  if (given === undefined || given === null) return out;
  if (typeof given !== "object") throw invalid(`${what} takes an options object; got ${JSON.stringify(given)}`);
  for (const key of Object.keys(given)) {
    if (!Object.hasOwn(defaults, key)) {
      throw invalid(`${what} has no option ${JSON.stringify(key)}; its options are ${Object.keys(defaults).join(", ")}`);
    }
    const v = given[key];
    if (v !== undefined && v !== null) out[key] = v;
  }
  return out;
}
function oneOf(name, value, allowed) {
  const i = allowed.indexOf(value);
  if (i < 0) throw invalid(`${name} must be ${allowed.map((v) => `"${v}"`).join(", ")}; got ${JSON.stringify(value)}`);
  return i;
}
const isCrash = (e) =>
  e instanceof WebAssembly.RuntimeError || (e instanceof RangeError && engineErrors.has(e));
function guarded(f) {
  const w = ready();
  try {
    return f(w);
  } catch (e) {
    if (isCrash(e)) {
      wasm = null;
      crashed = e;
    }
    throw e;
  }
}
function putInput(text) {
  const w = ready();
  const bytes = encoder.encode(text);
  const ptr = w.neuma_input(bytes.length) >>> 0;
  new Uint8Array(w.memory.buffer, ptr, bytes.length).set(bytes);
}
function takeOutput() {
  const w = ready();
  const ptr = w.neuma_output_ptr() >>> 0;
  const len = w.neuma_output_len() >>> 0;
  return decoder.decode(new Uint8Array(w.memory.buffer, ptr, len));
}
const WEIGHTS = ["note", "mora", "episema", "virgula", "quarter", "half", "full", "double", "mediant", "flex"];
export const DEFAULT_WEIGHTS = Object.freeze({
  note: 1, mora: 2, episema: 1.5, virgula: 0.5, quarter: 0.5, half: 1, full: 2, double: 3, mediant: 2, flex: 1,
});
export function summarize(gabc) {
  return guarded((w) => {
    putInput(String(gabc));
    w.neuma_summarize();
    return JSON.parse(takeOutput());
  });
}
export function psalm(text, tone, psalmOptions) {
  const o = options(psalmOptions, PSALM_DEFAULTS, "psalm");
  return guarded((w) => {
    const run = need(w, "neuma_psalm", "psalm tones");
    putInput(String(tone) + "\0" + String(text));
    run(isBlock(tone), psalmFlags(o), o.autoPoint ? 1 : 0);
    return engineResult(JSON.parse(takeOutput()));
  });
}
export function point(text, tone) {
  return guarded((w) => {
    const run = need(w, "neuma_point", "automatic pointing");
    putInput(String(tone) + "\0" + String(text));
    run(isBlock(tone));
    return engineResult(JSON.parse(takeOutput()));
  });
}
export function psalmDisplay(text, tone, psalmOptions) {
  const o = options(psalmOptions, PSALM_DEFAULTS, "psalmDisplay");
  return guarded((w) => {
    const run = need(w, "neuma_psalm_display", "psalm tones");
    putInput(String(tone) + "\0" + String(text));
    run(isBlock(tone), psalmFlags(o), o.autoPoint ? 1 : 0);
    return engineResult(JSON.parse(takeOutput()));
  });
}
const isBlock = (tone) => (String(tone).includes(":") ? 1 : 0);
const PSALM_DEFAULTS = { intone: "first", autoPoint: true, accents: "all" };
const INTONE = ["first", "every", "never"];
const ACCENTS = ["all", "none", "outsideFlex"];
const psalmFlags = ({ intone, accents }) => oneOf("intone", intone, INTONE) | (oneOf("accents", accents, ACCENTS) << 2);
export function toneLabel(tone) {
  return guarded((w) => {
    const run = need(w, "neuma_tone_label", "psalm tones");
    putInput(String(tone));
    run(isBlock(tone));
    return engineResult(JSON.parse(takeOutput())).label;
  });
}
export function toneNames() {
  return guarded((w) => {
    need(w, "neuma_tone_names", "psalm tones")();
    return takeOutput().split("\n");
  });
}
export function noteAtTime(timeline, t) {
  const notes = timeline.notes;
  let lo = 0;
  let hi = notes.length;
  while (lo < hi) {
    const mid = (lo + hi) >>> 1;
    if (notes[mid].start <= t) lo = mid + 1;
    else hi = mid;
  }
  const note = lo === 0 ? null : notes[lo - 1];
  return note && t < note.start + note.duration ? note : null;
}
const CHANT_DEFAULTS = {
  initial: undefined,
  annotation: true,
  modeCase: "lower",
  lyricSize: 2.45,
  font: "google",
  everyHyphen: false,
  initialScale: 1,
  initialMargin: 1.39,
  shortLastStaff: false,
  phraseLines: false,
  lyricDrop: 3.3,
};
const FONTS = ["google", "eb-garamond-12", "custom"];
function chantArgs(given, what) {
  const { initial, annotation, modeCase, lyricSize, font, everyHyphen, initialScale, initialMargin, shortLastStaff, phraseLines, lyricDrop } =
    options(given, CHANT_DEFAULTS, what);
  return [
    Math.min(Math.max(Math.trunc(Number(initial)) || 0, 0), 255),
    annotation ? 1 : 0,
    lyricSize,
    oneOf("font", font, FONTS),
    (initial === undefined ? 16 : 0) | (everyHyphen ? 1 : 0) | (shortLastStaff ? 2 : 0) | (phraseLines ? 4 : 0) | (oneOf("modeCase", modeCase, ["lower", "upper"]) << 3),
    Number(initialScale),
    Number(initialMargin),
    Number(lyricDrop),
  ];
}
let versions = 0;
function diagnosticsAndPsalm(out) {
  const nul = out.indexOf("\0");
  return nul < 0 ? [JSON.parse(out), undefined] : [JSON.parse(out.slice(0, nul)), JSON.parse(out.slice(nul + 1))];
}
let layOut;
let relayOut;
let versionOf;
const VIEW_DEFAULTS = { scale: 6, lastLine: "ragged", maxLines: 0, prefix: "", svg: "whole", ids: true, style: true, decorative: false, crispStaff: false };
function viewArgs({ scale, lastLine, maxLines, prefix, svg, ids, style, decorative, crispStaff }) {
  const lines = oneOf("svg", svg, ["whole", "lines"]) === 1;
  return {
    scale: Number(scale),
    last: oneOf("lastLine", lastLine, ["ragged", "justified"]),
    maxLines: maxLines >>> 0,
    prefix: String(prefix),
    lines,
    flags: (lines ? 2 | 8 : 0) | (ids ? 0 : 4) | (style ? 0 : 32) | (decorative ? 64 : 0) | (crispStaff ? 128 : 0),
  };
}
function weightArgs(weights) {
  const given = options(weights, Object.fromEntries(WEIGHTS.map((k) => [k, undefined])), "weights");
  return WEIGHTS.map((k) => (typeof given[k] === "number" ? given[k] : NaN));
}
const unheld = typeof FinalizationRegistry === "function"
  ? new FinalizationRegistry(({ handle, gen, free }) => {
    if (gen === generation && wasm) wasm[free](handle);
  })
  : null;
export class Chant {
  #handle;
  #generation;
  #diagnostics;
  #summary;
  #psalm;
  #state;
  constructor(gabc, options) {
    if (gabc === PSALM) return;
    this.#engrave({ source: String(gabc), args: chantArgs(options, "Chant"), psalm: null });
  }
  static fromPsalm(text, tone, psalmOptions) {
    const { intone, autoPoint, accents, ...rest } = options(psalmOptions, { ...PSALM_DEFAULTS, ...CHANT_DEFAULTS }, "Chant.fromPsalm");
    const psalm = {
      tone: String(tone),
      custom: isBlock(tone),
      psalmFlags: psalmFlags({ intone, accents }),
      autoPoint: autoPoint ? 1 : 0,
    };
    const chant = new Chant(PSALM);
    chant.#engrave({ source: String(text), args: chantArgs(rest, "Chant.fromPsalm"), psalm });
    return chant;
  }
  static fromTone(tone, options) {
    chantArgs(options, "Chant.fromTone");
    const gabc = guarded((w) => {
      const run = need(w, "neuma_tone_gabc", "psalm tones");
      putInput(String(tone));
      run(isBlock(tone));
      return takeOutput();
    });
    if (gabc.startsWith("{")) engineResult(JSON.parse(gabc));
    return new Chant(gabc, options);
  }
  #engrave(recipe) {
    const { source, args, psalm } = recipe;
    const handle = guarded((w) => {
      const make = psalm ? need(w, "chant_from_psalm", "psalm tones") : w.chant_new;
      putInput(psalm ? psalm.tone + "\0" + source : source);
      return psalm ? make(psalm.custom, psalm.psalmFlags, psalm.autoPoint, ...args) : make(...args);
    });
    const out = takeOutput();
    if (handle < 0) engineResult(JSON.parse(out));
    this.#handle = handle;
    this.#generation = generation;
    unheld?.register(this, { handle, gen: generation, free: "chant_free" }, this);
    if (this.#state) return;
    [this.#diagnostics, this.#psalm] = diagnosticsAndPsalm(out);
    this.#state = { version: ++versions, recipe };
  }
  #live() {
    if (this.#handle === undefined || this.#generation !== generation) this.#engrave(this.#state.recipe);
    return this.#handle;
  }
  get diagnostics() {
    return this.#diagnostics;
  }
  get psalm() {
    return this.#psalm;
  }
  get version() {
    return this.#state.version;
  }
  get source() {
    return this.#state.recipe.source;
  }
  #changed(status, recipe) {
    if (status !== 2) return false;
    [this.#diagnostics, this.#psalm] = diagnosticsAndPsalm(takeOutput());
    this.#summary = undefined;
    this.#state = { version: ++versions, recipe };
    return true;
  }
  update(src) {
    const handle = this.#live();
    const source = String(src);
    const status = guarded((w) => {
      putInput(source);
      return w.chant_update(handle);
    });
    return this.#changed(status, { ...this.#state.recipe, source });
  }
  setOptions(options) {
    const args = chantArgs(options, "setOptions");
    const handle = this.#live();
    const status = guarded((w) => w.chant_set_options(handle, ...args));
    return this.#changed(status, { ...this.#state.recipe, args });
  }
  get summary() {
    if (this.#summary === undefined) {
      const handle = this.#live();
      this.#summary = guarded((w) => {
        w.chant_summary(handle);
        return JSON.parse(takeOutput());
      });
    }
    return this.#summary;
  }
  view(viewOptions) {
    return new View(VIEW, this, viewArgs(options(viewOptions, VIEW_DEFAULTS, "view")));
  }
  layout(width, layoutOptions) {
    const { weights, ...rest } = options(layoutOptions, { ...VIEW_DEFAULTS, weights: undefined }, "layout");
    return this.#make(Number(width), viewArgs(rest), weightArgs(weights), undefined);
  }
  #make(width, view, weights, previous) {
    const handle = this.#live();
    const before = previous ? pageHandle(previous) : undefined;
    const at = [width, view.scale, view.last, view.maxLines];
    const made = guarded((w) => {
      putInput(view.prefix);
      return w.chant_layout(handle, ...at, view.flags, before ?? -1);
    });
    const out = takeOutput();
    const nul = out.indexOf("\0");
    const page = new Page(PAGE, this, this.#state, at, weights, made, JSON.parse(out.slice(0, nul)));
    if (view.lines) {
      const [head, defs, rest, ...tail] = out.slice(nul + 1).split("\0");
      const lines = [];
      for (let i = 0; i + 1 < tail.length; i += 2) {
        const s = tail[i + 1];
        lines.push({ top: Number(tail[i]), svg: s.charCodeAt(0) === 1 ? linesOf.get(previous)[Number(s.slice(1))] : s });
      }
      page.svgParts = { head, defs, rest, lines };
      linesOf.set(page, lines.map((l) => l.svg));
    } else {
      page.svg = out.slice(nul + 1);
    }
    return page;
  }
  #relayOut(state, at) {
    if (state === this.#state && this.#handle !== undefined && this.#generation === generation) {
      const handle = this.#handle;
      const made = guarded((w) => {
        putInput("");
        return w.chant_layout(handle, ...at, 16, -1);
      });
      if (made >= 0) return made;
    }
    const { source, args, psalm } = state.recipe;
    return guarded((w) => {
      putInput(psalm ? psalm.tone + "\0" + source : source);
      const made = w.page_rebuild(psalm ? 1 : 0, psalm?.custom ?? 0, psalm?.psalmFlags ?? 0, psalm?.autoPoint ?? 0, ...args, ...at);
      if (made < 0) throw fail(Error, "tone", "a psalm page's tone could not be read again");
      return made;
    });
  }
  static {
    layOut = (chant, width, view, weights, previous) => chant.#make(width, view, weights, previous);
    relayOut = (chant, state, at) => chant.#relayOut(state, at);
    versionOf = (chant) => chant.#state.version;
  }
  free() {
    if (this.#handle === undefined) return;
    unheld?.unregister(this);
    if (this.#generation === generation && wasm) wasm.chant_free(this.#handle);
    this.#handle = undefined;
  }
}
const PSALM = Symbol("psalm");
const PAGE = Symbol("page");
const VIEW = Symbol("view");
const linesOf = new WeakMap();
export class View {
  #chant;
  #args;
  #current = null;
  #previous = null;
  constructor(token, chant, args) {
    if (token !== VIEW) throw fail(TypeError, "no-constructor", "views come from Chant.view");
    this.#chant = chant;
    this.#args = args;
  }
  get page() {
    return this.#current;
  }
  layout(width, layoutOptions) {
    const at = Number(width);
    const values = weightArgs(options(layoutOptions, { weights: undefined }, "view.layout").weights);
    const same = (p) => p && !p.stale && pageAsked(p) === at && sameWeights(pageWeights(p), values);
    if (same(this.#current)) return this.#current;
    if (same(this.#previous)) {
      [this.#current, this.#previous] = [this.#previous, this.#current];
      return this.#current;
    }
    const page = layOut(this.#chant, at, this.#args, values, this.#args.lines ? this.#current : undefined);
    this.#previous = this.#current;
    this.#current = page;
    return page;
  }
  free() {
    this.#current?.free();
    this.#previous?.free();
  }
}
const sameWeights = (a, b) => a.every((v, i) => Object.is(v, b[i]));
let pageHandle;
let pageAsked;
let pageWeights;
export class Page {
  #chant;
  #state;
  #at;
  #weights;
  #handle;
  #generation;
  #timeline;
  static {
    pageHandle = (page) => (page.#generation === generation && wasm ? page.#handle : undefined);
    pageAsked = (page) => page.#at[0];
    pageWeights = (page) => page.#weights;
  }
  constructor(token, chant, state, at, weights, handle, size) {
    if (token !== PAGE) throw fail(TypeError, "no-constructor", "pages come from Chant.layout or View.layout");
    this.#chant = chant;
    this.#state = state;
    this.#at = at;
    this.#weights = weights;
    this.width = size.width;
    this.height = size.height;
    this.firstStaffTop = size.firstStaffTop;
    this.#hold(handle);
  }
  #hold(handle) {
    this.#handle = handle;
    this.#generation = generation;
    unheld?.register(this, { handle, gen: generation, free: "page_free" }, this);
  }
  #ask(f, unknown) {
    const handle = pageHandle(this);
    const out = handle === undefined ? unknown : guarded((w) => f(w, handle));
    if (out !== unknown) return out;
    unheld?.unregister(this);
    this.#hold(relayOut(this.#chant, this.#state, this.#at));
    const again = this.#handle;
    return guarded((w) => f(w, again));
  }
  get version() {
    return this.#state.version;
  }
  get stale() {
    return this.#state.version !== versionOf(this.#chant);
  }
  get source() {
    return this.#state.recipe.source;
  }
  timeline() {
    if (this.#timeline === undefined) {
      this.#ask((w, h) => w.page_timeline(h, ...this.#weights), 0);
      this.#timeline = JSON.parse(takeOutput());
    }
    return this.#timeline;
  }
  noteAt(x, y) {
    const id = this.#ask((w, h) => w.page_note_at(h, x, y), -2);
    return id < 0 ? null : id;
  }
  sourceAt(x, y) {
    this.#ask((w, h) => w.page_source_at(h, x, y), 0);
    return JSON.parse(takeOutput());
  }
  elementsAt(caret, elementsOptions) {
    const utf16 = 1 - oneOf("unit", options(elementsOptions, { unit: "utf16" }, "elementsAt").unit, ["utf16", "utf8"]);
    const at = Math.min(Math.max(Math.trunc(Number(caret)) || 0, 0), 0xffffffff);
    this.#ask((w, h) => w.page_elements_at(h, at, utf16), 0);
    return JSON.parse(takeOutput());
  }
  free() {
    const handle = pageHandle(this);
    unheld?.unregister(this);
    if (handle !== undefined) wasm.page_free(handle);
    this.#handle = undefined;
  }
}
if (typeof Symbol.dispose === "symbol") {
  for (const Class of [Chant, View, Page]) {
    Class.prototype[Symbol.dispose] = function () {
      this.free();
    };
  }
}
const DEFAULT_LAYOUT_BUDGET = Object.freeze({ current: 64, stale: 2 });
let layoutBudget = DEFAULT_LAYOUT_BUDGET;
const MAX_LAYOUT_BUDGET = 0xffffffff;
function poolBudget(name, value) {
  if (typeof value !== "number" || !(value >= 1)) {
    throw invalid(`setLayoutBudget's ${name} must be a number at least 1 (or undefined or null for the default, ${DEFAULT_LAYOUT_BUDGET[name]}); got ${String(value)}`);
  }
  return Math.min(MAX_LAYOUT_BUDGET, Math.floor(value));
}
export function setLayoutBudget(budget) {
  const given = typeof budget === "number" ? { current: budget } : budget;
  const { current, stale } = options(given, DEFAULT_LAYOUT_BUDGET, "setLayoutBudget");
  layoutBudget = Object.freeze({ current: poolBudget("current", current), stale: poolBudget("stale", stale) });
  if (wasm) wasm.neuma_set_layout_budget(layoutBudget.current, layoutBudget.stale);
}
let lyricMetrics = null;
function sendMetrics(bytes) {
  const w = wasm;
  const ptr = w.neuma_input(bytes.length) >>> 0;
  new Uint8Array(w.memory.buffer, ptr, bytes.length).set(bytes);
  if (w.neuma_set_metrics() !== 0) throw fail(Error, "metrics", takeOutput());
}
export function setLyricMetrics(bytes) {
  const copy = ArrayBuffer.isView(bytes)
    ? new Uint8Array(bytes.buffer, bytes.byteOffset, bytes.byteLength).slice()
    : new Uint8Array(bytes).slice();
  if (wasm) guarded(() => sendMetrics(copy));
  lyricMetrics = copy;
}
export function engineStats() {
  const w = ready();
  return { memory: w.memory.buffer.byteLength, layouts: w.neuma_layouts(0) >>> 0, staleLayouts: w.neuma_layouts(1) >>> 0, budget: layoutBudget };
}
