import { expect, test } from "@playwright/test";
import { openDatedPage, choosePreference, frames as drawFrames, scrollHourBy } from "../helpers.js";

test("Clear returns to an empty search field without submitting the old query", { tag: "@webkit" }, async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 640 });
  await page.addInitScript(() => localStorage.setItem("office-text-size", "large"));
  await page.goto("/calendar/2026/03");
  const field = page.getByRole("searchbox");
  const clear = page.getByRole("button", { name: "Clear the search" });
  await expect(clear).toBeHidden();
  await field.fill("Raphael");
  await clear.click();
  await expect(field).toBeFocused();
  await expect(field).toHaveValue("");
  await field.fill("Mary");
  await field.press("Enter");
  await expect(page).toHaveURL(/\/calendar\/find\?q=Mary$/);
  await expect(field).toHaveValue("Mary");
  await page.evaluate(() => document.fonts.ready);
  const row = page.locator(".find-year:has(.is-kept)").first();
  await expect(row).toBeVisible();
  const date = await row.locator(".find-year-date").boundingBox();
  const status = await row.locator(".find-year-status").boundingBox();
  expect(status.x).toBeGreaterThan(date.x);
  expect(status.y).toBeLessThan(date.y + date.height);
  expect((await row.boundingBox()).height).toBeGreaterThanOrEqual(44);
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320);
  await clear.focus();
  await page.keyboard.press("Enter");
  await expect(field).toHaveValue("");
  await expect(field).toBeFocused();
  await expect(clear).toBeHidden();
});

// Find's rank letters name the rank in the ordo marks' note, as the ordo's do,
// rather than leaving it to a mouse's tooltip.
test("a found feast's rank names itself in a note when tapped", async ({ page }) => {
  await page.goto("/calendar/find?q=raphael");
  const rank = page.locator(".find-rank").first();
  const note = page.locator("#gloss-note");
  await expect(rank).toHaveAttribute("role", "button");
  await expect(rank).not.toHaveAttribute("title", /./);
  await rank.click();
  await expect(rank).toHaveAttribute("aria-expanded", "true");
  await expect(note).not.toHaveText("");
  await expect(page).toHaveURL(/\/calendar\/find\?q=raphael$/);
  await page.keyboard.press("Escape");
  await expect(note).toHaveClass(/closed/);
});

