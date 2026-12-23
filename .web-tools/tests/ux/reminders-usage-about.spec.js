import { spawn } from "node:child_process";
import fs from "node:fs";
import net from "node:net";
import os from "node:os";
import path from "node:path";
import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";
import { testDate, violationFingerprints, openDatedPage, captureUsage } from "../helpers.js";
import { SERVER_NOW, serverDay } from "../now.js";

test("reminder choices update the subscription URL", { tag: "@webkit" }, async ({ page }) => {
  await page.goto("/reminders");

  const copy = page.getByRole("button", { name: "Copy link" });
  const subscribe = page.locator("#reminder-webcal");
  await expect(copy).toBeVisible();
  await expect(subscribe).toHaveAttribute("href", /^webcal:/);
  await expect(page.getByLabel("Time for Lauds")).toBeEnabled();
  await expect(page.getByLabel("Time for Lauds")).toHaveAttribute("required", "");
  await expect(page.getByLabel("Time for Prime")).toBeDisabled();
  await expect(page.getByLabel("Time for Prime")).not.toHaveAttribute("required");

  for (const checkbox of await page.locator('input[name="hour"]').all()) {
    await checkbox.uncheck();
  }
  await expect(copy).toBeDisabled();
  await expect(subscribe).toHaveAttribute("aria-disabled", "true");
  await expect(subscribe).not.toHaveAttribute("href");
  await expect(subscribe).toHaveAttribute("tabindex", "-1");
  await expect(page.locator("#reminder-url")).toHaveText("No hour is chosen yet.");
  await expect(page.locator("#reminder-rule")).toHaveText("No hour is chosen yet.");

  await page.locator('input[name="hour"][value="lauds"]').check();
  await expect(copy).toBeEnabled();
  await expect(subscribe).toHaveAttribute("aria-disabled", "false");
  await expect(subscribe).toHaveAttribute("href", /^webcal:/);
  await expect(subscribe).not.toHaveAttribute("tabindex");
  await expect(page.getByLabel("Time for Lauds")).toBeEnabled();
  await page.getByLabel("Time for Lauds").fill("07:30");
  await page.getByLabel("Time for Lauds").press("Tab");

  const feedURL = page.locator("#reminder-url");
  await expect(feedURL).toContainText("lauds=07%3A30");
  await expect(feedURL).toContainText("tz=America%2FNew_York");

  await page.getByLabel("Time for Lauds").fill("");
  await page.getByLabel("Time for Lauds").press("Tab");
  await expect(copy).toBeDisabled();
  await expect(subscribe).not.toHaveAttribute("href");
  await expect(feedURL).toHaveText("Choose a time for each chosen hour.");
  await expect(page.locator("#reminder-rule")).toHaveText("Choose a time for each chosen hour.");

  await page.getByLabel("Time for Lauds").fill("07:30");
  await page.getByLabel("Time for Lauds").press("Tab");
  await expect(copy).toBeEnabled();

  for (const checkbox of await page.locator('input[name="day"]').all()) {
    await checkbox.uncheck();
  }
  await expect(copy).toBeDisabled();
  await expect(subscribe).not.toHaveAttribute("href");
  await expect(feedURL).toHaveText("No day is chosen yet.");
  await expect(page.locator("#reminder-rule")).toHaveText("No day is chosen yet.");

  await page.locator('input[name="day"][value="sun"]').check();
  await expect(copy).toBeEnabled();
  await expect(subscribe).toHaveAttribute("href", /^webcal:/);
  await expect(feedURL).toContainText("days=sun");
});

test("reminder copy failure reveals the calendar address", async ({ page }) => {
  await page.addInitScript(() => {
    Object.defineProperty(navigator, "clipboard", {
      configurable: true,
      value: undefined,
    });
  });
  await page.goto("/reminders");

  await page.getByRole("button", { name: "Copy link" }).click();

  await expect(page.locator("#reminder-copy-note")).toHaveText(
    "Copy unavailable. The calendar address is shown below.",
  );
  await expect(page.locator(".reminder-address")).toHaveAttribute("open", "");
  await expect(page.locator("#reminder-url")).toBeVisible();
});

// The rule, written out: the sentences of presentation::reminders' table tests, from app.js's
// copy of the grammar and the words the page is sent.
test("the reminder rule says back the choices", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/reminders");
  const rule = page.locator("#reminder-rule");
  const said = async () => (await rule.textContent()).replace(/\u00a0/g, " ");
  const day = (name) => page.locator(".reminder-day", { hasText: name }).locator("input");
  await expect.poll(said).toBe(
    "Lauds at 6:45 AM, Vespers at 6:00 PM, and Compline at 9:00 PM, every day, ten minutes before.",
  );
  await page.locator('input[name="hour"][value="compline"]').uncheck();
  await expect.poll(said).toBe("Lauds at 6:45 AM and Vespers at 6:00 PM, every day, ten minutes before.");
  await page.locator('input[name="hour"][value="vespers"]').uncheck();
  await day("Sat").uncheck();
  await day("Sun").uncheck();
  await expect.poll(said).toBe("Lauds at 6:45 AM, on weekdays, ten minutes before.");
  await day("Sat").check();
  await day("Sun").check();
  await day("Fri").uncheck();
  await page.selectOption('select[name="alarm"]', "none");
  await expect.poll(said).toBe("Lauds at 6:45 AM, except Fridays, with no alert.");
  for (const name of ["Mon", "Tue", "Thu", "Sat"]) {
    await day(name).uncheck();
  }
  await day("Fri").check();
  await page.selectOption('select[name="alarm"]', "0");
  await expect.poll(said).toBe("Lauds at 6:45 AM, on Wednesdays, Fridays, and Sundays, at the hour.");
  await day("Wed").check();
  await day("Thu").check();
  await expect.poll(said).toBe("Lauds at 6:45 AM, except Mondays, Tuesdays, and Saturdays, at the hour.");
  for (const box of await page.locator('input[name="day"]').all()) {
    await box.uncheck();
  }
  await expect.poll(said).toBe("No day is chosen yet.");
  await page.locator('input[name="hour"][value="lauds"]').uncheck();
  await expect.poll(said).toBe("No hour or day is chosen yet.");
});

test("a tap on an unchosen hour's time chooses the hour", async ({ page }) => {
  await page.goto("/reminders");
  await expect(page.getByLabel("Time for Prime")).toBeDisabled();
  await page.locator('[data-reminder-hour="prime"] .reminder-time').click();
  await expect(page.locator('input[name="hour"][value="prime"]')).toBeChecked();
  await expect(page.getByLabel("Time for Prime")).toBeEnabled();
});

test("copying the link changes its words in place for a moment", async ({ page, context, browserName }) => {
  test.skip(browserName !== "chromium", "clipboard permissions are Chromium's");
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await page.goto("/reminders");
  const copy = page.getByRole("button", { name: "Copy link" });
  // Where the link stands on the page, whatever the scroll.
  const place = () => copy.evaluate((el) => {
    const r = el.getBoundingClientRect();
    return { x: r.x, y: r.y + window.scrollY, width: r.width, height: r.height };
  });
  await copy.scrollIntoViewIfNeeded();
  const before = await place();
  await copy.click();
  await expect(copy).toHaveClass(/is-copied/);
  await expect(page.locator("#reminder-copied")).toHaveText("Copied.");
  expect(await place()).toEqual(before);
  await expect(copy).not.toHaveClass(/is-copied/, { timeout: 4000 });
});

