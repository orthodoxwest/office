import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "../test.js";
import { testDate, violationFingerprints, openDatedPage, serverTodaySlug } from "../helpers.js";

// Change the tokens so hardcoded copies of today's values cannot pass.
test("the picker and month use the stylesheet's beats and skip them under reduced motion", async ({ page }) => {
  for (const reduce of [false, true]) {
    await page.emulateMedia({ reducedMotion: reduce ? "reduce" : "no-preference" });
    for (const [path, control, target, beats] of [
      ["/?date=" + testDate, ".home-date-nav > summary", ".home-hours-face, .home-chooser", [[83, 0, "leave"], [212, 48, "arrive"]]],
      ["/calendar/2026/03", ".calendar-expand", ".month-table", [[53, 0, "leave"], [132, 0, "arrive"]]],
    ]) {
      await openDatedPage(page, path);
      await page.locator("html.motion-ready").waitFor();
      await page.addStyleTag({ content: `:root {
        --tempo-month-out: 53ms; --tempo-month-in: 132ms;
        --tempo-settle-out: 83ms; --tempo-content-delay: 48ms;
      }` });
      await page.evaluate(selector => {
        const animate = Element.prototype.animate;
        window.fadeBeats = [];
        Element.prototype.animate = function (frames, options) {
          if (this.matches(selector)) window.fadeBeats.push([options.duration, options.delay, options.easing]);
          return animate.call(this, frames, options);
        };
      }, target);
      await page.locator(control).click();
      if (path.startsWith("/calendar")) {
        await expect(page.locator(control)).toHaveAttribute("aria-pressed", "true");
        await expect(page.locator("html")).not.toHaveClass(/is-turning-all/);
      } else {
        await expect(page.locator(".home-date-nav")).toHaveAttribute("open", "");
      }
      const expected = reduce ? [] : beats.map(([ms, delay, curve]) =>
        [ms, delay, curve === "leave" ? "cubic-bezier(0.4, 0, 1, 1)" : "cubic-bezier(0, 0, 0.2, 1)"]);
      expect(await page.evaluate(() => window.fadeBeats)).toEqual(expected);
    }
  }
});

// "Change date" turns the invitation and the hours into the calendar in
// their place, under the band. The head gives up only the difference, or,
// where it has not the height, keeps its own while the page rises with the
// card's foot; either way the calendar ends wholly in view and the card's
// foot rests on its gutter. Folding brings the hours back as they were.
test("home's Change date turns the hours into the calendar in their place", { tag: "@webkit" }, async ({ page }) => {
  for (const [width, height] of [[412, 915], [375, 667], [320, 568]]) {
    await page.setViewportSize({ width, height });
    await openDatedPage(page, `/?date=${testDate}`);
    const summary = page.locator(".home-hero details.home-date-nav > summary");
    const hours = page.locator(".home-hours-face");
    const sizes = () => page.evaluate(() => {
      const hero = document.querySelector(".home-hero");
      const chooser = hero.querySelector(".home-chooser").getBoundingClientRect();
      return {
        head: hero.querySelector(".home-summary").getBoundingClientRect().height,
        foot: hero.getBoundingClientRect().bottom,
        top: chooser.top,
        bottom: chooser.bottom,
        scroll: window.scrollY,
        screen: window.innerHeight,
        band: hero.querySelector(".home-prayer-card h2").getBoundingClientRect().bottom,
      };
    });
    // The head as the page settles it: app.js's load-time fitting (the arch
    // in pixels, the versicle) done, and the same over two looks.
    await page.waitForFunction(() => document.documentElement.classList.contains("motion-ready"));
    let shut = await sizes();
    await expect.poll(async () => {
      const again = await sizes();
      const same = Math.abs(again.head - shut.head) < 0.5;
      shut = again;
      return same;
    }, { message: `${width}x${height}: the head at rest` }).toBe(true);

    await summary.click();
    const picker = page.getByRole("group", { name: "Choose a date" });
    await expect(picker).toBeVisible();
    await expect(hours).toBeHidden();
    await expect(hours).toHaveAttribute("inert", "");
    await expect(page.locator(".home-stage")).not.toHaveClass(/is-turning/);
    await expect.poll(async () => {
      const now = await sizes();
      return now.foot <= now.screen - 15 && now.foot > now.screen - 33;
    }, { message: `${width}x${height}: the card's foot at rest on its gutter` }).toBe(true);
    const open = await sizes();
    expect(Math.abs(open.top - open.band), `${width}x${height}: the calendar under the band`).toBeLessThan(24);
    expect(open.top, `${width}x${height}: the calendar's head in view`).toBeGreaterThanOrEqual(0);
    if (open.scroll > 0) {
      expect(Math.abs(open.head - shut.head), `${width}x${height}: scrolled, the arch keeps its height`).toBeLessThan(1);
    } else {
      expect(Math.abs(open.foot - shut.foot), `${width}x${height}: unscrolled, the card keeps its length`).toBeLessThan(1);
    }

    await summary.click();
    await expect(hours).toBeVisible();
    await expect(picker).toBeHidden();
    await expect(page.locator(".home-hero .home-summary")).not.toHaveAttribute("style", /min-height/);
    await expect(page.locator(".home-stage")).not.toHaveClass(/is-turning/);
    const folded = await sizes();
    expect(Math.abs(folded.head - shut.head), `${width}x${height}: the head as it was`).toBeLessThan(1);
  }
});

test("a landscape phone keeps the calendar readable and its first controls in view", { tag: "@webkit" }, async ({ page }) => {
  for (const [width, height, reducedMotion] of [[844, 390, "no-preference"], [740, 360, "reduce"]]) {
    await page.setViewportSize({ width, height });
    await page.emulateMedia({ reducedMotion });
    await openDatedPage(page, "/?date=2026-08-15");
    await page.waitForFunction(() => document.documentElement.classList.contains("motion-ready"));
    const summary = page.locator(".home-date-nav > summary");
    await summary.scrollIntoViewIfNeeded();
    // Heights written back in screen pixels used to apply the niche's
    // zoom twice, halving the stage on the very first frame of the turn.
    const jump = await summary.evaluate(button => {
      const stage = document.querySelector(".home-stage");
      const before = stage.getBoundingClientRect().height;
      button.click();
      return Math.abs(stage.getBoundingClientRect().height - before);
    });
    if (reducedMotion === "no-preference") expect(jump).toBeLessThan(1);
    const title = page.locator(".home-chooser .date-picker-title");
    await expect(title).toBeFocused();
    await expect(title).toBeInViewport({ ratio: 1 });
    await expect(page.getByRole("link", { name: "Previous day" })).toBeInViewport({ ratio: 1 });
    const day = page.locator(".home-chooser .date-picker-day").first();
    const box = await day.boundingBox();
    expect(box.width).toBeGreaterThanOrEqual(40);
    expect(box.height).toBeGreaterThanOrEqual(43.9);
    // Escape goes back one step at a time, including on the home page
    // where the calendar lives outside its disclosure.
    await page.keyboard.press("Enter");
    await expect(page.getByRole("grid", { name: "Months" })).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(page.getByRole("grid", { name: "August 2026" })).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(summary).toBeFocused();
    await expect(page.locator(".home-stage")).not.toHaveClass(/is-turning/);
    await expect(summary).toBeInViewport({ ratio: 1 });
  }
});

test("home's Change date brings the card's foot to rest however late its turn ends", async ({ page }) => {
  // A loaded device can start the turn's transition late, so that it ends after the frames
  // that follow it were due to stop; a long transition stands in for that here.
  await page.setViewportSize({ width: 375, height: 667 });
  await openDatedPage(page, `/?date=${testDate}`);
  await page.waitForFunction(() => document.documentElement.classList.contains("motion-ready"));
  await page.addStyleTag({ content: ":root { --tempo-unfold-in: 600ms !important; }" });
  await page.locator(".home-hero details.home-date-nav > summary").click();
  await expect(page.locator(".home-stage")).not.toHaveClass(/is-turning/);
  await expect.poll(() => page.evaluate(() => {
    const foot = document.querySelector(".home-hero").getBoundingClientRect().bottom;
    return foot <= innerHeight - 15 && foot > innerHeight - 33;
  }), { message: "the card's foot at rest on its gutter" }).toBe(true);
});

test("dated hour navigation keeps the selected liturgical day", async ({ page }) => {
  await openDatedPage(page, `/lauds/${testDate}`);

  await page.getByRole("button", { name: "Sunday, March 15, 2026, change date" }).click();
  await page.getByRole("link", { name: "Previous day" }).click();

  await expect(page).toHaveURL(/\/lauds\/2026-03-14$/);
  await expect(page.getByRole("heading", { name: "Lauds", exact: true })).toBeVisible();
});