test("a feast's page leads back to the search that found it", async ({ page }) => {
  await page.goto("/calendar/find?q=raphael");
  await page.locator(".find-name").first().click();
  await expect(page).toHaveURL(/\/feast\//);
  await expect(page.locator(".find-back")).toHaveAttribute("href", "/calendar/find?q=raphael");
  await page.locator(".find-back").click();
  await expect(page).toHaveURL(/\/calendar\/find\?q=raphael$/);

  // Reached otherwise, it leads to the empty search.
  await page.goto("/feast/st-raphael-of-brooklyn");
  await expect(page.locator(".find-back")).toHaveAttribute("href", "/calendar/find");
});

test("a feast's page leads back to the day or the ordo it was opened from", async ({ page }) => {
  await openDatedPage(page, "/?date=2026-02-27");
  await page.locator(".home .feast-link").first().click();
  await expect(page).toHaveURL(/\/feast\/st-raphael-of-brooklyn\?from=2026-02-27$/);
  await expect(page.locator(".find-back")).toHaveText(/February 27$/);
  await page.locator(".find-back").click();
  await expect(page).toHaveURL(/\/\?date=2026-02-27$/);

  await page.goto("/feast/st-raphael-of-brooklyn?from=ordo-2026-02-27");
  await expect(page.locator(".find-back")).toHaveText(/Ordo, February 2026$/);
  await expect(page.locator(".find-back")).toHaveAttribute("href", "/calendar/2026/02#d-2026-02-27");
});

test("a feast's head is home's day block turned about, ruled with home's pen", async ({ page }) => {
  await page.goto("/feast/annunciation");
  const head = page.locator(".feast-head");
  await expect(head).toHaveClass(/is-first/);
  // The date is the titulus over the name, read after it.
  const box = (sel) => page.locator(sel).first().evaluate((n) => n.getBoundingClientRect().top);
  expect(await box(".feast-titulus")).toBeLessThan(await box(".feast-head h1"));
  await expect(page.locator(".feast-titulus")).toHaveText("March 25");
  // Each painted line is a pen stroke once script has run; the CSS borders stand down.
  for (const host of [".feast-head", ".feast-standing", ".feast-texts > h2", ".feast-years .find-years"]) {
    await expect(page.locator(host).first()).toHaveClass(/is-ruled/);
  }
  expect(await page.locator(".feast-years .find-years > svg.feast-rules path").count()).toBe(9);
  // A greater double carries the cross in the lining; a monastic observance's head is bare.
  await page.goto("/feast/st-raphael-of-brooklyn");
  await expect(page.locator(".feast-head")).toHaveClass(/is-feast/);
  await page.goto("/feast/solemnity-st-benedict");
  await expect(page.locator(".feast-head")).toHaveClass(/is-plain/);
  await expect(page.locator(".feast-head > svg.feast-rules")).toHaveCount(0);
});

test("a feast's rules follow the reader's text size, and a feast never kept has no empty standing", async ({ page }) => {
  await page.goto("/feast/st-raphael-of-brooklyn");
  const frame = () => page.locator(".feast-standing").evaluate((n) => {
    const ys = [...n.querySelectorAll(":scope > svg.feast-rules path")].map((p) => p.getBBox()).map((b) => b.y + b.height);
    return { height: n.offsetHeight, bottom: Math.max(...ys) };
  });
  await page.evaluate(() => document.documentElement.setAttribute("data-text-size", "large"));
  await expect.poll(async () => { const f = await frame(); return Math.abs(f.bottom - f.height) < 3; }).toBe(true);

  await page.goto("/feast/comm-12-25-st-anastasia-virgin-and-martyr");
  await expect(page.locator(".feast-standing")).toHaveCount(0);
});

test("a feast's rules are never drawn across an unstyled page", { tag: "@webkit" }, async ({ page }) => {
  // WebKit can run the deferred script before a slow stylesheet applies; the
  // rules then wait for the page's load rather than measuring bare markup.
  await page.route(/style\.css/, async (route) => {
    await new Promise((resolve) => setTimeout(resolve, 400));
    await route.continue();
  });
  await page.addInitScript(() => {
    document.addEventListener("DOMContentLoaded", () => {
      window.__early = {
        rules: document.querySelectorAll("svg.feast-rules path").length,
        styled: Boolean(getComputedStyle(document.documentElement).getPropertyValue("--bg")),
      };
    });
  });
  await page.goto("/feast/christmas");
  // Chromium holds the script for the stylesheet; WebKit may not, and then
  // nothing is ruled yet.
  const early = await page.evaluate(() => window.__early);
  expect(early.styled || early.rules === 0, JSON.stringify(early)).toBe(true);
  const fits = () => page.locator(".feast-standing").evaluate((n) => {
    const ys = [...n.querySelectorAll(":scope > svg.feast-rules path")].map((p) => p.getBBox()).map((b) => b.y + b.height);
    return ys.length > 0 && Math.abs(Math.max(...ys) - n.offsetHeight) < 3;
  });
  await expect.poll(fits).toBe(true);
});

test("a feast's page leads with its standing, then its texts, then its years, beside them when wide", async ({ page }) => {
  await page.goto("/feast/st-raphael-of-brooklyn");
  const top = (sel) => page.locator(sel).first().evaluate((n) => n.getBoundingClientRect().top);
  const left = (sel) => page.locator(sel).first().evaluate((n) => n.getBoundingClientRect().left);
  // A phone: one column, the standing, then the texts with the collect first, then the years.
  const [standing, texts, years] = [await top(".feast-standing"), await top(".feast-texts"), await top(".feast-years")];
  expect(standing).toBeLessThan(texts);
  expect(texts).toBeLessThan(years);
  await expect(page.locator(".feast-text h3").first()).toHaveText(/^Collect/);
  await expect(page.locator(".feast-standing .feast-next")).toBeVisible();
  // A year kept as usual says nothing more; one he is only commemorated says so.
  await expect(page.locator(".feast-years .find-year-status b", { hasText: /^Kept$/ })).toHaveCount(0);
  expect(await page.locator(".feast-years .find-year-status b", { hasText: "Commemorated" }).count()).toBeGreaterThan(0);
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);

  // A tablet already has the rail, so the prayer keeps its measure.
  await page.setViewportSize({ width: 820, height: 1180 });
  expect(await left(".feast-standing")).toBeGreaterThan(await left(".feast-texts") + 300);
  // A wide screen: the standing and the years make a rail to the right of the texts.
  await page.setViewportSize({ width: 1280, height: 900 });
  expect(await left(".feast-standing")).toBeGreaterThan(await left(".feast-texts") + 300);
  // (The standing's frame sits 3px in, its outer rule in the margin.)
  expect(Math.abs(await left(".feast-years") - await left(".feast-standing"))).toBeLessThanOrEqual(4);
  expect(await top(".feast-standing")).toBeLessThan(await top(".feast-years"));
  expect(Math.abs(await top(".feast-standing") - await top(".feast-texts"))).toBeLessThan(24);
});

