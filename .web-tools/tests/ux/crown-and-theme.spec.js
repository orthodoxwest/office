import fs from "node:fs";
import { expect, test } from "@playwright/test";
import { LAST as CROWN_LAST, LINGER, LINGER_RAMP, LINGER_SPAN, PACE as CROWN_PACE, centile, contrast, holdCrown, lumas, mean, pixels, seekCrown } from "../crown-play.js";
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
  // Shown once its play is set up, in idle time after load.
  await expect(tap).toBeVisible();
  return tap;
}

// The cross's middle: while the play's stills are up the browser gives every
// pointer to the root, so a tap then is made at a point, as a finger's is.
async function crownPoint(page) {
  const box = await page.locator(".home-crown-tap").boundingBox();
  return [box.x + box.width / 2, box.y + box.height / 2];
}

// The play itself, not one of its fallbacks: a browser that took the plain
// crossfade, or dropped the stills early, says why on the root.
async function crownPlayed(page) {
  expect(await page.evaluate(() => [document.documentElement.getAttribute("data-crown-plain"), document.documentElement.getAttribute("data-crown-early")])).toEqual([null, null]);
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

test("a tap on home's crown turns the look over, and the tap back restores the reader's choice", { tag: "@webkit" }, async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "no-preference", colorScheme: "light" });
  // Default on a light device: the tap turns to Apse and saves it; the tap
  // back is Default again, not Nave.
  let tap = await openCrown(page);
  await expect(tap).toHaveAttribute("aria-label", "Switch to Apse");
  // The stars come by a fetch and are set in the vault by day too (hidden),
  // which WebKit may finish after the button shows: the page as it loaded
  // is the page with them.
  await expect(page.locator(".home-hero")).toHaveAttribute("data-stars", /^\d+$/);
  const atRest = await page.evaluate(() => document.body.outerHTML);
  await tap.click();
  await expect(page.locator(".home-hero")).toHaveClass(/crown-on/);
  await crownAtRest(page);
  await crownPlayed(page);
  expect(await crownState(page)).toEqual({ look: "dark", stored: "dark", label: "Switch to Nave", pressed: "dark" });
  await tap.click();
  await crownAtRest(page);
  expect(await crownState(page)).toEqual({ look: null, stored: "default", label: "Switch to Apse", pressed: "default" });
  // The settled page is the page as it loaded: nothing of the play is left.
  expect(await page.evaluate(() => document.body.outerHTML)).toBe(atRest);
  expect(await page.evaluate(() => [document.documentElement.getAttribute("style"), document.getAnimations().length])).toEqual([null, 0]);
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

// The play's clock slows through its linger (the sky's coloured light), every
// part together, and keeps its pace on either side; the page's own timers keep
// time with it. Measured on the running play, not a held one.
for (const dir of ["dusk", "dawn"]) {
  test(`the crown's ${dir} lingers on the coloured light, every part together`, async ({ page }) => {
    test.setTimeout(60_000);
    const dark = dir === "dusk";
    await page.emulateMedia({ reducedMotion: "no-preference", colorScheme: "light" });
    await openCrown(page, { stored: dark ? null : "dark", hurry: false });
    const [x, y] = await crownPoint(page);
    const [a, len] = LINGER_SPAN[dir];
    const slow = Math.round(1000 / LINGER) / 1000;
    const state = () => page.evaluate(() => {
      const anims = document.getAnimations()
        .filter((an) => (an.animationName || "").startsWith("crown-") || String(an.effect?.pseudoElement || "").startsWith("::view-transition"))
        .filter((an) => an.playState !== "finished");
      return {
        vt: anims.some((an) => String(an.effect?.pseudoElement || "").startsWith("::view-transition")),
        rates: [...new Set(anims.map((an) => Math.round(an.playbackRate * 1000) / 1000))],
      };
    });
    await page.mouse.click(x, y);
    await crownPlayed(page);
    // Both directions ease into the linger after the stills are made.
    // Each ramp takes the mean of the ordinary and slow durations.
    const plateau = CROWN_PACE * (len - 2 * LINGER_RAMP) * LINGER;
    const ramp = CROWN_PACE * LINGER_RAMP * (1 + LINGER) / 2;
    await expect.poll(state, { timeout: 20_000, intervals: [100] }).toEqual({ vt: true, rates: [slow] });
    const lingering = Date.now();
    await expect.poll(() => state().then((s) => s.rates), { timeout: plateau + ramp + 6000, intervals: [100] }).toEqual([1]);
    expect(Date.now() - lingering).toBeGreaterThan((plateau + ramp) * 0.75);
    await crownAtRest(page);
    const remaining = (dark ? 4150 : 3750) + 100 - (a + len);
    expect(Date.now() - lingering).toBeLessThan(plateau + ramp + CROWN_PACE * remaining + 4000);
  });
}