test("the date picker is set in the room, not the platform", { tag: "@webkit" }, async ({ page }) => {
  // Today is Wednesday the 18th; the page is Sunday the 15th.
  await page.clock.setFixedTime(new Date("2026-03-18T10:00:00-04:00"));
  await openDatedPage(page, `/lauds/${testDate}`);
  // The header's date is the way in: set as its text, with no "Change date"
  // label, but a button to assistive tech that says what it does.
  await expect(page.getByText("Change date", { exact: true })).toBeHidden();
  const date = page.getByRole("button", { name: "Sunday, March 15, 2026, change date" });
  await expect(date).toHaveClass(/hour-meta-date/);
  await expect(date).toHaveAttribute("aria-expanded", "false");
  await date.click();
  await expect(date).toHaveAttribute("aria-expanded", "true");
  const picker = page.getByRole("group", { name: "Choose a date" });
  await expect(picker).toBeVisible();
  // The native field stays in the page for no-script visitors only.
  await expect(page.locator(".date-jump")).toBeHidden();

  const grid = picker.getByRole("grid", { name: "March 2026" });
  const chosen = grid.getByRole("link", { name: "Sunday, March 15, 2026" });
  await expect(chosen.locator("xpath=..")).toHaveAttribute("aria-selected", "true");
  await expect(grid.getByRole("link", { name: "Wednesday, March 18, 2026" })).toHaveAttribute("aria-current", "date");
  await expect(grid.locator("[aria-selected=true]")).toHaveCount(1);
  await expect(grid.locator("[aria-current=date]")).toHaveCount(1);
  // Six weeks always, so paging months never moves what lies below.
  await expect(grid.locator("tbody tr")).toHaveCount(6);
  // Wait for the fold to finish. The script fallback animates the picker's own box.
  const height = await picker.evaluate(async (node) => {
    await Promise.allSettled(node.closest("details").getAnimations({ subtree: true }).map((turn) => turn.finished));
    return node.getBoundingClientRect().height;
  });
  await picker.getByRole("button", { name: "Next month" }).click();
  await expect(picker.getByRole("grid", { name: "April 2026" })).toBeVisible();
  expect(await picker.evaluate((node) => node.getBoundingClientRect().height)).toBe(height);
  await picker.getByRole("button", { name: "Previous month" }).click();

  // One day in the tab order; arrows, Page Down and Home move it.
  await expect(grid.locator("a[tabindex='0']")).toHaveCount(1);
  await chosen.focus();
  await page.keyboard.press("ArrowRight");
  await expect(grid.getByRole("link", { name: "Monday, March 16, 2026" })).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await expect(grid.getByRole("link", { name: "Monday, March 23, 2026" })).toBeFocused();
  await page.keyboard.press("PageDown");
  const april = picker.getByRole("grid", { name: "April 2026" });
  await expect(april.getByRole("link", { name: "Thursday, April 23, 2026" })).toBeFocused();
  await page.keyboard.press("Home");
  await expect(april.getByRole("link", { name: "Sunday, April 19, 2026" })).toBeFocused();

  // The title turns to the year's months; a month returns to its days.
  await picker.getByRole("button", { name: /^April 2026/ }).click();
  const months = picker.getByRole("grid", { name: "Months" });
  await expect(months).toBeVisible();
  await expect(april).toBeHidden();
  await months.getByRole("button", { name: "December 2026" }).click();
  const december = picker.getByRole("grid", { name: "December 2026" });
  await expect(december.getByRole("link", { name: "Saturday, December 19, 2026" })).toBeFocused();

  // Escape closes the disclosure back to the date that opened it.
  await page.keyboard.press("Escape");
  await expect(picker).toBeHidden();
  await expect(date).toBeFocused();
  await expect(date).toHaveAttribute("aria-expanded", "false");

  // Reopening starts from the page's own day, and a day is a link to it.
  await date.click();
  await expect(picker.getByRole("grid", { name: "March 2026" })).toBeVisible();
  await picker.getByRole("link", { name: "Tuesday, March 17, 2026" }).click();
  await expect(page).toHaveURL(/\/lauds\/2026-03-17$/);
});

test("the picker distinguishes weekdays without wrapping on a small phone", async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 667 });
  await page.addInitScript(() => localStorage.setItem("office-text-size", "large"));
  await openDatedPage(page, "/?date=2026-09-15", "dark");
  await page.locator(".home-date-nav > summary").click();
  const picker = page.locator(".date-picker");
  await expect(picker.locator("th [aria-hidden]")).toHaveText(["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]);
  await expect(picker.getByRole("columnheader", { name: "Thursday" })).toBeVisible();
  // Also exercise Large over a 20px browser default.
  for (const size of [17.6, 22]) {
    await page.evaluate(px => document.documentElement.style.fontSize = px + "px", size);
    await expect(page.locator("html")).toHaveCSS("font-size", size + "px");
    expect(await picker.locator("th").evaluateAll(cells => cells.every(c => c.scrollWidth <= c.clientWidth))).toBe(true);
    expect(await picker.locator(".date-picker-title").evaluate(button => {
      const range = document.createRange();
      range.selectNodeContents(button);
      return range.getClientRects().length;
    })).toBe(1);
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320);
  }
});

test("the date picker keeps to thirty years back and a hundred ahead", async ({ page }) => {
  const picker = page.getByRole("group", { name: "Choose a date" });
  const year = Number((await serverTodaySlug(page)).slice(0, 4));
  // presentation::offered_years: YEARS_BACK and YEARS_AHEAD of this year.
  const [first, last] = [year - 30, year + 100];
  const lastDay = new Date(Date.UTC(last, 11, 31)).toLocaleDateString("en-US", { weekday: "long", timeZone: "UTC" }) + `, December 31, ${last}`;
  for (const [path, month, closed, open] of [
    [`/lauds/${last}-12-15`, `December ${last}`, "Next month", "Previous month"],
    [`/lauds/${first}-01-10`, `January ${first}`, "Previous month", "Next month"],
  ]) {
    await openDatedPage(page, path);
    await page.locator("button.hour-meta-date").click();
    await expect(picker.getByRole("grid", { name: month })).toBeVisible();
    await expect(picker.getByRole("button", { name: closed })).toBeDisabled();
    await expect(picker.getByRole("button", { name: open })).toBeEnabled();
  }
  // Outside the span there is no page.
  expect((await page.goto(`/lauds/${last + 1}-06-01`)).status()).toBe(404);
  // Keys stop at the end rather than leaving the span.
  await page.goto(`/lauds/${last}-12-15`);
  await page.locator("button.hour-meta-date").click();
  // Let the opening's toggle run first: it resets the roving focus to the
  // page's day, as a reader's own keypress always follows it.
  await expect(picker.getByRole("grid", { name: `December ${last}` })).toBeVisible();
  await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => setTimeout(resolve))));
  await picker.getByRole("link", { name: lastDay }).focus();
  await page.keyboard.press("ArrowRight");
  await expect(picker.getByRole("link", { name: lastDay })).toBeFocused();
  await expect(page.locator(".date-jump")).toHaveAttribute("max", `${last}-12-31`);
  await expect(page.locator(".date-jump")).toHaveAttribute("min", `${first}-01-01`);
});

test("home's date picker opens the chosen day's home", async ({ page }) => {
  await openDatedPage(page, `/?date=${testDate}`);
  await page.getByText("Change date", { exact: true }).click();
  const picker = page.getByRole("group", { name: "Choose a date" });
  await picker.getByRole("button", { name: "Previous month" }).click();
  await picker.getByRole("link", { name: "Saturday, February 14, 2026" }).click();
  await expect(page).toHaveURL(/\/\?date=2026-02-14$/);
});

// The picker marks each day with a hairline of its colour and gilds the
// first-class feasts (#953), so the month's shape shows with no words added.
test("the date picker marks each day's colour and gilds first-class feasts", async ({ page }) => {
  // The marks are asked for only when the picker opens.
  const asked = [];
  page.on("request", req => {
    if (req.url().includes("/api/day-marks/")) {
      asked.push(req.url());
    }
  });
  await openDatedPage(page, `/lauds/${testDate}`);
  expect(asked).toEqual([]);
  await page.locator("button.hour-meta-date").click();
  const picker = page.getByRole("group", { name: "Choose a date" });
  const day = slug => picker.locator(`.date-picker-day[data-date="${slug}"]`);
  // Laetare in rose, Lent's ferias in violet, the Annunciation gilt on white.
  await expect(day("2026-03-22")).toHaveAttribute("data-color", "rose");
  await expect(day("2026-03-16")).toHaveAttribute("data-color", "violet");
  await expect(day("2026-03-25")).toHaveAttribute("data-color", "white");
  await expect(day("2026-03-25")).toHaveAttribute("data-first-class", "");
  await expect(day("2026-03-25")).toHaveAttribute("aria-label", "Wednesday, March 25, 2026, first-class feast");
  await expect(day("2026-03-16")).not.toHaveAttribute("data-first-class", /.*/);
  // The hairline is drawn in the day's colour, under the figure.
  const hairline = await day("2026-03-16").evaluate(link => {
    const after = getComputedStyle(link, "::after");
    return { height: after.height, background: after.backgroundColor };
  });
  expect(hairline.height).toBe("2px");
  // Lent's violet, the ordo rails' own (.day-color-violet).
  expect(hairline.background).toBe("rgb(106, 58, 138)");
  // Next month: Good Friday black and plain, Pascha gilt.
  await picker.getByRole("button", { name: "Next month" }).click();
  await expect(day("2026-04-10")).toHaveAttribute("data-color", "black");
  await expect(day("2026-04-10")).not.toHaveAttribute("data-first-class", /.*/);
  await expect(day("2026-04-12")).toHaveAttribute("data-first-class", "");
});

