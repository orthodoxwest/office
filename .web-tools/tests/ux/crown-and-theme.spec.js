import fs from "node:fs";
import { expect, test } from "@playwright/test";
import { DURATION, centile, contrast, holdCrown, lumas, mean, pixels } from "../crown-play.js";
import { testDate, openDatedPage, choosePreference } from "../helpers.js";

test("forced colours drop the wall for the system canvas", async ({ page }) => {
  await page.emulateMedia({ forcedColors: "active" });
  await page.setViewportSize({ width: 1280, height: 900 });
  for (const path of [`/?date=${testDate}`, "/calendar/2026/03", "/calendar/2026", `/lauds/${testDate}`]) {
    await openDatedPage(page, path);
    const wall = await page.evaluate(() => getComputedStyle(document.documentElement, "::before").content);
    expect(wall, path).toBe("none");
  }
  const band = await page.evaluate(() => getComputedStyle(document.body, "::before").content);
  expect(band, "hour band").toBe("none");
});

const wallOpacity = page => page.evaluate(() => Number(getComputedStyle(document.documentElement, "::before").opacity));

test("quick theme changes settle on the last choice with the wall restored", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await openDatedPage(page, `/?date=${testDate}`);
  await page.evaluate(() => {
    const pick = choice => document.querySelector(`.theme-option[data-theme-choice="${choice}"]`).click();
    pick("dark");
    pick("light");
    setTimeout(() => pick("dark"), 50);
  });
  const html = page.locator("html");
  await expect(html).toHaveAttribute("data-theme", "dark");
  await expect(html).not.toHaveClass(/vault-hidden|vault-held|theme-anim/);
  expect(await page.evaluate(() => localStorage.getItem("office-theme"))).toBe("dark");
  await expect.poll(() => wallOpacity(page)).toBe(1);
});

async function wallAtSwap(page) {
  await page.evaluate(() => {
    window.wallAtThemeSwap = new Promise(resolve => {
      const observer = new MutationObserver(() => {
        if (document.documentElement.dataset.theme !== "dark") return;
        resolve(Number(getComputedStyle(document.documentElement, "::before").opacity));
        observer.disconnect();
      });
      observer.observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme"] });
    });
  });
  await choosePreference(page, "Apse");
  return page.evaluate(() => window.wallAtThemeSwap);
}

test("the wall fades out before a theme swap and respects reduced motion", { tag: "@webkit" }, async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await openDatedPage(page, `/?date=${testDate}`);
  expect(await wallAtSwap(page)).toBeLessThan(0.1);
  await expect.poll(() => wallOpacity(page)).toBe(1);

  await page.emulateMedia({ reducedMotion: "reduce" });
  await choosePreference(page, "Nave");
  await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
  expect(await wallOpacity(page)).toBe(1);
});

test("a stalled wall fade still hides the change of material", { tag: "@webkit" }, async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await openDatedPage(page, `/?date=${testDate}`);
  // Hold the wall opaque well past the one-second limit on a busy device.
  await page.addStyleTag({ content: ":root.theme-anim.vault-hidden::before { transition-delay: 10s !important; }" });
  expect(await wallAtSwap(page)).toBeLessThan(0.1);
  await expect(page.locator("html")).not.toHaveClass(/vault-hidden|vault-held|theme-anim/);
  // The cleanup timer can run between WebKit frames. As for a normal
  // fade, verify the wall itself returns, independently of class removal.
  await expect.poll(() => wallOpacity(page)).toBe(1);
});

// Home's crown: a tap on the consecration cross turns the look over and plays
// the change in the arch (presentation::crown; app.js mirrors its rule, and
// these are the rule's cases). The stored choice is set once, before the
// first load only, so a later load reads what the taps left.
async function openCrown(page, { stored, date = testDate, hurry = true } = {}) {
  await page.addInitScript((value) => {
    if (sessionStorage.getItem("crown-test")) return;
    sessionStorage.setItem("crown-test", "1");
    if (value) localStorage.setItem("office-theme", value);
  }, stored);
  await page.goto(`/?date=${date}`);
  await page.evaluate(() => document.fonts.ready);
  // The play runs to its own clock; a test need not sit through all of it.
  if (hurry) await page.addStyleTag({ content: ":root { --crown-k: 0.25; }" });
  const tap = page.locator(".home-crown-tap");
  await expect(tap).toBeVisible();
  return tap;
}

async function crownAtRest(page) {
  await expect(page.locator(".home-hero")).not.toHaveClass(/crown-/, { timeout: 30_000 });
  await expect(page.locator("html")).not.toHaveClass(/crown-|theme-anim|vault-hidden|vault-held/, { timeout: 30_000 });
}

const crownState = (page) => page.evaluate(() => ({
  look: document.documentElement.getAttribute("data-theme"),
  stored: localStorage.getItem("office-theme"),
  label: document.querySelector(".home-crown-tap").getAttribute("aria-label"),
  pressed: Array.from(document.querySelectorAll(".theme-option[data-theme-choice][aria-pressed='true']"), (b) => b.getAttribute("data-theme-choice")).filter((v, i, all) => all.indexOf(v) === i).join(","),
}));

// Keep the live round trip and both timed plays on one worker. Otherwise
// the timing checks can measure several simultaneous skies in WebKit.
// The held-frame and interruption tests can still run independently.
test.describe("crown playback", { tag: "@webkit" }, () => {
  test.describe.configure({ mode: "default" });
  test("a tap on home's crown turns the look over, and the tap back restores the reader's choice", checkRoundTrip);
  for (const dir of ["dusk", "dawn"]) {
    test(`the crown's ${dir} keeps time and the page keeps answering`, checkCrownTiming(dir));
  }
});

async function checkRoundTrip({ page }) {
  await page.emulateMedia({ reducedMotion: "no-preference", colorScheme: "light" });
  // Default on a light device: the tap turns to Apse and saves it; the tap
  // back is Default again, not Nave.
  const tap = await openCrown(page);
  await expect(tap).toHaveAttribute("aria-label", "Switch to Apse");
  // The stars come by a fetch and are set in the vault by day too (hidden),
  // which WebKit may finish after the button shows: the page as it loaded
  // is the page with them.
  await expect(page.locator(".home-hero")).toHaveAttribute("data-stars", /^\d+$/);
  const atRest = await page.evaluate(() => document.body.outerHTML);
  await tap.click();
  await expect(page.locator(".home-hero")).toHaveClass(/crown-on/);
  await crownAtRest(page);
  expect(await crownState(page)).toEqual({ look: "dark", stored: "dark", label: "Switch to Nave", pressed: "dark" });
  await tap.click();
  await crownAtRest(page);
  expect(await crownState(page)).toEqual({ look: null, stored: "default", label: "Switch to Apse", pressed: "default" });
  // The settled page is the page as it loaded: nothing of the play is left.
  expect(await page.evaluate(() => document.body.outerHTML)).toBe(atRest);
  expect(await page.evaluate(() => document.documentElement.getAttribute("style"))).toBeNull();
  expect(await page.evaluate(() => document.getAnimations().map((a) => [
    a.effect?.target?.getAttribute("class"), a.transitionProperty || a.animationName,
  ]))).toEqual([]);
  // The SVG rule replaces both borders. A late WebKit frame used to
  // restart their touch transitions as the crown classes came off.
  const borderFades = await page.locator(".pray-now.is-ruled").evaluate((el) =>
    [null, "::after"].some((part) => getComputedStyle(el, part).transitionProperty.includes("border")));
  expect(borderFades).toBe(false);
  // And it is a fresh load's page: the same words and boxes in the same look.
  const boxes = () => page.evaluate(() => Array.from(document.querySelectorAll(".home-hero *"), (el) => {
    const q = el.getBoundingClientRect();
    return [el.className, Math.round(q.left), Math.round(q.top), Math.round(q.width), Math.round(q.height), getComputedStyle(el).color].join(" ");
  }).join("\n"));
  const settled = await boxes();
  await page.reload();
  await expect(page.locator(".home-crown-tap")).toBeVisible();
  // The reloaded page's stars come by the same fetch, so wait for them as above.
  await expect(page.locator(".home-hero")).toHaveAttribute("data-stars", /^\d+$/);
  expect(await boxes()).toBe(settled);
}