test("a feast's hymns are folded under their labels and Latin titles, and open on a tap", { tag: "@webkit" }, async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/feast/assumption-bvm");
  const hymns = page.locator("details.feast-hymn");
  await expect(hymns).toHaveCount(2);
  await expect(hymns.first().locator("summary h3")).toHaveText("Hymn at I and II Vespers");
  await expect(hymns.first().locator(".feast-hymn-title")).toHaveText("Ave, maris stella");
  // Folded, the antiphons and versicles stay near the top: the Benedictus within two screens.
  await expect(hymns.first().locator(".hymn-stanza").first()).toBeHidden();
  const benedictus = page.locator(".feast-text h3", { hasText: "At Lauds · Benedictus" });
  expect(await benedictus.evaluate((n) => n.getBoundingClientRect().top)).toBeLessThan(2 * 844);
  // Each hymn comes before its hour's antiphon.
  const lauds = page.locator("details.feast-hymn summary h3", { hasText: "Hymn at Lauds" });
  expect(await lauds.evaluate((n) => n.getBoundingClientRect().top)).toBeLessThan(await benedictus.evaluate((n) => n.getBoundingClientRect().top));
  // The summary is one touch target, and a tap opens the hymn's stanzas, without a dropped initial.
  const summary = hymns.first().locator("summary");
  expect((await summary.boundingBox()).height).toBeGreaterThanOrEqual(44);
  await summary.click();
  await expect(hymns.first()).toHaveAttribute("open", "");
  await expect(hymns.first().locator(".hymn-stanza").first()).toBeVisible();
  await expect(hymns.first().locator(".hymn-stanza").first()).toContainText("Star of ocean fairest");
  await expect(hymns.first().locator(".chant-score:visible")).toHaveCount(0);
  await expect(hymns.first().locator(".hymn-stanza-opening")).toHaveCount(0);
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
  // A commemoration has no hymn.
  await page.goto("/feast/comm-12-25-st-anastasia-virgin-and-martyr");
  await expect(page.locator("details.feast-hymn")).toHaveCount(0);
});

test("a folded feast hymn lays out its score on opening and returns to words with Chant Off", { tag: "@webkit" }, async ({ page, context }) => {
  await page.goto("/feast/assumption-bvm");
  const hymn = page.locator("details.feast-hymn").first();
  const words = hymn.locator(".hymn-stanza").first();
  const score = hymn.locator(".chant-score").first();
  await choosePreference(page, "On", ".chant-option");
  await expect(score).toBeHidden();
  await hymn.locator("summary").click();
  await expect(score.locator("svg")).toBeVisible();
  await expect(score.locator(".sr-only")).toContainText("Star of ocean fairest");
  await expect(words).toBeHidden();
  await expect(hymn.locator("svg [class$='-initial'], svg [class$='-annotation']")).toHaveCount(0);
  // A closed fold has no measure. chant.js records it when the score becomes visible.
  const column = await score.evaluate((el) => (Math.round(el.clientWidth / parseFloat(getComputedStyle(el).fontSize) * 16) / 16).toFixed(4));
  await expect.poll(async () => (await context.cookies()).find((c) => c.name === "chant-width")?.value).toBe(column);
  await page.setViewportSize({ width: 340, height: 800 });
  await expect.poll(() => score.evaluate((el) => Math.abs(el.clientWidth - el.querySelector("svg").getBoundingClientRect().width))).toBeLessThan(2);
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(340);

  await choosePreference(page, "Off", ".chant-option");
  await expect(hymn).toHaveAttribute("open", "");
  await expect(hymn.locator(".chant-score:visible")).toHaveCount(0);
  await expect(words).toBeVisible();
  await expect(words).toContainText("Star of ocean fairest");
});