test("quiet mobile controls retain full thumb targets", async ({ page }) => {
  for (const [path, selectors] of [
    [
      `/?date=${testDate}`,
      [".site-brand", ".home-date-link", ".not-today-link", ".home-date-nav > summary"],
    ],
    [
      `/lauds/${testDate}`,
      [
        ".site-brand",
        ".hour-meta-date",
        ".session-prayers > summary",
        ".report-issue a:visible",
      ],
    ],
    [
      "/calendar/2026/03",
      [".year-nav a:not([hidden])", ".month-jump a", ".day-disclosures summary", ".ordo-continuation a"],
    ],
    [
      "/reminders",
      [
        ".reminder-hour-name",
        '.reminder-hour-row input[type="time"]',
        ".reminder-day",
        ".reminder-alarm select",
        ".reminder-subscribe",
        ".reminder-copy",
        ".reminder-address > summary",
        ".reminder-help > summary",
      ],
    ],
    [
      "/admin/usage?days=30",
      [
        ".usage-window a",
        ".usage-horo-stop",
        ".usage-hour-row",
        ".usage-over-time > summary",
        ".usage-day-toggle",
      ],
    ],
  ]) {
    await openDatedPage(page, path);
    for (const selector of selectors) {
      const targets = page.locator(selector);
      const count = await targets.count();
      expect(count, `${path} should expose ${selector}`).toBeGreaterThan(0);
      for (let i = 0; i < Math.min(count, 12); i++) {
        // A target whose thumb box is drawn round it (an absolute ::before, as
        // the header's links and the ordo's phone rows have) is measured by it.
        const box = await targets.nth(i).evaluate((el) => {
          const r = el.getBoundingClientRect();
          if (r.width === 0 && r.height === 0) return null;
          const b = getComputedStyle(el, "::before");
          if (b.content === "none" || b.position !== "absolute") return { width: r.width, height: r.height };
          const px = (v) => (v.endsWith("px") ? parseFloat(v) : 0);
          const width = Math.max(r.width, r.width - px(b.left) - px(b.right));
          const height = Math.max(r.height, r.height - px(b.top) - px(b.bottom));
          return { width, height };
        });
        expect(box, `${path} ${selector} should be laid out`).not.toBeNull();
        expect(box.height, `${path} ${selector} target height`).toBeGreaterThanOrEqual(44);
        expect(box.width, `${path} ${selector} target width`).toBeGreaterThanOrEqual(44);
      }
    }
  }
});

for (const { name, path, theme, knownViolations } of [
  {
    name: "home in the Nave theme",
    path: `/?date=${testDate}`,
    theme: "light",
    knownViolations: [],
  },
  {
    name: "Lauds in the Apse theme",
    path: `/lauds/${testDate}`,
    theme: "dark",
    knownViolations: [],
  },
  {
    name: "Reminders in the Apse theme",
    path: "/reminders",
    theme: "dark",
    knownViolations: [],
  },
  {
    name: "About in the Nave theme",
    path: "/about",
    theme: "light",
    knownViolations: [],
  },
  {
    name: "Usage in the Nave theme",
    path: "/admin/usage?days=30",
    theme: "light",
    knownViolations: [],
  },
  {
    name: "Usage in the Apse theme",
    path: "/admin/usage?days=30",
    theme: "dark",
    knownViolations: [],
  },
]) {
  test(`${name} stays within the accessibility baseline`, async ({ page }) => {
    await openDatedPage(page, path, theme);

    const results = await new AxeBuilder({ page })
      .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"])
      .analyze();

    expect(violationFingerprints(results)).toEqual(knownViolations);
  });
}

// Usage metrics: exercise the normal CI behavior-test entry point.

// Reporting days are Eastern. "Today" is the server's fixed day, and a test
// that counts a current page pins the browser to it (pinToday), as the beacon
// asks the browser's clock whether a page is current: neither turns at a real
// midnight between the test's reading and the page's.
const easternDay = serverDay;
const pinToday = (page) => page.clock.setFixedTime(SERVER_NOW);

// A beacon body is the page scope followed by the dimensions describing how
// that page was rendered; most of these tests care only about the scope.
const scopes = (events) => events.map(body => body.split(" ")[0]);

// Any key or pointer press engages the page. A bare Shift does so without a
// click that may land on a link (the home hour directory fills the middle of
// a phone screen) and start a navigation that races the test's next goto.
const engage = (page) => page.keyboard.press("Shift");

// A person, not the default HeadlessChrome agent the server drops as a bot.
const HUMAN_UA = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 " +
  "(KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36";

test("engaged visits to a current page send an event, passive and background ones do not", { tag: "@webkit" }, async ({ page }) => {
  await pinToday(page);
  const events = [];
  await captureUsage(page, events);

  // Rendering alone is not use: a scraper that renders and leaves must not count.
  await page.goto(`/lauds/${easternDay()}`);
  // A beacon sent at load would be on the network: wait for it to go quiet.
  await page.waitForLoadState("networkidle");
  expect(events).toEqual([]);

  // A touch is engagement.
  await page.mouse.click(200, 300);
  await expect.poll(() => events.length).toBe(1);
  expect(scopes(events)).toEqual(["lauds"]);

  // A background fetch of another hour is not a visit to it.
  await page.evaluate(async () => {
    // Drain it: an abandoned body would be cancelled by the next navigation.
    await (await fetch(`/vespers/${document.body.getAttribute("data-usage-when")}`)).text();
    document.dispatchEvent(new Event("visibilitychange"));
  });
  expect(scopes(events)).toEqual(["lauds"]);

  await page.goto(`/?date=${easternDay()}`);
  await engage(page);
  await expect.poll(() => events.length).toBe(2);
  expect(scopes(events)[1]).toBe("site");

  // The dashboard itself is never counted.
  await page.goto("/admin/usage?days=7");
  await engage(page);
  await expect(page.getByRole("heading", { name: "Usage", exact: true })).toBeVisible();
  expect(events.length).toBe(2);
});

// Matins is counted as an hour, from its unlisted preview as from the page it will have, with the
// prayer form it was read in; a past day's preview is the archive and is not.
test("the Matins preview is counted as Matins", async ({ page }) => {
  await pinToday(page);
  const events = [];
  await captureUsage(page, events);
  await page.goto(`/preview/matins/${easternDay()}`);
  await engage(page);
  await expect.poll(() => events.length).toBe(1);
  expect(scopes(events)).toEqual(["matins"]);
  expect(events[0]).toMatch(/ prayer-form:(private|deacon|priest)\b/);
  expect(events[0]).not.toMatch(/ (timely|prayed):/);
  await page.goto(`/preview/matins/${easternDay(-30)}`);
  await engage(page);
  // The press is heard at once; a beacon it sent would be on the network.
  await page.waitForLoadState("networkidle");
  expect(events.length).toBe(1);
});

test("the usage report keeps its explorer shut until it is used", async ({ page }) => {
  await page.goto("/admin/usage?days=7");
  const explorer = page.locator(".usage-over-time");
  const tab = page.locator(".usage-window a").first();
  await expect(page.locator(".usage-explorer")).toBeAttached();
  // A period's link is the period alone, so following it does not open the explorer.
  await expect(tab).toHaveAttribute("href", "?days=7");
  await expect(explorer).not.toHaveAttribute("open", "");
  // The daily table and page fit at phone, mid, and tablet widths: no sideways overflow.
  for (const width of [390, 720, 900, 950]) {
    await page.setViewportSize({ width, height: 800 });
    const [scroll, client, docScroll, docClient] = await page.locator(".usage-days").first().evaluate(table => [
      table.parentElement.scrollWidth,
      table.parentElement.clientWidth,
      document.documentElement.scrollWidth,
      document.documentElement.clientWidth,
    ]);
    expect(scroll, `daily table at ${width}px`).toBeLessThanOrEqual(client);
    expect(docScroll, `document overflow at ${width}px`).toBeLessThanOrEqual(docClient);
  }
  // Once a control is changed the choice travels with the links, and a link so made opens it.
  await explorer.locator("> summary").click();
  await page.locator("#usage-measure label", { hasText: "%" }).click();
  await expect(tab).toHaveAttribute("href", /days=7&compare=client&interval=day&measure=share/);
  await tab.click();
  await expect(explorer).toHaveAttribute("open", "");
  await expect(page.locator("#usage-measure input[value=share]")).toBeChecked();
});

