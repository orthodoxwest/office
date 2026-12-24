import { expect } from "@playwright/test";

export const testDate = "2026-03-15";

export function violationFingerprints(results) {
  return results.violations
    .flatMap((violation) =>
      violation.nodes.map((node) => ({
        rule: violation.id,
        target: node.target.join(" "),
      })),
    )
    .sort((a, b) => `${a.rule}:${a.target}`.localeCompare(`${b.rule}:${b.target}`));
}

export async function openDatedPage(page, path, theme = "light") {
  await page.addInitScript((storedTheme) => {
    localStorage.setItem("office-theme", storedTheme);
  }, theme);
  await page.goto(path);
  await page.evaluate(() => document.fonts.ready);
}

// Lets the page draw `n` frames. For a "nothing happened" check on work the
// page itself schedules by frames (a ResizeObserver's answer, then a frame's
// task): the frames, not a span of the runner's time, are what it waits on.
export async function frames(page, n = 3) {
  await page.evaluate((count) => new Promise((resolve) => {
    const step = () => (--count > 0 ? requestAnimationFrame(step) : resolve());
    requestAnimationFrame(step);
  }), n);
}

// Lays out the openings as a browser without initial-letter does (WebKit,
// Firefox): the stylesheet's own fallback block, applied unconditionally,
// with initial-letter turned off. Remove the returned tag to restore.
export async function fallbackInitials(page) {
  const css = await page.evaluate(async () => (await fetch(document.querySelector('link[rel="stylesheet"][href*="style.css"]').href)).text());
  const start = css.indexOf("@supports (not (initial-letter: 2))");
  expect(start, "the stylesheet keeps a fallback for initial-letter").toBeGreaterThan(-1);
  const open = css.indexOf("{", start);
  let depth = 0;
  let end = open;
  for (; end < css.length; end++) {
    if (css[end] === "{") depth++;
    if (css[end] === "}" && --depth === 0) break;
  }
  return page.addStyleTag({ content: `*::first-letter { initial-letter: normal !important; }\n${css.slice(open + 1, end)}` });
}

// Phones reach Appearance and Text size from the foot of the site menu; wide
// screens from the header's Settings. Open whichever is showing, choose, and
// close it again so later measurements see the page. A `group` (the buttons' class)
// tells apart the settings that share a name, such as the Martyrology's and Chant's On.
export async function choosePreference(page, name, group) {
  const wide = await page.locator(".site-settings > summary").isVisible();
  const disclosure = page.locator(wide ? ".site-settings" : ".site-menu");
  const summary = disclosure.locator(":scope > summary");
  await summary.click();
  const prefs = page.locator(wide ? ".settings-prefs" : ".menu-prefs");
  const button = prefs.getByRole("button", { name, exact: true });
  await (group ? button.and(page.locator(group)) : button).click();
  await summary.click();
  await expect(disclosure).not.toHaveAttribute("open", "");
}

// The raised initial increases the line box without adding a line of text.
function textLinesIn(el) {
  const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
  const tops = [];
  let node;
  while ((node = walker.nextNode())) {
    // A posture cue's smaller type shares the line but not its glyph tops.
    if (node === el.firstChild || node.parentElement.closest(".mediant, .posture") || !node.textContent.trim()) continue;
    const range = document.createRange();
    range.setStart(node, node.textContent.search(/\S/));
    range.setEnd(node, node.textContent.trimEnd().length);
    for (const rect of range.getClientRects()) if (rect.width) tops.push(rect.top);
  }
  return 1 + (Math.max(...tops) - Math.min(...tops)) / parseFloat(getComputedStyle(el).lineHeight);
}

// The left edge of each row of text in `el`, top to bottom, leaving out the
// opening letter: a dropped initial's rows, then its turnovers.
export function rowStartsIn(el) {
  const leading = parseFloat(getComputedStyle(el).lineHeight);
  const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
  const rows = [];
  let node;
  let first = el.textContent.search(/\S/) >= 0;
  while ((node = walker.nextNode())) {
    if (node.parentElement.closest(".mediant, .posture")) continue;
    for (let i = 0; i < node.length; i++) {
      if (/\s/.test(node.textContent[i])) continue;
      if (first) { first = false; continue; } // The initial has its own box.
      const range = document.createRange();
      range.setStart(node, i);
      range.setEnd(node, i + 1);
      const rect = range.getBoundingClientRect();
      if (!rect.width) continue;
      const row = rows.find((r) => Math.abs(r.top - rect.top) < leading / 2);
      if (row) row.left = Math.min(row.left, rect.left);
      else rows.push({ top: rect.top, left: rect.left });
    }
  }
  return rows.sort((a, b) => a.top - b.top).map((r) => r.left);
}