test("without JavaScript the native date field still jumps", async ({ browser, baseURL }) => {
  const context = await browser.newContext({ javaScriptEnabled: false, viewport: { width: 390, height: 844 } });
  const page = await context.newPage();
  await page.goto(`${baseURL}/lauds/${testDate}`);
  await page.getByText("Change date", { exact: true }).click();
  await expect(page.locator(".date-picker")).toHaveCount(0);
  await page.getByLabel("Jump to date").fill("2026-03-20");
  await page.getByRole("button", { name: "Go" }).click();
  await expect(page).toHaveURL(/\/lauds.*2026-03-20/);
  await context.close();
});

test("Rogation Tuesday is visible apart from office details on the month and day", async ({ page }) => {
  for (const [date, width] of [["2026-05-19", 390], ["2035-06-05", 1280]]) {
    await page.setViewportSize({ width, height: 844 });
    await openDatedPage(page, "/calendar/" + date.slice(0, 7).replace("-", "/"));
    const row = page.locator("#d-" + date);
    const listing = row.locator(".day-listing");
    await expect(listing).toBeVisible();
    await expect(listing).toHaveText("Rogation Tuesday (Comm)");
    await expect(listing.locator("a, [data-gloss]")).toHaveCount(0);
    await row.getByText("Office details", { exact: true }).click();
    await expect(row.locator(".day-office-digest")).toBeVisible();
    await expect(listing).toBeVisible();
    await openDatedPage(page, "/?date=" + date);
    await expect(page.locator(".ordo-listing")).toBeVisible();
    await expect(page.locator(".ordo-listing")).toHaveText("Rogation Tuesday (Comm)");
  }
});

test("a day's commemorations open its office details, each named once", async ({ page }) => {
  // Holy Saturday keeps St Leo at no hour, so the details name him on a row of
  // the day's own; St Paul, kept at Lauds and Vespers on 18 January, is named
  // only there, with his antiphon.
  await openDatedPage(page, "/calendar/2026/04");
  const leo = page.locator("#d-2026-04-11 .day-office-digest .day-office-hour").first();
  await expect(leo.locator("dt")).toHaveText("Day");
  await expect(leo.locator(".day-office-comm")).toHaveText(/^Com\. St Leo the Great/);
  await openDatedPage(page, "/calendar/2026/01");
  const digest = page.locator("#d-2026-01-18 .day-office-digest");
  await expect(digest.locator("dt", { hasText: /^Day$/ })).toHaveCount(0);
  await expect(digest.locator(".day-office-comm", { hasText: "St Paul" })).toHaveCount(2);
  await expect(digest).not.toContainText("Commemoration of");
});

test("ordo disclosures are deliberate and survive a change in screen width", async ({ page }) => {
  await openDatedPage(page, "/calendar/2026/03");
  const day = page.locator("#d-2026-03-01");
  const details = day.locator(".day-office-details");
  await expect(details).not.toHaveAttribute("open", "");
  await details.getByText("Office details", { exact: true }).click();
  await expect(day.locator(".day-office-digest")).toBeVisible();
  await page.setViewportSize({ width: 1280, height: 900 });
  await expect(details).toHaveAttribute("open", "");
  await expect(page.locator("#d-2026-03-02 .day-office-details")).not.toHaveAttribute("open", "");
  await page.getByRole("button", { name: "Show office details" }).click();
  await expect(page.locator(".day-disclosures details:not([open])")).toHaveCount(0);
  await expect(day.locator(".day-office-comm").first()).toBeVisible();
  await page.getByRole("button", { name: "Hide office details" }).click();
  await expect(page.locator(".day-disclosures details[open]")).toHaveCount(0);
});

// The fasting, abstinence and rank marks each spell themselves out in the
// hours' own note (the one a glossed word opens), under a mouse and under a
// finger alike, without the tap opening the day, and never over the mark.
test("ordo marks name themselves in the note on hover and on a tap", async ({ browser, baseURL }) => {
  // Ash Wednesday 2026 (Julian paschalion) fasts, abstains and ranks first class.
  for (const hasTouch of [true, false]) {
    const viewport = hasTouch ? { width: 320, height: 700 } : { width: 1280, height: 900 };
    const context = await browser.newContext({ baseURL, hasTouch, isMobile: hasTouch, viewport });
    const page = await context.newPage();
    await openDatedPage(page, "/calendar/2026/02");
    const row = page.locator("#d-2026-02-25");
    const scope = hasTouch ? row.locator(".day-mobile-flags") : row.locator("td.day-penitential-flag, td.day-rank");
    const marks = scope.locator("abbr");
    await expect(marks).toHaveCount(3);
    const note = page.locator("#gloss-note");
    const expected = ["Day of Fasting", "Day of Abstinence", "Double of the 1st Class"];
    for (let i = 0; i < 3; i++) {
      const mark = marks.nth(i);
      const how = `${hasTouch ? "tap" : "hover"} ${expected[i]}`;
      // A control, and no system tooltip beside the note.
      await expect(mark, how).toHaveAttribute("role", "button");
      await expect(mark, how).toHaveAttribute("aria-controls", "gloss-note");
      await expect(mark, how).not.toHaveAttribute("title", /./);
      if (hasTouch) await mark.tap(); else await mark.hover();
      await expect(mark, how).toHaveAttribute("aria-expanded", "true");
      await expect(note, how).not.toHaveClass(/closed/);
      await expect(note, how).toHaveText(expected[i]);
      await expect.poll(() => note.evaluate((el) => getComputedStyle(el).opacity), how).toBe("1");
      const [m, n] = [await mark.boundingBox(), await note.boundingBox()];
      expect(n.x, how).toBeGreaterThanOrEqual(0);
      expect(n.x + n.width, how).toBeLessThanOrEqual(viewport.width);
      expect(n.y + n.height <= m.y || n.y >= m.y + m.height, `${how}: the note leaves its mark uncovered`).toBe(true);
    }
    if (hasTouch) {
      // A second tap puts it away.
      await marks.nth(2).tap();
      await expect(note).toHaveClass(/closed/);
      await expect(marks.nth(2)).toHaveAttribute("aria-expanded", "false");
    } else {
      // The pointer leaving puts a hovered note away; a click keeps it.
      await page.mouse.move(5, 5);
      await expect(note).toHaveClass(/closed/);
      await marks.nth(2).click();
      await expect(note).toHaveText(expected[2]);
      // pointerleave closes a hovered note in its own handler, which has
      // run when the move returns: a clicked note is still open.
      await page.mouse.move(5, 5);
      await expect(note).not.toHaveClass(/closed/);
      await page.keyboard.press("Escape");
      await expect(note).toHaveClass(/closed/);
      await expect(marks.nth(2)).toBeFocused();
    }
    await expect(page).toHaveURL(/\/calendar\/2026\/02$/);
    await context.close();
  }
});

// A keyboard opens a mark's note as it opens a glossed word's: Enter, and
// Escape gives the focus back.
test("an ordo mark's note opens from the keyboard and closes on Escape", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await openDatedPage(page, "/calendar/2026/02");
  const rank = page.locator("#d-2026-02-25 td.day-rank abbr");
  const note = page.locator("#gloss-note");
  await rank.focus();
  await expect(note).toHaveClass(/closed/);
  await page.keyboard.press("Enter");
  await expect(rank).toHaveAttribute("aria-expanded", "true");
  await expect(note).toHaveText("Double of the 1st Class");
  // A live region, so a screen reader hears the name as it is written.
  await expect(note).toHaveAttribute("role", "status");
  await page.keyboard.press("Escape");
  await expect(note).toHaveClass(/closed/);
  await expect(note).toHaveText("");
  await expect(rank).toBeFocused();
});

// The month's heading sticks to the top of the window; a mark's note keeps
// below it rather than over it, as it keeps clear of the window's top.
test("an ordo mark's note keeps clear of the sticky month heading", { tag: "@webkit" }, async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await openDatedPage(page, "/calendar/2026/02");
  const row = page.locator("#d-2026-02-05");
  await row.evaluate((el) => {
    const h = el.closest(".month").querySelector("h2").getBoundingClientRect().height;
    window.scrollTo(0, el.getBoundingClientRect().top + window.scrollY - h - 4);
  });
  const rank = row.locator(".day-mobile-rank");
  await rank.tap();
  const note = page.locator("#gloss-note");
  await expect(note).toHaveText("Greater Double");
  const headBottom = await row.evaluate((el) => el.closest(".month").querySelector("h2").getBoundingClientRect().bottom);
  const [m, n] = [await rank.boundingBox(), await note.boundingBox()];
  expect(n.y).toBeGreaterThanOrEqual(headBottom - 1);
  expect(n.y).toBeGreaterThanOrEqual(m.y + m.height);
  await expect(note).toHaveClass(/below/);
});