test("Chant On notes every verse of a whole hymn, its mode's figure once over the initial", { tag: "@webkit" }, async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 900 });
  await openDatedPage(page, "/lauds/2026-10-28");
  const scores = page.locator(".hymn .chant-hymn");
  await expect(scores).toBeHidden();

  // The engine measures the lyrics with the app's own Garamond's metrics, fetched with it.
  const metrics = page.waitForResponse((r) => r.url().includes("eb-garamond-lyrics.nmet") && r.ok());
  await choosePreference(page, "On", ".chant-option");
  await expect(page.locator("html")).toHaveAttribute("data-chant", "on");
  await metrics;
  await expect(scores).toBeVisible();
  expect(await scores.locator(".chant-stanza").count()).toBeGreaterThan(2);
  // The mode once, as a figure the engine sets over the first verse's initial.
  await expect(scores.locator("svg [class$='-annotation']")).toHaveCount(1);
  await expect(scores.locator(".chant-stanza").first().locator("svg [class$='-annotation']")).toHaveText(/^[IVX]+$/);

  await choosePreference(page, "Off", ".chant-option");
  await expect(scores).toBeHidden();
});

test("a chant score fills its column at every width and keeps its own when the engine can't load", { tag: "@webkit" }, async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem("office-chant", "on"));
  const wasm = [];
  page.on("request", (r) => { if (r.url().includes("/static/neuma.wasm")) wasm.push(r.url()); });
  // The hour's last score, off the screen: one on it keeps its first drawing until it leaves.
  const fit = () => page.evaluate(() => {
    const score = [...document.querySelectorAll(".chant-score")].filter((e) => e.offsetParent).pop();
    const box = score.querySelector(".chant-width");
    return {
      column: score.clientWidth,
      score: box.getBoundingClientRect().width,
      laidOut: !box.querySelector("svg").getAttribute("class").endsWith(box.getAttribute("data-chant-prefix")),
      // Laid out here, or engraved by the server at the column the page last reported.
      atColumn: !box.querySelector("svg").getAttribute("class").endsWith(box.getAttribute("data-chant-prefix")) ||
        Math.abs(parseFloat(box.dataset.chantUnits) - (score.clientWidth / parseFloat(getComputedStyle(score).fontSize)) * 2.45 * 6) < 0.5,
      overflow: document.documentElement.scrollWidth - document.documentElement.clientWidth,
    };
  });
  for (const width of [320, 390, 430, 1280]) {
    await page.setViewportSize({ width, height: 900 });
    await openDatedPage(page, "/compline/2026-10-27");
    await expect.poll(async () => (await fit()).atColumn, { message: `${width}px` }).toBe(true);
    const f = await fit();
    expect(Math.abs(f.score - f.column), `${width}px: ${JSON.stringify(f)}`).toBeLessThan(1);
    expect(f.overflow, `${width}px`).toBe(0);
  }
  const stamped = await page.locator('meta[name="neuma-wasm"]').getAttribute("content");
  expect(stamped).toMatch(/\/static\/neuma\.wasm\?v=[a-f0-9]{12}$/);
  expect(new Set(wasm)).toEqual(new Set([new URL(stamped, page.url()).href]));
  await expect(page.locator(".chant-stanza:visible .chant-stanza-number").first()).toHaveText("2.");
  // A narrower window lays it out again.
  await page.setViewportSize({ width: 360, height: 900 });
  await expect.poll(async () => { const f = await fit(); return Math.abs(f.score - f.column) < 1; }).toBe(true);

  // Without the engine the page's own score stands, inside the column.
  await page.route(/\/static\/neuma\.mjs/, (route) => route.abort());
  await openDatedPage(page, "/compline/2026-10-27");
  // Past chant.js's decision (the scores' first ResizeObserver answer and the
  // frame after it): a score it found unfit would have asked for the engine.
  await drawFrames(page, 10);
  const fallback = await fit();
  expect(fallback.laidOut).toBe(false);
  expect(fallback.score).toBeLessThanOrEqual(fallback.column + 0.5);
  expect(fallback.overflow).toBe(0);
  // Back online, the next resize fetches it again and lays the score out.
  await page.unroute(/\/static\/neuma\.mjs/);
  await page.setViewportSize({ width: 380, height: 900 });
  await expect.poll(async () => (await fit()).laidOut).toBe(true);

  // If the WASM binary alone fails to load, the fallback stands and a later resize retries cleanly.
  await page.route(/\/static\/neuma\.wasm/, (route) => route.abort());
  await openDatedPage(page, "/compline/2026-10-27");
  await drawFrames(page, 10);
  expect((await fit()).laidOut).toBe(false);
  await page.unroute(/\/static\/neuma\.wasm/);
  await page.setViewportSize({ width: 370, height: 900 });
  await expect.poll(async () => (await fit()).laidOut).toBe(true);

  // A browser too old for the engine never fetches it.
  const fetched = [];
  page.on("request", (r) => { if (r.url().includes("/static/neuma.mjs")) fetched.push(r.url()); });
  await page.addInitScript(() => { HTMLScriptElement.supports = () => false; });
  // chant.js is a module script, run before the load event openDatedPage
  // waits for: it gives up there and then, so nothing is fetched later.
  await openDatedPage(page, "/compline/2026-10-27");
  expect((await fit()).laidOut).toBe(false);
  expect(fetched).toEqual([]);
});