test("the usage report Horologium, Chronicle pin, and daily row details work interactively", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/admin/usage?days=30");

  // Horologium keyboard navigation across stops updates the active hour and in-dome readout.
  const horo = page.locator("#usage-horologium");
  await expect(horo).toHaveAttribute("data-active", "lauds");
  const laudsStop = page.locator('.usage-horo-stop[data-hour="lauds"]');
  await laudsStop.focus();
  await page.keyboard.press("ArrowRight");
  await expect(horo).toHaveAttribute("data-active", "prime");
  await expect(page.locator("#usage-horo-readout")).toContainText("Prime");
  await page.keyboard.press("End");
  await expect(horo).toHaveAttribute("data-active", "matins");
  await expect(page.locator("#usage-horo-readout")).toContainText("Matins");

  // Chronicle SVG click pins a day and Unpin clears the pin strip.
  const chart = page.locator("#usage-chronicle-svg");
  await chart.click();
  const pinActions = page.locator("#usage-chronicle-pin-actions");
  await expect(pinActions).toBeVisible();
  await pinActions.getByRole("button", { name: "Unpin" }).click();
  await expect(pinActions).toBeHidden();

  // Tapping a date row at 390px reveals its feast & Ordo detail without overflowing the viewport.
  const firstToggle = page.locator(".usage-days tbody .usage-day-toggle").first();
  await expect(firstToggle).toHaveAttribute("aria-expanded", "false");
  await firstToggle.click();
  await expect(firstToggle).toHaveAttribute("aria-expanded", "true");
  await expect(page.locator(".usage-days tbody tr.usage-day-detail")).toBeVisible();
  const [scroll, client] = await page.locator(".usage-days").first().evaluate(
    table => [table.parentElement.scrollWidth, table.parentElement.clientWidth]
  );
  expect(scroll).toBeLessThanOrEqual(client);
  await firstToggle.click();
  await expect(firstToggle).toHaveAttribute("aria-expanded", "false");
  await expect(page.locator(".usage-days tbody tr.usage-day-detail")).toHaveCount(0);

  // Explorer series swatches toggle individual lines and Show all restores them.
  const explorer = page.locator(".usage-over-time");
  await explorer.locator("> summary").click();
  const firstSwatch = page.locator("#usage-explore-legend .usage-series-btn").first();
  await expect(firstSwatch).toHaveAttribute("aria-pressed", "true");
  await firstSwatch.click();
  await expect(firstSwatch).toHaveAttribute("aria-pressed", "false");
  await page.locator("#usage-explore-legend").getByRole("button", { name: "Show all" }).click();
  await expect(firstSwatch).toHaveAttribute("aria-pressed", "true");
});

test("the usage report prints in dark ink on white paper even from Apse", async ({ page }) => {
  await openDatedPage(page, "/admin/usage?days=30", "dark");
  await expect(page.locator(".usage-horo-stars")).toHaveCSS("display", "block");

  // US Letter printable width inside 0.9in side margins is ~643px (< 680px mobile breakpoint).
  await page.setViewportSize({ width: 643, height: 900 });
  await page.emulateMedia({ media: "print" });

  const printState = await page.evaluate(() => ({
    starsDisplay: getComputedStyle(document.querySelector(".usage-horo-stars")).display,
    bodyBg: getComputedStyle(document.body).backgroundColor,
    headlineColor: getComputedStyle(document.querySelector(".usage-headline")).color,
    wideHeaderDisplay: getComputedStyle(document.querySelector(".usage-days thead th.usage-wide")).display,
  }));
  expect(printState.starsDisplay).toBe("none");
  expect(printState.bodyBg).toBe("rgb(255, 255, 255)");
  expect(printState.headlineColor).toBe("rgb(36, 28, 23)");
  expect(printState.wideHeaderDisplay).toBe("table-cell");
});

test("the dated archive is freely readable but never counted", async ({ page }) => {
  await pinToday(page);
  const events = [];
  await captureUsage(page, events);
  // Deep past, far future, and a distant ordo year: all render, none report.
  for (const path of ["/lauds/2019-03-04", "/?date=2045-06-01", "/calendar/2050", "/vespers/2031-12-25"]) {
    await page.goto(path);
    await engage(page);
    await page.waitForLoadState("networkidle");
    await expect(page.locator("body")).toBeVisible();
  }
  expect(events).toEqual([]);

  // Yesterday and tomorrow are ordinary use, not archive.
  for (const day of [easternDay(-1), easternDay(1)]) {
    await page.goto(`/lauds/${day}`);
    await engage(page);
  }
  await expect.poll(() => events.length).toBe(2);
});

test("the current ordo page is tracked in its own column, not just the site total", async ({ page }) => {
  await pinToday(page);
  const events = [];
  await captureUsage(page, events);
  const year = Number(serverDay().slice(0, 4));
  await page.goto(`/calendar/${year}/01`);
  await engage(page);
  await expect.poll(() => events.length).toBe(1);
  expect(scopes(events)).toEqual(["ordo"]);
});

test("generating a reminder feed link is tracked separately from viewing the page", async ({ page }) => {
  const events = [];
  await captureUsage(page, events);
  // A stub so the copy actually "succeeds" without a real clipboard permission.
  await page.addInitScript(() => {
    Object.defineProperty(navigator, "clipboard", {
      configurable: true,
      value: { writeText: () => Promise.resolve() },
    });
  });
  await page.goto("/reminders");
  await engage(page);
  // Merely opening and engaging with the page reports "site", never "reminders".
  await expect.poll(() => scopes(events)).toEqual(["site"]);

  await page.getByRole("button", { name: "Copy link" }).click();
  await expect.poll(() => scopes(events)).toEqual(["site", "reminders"]);
});

// The default project emulates a phone, which is what most readers use.
test("the beacon reports the appearance the page was read in", async ({ page }) => {
  await pinToday(page);
  const events = [];
  await captureUsage(page, events);
  const read = async (label) => {
    events.length = 0;
    await page.goto(`/vespers/${easternDay()}`);
    await engage(page);
    await expect.poll(() => events.length, { message: label }).toBe(1);
    // Leave for a page that never reports before changing the device: a
    // beacon still settling would otherwise re-report in the new appearance.
    await page.goto("/privacy");
    // Whether today's Vespers has a score, and so reports chant:, is the day's.
    return events[0].replace(/ chant:\w+/, "").replace(/ timely:\w+/, "");
  };

  // Device appearance, no stored choice: what is on screen is what counts.
  expect(await read("light phone")).toBe("vespers appearance:nave screen:mobile prayer-form:private visit:first client:browser week:first month:first version:2 tenure:week");
  await page.emulateMedia({ colorScheme: "dark" });
  expect(await read("dark phone")).toBe("vespers appearance:apse screen:mobile prayer-form:private visit:first client:browser week:first month:first version:2 tenure:week");

  // An explicit choice overrides the device, so someone reading the Nave on a
  // dark-mode phone counts as Nave.
  await page.evaluate(() => localStorage.setItem("office-theme", "light"));
  expect(await read("chosen Nave on a dark phone")).toBe("vespers appearance:nave screen:mobile prayer-form:private visit:first client:browser week:first month:first version:2 tenure:week");
  await page.evaluate(() => localStorage.removeItem("office-theme"));
});