// The page keeps answering through the whole play. WebKit stalled for
// seconds (no script, timer or frame) while the new page's still stood at
// an opacity of exactly 0 waiting for its glow (#923); the glow starts from a
// thousandth instead. The watch starts once the transition's parts are up:
// making the stills at the turn holds the page too, for a few hundred ms
// alone and two or three seconds on a loaded runner, and that is the
// browser's capture, not the stall.
for (const dir of ["dusk", "dawn"]) {
  test(`the page keeps answering through the crown's ${dir}`, { tag: "@webkit" }, async ({ page }) => {
    test.setTimeout(60_000);
    await page.emulateMedia({ reducedMotion: "no-preference", colorScheme: "light" });
    await openCrown(page, { stored: dir === "dusk" ? null : "dark", hurry: false });
    const [x, y] = await crownPoint(page);
    await page.evaluate(() => {
      window.__gap = 0;
      window.__watched = false;
      const up = () => document.getAnimations().some((a) => String(a.effect?.pseudoElement || "").startsWith("::view-transition") && a.playState === "running");
      let last;
      let watching = false;
      const ch = new MessageChannel();
      ch.port1.onmessage = () => {
        if (watching) {
          const now = performance.now();
          window.__gap = Math.max(window.__gap, now - last);
          // Stop once the view transition ends so post-play teardown/scheduling
          // cannot pollute the transition gap (#964).
          if (!document.documentElement.classList.contains("crown-vt")) return;
          last = now;
        } else if (up()) {
          // getAnimations() can wait on WebKit's capture of the stills.
          // Start timing after it confirms that the parts are running.
          watching = window.__watched = true;
          last = performance.now();
        }
        setTimeout(() => ch.port2.postMessage(0), 20);
      };
      ch.port2.postMessage(0);
    });
    await page.mouse.click(x, y);
    await crownPlayed(page);
    await crownAtRest(page);
    const { gap, watched } = await page.evaluate(() => ({ gap: window.__gap, watched: window.__watched }));
    // The watch saw the transition's parts running …
    expect(watched).toBe(true);
    // … and the page never stood still for seconds under them.
    expect(gap).toBeLessThan(2000);
  });
}

test("a second tap while the crown plays is kept and plays the way back", async ({ page }) => {
  // A whole dusk and a whole dawn, unhurried.
  test.setTimeout(60_000);
  await page.emulateMedia({ reducedMotion: "no-preference", colorScheme: "light" });
  await openCrown(page, { hurry: false });
  const [x, y] = await crownPoint(page);
  await page.mouse.click(x, y);
  await expect(page.locator("html")).toHaveClass(/crown-new/);
  await page.waitForTimeout(900);
  await crownPlayed(page);
  await page.mouse.click(x, y);
  // The play carries on: the look has turned and is not cut short.
  expect((await crownState(page)).stored).toBe("dark");
  await expect(page.locator(".home-hero")).toHaveClass(/crown-dawn/, { timeout: 15_000 });
  await crownAtRest(page);
  expect(await crownState(page)).toEqual({ look: null, stored: "default", label: "Switch to Apse", pressed: "default" });
});

test("Pray tapped while the crown plays opens the hour at once", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "no-preference", colorScheme: "light" });
  await openCrown(page, { hurry: false });
  const href = await page.locator(".pray-now").getAttribute("href");
  const pray = await page.locator(".pray-now").boundingBox();
  const [x, y] = await crownPoint(page);
  await page.mouse.click(x, y);
  await expect(page.locator("html")).toHaveClass(/crown-new/);
  await page.waitForTimeout(600);
  await page.mouse.click(pray.x + pray.width / 2, pray.y + pray.height / 2);
  await page.waitForURL((url) => url.pathname === href);
  // The choice was saved at the tap: the hour opens in the look it turned to.
  expect(await page.evaluate(() => [localStorage.getItem("office-theme"), document.documentElement.getAttribute("data-theme")])).toEqual(["dark", "dark"]);
});