test("a tap midway through the opening coat starts with the whole cross", async ({ page }) => {
  let full;
  const seek = await holdCrown(page, "dusk", { beforeTap: async () => {
    full = await page.evaluate(() => {
      const root = document.documentElement;
      const cross = document.querySelector(".home-crown");
      const opacity = () => Number(getComputedStyle(cross).opacity);
      const initial = opacity();
      root.classList.add("wall-first");
      void cross.offsetWidth;
      root.classList.replace("wall-first", "wall-coat");
      const fade = cross.getAnimations().find((a) => a.transitionProperty === "opacity");
      fade.pause();
      const timing = fade.effect.getTiming();
      fade.currentTime = timing.delay + timing.duration / 2;
      return { initial, partial: opacity() };
    });
  } });
  expect(full.partial).toBeLessThan(full.initial);
  expect(await page.locator(".home-crown").evaluate((el) => Number(getComputedStyle(el).opacity))).toBeCloseTo(full.initial, 3);
  await seek(DURATION.dusk);
  await crownAtRest(page);
});

test("a crown tap during the menu fade supersedes the pending choice", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "no-preference", colorScheme: "light" });
  const tap = await openCrown(page, { stored: "light" });
  await tap.evaluate(button => {
    // Both clicks in the same task, before the menu can finish its fade.
    document.querySelector('.theme-option[data-theme-choice="default"]').click();
    button.click();
  });
  await crownAtRest(page);
  expect(await crownState(page)).toEqual({ look: "dark", stored: "dark", label: "Switch to Nave", pressed: "dark" });
});

test("the crown keeps Default with the device and gives a chosen Apse back", async ({ page }) => {
  test.setTimeout(60_000);
  // Apse chosen on a dark device: the tap turns to Nave; the tap back is the
  // reader's Apse, not Default.
  await page.emulateMedia({ reducedMotion: "no-preference", colorScheme: "dark" });
  const tap = await openCrown(page, { stored: "dark" });
  await expect(tap).toHaveAttribute("aria-label", "Switch to Nave");
  await tap.click();
  await crownAtRest(page);
  expect(await crownState(page)).toEqual({ look: "light", stored: "light", label: "Switch to Apse", pressed: "light" });
  await tap.click();
  await crownAtRest(page);
  expect(await crownState(page)).toEqual({ look: "dark", stored: "dark", label: "Switch to Nave", pressed: "dark" });
  // A look that matches the device's is saved as Default: Apse on a light
  // device turns to Default, never to Nave.
  await page.emulateMedia({ reducedMotion: "no-preference", colorScheme: "light" });
  await expect(tap).toHaveAttribute("aria-label", "Switch to Nave");
  await tap.click();
  await crownAtRest(page);
  expect(await crownState(page)).toEqual({ look: null, stored: "default", label: "Switch to Apse", pressed: "default" });
  // The Menu's choice in between is the later word: the tap after it turns
  // from that choice and restores nothing older.
  await choosePreference(page, "Nave");
  await tap.click();
  await crownAtRest(page);
  expect(await crownState(page)).toEqual({ look: "dark", stored: "dark", label: "Switch to Nave", pressed: "dark" });
});

// Use the browser's real clock for duration and responsiveness. Include the
// opening seconds, where capturing a page used to leave the horizon frozen.
function checkCrownTiming(dir) {
  return async ({ page }) => {
    test.setTimeout(60_000);
    const tap = await openCrown(page, { stored: dir === "dusk" ? "light" : "dark", hurry: false });
    // The hit area exists before the cross is painted. Start with the
    // visible, settled page as in holdCrown, and include the tap itself.
    await page.waitForFunction(() => !document.documentElement.matches(".wall-first, .wall-coat"));
    await expect(page.locator(".home-vault-stars path").first()).toBeAttached();
    const result = await tap.evaluate((button) => {
      const hero = document.querySelector(".home-hero");
      const glow = hero.querySelector(".home-glow");
      const sky = hero.querySelector(".home-vault-ground");
      let first, last, lastPaint, previous, gap = 0, paintGap = 0;
      const tapped = performance.now();
      button.click();
      const setup = performance.now() - tapped;
      let gapAt = 0;
      return new Promise((resolve) => {
        const watch = (now) => {
          first ??= now;
          const delay = now - (last ?? tapped);
          if (delay > gap) {
            gap = delay;
            gapAt = (last ?? tapped) - tapped;
          }
          last = now;
          if (!hero.classList.contains("crown-on")) {
            resolve({ elapsed: now - first, setup, firstFrame: first - tapped, gap, gapAt, paintGap });
            return;
          }
          // Count time between visible changes, including the first colour.
          // The CI browser shares its renderer with three other pages, so
          // it may present different numbers of frames over the same interval.
          const paint = sky.style.backgroundImage + glow.style.opacity;
          if (previous !== paint) {
            previous = paint;
            lastPaint = now;
          } else {
            paintGap = Math.max(paintGap, now - lastPaint);
          }
          requestAnimationFrame(watch);
        };
        requestAnimationFrame(watch);
      });
    });
    // Allow for the frame that presents the end on a busy CI worker.
    expect(result.elapsed).toBeGreaterThanOrEqual(DURATION[dir] - 50);
    expect(result.elapsed).toBeLessThan(DURATION[dir] + 1000);
    expect(result.gap, JSON.stringify(result)).toBeLessThan(2000);
    expect(result.paintGap, JSON.stringify(result)).toBeLessThan(1000);
    await crownAtRest(page);
  };
}

test("a second tap while the crown plays is kept and plays the way back", async ({ page }) => {
  test.setTimeout(60_000);
  const tap = await openCrown(page, { date: "2026-01-06", hurry: false });
  await tap.click();
  await expect(page.locator(".home-hero")).toHaveClass(/crown-dusk/);
  await page.waitForTimeout(1000);
  await tap.click();
  // The new choice already applies, and the second tap lets dusk finish.
  await expect(page.locator(".home-hero")).toHaveClass(/crown-dusk/);
  expect(await crownState(page)).toEqual({ look: "dark", stored: "dark", label: "Switch to Nave", pressed: "dark" });
  await expect(page.locator(".home-hero")).toHaveClass(/crown-dawn/, { timeout: DURATION.dusk + 2000 });
  await crownAtRest(page);
  expect(await crownState(page)).toEqual({ look: null, stored: "default", label: "Switch to Apse", pressed: "default" });
});

for (const dir of ["dawn", "dusk"]) {
  test(`the feast return link and browser bars follow the room during ${dir}`, async ({ page }) => {
    const link = page.locator(".from-feast");
    const bars = () => page.locator('meta[name="theme-color"]').evaluateAll((tags) => tags.map((m) => m.content));
    const ink = () => link.evaluate((el) => getComputedStyle(el).color);
    let initialInk, initialBars;
    const seek = await holdCrown(page, dir, {
      date: "2026-02-27", from: "st-raphael-of-brooklyn",
      beforeTap: async () => {
        await expect(link).toBeVisible();
        initialInk = await ink();
        initialBars = await bars();
      },
    });
    await seek(2000);
    expect(await ink()).toBe(initialInk);
    expect(await bars()).toEqual(initialBars);
    await seek(11_600);
    expect(await ink()).not.toBe(initialInk);
    expect(await bars()).not.toEqual(initialBars);
    await link.click();
    await expect(page).toHaveURL(/\/feast\/st-raphael-of-brooklyn$/);
  });
}

test("Pray tapped while the crown plays opens the hour at once", async ({ page }) => {
  const tap = await openCrown(page, { hurry: false });
  const pray = page.locator(".pray-now");
  const href = await pray.getAttribute("href");
  await tap.click();
  await expect(page.locator(".home-hero")).toHaveClass(/crown-dusk/);
  await pray.click({ timeout: 5000 });
  await page.waitForURL((url) => url.pathname === href);
  expect(await page.evaluate(() => [localStorage.getItem("office-theme"), document.documentElement.getAttribute("data-theme")])).toEqual(["dark", "dark"]);
});