test("the installed web app reports itself apart from a browser tab", async ({ page }) => {
  await pinToday(page);
  const events = [];
  await captureUsage(page, events);
  // Safari's home-screen app says so on navigator; others match display-mode: standalone.
  await page.addInitScript(() => Object.defineProperty(navigator, "standalone", { configurable: true, value: true }));
  await page.goto(`/?date=${easternDay()}`);
  await engage(page);
  await expect.poll(() => events.length).toBe(1);
  expect(events[0]).toBe("site appearance:nave screen:mobile visit:first client:pwa week:first month:first version:2 tenure:week");
});

// The device keeps only the day it first opened the Office; the beacon says first or returning.
test("a browser is new on the day it first opens the Office and returning after", { tag: "@webkit" }, async ({ page }) => {
  // A fixed day: run across a real midnight, the first day would turn returning between visits.
  await page.clock.setFixedTime(new Date("2026-03-18T12:00:00-04:00"));
  const events = [];
  await captureUsage(page, events);
  const visit = async () => {
    events.length = 0;
    await page.goto("/?date=2026-03-18");
    await engage(page);
    await expect.poll(() => events.length).toBe(1);
    // Leave for a page that never reports before the test changes storage: a beacon still
    // settling would otherwise report again in the words the change gives it.
    await page.goto("/privacy");
    return events[0].match(/visit:(\w+)/)[1];
  };
  // Any number of pages on the first day are new; an earlier first day is returning.
  expect(await visit()).toBe("first");
  expect(await visit()).toBe("first");
  await page.evaluate(() => localStorage.setItem("office-first-counted", "2026-01-01"));
  expect(await visit()).toBe("returning");
  // A reader from before this was counted, with a saved setting, is not mistaken for a new one.
  await page.evaluate(() => { localStorage.clear(); localStorage.setItem("office-theme", "dark"); });
  expect(await visit()).toBe("returning");
});

// The device keeps the last two days it was counted; the beacon says only whether today opens
// its week and its month, and every beacon of such a day says so.
test("a browser opens its week and month on the first day it is counted in them", async ({ page }) => {
  const events = [];
  let online = true;
  // A fixed Wednesday, so the week began earlier in the same month, and no real midnight (or a
  // Monday's) turns the week between visits.
  const today = "2026-03-18";
  await page.clock.setFixedTime(new Date(`${today}T12:00:00-04:00`));
  await captureUsage(page, events, () => (online ? 204 : 503));
  const visit = async () => {
    events.length = 0;
    await page.goto(`/?date=${today}`);
    await engage(page);
    await expect.poll(() => events.length).toBe(1);
    return events[0].match(/week:\w+ month:\w+/)[0];
  };
  const kept = () => page.evaluate(() => [localStorage.getItem("office-counted"), localStorage.getItem("office-counted-before")]);
  // A beacon the server did not count opens nothing.
  online = false;
  expect(await visit()).toBe("week:first month:first");
  expect(await kept()).toEqual([null, null]);
  online = true;
  expect(await visit()).toBe("week:first month:first");
  await expect.poll(kept).toEqual([today, null]);
  expect(await visit()).toBe("week:first month:first");
  // Counted on an earlier day of this week and month: again in both.
  const monday = new Date(`${today}T12:00:00Z`);
  monday.setUTCDate(monday.getUTCDate() - (monday.getUTCDay() + 6) % 7);
  const weekStart = monday.toISOString().slice(0, 10);
  // Leave for a page that never reports before changing the kept days: the last visit's beacon,
  // still settling, would otherwise report again in the words the change gives it.
  const earlier = async (day) => {
    await page.goto("/privacy");
    await page.evaluate((d) => { localStorage.setItem("office-counted", d); localStorage.removeItem("office-counted-before"); }, day);
  };
  await earlier(weekStart);
  expect(await visit()).toBe("week:again month:again");
  await expect.poll(kept).toEqual([today, weekStart]);
  expect(await visit()).toBe("week:again month:again");
  // Last counted a year ago: a new week and a new month.
  await earlier(`${Number(today.slice(0, 4)) - 1}${today.slice(4)}`.replace(/-02-29$/, "-02-28"));
  expect(await visit()).toBe("week:first month:first");
});

// How a reader keeps the hours, in buckets: how long ago the Office was first opened here, an
// hour opened in its time and marked prayed, and an hour whose beacon failed, said next time.
test("the beacon says how a reader keeps the hours", { tag: "@webkit" }, async ({ page }) => {
  const events = [];
  let online = true;
  await captureUsage(page, events, () => (online ? 204 : 503));
  // Half past six in the evening in New York (half past seven in summer): Vespers' time.
  const today = easternDay();
  await page.clock.setFixedTime(new Date(`${today}T18:30:00-05:00`));
  await page.goto(`/vespers/${today}`);
  await engage(page);
  await expect.poll(() => events.length).toBe(1);
  expect(events[0]).toMatch(/ version:2 tenure:week timely:vespers(?: |$)/);
  expect(events[0]).not.toContain("prayed:");
  // Marked prayed: said at once.
  await page.evaluate((day) => {
    localStorage.setItem("office-prayed", JSON.stringify({ [day]: ["vespers"] }));
    window.dispatchEvent(new Event("officeprayed"));
  }, today);
  await expect.poll(() => events.length).toBe(2);
  expect(events[1]).toMatch(/ timely:vespers prayed:vespers(?: |$)/);
  // The network lost on an hour already counted: nothing went unreported. The browser says
  // it is offline without Playwright's emulated outage, which intercepts the page's network
  // and can fail the next navigation in WebKit (#924).
  await page.evaluate(() => Object.defineProperty(navigator, "onLine", { configurable: true, get: () => false }));
  // The pageshow listener reads navigator.onLine and keeps the miss in storage there and then.
  await page.evaluate(() => window.dispatchEvent(new Event("pageshow")));
  expect(await page.evaluate(() => localStorage.getItem("office-offline"))).toBe(null);
  expect(events.length).toBe(2);
  // Lauds now is out of its time; its beacon fails, and the next that arrives says so, once.
  online = false;
  await page.goto(`/lauds/${today}`);
  await engage(page);
  await expect.poll(() => events.length).toBe(3);
  expect(events[2]).not.toContain("timely:");
  await expect.poll(() => page.evaluate(() => localStorage.getItem("office-offline"))).toBe("1");
  online = true;
  await page.goto(`/?date=${today}`);
  await engage(page);
  await expect.poll(() => events.length).toBe(4);
  expect(events[3]).toMatch(/ offline:yes$/);
  await expect.poll(() => page.evaluate(() => localStorage.getItem("office-offline"))).toBe(null);
  await page.goto(`/prime/${today}`);
  await engage(page);
  await expect.poll(() => events.length).toBe(5);
  expect(events[4]).not.toContain("offline:");
});

// Home offers the introduction beside Change date for a reader's first week, in the season's
// place; after that, and for a reader from before first days were kept, About is in the menu.
test("home introduces the Office to a reader in their first week", async ({ page }) => {
  await pinToday(page);
  // Kept off the real usage store, which the deduplication test counts from in parallel.
  await captureUsage(page, []);
  const introduction = page.locator(".home-introduction");
  const home = `/?date=${easternDay()}`;
  await page.goto(home);
  await expect(introduction).toBeVisible();
  await expect(introduction).toHaveAttribute("href", "/about");
  await page.evaluate((day) => localStorage.setItem("office-first-counted", day), easternDay(-6));
  await page.goto(home);
  await expect(introduction).toBeVisible();
  // Seven whole New York days on, the week is over; a first day ahead of today never counts.
  for (const offset of [-7, 1]) {
    await page.evaluate((day) => localStorage.setItem("office-first-counted", day), easternDay(offset));
    await page.goto(home);
    await expect(introduction).toBeHidden();
  }
  await page.evaluate(() => localStorage.setItem("office-first-counted", "before"));
  await page.goto(home);
  await expect(introduction).toBeHidden();
  await page.getByText("Menu", { exact: true }).click();
  await page.getByRole("link", { name: "About", exact: true }).click();
  await expect(page).toHaveURL(/\/about$/);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("About the Office");
  await expect(page.locator(".about-hour dt a")).toHaveText(["Lauds", "Prime", "Terce", "Sext", "None", "Vespers", "Compline"]);
});