test("a high opening moves the stanza number with its first staff", { tag: "@webkit" }, async ({ page }) => {
  await openDatedPage(page, "/compline/2026-10-27");
  const box = page.locator(".chant-stanza .chant-width").nth(1);
  // Give the browser a high opening in place of the server's ordinary one.
  await box.evaluate((el) => {
    el.dataset.gabc = el.dataset.gabc.replace("From(h)", "From(m)");
    document.documentElement.dataset.chant = "on";
  });
  await expect.poll(() => box.evaluate((el) => !el.querySelector("svg").getAttribute("class").endsWith(el.dataset.chantPrefix))).toBe(true);
  const offsets = await box.evaluate((el) => {
    const number = el.querySelector(".chant-stanza-number").getBoundingClientRect();
    const line = el.querySelector('svg [class$="-staff"]').getBoundingClientRect();
    const em = parseFloat(getComputedStyle(el).fontSize);
    return { top: (number.top - el.getBoundingClientRect().top) / em, gap: (line.top + line.height / 2 - number.top) / em };
  });
  // The m opening starts 1.677em down. The number stays the usual distance from the staff.
  expect(offsets.top).toBeCloseTo(1.677 - 0.877 - 1.1 * 0.85, 1);
  expect(offsets.gap).toBeCloseTo(0.877 + 1.1 * 0.85, 1);
});

test("scores print in Nave inks from either dark theme choice", async ({ page }) => {
  await openDatedPage(page, "/compline/2026-10-27", "dark");
  await page.emulateMedia({ media: "print", colorScheme: "dark" });
  for (const system of [false, true]) {
    if (system) await page.locator("html").evaluate((el) => el.removeAttribute("data-theme"));
    const inks = await page.locator("html").evaluate((el) => {
      const style = getComputedStyle(el);
      return ["--bg", "--chant-initial", "--chant-staff"].map((name) => style.getPropertyValue(name).trim());
    });
    expect(inks.slice(0, 2)).toEqual(["#fff", "#9a7328"]);
    expect(inks[2]).toContain("82%");
  }
});

