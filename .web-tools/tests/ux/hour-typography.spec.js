import { expect, test } from "@playwright/test";
import { testDate, openDatedPage, fallbackInitials, choosePreference, rowStartsIn, openingTextLines, openingsTextLines, expectInitialInkClear, serverTodaySlug, choosePrayerForm } from "../helpers.js";

// The lozenge carries the day's liturgical colour; the colour is the same in
// either theme, so one theme suffices.
test("hour titles set their sign in the rule and the day's colour in the lozenge", async ({ page }) => {
  const title = async () => page.evaluate(() => {
    const heading = document.querySelector(".hour-header h1");
    const headpiece = document.querySelector(".hour-header .ornament-headpiece");
    return {
      lozenge: getComputedStyle(heading, "::after").backgroundColor,
      sign: headpiece.querySelector("span").dataset.sign || "cross",
    };
  });
  // Lauds keeps the sun, Vespers and Compline the moon, the little hours
  // the cross.
  await openDatedPage(page, "/lauds/2026-09-28");
  const green = await title();
  expect(green.sign).toBe("sun");
  await openDatedPage(page, "/lauds/2026-06-29");
  const red = await title();
  expect(red.lozenge).toBe("rgb(176, 42, 36)");
  expect(red.lozenge).not.toBe(green.lozenge);
  await openDatedPage(page, "/terce/2026-03-31");
  expect((await title()).sign).toBe("cross");
  await openDatedPage(page, "/vespers/2026-03-31");
  expect((await title()).sign).toBe("moon");
  await expect(page.locator(".hour-header .ornament-headpiece > span")).toBeVisible();
});

// The headpiece's box is one height whatever sign it carries, so the title
// stands at the same place on every hour of a day.
test("hour titles stand at one height under the sun, the moon and the cross", async ({ page }) => {
  const titleTop = async (hour) => {
    await openDatedPage(page, `/${hour}/2026-03-31`);
    return page.evaluate(() => document.querySelector(".hour-header h1").getBoundingClientRect().top);
  };
  const lauds = await titleTop("lauds");
  expect(Math.abs((await titleTop("terce")) - lauds)).toBeLessThan(0.5);
  expect(Math.abs((await titleTop("vespers")) - lauds)).toBeLessThan(0.5);
});

// The date and the season share one muted line, so its separator never ends
// a line; the day's name stands under them in the text's ink, a size up.
test("the hour's date line never strands its separator", async ({ page }) => {
  await openDatedPage(page, "/lauds/2026-03-31");
  const parts = page.locator(".hour-meta-part");
  await expect(parts).toHaveCount(3);
  await expect(page.locator(".hour-meta-sep")).toHaveCount(1);
  const rows = async () => parts.evaluateAll((els) => els.map((el) => Math.round(el.getBoundingClientRect().top)));
  for (const width of [320, 390, 1280]) {
    await page.setViewportSize({ width, height: 900 });
    const [date, season, feast] = await rows();
    expect(date).toBe(season);
    expect(feast).toBeGreaterThan(date);
    await expect(page.locator(".hour-meta-sep")).toBeVisible();
  }
  const ink = await page.evaluate(() => {
    const feast = getComputedStyle(document.querySelector(".hour-meta-feast"));
    const meta = getComputedStyle(document.querySelector(".hour-meta"));
    return { feast: feast.color, text: getComputedStyle(document.body).color, larger: parseFloat(feast.fontSize) > parseFloat(meta.fontSize) };
  });
  expect(ink.feast).toBe(ink.text);
  expect(ink.larger).toBe(true);
});

// A reader's browser text at 200% (Android Chrome's largest text scaling):
// nothing runs off a phone, the date and season stand one above the other
// with no stranded dot, and the date breaks only after its weekday.
test("an hour at the browser's 200% text stays on a phone's screen", async ({ page, browserName }) => {
  test.skip(browserName !== "chromium", "font sizes are set through Chromium's DevTools protocol");
  await page.setViewportSize({ width: 375, height: 667 });
  const cdp = await page.context().newCDPSession(page);
  await cdp.send("Page.enable");
  await cdp.send("Page.setFontSizes", { fontSizes: { standard: 32, fixed: 26 } });
  // Names hold their short words together, never more than two to a piece, and
  // a long name still keeps to the screen: the ordo's narrow name column, Find,
  // and the feast pages' headings.
  for (const path of ["/lauds/2027-03-26", "/compline/2026-11-02", "/vespers/2026-12-25", "/feast/st-benedict",
    "/feast/purification-bvm", "/feast/good-friday", "/calendar/2026/08", "/calendar/2026/04", "/calendar/find?q=st", "/"]) {
    await openDatedPage(page, path);
    expect(await page.evaluate(() => document.documentElement.scrollWidth), path).toBeLessThanOrEqual(375);
  }
  await openDatedPage(page, "/vespers/2026-12-25");
  await expect(page.locator(".hour-meta-sep")).toBeHidden();
  const rows = await page.locator(".hour-meta-line > .hour-meta-part").evaluateAll((els) => els.map((el) => el.getBoundingClientRect().top));
  expect(rows[1]).toBeGreaterThan(rows[0]);
  await expect(page.locator(".hour-meta-day")).toHaveText("December 25, 2026");
  // Stacked, the date button stands centred like the lines under it.
  const [date, meta] = await page.evaluate(() => [".hour-meta-date", ".hour-meta"].map((s) => {
    const r = document.querySelector(s).getBoundingClientRect();
    return (r.left + r.right) / 2;
  }));
  expect(Math.abs(date - meta)).toBeLessThan(1);
  // The picker opened: the day's turn and the month keep to the screen.
  await page.locator("button.hour-meta-date").click();
  await expect(page.locator(".date-picker")).toBeVisible();
  expect(await page.evaluate(() => Math.max(...[...document.querySelectorAll(".hour-date-nav *")]
    .map((el) => el.getBoundingClientRect()).filter((r) => r.width).map((r) => r.right)))).toBeLessThanOrEqual(375.5);
});

// Away from today the header says "Go to today" once, above the picker.
test("the open picker does not repeat the header's Go to today", async ({ page }) => {
  await openDatedPage(page, "/sext/2026-12-25");
  await expect(page.locator(".not-today-link")).toBeVisible();
  await page.locator("button.hour-meta-date").click();
  await expect(page.locator(".date-picker")).toBeVisible();
  await expect(page.locator(".day-nav .today-link")).toBeHidden();
});

// A thumb's box drawn round a few small words never takes another control's
// ground: "Go to today" under the feast's name, and "Report a problem" over
// the app link, answer on every point of their own 44px boxes.
test("the header's feast link and the footer's app link leave their neighbours' boxes alone", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 800 });
  await page.addInitScript(() => document.documentElement.setAttribute("data-platform", "android"));
  const owned = (selector) => page.evaluate((selector) => {
    const link = [...document.querySelectorAll(selector)].find((el) => el.getClientRects().length);
    link.scrollIntoView({ block: "center" });
    const box = link.getBoundingClientRect();
    let mine = 0;
    let all = 0;
    for (let x = box.left + 1; x < box.right - 1; x += 3) {
      for (let y = box.top + 1; y < box.bottom - 1; y += 2) {
        all += 1;
        if (document.elementFromPoint(x, y)?.closest("a, button") === link) mine += 1;
      }
    }
    return { share: mine / all, height: box.height };
  }, selector);
  for (const path of ["/lauds/2026-12-26", "/lauds/2026-11-02"]) {
    await openDatedPage(page, path);
    const notice = await owned(".not-today-notice .not-today-link");
    expect(notice.height, path).toBeGreaterThanOrEqual(44);
    expect(notice.share, path).toBe(1);
    expect((await owned("footer .report-issue a")).share, path).toBe(1);
  }
});

// On a first-class day the frame narrows the measure: each disclosure under
// the title keeps one line, its caret beside its words, and where the two do
// not fit side by side they stand one above the other.
test("the hour's disclosures never break inside themselves", async ({ page }) => {
  for (const [width, size] of [[390, "default"], [375, "default"], [320, "default"], [375, "large"]]) {
    await page.setViewportSize({ width, height: 844 });
    await page.addInitScript((s) => localStorage.setItem("office-text-size", s), size);
    await openDatedPage(page, "/vespers/2026-12-25");
    // The fallback face is wider than EB Garamond: measure the face the reader gets.
    await page.evaluate(() => document.fonts.ready);
    const boxes = await page.locator(".hour-context-controls > details > summary:visible").evaluateAll((els) =>
      els.map((el) => {
        const r = el.getBoundingClientRect();
        const range = document.createRange();
        range.selectNodeContents(el);
        const tops = [...range.getClientRects()].filter((q) => q.width > 1).map((q) => q.top);
        // Spans of other faces sit a pixel or two apart on one line; a second line is a line below.
        const lines = 1 + tops.filter((t) => t - Math.min(...tops) > 8).length;
        return { left: r.left, right: r.right, height: r.height, lines: Math.min(lines, 2) };
      }),
    );
    for (const box of boxes) {
      expect(box.lines, `${width} ${size}`).toBe(1);
      expect(box.height).toBeGreaterThanOrEqual(44);
      expect(box.left).toBeGreaterThanOrEqual(0);
      expect(box.right).toBeLessThanOrEqual(width);
    }
  }
});

// A psalm's Latin incipit shares the label's line with a dot between them,
// or stands on its own line beneath without the dot: the dot never ends a
// line alone. Sunday Lauds has Psalm 93's long title, stacked on a phone, and
// the Song of the Three Children, whose name and incipit may outrun even a
// laptop's measure (Chromium's, not WebKit's): its name stays whole and the
// incipit goes beneath.
test("psalm titles stack their Latin incipit without a stranded dot", async ({ page }) => {
  await openDatedPage(page, "/lauds/2026-11-01");
  const labels = page.locator(".item-label:has(.label-sep)");
  expect(await labels.count()).toBeGreaterThan(3);
  // Only the shown prayer form's labels have a box to measure.
  const check = async () => labels.evaluateAll((els) => els.filter((el) => el.getBoundingClientRect().height > 0).map((el) => {
    const sep = el.querySelector(".label-sep");
    const incipit = el.querySelector(".psalm-incipit");
    const stacked = el.classList.contains("stacked");
    const sepShown = getComputedStyle(sep).display !== "none";
    const lines = Math.round(incipit.getBoundingClientRect().top) > Math.round(el.getBoundingClientRect().top) + 2;
    return { stacked, psalm: Boolean(el.closest(".psalm")), ok: stacked ? !sepShown && lines : sepShown && !lines };
  }));
  const phone = await check();
  expect(phone.every((l) => l.ok)).toBe(true);
  expect(phone.some((l) => l.stacked)).toBe(true);
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.waitForFunction(() => !document.querySelector(".psalm > .item-label.stacked"));
  const laptop = await check();
  expect(laptop.every((l) => l.ok)).toBe(true);
  expect(laptop.filter((l) => l.psalm).every((l) => !l.stacked)).toBe(true);
});

// Every threshold between the office's parts carries the painted cross,
// including the Chapter's and the Hymn's headings, which open their own
// element rather than the list.
test("Chapter and Hymn headings carry the section cross", async ({ page }) => {
  await openDatedPage(page, "/lauds/2026-03-31");
  const marks = await page.evaluate(() => {
    const mark = (sel) => {
      const el = document.querySelector(sel);
      const cs = getComputedStyle(el, "::before");
      return { height: parseFloat(cs.height), mask: cs.maskImage || cs.webkitMaskImage };
    };
    return {
      responsory: mark(".elements > .section-heading:not(:first-child)"),
      chapter: mark(".elements > .chapter > .section-heading"),
      hymn: mark(".elements > .hymn > .section-heading"),
    };
  });
  expect(marks.chapter.height).toBeGreaterThan(5);
  expect(marks.chapter).toEqual(marks.responsory);
  expect(marks.hymn).toEqual(marks.responsory);
});

// iOS Safari sends a click only to what it judges tappable; a tap on the
// page's text or the header's bare bar produces none, so the overlays must not
// wait on a click to hear a tap outside them. Mimic that here by swallowing
// every click whose target is not a control before the page's listeners see it.
test("menus put away on a tap iOS Safari sends no click for", { tag: "@webkit" }, async ({ page }) => {
  await page.addInitScript(() => {
    window.addEventListener("click", (e) => {
      if (!e.target.closest("a, button, input, select, textarea, label, summary")) {
        e.stopImmediatePropagation();
      }
    }, true);
  });
  await openDatedPage(page, `/lauds?date=${testDate}`);

  const menu = page.locator(".site-menu");
  await page.getByText("Menu", { exact: true }).tap();
  await expect(menu).toHaveAttribute("open", "");
  // Beside the word, on the header's bar: still outside the menu's summary.
  // WebKit moves this tap's click onto the summary; it must not reopen it.
  const shell = await page.locator(".site-nav-shell").boundingBox();
  await page.touchscreen.tap(shell.x + shell.width - 2, shell.y + shell.height / 2);
  await expect(menu).not.toHaveAttribute("open", "");
  await page.getByText("Menu", { exact: true }).tap();
  await expect(menu).toHaveAttribute("open", "");
  // The page under the open menu is inert, so the tap lands on the body
  // beneath the footer's words: tapped where they are, not at the element.
  const footerLine = await page.locator("footer > p").first().boundingBox();
  await page.touchscreen.tap(footerLine.x + footerLine.width / 2, footerLine.y + footerLine.height / 2);
  await expect(menu).not.toHaveAttribute("open", "");
  // The word itself still closes it as well as opening it.
  await page.getByText("Menu", { exact: true }).tap();
  await page.getByText("Menu", { exact: true }).tap();
  await expect(menu).not.toHaveAttribute("open", "");

  // A wide iPad's Settings is the same kind of overlay.
  await page.setViewportSize({ width: 1024, height: 768 });
  const settings = page.locator(".site-settings");
  await settings.locator("summary").tap();
  await expect(settings).toHaveAttribute("open", "");
  await page.locator("footer > p").first().tap();
  await expect(settings).not.toHaveAttribute("open", "");
});

// The header's overlays are one state: at most one is open, and crossing the
// breakpoint puts it away, so a Settings opened wide does not come back after a
// trip through the phone layout (iOS and Android hold the same Overlay).
test("crossing the breakpoint puts the header's overlay away", { tag: "@webkit" }, async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 768 });
  await openDatedPage(page, `/lauds?date=${testDate}`);
  const menu = page.locator(".site-menu");
  const settings = page.locator(".site-settings");
  await settings.locator("summary").click();
  await expect(settings).toHaveAttribute("open", "");

  await page.setViewportSize({ width: 390, height: 844 });
  await expect(settings).not.toHaveAttribute("open", "");
  await expect(menu).not.toHaveAttribute("open", "");
  await page.getByText("Menu", { exact: true }).click();
  await expect(menu).toHaveAttribute("open", "");

  // Wide again: the menu is the desktop nav, and Settings stays shut.
  await page.setViewportSize({ width: 1024, height: 768 });
  await expect(menu).toHaveAttribute("open", "");
  await expect(settings).not.toHaveAttribute("open", "");
  await expect(page.locator(".settings-prefs")).toBeHidden();
  // Escape still finds the overlay open now, whichever it is.
  await settings.locator("summary").click();
  await page.keyboard.press("Escape");
  await expect(settings).not.toHaveAttribute("open", "");
  await expect(settings.locator("summary")).toBeFocused();
});