for (const dir of ["dawn", "dusk"]) {
  test(`an explicit crown tap plays the full ${dir} with reduced motion`, { tag: "@webkit" }, async ({ page }) => {
    await page.emulateMedia({ reducedMotion: "reduce", colorScheme: "light" });
    const seek = await holdCrown(page, dir, { date: "2026-01-06" });
    await seek(dir === "dawn" ? 6861 : 8777);
    const cloud = page.locator(".crown-cloud");
    await expect(cloud).toBeVisible();
    expect(await cloud.evaluate((el) => Number(getComputedStyle(el).opacity))).toBeGreaterThan(0);

    // Compare actual RGBA values. The final mix and the resting theme can
    // express the same pigment as color(srgb …) and rgb(…) respectively.
    const ink = () => page.evaluate(() => {
      const ctx = document.createElement("canvas").getContext("2d");
      return [".home-date-rest", ".home-versicle-line", ".pray-now-label"].flatMap((selector) => {
        ctx.clearRect(0, 0, 1, 1);
        ctx.fillStyle = getComputedStyle(document.querySelector(selector)).color;
        ctx.fillRect(0, 0, 1, 1);
        return Array.from(ctx.getImageData(0, 0, 1, 1).data);
      });
    });
    await seek(DURATION[dir] - 1);
    await expect(page.locator("html")).toHaveClass(new RegExp("crown-" + dir));
    const finalFrame = await ink();
    await seek(DURATION[dir]);
    await crownAtRest(page);
    const settled = await ink();
    expect(Math.max(...settled.map((value, i) => Math.abs(value - finalFrame[i])))).toBeLessThanOrEqual(2);
    await expect(page.locator(".crown-cloud, .crown-reflection, .crown-sill, .crown-band")).toHaveCount(0);
  });
}

test("the crown keeps the stone and its masks together behind the moving sky", { tag: "@webkit" }, async ({ page }) => {
  await page.setViewportSize({ width: 844, height: 390 });
  const gutter = { x: 5, y: 100, width: 40, height: 240 };
  const wall = async () => {
    const img = pixels(await page.screenshot());
    return mean(lumas(img, gutter, img.width / 844));
  };
  let before;
  const seek = await holdCrown(page, "dusk", { beforeTap: async () => { before = await wall(); } });
  // The incoming room's shadow must not paint over the outgoing wall.
  expect(Math.abs(await wall() - before)).toBeLessThan(2);
  await seek(9350);
  const promotion = await page.evaluate(() => {
    const hero = document.querySelector(".home-hero");
    const actors = [document.documentElement, document.body, ...document.querySelectorAll(".home-hero *, .crown-paint, .crown-reflection")];
    return actors.filter(el => {
      const box = el.getBoundingClientRect();
      return box.width > hero.clientWidth / 2 && box.height > innerHeight / 2 && getComputedStyle(el).willChange !== "auto";
    }).map(el => el.className);
  });
  expect(promotion).toEqual(["crown-paint"]);
  const reflection = page.locator(".crown-reflection");
  expect(await reflection.evaluate(el => Math.max(el.width, el.height))).toBeLessThanOrEqual(320);
  await expect(reflection).toHaveCSS("mix-blend-mode", "normal");
  // Simulate a late change in text height at the landscape layout's zoom.
  await page.locator(".home-hero").evaluate(el => { el.style.paddingBottom = "3rem"; });
  await seek(9700);
  const card = await page.locator(".home-hero").boundingBox();
  const stone = await page.locator(".crown-frame > :first-child").evaluateAll(els =>
    els.map(el => el.getBoundingClientRect().toJSON()));
  expect(stone).toHaveLength(2);
  for (const rect of stone) {
    for (const key of ["x", "y", "width", "height"]) expect(Math.abs(rect[key] - card[key]), key).toBeLessThan(1);
  }
  await seek(DURATION.dusk);
  await expect(page.locator(".crown-frame, .crown-back, .crown-paint, .crown-reflection")).toHaveCount(0);
});

test("a late cloud image eases into the painted dawn without pausing it", { tag: "@webkit" }, async ({ page }) => {
  const seek = await holdCrown(page, "dawn", {
    date: "2026-01-06",
    waitForCloud: false,
    beforeTap: () => page.evaluate(() => {
      const gate = new Promise(resolve => { window.releaseCloud = resolve; });
      const decode = HTMLImageElement.prototype.decode;
      HTMLImageElement.prototype.decode = async function () {
        if (this.src.startsWith("data:image/png")) await gate;
        return decode.call(this);
      };
    }),
  });
  await seek(7500);
  const cloud = page.locator("img.crown-cloud");
  await expect(cloud).toHaveCount(0);
  await page.evaluate(() => window.releaseCloud());
  await expect(cloud).toBeAttached();
  const opacity = () => cloud.evaluate(el => Number(getComputedStyle(el).opacity));
  expect(await opacity()).toBe(0);
  await seek(8200); // Delivery just before a delayed frame must still start transparent.
  expect(await opacity()).toBe(0);
  await seek(8300);
  expect(await opacity()).toBeCloseTo(0.065, 2);
  await seek(8400);
  expect(await opacity()).toBeCloseTo(0.21, 2);
  await seek(8600);
  expect(await opacity()).toBeCloseTo(0.42, 2);

  // As in the native generator test, find peach highlights on the lower edge.
  const rims = await cloud.evaluate(image => {
    const canvas = document.createElement("canvas");
    const w = canvas.width = image.naturalWidth, h = canvas.height = image.naturalHeight;
    const ctx = canvas.getContext("2d");
    ctx.drawImage(image, 0, 0);
    const p = ctx.getImageData(0, 0, w, h).data;
    const below = 2 * w * 4;
    let count = 0;
    for (let i = 0; i < p.length - below; i += 4) {
      if (p[i + 1] >= 225 && p[i + 2] >= 190 && p[i + 3] >= 150 && p[i + 3] - p[i + below + 3] >= 120) count++;
    }
    return count;
  });
  expect(rims).toBeGreaterThan(500);

  // The image has to reach the screen behind the lettering.
  const clip = await cloud.boundingBox();
  const lit = pixels(await page.screenshot({ clip }));
  await cloud.evaluate(el => { el.style.visibility = "hidden"; });
  const clear = pixels(await page.screenshot({ clip }));
  let brighter = 0;
  for (let i = 1; i < lit.data.length; i += lit.n) {
    if (lit.data[i] - clear.data[i] > 5) brighter++;
  }
  expect(brighter).toBeGreaterThan(lit.width * lit.height * 0.01);
  await seek(DURATION.dawn);
});

test("a blocked cloud image leaves the sky clear without adding a live canvas", async ({ page }) => {
  const tap = await openCrown(page, { hurry: false });
  await page.evaluate(() => {
    const original = HTMLCanvasElement.prototype.toDataURL;
    HTMLCanvasElement.prototype.toDataURL = function (...args) {
      if (this.width !== 306 || this.height !== 168) return original.apply(this, args);
      window.cloudBlocked = true;
      throw new DOMException("Image export blocked", "SecurityError");
    };
  });
  await tap.click();
  await page.waitForFunction(() => window.cloudBlocked);
  await expect(page.locator(".home-hero")).toHaveClass(/crown-dusk/);
  await expect(page.locator(".crown-cloud")).toHaveCount(0);
  await page.evaluate(() => window.dispatchEvent(new Event("resize")));
  await crownAtRest(page);
  expect((await crownState(page)).look).toBe("dark");
});

test("the crown plays nothing for higher contrast, on a black day, or under forced colours", async ({ page }) => {
  test.setTimeout(60_000);
  for (const [name, media, date] of [
    ["more contrast", { contrast: "more" }, testDate],
    ["Good Friday", {}, "2026-04-10"],
    ["All Souls", {}, "2026-11-02"],
  ]) {
    await page.emulateMedia({ reducedMotion: "no-preference", contrast: "no-preference", forcedColors: "none", colorScheme: "light", ...media });
    await page.evaluate(() => { try { localStorage.clear(); sessionStorage.clear(); } catch { /* no page yet */ } });
    const tap = await openCrown(page, { date });
    const classes = await page.evaluateHandle(() => {
      const changes = [];
      const observer = new MutationObserver((records) => {
        for (const record of records) changes.push(record.oldValue, record.target.className);
      });
      for (const node of [document.documentElement, document.querySelector(".home-hero")]) {
        observer.observe(node, { attributeOldValue: true, attributeFilter: ["class"] });
      }
      return changes;
    });
    await tap.click();
    await expect(page.locator("html"), name).toHaveAttribute("data-theme", "dark");
    await crownAtRest(page);
    // The Menu's own change, and none of the play's classes on the way.
    expect(await classes.evaluate((list) => list.filter((c) => /crown-/.test(c))), name).toEqual([]);
    expect(await crownState(page), name).toEqual({ look: "dark", stored: "dark", label: "Switch to Nave", pressed: "dark" });
  }
  // The themes do nothing under forced colours, so neither does the cross:
  // its button is never shown, at load or when they come on later.
  await page.emulateMedia({ reducedMotion: "no-preference", contrast: "no-preference", forcedColors: "none", colorScheme: "light" });
  await page.evaluate(() => { localStorage.clear(); sessionStorage.clear(); });
  const tap = await openCrown(page);
  await page.emulateMedia({ forcedColors: "active" });
  await expect(tap).toBeHidden();
  await page.reload();
  await page.waitForTimeout(1200);
  await expect(page.locator(".home-crown-tap")).toBeHidden();
});