// A vigil leads into its feast (presentation::rails; needs ruling #838,
// question 3(d)): a 1px thread on the rail's centre runs from the foot of
// the vigil's rail across the row's rule into the top of the feast's, on the
// phone's cards and in the table. Read from the pixels: the thread's column is
// inked from rail to rail through the rule, with no line of ground where an
// end meets its rail, and the rail's outer column is not inked across the gap
// (the vigil is not bound to its feast). Its colour passes from the vigil's
// into the feast's, with no jump at the rule. Gone in forced colours.
async function vigilThread(page, vigilId, feastId) {
  const vigil = page.locator(`#d-${vigilId}`);
  await vigil.evaluate((el) => el.scrollIntoView({ block: "center" }));
  const g = await page.evaluate(([vigilId, feastId]) => {
    const shown = (row, dir) => [...row.querySelectorAll(`.day-thread.${dir}`)].find((t) => t.getClientRects().length && t.getBoundingClientRect().height > 0);
    const [v, f] = [vigilId, feastId].map((id) => document.getElementById(`d-${id}`));
    const [to, from] = [shown(v, "to-feast"), shown(f, "from-vigil")];
    const style = getComputedStyle(to);
    return {
      to: to.getBoundingClientRect().toJSON(),
      from: from.getBoundingClientRect().toJSON(),
      boundary: f.getBoundingClientRect().top,
      opacity: style.opacity,
      image: style.backgroundImage,
      copies: v.querySelectorAll(".day-thread").length,
    };
  }, [vigilId, feastId]);
  // From inside the vigil's rail, three CSS pixels above the thread, to inside the feast's.
  const top = Math.floor(g.to.top) - 3;
  const clip = { x: Math.floor(g.to.left) - 1, y: top, width: 6, height: Math.ceil(g.from.bottom) + 3 - top };
  // The whole viewport, cut in the page: WebKit drops the 1px thread from a
  // clipped screenshot at a fractional ratio.
  const shot = (await page.screenshot()).toString("base64");
  const ink = await page.evaluate(async ([data, clip, g]) => {
    const img = new Image();
    img.src = "data:image/png;base64," + data;
    await img.decode();
    const scale = img.width / innerWidth;
    const [sx, sy] = [Math.round(clip.x * scale), Math.round(clip.y * scale)];
    const [cw, ch] = [Math.round(clip.width * scale), Math.round(clip.height * scale)];
    const canvas = Object.assign(document.createElement("canvas"), { width: cw, height: ch });
    const context = canvas.getContext("2d");
    context.drawImage(img, sx, sy, cw, ch, 0, 0, cw, ch);
    const { data: px, width: w, height: h } = context.getImageData(0, 0, cw, ch);
    const col = (cssX) => Math.min(w - 1, Math.floor((cssX - clip.x) * scale));
    const row = (cssY) => Math.min(h - 1, Math.max(0, Math.floor((cssY - clip.y) * scale)));
    const at = (x, y) => [...px.slice((y * w + x) * 4, (y * w + x) * 4 + 3)];
    // The device columns the thread covers (more than one at a fractional
    // ratio or position), the rail's outer column, and the ground beyond it.
    const threadCols = [...new Set([col(g.to.left + 0.1), col(g.to.left + 0.5), col(g.to.left + 0.9)])];
    const [thread, outer, ground] = [col(g.to.left + 0.5), col(g.to.left - 0.9), col(g.to.left + 3.6)];
    const apart = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);
    // Inked: unlike the ground just right of the rail on the same line.
    const inked = (x, y) => apart(at(x, y), at(ground, y)) > 20;
    const rows = [...Array(h).keys()];
    const colour = (cssY) => at(thread, row(cssY));
    return {
      // Each bare line's place and colours, the thread's column then the ground's.
      bare: rows.filter((y) => !threadCols.some((x) => inked(x, y))).map((y) => `${y}: ${at(thread, y)} on ${at(ground, y)}`),
      // Lines of the gap, clear of both rails and the rule, where the rail's outer column is inked.
      outer: rows.filter((y) => {
        const css = clip.y + (y + 0.5) / scale;
        const gap = (css > g.to.top + 2 && css < g.boundary - 1.5) || (css > g.boundary + 1.5 && css < g.from.bottom - 2);
        return gap && inked(outer, y);
      }),
      // The two rails, the thread near each end, and either side of the rule.
      vigilRail: colour(g.to.top - 2),
      feastRail: colour(g.from.bottom + 2),
      head: colour(g.to.top + 3),
      tail: colour(g.from.bottom - 4),
      above: colour(g.boundary - 2.5),
      below: colour(g.boundary + 2),
    };
  }, [shot, clip, g]);
  return { g, ink, vigil };
}

const apart = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);

for (const width of [390, 800, 1280]) {
  test(`a vigil's thread crosses the rule into its feast's rail at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 });
    // Christmas Eve's violet into the Nativity's white; St Laurence's vigil's violet into his red.
    for (const [month, vigilId, feastId] of [["2026/12", "2026-12-24", "2026-12-25"], ["2027/08", "2027-08-09", "2027-08-10"]]) {
      await openDatedPage(page, `/calendar/${month}`);
      const { g, ink, vigil } = await vigilThread(page, vigilId, feastId);
      expect(g.copies).toBe(2);
      expect(g.to.width).toBe(1);
      expect(g.from.left).toBe(g.to.left);
      expect(g.to.top).toBeLessThan(g.boundary);
      expect(g.from.bottom).toBeGreaterThan(g.boundary);
      expect(g.opacity).toBe("0.7");
      expect(g.image).toMatch(/linear-gradient/);
      // The thread's column is inked on every line from the vigil's rail to the feast's.
      expect(ink.bare, vigilId).toEqual([]);
      // The rail's outer column is bare across the gap: the rails are not joined.
      expect(ink.outer, vigilId).toEqual([]);
      // It runs from the vigil's colour toward the feast's (both lightened on the
      // ground at 70%), and passes between them without a jump at the rule.
      expect(apart(ink.head, ink.vigilRail), vigilId).toBeLessThan(apart(ink.tail, ink.vigilRail));
      expect(apart(ink.tail, ink.feastRail), vigilId).toBeLessThan(apart(ink.head, ink.feastRail));
      // Either side of the rule it is partway between its head and its tail (a
      // thread that kept each row's own colour would jump by the whole span).
      const span = apart(ink.head, ink.tail);
      expect(apart(ink.above, ink.below), vigilId).toBeLessThan(0.75 * span);
      expect(apart(ink.above, ink.tail), vigilId).toBeLessThan(0.9 * span);
      expect(apart(ink.below, ink.head), vigilId).toBeLessThan(0.9 * span);
      await page.emulateMedia({ forcedColors: "active" });
      expect(await vigil.locator(".day-thread").evaluateAll((ts) => ts.every((t) => getComputedStyle(t).display === "none"))).toBe(true);
      await page.emulateMedia({ forcedColors: "none" });
    }
  });
}

// Today's row has a gold ground and gold rules, one of them where the thread
// crosses into the feast or out of the vigil.
for (const width of [390, 800, 1280]) {
  test(`a vigil's thread crosses today's gold rule at ${width}px`, { tag: "@webkit" }, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 });
    for (const today of ["2026-12-24", "2026-12-25"]) {
      await page.clock.setFixedTime(new Date(`${today}T12:00:00-05:00`));
      await openDatedPage(page, "/calendar/2026/12");
      await expect(page.locator("tr.is-today")).toHaveAttribute("id", `d-${today}`);
      const { ink } = await vigilThread(page, "2026-12-24", "2026-12-25");
      expect.soft(ink.bare, `today is ${today}`).toEqual([]);
    }
  });
}

// At a fractional pixel ratio, or text size, the thread's ends and the rails'
// edges round apart; each end runs under its rail so no line of ground shows.
// One test for each ratio and text size, on a short viewport: a whole 3x
// screenshot of a tall page is slow to take and to decode in the page.
for (const dpr of [1.25, 1.5, 3]) {
  for (const size of ["small", "large"]) {
    for (const width of [320, 850, 1280]) {
      test(`a vigil's thread meets its rails at ${dpr}x, ${size} text, ${width}px`, { tag: dpr === 1.5 && size === "large" && width === 850 ? ["@webkit"] : [] }, async ({ browser }) => {
        const context = await browser.newContext({ deviceScaleFactor: dpr, viewport: { width, height: 360 } });
        await context.addInitScript((textSize) => localStorage.setItem("office-text-size", textSize), size);
        const page = await context.newPage();
        for (const [month, vigilId, feastId] of [["2026/05", "2026-05-30", "2026-05-31"], ["2027/08", "2027-08-09", "2027-08-10"]]) {
          await openDatedPage(page, `/calendar/${month}`);
          const { ink } = await vigilThread(page, vigilId, feastId);
          expect(ink.bare, vigilId).toEqual([]);
        }
        await context.close();
      });
    }
  }
}