test("desktop navigation and frontispiece remain composed", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await openDatedPage(page, `/?date=${testDate}`);

  await expect(page.locator(".site-menu")).toHaveAttribute("open", "");
  // The frontispiece is home's hour directory; the header does not repeat it.
  const primary = page.getByRole("navigation", { name: "Primary" });
  await expect(primary.getByRole("link", { name: "Ordo", exact: true })).toBeVisible();
  await expect(primary.locator('[data-nav="hour"]')).toHaveCount(0);
  await expect(page.locator(".menu-prefs")).toBeHidden();
  // The preferences wait under Settings at the end of the header; the page
  // ends in its footer line alone.
  const settings = page.locator(".site-settings");
  await expect(settings).not.toHaveAttribute("open", "");
  await expect(page.locator(".settings-prefs")).toBeHidden();
  await expect(page.locator("footer").getByRole("button")).toHaveCount(0);
  await settings.locator("summary").click();
  await expect(page.locator(".settings-prefs").getByRole("button", { name: "Apse", exact: true })).toBeVisible();
  // An overlay: a preference chosen inside leaves it open, a tap outside or Escape puts it away.
  await page.locator(".settings-prefs").getByRole("button", { name: "Nave", exact: true }).click();
  await expect(settings).toHaveAttribute("open", "");
  // It opens below the header and lies over the page, not under the niche.
  const [header, panel] = await Promise.all([
    page.locator(".site-header").boundingBox(),
    page.locator(".settings-prefs").boundingBox(),
  ]);
  expect(panel.y).toBeGreaterThanOrEqual(header.y + header.height - 1);
  const onTop = await page.evaluate(({ x, y }) => document.elementFromPoint(x, y)?.closest(".settings-prefs") !== null, {
    x: panel.x + panel.width / 2,
    y: panel.y + panel.height - 8,
  });
  expect(onTop).toBe(true);
  await page.locator("footer").click();
  await expect(settings).not.toHaveAttribute("open", "");
  await settings.locator("summary").click();
  await page.keyboard.press("Escape");
  await expect(settings).not.toHaveAttribute("open", "");
  await expect(settings.locator("summary")).toBeFocused();
  await expect(page.getByRole("heading", { name: "Morning", exact: true })).toBeVisible();
  await expect(page.getByRole("heading", { name: "Evening", exact: true })).toBeVisible();
  await expect(page.locator(".home-hour-links.is-ruled")).toHaveCount(1);
  const rules = await page.evaluate(() => {
    const isVisibleRule = (width, style, color) => {
      const alpha = color.match(/^rgba?\([^,]+,[^,]+,[^,]+(?:,\s*([^)]+))?\)$/)?.[1];
      const alphaValue = alpha === undefined ? 1 : Number.parseFloat(alpha);
      return (
        parseFloat(width) >= 1 &&
        style === "solid" &&
        color !== "transparent" &&
        alphaValue > 0
      );
    };
    const rule = (el, side) => {
      const style = getComputedStyle(el);
      return isVisibleRule(
        style.getPropertyValue(`border-${side}-width`),
        style.getPropertyValue(`border-${side}-style`),
        style.getPropertyValue(`border-${side}-color`),
      );
    };
    const directory = document.querySelector(".home-hour-links");
    const label = document.querySelector(".home-hour-group-label");
    const dividedHour = document.querySelector(".home-hour-group-morning .home-hour-link + .home-hour-link");
    const finalGroup = document.querySelector(".home-hour-group:last-of-type");
    const point = getComputedStyle(dividedHour, "::before");
    return {
      // The table is ruled by hand (app.js), so its CSS borders stand down:
      // a frame and the joints between bands, drawn as the painter's lines.
      ruled: directory.classList.contains("is-ruled"),
      ruledLines: directory.querySelectorAll(":scope > svg.home-rules path").length > 0,
      directoryLeft: rule(directory, "left"),
      directoryRight: rule(directory, "right"),
      finalGroupBottom: rule(finalGroup, "bottom"),
      // The periods are the margin's index with no cell or upright of their
      // own, and neighbouring hours are parted by a gilt point, not a rule.
      labelRight: rule(label, "right"),
      dividedHourLeft: rule(dividedHour, "left"),
      giltPoint: point.content !== "none" && parseFloat(point.width) < 5,
    };
  });
  expect(rules).toEqual({
    ruled: true,
    ruledLines: true,
    directoryLeft: false,
    directoryRight: false,
    finalGroupBottom: false,
    labelRight: false,
    dividedHourLeft: false,
    giltPoint: true,
  });
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth + 1),
  ).toBe(false);
});

test("desktop frontispiece fits its breakpoint and reader sizes", async ({ page }) => {
  await page.addInitScript(() => localStorage.removeItem("office-text-size"));

  for (const width of [701, 1024, 1280]) {
    await page.setViewportSize({ width, height: 900 });
    await openDatedPage(page, `/?date=${testDate}`);

    for (const size of ["default", "large", "small"]) {
      if (size !== "default") {
        await choosePreference(page, size === "large" ? "Larger text" : "Smaller text");
      }

      const geometry = await page.evaluate(() => {
        const hero = document.querySelector(".home-hero").getBoundingClientRect();
        const targetHeights = Array.from(document.querySelectorAll("a.home-hour-link")).map(
          (link) => link.getBoundingClientRect().height,
        );
        return {
          overflows: document.documentElement.scrollWidth > window.innerWidth + 1,
          heroContained: hero.left >= 0 && hero.right <= window.innerWidth,
          shortestTarget: Math.min(...targetHeights),
        };
      });
      expect(geometry.overflows, `${width}px/${size} should not overflow`).toBe(false);
      expect(geometry.heroContained, `${width}px/${size} should contain the frame`).toBe(true);
      expect(geometry.shortestTarget, `${width}px/${size} hour targets`).toBeGreaterThanOrEqual(44);

      if (size === "large") {
        await choosePreference(page, "Default text size");
      }
    }
  }
});

test("appearance and text size choices persist across prayer navigation", async ({ page }) => {
  await page.goto(`/?date=${testDate}`);

  // A passive visit must not invent a stored preference.
  expect(await page.evaluate(() => localStorage.getItem("office-text-size"))).toBeNull();
  await expect(page.locator("html")).not.toHaveAttribute("data-text-size", /./);

  await choosePreference(page, "Apse");
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  await choosePreference(page, "Larger text");
  await expect(page.locator("html")).toHaveAttribute("data-text-size", "large");

  await page.goto(`/lauds/${testDate}`);
  await expect(page.getByRole("heading", { name: "Lauds", exact: true })).toBeVisible();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  await expect(page.locator("html")).toHaveAttribute("data-text-size", "large");
  // Both copies (menu and Settings) reflect the stored choice.
  const large = page.locator('.text-size-option[data-text-size-choice="large"]');
  await expect(large).toHaveCount(2);
  for (const button of await large.all()) await expect(button).toHaveAttribute("aria-pressed", "true");
});

test("the last setting stays reachable on a short screen while the header stays in view", async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem("office-text-size", "large"));
  for (const width of [320, 812]) {
    await page.setViewportSize({ width, height: 375 });
    await openDatedPage(page, `/lauds/${testDate}`);
    const summary = page.locator(width > 700 ? ".site-settings > summary" : ".site-menu > summary");
    await summary.click();
    const panel = page.locator(width > 700 ? ".settings-prefs" : ".site-menu-panel");
    await expect(panel).toBeVisible();
    if (width === 320) {
      await page.evaluate(() => document.documentElement.style.fontSize = "22px");
      await expect(page.locator("html")).toHaveCSS("font-size", "22px");
    }
    expect(await panel.locator(".theme-option, .pref-label").evaluateAll(cells =>
      cells.every(c => c.scrollWidth <= c.clientWidth))).toBe(true);
    const last = panel.locator("button").last();
    await last.focus();
    await expect(last).toBeInViewport({ ratio: 1 });
    await expect(summary).toBeInViewport({ ratio: 1 });
    expect(await panel.evaluate(node => node.scrollWidth <= node.clientWidth)).toBe(true);
    await page.keyboard.press("Escape");
    await expect(summary).toBeFocused();
  }
});

test("larger text grows the prayer without breaking the phone layout", async ({ page }) => {
  await openDatedPage(page, `/lauds/${testDate}`);

  const prayerSize = () =>
    page.evaluate(() =>
      parseFloat(getComputedStyle(document.querySelector(".elements") || document.body).fontSize),
    );
  const overflows = () =>
    page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth + 1);

  const base = await prayerSize();
  expect(await overflows()).toBe(false);

  await choosePreference(page, "Larger text");
  expect(await prayerSize()).toBeGreaterThan(base);
  expect(await overflows()).toBe(false);

  // Every menu preference keeps a thumb-sized target at the largest setting,
  // and the two rows share columns so each theme sits over a text size.
  await page.locator(".site-menu > summary").click();
  await expect(page.locator(".site-menu")).toHaveAttribute("open", "");
  const measure = () =>
    page.evaluate(() => {
      const rects = (sel) =>
        Array.from(document.querySelectorAll(`.menu-prefs ${sel}`)).map((el) => {
          const r = el.getBoundingClientRect();
          return { left: r.left, width: r.width, height: r.height };
        });
      return {
        themes: rects(".theme-option[data-theme-choice]"),
        sizes: rects(".text-size-option"),
        martyrology: rects(".martyrology-option"),
      };
    });
  // The panel is laid out once the menu has opened (it settles in from a
  // closing transition); measure it then.
  await expect
    .poll(async () => {
      const c = await measure();
      return Math.min(...[...c.themes, ...c.sizes, ...c.martyrology].map((r) => r.height));
    })
    .toBeGreaterThanOrEqual(44);
  const cells = await measure();
  const all = [...cells.themes, ...cells.sizes, ...cells.martyrology];
  expect(all).toHaveLength(8);
  expect(Math.min(...all.map((r) => r.height))).toBeGreaterThanOrEqual(44);
  cells.themes.forEach((r, i) => {
    expect(Math.abs(r.left - cells.sizes[i].left)).toBeLessThan(1);
    expect(Math.abs(r.width - cells.sizes[i].width)).toBeLessThan(1);
  });
  // Off and On sit under the last two themes.
  cells.martyrology.forEach((r, i) => {
    expect(Math.abs(r.left - cells.themes[i + 1].left)).toBeLessThan(1);
    expect(Math.abs(r.width - cells.themes[i + 1].width)).toBeLessThan(1);
  });
  expect(await overflows()).toBe(false);
  await page.locator(".site-menu > summary").click();

  await choosePreference(page, "Smaller text");
  expect(await prayerSize()).toBeLessThan(base);
  expect(await overflows()).toBe(false);

  await choosePreference(page, "Default text size");
  expect(await prayerSize()).toBeCloseTo(base, 1);
  await expect(page.locator("html")).not.toHaveAttribute("data-text-size", /./);
});

test("hour typography keeps the liturgical hierarchy across themes and narrow phone widths", { tag: "@webkit" }, async ({
  page,
}) => {
  const bodySizes = [];

  for (const theme of ["light", "dark"]) {
    for (const width of [320, 390, 540]) {
      await page.setViewportSize({ width, height: 844 });
      await openDatedPage(page, "/vespers/2026-06-18", theme);

      const metrics = await page.evaluate(() => {
        const style = (selector, pseudo) => getComputedStyle(document.querySelector(selector), pseudo);
        const px = (selector, property) => parseFloat(style(selector)[property]);
        const firstLetter = (selector) => {
          const cap = style(selector, "::first-letter");
          return {
            float: cap.float,
            size: parseFloat(cap.fontSize),
            raised: document.querySelector(selector).classList.contains("initial-raised"),
          };
        };
        const hymnLine = style(".hymn-stanza-opening .hymn-line:nth-child(3)");
        return {
          prayer: px(".elements", "fontSize"),
          heading: px(".section-heading", "fontSize"),
          psalmItem: px(".psalm > .item-label", "fontSize"),
          marianItem: px(".marian-antiphon > .item-label", "fontSize"),
          rubric: px(".rubric", "fontSize"),
          chapterRef: px(".chapter-ref", "fontSize"),
          scriptureRef: px(".scripture-ref", "fontSize"),
          rubricStyle: style(".rubric").fontStyle,
          chapterRefStyle: style(".chapter-ref").fontStyle,
          scriptureRefStyle: style(".scripture-ref").fontStyle,
          rubricColor: style(".rubric").color,
          chapterRefColor: style(".chapter-ref").color,
          scriptureRefColor: style(".scripture-ref").color,
          crossColor: style(".cross").color,
          psalmLeading: px(".psalm-verses", "lineHeight"),
          hymnLine: {
            display: hymnLine.display,
            padding: parseFloat(hymnLine.paddingLeft),
            indent: parseFloat(hymnLine.textIndent),
          },
          hymnOpening: (() => {
            const opening = document.querySelector(".hymn-stanza-opening .hymn-line");
            const glyph = (following) => {
              const text = following ? opening.querySelector(".initial-word").firstChild : opening.firstChild;
              const range = document.createRange();
              range.setStart(text, 0);
              range.setEnd(text, 1);
              const { left, right } = range.getBoundingClientRect();
              return { left, right };
            };
            return {
              cap: glyph(false),
              following: glyph(true),
              padding: parseFloat(getComputedStyle(opening).paddingLeft),
              indent: parseFloat(getComputedStyle(opening).textIndent),
            };
          })(),
          caps: [
            ".collect .plain-line",
            ".hymn-stanza-opening .hymn-line",
            ".marian-antiphon .chant-line-opening",
            ".corporate-lord-prayer-officiant",
            ".short-responsory-opening .sigil-text",
          ].map(firstLetter),
          secretCap: firstLetter(".secret-text"),
          overflow: document.documentElement.scrollWidth > window.innerWidth + 1,
        };
      });

      if (theme === "light") bodySizes.push(metrics.prayer);
      const label = `${theme}/${width}px`;
      expect(metrics.overflow, `${label} horizontal overflow`).toBe(false);
      expect(metrics.heading, `${label} section heading`).toBeGreaterThanOrEqual(metrics.prayer * 0.9);
      expect(metrics.heading, `${label} section heading`).toBeLessThanOrEqual(metrics.prayer);
      expect(metrics.psalmItem, `${label} psalm label`).toBeCloseTo(metrics.prayer, 1);
      expect(metrics.marianItem, `${label} unrelated item label`).toBeLessThan(metrics.prayer);
      expect(metrics.rubric, `${label} rubric`).toBeGreaterThanOrEqual(metrics.prayer * 0.84);
      expect(metrics.rubric, `${label} rubric`).toBeLessThan(metrics.prayer);
      expect(metrics.chapterRef, `${label} chapter reference`).toBeLessThan(metrics.prayer);
      expect(metrics.scriptureRef, `${label} scripture reference`).toBeLessThan(metrics.prayer);
      expect(metrics.rubricStyle, `${label} rubric face`).toBe("normal");
      expect(metrics.chapterRefStyle, `${label} chapter reference face`).toBe("normal");
      expect(metrics.scriptureRefStyle, `${label} scripture reference face`).toBe("normal");
      expect(metrics.chapterRefColor, `${label} chapter reference color`).toBe(metrics.rubricColor);
      expect(metrics.scriptureRefColor, `${label} scripture reference color`).toBe(metrics.rubricColor);
      expect(metrics.crossColor, `${label} cross color`).toBe(metrics.rubricColor);
      expect(metrics.psalmLeading / metrics.prayer, `${label} psalm leading`).toBeCloseTo(1.65, 2);
      expect(metrics.hymnLine.display, `${label} hymn line flow`).toBe("block");
      expect(metrics.hymnLine.padding, `${label} hymn continuation inset`).toBeGreaterThan(0);
      expect(metrics.hymnLine.indent, `${label} hymn first-line offset`).toBeLessThan(0);
      expect(metrics.hymnLine.padding + metrics.hymnLine.indent, `${label} hymn stanza edge`).toBeCloseTo(
        0,
        1,
      );
      // The opening cap is floated at the stanza edge, so it must not also
      // take the normal hanging indent. That indentation both offsets the cap
      // from the metrical edge and moves the next glyph beneath it on phones.
      expect(metrics.hymnOpening.padding, `${label} hymn opening padding`).toBe(0);
      expect(metrics.hymnOpening.indent, `${label} hymn opening indent`).toBe(0);
      expect(
        metrics.hymnOpening.following.left,
        `${label} hymn opening glyph clears the drop cap`,
      ).toBeGreaterThanOrEqual(metrics.hymnOpening.cap.right - 0.5);
      for (const cap of metrics.caps) {
        expect(cap.float, `${label} approved opening initial`).toBe(cap.raised ? "none" : "left");
        expect(cap.size, `${label} approved opening initial size`).toBeGreaterThan(
          metrics.prayer * (cap.raised ? 1.5 : 2),
        );
      }
      expect(metrics.secretCap.float, `${label} secret prayer never gets a drop cap`).not.toBe("left");
    }
  }

  // The default eases from 19px on the smallest supported phones to the
  // historical 20px prayer size at the primary 390px design width.
  expect(bodySizes[0]).toBeLessThan(bodySizes[1]);
  expect(bodySizes[1]).toBeCloseTo(bodySizes[2], 1);

  // Individual commemoration headings already name the section. The generic
  // heading was a redundant equal-tier interruption immediately before them.
  await expect(page.getByRole("heading", { name: "Commemorations", exact: true })).toHaveCount(0);
  await expect(
    page.getByRole("heading", {
      name: "Commemoration of St Ephrem the Syrian, Deacon, Confessor & Doctor",
      exact: true,
    }),
  ).toBeVisible();
});