test("the crown plays in an Android WebView without the View Transition API", async ({ browser, baseURL }) => {
  const context = await browser.newContext({
    baseURL,
    userAgent: "Mozilla/5.0 (Linux; Android 10; K; wv) AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/157.0.0.0 Mobile Safari/537.36",
  });
  try {
    const page = await context.newPage();
    await page.addInitScript(() => {
      Object.defineProperty(document, "startViewTransition", { value: undefined });
    });
    const tap = await openCrown(page);
    await tap.click();
    await expect(page.locator(".home-hero")).toHaveClass(/crown-dusk/);
    await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
    await crownAtRest(page);
    expect(await crownState(page)).toEqual({ look: "dark", stored: "dark", label: "Switch to Nave", pressed: "dark" });
  } finally { await context.close(); }
});

// The narrow strip over the frieze is where first light can stall or recede
// unnoticed in a whole-arch average. Sample it separately, from the first
// frame through the handoff to the final theme. Luminance is on a 0–255 scale.
const SAMPLE = 200;
function lightTravel(values, sign) {
  let far = values[0], back = 0, step = 0, kick = 0;
  values.forEach((v, i) => {
    far = sign * v > sign * far ? v : far;
    back = Math.max(back, sign * (far - v));
    if (i) step = Math.max(step, Math.abs(v - values[i - 1]));
    if (i > 1) kick = Math.max(kick, Math.abs(v - 2 * values[i - 1] + values[i - 2]));
  });
  return { travel: sign * (values.at(-1) - values[0]), back, step, kick };
}

// Both directions record a full screenshot every 200 ms of animation.
// Keep those two raster-heavy measurements off concurrent WebKit workers.
test.describe("crown light", { tag: "@webkit" }, () => {
  test.describe.configure({ mode: "default" });
  for (const dir of ["dusk", "dawn"]) {
    test(`the crown's ${dir} moves its light one way, without a leap, and keeps the hours readable`, checkLightTravel(dir));
  }
});

function checkLightTravel(dir) {
  return async ({ page }, testInfo) => {
    // This checks up to 91 painted frames, independently of playback speed.
    test.setTimeout(180_000);
    const seek = await holdCrown(page, dir);
    const { hero, frieze, tap, hours, label, W, H } = await page.evaluate(() => {
      const box = (sel) => document.querySelector(sel).getBoundingClientRect().toJSON();
      return {
        hero: box(".home-hero"), frieze: box(".home-prayer-card > h2"), tap: box(".home-crown-tap"),
        hours: box(".home-hour-links"), label: box(".home-hour-link-name"), W: innerWidth, H: innerHeight,
      };
    });
    const boxes = {
      arch: { x: hero.x + hero.width / 4, y: tap.bottom + 10, width: hero.width / 2, height: frieze.y - tap.bottom - 50 },
      horizon: { x: frieze.x + frieze.width / 2 - 25, y: Math.floor(frieze.y) - 5, width: 50, height: 5 },
      wall: { x: 0, y: H - 26, width: W, height: 22 },
    };
    const series = { arch: [], horizon: [], wall: [], card: [] }, ink = [];
    const colours = new Set(), strengths = new Set();
    for (let at = 0; at <= DURATION[dir]; at += SAMPLE) {
      if (at) await seek(at);
      if (at < DURATION[dir]) {
        const [sky, glow] = await page.evaluate(() => [
          document.querySelector(".home-vault-ground").style.backgroundImage,
          document.querySelector(".home-glow").style.opacity,
        ]);
        colours.add(sky);
        strengths.add(glow);
      }
      const img = pixels(await page.screenshot());
      const scale = img.width / W;
      for (const [name, box] of Object.entries(boxes)) {
        series[name].push(mean(lumas(img, box, scale)));
      }
      series.card.push(centile(lumas(img, hours, scale), 0.5));
      // Use an actual hour name. The inscription and gilding elsewhere on
      // the card can still have strong contrast when its text is unreadable.
      const letters = lumas(img, label, scale);
      const ground = centile(letters, 0.5);
      ink.push(Math.max(contrast(ground, centile(letters, 0.01)), contrast(ground, centile(letters, 0.99))));
    }
    const kept = testInfo.outputPath("crown-light.json");
    fs.writeFileSync(kept, JSON.stringify({ sampleMs: SAMPLE, series, ink }));
    await testInfo.attach("crown-light.json", { path: kept, contentType: "application/json" });
    // Compare the number of distinct colours at a fixed sampling cadence.
    expect(colours.size).toBeGreaterThan(30);
    expect(strengths.size).toBeGreaterThan(30);
    const sign = dir === "dusk" ? -1 : 1;
    for (const [name, values] of Object.entries(series)) {
      const f = lightTravel(values, sign);
      const detail = `${name} ${JSON.stringify(f)}`;
      expect.soft(f.travel, detail).toBeGreaterThan(100);
      expect.soft(f.back, detail).toBeLessThanOrEqual(name === "horizon" ? 1.5 : 4);
      expect.soft(f.step, detail).toBeLessThan(18);
      expect.soft(f.kick, detail).toBeLessThan(10);
    }
    // Check every 400 ms of the rise and fall, allowing for pixel rounding
    // between adjacent frames. A prior dusk froze here for 450 ms.
    const light = series.horizon;
    const [start, end] = dir === "dawn" ? [1200, 12_400] : [3000, 14_400];
    for (let at = start; at <= end - 2 * SAMPLE; at += SAMPLE) {
      const i = at / SAMPLE;
      expect.soft(sign * (light[i + 2] - light[i]), `horizon at ${at} ms`).toBeGreaterThan(0);
    }
    // The hour ink changes polarity once, in a short window near the middle.
    const faint = ink.map((ratio, i) => ratio < 2 ? i * SAMPLE : null).filter((ms) => ms !== null);
    const midpoint = dir === "dawn" ? 10156 : 9386;
    expect(faint.filter((at) => Math.abs(at - midpoint) > 1100)).toEqual([]);
    expect(faint.length * SAMPLE).toBeLessThanOrEqual(600);
    expect(Math.min(ink[0], ink.at(-1))).toBeGreaterThan(3.5);
    await crownAtRest(page);
  };
}

for (const dir of ["dawn", "dusk"]) {
  test(`the arch text turns together and the hour keeps its outline through ${dir}`, async ({ page }) => {
    await page.clock.setFixedTime(new Date("2026-01-06T06:35:00-05:00"));
    const seek = await holdCrown(page, dir, { date: "2026-01-06" });
    const lines = page.locator(".home-date-weekday, .home-date-rest, .feast .feast-link, .octave-note span, .home-versicle-line");
    const center = dir === "dawn" ? 6861 : 8777;
    const middle = dir === "dawn" ? 10156 : 9386;
    const colors = new Set();
    const moments = Array.from({ length: 21 }, (_, n) => center - 1000 + n * 100);
    for (const ms of [...moments, middle].sort((a, b) => a - b)) {
      await seek(ms);
      if (ms === middle) {
        // This used to pass through flat grey on grey at exactly these instants.
        const box = await page.locator(".home-hour-link-name").first().boundingBox();
        const img = pixels(await page.screenshot());
        const letters = lumas(img, box, img.width / page.viewportSize().width);
        expect(contrast(centile(letters, 0.5), centile(letters, 0.01))).toBeGreaterThan(2);
      } else {
        const ink = await lines.evaluateAll((els) => els.map((el) => getComputedStyle(el).color));
        expect(ink.length).toBeGreaterThanOrEqual(5);
        expect(new Set(ink).size, `ink at ${ms} ms`).toBe(1);
        colors.add(ink[0]);
        if (Math.abs(ms - center) <= 100) {
          const img = pixels(await page.screenshot());
          for (const selector of [".home-date-rest", ".home-versicle-line"]) {
            const box = await page.locator(selector).first().boundingBox();
            const glyphs = lumas(img, box, img.width / page.viewportSize().width);
            const bg = centile(glyphs, 0.5);
            expect(Math.max(contrast(bg, centile(glyphs, 0.01)), contrast(bg, centile(glyphs, 0.99))), selector).toBeGreaterThan(2);
          }
        }
      }
    }
    expect(colors.size).toBe(moments.length);
    await seek(DURATION[dir]);
    await crownAtRest(page);
  });
}