// About's table marks the hour it is now as home's directory does, and the page ends with
// home's invitation, words and link alike; both follow the clock across an office boundary.
test("About lights the hour it is now and ends with home's invitation", async ({ page }) => {
  await page.clock.install({ time: new Date("2026-03-15T16:59:00-04:00") });
  await openDatedPage(page, "/about");
  const current = page.locator(".about-hour.is-current");
  const door = page.locator(".about-door .pray-now");
  await expect(current).toHaveCount(1);
  await expect(current).toHaveAttribute("data-hour", "none");
  await expect(current.locator("dt a")).toHaveAttribute("aria-current", "time");
  await expect(door).toHaveText("Pray None");
  await expect(door).toHaveAttribute("href", "/none/2026-03-15");
  // The door comes after the last paragraph, and is home's ruled tablet.
  await expect(page.locator(".about > :last-child")).toHaveClass(/about-door/);
  await expect(door).toHaveClass(/is-ruled/);
  // A Prime gloss on one line: the seven rows stand alike.
  const heights = await page.locator(".about-hour").evaluateAll(rows => rows.map(r => Math.round(r.getBoundingClientRect().height)));
  expect(Math.max(...heights) - Math.min(...heights)).toBeLessThanOrEqual(1);

  await page.clock.fastForward("02:00");
  await expect(current).toHaveAttribute("data-hour", "vespers");
  await expect(door).toHaveText("Pray Vespers");
  await expect(page.locator('.about-hour dt a[aria-current="time"]')).toHaveCount(1);
});

test("About lights no hour from midnight to 2am, as home does", async ({ page }) => {
  await page.clock.setFixedTime(new Date("2026-03-15T01:00:00-04:00"));
  // The page as the server sent it late in the evening, opened after midnight
  // (the test server's own clock stands at SERVER_NOW, an afternoon).
  await page.route("/about", async route => {
    const response = await route.fetch();
    const body = (await response.text())
      .replace(/class="about-horologium" data-active="[^"]*" data-now="[^"]*"/, 'class="about-horologium" data-active="compline" data-now="compline"')
      .replace(/<span class="about-horologium-time">.*<\/span>/, '<span class="about-horologium-time">Now · late in the evening</span>');
    await route.fulfill({ response, body });
  });
  await openDatedPage(page, "/about");
  await expect(page.locator(".about-hour.is-current")).toHaveCount(0);
  await expect(page.locator('.about-hour dt a[aria-current="time"]')).toHaveCount(0);
  const door = page.locator(".about-door .pray-now");
  await expect(door).toHaveText("Pray Compline");
  await expect(door).toHaveAttribute("href", "/compline/2026-03-14");
  await expect(page.locator(".about-horologium")).toHaveAttribute("data-active", "compline");
  await expect(page.locator(".about-horologium-time")).not.toContainText("Now");
});

test("About's Horologium lets go of a pin after a sweep, even over a stop", { tag: "@webkit" }, async ({ page }) => {
  await page.clock.install({ time: new Date("2026-03-15T15:00:00-04:00") });
  await openDatedPage(page, "/about");
  const horo = page.locator(".about-horologium");
  const orb = horo.locator(".about-horologium-orb");
  const title = horo.locator(".about-horologium-title strong");
  const stop = slug => horo.locator(`button[data-hour="${slug}"]`);
  await horo.scrollIntoViewIfNeeded();
  const resting = await orb.getAttribute("transform");
  const moveTo = async (slug, dx = 0) => {
    const box = await stop(slug).boundingBox();
    await page.mouse.move(box.x + box.width / 2 + dx, box.y + box.height / 2);
  };
  // A deliberate click holds Matins after leaving the button.
  await stop("matins").click();
  await moveTo("lauds");
  await expect(title).toHaveText("Matins");
  await page.mouse.down();
  await moveTo("lauds", 9);
  await expect(title).toHaveText("Lauds");
  await moveTo("sext");
  await expect(title).toHaveText("Sext");
  await moveTo("vespers");
  await expect(title).toHaveText("Vespers");
  await expect(orb).toHaveClass(/is-night/);
  await page.clock.pauseAt(new Date("2026-03-15T15:01:00-04:00"));
  const lifted = await orb.getAttribute("transform");
  await page.mouse.up();
  await stop("vespers").dispatchEvent("mouseenter");
  await expect(title).toHaveText("None");
  await expect(horo.locator(".about-horologium-time")).toContainText("Now");
  await expect(page.locator(".about-hour.is-preview")).toHaveCount(0);
  await expect(orb).not.toHaveClass(/is-night/);
  await expect(orb).toHaveAttribute("transform", lifted);
  await page.clock.runFor(120);
  const moving = await orb.getAttribute("transform");
  expect(moving).not.toBe(lifted);
  await page.clock.runFor(600);
  await expect(orb).toHaveAttribute("transform", resting);
  expect(resting).not.toBe(moving);
  await expect(stop("none")).toHaveAttribute("aria-pressed", "true");
  await moveTo("vespers", 2);
  await expect(title).toHaveText("Vespers");

  // Stay nearest None, but lift off its exact angle. The orb must still glide.
  await moveTo("none");
  await page.mouse.down();
  await moveTo("none", 10);
  await expect(title).toHaveText("None");
  await page.mouse.up();
  expect(await orb.getAttribute("transform")).not.toBe(resting);
  await page.clock.runFor(700);
  await expect(orb).toHaveAttribute("transform", resting);
  await expect(page).toHaveURL(/\/about$/);
});

test("About's Horologium cancels to the night hour immediately with reduced motion", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.clock.setFixedTime(new Date("2026-03-15T22:00:00-04:00"));
  await openDatedPage(page, "/about");
  const horo = page.locator(".about-horologium");
  const orb = horo.locator(".about-horologium-orb");
  const stage = horo.locator(".about-horologium-stage");
  await expect(horo).toHaveAttribute("data-now", "compline");
  const resting = await orb.getAttribute("transform");
  await horo.locator('[data-hour="matins"]').tap();
  const box = await stage.boundingBox();
  const pointer = { pointerId: 41, pointerType: "touch", isPrimary: true, clientY: box.y + box.height * 0.15 };
  await stage.dispatchEvent("pointerdown", { ...pointer, clientX: box.x + box.width * 0.3 });
  await stage.dispatchEvent("pointermove", { ...pointer, clientX: box.x + box.width * 0.5 });
  await expect(horo).toHaveAttribute("data-active", "sext");
  await expect(orb).not.toHaveClass(/is-night/);
  await stage.dispatchEvent("pointercancel", pointer);
  expect(await orb.getAttribute("transform")).toBe(resting);
  await expect(horo.locator(".about-horologium-title strong")).toHaveText("Compline");
  await expect(orb).toHaveClass(/is-night/);
  await expect(page.locator(".about-hour.is-preview")).toHaveCount(0);
  await horo.locator('[data-hour="prime"]').tap();
  await horo.dispatchEvent("mouseleave");
  await expect(horo).toHaveAttribute("data-active", "prime");
});