// Every frame's heights of the scores shown, from the page's first frame. A long page may be
// painted before it is all parsed, so a frame can show fewer scores than the next: each score is
// compared with itself. While the page is still parsing, its last score may be the one the parser
// is inside, its notation not yet read (a frame of "422/0", then "422/422"), so it is left out
// until a later score or the end of parsing closes it.
async function logScoreHeights(page) {
  await page.addInitScript(() => {
    window.__scores = [];
    const loop = () => {
      if (document.body) {
        const shown = [...document.querySelectorAll(".chant-score")].filter((e) => e.offsetParent);
        if (document.readyState === "loading") shown.pop();
        const heights = shown.map((e) => Math.round(e.getBoundingClientRect().height));
        if (heights.length) window.__scores.push(heights.join("/"));
      }
      if (performance.now() < 10000) requestAnimationFrame(loop);
    };
    requestAnimationFrame(loop);
  });
}

test("a chant score is drawn at its final height from the first frame once the column is known", async ({ page, context }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.addInitScript(() => localStorage.setItem("office-chant", "on"));
  await logScoreHeights(page);
  // A first visit lays the score out at the column and keeps the column's width for the server.
  await openDatedPage(page, "/terce/2026-11-13");
  await expect.poll(async () => (await context.cookies()).find((c) => c.name === "chant-width")?.value).toMatch(/^\d+\.\d{4}$/);
  const column = await page.evaluate(() => {
    const score = [...document.querySelectorAll(".chant-score")].find((e) => e.offsetParent);
    return (Math.round((score.clientWidth / parseFloat(getComputedStyle(score).fontSize)) * 16) / 16).toFixed(4);
  });
  expect((await context.cookies()).find((c) => c.name === "chant-width").value).toBe(column);

  // The next page arrives engraved at it: no score changes its height, and the engine is not fetched.
  const fetched = [];
  page.on("request", (r) => { if (r.url().includes("/static/neuma.mjs")) fetched.push(r.url()); });
  for (const path of ["/compline/2026-11-13", "/terce/2026-11-13"]) {
    await openDatedPage(page, path);
    // chant.js decides at the scores' first ResizeObserver answer and the
    // frame after it; a score it found unfit would fetch the engine then.
    await drawFrames(page, 10);
    const frames = await page.evaluate(() => window.__scores);
    const changed = frames.reduce((seen, frame) => {
      frame.split("/").forEach((h, i) => (seen[i] ||= new Set()).add(h));
      return seen;
    }, []).some((heights) => heights.size > 1);
    expect(changed, `${path}: ${frames[0]} then ${frames[frames.length - 1]}`).toBe(false);
    const fit = await page.evaluate(() => [...document.querySelectorAll(".chant-score")].filter((e) => e.offsetParent)
      .map((e) => e.clientWidth - e.querySelector(".chant-width").getBoundingClientRect().width));
    for (const gap of fit) expect(Math.abs(gap), path).toBeLessThan(1);
  }
  expect(fetched).toEqual([]);
});

test("a score laid out anew on arriving never moves the words being read", { tag: "@webkit" }, async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.addInitScript(() => localStorage.setItem("office-chant", "on"));
  // A fast engine can redraw before the first frame with loaded fonts. Hold
  // its module until the probe has recorded the server-rendered heights.
  await page.route("**/static/neuma.mjs*", async (route) => {
    await page.waitForFunction(() => window.__probe?.length > 0);
    await route.continue();
  });
  // A reader brought back below the scores, in a browser that does not anchor scrolling, at a
  // width the page was not engraved at.
  await page.addInitScript(() => {
    document.addEventListener("DOMContentLoaded", () => {
      document.documentElement.style.overflowAnchor = "none";
      const last = [...document.querySelectorAll(".chant-score")].filter((e) => e.offsetParent).pop();
      window.scrollTo(0, last.getBoundingClientRect().bottom + scrollY + 300);
      const probe = [...document.querySelectorAll(".elements p")].find((p) => p.offsetParent && p.getBoundingClientRect().top >= 100);
      window.__probe = [];
      // Watched once the faces are in, with the scores' heights beside it.
      const loop = () => {
        if (document.fonts.status === "loaded") {
          const scores = [...document.querySelectorAll(".chant-score")].filter((e) => e.offsetParent).map((e) => Math.round(e.getBoundingClientRect().height)).join("/");
          window.__probe.push({ top: probe.getBoundingClientRect().top, scores });
        }
        if (performance.now() < 10000) requestAnimationFrame(loop);
      };
      requestAnimationFrame(loop);
    });
  });
  await page.goto("/compline/2026-11-13");
  // The scores above were laid out again at the column while the line was watched...
  await expect.poll(() => page.evaluate(() => { const f = window.__probe; return f.length > 0 && f[0].scores !== f[f.length - 1].scores; })).toBe(true);
  // Some frames after the change, where a late correction would show.
  await drawFrames(page, 10);
  // ...and the line being read stood still.
  const probe = await page.evaluate(() => window.__probe.map((f) => f.top));
  expect(Math.max(...probe) - Math.min(...probe)).toBeLessThan(1);

});