test("the tall tablet footer changes with the wall and stays in place", async ({ page }) => {
  await page.setViewportSize({ width: 820, height: 1180 });
  const colophon = page.locator("footer > p").first();
  const paint = () => colophon.evaluate((el) => {
    const style = getComputedStyle(el);
    return [style.backgroundImage, style.color, el.getBoundingClientRect().top];
  });
  let before;
  const seek = await holdCrown(page, "dawn", { beforeTap: async () => { before = await paint(); } });
  await expect(colophon).toBeInViewport();
  expect(await paint()).toEqual(before);
  await seek(9000);
  const during = await paint();
  await seek(DURATION.dawn);
  const after = await paint();
  expect(new Set([before[0], during[0], after[0]]).size).toBe(3);
  expect(new Set([before[2], during[2], after[2]]).size).toBe(1);
});

test("the generated conjunction before a linked commemoration follows the arch ink", async ({ page }) => {
  const seek = await holdCrown(page, "dawn", { date: "2026-12-13" });
  await seek(6861);
  const linked = page.locator(".commemorations li + li:has(> a)").first();
  const ink = await linked.evaluate((item) => {
    const before = getComputedStyle(item, "::before");
    return [before.content, before.color, getComputedStyle(item.querySelector("a")).color];
  });
  expect(ink[0]).toContain("and");
  expect(ink[1]).toBe(ink[2]);
  await seek(DURATION.dawn);
  await crownAtRest(page);
});

// Use the selected prayer day even when the device is in a different season.
// Rank and the room needed by the day's text affect the field, so compare
// each night's stars with that same field through dawn.
for (const width of [390, 1280]) {
  test(`the Epiphany star stays beside the cross and lingers through dawn at ${width}px`, async ({ page }, testInfo) => {
    test.setTimeout(90_000);
    await page.setViewportSize({ width, height: 844 });
    await page.clock.setFixedTime(new Date("2026-07-13T10:00:00-04:00"));
    const paths = page.locator(".home-vault-stars path");
    const outlines = () => paths.evaluateAll((stars) => stars.map((p) => p.getAttribute("d")));
    const vault = page.locator(".home-vault-stars");
    const capture = async (name) => testInfo.attach(name, { body: await vault.screenshot(), contentType: "image/png" });
    for (const day of [5, 6, 13, 14]) {
      const date = `2026-01-${String(day).padStart(2, "0")}`;
      const octave = day === 6 || day === 13;
      let field;
      const seek = await holdCrown(page, "dawn", { date, beforeTap: async () => {
        await expect(vault).toHaveCSS("visibility", "visible");
        await expect(vault.locator("[data-epiphany]"), date).toHaveCount(octave ? 1 : 0);
        field = await outlines();
        expect(field.length).toBeGreaterThan(5);
        if (!octave) return;
        const star = await paths.evaluateAll(async (stars) => {
          const hero = document.querySelector(".home-hero").getBoundingClientRect();
          const band = document.querySelector(".home-prayer-card > h2").getBoundingClientRect();
          const cross = document.querySelector(".home-crown").getBoundingClientRect();
          const distance = (p) => Math.hypot(
            hero.left + p.dataset.x * hero.width - (cross.left + cross.width / 2),
            hero.top + p.dataset.y * (band.top - hero.top) - (cross.top + cross.height / 2),
          );
          const nearest = stars.sort((a, b) => distance(a) - distance(b))[0];
          // Compare the actual tip with the seed outline. A second, vertical
          // stroke would fork a tilted star, even if its bounding box is right.
          const style = getComputedStyle(document.querySelector(".home-hero"));
          const fields = await (await fetch(document.querySelector(".home-sky").dataset.stars)).json();
          const field = fields[style.getPropertyValue("--arch-name").trim() || "phone"];
          const [, , , , outline] = field.find(([x]) => Math.abs(x - nearest.dataset.x) < 0.00001);
          const actual = nearest.getAttribute("d").slice(1, -1).split("L").map((point) => point.split(",").map(Number));
          const tip = actual.reduce((best, p, i) => p[1] > actual[best][1] ? i : best, 0);
          const zoom = parseFloat(style.zoom) || 1;
          const dx = actual[tip][0] - nearest.dataset.x * hero.width / zoom;
          const dy = actual[tip][1] - nearest.dataset.y * (band.top - hero.top) / zoom;
          return {
            marked: nearest.hasAttribute("data-epiphany"),
            reach: dy / nearest.dataset.r,
            sameCount: actual.length * 2 === outline.length,
            slopeError: Math.abs(dx / dy - outline[2 * tip] / outline[2 * tip + 1]),
            visible: getComputedStyle(nearest).opacity,
            animations: nearest.getAnimations().length,
          };
        });
        expect(star.marked, date).toBe(true);
        expect(star.reach, date).toBeCloseTo(1.65, 1);
        expect(star.sameCount, date).toBe(true);
        expect(star.slopeError, date).toBeLessThan(0.02);
        expect(Number(star.visible), date).toBeGreaterThan(0);
        expect(star.animations, date).toBe(0);
        if (day === 6) await capture("Epiphany at rest");
      } });
      await seek(7600);
      await page.locator(".home-hour-link").first().click({ trial: true });
      await seek(9000);
      const morningStar = await paths.evaluateAll((stars) => {
        const usual = stars.sort((a, b) => b.dataset.r - a.dataset.r || a.dataset.y - b.dataset.y || a.dataset.x - b.dataset.x)[0];
        return Number(getComputedStyle(usual).opacity);
      });
      expect(morningStar, date).toBe(1);
      await seek(15_300);
      expect(await outlines(), date).toEqual(field);
      const lit = await paths.evaluateAll((stars) => stars
        .filter((p) => Number(getComputedStyle(p).opacity) > 0.01)
        .map((p) => p.hasAttribute("data-epiphany")));
      expect(lit, date).toEqual(octave ? [true] : []);
      if (day === 6) await capture("Epiphany at 15.3 seconds");
      await seek(DURATION.dawn - 1);
      await expect(page.locator("html")).toHaveClass(/crown-dawn/);
      await seek(DURATION.dawn);
      await crownAtRest(page);
      await expect(vault).toHaveCSS("visibility", "hidden");
      expect(await crownState(page), date).toEqual({ look: null, stored: "default", label: "Switch to Apse", pressed: "default" });
    }
  });
}

test("the selected day's season changes the colour of dawn", async ({ page }) => {
  const colours = [], origins = [], fields = [];
  for (const date of ["2026-01-14", "2026-07-13"]) {
    const seek = await holdCrown(page, "dawn", { date });
    await seek(7000);
    // Sample the same frame in one call. Compare the full cloud maps
    // without copying two large data URLs into the test trace.
    const { sky, x, cloud } = await page.evaluate(async () => {
      const source = document.querySelector(".crown-cloud").src;
      const hash = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(source));
      return {
        sky: document.querySelector(".home-vault-ground").style.backgroundImage,
        x: parseFloat(document.querySelector(".crown-gild").style.getPropertyValue("--catch-x")),
        cloud: Array.from(new Uint8Array(hash)),
      };
    });
    expect(sky).toContain("gradient");
    colours.push(sky);
    origins.push(x);
    fields.push(cloud);
  }
  expect(origins[0]).toBeGreaterThan(50);
  expect(origins[1]).toBeLessThan(50);
  expect(fields[0]).not.toEqual(fields[1]);
  expect(colours[0]).not.toEqual(colours[1]);
});