test("About's Horologium, live specimen leaf, and Ordo ribbon respond to interaction", { tag: "@webkit" }, async ({ page }) => {
  await page.clock.setFixedTime(new Date("2026-03-15T15:00:00-04:00"));
  await openDatedPage(page, "/about");
  // Opening paragraph carries the app's painted drop cap with optical profile.
  await expect(page.locator(".about-intro")).toHaveAttribute("data-initial", "T");
  await expect(page.locator(".about-intro .initial-word")).toHaveText("he");
  // Horologium rests on None (sun) in Nave without stars; tapping Compline switches to the moon.
  const horo = page.locator(".about-horologium");
  await expect(horo).toHaveAttribute("data-active", "none");
  await expect(horo).toHaveAttribute("data-night", "false");
  await expect(page.locator(".about-horologium-stars")).toBeHidden();
  await page.locator('.about-horologium-stop[data-hour="compline"]').click();
  await expect(horo).toHaveAttribute("data-active", "compline");
  await expect(horo).toHaveAttribute("data-night", "true");
  await expect(page.locator(".about-horologium-orb")).toHaveClass(/is-night/);
  await expect(page.locator('.about-hour[data-hour="compline"]')).toHaveClass(/is-preview/);
  // Tapping again settles back to Now.
  await page.locator('.about-horologium-stop[data-hour="compline"]').click();
  await expect(horo).toHaveAttribute("data-active", "none");

  // The specimen sets lines as the hour prints them, the ✠ after "O God,"; its switch offers the
  // hour's three forms, and a deacon greets as a priest does.
  const specimen = page.locator(".about-specimen");
  // The cross as printed, and said as the hour says it.
  await expect(specimen.locator(".about-specimen-opening")).toContainText("O God, ✠");
  await expect(specimen.locator(".about-specimen-opening")).toContainText("make speed to save me.");
  await expect(specimen.locator(".about-specimen-cross .sr-only")).toHaveText("sign of the cross,");
  await expect(specimen.locator(".about-specimen-opt")).toHaveText(["Private", "Deacon", "Priest"]);
  await expect(specimen.locator(".about-specimen-v-text")).toHaveText("O Lord, hear my prayer.");
  await specimen.locator('.about-specimen-opt[data-form="deacon"]').click();
  await expect(specimen.locator(".about-specimen-v-text")).toHaveText("The Lord be with you.");
  await specimen.locator('.about-specimen-opt[data-form="private"]').click();
  await expect(specimen.locator(".about-specimen-v-text")).toHaveText("O Lord, hear my prayer.");
  await specimen.locator('.about-specimen-opt[data-form="priest"]').click();
  await expect(specimen.locator(".about-specimen-v-text")).toHaveText("The Lord be with you.");
  await expect(specimen.locator(".about-specimen-r-text")).toHaveText("And with thy spirit.");
  await page.locator('.about-key-btn[data-key="rubric"]').click();
  await expect(specimen.locator(".about-specimen-rubric")).toHaveClass(/is-lit/);
  await page.locator('.about-key-btn[data-key="rubric"]').click();
  await expect(specimen.locator(".about-specimen-rubric")).not.toHaveClass(/is-lit/);

  // Ordo ribbon highlights matching days and explains the chosen liturgical color.
  const ribbon = page.locator(".about-ordo-ribbon");
  // Each month's name stands at its own month's start, and today's lozenge at today (15 March:
  // two months of 31 days and 3 between, then 14.5 days).
  const placed = await page.evaluate(() => {
    const track = document.querySelector(".about-ordo-track").getBoundingClientRect();
    const at = (el) => (el.getBoundingClientRect().left - track.left) / track.width;
    return {
      months: [...document.querySelectorAll(".about-ordo-months span")].map(at),
      today: parseFloat(document.querySelector(".about-ordo-today").style.left) / 100,
    };
  });
  const total = 12 * 31 + 11 * 3;
  placed.months.forEach((x, i) => expect(Math.abs(x - (2 * i * 34) / total)).toBeLessThan(0.005));
  expect(Math.abs(placed.today - (2 * 34 + 14.5) / total)).toBeLessThan(0.001);
  // A copy kept from last year (the page is served from the cache first) shows no year's band.
  await page.evaluate(() => {
    const r = document.querySelector(".about-ordo-ribbon");
    r._syncToday(new Date(Number(r.dataset.year) + 1, 0, 5));
  });
  await expect(ribbon.locator(".about-ordo-track")).toBeHidden();
  await page.evaluate(() => {
    const r = document.querySelector(".about-ordo-ribbon");
    r._syncToday(new Date(Number(r.dataset.year), 2, 15));
  });
  await expect(ribbon.locator(".about-ordo-track")).toBeVisible();
  await ribbon.locator('.about-ordo-swatch[data-color="violet"]').click();
  await expect(ribbon).toHaveAttribute("data-selected-color", "violet");
  await expect(ribbon.locator(".about-ordo-meaning")).toContainText("Advent, Lent");
  await ribbon.locator('.about-ordo-swatch[data-color="violet"]').click();
  await expect(ribbon).not.toHaveAttribute("data-selected-color");
  await expect(ribbon.locator(".about-ordo-meaning")).toHaveText("");

  // No horizontal overflow on a 390px phone.
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
  expect(overflow).toBeLessThanOrEqual(1);
});

test.describe("on a screen with a mouse", () => {
  test.use({ isMobile: false, hasTouch: false, viewport: { width: 1280, height: 900 } });

  test("About lays out a two-column folio on desktop and reveals stars in Apse", async ({ page }) => {
    await page.clock.setFixedTime(new Date("2026-03-15T15:00:00-04:00"));
    await openDatedPage(page, "/about");
    const layout = await page.evaluate(() => {
      const intro = document.querySelector(".about-intro").getBoundingClientRect();
      const prose = document.querySelector(".about-prose").getBoundingClientRect();
      const hours = document.querySelector(".about-hours-section").getBoundingClientRect();
      const door = document.querySelector(".about-door").getBoundingClientRect();
      return {
        introRight: intro.right,
        proseRight: prose.right,
        hoursLeft: hours.left,
        doorLeft: door.left,
        doorTop: door.top,
        hoursBottom: hours.bottom,
        overflow: document.documentElement.scrollWidth - window.innerWidth,
      };
    });
    expect(layout.hoursLeft).toBeGreaterThan(layout.introRight);
    expect(layout.doorLeft).toBeGreaterThan(layout.proseRight);
    expect(layout.doorTop).toBeGreaterThanOrEqual(layout.hoursBottom - 1);
    expect(layout.overflow).toBeLessThanOrEqual(1);

    // Apse theme reveals the vaulted stars behind the Horologium arc.
    await page.evaluate(() => document.documentElement.setAttribute("data-theme", "dark"));
    await expect(page.locator(".about-horologium-stars")).toBeVisible();
  });

  test("the beacon separates a desk from a narrowed window", async ({ page }) => {
    await pinToday(page);
    const events = [];
    await captureUsage(page, events);
    const read = async (label) => {
      events.length = 0;
      await page.goto(`/vespers/${easternDay()}`);
      await engage(page);
      await expect.poll(() => events.length, { message: label }).toBe(1);
      // Leave for a page that never reports before changing the device: a
      // beacon still settling would otherwise re-report in the new appearance.
      await page.goto("/privacy");
      return events[0].replace(/ chant:\w+/, "").replace(/ timely:\w+/, "");
    };

    expect(await read("wide window")).toBe("vespers appearance:nave screen:desktop prayer-form:private visit:first client:browser week:first month:first version:2 tenure:week");
    // A desktop window dragged narrow gets the phone layout, and is counted
    // as the layout it is actually being read in.
    await page.setViewportSize({ width: 390, height: 900 });
    expect(await read("narrow window")).toBe("vespers appearance:nave screen:mobile prayer-form:private visit:first client:browser week:first month:first version:2 tenure:week");
  });
});

async function reserveLoopbackPort() {
  return new Promise((resolve, reject) => {
    const srv = net.createServer();
    srv.unref();
    srv.on("error", reject);
    srv.listen(0, "127.0.0.1", () => {
      const addr = srv.address();
      const port = typeof addr === "object" && addr ? addr.port : 0;
      srv.close((err) => (err ? reject(err) : resolve(port)));
    });
  });
}