test("a score on the screen keeps its first drawing until it leaves the screen", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.addInitScript(() => localStorage.setItem("office-chant", "on"));
  // The first score in the middle of the screen as the page arrives, at a width it was not engraved at.
  await page.addInitScript(() => {
    document.addEventListener("DOMContentLoaded", () => {
      const score = [...document.querySelectorAll(".chant-score")].find((e) => e.offsetParent);
      scrollTo(0, score.getBoundingClientRect().top + scrollY - 200);
    });
  });
  const metrics = page.waitForResponse((r) => r.url().includes("eb-garamond-lyrics.nmet") && r.ok());
  await page.goto("/compline/2026-11-13");
  await metrics;
  const score = page.locator(".chant-score:visible").first();
  const height = () => score.evaluate((e) => e.getBoundingClientRect().height);
  const first = await height();
  await page.waitForTimeout(1000);
  expect(await height()).toBe(first);
  // Scrolled past, it is drawn at its column, and the words on the screen stay where they stand.
  await page.evaluate(() => scrollBy(0, 1500));
  await page.evaluate(() => {
    const probe = [...document.querySelectorAll(".elements p")].find((p) => p.offsetParent && p.getBoundingClientRect().top >= 100);
    probe.dataset.probe = "1";
    window.__probeTop = probe.getBoundingClientRect().top;
  });
  await expect.poll(height).not.toBe(first);
  expect(Math.abs(await page.locator("[data-probe]").evaluate((p) => p.getBoundingClientRect().top - window.__probeTop))).toBeLessThan(1);
});

test("changing the text size keeps the line the reader is at", { tag: "@webkit" }, async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.addInitScript(() => localStorage.removeItem("office-text-size"));
  await openDatedPage(page, "/vespers/2026-11-13");
  await page.evaluate(() => scrollTo(0, 3000));
  const at = () => page.evaluate(() => {
    // The first block on the screen, from the same blocks officeHoldPlace holds: a heading above
    // the first paragraph is the one held, and the paragraph under it may move with the heading.
    const blocks = ".elements p, .elements h2:not(.sr-only), .elements h3, .elements summary, .elements .chant-score";
    const p = [...document.querySelectorAll(blocks)].find((e) => { const r = e.getBoundingClientRect(); return r.height && r.bottom > 0; });
    p.dataset.held = "1";
    const r = p.getBoundingClientRect();
    return { top: r.top, height: r.height };
  });
  const before = await at();
  // The menu's Text row, tapped where the reader is (a click here would scroll to the header).
  await page.evaluate(() => document.querySelector('.text-size-option[data-text-size-choice="large"]').click());
  await expect(page.locator("html")).toHaveAttribute("data-text-size", "large");
  const after = await page.locator("[data-held]").evaluate((p) => { const r = p.getBoundingClientRect(); return { top: r.top, height: r.height }; });
  expect(after.height).toBeGreaterThan(before.height);
  // The share of the line's block above the top of the screen is the share it was.
  const want = before.top < 0 ? (before.top / before.height) * after.height : before.top;
  expect(Math.abs(after.top - want), JSON.stringify({ before, after })).toBeLessThan(2);
});