// Delay the font itself: delaying app.js alone misses a late face rewrapping
// the title and every feast above a deep link. All geometric readings happen
// in-page, so Playwright's font-waiting screenshot helper cannot mask the swap.
for (const [width, size, hash, path] of [
  [320, "default", "", "/calendar/2026/09"],
  [390, "default", "", "/calendar/2026/09"],
  [430, "large", "", "/calendar/2026/09"],
  [390, "default", "#d-2026-09-12", "/calendar/2026/09"],
  [1280, "default", "#d-2026-09-12", "/calendar/2026/09"],
  [390, "default", "#d-2026-09-12", "/calendar/2026/all"],
  [390, "default", "", "/calendar/2026"],
]) {
  test(`ordo keeps its layout with late fonts at ${width}px, ${size}, ${path}${hash}`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 });
    await page.addInitScript((textSize) => localStorage.setItem("office-text-size", textSize), size);
    let releaseFonts;
    const ready = new Promise((resolve) => { releaseFonts = resolve; });
    await page.route("**/*.woff2*", async (route) => { await ready; await route.continue(); });
    await page.exposeBinding("releaseOrdoFonts", () => releaseFonts());
    await page.addInitScript(() => {
      // The first month (or the frontispiece's Tabula) and the linked day.
      const first = () => document.querySelector(".month, .tabula");
      const day = () => document.getElementById("d-2026-09-12") || document.querySelector(".tabula-tables");
      const geometry = () => ({
        header: document.querySelector(".calendar-header").getBoundingClientRect().height,
        first: first().getBoundingClientRect().top + scrollY,
        day: day().getBoundingClientRect().top,
        height: document.documentElement.scrollHeight,
        scrollY,
        width: document.documentElement.scrollWidth,
      });
      // The fonts are late only if the page has been painted without them: the ordo's faces
      // are `optional`, so a release before the first paint (a slow first frame, a render held
      // up) lays the page out in Garamond from the start, and there is no "before" to keep.
      // So the release waits for the first paint and two frames after it. WebKit may hold its
      // first paint (and its frames) for as long as a font is pending, records no paint at
      // all, and so has nothing a font could be late for: after 5s it is released unpainted.
      const painted = () => new Promise((resolve) => {
        const since = performance.now();
        const check = () => {
          if (performance.getEntriesByType("paint").length) {
            requestAnimationFrame(() => requestAnimationFrame(resolve));
          } else if (performance.now() - since > 5000) {
            resolve();
          } else {
            setTimeout(check, 16);
          }
        };
        check();
      });
      document.addEventListener("DOMContentLoaded", () => {
        setTimeout(async () => {
          await painted();
          window.ordoBeforeFonts = geometry();
          await window.releaseOrdoFonts();
          await document.fonts.ready;
          setTimeout(() => { window.ordoAfterFonts = geometry(); }, 150);
        }, 350);
      }, { once: true });
    });
    // Release the fonts from inside the page so tracing cannot insert a
    // font-waiting snapshot between navigation and the release action.
    await page.goto(`${path}${hash}`);
    await page.waitForFunction(() => window.ordoAfterFonts);
    const { before, after } = await page.evaluate(() => ({ before: window.ordoBeforeFonts, after: window.ordoAfterFonts }));
    expect(before.width).toBe(width);
    expect(after).toEqual(before);
    if (hash) await expect(page.locator(hash)).toBeInViewport();
  });
}

test("ordo small labels share a readable size and today's marker adds no height", async ({ page }) => {
  await page.clock.install({ time: new Date("2026-07-29T23:59:00-04:00") });
  await openDatedPage(page, "/calendar/2026/07#d-2026-07-29");
  const labels = await page.locator("#d-2026-07-29 .day-mobile-weekday, #d-2026-07-29 .day-mobile-flags, #d-2026-07-29 .day-disclosures summary")
    .evaluateAll((items) => items.map((item) => ({ size: parseFloat(getComputedStyle(item).fontSize), family: getComputedStyle(item).fontFamily })));
  expect(labels.length).toBeGreaterThanOrEqual(3);
  for (const label of labels) {
    expect(label.size).toBeGreaterThanOrEqual(12);
    expect(label.family).toContain("Georgia");
  }
  const marker = (date) => page.locator(`#d-${date} .day-mobile-date`).evaluate((node) => {
    const style = getComputedStyle(node, "::after");
    return { text: style.content, visibility: style.visibility };
  });
  expect(await marker("2026-07-29")).toEqual({ text: '"Today"', visibility: "visible" });
  expect((await marker("2026-07-30")).visibility).toBe("hidden");
  const height = await page.evaluate(() => document.documentElement.scrollHeight);
  await page.clock.fastForward("02:00");
  expect((await marker("2026-07-29")).visibility).toBe("hidden");
  expect((await marker("2026-07-30")).visibility).toBe("visible");
  expect(await page.evaluate(() => document.documentElement.scrollHeight)).toBe(height);
});

test("ordo hover shading is reserved for a mouse", async ({ browser, baseURL }) => {
  for (const hasTouch of [true, false]) {
    const context = await browser.newContext({ baseURL, hasTouch, isMobile: hasTouch, viewport: { width: 390, height: 844 } });
    const page = await context.newPage();
    await page.goto("/calendar/2026/03#d-2026-03-01");
    await page.evaluate(() => document.fonts.ready);
    const row = page.locator("#d-2026-03-01");
    if (hasTouch) await row.locator(".day-office-details summary").tap();
    else await row.hover();
    const background = await row.locator(".day-feast").evaluate((node) => getComputedStyle(node).backgroundImage);
    if (hasTouch) expect(background).toBe("none");
    else expect(background).toContain("linear-gradient");
    await context.close();
  }
});

test("ordo first layout and day anchors stay put when the deferred app loads", { tag: "@webkit" }, async ({ page }) => {
  for (const width of [390, 1280]) {
    await page.setViewportSize({ width, height: 900 });
    let release;
    const ready = new Promise((resolve) => { release = resolve; });
    await page.route("**/static/app.js*", async (route) => { await ready; await route.continue(); });
    await page.goto("/calendar/2026/09#d-2026-09-14", { waitUntil: "commit" });
    const row = page.locator("#d-2026-09-14");
    await expect(row).toBeAttached();
    // Wait for the faces the first layout asked for. Not document.fonts.ready:
    // WebKit holds it until the document has loaded, which the held app.js forbids.
    await page.evaluate(() => {
      void document.body.offsetHeight;
      return Promise.all([...document.fonts].filter(face => face.status === "loading").map(face => face.loaded.catch(() => {})));
    });
    await expect(page.locator(".ordo-continuation")).toBeAttached();
    const geometry = () => page.evaluate(() => ({
      height: document.documentElement.scrollHeight,
      dayTop: document.getElementById("d-2026-09-14").getBoundingClientRect().top + scrollY,
      header: document.querySelector(".calendar-header").getBoundingClientRect().height,
    }));
    const before = await geometry();
    await expect(page.locator(".day-disclosures details[open]")).toHaveCount(0);
    release();
    await page.waitForLoadState("load");
    await expect(page.locator(".calendar-expand")).toBeVisible();
    expect(await geometry()).toEqual(before);
    await expect(row).toBeInViewport();
    await page.unroute("**/static/app.js*");
  }
});

test("ordo month navigation and full details work without JavaScript", async ({ browser, baseURL }) => {
  // In the pinned browser a no-script page cannot be inspected once it has
  // navigated, so, as in the other no-script tests, a click is checked by
  // the URL it reaches and each page read is opened in a tab of its own.
  const context = await browser.newContext({ javaScriptEnabled: false, viewport: { width: 390, height: 844 } });
  const open = async (path) => {
    const page = await context.newPage();
    await page.goto(`${baseURL}${path}`);
    return page;
  };
  // The frontispiece's strip leads to the month's own page.
  let page = await open("/calendar/2026");
  await page.getByRole("navigation", { name: "Jump to month" }).getByRole("link", { name: /^March\b/ }).click();
  await expect(page).toHaveURL(/\/calendar\/2026\/03$/);
  page = await open("/calendar/2026/03");
  const day = page.locator("#d-2026-03-01");
  await expect(day).toBeInViewport();
  await day.locator(".day-office-details > summary").click();
  await expect(day.locator(".day-office-digest")).toBeVisible();
  await expect(day.locator(".day-office-comm").first()).toBeVisible();
  await page.getByRole("navigation", { name: "Other months" }).getByRole("link", { name: /April/ }).click();
  await expect(page).toHaveURL(/\/calendar\/2026\/04$/);
  // The whole year jumps within itself.
  page = await open("/calendar/2026/all");
  await page.getByRole("navigation", { name: "Jump to month" }).getByRole("link", { name: /^November\b/ }).click();
  await expect(page.locator("#d-2026-11-01")).toBeInViewport();
  page = await open("/calendar/2026/03");
  await page.locator("#d-2026-03-01 .day-mobile-date").click();
  await expect(page).toHaveURL(/date=2026-03-01/);
  await context.close();
});