test("the crown's button is the card's last control, a 44px target clear of the date, named for what it does", async ({ page }) => {
  for (const [width, height] of [[390, 844], [320, 568], [1280, 800]]) {
    await page.setViewportSize({ width, height });
    const tap = await openCrown(page);
    const box = await tap.boundingBox();
    expect(Math.min(box.width, box.height), `${width}x${height}`).toBeGreaterThanOrEqual(44);
    const date = await page.locator(".home-date-link").boundingBox();
    expect(box.y + box.height, `${width}x${height}: clear of the date's tap box`).toBeLessThanOrEqual(date.y + 0.5);
    // Over the roundel it stands for.
    const crown = await page.locator(".home-crown").boundingBox();
    expect(Math.abs(box.x + box.width / 2 - (crown.x + crown.width / 2)), `${width}x${height}`).toBeLessThan(1);
    expect(await page.evaluate(() => {
      const controls = Array.from(document.querySelectorAll(".home-hero a[href], .home-hero button, .home-hero summary")).filter((el) => el.getClientRects().length);
      return controls[controls.length - 1].className;
    }), `${width}x${height}`).toBe("home-crown-tap");
  }
});

for (const theme of ["light", "dark"]) {
  test(`print removes wall material and uses white paper in ${theme}`, async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 900 });
    // Home stands for the threshold pages that share its print rules; the
    // ordo adds its sticky heading, usage its own print sheet, and the hour
    // its softened prayer band.
    for (const path of [`/?date=${testDate}`, "/calendar/2026/03", "/admin/usage?days=7", `/lauds/${testDate}`]) {
      await openDatedPage(page, path, theme);
      await page.emulateMedia({ media: "print" });
      const paper = await page.evaluate(() => {
        const heading = document.querySelector(".month h2");
        return {
          wall: getComputedStyle(document.documentElement, "::before").content,
          background: getComputedStyle(document.documentElement).backgroundColor,
          headingImage: heading ? getComputedStyle(heading).backgroundImage : "none",
          band: getComputedStyle(document.body, "::before").content,
        };
      });
      expect(paper, path).toEqual({ wall: "none", background: "rgb(255, 255, 255)", headingImage: "none", band: "none" });
      await page.emulateMedia({ media: "screen" });
    }
  });
}

test("the frontispiece holds its width whatever the day is called", async ({ page }) => {
  // body is a column flex container, and an auto cross-axis margin suppresses
  // flex stretch — so main needs an explicit width:100% or it becomes
  // shrink-to-fit and the measure caps nothing. Prose hides that (a
  // paragraph's max-content exceeds the cap anyway); the frontispiece does
  // not, and the card collapsed to the width of the day's feast name.
  const days = [
    "2026-08-10", // "St. Lawrence, Martyr"
    "2026-07-13", // no feast name at all
    "2026-11-03", // "Day III within the Octave of All Saints"
  ];
  for (const width of [1280, 1920]) {
    await page.setViewportSize({ width, height: 1000 });
    const widths = [];
    for (const date of days) {
      await openDatedPage(page, `/?date=${date}`);
      widths.push(
        await page.evaluate(() =>
          Math.round(document.querySelector(".home-hero").getBoundingClientRect().width),
        ),
      );
    }
    expect(new Set(widths).size).toBe(1);
    // And it is the declared measure, not whatever the content happened to
    // need: the landscape lancet's 37.5rem, scaled by the niche's zoom.
    const zoom = await page.evaluate(() => {
      const hero = document.querySelector(".home-hero");
      return hero.getBoundingClientRect().width / hero.offsetWidth;
    });
    expect(Math.abs(widths[0] - 37.5 * 16 * zoom)).toBeLessThanOrEqual(1);
  }
});

// The Apse vault paints --ornament through an SVG star-tile mask. Nave leaves
// the tile off and the ink transparent, so a field paints stars only when it
// has both. Takes { mask, ink } read from a computed style.
function vaultPaints({ mask, ink }) {
  const transparent = /^transparent$|^rgba\(\d+, \d+, \d+, 0\)$/.test(String(ink));
  return String(mask).includes("ornaments/vault.svg") && !transparent;
}

// The Nave's wall is powdered with rosettes through the same fields, in the
// lining thinned almost to the ground (a color() with a small alpha). A
// field powders only when it has the rosette tile and some ink.
function powderPaints({ mask, ink }) {
  const transparent = /^transparent$|^rgba\(\d+, \d+, \d+, 0\)$|\/ 0\)$/.test(String(ink));
  return String(mask).includes("ornaments/powder.svg") && !transparent;
}

// Multi-layer backgrounds serialize each layer's position/size (Chromium:
// "50% 0%, 50% 0%, …"). Engines also differ on keywords vs percentages.
// Compare every layer's components rather than the full string.
function phaseLayers(phase) {
  return String(phase)
    .split(",")
    .map((s) => s.replace(/\s+/g, " ").trim().toLowerCase())
    .filter(Boolean);
}

function isTopCenterLayer(p) {
  return (
    p === "50% 0%" ||
    p === "50% 0" ||
    p === "center top" ||
    p === "top center" ||
    p === "50% top" ||
    p === "center 0%" ||
    p === "center 0"
  );
}

function isTopCenterPhase(phase) {
  const layers = phaseLayers(phase);
  return layers.length > 0 && layers.every(isTopCenterLayer);
}

function tileEdgePx(size) {
  // Take the first layer; all vault layers share one tile.
  const first = String(size).split(",")[0].trim();
  const m = first.match(/([\d.]+)px(?:\s+([\d.]+)px)?/);
  if (!m) return null;
  return { w: parseFloat(m[1]), h: parseFloat(m[2] || m[1]) };
}

test("the mobile home vault is one stable full-page layer without scroll", { tag: "@webkit" }, async ({
  page,
}) => {
  const read = async ({ width = 390, height, theme, scheme, asToday = false, date = testDate }) => {
    const context = await page.context().browser().newContext({
      viewport: { width, height },
      isMobile: true,
      hasTouch: true,
      colorScheme: scheme,
    });
    const sheet = await context.newPage();
    if (theme) await sheet.addInitScript((t) => localStorage.setItem("office-theme", t), theme);
    await sheet.goto(`/?date=${date}`);
    const seen = await sheet.evaluate((asToday) => {
      // The fixed test day is historical, so the server adds the recovery
      // line that local today's home never carries; drop it to measure the
      // layout a reader sees on the day itself.
      if (asToday) document.querySelectorAll(".not-today-notice").forEach((notice) => notice.remove());
      const field = getComputedStyle(document.body, "::before");
      const footerElement = document.querySelector("footer");
      // The pointed head's halo is a filter on its outer courses.
      const halo = getComputedStyle(document.querySelector(".home-arch"));
      return {
        stars: { mask: field.maskImage || field.webkitMaskImage, ink: field.backgroundColor },
        position: field.position,
        tileSize: field.maskSize || field.webkitMaskSize,
        phase: field.maskPosition || field.webkitMaskPosition,
        // The phone's home carries no colophon; the wide home keeps it.
        footerShown: getComputedStyle(footerElement).display !== "none",
        // Probe the night token rather than hard-coding #121c28 — the halo must
        // use whatever --bg is, not a particular hex.
        pageBg: getComputedStyle(document.documentElement).backgroundColor,
        cardHalo: halo.filter,
        scrolls: document.documentElement.scrollHeight > window.innerHeight + 1,
        scrollHeight: document.documentElement.scrollHeight,
      };
    }, asToday);
    await context.close();
    return seen;
  };

  const apse = await read({ height: 844, theme: "dark", scheme: "dark" });
  expect(vaultPaints(apse.stars)).toBe(true);
  expect(apse.position).toBe("fixed");
  expect(tileEdgePx(apse.tileSize)).toEqual({ w: 528, h: 528 });
  expect(isTopCenterPhase(apse.phase)).toBe(true);
  expect(apse.footerShown).toBe(false);
  expect(apse.cardHalo).toContain(apse.pageBg);
  expect(apse.scrolls).toBe(false);
  // The night carries no powdering: its field is the vault alone.
  expect(powderPaints(apse.stars)).toBe(false);

  // Nave keeps the same page geometry but paints no vault: its wall is
  // powdered with rosettes instead, in the same fixed field.
  for (const [theme, scheme] of [
    ["light", "light"],
    [null, "light"],
  ]) {
    const nave = await read({ height: 844, theme, scheme });
    expect(vaultPaints(nave.stars)).toBe(false);
    expect(powderPaints(nave.stars)).toBe(true);
    expect(nave.position).toBe("fixed");
    // The first rosette is 24px left of the tile centre. Centre the
    // rosette over the arch, leaving the second row 48px either side.
    expect(nave.phase.split(",")[0]).toMatch(/50% \+ 24px/);
    expect(nave.footerShown).toBe(false);
    expect(nave.scrolls).toBe(false);
    expect(nave.scrollHeight).toBe(apse.scrollHeight);
  }

  // Representative phone corners (short, mid, tall). Tile size and top-centre
  // origin must not depend on viewport; a full width×height matrix is CI cost
  // without extra signal once those two invariants hold.
  for (const [width, height] of [
    [320, 667],
    [390, 844],
    [430, 932],
  ]) {
    const field = await read({ width, height, theme: "dark", scheme: "dark" });
    const bare = await read({ width, height, theme: "light", scheme: "light" });
    expect(vaultPaints(field.stars)).toBe(true);
    expect(field.position).toBe("fixed");
    expect(tileEdgePx(field.tileSize)).toEqual({ w: 528, h: 528 });
    expect(isTopCenterPhase(field.phase)).toBe(true);
    expect(field.scrollHeight).toBe(bare.scrollHeight);
  }
});