test("closing the prayers after the Office at the page's end leaves its summary where it was", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.addInitScript(() => localStorage.removeItem("office-prayers-open"));
  await openDatedPage(page, "/lauds/2026-11-13");
  const after = page.locator('details.session-prayers[data-prayers$="/Prayers After the Office"]');
  await expect(after).toHaveAttribute("open", "");
  const summary = after.locator(":scope > summary");
  // The summary near the top of the screen, with less than a screen of page below it.
  await page.evaluate(() => {
    const s = [...document.querySelectorAll("details.session-prayers > summary")].pop();
    scrollTo(0, s.getBoundingClientRect().top + scrollY - 80);
  });
  const top = await summary.evaluate((s) => s.getBoundingClientRect().top);
  await summary.click();
  await expect(after).not.toHaveAttribute("open", "");
  // Read the summary's place once the fold has ended, not by the clock.
  await expect.poll(() => after.evaluate((el) => el.getAnimations({ subtree: true }).length)).toBe(0);
  expect(Math.abs((await summary.evaluate((s) => s.getBoundingClientRect().top)) - top)).toBeLessThan(1);
  // Scrolling back up gives the room back, without moving what is on the screen.
  await scrollHourBy(page, -2000);
  await expect.poll(() => page.evaluate(() => document.documentElement.style.minHeight)).toBe("");
});

// The page settles from a change in real time (faces arriving, ResizeObservers) and on the
// fake clock's frames (the initials' typesetting), and each step may move the words again. The
// watch's ticks are held meanwhile, so a step that lands after a tick cannot be counted as a
// second measure of one change: held, then let go for one tick.
async function settleUnwatched(page) {
  await page.evaluate(() => { window.__holdWatch = true; });
  let moves = -1;
  for (let i = 0; i < 30; i++) {
    const now = await page.evaluate(async () => {
      await document.fonts.ready;
      // A rendering update: every ResizeObserver has been told.
      await new Promise((resolve) => {
        const frame = new ResizeObserver(() => { frame.disconnect(); resolve(); });
        frame.observe(document.body);
      });
      return window.__moves;
    });
    if (now === moves) {
      await page.evaluate(() => { window.__holdWatch = false; });
      return;
    }
    moves = now;
    await page.clock.runFor(100);
  }
  throw new Error("the page kept moving");
}

test("the prayed watch measures the hour's words again only when they move", async ({ page }) => {
  await page.addInitScript(() => {
    window.__measured = 0;
    const rects = Range.prototype.getClientRects;
    Range.prototype.getClientRects = function () { window.__measured++; return rects.call(this); };
  });
  await page.clock.pauseAt(new Date("2026-10-07T21:00:00"));
  // After the clock, so the watch's one-second tick (app.js) is the fake clock's.
  await page.addInitScript(() => {
    window.__holdWatch = true;
    window.__moves = 0;
    const every = window.setInterval;
    window.setInterval = function (callback, ms, ...rest) {
      if (ms !== 1000) return every.call(this, callback, ms, ...rest);
      return every.call(this, function () { if (!window.__holdWatch) return callback.apply(this, arguments); }, ms, ...rest);
    };
    new MutationObserver((records) => { window.__moves += records.length; })
      .observe(document, { subtree: true, childList: true, attributes: true, characterData: true });
    document.fonts.addEventListener("loadingdone", () => { window.__moves++; });
  });
  await page.goto("/compline/2026-10-07");
  await settleUnwatched(page);
  await page.clock.runFor(1000);
  const once = await page.evaluate(() => window.__measured);
  expect(once).toBeGreaterThan(100);
  for (let i = 0; i < 3; i++) {
    await scrollHourBy(page, 400);
    await page.clock.runFor(1000);
  }
  expect(await page.evaluate(() => window.__measured)).toBe(once);
  // A new text size moves every word: they are measured again, once (the page's other
  // measures made at its load aside).
  await page.evaluate(() => { window.__holdWatch = true; });
  await page.evaluate(() => document.documentElement.setAttribute("data-text-size", "large"));
  await settleUnwatched(page);
  await page.clock.runFor(2000);
  const again = (await page.evaluate(() => window.__measured)) - once;
  expect(again).toBeGreaterThan(0.9 * once);
  expect(again).toBeLessThanOrEqual(once);
});