// A phone folds the rank key under "Rank key" (each rank glosses itself at a
// tap); without script, and on a wide screen, the key stands open. The shown
// month in the strip wears a gilt point above its name, clear of the year's
// course under it, and no gold underline.
test("the ordo's rank key folds on a phone, and the shown month takes a gilt point", async ({ page, browser, baseURL }) => {
  await openDatedPage(page, "/calendar/2026/03");
  const toggle = page.getByRole("button", { name: "Rank key" });
  const key = page.locator("#calendar-ranks");
  await expect(toggle).toHaveAttribute("aria-expanded", "false");
  await expect(key).toBeHidden();
  await toggle.click();
  await expect(toggle).toHaveAttribute("aria-expanded", "true");
  await expect(key).toBeVisible();
  await toggle.click();
  await expect(key).toBeHidden();
  const month = await page.locator('.month-jump [aria-current="page"]').evaluate((a) => {
    const after = getComputedStyle(a, "::before");
    const style = getComputedStyle(a);
    return { point: after.content !== "none" && after.content !== "normal", underline: style.borderBottomStyle !== "none" && style.borderBottomColor !== "rgba(0, 0, 0, 0)" };
  });
  expect(month).toEqual({ point: true, underline: false });

  await page.setViewportSize({ width: 1280, height: 900 });
  await expect(toggle).toBeHidden();
  await expect(key).toBeVisible();

  const context = await browser.newContext({ javaScriptEnabled: false, viewport: { width: 390, height: 844 } });
  const bare = await context.newPage();
  await bare.goto(`${baseURL}/calendar/2026/03`);
  await expect(bare.locator("#calendar-ranks")).toBeVisible();
  await expect(bare.locator(".calendar-ranks-toggle")).toBeHidden();
  // The key is folded from the first layout (html.js, set before app.js
  // loads), so its toggle answers on its own: a page whose app.js never runs
  // still opens it.
  const blocked = await browser.newPage({ viewport: { width: 390, height: 844 } });
  await blocked.route(/\/static\/app\.js/, (route) => route.abort());
  await blocked.goto(`${baseURL}/calendar/2026/03`);
  await expect(blocked.locator("#calendar-ranks")).toBeHidden();
  await blocked.getByRole("button", { name: "Rank key" }).click();
  await expect(blocked.locator("#calendar-ranks")).toBeVisible();
  await blocked.close();
  await context.close();
});

test("a tap on an ordo day's row opens its office details; its feast name opens the feast and its date leads to the day", async ({ page }) => {
  await openDatedPage(page, "/calendar/2026/03");
  const row = page.locator("#d-2026-03-01");
  const details = row.locator(".day-office-details");
  // Tapping the Office details summary opens details in place.
  await details.locator("summary").click();
  await expect(details).toHaveAttribute("open", "");
  await expect(page).toHaveURL(/\/calendar\/2026\/03$/);
  // Opened, its head leads on to the day, and its abbreviation glosses open notes.
  await expect(details.locator(".day-office-open")).toHaveAttribute("href", /date=2026-03-01/);
  await details.locator(".gloss-term").first().click();
  await expect(page.locator("#gloss-note")).not.toHaveClass(/closed/);
  await page.keyboard.press("Escape");
  // Tapping the summary again closes details; the rank's mark answers with its note, not the row.
  await details.locator("summary").click();
  await expect(details).not.toHaveAttribute("open", "");
  await row.locator(".day-mobile-rank").click();
  await expect(details).not.toHaveAttribute("open", "");
  await page.keyboard.press("Escape");
  // A plain feria (no feast link) still toggles details on a tap on its name.
  const feria = page.locator("#d-2026-03-02");
  await feria.locator(".day-feast-name").click();
  await expect(feria.locator(".day-office-details")).toHaveAttribute("open", "");
  await feria.locator(".day-feast-name").click();
  await expect(feria.locator(".day-office-details")).not.toHaveAttribute("open", "");
  // A feast day's inline feast link jumps straight to its feast overview page.
  await row.locator(".day-feast-name a.feast-link").click();
  await expect(page).toHaveURL(/\/feast\/lent-sunday-1\?from=ordo-2026-03-01$/);
  await page.goBack();
  await row.locator(".day-mobile-date").click();
  await expect(page).toHaveURL(/date=2026-03-01/);
});

// The summary's thumb box reaches down over the way on to the day; the link
// stands over it, so a tap there leads on rather than closing the details.
test("an open ordo day's Open this day leads to the day", async ({ page }) => {
  await openDatedPage(page, "/calendar/2026/03");
  const row = page.locator("#d-2026-03-01");
  const details = row.locator(".day-office-details");
  await details.locator("summary").click();
  await expect(details).toHaveAttribute("open", "");
  // A click checks that the link, not the summary over it, takes the tap.
  await details.locator(".day-office-open").click();
  await expect(page).toHaveURL(/date=2026-03-01/);
});

// The row's other answers: a tap that puts a mark's note away does only that;
// the wide table's empty width and its weekday toggle the row too, a second
// tap beside the open details closes them, and the date's whole cell leads to
// the day, saying the feast as it does.
test("an ordo row's tap leaves a mark's note alone, and its date's cell leads to the day", async ({ page }) => {
  await openDatedPage(page, "/calendar/2026/03");
  const row = page.locator("#d-2026-03-01");
  const details = row.locator(".day-office-details");
  const note = page.locator("#gloss-note");
  await row.locator(".day-mobile-rank").tap();
  await expect(note).not.toHaveClass(/closed/);
  // A tap on the row's blank line beside the feast link (clear of the note,
  // which hangs below the mark) dismisses the note without opening details.
  const feastLink = await row.locator(".day-feast-name a.feast-link").boundingBox();
  await page.touchscreen.tap(feastLink.x + feastLink.width + 16, feastLink.y + feastLink.height / 2);
  await expect(note).toHaveClass(/closed/);
  await expect(details).not.toHaveAttribute("open", "");
  await expect(row.locator(".day-mobile-date")).toHaveAccessibleDescription(/\S/);

  await page.setViewportSize({ width: 1280, height: 900 });
  // The row ignores a click for 300ms after a note closes (that tap's own click); a later
  // click is a new one, however soon a busy machine runs it.
  await expect.poll(() => note.evaluate((n) => Date.now() - Number(n.dataset.closedAt || 0))).toBeGreaterThanOrEqual(300);
  const wk = row.locator("td.day-wk");
  await wk.click();
  await expect(details).toHaveAttribute("open", "");
  // Open, the details take the line's width: a tap on their empty right closes them.
  const box = await details.boundingBox();
  await page.mouse.click(box.x + box.width - 4, box.y + 6);
  await expect(details).not.toHaveAttribute("open", "");
  const cell = await row.locator("td.day-num").boundingBox();
  const link = await row.locator("td.day-num a").boundingBox();
  expect(cell.height).toBeGreaterThan(link.height + 10);
  // Its corner, off the numeral (the row may still be folding shut below).
  await page.mouse.click(cell.x + 4, cell.y + 4);
  await expect(page).toHaveURL(/date=2026-03-01/);
});

