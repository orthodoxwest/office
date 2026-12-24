import zlib from "node:zlib";
import { expect } from "@playwright/test";
import { openDatedPage, testDate } from "./helpers.js";

// Elapsed milliseconds at ordinary speed, including the final star.
export const DURATION = { dawn: 16_000, dusk: 18_000 };

// Drive only the crown's next frame. The browser keeps its own clock for
// layout, painting, input and any unrelated animation. A large seek models
// a missed frame: the entire scene must catch up on that single callback.
// `theme` is the stored choice the page opens with: by default the look the
// play turns from.
export async function holdCrown(page, dir, { date = testDate, from, beforeTap, waitForCloud = true, theme } = {}) {
  const params = new URLSearchParams({ date });
  if (from) params.set("from", from);
  await openDatedPage(page, `/?${params}`, theme ?? (dir === "dusk" ? "light" : "dark"));
  await page.waitForFunction(() => !document.documentElement.matches(".wall-first, .wall-coat"));
  const tap = page.locator(".home-crown-tap");
  await expect(tap).toBeVisible();
  await expect(page.locator(".home-vault-stars path").first()).toBeAttached();

  await beforeTap?.();
  const clock = await page.evaluateHandle(() => {
    const request = window.requestAnimationFrame.bind(window);
    const cancel = window.cancelAnimationFrame.bind(window);
    const start = Math.floor(performance.now());
    let pending;
    let id = 0;
    window.requestAnimationFrame = (callback) => {
      if (callback.name !== "paintTwilight") return request(callback);
      if (pending) throw new Error("The crown scheduled two frames at once");
      pending = callback;
      return --id;
    };
    window.cancelAnimationFrame = (handle) => {
      if (pending && handle === id) pending = null;
      else cancel(handle);
    };
    return (ms) => {
      if (!pending) throw new Error(`No crown frame scheduled at ${ms} ms`);
      const paint = pending;
      pending = null;
      paint(start + ms);
      return new Promise((resolve) => request(() => request(resolve)));
    };
  });
  const seek = (ms) => clock.evaluate((paint, time) => paint(time), ms);
  await tap.click();
  await seek(0);
  // The live sky starts immediately. Let its cloud texture finish before
  // skipping the clear opening seconds in a single frame.
  if (waitForCloud) await expect(page.locator("img.crown-cloud")).toBeAttached();
  await expect(page.locator(`html.crown-on.crown-${dir} .home-hero.crown-on.crown-${dir}`)).toBeVisible();
  return seek;
}

// A PNG's pixels (8-bit RGB or RGBA, not interlaced: what a screenshot is).
export function pixels(png) {
  const width = png.readUInt32BE(16), height = png.readUInt32BE(20), kind = png[25];
  const n = kind === 6 ? 4 : 3;
  if (png[24] !== 8 || (kind !== 2 && kind !== 6) || png[28] !== 0) throw new Error("not a plain 8-bit PNG");
  const chunks = [];
  for (let at = 8; at < png.length; ) {
    const len = png.readUInt32BE(at), type = png.toString("latin1", at + 4, at + 8);
    if (type === "IDAT") chunks.push(png.subarray(at + 8, at + 8 + len));
    at += 12 + len;
  }
  const raw = zlib.inflateSync(Buffer.concat(chunks)), stride = width * n;
  const out = Buffer.alloc(stride * height);
  for (let y = 0; y < height; y += 1) {
    const filter = raw[y * (stride + 1)], from = y * (stride + 1) + 1, to = y * stride;
    for (let i = 0; i < stride; i += 1) {
      const a = i >= n ? out[to + i - n] : 0, b = y ? out[to + i - stride] : 0, c = y && i >= n ? out[to + i - stride - n] : 0;
      let v = raw[from + i];
      if (filter === 1) v += a;
      else if (filter === 2) v += b;
      else if (filter === 3) v += (a + b) >> 1;
      else if (filter === 4) {
        const p = a + b - c, pa = Math.abs(p - a), pb = Math.abs(p - b), pc = Math.abs(p - c);
        v += pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
      }
      out[to + i] = v & 255;
    }
  }
  return { width, height, n, data: out };
}

// The luminances (0-255) of a box of the picture, sorted. Boxes are in CSS
// px; the picture may be finer.
export function lumas(img, box, scale = 1) {
  const out = [];
  const x0 = Math.max(0, Math.round(box.x * scale)), x1 = Math.min(img.width, Math.round((box.x + box.width) * scale));
  const y0 = Math.max(0, Math.round(box.y * scale)), y1 = Math.min(img.height, Math.round((box.y + box.height) * scale));
  for (let y = y0; y < y1; y += 1) {
    for (let x = x0; x < x1; x += 1) {
      const i = (y * img.width + x) * img.n;
      out.push(0.2126 * img.data[i] + 0.7152 * img.data[i + 1] + 0.0722 * img.data[i + 2]);
    }
  }
  return out.sort((a, b) => a - b);
}
export const mean = (v) => v.reduce((a, b) => a + b, 0) / v.length;
export const centile = (v, p) => v[Math.min(v.length - 1, Math.floor(p * v.length))];
// WCAG contrast of two luminances given 0-255.
export function contrast(a, b) {
  const rel = (v) => (v / 255 <= 0.03928 ? v / 255 / 12.92 : ((v / 255 + 0.055) / 1.055) ** 2.4);
  const hi = Math.max(a, b), lo = Math.min(a, b);
  return (rel(hi) + 0.05) / (rel(lo) + 0.05);
}