// On the day itself a phone's home fits its viewport whole, every hour in
// reach without scrolling, on a 375x667 and a 390x844 screen, even on the
// year's longest headings: Gaudete with three commemorations and abstinence,
// and the octave days of Corpus Christi with three (2027-07-02 with
// abstinence, 2026-06-14 with two names on two lines). A day browsed from
// another may scroll. One phone per size, each opening every day in turn.
test("a phone's home fits its screen on the year's longest days", { tag: "@webkit" }, async ({ page }) => {
  for (const [width, height] of [[375, 667], [390, 844]]) {
    const context = await page.context().browser().newContext({
      viewport: { width, height },
      isMobile: true,
      hasTouch: true,
      colorScheme: "light",
    });
    const phone = await context.newPage();
    await phone.addInitScript(() => localStorage.setItem("office-theme", "light"));
    for (const date of [testDate, "2026-12-13", "2026-06-14", "2027-07-02"]) {
      await phone.goto(`/?date=${date}`);
      // The fixed test days are historical, so the server adds the recovery
      // line that local today's home never carries; drop it to measure the
      // layout a reader sees on the day itself.
      const scrolls = await phone.evaluate(() => {
        document.querySelectorAll(".not-today-notice").forEach((notice) => notice.remove());
        return document.documentElement.scrollHeight > window.innerHeight + 1;
      });
      expect(scrolls, `${date} at ${width}x${height}`).toBe(false);
    }
    await context.close();
  }
});

test("the mobile home vault survives browser-back viewport changes", { tag: "@webkit" }, async ({ page }) => {
  await openDatedPage(page, `/?date=${testDate}`, "dark");
  await page.locator(".pray-now").click();
  await expect(page.locator("body")).toHaveClass(/page-hour/);

  // Mobile browser chrome can shorten the effective viewport before restoring
  // a history entry. The vault must not be conditional on the 800px height the
  // home page happened to have when it was first painted.
  await page.setViewportSize({ width: 390, height: 740 });
  await page.goBack();
  await expect(page.locator("body")).toHaveClass(/page-home/);

  const field = await page.evaluate(() => {
    const style = getComputedStyle(document.body, "::before");
    return [style.content, style.maskImage || style.webkitMaskImage, style.maskPosition || style.webkitMaskPosition];
  });
  expect(field[0]).not.toBe("none");
  expect(field[1]).not.toBe("none");
  expect(isTopCenterPhase(field[2])).toBe(true);
});

test("the home vault is lit from the frontispiece in Apse only", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  const gilding = () => page.evaluate(() => getComputedStyle(document.body, "::before").backgroundImage);
  await openDatedPage(page, `/?date=${testDate}`, "dark");
  expect(await gilding()).toContain("radial-gradient");
  const field = await page.evaluate(() => {
    const style = getComputedStyle(document.body, "::before");
    return { mask: style.maskImage || style.webkitMaskImage, size: style.maskSize || style.webkitMaskSize };
  });
  expect(field.mask).toContain("leaf.webp");
  expect(field.size.startsWith("704px 704px")).toBe(true);
  await openDatedPage(page, `/?date=${testDate}`, "light");
  expect(await gilding()).toBe("none");
});

test("the inscription band carries the frontispiece heading in both themes", async ({ page }) => {
  await openDatedPage(page, `/?date=${testDate}`);

  const read = () =>
    page.evaluate(() => {
      const h = document.querySelector(".home-prayer-card h2");
      const card = document.querySelector(".home-hero");
      const hs = getComputedStyle(h);
      const hr = h.getBoundingClientRect();
      const cr = card.getBoundingClientRect();
      return {
        ground: hs.backgroundColor,
        ink: hs.color,
        // Full-bleed: the course reaches the frame, minus the card's border.
        bleed: Math.round(cr.width - hr.width) <= 4,
      };
    });

  const nave = await read();
  expect(nave.ground).not.toBe("rgba(0, 0, 0, 0)");
  expect(nave.bleed).toBe(true);

  await choosePreference(page, "Apse");
  // app.js dips the Apse vault invisible before it applies data-theme (so the
  // vault's background-image swaps while unseen instead of popping), which
  // holds this attribute back by ~100ms; the painted course then separately
  // crossfades for 200ms once it lands. toHaveAttribute retries, so it
  // covers the first wait; poll for the rendered colour below rather than
  // sampling the Nave end of that second transition on a fast single-worker
  // CI run.
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  await expect.poll(async () => (await read()).ground).not.toBe(nave.ground);
  const apse = await read();
  expect(apse.ground).not.toBe("rgba(0, 0, 0, 0)");
  expect(apse.ground).not.toBe(nave.ground);
  expect(apse.bleed).toBe(true);

  // The band must never appear on a prayer page.
  await page.goto(`/lauds/${testDate}`);
  expect(await page.locator(".elements .home-prayer-card").count()).toBe(0);
});

test("the inscription band keeps the season with the rest of the gilding", async ({ page }) => {
  // Leaf lettering is gilding, so it goes quiet in Lent, veils in Passiontide
  // and warms in Paschaltide like the ✦ and the drop caps. The timber course
  // and the rubric-red ✠ do not move — the church veils its images, not its
  // rubrics. Both themes read one pair of leaf colours, because the ground is
  // dark in each.
  for (const theme of ["light", "dark"]) {
    const ink = {};
    const ground = {};
    const cross = {};
    for (const [season, date] of [
      ["ordinary", "2026-10-07"],
      ["quiet", testDate],
      ["passiontide", "2026-04-08"],
      ["eastertide", "2026-04-20"],
    ]) {
      const context = await page.context().browser().newContext();
      const sheet = await context.newPage();
      await sheet.addInitScript((t) => localStorage.setItem("office-theme", t), theme);
      await sheet.goto(`/?date=${date}`);
      const band = await sheet.evaluate(() => {
        const style = getComputedStyle(document.querySelector(".home-prayer-card h2"));
        return { ink: style.color, ground: style.backgroundColor };
      });
      ink[season] = band.ink;
      ground[season] = band.ground;
      await sheet.goto(`/vespers/${date}`);
      cross[season] = await sheet.locator(".cross").first().evaluate((node) => getComputedStyle(node).color);
      await context.close();
    }
    expect(new Set([ink.ordinary, ink.quiet, ink.passiontide, ink.eastertide]).size).toBe(4);
    for (const season of ["quiet", "passiontide", "eastertide"]) {
      expect(ground[season]).toBe(ground.ordinary);
      expect(cross[season]).toBe(cross.ordinary);
    }
  }
});