test("newcomer reading key, quiet structural glosses, 3-up menu, reminders glosses, and Tabula links", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });

  // 1A + 1B + 3E on an hour page.
  await openDatedPage(page, "/lauds/2026-03-25");
  const key = page.locator("details.reading-key");
  await expect(key).not.toHaveAttribute("open", "");
  await key.locator("> summary").click();
  await expect(key).toHaveAttribute("open", "");
  await expect(key.locator(".reading-key-foot a")).toHaveAttribute("href", "/about");
  // Opening Prayer form closes How to read.
  await page.locator(".leader-selector > summary").click();
  await expect(key).not.toHaveAttribute("open", "");
  // Quiet structural glosses carry no underline at rest yet open the gloss note on tap.
  const quiet = page.locator(".gloss-quiet[data-gloss]").first();
  await expect(quiet).toHaveCSS("text-decoration-line", "none");
  await quiet.click();
  await expect(page.locator("#gloss-note")).not.toHaveClass(/closed/);
  await page.keyboard.press("Escape");
  // Hour header feast links straight to the feast page and returns to the hour.
  await page.locator(".hour-feast-link").click();
  await expect(page).toHaveURL(/\/feast\/annunciation\?from=lauds-2026-03-25$/);
  await expect(page.locator(".find-back")).toHaveText(/Lauds/);

  // 3A: Mobile menu places Ordo, Reminders, and About on one 3-up row.
  await page.locator(".site-menu > summary").click();
  const rowTops = await page.locator('.site-menu nav a[data-nav="calendar"], .site-menu nav a[data-nav="reminders"], .site-menu nav a[data-nav="about"]').evaluateAll((els) => els.map((e) => Math.round(e.getBoundingClientRect().top)));
  expect(rowTops.length).toBe(3);
  expect(Math.max(...rowTops) - Math.min(...rowTops)).toBeLessThanOrEqual(4);

  // 3B: Reminders shows plain-English gloss beneath each hour name.
  await openDatedPage(page, "/reminders");
  await expect(page.locator(".reminder-hour-gloss")).toHaveCount(7);

  // 3C + 3E: Tabula figure & Ember glosses, single-line Ember fit at 390px, moveable feast link.
  await openDatedPage(page, "/calendar/2026");
  await page.locator('.tabula-figures .gloss-term[data-gloss-title="Golden Number"]').click();
  await expect(page.locator("#gloss-note")).not.toHaveClass(/closed/);
  await page.keyboard.press("Escape");
  const emberRows = await page.locator("#tabula-ember + dl > div").evaluateAll((rows) => rows.map((r) => {
    const dt = r.querySelector("dt").getBoundingClientRect();
    const dd = r.querySelector("dd").getBoundingClientRect();
    return Math.abs(Math.round(dt.top) - Math.round(dd.top));
  }));
  expect(emberRows.length).toBe(4);
  for (const diff of emberRows) expect(diff).toBeLessThanOrEqual(4);
  await page.locator('.tabula-tables dt a.feast-link', { hasText: "Ash Wednesday" }).click();
  await expect(page).toHaveURL(/\/feast\/ash-wednesday\?from=ordo-2026$/);
  await expect(page.locator(".find-back")).toHaveText(/2026 Ordo/);

  // Quiet glosses on Feast, Tabula, and Home pages stay ununderlined at rest, stay keyboard-accessible, and open #gloss-note on tap.
  await openDatedPage(page, "/feast/st-raphael-of-brooklyn");
  for (const title of ["Greater Double", "Proper of the feast", "Collect", "From the Common"]) {
    const el = page.locator(`.gloss-quiet[data-gloss-title="${title}"]`).first();
    await expect(el).toHaveCSS("text-decoration-line", "none");
    await expect(el).toHaveAttribute("role", "button");
    await el.click();
    await expect(page.locator("#gloss-note")).not.toHaveClass(/closed/);
    await expect(page.locator("#gloss-note .gloss-title")).toHaveText(title);
    await page.keyboard.press("Escape");
  }

  await openDatedPage(page, "/?date=2026-12-26");
  const octave = page.locator('.octave-note .gloss-quiet[data-gloss-title="Octave"]');
  await expect(octave).toHaveCSS("text-decoration-line", "none");
  await expect(octave).toHaveAttribute("role", "button");
  await octave.click();
  await expect(page.locator("#gloss-note")).not.toHaveClass(/closed/);
  await page.keyboard.press("Escape");
});

// One theme: overflow and touch targets are geometry, which themes share
// (held page-wide by "themes never change layout").
for (const width of [320, 390, 768, 1280]) {
  test(`ordo navigation fits ${width}px with full touch targets`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 });
    await openDatedPage(page, "/calendar/2026/09#d-2026-09-14");
    await expect(page.locator('.month-jump [aria-current="page"]')).toHaveText("Sep");
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(width);
    for (const selector of [".year-nav a", ".month-jump a", ".calendar-expand", ".ordo-continuation a"]) {
      const boxes = await page.locator(selector).evaluateAll((items) => items.map((item) => ({ width: item.getBoundingClientRect().width, height: item.getBoundingClientRect().height })));
      for (const box of boxes) {
        expect(box.width).toBeGreaterThanOrEqual(44);
        expect(box.height).toBeGreaterThanOrEqual(44);
      }
    }
  });
}

test("ordo print reveals the office digest without changing screen disclosures", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await openDatedPage(page, "/calendar/2026/03");
  const day = page.locator("#d-2026-03-01");
  await expect(day.locator(".day-office-digest")).toBeHidden();
  await page.emulateMedia({ media: "print" });
  // Rendered, though its <details> stays closed: Playwright's WebKit counts
  // anything in a closed <details> as hidden, so ask the engine itself.
  const rendered = locator => locator.evaluate(el => el.checkVisibility() && el.getBoundingClientRect().height > 0);
  await expect.poll(() => rendered(day.locator(".day-office-digest"))).toBe(true);
  await expect.poll(() => rendered(day.locator(".day-office-comm").first())).toBe(true);
  await expect(page.locator(".calendar-tools")).toBeHidden();
  await expect(page.locator(".ordo-continuation")).toBeHidden();
  await page.emulateMedia({ media: "screen" });
  await expect(day.locator(".day-office-digest")).toBeHidden();
});

for (const theme of ["light", "dark"]) {
  test(`ordo navigation and day rows are accessible in ${theme}`, async ({ page }) => {
    await openDatedPage(page, "/calendar/2026/01", theme);
    // A representative month covers the repeated table and disclosure markup.
    const results = await new AxeBuilder({ page })
      .include(".calendar-header").include(".month-jump").include(".calendar-tools").include("#january").include(".ordo-continuation")
      .withTags(["wcag2a", "wcag2aa", "wcag21aa"]).analyze();
    expect(violationFingerprints(results)).toEqual([]);
    await openDatedPage(page, "/calendar/2026", theme);
    const frontispiece = await new AxeBuilder({ page })
      .include(".calendar-header").include(".month-jump").include(".tabula")
      .withTags(["wcag2a", "wcag2aa", "wcag21aa"]).analyze();
    expect(violationFingerprints(frontispiece)).toEqual([]);
  });
}

test("ordo Today leads back to the current year from an archive", async ({ page }) => {
  await page.clock.install({ time: new Date("2026-09-12T12:00:00-04:00") });
  for (const path of ["/calendar/2025", "/calendar/2025/09", "/calendar/2026/08", "/calendar/2025/all"]) {
    await page.goto(path);
    await expect(page.locator("#calendar-today-link"), path).toHaveAttribute("href", "/calendar/2026/09#d-2026-09-12");
  }
  // Today's own month jumps to its row.
  await page.goto("/calendar/2026/09");
  await expect(page.locator("#calendar-today-link")).toHaveAttribute("href", "#d-2026-09-12");
  // The strip marks this month in its own year alone.
  await page.goto("/calendar/2026");
  await expect(page.locator(".month-jump .is-today-month")).toHaveText("Sep");
  await expect(page.locator(".month-jump .is-today-month")).toHaveAttribute("aria-label", "September, this month");
  await page.goto("/calendar/2025");
  await expect(page.locator(".month-jump .is-today-month")).toHaveCount(0);
});

test("the strip's month marker moves with the month at midnight", async ({ page }) => {
  await page.clock.install({ time: new Date("2026-09-30T23:59:00-04:00") });
  await openDatedPage(page, "/calendar/2026/09");
  const september = page.locator('.month-jump [data-month="2026-09"]');
  const october = page.locator('.month-jump [data-month="2026-10"]');
  await expect(september).toHaveClass(/is-today-month/);
  await page.clock.fastForward("02:00");
  await expect(september).not.toHaveClass(/is-today-month/);
  await expect(september).toHaveAttribute("aria-label", "September");
  await expect(october).toHaveClass(/is-today-month/);
  await expect(october).toHaveAttribute("aria-label", "October, this month");
  await expect(page.locator(".month-jump .is-today-month")).toHaveCount(1);
  // The lozenge goes with it, to the first of October's 31sts along the course.
  await expect(october).toHaveAttribute("style", /--today-x: 1\.613%/);
  await expect(september).not.toHaveAttribute("style", /--today-x/);
});