export async function openingTextLines(opening) {
  return opening.evaluate(textLinesIn);
}

// Every match in one round trip: an element-by-element loop over a whole
// alphabet of specimens costs hundreds of protocol calls per layout.
export async function openingsTextLines(page, selector) {
  return page.evaluate(`[...document.querySelectorAll(${JSON.stringify(selector)})].map(${textLinesIn})`);
}

// Contour-fitting deliberately puts text inside the initial's rectangular
// advance box. Compare the two painted layers instead of treating that box
// as ink. Decode screenshots in the browser using public canvas APIs.
export async function expectInitialInkClear(page, specimen, capSelector, label, baselineWord = null) {
  await specimen.evaluate(el => el.setAttribute("data-ink-specimen", ""));
  const root = "[data-ink-specimen]";
  // Only the specimen, padded for an initial that overhangs its box, is read:
  // decoding a whole long page costs seconds per layer.
  const clip = await specimen.evaluate(el => {
    const pad = 64;
    const box = el.getBoundingClientRect();
    const doc = document.documentElement;
    const x = Math.max(0, Math.floor(box.left + scrollX - pad));
    const y = Math.max(0, Math.floor(box.top + scrollY - pad));
    return {
      x, y,
      width: Math.min(doc.scrollWidth, Math.ceil(box.right + scrollX + pad)) - x,
      height: Math.min(doc.scrollHeight, Math.ceil(box.bottom + scrollY + pad)) - y,
    };
  });
  const layers = [];
  try {
    for (const cap of [true, false]) {
      const style = await page.addStyleTag({ content: `
        body, body * { color: transparent !important; }
        body ::first-letter { background: none !important; color: transparent !important; }
        ${root}, ${root} * { color: ${cap || baselineWord ? "transparent" : "#0000ff"} !important; }
        ${!cap && baselineWord ? `${root} ${baselineWord} { color: #0000ff !important; }` : ""}
        ${root} ${capSelector}::first-letter { background: none !important; color: ${cap ? "#ff0000" : "transparent"} !important; }
        header, nav, .hour-progress { visibility: hidden !important; }
      ` });
      try {
        // Whole-page coordinates remain stable when a specimen exceeds the
        // mobile visual viewport; an element screenshot can scroll it.
        layers.push((await page.screenshot({ fullPage: true, clip, animations: "disabled" })).toString("base64"));
      } finally {
        await style.evaluate(el => el.remove());
      }
    }
    const result = await page.evaluate(async encoded => {
      const decode = async data => {
        const img = new Image();
        img.src = "data:image/png;base64," + data;
        await img.decode();
        const canvas = document.createElement("canvas");
        canvas.width = img.width;
        canvas.height = img.height;
        const context = canvas.getContext("2d");
        context.drawImage(img, 0, 0);
        return context.getImageData(0, 0, img.width, img.height);
      };
      const [cap, text] = await Promise.all(encoded.map(decode));
      if (cap.width !== text.width || cap.height !== text.height) return { changed: true };
      const red = (x, y) => {
        if (x < 0 || y < 0 || x >= cap.width || y >= cap.height) return false;
        const i = (y * cap.width + x) * 4;
        return cap.data[i] > 170 && cap.data[i + 1] < 100 && cap.data[i + 2] < 100;
      };
      let contacts = 0, capPixels = 0, textPixels = 0, capBottom = 0, textBottom = 0;
      for (let y = 0; y < text.height; y++) {
        for (let x = 0; x < text.width; x++) {
          const i = (y * text.width + x) * 4;
          if (red(x, y)) { capPixels++; capBottom = y; }
          if (text.data[i] < 100 && text.data[i + 1] < 100 && text.data[i + 2] > 170) {
            textPixels++;
            textBottom = y;
            if (red(x, y) || red(x - 1, y) || red(x + 1, y) || red(x, y - 1) || red(x, y + 1)) contacts++;
          }
        }
      }
      return { contacts, capPixels, textPixels, capBottom, textBottom };
    }, layers);
    expect(result.changed, label).toBeUndefined();
    expect(result.capPixels, label).toBeGreaterThan(50);
    expect(result.textPixels, label).toBeGreaterThan(50);
    expect(result.contacts, label).toBe(0);
    if (baselineWord) expect(Math.abs(result.capBottom - result.textBottom), `${label} ink baseline`).toBeLessThanOrEqual(2);
  } finally {
    await specimen.evaluate(el => el.removeAttribute("data-ink-specimen"));
  }
}

// Today as the device keeps it, in the suite's zone, after the same visit
// home (which registers the service worker). A service worker reads the
// device's clock, which neither page.clock nor the server's fixed clock
// reaches: the offline tests' "today" is this one.
export async function deviceTodaySlug(page) {
  await page.goto("/");
  await page.reload();
  return page.evaluate(() => new Date().toLocaleDateString("en-CA", { timeZone: "America/New_York" }));
}

// The server renders an undated home request for its own current local day.
// Read that rendered value before installing a browser clock, so tests of a
// foreground page crossing midnight do not assume a particular CI date.
//
// The first load of any fresh context has no tz cookie yet — app.js sets
// one from the browser's own timezone, but only after that first response
// already rendered using the server's time.Local fallback (the CI
// container's clock, not the browser's configured America/New_York).
// Reload once that cookie is in place so the slug we read — and that every
// later request in the test will also see — is computed in the one
// timezone the whole test actually runs in, rather than racing the
// container's clock across the day boundary for several hours a day.
//
// The server's today (its clock is fixed: tests/now.js). A page that then
// asks the browser's clock too wants page.clock pinned to SERVER_NOW.
export async function serverTodaySlug(page) {
  await page.goto("/");
  await page.reload();
  const slug = await page.locator(".home-prayer-card").getAttribute("data-date-slug");
  expect(slug).toMatch(/^\d{4}-\d{2}-\d{2}$/);
  return slug;
}

// The reader moves down the page. The prayed mark reads only what is on
// screen, so a script scroll stands for a wheel or a swipe in every engine
// (mobile WebKit in Playwright has no mouse.wheel).
export async function scrollHourBy(page, dy) {
  await page.evaluate(top => scrollBy({ top, behavior: "instant" }), dy);
}

// Collects the page's usage beacons into `bodies` and answers each with `status()`, keeping them
// off the real usage store. It replaces the page's fetch for /api/usage rather than routing the
// request: while Playwright intercepts a WebKit page's network (page.route, or setOffline), a
// request it lets through just as the page navigates can fail that navigation with "WebKit
// encountered an internal error" (#924), and a route intercepts every request, not only its own.
export async function captureUsage(page, bodies, status = () => 204) {
  await page.exposeFunction("officeTestUsage", (body) => {
    bodies.push(body);
    return status();
  });
  await page.addInitScript(() => {
    const send = window.fetch;
    window.fetch = function (input, init) {
      const url = new URL(typeof input === "string" ? input : input.url, location.href);
      if (url.pathname !== "/api/usage") return send.apply(this, arguments);
      return window.officeTestUsage(String((init && init.body) || ""))
        .then((code) => new Response(null, { status: code }));
    };
  });
}

// Waits until every beacon the page has asked for so far has been captured, so that a test can
// say none was sent: beacons go one at a time through app.js's queue, and a marker sent last
// arrives after them all. It is taken out of `bodies` again.
export async function usageSettled(page, bodies) {
  await page.evaluate(() => window.usagePost("marker"));
  expect(bodies.pop()).toBe("marker");
}

export async function choosePrayerForm(page, value) {
  const selector = page.locator('.leader-selector');
  if ((await selector.getAttribute('open')) === null) await selector.locator('summary').click();
  await selector.locator(`input[value="${value}"]`).check();
  await expect(page.locator('html')).toHaveAttribute('data-leader', value);
}