async function startIsolatedUsageServer(fallbackBaseURL) {
  const repoRoot = path.resolve(__dirname, "../../..");
  const targetDir = process.env.CARGO_TARGET_DIR || "target";
  const binary = path.resolve(repoRoot, targetDir, "release/office");
  if (process.env.PLAYWRIGHT_EXTERNAL_SERVER || !fs.existsSync(binary)) {
    return { url: fallbackBaseURL, close: async () => {} };
  }

  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "office-usage-test-"));
  const dbPath = path.join(tmpDir, "usage.sqlite");
  const port = await reserveLoopbackPort();
  const url = `http://127.0.0.1:${port}`;
  const child = spawn(binary, ["serve", `127.0.0.1:${port}`], {
    cwd: repoRoot,
    env: { ...process.env, OFFICE_USAGE_DB: dbPath, OFFICE_NOW: SERVER_NOW },
    stdio: ["ignore", "ignore", "pipe"],
  });
  let stderr = "";
  let spawnErr = null;
  child.stderr.on("data", (chunk) => {
    stderr += chunk.toString();
  });
  child.once("error", (err) => {
    spawnErr = err;
  });

  const exited = new Promise((resolve) => {
    child.once("exit", (code, signal) => resolve({ code, signal }));
  });
  const close = async () => {
    if (!spawnErr && child.exitCode === null && child.signalCode === null) {
      child.kill("SIGTERM");
      const killTimer = setTimeout(() => child.kill("SIGKILL"), 2000);
      await exited;
      clearTimeout(killTimer);
    }
    fs.rmSync(tmpDir, { recursive: true, force: true });
  };

  try {
    const deadline = Date.now() + 15_000;
    while (Date.now() < deadline) {
      if (spawnErr) throw spawnErr;
      if (child.exitCode !== null || child.signalCode !== null) {
        throw new Error(`Isolated office server exited early (${child.exitCode ?? child.signalCode}): ${stderr}`);
      }
      try {
        const res = await fetch(`${url}/admin/usage?days=7`);
        if (res.ok) return { url, close };
      } catch {
        // Server still starting.
      }
      await new Promise((r) => setTimeout(r, 100));
    }
    throw new Error(`Timed out waiting for isolated office server at ${url}: ${stderr}`);
  } catch (err) {
    await close();
    throw err;
  }
}

// The cookie round trip is the whole basis of deduplication, so exercise it
// against the real endpoint rather than a stubbed one. Run against a private
// ephemeral server and SQLite store so parallel Playwright workers cannot
// increment today's count mid-test.
test("real events deduplicate per browser and exclude crawlers", async ({ browser, baseURL }) => {
  const server = await startIsolatedUsageServer(baseURL);
  let readerCtx;
  try {
    const isUsageReply = (res) =>
      new URL(res.url()).pathname === "/api/usage" && res.request().method() === "POST";
    const today = async (page) => {
      await page.goto("/admin/usage?days=7");
      const row = page.locator(".usage-days tbody tr").first();
      return Number(await row.locator("td.usage-total").innerText());
    };

    readerCtx = await browser.newContext({ baseURL: server.url, userAgent: HUMAN_UA, timezoneId: "America/New_York" });
    const reader = await readerCtx.newPage();
    await pinToday(reader);
    const before = await today(reader);

    // One browser reading several hours is one visitor, however many pages.
    for (const hour of ["lauds", "prime", "vespers"]) {
      const reply = reader.waitForResponse(isUsageReply);
      await reader.goto(`/${hour}/${easternDay()}`);
      await engage(reader);
      await reply;
    }
    expect(await today(reader)).toBe(before + 1);

    // A crawler with a fresh profile per URL adds nothing at all.
    for (const visitPath of [`/lauds/${easternDay()}`, `/?date=${easternDay()}`]) {
      const botCtx = await browser.newContext({
        baseURL: server.url, timezoneId: "America/New_York",
        userAgent: "Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)",
      });
      try {
        const bot = await botCtx.newPage();
        await pinToday(bot);
        const reply = bot.waitForResponse(isUsageReply);
        await bot.goto(visitPath);
        await engage(bot);
        await reply;
      } finally {
        await botCtx.close();
      }
    }
    expect(await today(reader)).toBe(before + 1);
  } finally {
    if (readerCtx) await readerCtx.close();
    await server.close();
  }
});

// The native apps (presentation::stores): a phone sees only its own store, and Reminders leads
// with the app and shuts the calendar's fold before it is painted. Were there no App Store
// listing (APP_STORE_ID unset), an iPhone would see neither the offer nor the fold's title, and
// its page would read as the calendar alone. A Fire tablet's Silk calls itself Android but has
// no Google Play: it is offered no store, and its page is the calendar alone.
for (const [platform, userAgent] of [
  ["android", "Mozilla/5.0 (Linux; Android 15; Pixel 9) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Mobile Safari/537.36"],
  ["ios", "Mozilla/5.0 (iPhone; CPU iPhone OS 18_5 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.5 Mobile/15E148 Safari/604.1"],
  ["fire", "Mozilla/5.0 (Linux; Android 11; KFRASWI) AppleWebKit/537.36 (KHTML, like Gecko) Silk/130.4.1 like Chrome/130.0.6723.102 Safari/537.36"],
]) {
  test(`Reminders and the colophon offer the ${platform} reader only their own store`, async ({ browser }) => {
    const context = await browser.newContext({ userAgent, viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true, serviceWorkers: "block" });
    const page = await context.newPage();
    await page.goto("/reminders");
    await expect(page.locator("html")).toHaveAttribute("data-platform", platform);
    const ios = await page.locator(".reminder-calendar.has-ios").count() > 0;
    const offered = platform === "android" || (platform === "ios" && ios);
    const fold = page.locator("details.reminder-calendar");
    expect(await fold.evaluate((d) => d.open)).toBe(!offered);
    await expect(page.locator(".reminders-app")).toBeVisible({ visible: offered });
    await expect(page.locator(".reminder-calendar > summary")).toBeVisible({ visible: offered });
    await expect(page.locator(".reminders-app .app-store[data-store='android']")).toBeVisible({ visible: platform === "android" });
    await expect(page.locator(".reminders-app .app-store[data-store='ios']")).toBeVisible({ visible: platform === "ios" && ios });
    await expect(page.locator(".app-stores")).toBeVisible({ visible: offered });
    // The colophon names every store the apps are in, whatever the reader's phone.
    if (offered) await expect(page.locator(".app-stores")).toHaveText(ios ? "Also an app for Android, iPhone and iPad" : "Also an app for Android");
    if (platform === "android") {
      await page.locator(".reminder-calendar > summary").click();
      await expect(page.locator("#reminders-form")).toBeVisible();
    }
    if (platform === "ios" && ios) {
      await expect(page.locator(".reminders-app .app-store[data-store='ios']")).toHaveAttribute("href", /^https:\/\/apps\.apple\.com\/app\/id\d+$/);
    }
    await context.close();
  });
}