test("the year's course runs under the strip, for the eye alone", { tag: "@webkit" }, async ({ page }) => {
  await page.clock.install({ time: new Date("2026-11-13T12:00:00-05:00") });
  for (const [width, path] of [[390, "/calendar/2026"], [390, "/calendar/2026/11"], [1280, "/calendar/2026"]]) {
    await page.setViewportSize({ width, height: 844 });
    await openDatedPage(page, path);
    const m = await page.evaluate(() => {
      const nav = document.querySelector(".month-jump").getBoundingClientRect();
      const links = [...document.querySelectorAll(".month-jump a")];
      const bands = links.map((a) => {
        const band = a.querySelector(".month-course");
        const r = band.getBoundingClientRect();
        const rects = [...band.querySelectorAll("rect")];
        return {
          hidden: band.getAttribute("aria-hidden"),
          top: r.top - a.getBoundingClientRect().bottom,
          height: r.height,
          left: r.left - a.getBoundingClientRect().left,
          width: r.width - a.getBoundingClientRect().width,
          days: rects.reduce((n, rect) => n + Number(rect.getAttribute("width")), 0),
          fills: rects.map((rect) => getComputedStyle(rect).fill),
          below: r.bottom <= nav.bottom,
        };
      });
      const today = document.querySelector(".month-jump a.is-today-month");
      const t = today.getBoundingClientRect();
      const after = getComputedStyle(today, "::after");
      const band = today.querySelector(".month-course").getBoundingClientRect();
      return {
        bands,
        text: links.map((a) => a.textContent),
        // The lozenge's centre, from its own left and the translate that centres it.
        lozengeX: parseFloat(after.left) / t.width,
        lozengeBelowBand: t.bottom + 9.5 - parseFloat(after.height) * Math.SQRT2 / 2 >= band.bottom,
        lozengeInNav: t.bottom + 9.5 + parseFloat(after.height) * Math.SQRT2 / 2 <= nav.bottom + 1,
      };
    });
    expect(m.text.join(" "), path).toBe("Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec");
    for (const [i, b] of m.bands.entries()) {
      expect(b.hidden, `${path} ${i}`).toBe("true");
      expect(b.height, `${path} ${i}`).toBe(3);
      expect(Math.abs(b.left) + Math.abs(b.width), `${path} ${i}`).toBeLessThan(0.01);
      expect(b.top, `${path} ${i}`).toBeGreaterThan(0);
      expect(b.below, `${path} ${i}`).toBe(true);
      // Every fill is a pigment, never the default black of an unset --day-color.
      expect(b.fills.every((f) => f !== "rgb(0, 0, 0)" && f !== "none"), `${path} ${i}`).toBe(true);
    }
    expect(m.bands.map((b) => b.days), path).toEqual([31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]);
    expect(m.lozengeX, path).toBeCloseTo(12.5 / 31, 3);
    expect(m.lozengeBelowBand, path).toBe(true);
    expect(m.lozengeInNav, path).toBe(true);
  }
  // The band adds nothing to what is read: the strip's links keep their names alone.
  const tree = await page.locator(".month-jump").ariaSnapshot();
  expect(tree).not.toMatch(/img|graphics|svg/i);
  expect(tree).toContain('link "November, this month"');
});

test("the year's course is laid in once a session, on the frontispiece alone", async ({ browser }) => {
  // The strokes running on the bands, and each band's clip now.
  const strokes = (page) => page.evaluate(() => ({
    held: document.documentElement.hasAttribute("data-course-lay"),
    running: document.getAnimations().filter((a) => a.effect && a.effect.target && a.effect.target.closest(".month-course")).length,
  }));
  // Each stroke is held at its start the moment it begins, so what is read does not depend on
  // how long the page took to load.
  const hold = () => {
    const animate = Element.prototype.animate;
    Element.prototype.animate = function (...args) {
      const a = animate.apply(this, args);
      if (this.closest && this.closest(".month-course")) a.pause();
      return a;
    };
  };
  const ctx = await browser.newContext({ viewport: { width: 390, height: 844 } });
  await ctx.addInitScript(hold);
  const page = await ctx.newPage();
  // A month page never lays it.
  await page.goto("/calendar/2026/11");
  expect(await strokes(page)).toEqual({ held: false, running: 0 });
  // The first frontispiece of the session does: twelve strokes, one front.
  await page.goto("/calendar/2026");
  expect(await strokes(page)).toEqual({ held: false, running: 12 });
  const front = await page.evaluate(() => {
    const anims = document.getAnimations().filter((a) => a.effect.target.closest(".month-course"));
    anims.forEach((a) => a.pause());
    const at = (t) => anims.map((a) => {
      a.currentTime = t;
      return getComputedStyle(a.effect.target).clipPath;
    });
    const total = anims[0].effect.getComputedTiming().duration;
    return { total, start: at(0), mid: at(total / 2), end: at(total) };
  });
  expect(front.total).toBe(815);
  expect(front.start.every((c) => c === "inset(0px 100% 0px 0px)")).toBe(true);
  expect(front.end.every((c) => c === "inset(0px 0% 0px 0px)")).toBe(true);
  // Halfway through, the front stands mid-year: January laid, December not begun.
  expect(front.mid[0]).toMatch(/^inset\(0px 0%/);
  expect(front.mid[11]).toBe("inset(0px 100% 0px 0px)");
  // Not again this session, in this year or another.
  await page.goto("/calendar/2027");
  expect(await strokes(page)).toEqual({ held: false, running: 0 });
  // Nor on the way back, even with the session's memory gone.
  await page.goto("/calendar/2026/11");
  await page.evaluate(() => sessionStorage.clear());
  await page.goBack();
  await expect(page).toHaveURL(/\/calendar\/2027$/);
  expect(await strokes(page)).toEqual({ held: false, running: 0 });
  await ctx.close();
  // Under reduced motion the band is simply there.
  const still = await browser.newContext({ viewport: { width: 390, height: 844 }, reducedMotion: "reduce" });
  await still.addInitScript(hold);
  const quiet = await still.newPage();
  await quiet.goto("/calendar/2026");
  expect(await strokes(quiet)).toEqual({ held: false, running: 0 });
  expect(await quiet.locator(".month-course svg").first().evaluate((svg) => getComputedStyle(svg).clipPath)).toBe("none");
  await still.close();
});

test("Tabula dates stay whole at the narrowest width and largest text", async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 844 });
  await page.addInitScript(() => localStorage.setItem("office-text-size", "large"));
  await openDatedPage(page, "/calendar/2026");
  const dates = await page.locator(".tabula-tables dd").evaluateAll((items) => items.map((dd) => ({
    text: dd.textContent,
    lines: dd.getClientRects().length && Math.round(dd.getBoundingClientRect().height / parseFloat(getComputedStyle(dd).lineHeight)),
    right: Math.round(dd.getBoundingClientRect().right),
    edge: Math.round(dd.parentElement.getBoundingClientRect().right),
  })));
  expect(dates.length).toBe(11);
  for (const date of dates) {
    expect(date.lines, date.text).toBe(1);
    expect(date.right, date.text).toBe(date.edge);
  }
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(320);
});

test("links into the year from before month pages still reach their day", { tag: "@webkit" }, async ({ page }) => {
  // The year page replaces itself while it parses, so its own load never comes; WebKit has been
  // seen to leave the goto waiting on it. The URL and viewport checks wait for the month page.
  await page.goto("/calendar/2026#d-2026-09-12", { waitUntil: "commit" });
  await expect(page).toHaveURL(/\/calendar\/2026\/09#d-2026-09-12$/);
  await expect(page.locator("#d-2026-09-12")).toBeInViewport();
  await page.goto("/calendar/2026?form=priest#march", { waitUntil: "commit" });
  await expect(page).toHaveURL(/\/calendar\/2026\/03\?form=priest$/);
  // The frontispiece itself, and its own anchors, stay put.
  await page.goto("/calendar/2026#tabula-heading");
  await expect(page).toHaveURL(/\/calendar\/2026#tabula-heading$/);
});

test("the foreground Ordo moves rather than duplicates its today marker at midnight", async ({
  page,
}) => {
  await page.clock.install({ time: new Date("2026-07-29T23:59:00-04:00") });
  await openDatedPage(page, "/calendar/2026/07");

  const oldToday = page.locator("#d-2026-07-29");
  const newToday = page.locator("#d-2026-07-30");
  await expect(oldToday).toHaveClass(/is-today/);
  await expect(oldToday).toHaveAttribute("aria-current", "date");

  await page.clock.fastForward("02:00");

  await expect(oldToday).not.toHaveClass(/is-today/);
  await expect(oldToday).not.toHaveAttribute("aria-current", "date");
  await expect(newToday).toHaveClass(/is-today/);
  await expect(newToday).toHaveAttribute("aria-current", "date");
  await expect(page.locator(".month-table tr.is-today")).toHaveCount(1);
});

test("an office left open in the foreground offers today after midnight", async ({ page }) => {
  const today = await serverTodaySlug(page);
  const midnight = await page.evaluate((slug) => {
    // This executes in Playwright's configured America/New_York timezone, so
    // local midnight and the next date stay correct in EST, EDT, and at a
    // year boundary without baking in an offset.
    const before = new Date(`${slug}T23:59:00`);
    const after = new Date(before.getTime() + 2 * 60 * 1000);
    const dateSlug = (d) =>
      `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
    return { before: before.getTime(), tomorrow: dateSlug(after) };
  }, today);

  await page.clock.install({ time: new Date(midnight.before) });
  await openDatedPage(page, `/lauds/${today}`);

  await expect(page.locator(".not-today-notice")).toHaveCount(0);
  await page.clock.fastForward("02:00");

  const notice = page.locator(".not-today-notice");
  await expect(notice).toBeVisible();
  await expect(notice).toHaveAttribute("role", "status");
  await expect(notice.getByRole("link", { name: "Go to today" })).toHaveAttribute(
    "href",
    `/lauds/${midnight.tomorrow}`,
  );
});