test("the hours' sun and moon and the Apse's gilt tituli keep the season", async ({ page }) => {
  // The sun and moon are images, and Apse's tituli are gilt, so they go
  // quiet, veil and warm with the drop caps. Nave's tituli are painted red
  // ochre and stay; Apse's moon is silver and keeps its own ink at Eastertide.
  const ink = {};
  for (const theme of ["light", "dark"]) {
    for (const [season, date] of [["ordinary", "2026-10-07"], ["quiet", "2026-03-24"], ["passiontide", "2026-04-08"], ["eastertide", "2026-04-20"]]) {
      const context = await page.context().browser().newContext();
      const sheet = await context.newPage();
      await sheet.addInitScript((t) => localStorage.setItem("office-theme", t), theme);
      const sign = async () => sheet.locator(".hour-header .ornament-headpiece > span[data-sign]")
        .evaluate((node) => getComputedStyle(node).backgroundColor);
      await sheet.goto(`/lauds/${date}`);
      const sun = await sign();
      const titulus = await sheet.locator(".antiphon em").first().evaluate((node) => getComputedStyle(node).color);
      await sheet.goto(`/vespers/${date}`);
      ink[`${theme} ${season}`] = { sun, moon: await sign(), titulus };
      await context.close();
    }
    const [ordinary, quiet, veiled, paschal] = ["ordinary", "quiet", "passiontide", "eastertide"].map((s) => ink[`${theme} ${s}`]);
    expect(new Set([ordinary.sun, quiet.sun, veiled.sun, paschal.sun]).size).toBe(4);
    expect(quiet.moon).not.toBe(ordinary.moon);
    expect(veiled.moon).not.toBe(ordinary.moon);
    if (theme === "dark") {
      expect(paschal.moon).toBe(ordinary.moon);
      expect(new Set([ordinary.titulus, quiet.titulus, veiled.titulus, paschal.titulus]).size).toBe(4);
    } else {
      expect(paschal.moon).not.toBe(ordinary.moon);
      for (const s of [quiet, veiled, paschal]) expect(s.titulus).toBe(ordinary.titulus);
    }
  }
});

test("a bare hour sets its capitals in the muted ink, puts out its sun, and darkens the Apse vault under the veil", { tag: "@webkit" }, async ({ page }) => {
  // The Triduum's hours and the Office of the Dead are said without hymn or
  // Gloria Patri, and the page takes off its leaf with them (hour-bare): the
  // drop caps are set in --muted rather than the gilding, the headpiece
  // carries no sun or moon and the title's rule closes over its place (the
  // little hours keep their cross), and on the Apse a veiled bare hour's
  // vault has no stars — the Triduum's, not All Souls', whose stars stay.
  const rgb = (hex) => {
    const n = parseInt(hex.slice(1), 16);
    return `rgb(${n >> 16}, ${(n >> 8) & 255}, ${n & 255})`;
  };
  const read = async (path, theme) => {
    await openDatedPage(page, path, theme);
    return page.evaluate(() => {
      const body = getComputedStyle(document.body);
      const head = document.querySelector(".hour-header");
      const sign = head.querySelector(".ornament-headpiece > span[data-sign]");
      const cross = head.querySelector(".ornament-headpiece > span:not([data-sign])");
      return {
        bare: document.body.classList.contains("hour-bare"),
        cap: getComputedStyle(document.querySelector(".psalm-verses .verse:first-child"), "::first-letter").color,
        muted: body.getPropertyValue("--muted").trim(),
        ornament: body.getPropertyValue("--ornament").trim(),
        sign: sign && getComputedStyle(sign).display,
        cross: cross && getComputedStyle(cross).display,
        rule: getComputedStyle(head).getPropertyValue("--title-rule-break").trim(),
        vault: body.getPropertyValue("--apse-vault").trim(),
        // The ending's field: home's sky tile by night, the powdering by day.
        field: getComputedStyle(document.querySelector(".hour-epilogue"), "::before").maskImage,
        // What the ending's two fields paint: under the veil by night, nothing at all.
        fieldInks: [
          getComputedStyle(document.querySelector(".hour-epilogue"), "::before").backgroundColor,
          getComputedStyle(document.querySelector("footer"), "::after").backgroundColor,
        ],
      };
    });
  };
  for (const theme of ["light", "dark"]) {
    const goodFriday = await read("/lauds/2026-04-10", theme);
    expect(goodFriday.bare).toBe(true);
    expect(goodFriday.cap).toBe(rgb(goodFriday.muted));
    expect(goodFriday.sign).toBe("none");
    expect(goodFriday.rule).toBe("0px");
    expect(goodFriday.vault).toBe("none");
    expect(goodFriday.field.includes("sky-tile.svg")).toBe(false);
    const clear = (ink) => ink === "transparent" || /rgba\(.*,\s*0\)$|\/ 0\)$/.test(ink);
    if (theme === "dark") for (const ink of goodFriday.fieldInks) expect(clear(ink), ink).toBe(true);
    // Prime keeps its cross, and the rule its break.
    const prime = await read("/prime/2026-04-10", theme);
    expect(prime.bare).toBe(true);
    expect(prime.cross).not.toBe("none");
    expect(prime.rule).not.toBe("0px");
    if (theme === "dark") for (const ink of prime.fieldInks) expect(clear(ink), ink).toBe(true);
    // All Souls is bare without the veil: the Apse's stars stay gold.
    const allSouls = await read("/lauds/2026-11-02", theme);
    expect(allSouls.bare).toBe(true);
    expect(allSouls.cap).toBe(rgb(allSouls.muted));
    expect(allSouls.sign).toBe("none");
    expect(allSouls.vault === "none").toBe(theme === "light");
    // A Lenten feria keeps its leaf, quiet; Holy Saturday's Vespers is Easter's.
    for (const path of ["/lauds/2026-03-11", "/vespers/2026-04-11"]) {
      const lit = await read(path, theme);
      expect(lit.bare).toBe(false);
      expect(lit.cap).toBe(rgb(lit.ornament));
      expect(lit.sign).not.toBe("none");
      expect(lit.rule).toBe("1.25rem");
      expect(lit.vault === "none").toBe(theme === "light");
      expect(lit.field.includes(theme === "light" ? "powder.svg" : "sky-tile.svg")).toBe(true);
    }
  }
});

test("Vespers of the Dead on the eve of All Souls goes bare where it begins", async ({ page }) => {
  // Diurnal pp. 641–642: Vespers of All Saints keep their gilding and frame;
  // from "Vespers of the Dead" (section-bare) the caps take the muted ink.
  const rgb = (hex) => {
    const n = parseInt(hex.slice(1), 16);
    return `rgb(${n >> 16}, ${(n >> 8) & 255}, ${n & 255})`;
  };
  for (const theme of ["light", "dark"]) {
    await openDatedPage(page, "/vespers/2026-11-01", theme);
    const got = await page.evaluate(() => {
      const body = getComputedStyle(document.body);
      const heading = document.querySelector(".elements > .section-heading.section-bare");
      const verses = [...document.querySelectorAll(".psalm-verses .verse:first-child")];
      const after = (v) => heading.compareDocumentPosition(v) & Node.DOCUMENT_POSITION_FOLLOWING;
      const cap = (v) => getComputedStyle(v, "::first-letter").color;
      return {
        bare: document.body.classList.contains("hour-bare"),
        heading: heading && heading.textContent,
        before: verses.filter((v) => !after(v)).map(cap),
        within: verses.filter(after).map(cap),
        muted: body.getPropertyValue("--muted").trim(),
        ornament: body.getPropertyValue("--ornament").trim(),
      };
    });
    expect(got.bare).toBe(false);
    expect(got.heading.replace(/\u00a0/g, " ")).toBe("Vespers of the Dead");
    expect(got.before.length).toBeGreaterThan(0);
    expect(got.within.length).toBe(6); // five psalms and the Magnificat
    expect(got.before.every((c) => c === rgb(got.ornament))).toBe(true);
    expect(got.within.every((c) => c === rgb(got.muted))).toBe(true);
  }
});

test("the Apse lifts the hour's colour band as home lifts its card, and home spaces its fasting badges", async ({ page }) => {
  const band = async (path, theme) => {
    await openDatedPage(page, path, theme);
    return page.locator(".color-band").evaluate((node) => getComputedStyle(node).backgroundColor);
  };
  // Violet (an Ember day) and red (an Ember day in Pentecost) sink into the night unlifted.
  expect(await band("/lauds/2026-09-16", "light")).toBe("rgb(106, 58, 138)");
  expect(await band("/lauds/2026-09-16", "dark")).toBe("rgb(141, 98, 173)");
  expect(await band("/lauds/2026-06-03", "light")).toBe("rgb(176, 42, 36)");
  expect(await band("/lauds/2026-06-03", "dark")).toBe("rgb(201, 80, 63)");
  // White is the vestment's linen in both themes.
  expect(await band("/lauds/2026-12-25", "dark")).toBe("rgb(232, 224, 204)");
  // Ash Wednesday's two badges stand a space apart.
  await openDatedPage(page, "/?date=2026-02-25");
  expect(await page.locator(".penitential").evaluate((node) => node.textContent.trim().replace(/\s+/g, " "))).toBe("Fasting Abstinence");
});