test("themes never change layout", async ({ browser }) => {
  // Light and Apse differ only in colour and material. Every element box and
  // every text line must match, so geometry tests need run in one theme.
  // Eleven pairs of pages, the ordo's loaded twice, and the year's 14,000
  // boxes: about 12s alone and 29s beside three other workers, which ran
  // past the default 30s budget in CI. It takes the slow test's budget.
  test.slow();
  const open = async (theme) => {
    const context = await browser.newContext();
    await context.addInitScript((t) => localStorage.setItem("office-theme", t), theme);
    return { context, sheet: await context.newPage() };
  };
  const fingerprint = async (sheet, path, width) => {
    await sheet.setViewportSize({ width, height: 900 });
    await sheet.goto(path);
    await sheet.evaluate(() => document.fonts.ready);
    // The ordo's faces are font-display: optional, so a face that misses the
    // first paint is replaced by a fallback for the whole visit. Which visits
    // miss is a race, separate for each theme's page. The bold face is not
    // preloaded, and the fasting and abstinence columns are its only use, so
    // at 1280px one theme sometimes set the column's strut in Georgia and
    // the other in Garamond (#798). Measure the cached-font visit, as the
    // visual baselines do.
    if (path.startsWith("/calendar/")) {
      await sheet.reload();
      await sheet.evaluate(() => document.fonts.ready);
    }
    // Home's crown button ships hidden and is shown once its set-up is done,
    // in idle time a little after load: a fingerprint taken on either side
    // of that moment has or lacks its box, and the two themes' pages do not
    // reach it together. Measure with it shown.
    if (await sheet.locator(".home-crown-tap").count()) {
      await sheet.locator(".home-crown-tap").waitFor({ state: "visible" });
    }
    return sheet.evaluate(() => {
      const coords = (...values) => values.map((v) => Math.round(v * 10)).join(",");
      const round = (r) => coords(r.x, r.y, r.width, r.height);
      const range = document.createRange();
      return {
        // Home's night sky is the Apse's material, as the vault is the
        // page's, the lining moves out to the sky's edge, and in the wide
        // niche the panel sits inside the night's slate course where by day
        // it meets the reveal's fillet: painted layers, absolutely placed and
        // aria-hidden, that move no other box. So is the crown's vault
        // (its ground, stars and light), which the play turns over: its
        // stars come by a fetch, and land on either side of the measure.
        boxes: [...document.querySelectorAll("body *")]
          .filter((el) => !el.closest(".home-sky, .home-lining, .home-vault") && !(innerWidth > 700 && el.closest(".home-arch-fill")))
          .map((el) => {
            const rect = el.getBoundingClientRect();
            // The four cuts of the stone differ in depth. They are drawn
            // outwards from the same opening, on the same axis, and must
            // never move the arch, its inscription or any content.
            if (el.matches('.home-arch[aria-hidden="true"] > .home-moulding') && getComputedStyle(el).position === "absolute") {
              return coords(rect.x + rect.width / 2, rect.y);
            }
            return round(rect);
          }),
        lines: [...document.querySelectorAll(".verse, .plain-line, .hymn-line, .antiphon")].map((el) => {
          range.selectNodeContents(el);
          return [...range.getClientRects()].map(round).join(";");
        }),
      };
    });
  };
  const light = await open("light");
  const dark = await open("dark");
  // A month of the ordo is light enough for both widths; the whole year's
  // 14,000 elements keep to one phone width.
  for (const [path, widths] of [
    ["/vespers/2026-06-18", [320, 1280]],
    ["/lauds/2026-09-13", [320, 1280]],
    [`/?date=${testDate}`, [320, 1280]],
    ["/calendar/2026/03", [320, 1280]],
    ["/calendar/2026", [320, 1280]],
    ["/calendar/2026/all", [390]],
  ]) {
    for (const width of widths) {
      const [a, b] = await Promise.all([fingerprint(light.sheet, path, width), fingerprint(dark.sheet, path, width)]);
      // Compare flat lists and report only the first difference: the whole
      // year has ~14,000 boxes, too many for a deep-equality diff to be useful.
      for (const kind of ["boxes", "lines"]) {
        const at = a[kind].findIndex((value, i) => value !== b[kind][i]);
        const first = at < 0 && a[kind].length === b[kind].length ? null : { at, light: a[kind][at], dark: b[kind][at] };
        expect(first, `${path} ${width}px ${kind}`).toBeNull();
      }
    }
  }
  await light.context.close();
  await dark.context.close();
});

test("short prose openings keep one baseline and adapt to the reading measure", async ({ page }) => {
  await page.route("**/lauds/2026-06-18", async route => {
    const response = await route.fetch();
    await route.fulfill({ response, body: (await response.text()).replace(
      /(<main\b[^>]*>)[\s\S]*?(<\/main>)/,
      '$1<div class="elements"><div class="chapter"><div class="liturgical-block"><p class="plain-line">O God, thou art my God <span class="mediant">*</span> early will I seek thee.</p></div></div></div>$2',
    ) });
  });
  // Light only: themes share one geometry, held page-wide by "themes never change layout".
  const theme = "light";
  await page.setViewportSize({ width: 1280, height: 900 });
  await openDatedPage(page, "/lauds/2026-06-18", theme);
  const opening = page.locator(".chapter .plain-line");
  const originalText = await opening.textContent();
  for (const [width, raised] of [[1280, true], [320, false], [430, true]]) {
    await page.setViewportSize({ width, height: 900 });
    await expect.poll(() => opening.evaluate(el => el.classList.contains("initial-raised"))).toBe(raised);
    const geometry = await opening.evaluate(el => {
      const style = getComputedStyle(el);
      const capStyle = getComputedStyle(el, "::first-letter");
      const ctx = document.createElement("canvas").getContext("2d");
      const glyph = (index, font) => {
        const range = document.createRange();
        const node = index ? el.querySelector(".initial-word").firstChild : el.firstChild;
        range.setStart(node, 0);
        range.setEnd(node, 1);
        const rect = range.getBoundingClientRect();
        ctx.font = font;
        return {
          left: rect.left, right: rect.right,
          baseline: rect.top + ctx.measureText("H").fontBoundingBoxAscent,
        };
      };
      return {
        height: el.getBoundingClientRect().height,
        leading: parseFloat(style.lineHeight),
        cap: glyph(0, capStyle.font),
        following: glyph(1, style.font),
        overflow: document.documentElement.scrollWidth > innerWidth + 1,
      };
    });
    expect(geometry.overflow, `${theme}/${width} overflow`).toBe(false);
    expect(geometry.following.left).toBeGreaterThanOrEqual(geometry.cap.right - .5);
    if (raised) {
      expect(Math.abs(geometry.cap.baseline - geometry.following.baseline)).toBeLessThan(1.5);
      expect(geometry.height).toBeCloseTo(geometry.leading, 0);
    } else {
      expect(geometry.height).toBeGreaterThan(geometry.leading * 1.9);
    }
  }
  // At this measure the normal setting fits; Large needs two lines.
  await choosePreference(page, "Larger text");
  await expect(opening).not.toHaveClass(/initial-raised/);
  await choosePreference(page, "Default text size");
  await expect(opening).toHaveClass(/initial-raised/);
  expect(await opening.textContent()).toBe(originalText);
});

// WebKit takes the stack's first available face as the primary font whose
// ascent and descent place every baseline, even a face whose unicode-range
// holds the one glyph ✠; headed by the cross face, Safari sank each line's
// text in its leading and hung the dropped initials under their second line.
// The cross face follows the text faces, and still supplies the cross.
test("the cross face follows the text faces in every stack and still sets the cross", { tag: "@webkit" }, async ({ page }) => {
  const families = (selector) => page.evaluate((sel) => getComputedStyle(document.querySelector(sel)).fontFamily
    .split(",").map((family) => family.trim().replace(/^"|"$/g, "")), selector);
  const crossWidth = (family) => page.evaluate((f) => {
    const span = document.createElement("span");
    span.textContent = "\u2720";
    if (f) span.style.fontFamily = f;
    document.body.appendChild(span);
    const width = span.getBoundingClientRect().width;
    span.remove();
    return width;
  }, family);
  await openDatedPage(page, "/vespers/2026-10-07");
  const prayer = await families("body");
  expect(prayer[0]).toBe("EB Garamond");
  expect(prayer.indexOf("Office Cross")).toBeGreaterThan(0);
  expect(prayer.indexOf("Office Cross")).toBeLessThan(prayer.indexOf("Georgia"));
  expect(await page.evaluate(() => document.fonts.check('1em "Office Cross"', "\u2720"))).toBe(true);
  const inherited = await crossWidth("");
  expect(inherited).toBeCloseTo(await crossWidth('"Office Cross"'), 1);
  expect(inherited).not.toBeCloseTo(await crossWidth('"EB Garamond", serif'), 1);
  await openDatedPage(page, "/calendar/2026/10");
  const ordo = await families(".page-calendar");
  expect(ordo[0]).toBe("Ordo Garamond");
  expect(ordo.indexOf("Ordo Cross")).toBe(ordo.length - 2);
  const detail = await families(".day-office-incipit");
  expect(detail[0]).toBe("Georgia");
  expect(detail.indexOf("Ordo Cross")).toBe(detail.length - 2);
});

test("short psalm openings keep the same initial rank as adjacent psalms", async ({ page }) => {
  // Light only: themes share one geometry, held page-wide by "themes never change layout".
  const theme = "light";
  await openDatedPage(page, "/vespers/2026-09-12", theme);
  const psalms = page.locator(".psalm");
  const opening = psalms.nth(0).locator(".verse").first();
  const following = psalms.nth(1).locator(".verse").first();
  const original = await opening.textContent();
  await expect(psalms.nth(0)).toContainText("Psalm 144b (145b)");
  await expect(psalms.nth(1)).toContainText("Psalm 145 (146)");
  // A one-line verse keeps its full-size initial and natural text flow.
  // Returning to wide after narrow also exercises font-size changes.
  for (const width of [1280, 390, 768, 320, 1280]) {
    await page.setViewportSize({ width, height: 1000 });
    for (const size of ["normal", "large"]) {
      await page.evaluate(value => document.documentElement.setAttribute("data-text-size", value), size);
      // With its "Sit." cue the opening no longer fits one wide line in
      // large type either, so both sizes divide at the mediant. 768px is a
      // knife edge for it: a browser's rounding decides whether its two
      // halves fit one line, so either setting may stand there, as long as
      // it is settled and never raised.
      const expected = width === 1280 ? true : width === 768 ? null : false;
      await expect.poll(() => opening.evaluate(el => el.classList.contains("initial-raised"))).toBe(false);
      if (expected !== null) await expect.poll(() => opening.evaluate(el => el.classList.contains("initial-divided"))).toBe(expected);
      else await expect.poll(() => opening.evaluate(el => el.classList.contains("initial-divided") !== el.classList.contains("initial-elevated"))).toBe(true);
      const divided = await opening.evaluate(el => el.classList.contains("initial-divided"));
      const elevated = width >= 768 && !divided;
      await expect(following).not.toHaveClass(/initial-raised|initial-divided/);
      const geometry = await opening.evaluate(el => {
        const cap = getComputedStyle(el, "::first-letter");
        const range = document.createRange();
        // Measure the verse's own words, past any smaller posture cue.
        const mediant = el.querySelector(".mediant");
        const after = mediant.nextElementSibling?.matches(".posture") ? mediant.nextElementSibling.nextSibling : mediant.nextSibling;
        const start = after.textContent.search(/\S/);
        range.setStart(after, start);
        range.setEnd(after, start + 1);
        const secondHalf = range.getBoundingClientRect();
        range.selectNodeContents(el.querySelector(".initial-word"));
        const firstWord = range.getBoundingClientRect();
        const rect = el.getBoundingClientRect();
        return {
          size: cap.fontSize,
          // Engines without initial-letter (WebKit, Firefox) take the
          // stylesheet's float fallback; matching the next psalm's letter size holds the rank there.
          initial: CSS.supports("initial-letter", "2") ? cap.initialLetter : null,
          height: rect.height,
          leading: parseFloat(getComputedStyle(el).lineHeight),
          halfVerseGap: secondHalf.top - firstWord.top,
          nextTop: el.nextElementSibling.getBoundingClientRect().top,
          bottom: rect.bottom,
        };
      });
      expect(geometry.size).toBe(await following.evaluate(el => getComputedStyle(el, "::first-letter").fontSize));
      if (geometry.initial !== null) expect(geometry.initial).toBe(elevated ? "2 1" : "2");
      expect(geometry.height).toBeGreaterThanOrEqual(geometry.leading - 1);
      expect(geometry.nextTop).toBeGreaterThanOrEqual(geometry.bottom);
      if (width >= 768) {
        expect(await openingTextLines(opening)).toBeCloseTo(divided ? 2 : 1, 1);
        expect(geometry.halfVerseGap).toBeCloseTo(divided ? geometry.leading : 0, 0);
      }
      expect(await opening.textContent()).toBe(original);
      expect(await page.evaluate(() => document.documentElement.scrollWidth > innerWidth + 1)).toBe(false);
    }
  }
});