test("mobile screen readers hear clean liturgical marks, inert menu backdrop, and chooser focus", { tag: "@webkit" }, async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.addInitScript(() => localStorage.setItem("office-chant", "on"));
  await page.goto("/vespers/2026-03-15");
  await page.waitForLoadState("load");
  // Heading precedes the fixed scroll progress bar in DOM order.
  const headingBeforeProgress = await page.evaluate(() => {
    const h1 = document.querySelector("h1");
    const bar = document.querySelector(".hour-scroll-progress");
    return Boolean(h1 && bar && (h1.compareDocumentPosition(bar) & Node.DOCUMENT_POSITION_FOLLOWING));
  });
  expect(headingBeforeProgress).toBe(true);
  await expect(page.locator(".mediant").first()).toHaveAttribute("aria-hidden", "true");
  await expect(page.locator(".verse-num").first()).toHaveAttribute("aria-hidden", "true");
  await expect(page.locator(".cross .sr-only").first()).toContainText("sign of the cross");
  // A copied line is the line as printed, without the words said for its marks.
  const copied = await page.locator(".cross").first().evaluate((cross) => {
    const range = document.createRange();
    range.selectNodeContents(cross.closest("p"));
    const selection = window.getSelection();
    selection.removeAllRanges();
    selection.addRange(range);
    return selection.toString();
  });
  expect(copied).toContain("✠");
  expect(copied).not.toContain("sign of the cross");
  const score = page.locator(".chant-score").first();
  await expect(score).not.toHaveAttribute("role", "img");
  await expect(score.locator(".sr-only")).not.toHaveText("");
  await expect(score.locator("svg")).toHaveAttribute("aria-hidden", "true");

  // Opening the mobile menu makes main content inert and closing restores it.
  await page.locator(".site-menu > summary").click();
  expect(await page.locator("#main-content").evaluate((el) => el.inert)).toBe(true);
  await page.keyboard.press("Escape");
  expect(await page.locator("#main-content").evaluate((el) => el.inert)).toBe(false);

  // Home's Change date chooser focuses its month title on open and returns focus on Escape.
  await page.goto("/");
  await page.locator(".home-date-nav > summary").click();
  await expect(page.locator("#home-chooser .date-picker-title")).toBeFocused();
  await expect(page.locator("#home-chooser .date-picker th .sr-only").first()).toHaveText("Sunday");
  await page.keyboard.press("Escape");
  await expect(page.locator(".home-date-nav > summary")).toBeFocused();

  // Ordo rank marks announce their full rank names and month headings omit the back-to-top link text.
  await page.goto("/calendar/2026/03");
  await expect(page.locator(".month-table abbr.day-mobile-rank[role='button']").first()).toHaveAttribute("aria-label", /Double|Class|Feria|Simple/i);
  await expect(page.locator(".month > h2").first()).toHaveAttribute("aria-label", "March");
});

test("subtle details: Horologium stars and keys, Specimen clergy note and reverse highlight, Ordo color key and pins, quiet glosses, and Passiontide veiling", async ({ page }) => {
  await page.clock.setFixedTime(new Date("2026-03-15T15:00:00-04:00"));
  await openDatedPage(page, "/about");

  // 1. Horologium: parish multi-ray star paths (no circle dots), arrow-key nav, and clean SR separators.
  expect(await page.locator(".about-horologium-stars path").count()).toBe(8);
  expect(await page.locator(".about-horologium-stars circle").count()).toBe(0);
  const firstStop = page.locator(".about-horologium-stop").first();
  // The stops run as the table reads, from Lauds through the day to Compline, then Matins in the night.
  await firstStop.focus();
  await page.keyboard.press("ArrowRight");
  await expect(page.locator(".about-horologium")).toHaveAttribute("data-active", "prime");
  await expect(page.locator(".about-horologium-title em .sr-only")).toHaveText(", ");
  await page.keyboard.press("End");
  await firstStop.hover();
  await expect(page.locator(".about-horologium")).toHaveAttribute("data-active", "matins");
  await page.keyboard.press("ArrowLeft");
  await expect(page.locator(".about-horologium")).toHaveAttribute("data-active", "compline");

  // 2. Specimen leaf: Deacon vs Priest note and bidirectional line -> key illumination.
  const specimen = page.locator(".about-specimen");
  const formNote = specimen.locator(".about-specimen-form-note");
  await expect(formNote).toBeHidden();
  await specimen.locator('.about-specimen-opt[data-form="deacon"]').click();
  await expect(formNote).toBeVisible();
  const deaconNoteText = await formNote.textContent();
  await specimen.locator('.about-specimen-opt[data-form="priest"]').click();
  await expect(formNote).toBeVisible();
  const priestNoteText = await formNote.textContent();
  expect(deaconNoteText).not.toBe(priestNoteText);
  await specimen.locator('.about-specimen-opt[data-form="private"]').click();
  await expect(formNote).toBeHidden();

  await specimen.locator(".about-specimen-rubric").click();
  await expect(page.locator('.about-key-row[data-key="rubric"]')).toHaveClass(/is-active/);
  await specimen.locator(".about-specimen-cross").click();
  await expect(page.locator('.about-key-row[data-key="cross"]')).toHaveClass(/is-active/);
  await specimen.locator(".about-specimen-cross").click();
  await expect(page.locator('.about-key-row[data-key="cross"]')).not.toHaveClass(/is-active/);

  // 3. About Ordo ribbon: 12 clickable month hits, rare Rose/Black pins, and year day-count/date note.
  const ribbon = page.locator(".about-ordo-ribbon");
  expect(await ribbon.locator(".about-ordo-month-hit").count()).toBe(12);
  await expect(ribbon.locator(".about-ordo-month-hit").first()).toHaveAttribute("href", /^\/calendar\/\d{4}\/01$/);
  await ribbon.locator('.about-ordo-swatch[data-color="rose"]').click();
  await expect(ribbon.locator(".about-ordo-meaning")).toContainText("Mar 22");
  // The pin fades in, so wait for the transition to settle rather than read it mid-fade.
  await expect(ribbon.locator('.about-ordo-pin[data-color="rose"]').first()).toHaveCSS("opacity", "1");

  // 4. Ordo year frontispiece interactive color key and rare-color course pins.
  await page.goto("/calendar/2026");
  await page.waitForLoadState("load");
  const cal = page.locator(".calendar");
  const ordoKey = cal.locator(".ordo-color-key");
  await expect(ordoKey).toBeVisible();
  await ordoKey.locator('.about-ordo-swatch[data-color="rose"]').click();
  await expect(cal).toHaveAttribute("data-selected-color", "rose");
  await expect(ordoKey.locator(".about-ordo-meaning")).toContainText("Mar 22");
  await expect(cal.locator('.month-course-pin[data-color="rose"]').first()).toHaveCSS("opacity", "1");

  // 5. Quiet glosses on Feria, named seasons, psalm incipits (non-tabbable), and Marian antiphons.
  await page.goto("/?date=2026-09-22");
  await page.waitForLoadState("load");
  await page.locator(".feast .gloss-quiet").click();
  await expect(page.locator("#gloss-note")).toContainText("Feria");

  await page.goto("/compline/2026-03-15");
  await page.waitForLoadState("load");
  await page.locator(".hour-meta .gloss-quiet").first().click();
  await expect(page.locator("#gloss-note")).toContainText("Lent");
  const incipit = page.locator(".psalm-incipit.gloss-quiet").first();
  await expect(incipit).not.toHaveAttribute("tabindex", "0");
  await incipit.click();
  await expect(page.locator("#gloss-note")).toContainText("Latin opening");
  await page.locator(".marian-antiphon h3 .gloss-quiet").click();
  await expect(page.locator("#gloss-note")).toContainText("Ave Regina");

  // 6. Scrolling dismisses an open gloss popover on the Ordo month page.
  await page.goto("/calendar/2026/03");
  await page.waitForLoadState("load");
  await page.locator(".calendar-title h1 .gloss-quiet").click();
  await expect(page.locator("#gloss-note")).not.toHaveClass(/closed/);
  await page.evaluate(() => window.scrollBy(0, 260));
  await expect(page.locator("#gloss-note")).toHaveClass(/faded/);

  // 7. Passiontide veiling: matte end-mark (no foil) and veiled cross-ember token.
  await page.goto("/lauds/2026-03-30");
  await page.waitForLoadState("load");
  await expect(page.locator("body")).toHaveClass(/season-passiontide/);
  const endBg = await page.locator(".hour-end-mark").evaluate((el) => getComputedStyle(el, "::after").backgroundImage);
  expect(endBg).not.toMatch(/gild\.(png|webp)/);
});