test("the crown plays nothing for a reader who asked for stillness or contrast, on a black day, or under forced colours", async ({ page }) => {
  for (const [name, media, date] of [
    ["reduced motion", { reducedMotion: "reduce" }, testDate],
    ["more contrast", { contrast: "more" }, testDate],
    ["All Souls", {}, "2026-11-02"],
  ]) {
    await page.emulateMedia({ reducedMotion: "no-preference", contrast: "no-preference", forcedColors: "none", colorScheme: "light", ...media });
    await page.evaluate(() => { try { localStorage.clear(); sessionStorage.clear(); } catch { /* no page yet */ } });
    const tap = await openCrown(page, { date });
    await page.evaluate(() => {
      window.crownClasses = [];
      const note = () => window.crownClasses.push(document.documentElement.className + " / " + document.querySelector(".home-hero").className);
      new MutationObserver(note).observe(document.documentElement, { attributes: true, attributeFilter: ["class"] });
      new MutationObserver(note).observe(document.querySelector(".home-hero"), { attributes: true, attributeFilter: ["class"] });
    });
    await tap.click();
    await expect(page.locator("html"), name).toHaveAttribute("data-theme", "dark");
    await crownAtRest(page);
    // The Menu's own change, and none of the play's classes on the way.
    expect(await page.evaluate(() => window.crownClasses.filter((c) => /crown-/.test(c))), name).toEqual([]);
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

test("the crown makes the Menu's change in an Android app's own browser, whose stills go missing", async ({ browser, baseURL }) => {
  const context = await browser.newContext({
    baseURL,
    userAgent: "Mozilla/5.0 (Linux; Android 10; K; wv) AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/157.0.0.0 Mobile Safari/537.36",
  });
  try {
    const page = await context.newPage();
    const tap = await openCrown(page);
    await page.evaluate(() => {
      window.crownClasses = [];
      new MutationObserver(() => window.crownClasses.push(document.documentElement.className)).observe(document.documentElement, { attributes: true, attributeFilter: ["class"] });
    });
    await tap.click();
    await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
    await crownAtRest(page);
    expect(await page.evaluate(() => window.crownClasses.filter((c) => /crown-/.test(c)))).toEqual([]);
    expect(await crownState(page)).toEqual({ look: "dark", stored: "dark", label: "Switch to Nave", pressed: "dark" });
  } finally { await context.close(); }
});

// The play's light, sampled. The play is stopped and set to every twentieth
// of a second of its timetable (crown-play.js), and at each the picture is
// read in three places: the head of the arch, the foot of the wall, and the
// card under the frieze (its ground, and the ink on it). What these hold:
// the light travels one way (dawn's first light once stepped back at the
// turn), no place leaps between two neighbouring moments (the arch once
// jumped), nothing starts with a kick, and the hours' names are readable
// but for the moment their ink changes hands. The bounds are today's
// figures and half as much again, or more (in 0-255 levels: `back` the
// furthest any place steps against its travel, `step` the most between two
// moments, `kick` the most a step differs from the one before; `faint` the
// moments, of some sixty, at which the ink stands under 2:1).
// (The page's act is a sixth shorter since the page began to turn with the
// front: dusk's stars kindle closer together, and their light lifts the
// arch a little against the night (5.06); dawn's card takes larger steps
// (14.0, and a turn of 4.7 between them). The bounds follow, half as much
// again.)
const CROWN_LIGHT = {
  dusk: { arch: { back: 7.5, step: 24, kick: 8 }, wall: { back: 2, step: 12, kick: 4 }, card: { back: 2, step: 12, kick: 4 }, faint: 5, after: 3.5 },
  dawn: { arch: { back: 5, step: 24, kick: 7 }, wall: { back: 5, step: 22, kick: 7 }, card: { back: 2, step: 21, kick: 7 }, faint: 6, after: 3.5 },
};
// WebKit's figures, by the same rule from its own CI crown-light.json
// attachments (master runs 44796624197 and 44778557572, identical). Its
// stills and its thinner text read differently: the light takes its steps
// a little more sharply on the wall and the card, and the hand-over of the
// ink, measured by the darkest and lightest hundredth of the card, stands
// under 2:1 for 7 or 8 moments where Chromium's stands for 3.
// (dusk: arch back 1.18, wall step 15.76 and kick 2.51, card step 15.49 and
// kick 3.22, faint 7, after 3.64; dawn: arch step 16.05, wall step 24.79 and
// kick 8.35, card step 18.28 and kick 4.06, faint 8, after 2.94.)
// WebKit leaves the hours' rows blank from the turn on in this held play,
// on master too (#986), so its ink is the invitation's alone; since the
// Night band gave the rows more of the card, that reads 1.93 after dusk
// and 1.88 after dawn, under 2:1 for 20 and 23 moments. Its ink bounds are
// those figures with a fifth to spare until #986 is mended.
const CROWN_LIGHT_WEBKIT = {
  dusk: { ...CROWN_LIGHT.dusk, wall: { back: 2, step: 24, kick: 4 }, card: { back: 2, step: 23.5, kick: 5 }, faint: 24, after: 1.6 },
  dawn: { ...CROWN_LIGHT.dawn, wall: { back: 5, step: 37, kick: 12.5 }, card: { back: 2, step: 27.5, kick: 7 }, faint: 27, after: 1.6 },
};
for (const dir of ["dusk", "dawn"]) {
  test(`the crown's ${dir} moves its light one way, without a leap, and keeps the hours readable`, async ({ page }, testInfo) => {
    test.slow();
    await holdCrown(page, dir);
    // Nothing of the arch's outline is a part of the transition: a still of
    // it sits off the live one and the outline steps as the stills go.
    expect(
      await page.evaluate(() => [...document.querySelectorAll(".home-arch, .home-arch *, .home-arch-fill, .home-arch-fill *, .home-lining")].map((el) => getComputedStyle(el).viewTransitionName).filter((name) => name && name !== "none")),
    ).toEqual([]);
    const geo = await page.evaluate(() => {
      const box = (sel) => {
        const q = document.querySelector(sel).getBoundingClientRect();
        return { x: q.left, y: q.top, width: q.width, height: q.height };
      };
      return { hero: box(".home-hero"), frieze: box(".home-prayer-card > h2"), tap: box(".home-crown-tap"), W: innerWidth, H: innerHeight };
    });
    const { hero, frieze, tap, W, H } = geo;
    const under = frieze.y + frieze.height + 20;
    const boxes = {
      arch: { x: hero.x + hero.width * 0.25, y: tap.y + tap.height + 10, width: hero.width * 0.5, height: frieze.y - 40 - (tap.y + tap.height + 10) },
      wall: { x: 0, y: H - 26, width: W, height: 22 },
      card: { x: hero.x + hero.width * 0.1, y: under, width: hero.width * 0.8, height: H - 30 - under },
    };
    // Dawn's first glow is concentrated just above the frieze. Averaging
    // it into the whole arch hides a dip as the daylight overtakes it.
    const horizon = { x: frieze.x + frieze.width / 2 - 25, y: Math.floor(frieze.y) - 5, width: 50, height: 5 };
    const series = { arch: [], wall: [], card: [] }, ink = [], firstLight = [];
    for (let at = dir === "dawn" ? 350 : 700; at <= CROWN_LAST[dir]; at += 50) {
      await seekCrown(page, at);
      const img = pixels(await page.screenshot());
      const scale = img.width / W;
      if (dir === "dawn" && at <= 1250) firstLight.push(mean(lumas(img, horizon, scale)));
      if (at < 700) continue;
      series.arch.push(mean(lumas(img, boxes.arch, scale)));
      series.wall.push(mean(lumas(img, boxes.wall, scale)));
      const card = lumas(img, boxes.card, scale), ground = centile(card, 0.5);
      series.card.push(ground);
      // The ink is the darkest or the lightest of the card, whichever
      // stands further from its ground.
      ink.push(Math.max(contrast(ground, centile(card, 0.015)), contrast(ground, centile(card, 0.985))));
    }
    // (Kept with the run: the same figures every time.)
    const kept = testInfo.outputPath("crown-light.json");
    fs.writeFileSync(kept, JSON.stringify({ series, ink, firstLight }));
    await testInfo.attach("crown-light.json", { path: kept, contentType: "application/json" });
    // Every figure is measured before any is judged, and all of them are
    // named in a failure, so one run says how far each place stands from
    // its bound in this browser.
    const sign = dir === "dusk" ? -1 : 1;
    const bounds = (testInfo.project.name.includes("webkit") ? CROWN_LIGHT_WEBKIT : CROWN_LIGHT)[dir];
    const figures = {}, over = [];
    if (dir === "dawn") {
      const back = Math.max(...firstLight.map((v, i) => Math.max(...firstLight.slice(0, i + 1)) - v));
      const travel = firstLight.at(-1) - firstLight[0];
      figures.firstLight = { back, travel };
      if (back > 1.5) over.push("the first glow recedes");
      if (!(travel > 40)) over.push("the first glow falls short");
    }
    for (const [name, values] of Object.entries(series)) {
      let far = values[0], back = 0, step = 0, kick = 0;
      values.forEach((v, i) => {
        far = sign * v > sign * far ? v : far;
        back = Math.max(back, sign * (far - v));
        if (i) step = Math.max(step, Math.abs(v - values[i - 1]));
        if (i > 1) kick = Math.max(kick, Math.abs(v - 2 * values[i - 1] + values[i - 2]));
      });
      // And it has made most of its journey by the last moment asked for.
      const travel = sign * (values[values.length - 1] - values[0]);
      const bound = bounds[name];
      figures[name] = { back: +back.toFixed(2), step: +step.toFixed(2), kick: +kick.toFixed(2), travel: +travel.toFixed(1) };
      if (back > bound.back) over.push(`${name} steps back`);
      if (step > bound.step) over.push(`${name} leaps`);
      if (kick > bound.kick) over.push(`${name} kicks`);
      if (!(travel > 100)) over.push(`${name} falls short`);
    }
    const faint = ink.filter((c) => c < 2).length;
    figures.ink = { before: +ink[0].toFixed(2), after: +ink[ink.length - 1].toFixed(2), faint };
    if (!(ink[0] > 3.5)) over.push("the ink before is faint");
    if (!(ink[ink.length - 1] > bounds.after)) over.push("the ink after is faint");
    if (faint > bounds.faint) over.push("the ink is faint too long");
    expect(over, JSON.stringify(figures)).toEqual([]);
  });
}

// The first act (the cross, the light on the horizon) is held while the
// browser makes the transition's stills and goes on from where it was. It
// must be held where the glass has it, not where the page's thread last saw
// it: those animations run on the compositor, which draws on while the
// thread is busy, and held at the thread's stale time the first light
// stepped back at the turn. Here the thread is kept busy for an eighth of
// a second just before the hold, and every part must be held no earlier
// than the clock then stood.
test("the crown's first act is held at the turn where the glass has it", { tag: "@webkit" }, async ({ page }) => {
  test.setTimeout(60_000);
  await page.addInitScript(() => {
    const real = Document.prototype.getAnimations;
    Document.prototype.getAnimations = function (...args) {
      if (!document.documentElement.classList.contains("crown-vt")) return real.apply(this, args);
      Document.prototype.getAnimations = real;
      const until = performance.now() + 125;
      while (performance.now() < until) { /* busy */ }
      const list = real.apply(this, args);
      const now = performance.now();
      const seen = list
        .filter((a) => /^crown-/.test(a.animationName || "") && a.playState === "running" && typeof a.startTime === "number")
        .map((a) => ({ a, name: a.animationName, due: (now - a.startTime) * (a.playbackRate || 1) }));
      window.__crownHold = [];
      // After the hold, which is the rest of this same task.
      queueMicrotask(() => {
        window.__crownHold = seen.map((p) => ({ name: p.name, state: p.a.playState, short: p.due - p.a.currentTime }));
      });
      return list;
    };
  });
  const tap = await openCrown(page, { stored: "dark", hurry: false });
  // Three-quarter pace gives ~2.1s of first-act headroom past the turn for the
  // 125ms busy-wait on a loaded WebKit runner while keeping the full play (~11.5s)
  // well inside crownAtRest (#964).
  await page.addStyleTag({ content: ":root { --crown-k: 0.75; }" });
  await tap.click();
  await expect.poll(() => page.evaluate(() => (window.__crownHold || []).length), { timeout: 15_000 }).toBeGreaterThan(0);
  const held = await page.evaluate(() => window.__crownHold);
  for (const part of held) {
    expect(part.state, part.name).toBe("paused");
    expect(part.short, `${part.name} held behind the glass`).toBeLessThanOrEqual(1);
  }
  await crownAtRest(page);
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

  // On the day itself a phone's home fits its viewport whole, every hour in
  // reach without scrolling, on a 375x667 screen as well, even on the year's
  // longest heading (Gaudete with three commemorations and abstinence).
  for (const date of [testDate, "2026-12-13"]) {
    const small = await read({ width: 375, height: 667, theme: "light", scheme: "light", asToday: true, date });
    expect(small.scrolls).toBe(false);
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
  expect(field.mask).toContain("leaf.png");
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
    expect(got.heading).toBe("Vespers of the Dead");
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