test("Psalm 63 balances short tails but lets a complete opening stay on one line", async ({ page }) => {
  // Light only: themes share one geometry, held page-wide by "themes never change layout".
  const theme = "light";
  await openDatedPage(page, "/lauds/2026-09-13", theme);
  const psalm = page.locator(".psalm").filter({ hasText: "Psalm 62 (63)" });
  const opening = psalm.locator(".verse").first();
  const original = await opening.textContent();
  for (const size of ["normal", "large"]) {
    await page.evaluate(value => document.documentElement.dataset.textSize = value, size);
    for (const width of [320, 390, 414, 430, 1280, 390]) {
      await page.setViewportSize({ width, height: 900 });
      // The opening carries its "Sit." cue after the mediant. On the
      // narrowest screen the tail wraps naturally and on a desktop the whole
      // opening fits one line; at the phone widths between, a browser's
      // rounding decides whether the tail is short enough to divide for, so
      // either setting may stand, as long as it is settled.
      const expected = width === 320 || width === 1280 ? false : null;
      if (expected !== null) await expect.poll(() => opening.evaluate(el => el.classList.contains("initial-divided"))).toBe(expected);
      // The typesetter runs in the next animation frame after a resize.
      else await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
      const divided = await opening.evaluate(el => el.classList.contains("initial-divided"));
      await expect(opening).not.toHaveClass(/initial-raised/);
      const lines = await openingTextLines(opening);
      const elevated = width === 1280;
      expect(lines).toBeCloseTo(elevated ? 1 : 2, 1);
      expect(await opening.evaluate(el => el.classList.contains("initial-elevated"))).toBe(elevated);
      expect(await opening.textContent()).toBe(original);
      // Divided, the "Sit." cue ends the first line beside its mediant: at the
      // head of the second, beside the initial, it read as the half-verse's
      // first word.
      if (divided) {
        const bottoms = await opening.evaluate(el => {
          const cue = el.querySelector(".mediant + .posture");
          const after = cue.nextSibling;
          const range = document.createRange();
          const start = after.textContent.search(/\S/);
          range.setStart(after, start);
          range.setEnd(after, start + 1);
          return {
            leading: parseFloat(getComputedStyle(el).lineHeight),
            first: el.querySelector(".initial-word").getBoundingClientRect().bottom,
            cue: cue.getBoundingClientRect().bottom,
            after: range.getBoundingClientRect().bottom,
          };
        });
        expect(Math.abs(bottoms.cue - bottoms.first)).toBeLessThan(bottoms.leading / 2);
        expect(bottoms.after - bottoms.cue).toBeGreaterThan(bottoms.leading / 2);
      }
      // Repeated measurement (also used for printing/font changes) must not
      // alternate between natural and divided settings at the same measure.
      await page.evaluate(() => {
        window.dispatchEvent(new Event("beforeprint"));
        window.dispatchEvent(new Event("beforeprint"));
      });
      await expect.poll(() => opening.evaluate(el => el.classList.contains("initial-divided"))).toBe(divided);
    }
  }
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.evaluate(() => document.documentElement.dataset.textSize = "normal");
  await expect(opening).not.toHaveClass(/initial-divided/);
  await expectInitialInkClear(page, psalm.locator(".psalm-verses"), ".verse:first-child", `${theme} single-line O clears the numbered verse`);
  await expectInitialInkClear(page, psalm.locator(".psalm-verses"), ".verse:first-child", `${theme} full-size O sits on the first baseline`, ".initial-word");
  await page.setViewportSize({ width: 768, height: 900 });
  const fallback = await fallbackInitials(page);
  await page.evaluate(() => window.dispatchEvent(new Event("beforeprint")));
  await expect(opening).toHaveClass(/initial-elevated/);
  await expectInitialInkClear(page, psalm.locator(".psalm-verses"), ".verse:first-child", `${theme} fallback O sits on the first baseline`, ".initial-word");
  await fallback.evaluate(el => el.remove());
});

test("a half-verse break is rejected when it would add a third line", async ({ page }) => {
  await page.route("**/vespers/2026-06-18", async route => {
    const response = await route.fetch();
    await route.fulfill({ response, body: (await response.text()).replace(
      /(<main\b[^>]*>)[\s\S]*?(<\/main>)/,
      '$1<div class="elements"><div class="psalm"><div class="psalm-verses"><p class="verse">O <span class="mediant">*</span> God, thou art my God early will I seek thee.</p><p class="verse numbered"><span class="verse-num">2</span><span class="verse-body">My soul thirsteth for thee.</span></p></div></div></div>$2',
    ) });
  });
  await page.setViewportSize({ width: 375, height: 900 });
  await openDatedPage(page, "/vespers/2026-06-18");
  const opening = page.locator(".verse").first();
  await expect(opening).not.toHaveClass(/initial-divided|initial-raised/);
  const lineCount = () => opening.evaluate(el => el.getBoundingClientRect().height / parseFloat(getComputedStyle(el).lineHeight));
  expect(await lineCount()).toBeCloseTo(2, 1);
  // Establish that this fixture really would become longer with the break.
  expect(await opening.evaluate(el => {
    el.classList.add("initial-divided");
    return el.getBoundingClientRect().height / parseFloat(getComputedStyle(el).lineHeight);
  })).toBeCloseTo(3, 1);
  await page.evaluate(() => window.dispatchEvent(new Event("beforeprint")));
  await expect(opening).not.toHaveClass(/initial-divided|initial-raised/);
  expect(await lineCount()).toBeCloseTo(2, 1);
});

test("single-line initials clear the following verse across the alphabet and fallback layout", async ({ page }) => {
  const words = ["All", "Blessed", "Come", "Deliver", "Every", "For", "Glory", "Hear", "I will", "Jesus", "King", "Lord", "Make", "Now", "O Lord", "Praise", "Quicken", "Remember", "Save", "The", "Unto", "Vouchsafe", "With", "Xavier", "Ye", "Zion"];
  const fixture = words.map(word => `<div class="psalm"><div class="psalm-verses"><p class="verse">${word} hear our prayer.</p><p class="verse numbered"><span class="verse-num">2</span><span class="verse-body">And let our cry come unto thee.</span></p></div></div>`).join("");
  await page.route("**/vespers/2026-06-18", async route => {
    const response = await route.fetch();
    await route.fulfill({ response, body: (await response.text()).replace(
      /(<main\b[^>]*>)[\s\S]*?(<\/main>)/,
      `$1<div class="elements">${fixture}</div>$2`,
    ) });
  });
  await page.setViewportSize({ width: 1280, height: 900 });
  await openDatedPage(page, "/vespers/2026-06-18", "dark");
  for (const size of ["normal", "large"]) {
    await page.evaluate(value => document.documentElement.dataset.textSize = value, size);
    for (const fallback of [false, true]) {
      const override = fallback ? await fallbackInitials(page) : null;
      await page.evaluate(() => window.dispatchEvent(new Event("beforeprint")));
      await expect.poll(() => page.locator(".verse:first-child").evaluateAll(els => els.map(el => el.className))).toEqual(
        Array(words.length).fill(expect.stringMatching(/^(?!.*\binitial-raised\b).*\binitial-elevated\b/)),
      );
      const lines = await openingsTextLines(page, ".verse:first-child");
      expect(lines).toHaveLength(words.length);
      for (const count of lines) expect(count).toBeCloseTo(1, 1);
      await expectInitialInkClear(page, page.locator(".elements"), ".verse:first-child", `${size}/${fallback} alphabet clears numbered verses`);
      if (override) await override.evaluate(el => el.remove());
    }
  }
});

test("prose openings across the alphabet preserve words and clear their initials", async ({ page }) => {
  const words = ["All", "Blessed", "Come", "Deliver", "Every", "For", "Glory", "Hear", "I will", "Jesus", "King", "Lord", "Make", "Now", "O Lord", "Praise", "Quicken", "Remember", "Save", "The", "Unto", "Vouchsafe", "With", "Xavier", "Ye", "Zion"];
  const sentence = " hear our prayer, and let our cry come unto thee. Be merciful unto us, O Lord, and guide our steps in the way of peace.";
  const fixture = words.map(word => `<div class="chapter"><div class="liturgical-block"><p class="plain-line">${word}${sentence}</p></div></div>`).join("");
  await page.route("**/vespers/2026-06-18", async route => {
    const response = await route.fetch();
    await route.fulfill({ response, body: (await response.text()).replace(
      /(<main\b[^>]*>)[\s\S]*?(<\/main>)/,
      `$1<div class="elements">${fixture}</div>$2`,
    ) });
  });
  // Light only: themes share one geometry, held page-wide by "themes never change layout".
  const theme = "light";
  await openDatedPage(page, "/vespers/2026-06-18", theme);
  for (const width of [320, 1280]) {
    await page.setViewportSize({ width, height: 900 });
    const openings = page.locator(".chapter .plain-line");
    // The letters' optical profiles are pinned by the alphabet snapshot; here
    // every opening keeps its words, its small caps and clear ink.
    for (let i = 0; i < words.length; i++) {
      const opening = openings.nth(i);
      await expect(opening).not.toHaveClass(/initial-raised/);
      expect(await opening.textContent()).toBe(words[i] + sentence);
      expect(await opening.locator(".initial-word").evaluate(el => getComputedStyle(el).fontVariantCaps)).toBe("all-small-caps");
    }
    expect(await page.evaluate(() => document.documentElement.scrollWidth > innerWidth + 1)).toBe(false);
    await expectInitialInkClear(page, page.locator(".elements"), ".chapter .plain-line:first-child", `${theme}/${width} alphabet ink clearance`);
  }
});

test("Prime hymn initial clears its second metrical line on narrow pages", async ({ page }) => {
  const primeHours = [
    { hour: "prime", date: "2026-03-15", label: "Sunday" },
    { hour: "prime", date: "2026-06-18", label: "feria" },
    // "Proclaims the morn's approaching ray:" turns over on a phone.
    { hour: "lauds", date: "2026-10-13", label: "Lauds" },
  ];

  for (const { hour, date, label: hymn } of primeHours) {
    // Light only: themes share one geometry, held page-wide by "themes never change layout".
    const theme = "light";
    for (const width of [320, 390]) {
      await page.setViewportSize({ width, height: 844 });
      await openDatedPage(page, `/${hour}/${date}`, theme);

      const geometry = await page.evaluate(() => {
        const [opening, secondLine] = document.querySelectorAll(
          ".hymn-stanza-opening .hymn-line",
        );
        const firstGlyph = (line) => {
          const node = [...line.childNodes].find(
            (n) => n.nodeType === Node.TEXT_NODE && n.textContent.trim(),
          );
          const range = document.createRange();
          range.setStart(node, 0);
          range.setEnd(node, 1);
          const { left, right, top, bottom } = range.getBoundingClientRect();
          return { left, right, top, bottom };
        };
        return {
          cap: firstGlyph(opening),
          secondLine: firstGlyph(secondLine),
          openingLeft: opening.getBoundingClientRect().left,
          rem: parseFloat(getComputedStyle(document.documentElement).fontSize),
        };
      });
      // Its rows after the first (rowStartsIn leaves out the line's first letter).
      const secondRows = await page.locator(".hymn-stanza-opening .hymn-line").nth(1).evaluate(rowStartsIn);

      const label = `${hymn}/${theme}/${width}px`;
      // Its own turnover steps in from where the line starts, beside the
      // initial or at the stanza edge; it never falls back under the letter.
      const rows = [geometry.secondLine.left, ...secondRows.slice(1)];
      for (const left of rows.slice(1)) {
        expect(left - rows[0], `${label} second line's turnover steps in`).toBeCloseTo(0.9 * geometry.rem, 0);
      }
      const yOverlap =
        geometry.secondLine.top < geometry.cap.bottom - 0.5 &&
        geometry.secondLine.bottom > geometry.cap.top + 0.5;
      if (yOverlap) {
        await expectInitialInkClear(page, page.locator(".hymn-stanza-opening").first(), ".hymn-line:first-child", `${label} second-line ink clears cap`);
      } else {
        // First metrical line wrapped through both drop-cap rows; line 2
        // returns to the stanza edge, not the ordinary hang inset.
        expect(geometry.secondLine.left, `${label} second line at stanza edge`).toBeCloseTo(
          geometry.openingLeft,
          0,
        );
      }
    }
  }
});

test("posture cues sit in the psalm verses as red rubric runs", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/lauds/2026-04-23");
  const psalm = page.locator(".psalm").nth(1);
  const verses = psalm.locator(".psalm-verses .verse");
  // Parish booklet, Psalm 92 at Lauds: Sit. after the first mediant, Stand.
  // after the last, Bow. at Glory be, Stand upright. at As it was.
  await expect(verses.first().locator(".mediant + .posture")).toHaveText("Sit.");
  await expect(verses.last().locator(".mediant + .posture")).toHaveText("Stand.");
  await expect(psalm.locator(".gloria-patri .source-line > .posture")).toHaveText(["Bow.", "Stand upright."]);
  const style = await psalm.locator(".posture").first().evaluate((cue) => {
    const probe = document.createElement("span");
    probe.className = "rubric";
    cue.parentElement.appendChild(probe);
    const rubric = getComputedStyle(probe).color;
    probe.remove();
    const verse = cue.closest(".verse");
    return {
      color: getComputedStyle(cue).color,
      rubric,
      smaller: parseFloat(getComputedStyle(cue).fontSize) < parseFloat(getComputedStyle(verse).fontSize),
    };
  });
  expect(style.color).toBe(style.rubric);
  expect(style.smaller).toBe(true);
});

test("the Little Hours show posture cues only when a priest or deacon leads", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/prime/2026-10-04?form=private");
  const psalm = page.locator(".psalm").first();
  const cues = psalm.locator(".posture");
  await expect(cues.first()).toBeAttached();
  for (const cue of await cues.all()) await expect(cue).toBeHidden();
  for (const form of ["deacon", "priest"]) {
    await choosePrayerForm(page, form);
    await expect(psalm.locator(".psalm-verses .verse").first().locator(".mediant + .posture")).toHaveText("Sit.");
    await expect(psalm.locator(".gloria-patri .source-line > .posture")).toHaveText(["Bow.", "Stand upright."]);
  }
  await choosePrayerForm(page, "private");
  for (const cue of await cues.all()) await expect(cue).toBeHidden();
  // Lauds keeps its cues under every form.
  await page.goto("/lauds/2026-10-04?form=private");
  await expect(page.locator(".psalm").first().locator(".posture").first()).toBeVisible();
});

test("hymn-embedded kneeling rubric is an instruction, not a Latin title", async ({ page }) => {
  const instruction = "The first stanza of the following hymn is said kneeling.";
  for (const theme of ["light", "dark"]) {
    for (const width of [390, 1280]) {
      await page.setViewportSize({ width, height: 900 });
      await openDatedPage(page, "/vespers/2026-09-08", theme);

      const hymn = page.locator(".hymn");
      await expect(hymn.locator(".hymn-title")).toHaveText("Ave, maris stella");
      const rubric = hymn.locator(".hymn-verses .hymn-rubric");
      await expect(rubric).toHaveText(instruction);
      // The hymn's score, shown with Chant on, says it before the stanza too.
      await expect(hymn.locator(".chant-hymn .hymn-rubric")).toHaveText(instruction);
      await expect(rubric).not.toContainText("/:");
      await expect(hymn.locator(".hymn-latin")).toHaveCount(0);
      await expect(hymn.locator(".hymn-stanza-opening .hymn-line").first()).toContainText(
        "Star of ocean fairest",
      );

      const geometry = await page.evaluate(() => {
        const rubric = document.querySelector(".hymn .hymn-verses .hymn-rubric");
        const title = document.querySelector(".hymn .hymn-title");
        const verses = document.querySelector(".hymn .hymn-verses");
        const opening = document.querySelector(".hymn-stanza-opening .hymn-line");
        const rs = getComputedStyle(rubric);
        const ts = getComputedStyle(title);
        const rubricBox = rubric.getBoundingClientRect();
        const versesBox = verses.getBoundingClientRect();
        return {
          color: rs.color,
          titleColor: ts.color,
          fontStyle: rs.fontStyle,
          textAlign: rs.textAlign,
          overflow: rubricBox.left < versesBox.left - 1 || rubricBox.right > versesBox.right + 1,
          pageOverflow: document.documentElement.scrollWidth > window.innerWidth + 1,
          capFloat: getComputedStyle(opening, "::first-letter").float,
        };
      });
      const label = `${theme}/${width}px`;
      expect(geometry.fontStyle, `${label} rubric face`).toBe("normal");
      expect(geometry.textAlign, `${label} rubric alignment`).toBe("center");
      expect(geometry.color, `${label} rubric is not the muted incipit colour`).not.toBe(
        geometry.titleColor,
      );
      expect(geometry.overflow, `${label} rubric stays in the verse column`).toBe(false);
      expect(geometry.pageOverflow, `${label} horizontal overflow`).toBe(false);
      expect(geometry.capFloat, `${label} opening drop cap`).toBe("left");
    }
  }
});

// Ave Regina's Q: its tail sweeps past the letter's box, so the next source
// line steps in clear of it where it stands beside the initial, and not where
// the opening has wrapped and the line starts at the margin.
test("a Marian Q's tail keeps clear of the line beside it", async ({ page }) => {
  for (const [width, beside] of [[390, true], [1280, true], [320, false]]) {
    await page.setViewportSize({ width, height: 900 });
    await openDatedPage(page, "/compline/2027-03-26");
    const next = page.locator(".marian-antiphon .chant-line-opening + .chant-line");
    await expect(next).toHaveText(/^Thou the dawn/);
    if (beside) await expect(next).toHaveClass(/beside-tail/);
    else await expect(next).not.toHaveClass(/beside-tail/);
  }
});

test("Marian antiphon initial clears its second chant line", async ({ page }) => {
  // Salve Regina (Ordinary Time) is the long English form. The opening pair
  // shares one block so a two-line drop cap can float beside both source
  // lines; hanging indent on that block used to clip the gilt M and pull
  // the second line under it.
  for (const width of [320, 390, 1280]) {
    await page.setViewportSize({ width, height: 900 });
    await openDatedPage(page, "/vespers/2026-07-31", "light");

    const geometry = await page.evaluate(() => {
      const opening = document.querySelector(".marian-antiphon .chant-line-opening");
      const later = document.querySelector(
        ".marian-antiphon .liturgical-block > .chant-line:not(.chant-line-opening)",
      );
      // First source line text is before the <br>; the second is its own
      // block after it, so its turnover hangs under it.
      const firstText = [...opening.childNodes].find(
        (n) => n.nodeType === Node.TEXT_NODE && n.textContent.trim(),
      );
      const secondText = [...(opening.querySelector(":scope > br + .chant-line-second")?.childNodes ?? [])].find(
        (n) => n.nodeType === Node.TEXT_NODE && n.textContent.trim(),
      ) ?? null;
      const glyph = (node, start = 0, end = 1) => {
        if (!node) return null;
        const range = document.createRange();
        range.setStart(node, start);
        range.setEnd(node, Math.min(end, node.textContent.length));
        const { left, right, top, bottom } = range.getBoundingClientRect();
        return { left, right, top, bottom };
      };
      return {
        cap: glyph(firstText, 0, 1),
        following: glyph(opening.querySelector(".initial-word").firstChild),
        second: glyph(secondText, 0, 1),
        secondSnippet: secondText?.textContent?.slice(0, 24) ?? "",
        openingLeft: opening.getBoundingClientRect().left,
        // The two line boxes a two-line initial stands in. A range's box for
        // the cap is its font's em box, which WebKit's float fallback hangs
        // below the second line although the letter stands on that baseline.
        // Only the fallback needs the bound; initial-letter's box is the cap's own.
        capRowsBottom: CSS.supports("initial-letter", "2")
          ? NaN
          : opening.getBoundingClientRect().top + 2 * parseFloat(getComputedStyle(opening).lineHeight),
        openingPadding: parseFloat(getComputedStyle(opening).paddingLeft),
        openingIndent: parseFloat(getComputedStyle(opening).textIndent),
        laterPadding: later ? parseFloat(getComputedStyle(later).paddingLeft) : 0,
        laterIndent: later ? parseFloat(getComputedStyle(later).textIndent) : 0,
        label: document.querySelector(".marian-antiphon .item-label")?.textContent ?? "",
        float: getComputedStyle(opening, "::first-letter").float,
        rem: parseFloat(getComputedStyle(document.documentElement).fontSize),
      };
    });
    // The second source line's turnover hangs under it, as a later line's
    // does, rather than returning to the margin under the initial.
    const secondRows = await page.locator(".marian-antiphon .chant-line-second").evaluate(rowStartsIn);
    for (const left of secondRows.slice(1)) {
      expect(left - geometry.second.left, `${width}px second source line's turnover steps in`).toBeCloseTo(1.2 * geometry.rem, 0);
    }

    const label = `${width}px`;
    expect(geometry.label, `${label} seasonal Marian`).toMatch(/Salve Regina/i);
    expect(geometry.float, `${label} opening drop cap float`).toBe("left");
    expect(geometry.openingPadding, `${label} opening padding`).toBe(0);
    expect(geometry.openingIndent, `${label} opening indent`).toBe(0);
    // Later discrete chant lines keep the hanging indent for wraps.
    expect(geometry.laterPadding, `${label} later continuation inset`).toBeGreaterThan(0);
    expect(geometry.laterIndent, `${label} later first-line offset`).toBeLessThan(0);
    expect(geometry.cap, `${label} drop cap glyph`).not.toBeNull();
    expect(geometry.following, `${label} rest of first word`).not.toBeNull();
    expect(geometry.second, `${label} second source line`).not.toBeNull();
    expect(geometry.secondSnippet, `${label} second source text`).toMatch(/Mary, our comfort/i);
    expect(
      geometry.following.left,
      `${label} first-line rest clears the drop cap`,
    ).toBeGreaterThanOrEqual(geometry.cap.right - 0.5);
    // On a wide measure the second source line sits beside the cap. On a
    // phone the first source line may wrap through both drop-cap line boxes,
    // so the second source line starts below at the opening block's left edge.
    const capBottom = Number.isFinite(geometry.capRowsBottom)
      ? Math.min(geometry.cap.bottom, geometry.capRowsBottom)
      : geometry.cap.bottom;
    const yOverlap =
      geometry.second.top < capBottom - 0.5 &&
      geometry.second.bottom > geometry.cap.top + 0.5;
    if (yOverlap) {
      expect(
        geometry.second.left,
        `${label} second-line glyph clears the drop cap`,
      ).toBeGreaterThanOrEqual(geometry.cap.right - 0.5);
    } else {
      expect(geometry.second.left, `${label} second line at opening edge`).toBeCloseTo(
        geometry.openingLeft,
        0,
      );
    }
    // A clipped gilt initial paints a short box; a full two-line M is taller
    // than one body line.
    expect(
      geometry.cap.bottom - geometry.cap.top,
      `${label} drop cap not clipped mid-glyph`,
    ).toBeGreaterThan((geometry.second.bottom - geometry.second.top) * 1.5);
  }
});

test("Litany speaker marks share one spoken-text edge across All lines", async ({ page }) => {
  // "All:" is wider than ℣./℟. It must hang into the margin rather than
  // widen every sigil in its liturgical-block — otherwise the Kyrie triad
  // sits further in than the preceding O Christ exchange (and the ℟. of
  // the corporate Lord's Prayer below).
  for (const width of [320, 390, 920]) {
    await page.setViewportSize({ width, height: 900 });
    await openDatedPage(page, "/prime/2026-03-15", "light");

    const geometry = await page.evaluate(() => {
      const section = [...document.querySelectorAll("h2")].find((h) =>
        h.textContent.includes("Litany"),
      );
      const rows = [];
      let allSigilLeft = null;
      for (let el = section.nextElementSibling; el && el.tagName !== "H2"; el = el.nextElementSibling) {
        for (const line of el.querySelectorAll?.(".versicle-line, .response-line, .all-line") ?? []) {
          const sigil = line.querySelector(".sigil");
          const text = line.querySelector(".sigil-text");
          rows.push({
            sigil: sigil?.textContent ?? "",
            textLeft: text.getBoundingClientRect().left,
            text: (text.textContent || "").slice(0, 36),
          });
          if (sigil?.classList.contains("sigil-all")) {
            allSigilLeft = sigil.getBoundingClientRect().left;
          }
        }
      }
      return {
        rows,
        allSigilLeft,
        overflow: document.documentElement.scrollWidth > window.innerWidth + 1,
      };
    });

    expect(geometry.rows.length, `${width}px litany dialogue lines`).toBeGreaterThanOrEqual(5);
    expect(
      geometry.rows.some((row) => row.sigil === "All:"),
      `${width}px includes All speaker mark`,
    ).toBe(true);
    expect(geometry.overflow, `${width}px horizontal overflow`).toBe(false);
    expect(geometry.allSigilLeft, `${width}px All: stays on-screen`).toBeGreaterThanOrEqual(0);

    const edge = geometry.rows[0].textLeft;
    for (const row of geometry.rows) {
      expect(row.textLeft, `${width}px ${row.sigil} ${row.text}`).toBeCloseTo(edge, 0);
    }
  }
});

test("print keeps the designed 11pt prayer size at a desktop viewport", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.emulateMedia({ media: "print" });
  await openDatedPage(page, `/lauds/${testDate}`);

  const printStyles = await page.evaluate(() => {
    const body = getComputedStyle(document.body);
    const elements = getComputedStyle(document.querySelector(".elements"));
    return {
      bodyFont: parseFloat(body.fontSize),
      prayerFont: parseFloat(elements.fontSize),
      prayerMaxWidth: elements.maxWidth,
      headerDisplay: getComputedStyle(document.querySelector("header")).display,
      sessionSummaryDisplay: getComputedStyle(
        document.querySelector(".session-prayers > summary"),
      ).display,
    };
  });

  // CSS px are 96/in; 11pt therefore computes to 14.666…px.
  expect(printStyles.bodyFont).toBeCloseTo(44 / 3, 1);
  expect(printStyles.prayerFont).toBeCloseTo(printStyles.bodyFont, 1);
  // Paper keeps a book measure (30em ≈ the screen's ~70 characters), not
  // the full sheet width, which ran to 120-odd characters a line.
  expect(parseFloat(printStyles.prayerMaxWidth)).toBeCloseTo(30 * printStyles.bodyFont, 0);
  expect(printStyles.headerDisplay).toBe("none");
  expect(printStyles.sessionSummaryDisplay).toBe("none");
  await expect(page.locator(".session-prayers .liturgical-block").first()).toBeVisible();
});

test("the prayers before and after the Office keep the reader's choice for their hour", async ({ page }) => {
  const before = (hour, date) => page.goto(`/${hour}/${date}`).then(() => page.locator('details.session-prayers[data-prayers$="/Prayers Before the Office"]'));
  const after = () => page.locator('details.session-prayers[data-prayers$="/Prayers After the Office"]');

  // Sext's open closed, Lauds's open, until the reader chooses.
  await expect(await before("sext", testDate)).not.toHaveAttribute("open");
  await page.locator("details.session-prayers > summary", { hasText: "Prayers Before the Office" }).click();
  await expect(await before("sext", "2026-03-22")).toHaveAttribute("open");
  // Another hour keeps its own default.
  await expect(await before("terce", "2026-03-22")).not.toHaveAttribute("open");

  // Lauds's prayers after the Office closed, then left out in the Triduum,
  // keep the choice for when they return.
  await before("lauds", testDate);
  await page.locator("details.session-prayers > summary", { hasText: "Prayers After the Office" }).click();
  await before("lauds", "2026-04-10");
  await expect(after()).toHaveCount(0);
  await expect(await before("lauds", "2026-04-20")).toHaveAttribute("open");
  await expect(after()).not.toHaveAttribute("open");
});

// Where the browser cannot ease a height to auto (WebKit), app.js turns the
// disclosures' fold in script. A disclosure folding shut is still [open]:
// pressed again it opens, and that is the choice kept; the ordo's "Show
// office details" is not undone by a day that was folding; the hour's date
// in the header turns the picker on the fold too. Reduced motion cuts.
test("disclosures folded in script turn back when pressed mid-fold", { tag: "@webkit" }, async ({ page, browserName }) => {
  test.skip(browserName !== "webkit", "Chromium eases the fold in CSS (interpolate-size); the script's fold is for the other engines");
  await page.emulateMedia({ reducedMotion: "no-preference" });
  const ready = () => page.waitForFunction(() => document.documentElement.classList.contains("motion-ready"));

  await openDatedPage(page, `/lauds/${testDate}`);
  await ready();
  await page.evaluate(() => localStorage.removeItem("office-prayers-open"));
  const prayers = page.locator('details.session-prayers[data-prayers$="/Prayers Before the Office"]');
  await expect(prayers).toHaveAttribute("open");
  await prayers.locator("summary").evaluate((summary) => {
    summary.click();
    summary.click();
  });
  await expect(prayers).not.toHaveClass(/is-folding/);
  await expect(prayers).toHaveAttribute("open");
  expect(await page.evaluate(() => JSON.parse(localStorage.getItem("office-prayers-open")))).toEqual({ "lauds/Prayers Before the Office": true });

  await openDatedPage(page, "/calendar/2026/03");
  await ready();
  const day = page.locator(".day-disclosures details.day-office-details").first();
  await day.locator("summary").click();
  await expect(day).toHaveAttribute("open");
  await page.evaluate(() => {
    document.querySelector(".day-disclosures details.day-office-details > summary").click();
    document.querySelector(".calendar-expand").click();
  });
  await expect(page.locator(".calendar-expand")).toHaveAttribute("aria-pressed", "true");
  // A fold that was not stopped would still be running, and would land shut
  // once it ends: wait until no fold is left, then read the state it leaves.
  await expect(page.locator(".day-disclosures details.is-folding")).toHaveCount(0);
  await expect.poll(() => day.evaluate((el) => el.getAnimations({ subtree: true }).length)).toBe(0);
  await expect(day).toHaveAttribute("open");
  await expect(page.locator(".day-disclosures details:not([open])")).toHaveCount(0);

  await openDatedPage(page, `/sext/${testDate}`);
  await ready();
  // Press and look in the same task: the turn is started by the click
  // handler, and a slow runner could otherwise see it already over.
  const pressTurns = () => page.locator("button.hour-meta-date").evaluate((button) => {
    button.click();
    return [...document.querySelectorAll("#hour-date-nav > :not(summary)")].some((part) => part.getAnimations().length > 0);
  });
  expect(await pressTurns()).toBe(true);
  await expect(page.locator("#hour-date-nav")).toHaveAttribute("open");
  await expect(page.locator("button.hour-meta-date")).toHaveAttribute("aria-expanded", "true");
  await page.locator("button.hour-meta-date").click();
  await expect(page.locator("#hour-date-nav")).not.toHaveAttribute("open");
  await expect(page.locator("button.hour-meta-date")).toHaveAttribute("aria-expanded", "false");

  await page.emulateMedia({ reducedMotion: "reduce" });
  expect(await pressTurns()).toBe(false);
  await expect(page.locator("#hour-date-nav")).toHaveAttribute("open");
});

test("closing antiphons share one left edge whatever their length", async ({ page }) => {
  // Vespers of 2026-09-22 closes psalms with both one-line and wrapping antiphons.
  for (const width of [390, 1280]) {
    await page.setViewportSize({ width, height: 844 });
    await openDatedPage(page, "/vespers/2026-09-22");
    const lefts = await page.locator(".elements > :is(.psalm, .canticle) + .antiphon").evaluateAll((antiphons) =>
      antiphons.map((antiphon) => Math.round(antiphon.getBoundingClientRect().left)),
    );
    expect(lefts.length, `${width}px closing antiphons`).toBeGreaterThan(3);
    expect(new Set(lefts).size, `${width}px closing antiphon edges ${lefts.join(", ")}`).toBe(1);
  }
});

test("long opening verses return to the numbered text edge below the initial", async ({ page }) => {
  for (const width of [320, 390, 540]) {
    await page.setViewportSize({ width, height: 844 });
    await openDatedPage(page, "/vespers/2026-06-18");
    for (const size of ["normal", "large"]) {
      await page.evaluate((value) => document.documentElement.setAttribute("data-text-size", value), size);
      const geometry = await page.locator(".psalm-verses").first().evaluate((psalm) => {
        const opening = psalm.querySelector(".verse");
        const leading = parseFloat(getComputedStyle(opening).lineHeight);
        const walker = document.createTreeWalker(opening, NodeFilter.SHOW_TEXT);
        const lines = new Map();
        let node;
        let first = true;
        while ((node = walker.nextNode())) {
          for (let i = 0; i < node.length; i++) {
            if (first) { first = false; continue; } // The initial has its own ink box.
            if (/\s/.test(node.textContent[i])) continue;
            const range = document.createRange();
            range.setStart(node, i);
            range.setEnd(node, i + 1);
            const rect = range.getBoundingClientRect();
            // Mediant has an optical vertical offset; it is not a new line.
            if (node.parentElement.closest(".mediant")) continue;
            // A smaller posture cue has its own glyph top on the same line.
            const y = [...lines.keys()].find((top) => Math.abs(top - rect.top) < leading / 2) ?? Math.round(rect.top);
            lines.set(y, Math.min(lines.get(y) ?? Infinity, rect.left));
          }
        }
        return {
          lines: [...lines.entries()].sort((a, b) => a[0] - b[0]).map((line) => line[1]),
          edge: psalm.querySelector(".verse-body").getBoundingClientRect().left,
          overflow: document.documentElement.scrollWidth > innerWidth,
        };
      });
      expect(geometry.overflow).toBe(false);
      if (width <= 390) expect(geometry.lines.length).toBeGreaterThan(2);
      for (const left of geometry.lines.slice(2)) {
        expect(Math.abs(left - geometry.edge), `${width}px ${size} continuation alignment`).toBeLessThan(1);
      }
    }
  }
});

// The print diurnal's rule, as the psalms keep it above: below a dropped
// initial, a prose opening turns over at the spoken-text edge its ℟ shares,
// not back at the margin under the letter. 1 Cor. 6:20 is the reported case.
// One test per width: the twenty-four layouts measured in one test outran its
// timeout on a loaded CI runner. Each page is opened once per width.
const proseOpenings = {
  "/none/2026-10-13": [
    { block: ".chapter .liturgical-block", opening: ".plain-line:first-child" },
  ],
  "/lauds/2026-10-13": [
    { block: ".chapter .liturgical-block", opening: ".plain-line:first-child" },
    { block: ".collect .liturgical-block", opening: ".plain-line:first-child" },
    { block: ".corporate-lord-prayer", opening: ".corporate-lord-prayer-officiant" },
  ],
};
for (const width of [320, 390, 1280]) {
  test(`prose openings turn over at the response's text edge below the initial at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 844 });
    for (const [path, openings] of Object.entries(proseOpenings)) {
      await openDatedPage(page, path);
      for (const { block, opening } of openings) for (const fallback of [false, true]) {
        const tag = fallback ? await fallbackInitials(page) : null;
        await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));
        const target = page.locator(block).first();
        const label = `${path} ${block} ${width}px ${fallback ? "fallback" : "native"}`;
        await expect(target.locator(opening)).not.toHaveClass(/initial-raised/);
        const rows = await target.locator(opening).evaluate(rowStartsIn);
        const edge = await target.locator(".response-line .sigil-text").first().evaluate((el) => el.getBoundingClientRect().left);
        if (width <= 390) expect(rows.length, `${label} turns over`).toBeGreaterThan(2);
        // Beside a narrow initial a line meets the same edge; never short of it.
        for (const left of rows.slice(0, 2)) expect(left, `${label} beside the initial`).toBeGreaterThan(edge - 1);
        for (const left of rows.slice(2)) expect(Math.abs(left - edge), `${label} turnover at the text edge`).toBeLessThan(1);
        await expectInitialInkClear(page, target, opening, `${label} ink clears the initial`);
        if (tag) await tag.evaluate((el) => el.remove());
      }
    }
  });
}

test("wide and narrow initials clear text in native and fallback layouts", { tag: "@webkit" }, async ({ page }) => {
  for (const width of [320, 390]) {
    await page.setViewportSize({ width, height: 844 });
    await openDatedPage(page, "/vespers/2026-06-18");
    for (const size of ["normal", "large"]) {
      await page.evaluate(value => document.documentElement.setAttribute("data-text-size", value), size);
      for (const fallback of [false, true]) {
        const override = fallback ? await fallbackInitials(page) : null;
        for (const initial of ["W", "I"]) {
          const geometry = await page.locator(".psalm-verses").first().evaluate((psalm, letter) => {
            const opening = psalm.querySelector(".verse");
            // Deliberate layout fixture: exercise the extremes of the font's
            // initial widths without depending on a particular day's psalms.
            opening.textContent = letter + "ith all my heart I will give thanks unto the Lord, and tell of all his wonderful works. With all my heart I will give thanks unto the Lord.";
            opening.dataset.initial = letter;
            const node = opening.firstChild;
            const word = node.splitText(1);
            word.splitText(3);
            const incipit = document.createElement("span");
            incipit.className = "initial-word";
            opening.insertBefore(incipit, word);
            incipit.appendChild(word);
            const glyph = (text, index) => {
              const range = document.createRange();
              range.setStart(text, index);
              range.setEnd(text, index + 1);
              const { left, right, top, bottom } = range.getBoundingClientRect();
              return { left, right, top, bottom };
            };
            const cap = glyph(node, 0);
            const following = glyph(word, 0);
            return {
              cap, following,
              last: glyph(opening.lastChild, opening.lastChild.length - 1),
              next: psalm.querySelector(".verse.numbered").getBoundingClientRect().top,
              gloria: psalm.parentElement.querySelector(".gloria-patri").getBoundingClientRect().left +
                parseFloat(getComputedStyle(psalm.parentElement.querySelector(".gloria-patri")).paddingLeft),
              edge: psalm.querySelector(".verse-body").getBoundingClientRect().left,
              overflow: document.documentElement.scrollWidth > innerWidth,
            };
          }, initial);
          const label = `${width}/${size}/${fallback ? "fallback" : "native"}/${initial}`;
          expect(geometry.overflow, label).toBe(false);
          expect(geometry.following.left, label).toBeGreaterThanOrEqual(geometry.cap.right - .5);
          expect(geometry.next, label).toBeGreaterThan(geometry.cap.bottom);
          expect(geometry.next, label).toBeGreaterThan(geometry.last.top);
          expect(Math.abs(geometry.gloria - geometry.edge), label).toBeLessThan(1);
        }
        if (override) await override.evaluate(node => node.remove());
      }
    }
  }
});

test("Triduum distinguishes silent prayers and the collect conclusion", async ({ page }) => {
  for (const theme of ["light", "dark"]) {
    await openDatedPage(page, "/lauds/2026-04-09?form=priest", theme);
    const collect = page.locator(".collect");
    await expect(collect).toHaveCount(1);
    await expect(collect.locator(".spoken-text")).toContainText("Almighty God");
    await expect(collect.locator(".secret-text").first()).toContainText("Who with thee");
    await expect(page.locator(".secret-text").filter({ hasText: /^Our Father/ })).toHaveCount(1);
    const colors = await collect.evaluate(el => ({
      spoken: getComputedStyle(el.querySelector(".spoken-text")).color,
      silent: getComputedStyle(el.querySelector(".secret-text")).color,
    }));
    expect(colors.silent).not.toBe(colors.spoken);
  }
  await page.goto("/compline/2026-04-11?form=priest");
  await expect(page.locator(".collect .secret-text")).toHaveCount(0);
});

// A newcomer's word in a rubric opens its note above the word, so the note
// never covers the prayer it explains, and closes by a second tap, a tap
// elsewhere, or Escape.
test("a rubric's secretly opens its note above the word", { tag: "@webkit" }, async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  for (const theme of ["light", "dark"]) {
    await openDatedPage(page, `/lauds/${testDate}`, theme);
    const rubric = page.locator("p.rubric", { hasText: "are said secretly." }).first();
    const term = rubric.getByRole("button", { name: "secretly" });
    await expect(rubric).toHaveText("The Our Father and Hail Mary are said secretly.");
    await expect(term).toHaveAttribute("aria-expanded", "false");
    // Closed, the note is an empty live region clipped out of sight.
    const note = page.locator("#gloss-note");
    await expect(note).toHaveClass(/closed/);

    await term.scrollIntoViewIfNeeded();
    await term.click();
    await expect(term).toHaveAttribute("aria-expanded", "true");
    await expect(note).not.toHaveClass(/closed/);
    await expect(note).toContainText("Only the first words are said aloud.");
    const [t, n] = [await term.boundingBox(), await note.boundingBox()];
    expect(n.y + n.height).toBeLessThanOrEqual(t.y);
    expect(n.x).toBeGreaterThanOrEqual(0);
    expect(n.x + n.width).toBeLessThanOrEqual(390);

    await term.click();
    await expect(note).toHaveClass(/closed/);
    await term.click();
    await page.keyboard.press("Escape");
    await expect(note).toHaveClass(/closed/);
    await expect(term).toBeFocused();
    // A tap on the prayer's plain text, which iOS answers with no click.
    await term.click();
    await expect(note).not.toHaveClass(/closed/);
    const prayer = await page.locator(".secret-text").first().boundingBox();
    await page.touchscreen.tap(prayer.x + 20, prayer.y + prayer.height / 2);
    await expect(note).toHaveClass(/closed/);
    await expect(term).toHaveAttribute("aria-expanded", "false");
  }
});

// The term stays inline: as a <button> it laid out as inline-block, and the
// rubric's closing stop wrapped alone onto the next line.
test("a glossed term keeps the rubric's stop on its line", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await openDatedPage(page, "/lauds/2026-04-09");
  const rubric = page.locator("p.rubric", { hasText: "are said secretly." }).first();
  await expect(rubric.getByRole("button", { name: "secretly" })).toBeVisible();
  const tops = await rubric.evaluate((p) => {
    const term = p.querySelector(".gloss-term");
    const stop = term.nextSibling;
    const range = document.createRange();
    range.setStart(stop, 0);
    range.setEnd(stop, 1);
    const rects = term.getClientRects();
    return { term: rects[rects.length - 1].top, stop: range.getBoundingClientRect().top, text: stop.data };
  });
  expect(tops.text).toBe(".");
  expect(Math.abs(tops.stop - tops.term)).toBeLessThan(2);
});

// Compline's Our Father before the Confession has no voiced words, so its
// rubric takes the whole-prayer note, not the incipit's.
test("entirely in secret takes its own note", async ({ page }) => {
  await openDatedPage(page, `/compline/${testDate}`);
  await page.getByRole("button", { name: "entirely in secret" }).click();
  await expect(page.locator("#gloss-note")).toContainText("The whole prayer, shown in gray, is said silently.");
});

// One note answers a glossed word and an ordo mark alike: the same card,
// fading in and out on Tempo's settle by its ink alone (no rise, no slide),
// and cut under reduced motion.
test("the note fades on Tempo's settle for a word and a mark alike, and cuts under reduced motion", { tag: "@webkit" }, async ({ page }) => {
  const settle = await page.goto("/").then(() => page.evaluate(() => {
    const root = getComputedStyle(document.documentElement);
    const ms = (name) => parseFloat(root.getPropertyValue(name)) / 1000 + "s";
    return { in: ms("--tempo-settle-in"), out: ms("--tempo-settle-out") };
  }));
  const card = (note) => note.evaluate((el) => {
    const s = getComputedStyle(el);
    return { property: s.transitionProperty, duration: s.transitionDuration, transform: s.transform, background: s.backgroundColor, border: s.borderTopColor, opacity: s.opacity, classes: el.className };
  });
  const looks = [];
  for (const [path, open] of [
    [`/lauds/${testDate}`, (page) => page.getByRole("button", { name: "secretly" }).first()],
    ["/calendar/2026/02", (page) => page.locator("#d-2026-02-25 .day-mobile-rank")],
  ]) {
    await page.emulateMedia({ reducedMotion: "no-preference" });
    await openDatedPage(page, path);
    const note = page.locator("#gloss-note");
    const trigger = open(page);
    await trigger.scrollIntoViewIfNeeded();
    await trigger.click();
    await expect(note).not.toHaveClass(/closed|faded/);
    const shown = await card(note);
    expect(shown.property, path).toBe("opacity");
    expect(shown.duration, path).toBe(settle.in);
    expect(shown.transform, `${path}: never moved`).toBe("none");
    looks.push([shown.background, shown.border]);
    // Going, it fades with its words still in it, then is put out of sight.
    // Read in the same task as the key, before the way out has run.
    const going = await note.evaluate((el) => {
      document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
      const s = getComputedStyle(el);
      return { duration: s.transitionDuration, transform: s.transform, classes: el.className, text: el.textContent };
    });
    expect(going.classes, path).toMatch(/faded/);
    expect(going.classes, path).not.toMatch(/closed/);
    expect(going.duration, path).toBe(settle.out);
    expect(going.transform, `${path}: never moved`).toBe("none");
    expect(going.text, path).not.toBe("");
    await expect(note).toHaveClass(/closed/);

    await page.emulateMedia({ reducedMotion: "reduce" });
    await trigger.click();
    await expect(note).not.toHaveClass(/closed|faded/);
    expect(parseFloat((await card(note)).duration), `${path}: a cut`).toBeLessThan(0.001);
    // Measured at its full size, so it opens clear of what it explains, as with motion.
    const [n, t] = await Promise.all([note.boundingBox(), trigger.boundingBox()]);
    expect(n.y + n.height <= t.y || n.y >= t.y + t.height, `${path}: clear of its word`).toBe(true);
    await page.keyboard.press("Escape");
    await expect(note).toHaveClass(/closed/);
  }
  expect(looks[1], "the same card for a word and a mark").toEqual(looks[0]);
});

test("the Great O keeps the prayer's measure and the whole answer fits in landscape", { tag: "@webkit" }, async ({ page }) => {
  await page.setViewportSize({ width: 568, height: 320 });
  await openDatedPage(page, "/vespers/2026-12-23");
  const initial = page.locator(".antiphon .o-initial").last();
  // Measure the word after the O against the same text without illumination.
  const shift = await initial.evaluate(o => {
    const range = document.createRange();
    range.setStart(o.nextSibling, 1);
    range.setEnd(o.nextSibling, 2);
    const lit = range.getBoundingClientRect();
    o.classList.remove("o-initial");
    const plain = range.getBoundingClientRect();
    o.classList.add("o-initial");
    return Math.hypot(lit.x - plain.x, lit.y - plain.y);
  });
  expect(shift).toBeLessThan(0.5);
  await initial.evaluate(o => o.scrollIntoView({ block: "center", behavior: "instant" }));
  await initial.tap();
  const answer = page.locator(".gloss-answer");
  await expect(answer).toBeVisible();
  // A transformed letter can report an intersection ratio just shy of 1
  // even well inside the viewport. Check the actual edges of both boxes.
  for (const el of [initial, answer]) {
    const box = await el.boundingBox();
    expect(box.y).toBeGreaterThanOrEqual(0);
    expect(box.y + box.height).toBeLessThanOrEqual(320);
  }
  await expect(page.locator(".gloss-acrostic-title")).toHaveText([
    "Emmanuel", "Rex Gentium", "Oriens", "Clavis David", "Radix Jesse", "Adonai", "Sapientia",
  ]);
});

test("Great O Antiphons illuminate O, open by touch and keyboard, reveal ERO CRAS on 23 Dec, and leave ordinary O antiphons unchanged", { tag: "@webkit" }, async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  const note = page.locator("#gloss-note");

  // 23 December (O Emmanuel) in both themes: touch, keyboard, AA gold contrast, unbroken titles, and screen-reader spelling.
  for (const theme of ["light", "dark"]) {
    await openDatedPage(page, "/vespers/2026-12-23", theme);
    const initials = page.locator(".antiphon .o-initial");
    await expect(initials).toHaveCount(2);
    const fullAntiphons = page.locator(".antiphon").filter({ hasText: "our King and Lawgiver" });
    await expect(fullAntiphons).toHaveCount(2);
    const fullAntiphon = fullAntiphons.last();
    const fullInitial = fullAntiphon.locator(".o-initial");
    const antLabel = fullAntiphon.locator("em.gloss-quiet");
    await expect(fullInitial).toHaveText("O");
    await expect(fullInitial).toHaveAttribute("role", "button");
    await expect(fullInitial).toHaveAttribute("tabindex", "0");
    await expect(fullInitial).toHaveAttribute("aria-expanded", "false");
    await expect(fullInitial).toHaveAttribute("aria-controls", "gloss-note");
    await expect(fullInitial).toHaveAttribute("aria-describedby", "o-initial-hint");
    await expect(page.locator("#o-initial-hint")).toHaveText("Great Antiphon note");
    // Adjacent Ant. remains non-tabbable while still tappable.
    await expect(antLabel).not.toHaveAttribute("tabindex");
    await expect(antLabel).not.toHaveAttribute("role");
    // English text and pointing stay intact.
    await expect(fullAntiphon).toContainText("O Emmanuel,");

    // Keyboard access: Enter opens, Escape closes and returns focus, Space opens.
    await fullInitial.scrollIntoViewIfNeeded();
    await fullInitial.focus();
    await page.keyboard.press("Enter");
    await expect(fullInitial).toHaveAttribute("aria-expanded", "true");
    await expect(note).not.toHaveClass(/closed/);
    await expect(note.locator(".gloss-title")).toHaveText("O Emmanuel");
    await expect(note.locator(".gloss-acrostic")).toHaveAttribute("aria-hidden", "true");
    await expect(note.locator(".gloss-answer")).toHaveAttribute("aria-hidden", "true");
    const letters = await note.locator(".gloss-acrostic-initial").allTextContents();
    expect(letters.join("")).toBe("EROCRAS");
    await expect(note.locator(".gloss-answer em")).toHaveText("Ero cras");
    await expect(note.locator(".gloss-answer")).toContainText("“Tomorrow I shall come.”");
    await expect(note.locator(".sr-only")).toContainText("E, R, O. C, R, A, S");
    // Multi-word titles stay unbroken on one line and no line starts with a middot.
    const wrapping = await note.locator(".gloss-acrostic").evaluate(el => {
      const titles = [...el.querySelectorAll(".gloss-acrostic-title")];
      const splitTitles = titles.filter(item => item.getClientRects().length > 1).map(item => item.textContent);
      const dots = [...el.querySelectorAll(".gloss-acrostic-dot")];
      const leadingDots = dots.filter(dot => {
        const prev = dot.previousElementSibling;
        if (!prev) return true;
        const dr = dot.getBoundingClientRect();
        const pr = prev.getBoundingClientRect();
        return dr.top >= pr.bottom - 1;
      }).length;
      return { splitTitles, leadingDots };
    });
    expect(wrapping.splitTitles, `${theme}: no split Latin title`).toEqual([]);
    expect(wrapping.leadingDots, `${theme}: no orphaned leading middot`).toBe(0);
    // The note opens clear of the O and inside the viewport.
    const [t, n] = [await fullInitial.boundingBox(), await note.boundingBox()];
    expect(n.y + n.height <= t.y || n.y >= t.y + t.height, `${theme}: clear of O`).toBe(true);
    expect(n.x).toBeGreaterThanOrEqual(0);
    expect(n.x + n.width).toBeLessThanOrEqual(390);
    // Small lettering uses --today-ink and passes WCAG 2.1 AA (>= 4.5:1) on --surface.
    const colors = await page.evaluate(() => {
      const gold = getComputedStyle(document.documentElement).getPropertyValue("--gold").trim();
      const probe = document.createElement("span");
      probe.style.color = gold;
      document.body.appendChild(probe);
      const want = getComputedStyle(probe).color;
      probe.style.color = "var(--today-ink)";
      const small = getComputedStyle(probe).color;
      probe.remove();
      const lum = (rgb) => {
        const [r, g, b] = rgb.match(/\d+/g).map(v => {
          const c = Number(v) / 255;
          return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
        });
        return 0.2126 * r + 0.7152 * g + 0.0722 * b;
      };
      const o = document.querySelector(".o-initial");
      const fg = getComputedStyle(document.querySelector(".gloss-acrostic-initial")).color;
      const bg = getComputedStyle(document.getElementById("gloss-note")).backgroundColor;
      const [l1, l2] = [lum(fg), lum(bg)].sort((a, b) => b - a);
      const scale = parseFloat(getComputedStyle(o).getPropertyValue("--o-scale")) || 1;
      return {
        want, small,
        oColor: getComputedStyle(o).color,
        acrosticColor: fg,
        contrast: (l1 + 0.05) / (l2 + 0.05),
        touchWidth: parseFloat(getComputedStyle(o, "::before").width) * scale,
      };
    });
    expect(colors.oColor, `${theme}: O uses --gold`).toBe(colors.want);
    expect(colors.acrosticColor, `${theme}: small gold initials`).toBe(colors.small);
    expect(colors.contrast, `${theme}: acrostic initials pass WCAG AA`).toBeGreaterThanOrEqual(4.5);
    expect(colors.touchWidth, `${theme}: coarse touch target >= 44px`).toBeGreaterThanOrEqual(43.5);

    await page.keyboard.press("Escape");
    await expect(note).toHaveClass(/closed/);
    await expect(fullInitial).toBeFocused();
    await page.keyboard.press("Space");
    await expect(note).not.toHaveClass(/closed/);
    await fullInitial.click();
    await expect(note).toHaveClass(/closed/);

    // Touch access: tapping O opens O Emmanuel and tapping the adjacent Ant. still opens Antiphon.
    const oBox = await fullInitial.boundingBox();
    await page.touchscreen.tap(oBox.x + oBox.width / 2, oBox.y + oBox.height / 2);
    await expect(note).not.toHaveClass(/closed/);
    await expect(note.locator(".gloss-title")).toHaveText("O Emmanuel");
    const antBox = await antLabel.boundingBox();
    await page.touchscreen.tap(antBox.x + antBox.width / 2, antBox.y + antBox.height / 2);
    await expect(note).not.toHaveClass(/closed/);
    await expect(note.locator(".gloss-title")).toHaveText("Antiphon");
    await expect(note.locator(".gloss-acrostic")).toHaveCount(0);
    await page.keyboard.press("Escape");
    await expect(note).toHaveClass(/closed/);

    // Print hides the note and clears the underline even if a quiet gloss is still marked open.
    await page.emulateMedia({ media: "print" });
    const printed = await fullInitial.evaluate(el => {
      el.classList.add("gloss-out");
      const out = {
        decoration: getComputedStyle(el).textDecorationLine,
        noteDisplay: getComputedStyle(document.getElementById("gloss-note")).display,
      };
      el.classList.remove("gloss-out");
      return out;
    });
    expect(printed.decoration, `${theme}: print clears underline`).toBe("none");
    expect(printed.noteDisplay, `${theme}: print hides note`).toBe("none");
    await page.emulateMedia({ media: "screen" });
  }

  // 17 December (O Sapientia): reveals the Latin invocation without spoiling ERO CRAS.
  await openDatedPage(page, "/vespers/2026-12-17", "light");
  const dec17 = page.locator(".antiphon .o-initial").first();
  await dec17.scrollIntoViewIfNeeded();
  await dec17.click();
  await expect(note.locator(".gloss-title")).toHaveText("O Sapientia");
  await expect(note.locator(".gloss-acrostic")).toHaveCount(0);
  // The Expectation commemoration begins with O, but only O Wisdom is illuminated.
  const virgin = page.locator(".antiphon", { hasText: "O holy Mary" });
  await expect(virgin).toHaveCount(1);
  await expect(virgin.locator(".o-initial")).toHaveCount(0);
  await expect(page.locator(".antiphon .o-initial")).toHaveCount(2);

  // 20 December (I Vespers of St Thomas Apostle): O Clavis David in a commemoration.
  await openDatedPage(page, "/vespers/2026-12-20", "dark");
  const dec20 = page.locator(".antiphon .o-initial");
  await expect(dec20).toHaveCount(1);
  await dec20.scrollIntoViewIfNeeded();
  await dec20.click();
  await expect(note.locator(".gloss-title")).toHaveText("O Clavis David");
});

test("home keeps feast and octave above the recovery link, including after midnight", async ({ page }) => {
  await openDatedPage(page, "/?date=2026-12-25");
  const order = () => page.locator(".home-day-head").evaluate(el => {
    const notice = el.querySelector(".not-today-notice");
    return [...el.querySelectorAll("h1, .feast, .octave-note")].every(item =>
      Boolean(item.compareDocumentPosition(notice) & Node.DOCUMENT_POSITION_FOLLOWING) &&
      item.getBoundingClientRect().bottom <= notice.getBoundingClientRect().top);
  });
  expect(await order()).toBe(true);
  await expect(page.locator(".color-band")).toHaveCount(0);
  await expect(page.getByText("Liturgical color:", { exact: false })).toHaveCount(1);

  const today = await serverTodaySlug(page);
  const beforeMidnight = await page.evaluate(slug => new Date(`${slug}T23:59:00`).getTime(), today);
  await page.clock.install({ time: new Date(beforeMidnight) });
  await page.goto(`/?date=${today}`);
  await expect(page.locator(".not-today-notice")).toHaveCount(0);
  await page.clock.fastForward("02:00");
  await expect(page.locator(".not-today-notice")).toHaveAttribute("role", "status");
  expect(await order()).toBe(true);
});

test("home's versicle takes only the height its head has to spare", async ({ page }) => {
  // Each day is opened as the reader's today, so no recovery link joins the head.
  const open = async (date, width, height) => {
    await page.setViewportSize({ width, height });
    await page.clock.setFixedTime(new Date(`${date}T15:56:00-04:00`));
    await page.goto(`/?date=${date}`);
    await page.evaluate(() => document.fonts.ready);
    await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
    return page.evaluate(() => ({
      shown: document.querySelector(".home-versicle")?.checkVisibility() ?? null,
      scrolls: document.documentElement.scrollHeight > innerHeight,
    }));
  };
  // St Placidus's two lines fit a 412×735 phone without moving the hours, and
  // so, with no colophon under the arch, do the Holy Angels' four.
  expect(await open("2026-10-05", 412, 735)).toEqual({ shown: true, scrolls: false });
  expect(await open("2026-10-02", 412, 735)).toEqual({ shown: true, scrolls: false });
  // On a narrow phone, where the day's lines wrap, they do not, so the head
  // goes without them; a taller phone has room.
  expect(await open("2026-10-02", 320, 740)).toEqual({ shown: false, scrolls: false });
  expect(await open("2026-10-02", 430, 932)).toEqual({ shown: true, scrolls: false });
  // A 667px phone has none to spare.
  expect(await open("2026-10-05", 375, 667)).toEqual({ shown: false, scrolls: false });
  // A Lenten feria is stripped: no versicle at all.
  expect((await open("2026-03-11", 412, 735)).shown).toBe(null);
});

test("first-class hours stand in a frame that leaves the measure and ends at the prayer", async ({ page }) => {
  for (const [width, height] of [[390, 844], [1280, 900], [1920, 1080]]) {
    await page.setViewportSize({ width, height });
    await openDatedPage(page, "/lauds/2026-12-25");
    await expect(page.locator("body")).toHaveClass(/rank-first-class/);
    const frame = await page.locator(".office-hour").evaluate(el => {
      const before = getComputedStyle(el, "::before");
      const after = getComputedStyle(el, "::after");
      const elements = el.querySelector(".elements").getBoundingClientRect();
      const epilogue = el.querySelector(".hour-epilogue").getBoundingClientRect();
      const grid = getComputedStyle(el).gridTemplateColumns.split(" ").map(parseFloat);
      return {
        drawn: before.borderLeftStyle === "double" && after.borderLeftStyle === "double",
        // Each line sits in its own grid column, and the inner column is the full measure.
        side: grid[0], measure: grid[1], elementsWidth: elements.width,
        gap: getComputedStyle(el).columnGap,
        epilogueTop: epilogue.top, elementsBottom: elements.bottom,
      };
    });
    expect(frame.drawn).toBe(true);
    expect(frame.gap).toBe("0px");
    // The phone gives the frame a little of its measure; the desktop's measure stays untouched.
    expect(frame.elementsWidth).toBeLessThanOrEqual(frame.measure + 0.5);
    expect(frame.side).toBe(width < 920 ? 12 : 8);
    await openDatedPage(page, "/lauds/2026-10-07");
    const feria = await page.locator(".elements").evaluate(el => el.getBoundingClientRect().width);
    expect(frame.elementsWidth).toBeCloseTo(width < 920 ? feria - 24 : feria, 0);
    await openDatedPage(page, "/lauds/2026-12-25");
    // The phone's lines are drawn out past their columns to the screen's edge.
    const lines = await page.locator(".office-hour").evaluate(el => {
      const r = el.getBoundingClientRect();
      const before = getComputedStyle(el, "::before");
      const after = getComputedStyle(el, "::after");
      return { left: before.translate, right: after.translate, width: r.width };
    });
    expect(lines.left).toBe(width < 920 ? "-20px" : "none");
    expect(lines.right).toBe(width < 920 ? "20px" : "none");
  }
  // A feria has no frame.
  await openDatedPage(page, "/lauds/2026-10-07");
  await expect(page.locator("body")).not.toHaveClass(/rank-first-class/);
  expect(await page.locator(".office-hour").evaluate(el => getComputedStyle(el, "::before").content)).toBe("none");
});

// From 1680px the Apse vault stands in the margins beside the prayer. Its
// fixed layers are main's, so a first-class day keeps both its frame and its stars.
test("the wide hours' vault and a first-class frame keep their own layers", async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem("office-theme", "dark"));
  await page.setViewportSize({ width: 1920, height: 1080 });
  await openDatedPage(page, "/vespers/2026-12-25");
  await expect(page.locator("body")).toHaveClass(/rank-first-class/);
  const layers = await page.evaluate(() => {
    const hour = document.querySelector(".office-hour");
    const main = document.querySelector("main");
    const frame = getComputedStyle(hour, "::before");
    return {
      frame: frame.borderLeftStyle, framePosition: frame.position,
      vault: ["::before", "::after"].map((p) => {
        const s = getComputedStyle(main, p);
        return [s.position, Math.round(parseFloat(s.width))];
      }),
    };
  });
  expect(layers.frame).toBe("double");
  expect(layers.framePosition).not.toBe("fixed");
  if (await page.evaluate(() => CSS.supports("animation-timeline", "scroll()"))) {
    expect(layers.vault).toEqual([["fixed", 1920], ["fixed", 1920]]);
  }
});

test("Compline openings preserve words and align response columns around the blessing", async ({ page }) => {
  for (const width of [320, 390, 1280]) {
    await page.setViewportSize({ width, height: 900 });
    await openDatedPage(page, "/compline/2026-12-25");
    await expect(page.locator(".elements > .section-heading").first()).toHaveText("Opening");
    // The opening capital stays full size; only the rest of the run is small caps.
    const confession = page.locator(".opening-small-caps:visible").filter({ hasText: /^CONFESS$/ });
    await expect(confession).toHaveCount(1);
    expect(await confession.evaluate(el => getComputedStyle(el).fontVariantCaps)).toBe("all-small-caps");
    expect(await confession.evaluate(el => el.parentElement.textContent.startsWith("I CONFESS to God"))).toBe(true);
    expect(await confession.evaluate(el => el.previousSibling.textContent)).toBe("I ");
    const lines = page.locator(".elements .sigil:visible:not(.sigil-all)");
    const edges = await lines.evaluateAll(els => els.slice(0, 5).map(el => el.getBoundingClientRect().left));
    for (const edge of edges) expect(edge).toBeCloseTo(edges[0], 0);
    // "Blessing." runs in before its words, small and red, on the edge the ℣/℟ lines' words share.
    const blessing = page.locator(".blessing-line:visible").first();
    const label = blessing.locator(".blessing-label");
    await expect(label).toHaveText("Blessing.");
    const set = await blessing.evaluate(el => {
      const label = el.querySelector(".blessing-label");
      const ask = el.previousElementSibling.querySelector(".sigil-text").getBoundingClientRect();
      const r = label.getBoundingClientRect();
      return {
        left: r.left, top: r.top, askBottom: ask.bottom, askLeft: ask.left, right: el.getBoundingClientRect().right,
        size: parseFloat(getComputedStyle(label).fontSize) / parseFloat(getComputedStyle(el).fontSize),
        colour: getComputedStyle(label).color === getComputedStyle(el.previousElementSibling.querySelector(".sigil")).color,
        words: el.textContent.startsWith("Blessing. The Lord Almighty"),
      };
    });
    expect(set.left).toBeCloseTo(set.askLeft, 0);
    expect(set.size).toBeCloseTo(0.9, 2);
    expect(set.colour).toBe(true);
    expect(set.words).toBe(true);
    // On the line under the ask, never a line of its own.
    expect(set.top - set.askBottom).toBeLessThan(16);
    expect(set.right).toBeLessThanOrEqual(width);
  }
});

test("Matins sets each blessing close under the ask before it", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 900 });
  await openDatedPage(page, "/preview/matins/2026-11-29");
  const blessing = page
    .locator('.elements > [data-leader-slot="matins-ask-blessing"] + .liturgical-block:has(> .blessing-line:first-child)')
    .first();
  await expect(blessing.locator(".blessing-label")).toHaveText("Blessing.");
  const step = await blessing.evaluate(el => {
    const ask = [...el.previousElementSibling.querySelectorAll(".versicle-line")].find(l => l.offsetParent);
    return (el.getBoundingClientRect().top - ask.getBoundingClientRect().bottom) / parseFloat(getComputedStyle(el).getPropertyValue("--line"));
  });
  expect(step).toBeCloseTo(0.15, 1);
});

test("Office prayer instructions retain spacing and Marian collects share initial treatment", async ({ page }) => {
  for (const theme of ["light", "dark"]) {
    await openDatedPage(page, "/vespers/2026-09-22", theme);
    const rubric = page.locator(".session-prayers-content > .rubric").last();
    // A stanza's step of the prayer's line (the rhythm's space between elements), on screen and paper.
    const steps = () => rubric.evaluate(el => (el.getBoundingClientRect().top - el.previousElementSibling.getBoundingClientRect().bottom)
      / parseFloat(getComputedStyle(el).getPropertyValue("--line")));
    expect(await steps()).toBeCloseTo(0.45, 1);
    const collect = page.locator(".marian-antiphon .collect .plain-line").first();
    await expect(collect).toHaveAttribute("data-initial", "A");
    await expect(collect.locator(".initial-word")).toHaveText("lmighty");
    await page.emulateMedia({ media: "print" });
    await expect(rubric).toBeVisible();
    expect(await steps()).toBeCloseTo(0.45, 1);
    await page.emulateMedia({ media: "screen" });
  }
});

test("error pages display hostile input as text", async ({ page }) => {
  const payload = '<img src=x onerror="window.unsafeMarkup=true"> + " & / café';
  const response = await page.goto(`/?date=${encodeURIComponent(payload)}`);
  expect(response.status()).toBe(400);
  await expect(page.locator("h1")).toHaveText("No such day");
  // In curly quotes, and the example is the reader's today.
  await expect(page.locator(".not-found-msg")).toHaveText(
    new RegExp(`^“${payload.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}” is not a date\\. Dates in an address are written year-month-day, like \\d{4}-\\d{2}-\\d{2}\\.$`),
  );
  await expect(page.locator(".not-found img")).toHaveCount(0);
  expect(await page.evaluate(() => window.unsafeMarkup)).toBeUndefined();
  await expect(page.locator(".not-found-home a")).toHaveAttribute("href", /^\/\?date=\d{4}-\d{2}-\d{2}$/);
});

test("escaped page links retain navigation and report query values", async ({ page }) => {
  await page.goto("/lauds/2026-06-07");
  await expect(page.locator(".next-hour")).toHaveAttribute("href", "/prime/2026-06-07");
  const report = page.getByRole("link", { name: "Report a problem", exact: true }).first();
  const url = new URL(await report.getAttribute("href"));
  expect(url.hostname).toBe("github.com");
  expect(url.searchParams.get("body")).toContain("2026-06-07");
  expect(url.searchParams.get("body")).toContain("lauds");
  await page.locator(".next-hour").click();
  await expect(page).toHaveURL(/\/prime\/2026-06-07/);
});

// The screen stays awake while an hour is prayed, and sleeps three minutes
// after the closing cross came wholly into view (or ten minutes after the last
// touch anywhere); a return to the page or the next scroll wakes it again.
test("an hour lets the screen sleep once its end has been left in sight", async ({ page }) => {
  await page.clock.install();
  await page.addInitScript(() => {
    window.__wake = { requests: 0, held: 0 };
    const sentinel = () => {
      const target = new EventTarget();
      window.__wake.held++;
      let released = false;
      target.release = () => {
        if (!released) { released = true; window.__wake.held--; target.dispatchEvent(new Event("release")); }
        return Promise.resolve();
      };
      return target;
    };
    Object.defineProperty(navigator, "wakeLock", {
      configurable: true,
      value: { request: () => { window.__wake.requests++; return Promise.resolve(sentinel()); } },
    });
  });
  const held = () => page.evaluate(() => window.__wake.held);
  await openDatedPage(page, "/compline/2026-12-23");
  await expect.poll(held).toBe(1);
  // Mid-hour, five minutes' stillness keeps it.
  await page.clock.runFor(5 * 60_000);
  expect(await held()).toBe(1);
  const scroll = (where) => page.evaluate((where) => new Promise((resolve) => {
    const before = window.scrollY;
    window.addEventListener("scroll", () => resolve(), { once: true });
    if (where === "half") {
      const cross = document.querySelector(".hour-end-mark").getBoundingClientRect();
      window.scrollBy(0, cross.top - innerHeight + cross.height / 2);
    } else if (where === "end") {
      document.querySelector(".hour-end").scrollIntoView({ block: "center" });
    } else {
      window.scrollTo(0, 0);
    }
    if (window.scrollY === before) resolve();
  }), where);
  // The cross only partly in view starts nothing.
  await scroll("half");
  await page.clock.runFor(4 * 60_000);
  expect(await held()).toBe(1);
  // Wholly in view, the last screen keeps the light for three minutes, then lets it go.
  await scroll("end");
  await page.clock.runFor(150_000);
  expect(await held()).toBe(1);
  await page.clock.runFor(60_000);
  expect(await held()).toBe(0);
  // A return to the page takes it again and restarts the clock.
  await page.evaluate(() => document.dispatchEvent(new Event("visibilitychange")));
  await expect.poll(held).toBe(1);
  await page.clock.runFor(150_000);
  expect(await held()).toBe(1);
  await page.clock.runFor(60_000);
  expect(await held()).toBe(0);
  // So does the next scroll.
  await page.mouse.wheel(0, -200);
  await expect.poll(held).toBe(1);
  // Scrolling back up away from the closing cross cancels the 3-minute end timer
  // and reverts to the 10-minute idle timeout.
  await scroll("top");
  await page.clock.runFor(4 * 60_000);
  expect(await held()).toBe(1);
  // Ten minutes idle mid-hour releases the wake lock.
  await page.clock.runFor(7 * 60_000);
  expect(await held()).toBe(0);
});

test("a rejected wake lock does not re-request on every scroll", async ({ page }) => {
  await page.addInitScript(() => {
    window.__wakeRequests = 0;
    Object.defineProperty(navigator, "wakeLock", {
      configurable: true,
      value: {
        request: () => {
          window.__wakeRequests++;
          return Promise.reject(new DOMException("Not allowed", "NotAllowedError"));
        },
      },
    });
  });
  await openDatedPage(page, "/compline/2026-12-23");
  await expect.poll(() => page.evaluate(() => window.__wakeRequests)).toBe(1);
  for (let i = 0; i < 5; i++) {
    await page.evaluate((y) => window.scrollTo(0, y), (i + 1) * 120);
  }
  await page.mouse.click(20, 200);
  await page.waitForTimeout(100);
  expect(await page.evaluate(() => window.__wakeRequests)).toBe(1);
});

// Heading navigation reaches the prayers before and after the Office, whose
// labels are disclosures, without moving the hour's first line.
test("the session prayers stand in the hour's heading outline", async ({ page }) => {
  await openDatedPage(page, "/lauds/2026-12-22");
  const headings = await page.getByRole("heading", { level: 2 }).allTextContents();
  expect(headings[0]).toBe("Prayers Before the Office");
  expect(headings.at(-1)).toBe("Prayers After the Office");
  await expect(page.locator(".elements > .session-prayers").first()).toHaveCSS("margin-top", "0px");
});
