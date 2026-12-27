import { expect, test } from "../test.js";
import { testDate, openDatedPage, serverTodaySlug, choosePreference, scrollHourBy } from "../helpers.js";
import { SERVER_NOW } from "../now.js";

test("mobile navigation stays quiet until opened", { tag: "@webkit" }, async ({ page }) => {
  await openDatedPage(page, `/?date=${testDate}`);

  const menu = page.locator(".site-menu");
  await expect(menu).not.toHaveAttribute("open", "");

  // Home lists every hour on its prayer card; the menu does not repeat them.
  const primary = page.getByRole("navigation", { name: "Primary" });
  await page.getByText("Menu", { exact: true }).click();
  await expect(menu).toHaveAttribute("open", "");
  await expect(primary.getByRole("link", { name: "Ordo", exact: true })).toBeVisible();
  await expect(primary.locator('[data-nav="hour"]')).toHaveCount(0);
  // Preferences sit at the foot of the menu, not at the foot of the page.
  await expect(page.locator(".menu-prefs").getByRole("button", { name: "Apse", exact: true })).toBeVisible();
  await expect(page.locator(".site-settings")).toBeHidden();
  const [links, prefs] = await Promise.all([
    primary.boundingBox(),
    page.locator(".menu-prefs").boundingBox(),
  ]);
  expect(prefs.y).toBeGreaterThanOrEqual(links.y + links.height);

  // The menu is an overlay: a tap on the page or Escape puts it away, but a
  // preference tap inside it does not.
  await page.locator(".menu-prefs").getByRole("button", { name: "Nave", exact: true }).click();
  await expect(menu).toHaveAttribute("open", "");
  // The wall in the gutter at the screen's foot, beside the arch.
  await page.mouse.click(4, (await page.evaluate(() => innerHeight)) - 4);
  await expect(menu).not.toHaveAttribute("open", "");
  await page.getByText("Menu", { exact: true }).click();
  await page.keyboard.press("Escape");
  await expect(menu).not.toHaveAttribute("open", "");
  await expect(page.locator(".site-menu > summary")).toBeFocused();

  // The phone's home is the arch alone: the colophon is the wide home's.
  await expect(page.locator("footer")).toBeHidden();

  // Hour pages' menus carry no hours either: an hour moves on from its end,
  // and home lists them all. Ordo, Reminders and About share one row.
  await openDatedPage(page, `/lauds/${testDate}`);
  await page.getByText("Menu", { exact: true }).click();
  await expect(primary.getByRole("link", { name: "Ordo", exact: true })).toBeVisible();
  await expect(primary.locator("[data-hour]")).toHaveCount(0);
  // Reminders and About are set smaller, a pixel or two off Ordo's top; a new
  // row would begin a whole cell lower.
  const tops = await primary.locator("a").evaluateAll((links) => links.map((a) => a.getBoundingClientRect().top));
  expect(Math.max(...tops) - Math.min(...tops)).toBeLessThan(8);
});

test("psalm spacing groups each antiphon with its own psalm", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto(`/lauds/${testDate}`);
  // Lent III (#749): Psalm 67 stands alone. The announcement after it opens Psalm 51.
  await expect(page.locator(".elements > .psalm + .antiphon-announce")).toHaveText(/O be favourable and gracious\.$/);

  const spacing = await page.evaluate(() => {
    const kids = [...document.querySelector(".elements").children];
    const gap = (a, b) => b.getBoundingClientRect().top - a.getBoundingClientRect().bottom;
    const isPsalm = (el) => el.classList.contains("psalm") || el.classList.contains("canticle");
    const isAnt = (el) => el.classList.contains("antiphon");
    const withinGroup = [];
    const betweenGroups = [];
    for (let i = 0; i < kids.length - 1; i++) {
      const [a, b] = [kids[i], kids[i + 1]];
      if (isPsalm(a) && b.classList.contains("antiphon-announce")) betweenGroups.push(gap(a, b));
      else if ((isAnt(a) && isPsalm(b)) || (isPsalm(a) && isAnt(b))) withinGroup.push(gap(a, b));
      if (isAnt(a) && isAnt(b)) betweenGroups.push(gap(a, b));
    }
    // The doxology is not the last verse and must not sit at verse spacing.
    const psalm = document.querySelector(".psalm");
    const verses = [...psalm.querySelectorAll(".verse.numbered")];
    const gloria = psalm.querySelector(".gloria-patri");
    return {
      within: Math.max(...withinGroup),
      between: Math.min(...betweenGroups),
      verseGap: gap(verses[0], verses[1]),
      gloriaGap: gap(verses[verses.length - 1], gloria),
    };
  });

  // An antiphon belongs to its psalm: the join inside a group must be clearly
  // tighter than the space between one psalm's closing antiphon and the next
  // psalm's opening one, or two ANT. lines in a row read as a stutter.
  expect(spacing.between).toBeGreaterThan(spacing.within * 2);
  expect(spacing.gloriaGap).toBeGreaterThan(spacing.verseGap * 1.5);
});

// The hour's vertical rhythm (render_blocks::Space, which the apps share): each
// space a step of the prayer's body line. Sext's run from the Alleluia through
// the hymn into the first psalm is the page that showed the steps uneven.
test("the hour's spaces are the rhythm's steps of the body line", async ({ page }) => {
  for (const width of [390, 800, 1280]) {
    await page.setViewportSize({ width, height: 900 });
    await page.goto("/sext/2026-10-29");
    const steps = await page.evaluate(() => {
      const line = parseFloat(getComputedStyle(document.querySelector(".elements")).getPropertyValue("--line"));
      const gap = (a, b) => (b.getBoundingClientRect().top - a.getBoundingClientRect().bottom) / line;
      const q = (s) => document.querySelector(s);
      const stanzas = [...document.querySelectorAll(".hymn .hymn-stanza")];
      const hymn = q(".hymn");
      const antiphon = hymn.nextElementSibling;
      const psalm = antiphon.nextElementSibling;
      return {
        line,
        prayer: parseFloat(getComputedStyle(q(".elements")).fontSize),
        section: gap(hymn.previousElementSibling, hymn.querySelector(".section-heading")),
        title: gap(hymn.querySelector(".section-heading"), q(".hymn-title")),
        hymn: gap(q(".hymn-title"), stanzas[0]),
        stanza: gap(stanzas[0], stanzas[1]),
        group: gap(stanzas[stanzas.length - 1], antiphon),
        antiphon: gap(antiphon, psalm.querySelector(".item-label")),
        label: gap(psalm.querySelector(".item-label"), psalm.querySelector(".verse")),
        verse: gap(...psalm.querySelectorAll(".verse")),
        gloria: gap([...psalm.querySelectorAll(".verse")].pop(), psalm.querySelector(".gloria-patri")),
      };
    });
    // The line is the prayer's body line, so the steps follow the text's size.
    expect(steps.line).toBeCloseTo(steps.prayer * 1.6, 1);
    const expected = { section: 1, title: 0.15, hymn: 0.3, stanza: 0.45, group: 0.75, antiphon: 0.3, label: 0.3, verse: 0.15, gloria: 0.45 };
    for (const [name, step] of Object.entries(expected)) {
      expect(steps[name], `${name} at ${width}px`).toBeCloseTo(step, 1);
    }
  }
});

test("the rhythm reaches into a prayer form's part and the Martyrology", async ({ page }) => {
  await page.addInitScript(() => {
    localStorage.setItem("office-prayer-form", "priest");
    localStorage.setItem("office-martyrology", "on");
  });
  await page.setViewportSize({ width: 390, height: 900 });
  await page.goto("/prime/2026-10-29");
  const steps = await page.evaluate(() => {
    const line = parseFloat(getComputedStyle(document.querySelector(".elements")).getPropertyValue("--line"));
    const shown = (e) => e.getClientRects().length > 0;
    const leaves = [...document.querySelectorAll(".elements p, .elements h2")].filter(shown);
    const at = (text) => leaves.findIndex((e) => e.textContent.includes(text));
    const above = (i) => (leaves[i].getBoundingClientRect().top - leaves[i - 1].getBoundingClientRect().bottom) / line;
    const heading = at("Martyrology for tomorrow");
    return {
      confession: above(at("Then the Confession is repeated")),
      absolution: above(at("After Confession has been made")),
      martyrology: above(heading),
      entry: above(heading + 1),
      thanks: above(leaves.findIndex((e, i) => i > heading && e.textContent.includes("Thanks be to God"))),
      // A section's label stands as a part's heading, as the apps' toggle row does.
      label: (() => {
        const after = [...document.querySelectorAll(".session-prayers")].pop();
        const box = after.querySelector("summary").getBoundingClientRect();
        // Past the section's heading for screen readers, which takes no room.
        let previous = after.previousElementSibling;
        if (previous.matches(".sr-only")) previous = previous.previousElementSibling;
        const before = previous.getBoundingClientRect();
        return (box.top - before.bottom) / line;
      })(),
      under: (() => {
        const after = [...document.querySelectorAll(".session-prayers")].pop();
        const box = after.querySelector("summary").getBoundingClientRect();
        return (after.querySelector(".session-prayers-content p").getBoundingClientRect().top - box.bottom) / line;
      })(),
    };
  });
  // Each matches render_blocks::space_before for the same blocks.
  const expected = { confession: 0.45, absolution: 0.45, martyrology: 1, entry: 0.3, thanks: 0.45, label: 1, under: 0.3 };
  for (const [name, step] of Object.entries(expected)) {
    expect(steps[name], name).toBeCloseTo(step, 1);
  }
});

test("hour progress completes with the prayer, before the administrative epilogue", async ({
  page,
}) => {
  await openDatedPage(page, `/lauds/${testDate}`);

  const progress = page.getByRole("progressbar", { name: "Progress through the prayer text" });
  await expect(progress).toHaveAttribute("aria-valuenow", "0");

  const boundary = await page.evaluate(() => {
    const prayer = document.querySelector(".elements");
    const prayerStart = prayer.getBoundingClientRect().top + window.scrollY;
    const prayerEnd = prayer.getBoundingClientRect().bottom + window.scrollY;
    return {
      prayerStart,
      completionScroll: Math.max(prayerStart, prayerEnd - window.innerHeight),
      documentEnd: document.documentElement.scrollHeight - window.innerHeight,
    };
  });
  expect(boundary.prayerStart).toBeGreaterThan(0);
  expect(boundary.completionScroll).toBeLessThan(boundary.documentEnd);

  // Reading progress does not accrue while moving through the page header.
  await page.evaluate((scrollTop) => window.scrollTo(0, scrollTop), boundary.prayerStart - 1);
  await expect.poll(async () => Number(await progress.getAttribute("aria-valuenow"))).toBe(0);

  const withinPrayer = boundary.prayerStart + (boundary.completionScroll - boundary.prayerStart) / 4;
  await page.evaluate((scrollTop) => window.scrollTo(0, scrollTop), withinPrayer);
  await expect.poll(async () => Number(await progress.getAttribute("aria-valuenow"))).toBeGreaterThan(
    0,
  );

  await page.evaluate((scrollTop) => window.scrollTo(0, scrollTop), boundary.completionScroll);
  await expect.poll(async () => Number(await progress.getAttribute("aria-valuenow"))).toBeGreaterThanOrEqual(
    99,
  );
});

test("home frontispiece keeps source, focus, and visual order aligned", async ({ page }) => {
  await openDatedPage(page, `/?date=${testDate}`);

  await expect(page.getByRole("heading", { name: "Morning", exact: true })).toBeVisible();
  await expect(page.getByRole("heading", { name: "Day", exact: true })).toBeVisible();
  await expect(page.getByRole("heading", { name: "Evening", exact: true })).toBeVisible();

  const order = await page.evaluate(() => {
    const day = document.querySelector(".home-summary");
    const prayer = document.querySelector(".home-prayer-card");
    const dateControl = document.querySelector(".home-day-meta");
    const top = (selector) => document.querySelector(selector).getBoundingClientRect().top;
    return {
      source:
        Boolean(day.compareDocumentPosition(prayer) & Node.DOCUMENT_POSITION_FOLLOWING) &&
        Boolean(prayer.compareDocumentPosition(dateControl) & Node.DOCUMENT_POSITION_FOLLOWING),
      positions: {
        day: top(".home-day-head"),
        prayer: top(".home-prayer-card"),
        dateControl: top(".home-day-meta"),
      },
      focusables: Array.from(
        document.querySelectorAll(
          ".home-hero a[href], .home-hero summary, .home-hero input, .home-hero button",
        ),
      )
        // The calendar stands inert in the hours' place until Change date turns to it.
        .filter((element) => !element.closest("[inert]"))
        // date + the feast's page + go-to-today (historical days) + pray + 7 hours + the first
        // week's introduction + change-date.
        .slice(0, 13)
        .map((element) => {
          if (element.matches(".home-date-link")) return "date";
          if (element.matches(".feast-link")) return "feast";
          // Recovery chrome when the landing day is not local today — intentional
          // after the stale-day fix; sits in the day identity, before Pray now.
          if (element.matches(".not-today-link")) return "go-to-today";
          if (element.matches(".pray-now")) return "pray";
          if (element.matches(".home-hour-link")) return element.getAttribute("data-hour");
          if (element.matches(".home-introduction")) return "introduction";
          if (element.matches("summary")) return "change-date";
          return "unexpected";
        }),
    };
  });
  expect(order.source).toBe(true);
  expect(order.positions.day).toBeLessThan(order.positions.prayer);
  expect(order.positions.prayer).toBeLessThan(order.positions.dateControl);
  // testDate is fixed in the past relative to "today", so Go to today is present.
  expect(order.focusables).toEqual([
    "date",
    "feast",
    "go-to-today",
    "pray",
    "lauds",
    "prime",
    "terce",
    "sext",
    "none",
    "vespers",
    "compline",
    "introduction",
    "change-date",
  ]);
});

test("home hour directory fits thumb targets across phone widths and text sizes", async ({ page }) => {
  await page.addInitScript(() => localStorage.removeItem("office-text-size"));

  for (const width of [320, 390, 540]) {
    await page.setViewportSize({ width, height: 844 });
    await openDatedPage(page, `/?date=${testDate}`);

    for (const size of ["default", "large", "small"]) {
      if (size !== "default") {
        await choosePreference(page, size === "large" ? "Larger text" : "Smaller text");
      }

      const geometry = await page.evaluate(() => ({
        overflows: document.documentElement.scrollWidth > window.innerWidth + 1,
        // Matins, not yet published, is a line of words and no target: on a
        // crowded day (a browsed date's notice with a commemoration or a fast) it
        // closes to one line.
        targetHeights: Array.from(document.querySelectorAll("a.home-hour-link")).map(
          (link) => link.getBoundingClientRect().height,
        ),
        directoryFrame: (() => {
          const style = getComputedStyle(document.querySelector(".home-hour-links"));
          return {
            left: [style.borderLeftWidth, style.borderLeftStyle],
            right: [style.borderRightWidth, style.borderRightStyle],
          };
        })(),
        labelAlignment: getComputedStyle(
          document.querySelector(".home-hour-group-label"),
        ).justifyContent,
      }));
      expect(geometry.overflows, `${width}px/${size} should not overflow`).toBe(false);
      expect(Math.min(...geometry.targetHeights), `${width}px/${size} hour targets`).toBeGreaterThanOrEqual(
        44,
      );
      expect(geometry.directoryFrame, `${width}px/${size} directory frame`).toEqual({
        left: ["1px", "solid"],
        right: ["1px", "solid"],
      });
      expect(geometry.labelAlignment, `${width}px/${size} label alignment`).toBe("center");

      if (size === "large") {
        await choosePreference(page, "Default text size");
      }
    }
  }
});

test("current hour and frontispiece invitation update in Nave and Apse", async ({ page }) => {
  await page.clock.setFixedTime(new Date("2026-03-15T10:00:00-04:00"));
  await openDatedPage(page, `/?date=${testDate}`);

  const invitation = page.locator(".pray-now");
  const current = page.locator('.home-hour-link[aria-current="time"]');
  await expect(invitation.locator(".pray-now-label")).toHaveText("Pray Terce");
  await expect(invitation).toHaveAttribute("href", `/terce/${testDate}`);
  await expect(current).toHaveAttribute("data-hour", "terce");
  // "Now" is announced, not drawn: the tinted cell and the invitation above
  // carry it visually, so the word is sr-only rather than a chip beside the
  // hour name. Assert it is in the accessibility tree and out of the picture.
  await expect(current.getByText("Now", { exact: true })).toBeAttached();
  // Clipped to nothing, not scrolled away: WebKit's IntersectionObserver
  // ignores the target's own clip, so measure the box rather than the viewport.
  const nowBox = await current.getByText("Now", { exact: true }).boundingBox();
  expect(nowBox.width * nowBox.height).toBeLessThanOrEqual(1);
  expect(await current.getByText("Now", { exact: true }).evaluate(el => getComputedStyle(el).clip)).toMatch(/rect\(0(px)?,? 0(px)?,? 0(px)?,? 0(px)?\)/);
  await expect(current.locator("xpath=ancestor::section[1]")).toContainText("Day");

  const naveState = await invitation.evaluate((element) => ({
    background: getComputedStyle(element).backgroundColor,
    borderStyle: getComputedStyle(element).borderTopStyle,
  }));
  expect(naveState.background).toBe("rgba(0, 0, 0, 0)");
  expect(naveState.borderStyle).toBe("solid");

  await choosePreference(page, "Apse");
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  const apseState = await invitation.evaluate((element) => ({
    background: getComputedStyle(element).backgroundColor,
    borderStyle: getComputedStyle(element).borderTopStyle,
  }));
  expect(apseState.background).toBe("rgba(0, 0, 0, 0)");
  expect(apseState.borderStyle).toBe("solid");
});

test("the early-morning invitation opens the previous day's Compline", async ({ page }) => {
  await page.clock.setFixedTime(new Date("2026-03-15T01:00:00-04:00"));
  await openDatedPage(page, `/?date=${testDate}`);

  await expect(page.locator(".pray-now-label")).toHaveText("Pray Compline");
  await expect(page.locator(".pray-now")).toHaveAttribute("href", "/compline/2026-03-14");
  await expect(page.locator(".pray-now-gloss")).toHaveText("Prayer before sleep");
  await expect(page.locator('.home-hour-link[aria-current="time"]')).toHaveCount(0);
});

test("the foreground home invitation advances at the next office boundary", async ({ page }) => {
  await page.clock.install({ time: new Date("2026-03-15T10:59:00-04:00") });
  await openDatedPage(page, `/?date=${testDate}`);

  await expect(page.locator(".pray-now-label")).toHaveText("Pray Terce");
  await expect(page.locator('.home-hour-link[aria-current="time"]')).toHaveAttribute(
    "data-hour",
    "terce",
  );

  // The invitation says what the hour is under its words, and the line moves
  // with it; the hours' table glosses none on a phone, so it keeps one shape.
  const note = page.locator(".pray-now-gloss");
  await expect(note).toBeVisible();
  await expect(note).toHaveText("Mid-morning prayer");
  await expect(page.locator(".home-hour-link-note:visible")).toHaveCount(0);

  await page.clock.fastForward("02:00");

  await expect(page.locator(".pray-now-label")).toHaveText("Pray Sext");
  await expect(note).toHaveText("Midday prayer");
  await expect(page.locator('.home-hour-link[aria-current="time"]')).toHaveAttribute(
    "data-hour",
    "sext",
  );
});

// A phone's table of hours once took the current hour's gloss under its name,
// so its rows grew and its names moved as the hours turned ("Mid-morning
// prayer" took two lines in the day's band). The gloss is the invitation's
// now, and the table stands the same at every hour.
test("the phone's table of hours keeps one shape whichever hour is now", async ({ page }) => {
  const shape = () =>
    page.evaluate(() => {
      const table = document.querySelector(".home-hour-links").getBoundingClientRect();
      return {
        table: Math.round(table.height),
        names: Array.from(document.querySelectorAll(".home-hour-link-name")).map((n) => Math.round(n.getBoundingClientRect().top - table.top)),
      };
    });
  const shapes = [];
  for (const [time, gloss] of [["10:00", "Mid-morning prayer"], ["18:00", "Evening prayer"], ["06:00", "Morning praise"], ["01:00", "Prayer before sleep"]]) {
    await page.clock.setFixedTime(new Date(`2026-03-15T${time}:00-04:00`));
    await openDatedPage(page, `/?date=${testDate}`);
    await expect(page.locator(".pray-now-gloss")).toHaveText(gloss);
    await expect(page.locator(".home-hour-link-note:visible")).toHaveCount(0);
    shapes.push(await shape());
  }
  // (At one, yesterday's Compline is invited and no hour of the table is now.)
  shapes.slice(1).forEach((shape) => expect(shape).toEqual(shapes[0]));
  // Another day's "Open Lauds" says nothing more.
  await openDatedPage(page, "/?date=2026-03-16");
  await expect(page.locator(".pray-now-gloss")).toBeHidden();
});

// On an evening that already keeps the morrow, the invitation to Vespers says
// so (presentation::Invitation::on_eve, #951), by the reader's clock: the
// afternoon's None and the evening's Compline keep their own glosses, and the
// table's Vespers keeps "Evening prayer".
test("the invitation names First Vespers on the eve of a feast", async ({ page }) => {
  await page.clock.setFixedTime(new Date("2026-12-24T18:00:00-05:00"));
  await openDatedPage(page, "/?date=2026-12-24");
  await expect(page.locator(".pray-now-gloss")).toHaveText("First Vespers of the Nativity of Our Lord");
  await expect(page.locator('.home-hour-link[data-hour="vespers"] .home-hour-link-note')).toHaveText("Evening prayer");
  await page.clock.setFixedTime(new Date("2026-12-24T21:00:00-05:00"));
  await openDatedPage(page, "/?date=2026-12-24");
  await expect(page.locator(".pray-now-gloss")).toHaveText("Prayer before sleep");
  await page.clock.setFixedTime(new Date("2026-12-23T18:00:00-05:00"));
  await openDatedPage(page, "/?date=2026-12-23");
  await expect(page.locator(".pray-now-gloss")).toHaveText("Evening prayer");  const tablet = () => page.evaluate(() => Math.round(document.querySelector(".pray-now").getBoundingClientRect().height));
  const plain = await tablet();
  // The longest name keeps the gloss to one line, so the tablet keeps its height.
  await page.clock.setFixedTime(new Date("2026-11-17T18:00:00-05:00"));
  await openDatedPage(page, "/?date=2026-11-17");
  await expect(page.locator(".pray-now-gloss")).toHaveText("First Vespers of the Dedication of the Basilica of the Holy Apostles Peter & Paul");
  expect(await tablet()).toBe(plain);
});

// While an hour is now its period's sign is lit and the others stand back
// (Night's too, after the evening, while Matins is not yet prayed here); with
// no hour now all four rest alike (the apps' periodSignAlpha).
test("home lights the sign of the period whose hour is now", async ({ page }) => {
  const signs = () => page.locator(".home-period-ornament").evaluateAll((els) => els.map((el) => getComputedStyle(el).opacity));
  await page.clock.setFixedTime(new Date("2026-03-15T18:00:00-04:00"));
  await openDatedPage(page, `/?date=${testDate}`);
  await expect.poll(signs).toEqual(["0.64", "0.64", "1", "0.64"]);
  await openDatedPage(page, "/?date=2026-03-16");
  await expect.poll(signs).toEqual(["0.9", "0.9", "0.9", "0.9"]);
});

// The wide niche glosses every hour in its table and leaves the invitation
// bare, except on an eve, whose table still says "Evening prayer": there the
// invitation carries "First Vespers of …" too, on one line (#959).
test("the wide niche names First Vespers under the invitation on an eve only", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.clock.setFixedTime(new Date("2026-12-24T18:00:00-05:00"));
  await openDatedPage(page, "/?date=2026-12-24");
  const gloss = page.locator(".pray-now-gloss");
  await expect(gloss).toBeVisible();
  await expect(gloss).toHaveText("First Vespers of the Nativity of Our Lord");
  expect(await gloss.evaluate((el) => el.getClientRects().length)).toBe(1);
  // Compline that evening, and the evening before, keep the bare invitation.
  await page.clock.setFixedTime(new Date("2026-12-24T21:00:00-05:00"));
  await openDatedPage(page, "/?date=2026-12-24");
  await expect(gloss).toBeHidden();
  await page.clock.setFixedTime(new Date("2026-12-23T18:00:00-05:00"));
  await openDatedPage(page, "/?date=2026-12-23");
  await expect(gloss).toBeHidden();
});

// The invitation to the hour now, once that hour is prayed, takes the
// directory's small gilt cross at its words' shoulder (#954): its link still
// opens the hour, and the tablet keeps its height. Compline after midnight
// asks the marks of the day it belongs to.
test("the invitation to an hour already prayed takes the gilt cross and keeps its height", async ({ page }) => {
  const tablet = () => page.evaluate(() => Math.round(document.querySelector(".pray-now").getBoundingClientRect().height));
  await page.clock.setFixedTime(new Date("2026-03-15T18:00:00-04:00"));
  await openDatedPage(page, `/?date=${testDate}`);
  const prayNow = page.locator(".pray-now");
  await expect(prayNow).not.toHaveClass(/is-prayed/);
  const plain = await tablet();
  await page.evaluate(() => {
    localStorage.setItem("office-prayed", JSON.stringify({ "2026-03-15": ["vespers"], "2026-03-14": ["compline"] }));
  });
  await page.reload();
  await expect(prayNow).toHaveClass(/is-prayed/);
  await expect(prayNow.locator(".pray-now-prayed .sr-only")).toHaveText("Prayed");
  await expect(prayNow).toHaveAttribute("href", "/vespers/2026-03-15");
  await expect(prayNow.locator(".pray-now-label")).toContainText("Pray Vespers");
  expect(await tablet()).toBe(plain);
  // At one in the morning, yesterday's Compline is invited, and it was prayed.
  await page.clock.setFixedTime(new Date("2026-03-15T01:00:00-04:00"));
  await page.reload();
  await expect(prayNow).toHaveAttribute("href", "/compline/2026-03-14");
  await expect(prayNow).toHaveClass(/is-prayed/);
  // Mid-morning's Terce was not.
  await page.clock.setFixedTime(new Date("2026-03-15T10:00:00-04:00"));
  await page.reload();
  await expect(prayNow).not.toHaveClass(/is-prayed/);
  await expect(prayNow.locator(".pray-now-prayed")).toHaveCount(0);
});

// The light moves with the hours (app.js HOUR_LIGHT, render_blocks::hour_light).
// Its animations are held almost still as they are made, so a test sets the
// pass's clock itself rather than racing it. The page's clock is paused two
// seconds short of the turn, not left running from there: a slow load on a
// busy runner would otherwise reach the turn before the test looks.
async function holdTheLight(page) {
  await page.addInitScript(() => {
    const animate = Element.prototype.animate;
    window.lightAnimations = [];
    Element.prototype.animate = function (...args) {
      const animation = animate.apply(this, args);
      animation.playbackRate = 1e-6;
      window.lightAnimations.push(animation);
      return animation;
    };
  });
}
async function lightAt(page, ms) {
  await page.evaluate((t) => {
    window.lightAnimations.forEach((a) => {
      if (a.playState !== "idle") a.currentTime = t;
    });
  }, ms);
  // The seat and the end are promises the animations settle.
  await page.evaluate(() => new Promise((done) => setTimeout(done, 0)));
}
const homeAtRest = (page) =>
  page.evaluate(() => ({
    passing: document.querySelectorAll(".is-passing").length,
    // The pass's own, not a control's CSS transitions.
    animations: window.lightAnimations.filter((a) => a.playState !== "idle").length,
    words: document.querySelectorAll(".pray-now .pray-now-words").length,
    current: Array.from(document.querySelectorAll(".home-hour-link.is-current")).map((l) => l.dataset.hour),
  }));

test("the light moves from Sext to None on an open home, and settles as a fresh page", { tag: "@webkit" }, async ({ page }) => {
  await holdTheLight(page);
  await page.clock.pauseAt(new Date("2026-03-15T12:59:58-04:00"));
  await openDatedPage(page, `/?date=${testDate}`);
  const invitation = page.locator(".pray-now");
  await expect(invitation.locator(".pray-now-label")).toHaveText("Pray Sext");
  // Arrival never moves the light.
  expect(await page.evaluate(() => window.lightAnimations.length)).toBe(0);

  await page.clock.runFor(3000);
  await page.clock.resume();
  // The hour has turned for a screen reader at once …
  await expect(page.locator('.home-hour-link[aria-current="time"]')).toHaveAttribute("data-hour", "none");
  await expect(invitation).toHaveAttribute("href", /\/none\//);
  // … while the eye sees the light leave Sext: both hours hold a pool.
  await lightAt(page, 300);
  await expect(page.locator(".home-hour-link.is-passing")).toHaveCount(2);
  await expect(invitation.locator(".pray-now-label")).toHaveText("Pray Sext");
  await expect(page.locator(".pray-now-gloss")).toHaveText("Midday prayer");
  expect((await homeAtRest(page)).current).toEqual(["sext"]);
  // Past the seat, the new hour's look and words, the gloss with them.
  await lightAt(page, 700);
  await expect(invitation.locator(".pray-now-label")).toHaveText("Pray None");
  await expect(page.locator(".pray-now-gloss")).toHaveText("Afternoon prayer");
  expect((await homeAtRest(page)).current).toEqual(["none"]);
  // At the end nothing of the pass is left.
  await lightAt(page, 1400);
  expect(await homeAtRest(page)).toEqual({ passing: 0, animations: 0, words: 0, current: ["none"] });
  await expect(page.locator(".pray-now-gloss")).toHaveText("Afternoon prayer");
});

test("a Compline prayed ahead waits for the invitation to change before marking it and darkening Apse", { tag: "@webkit" }, async ({ page }) => {
  await holdTheLight(page);
  await page.clock.pauseAt(new Date("2026-10-07T19:59:58-04:00"));
  await page.addInitScript(() => localStorage.setItem("office-prayed", JSON.stringify({ "2026-10-07": ["compline"] })));
  await openDatedPage(page, "/?date=2026-10-07", "dark");
  const invitation = page.locator(".pray-now");
  const label = invitation.locator(".pray-now-label");
  await expect(page.locator('.home-hour-link[data-hour="compline"]')).toHaveClass(/is-prayed/);
  await expect(label).toHaveText("Pray Vespers");
  await expect(page.locator("html")).not.toHaveAttribute("data-after-compline", "");

  await page.clock.runFor(3000);
  await page.clock.resume();
  await lightAt(page, 300);
  await expect(invitation).toHaveAttribute("href", "/compline/2026-10-07");
  // Another tab's storage update must also respect the words still on screen.
  await page.evaluate(() => window.dispatchEvent(new StorageEvent("storage", { key: "office-prayed" })));
  await expect(label).toHaveText("Pray Vespers");
  await expect(invitation).not.toHaveClass(/is-prayed/);
  await expect(page.locator("html")).not.toHaveAttribute("data-after-compline", "");

  await lightAt(page, 700);
  await expect(label).toContainText("Pray Compline");
  await expect(label.locator(".pray-now-prayed .sr-only")).toHaveText("Prayed");
  await expect(page.locator("html")).toHaveAttribute("data-after-compline", "");
});

// A wide screen shows the invitation's gloss only on an eve (#959): as the
// light brings First Vespers in, the gloss comes with the words, dipped from
// the start of the pass, not set at full ink at the seat.
test("on a wide eve the First Vespers gloss comes in with the invitation's words", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await holdTheLight(page);
  await page.clock.pauseAt(new Date("2026-12-24T16:59:58-05:00"));
  await openDatedPage(page, "/?date=2026-12-24");
  const gloss = page.locator(".pray-now-gloss");
  await expect(gloss).toBeHidden();
  await page.clock.runFor(3000);
  await page.clock.resume();
  await lightAt(page, 700);
  await expect(page.locator(".pray-now-label")).toHaveText("Pray Vespers");
  await expect(gloss).toBeVisible();
  await expect(gloss).toHaveText(/^First Vespers of /);
  const [glossInk, wordsInk] = await page.evaluate(() => [".pray-now-gloss", ".pray-now-words"].map((s) => Number(getComputedStyle(document.querySelector(s)).opacity)));
  expect(glossInk).toBeLessThan(1);
  expect(glossInk).toBeCloseTo(wordsInk, 2);
  await lightAt(page, 1400);
  expect(await homeAtRest(page)).toEqual({ passing: 0, animations: 0, words: 0, current: ["vespers"] });
});

test("a second turn of the hour during a pass settles the first", async ({ page }) => {
  await holdTheLight(page);
  await page.clock.pauseAt(new Date("2026-03-15T12:59:58-04:00"));
  await openDatedPage(page, `/?date=${testDate}`);
  await page.clock.runFor(3000);
  await page.clock.resume();
  await lightAt(page, 300);
  // Another turn arrives (a clock set forward) while the first is under way.
  await page.clock.setSystemTime(new Date("2026-03-15T17:00:01-04:00"));
  await page.evaluate(() => window.dispatchEvent(new Event("focus")));
  // The first pass ends where it was going (None), and the next leaves from there.
  const passing = await page.evaluate(() => Array.from(document.querySelectorAll(".is-passing")).map((l) => l.dataset.hour));
  expect(passing).toEqual(["none", "vespers"]);
  await expect(page.locator(".pray-now-label")).toHaveText("Pray None");
  await lightAt(page, 1400);
  expect(await homeAtRest(page)).toEqual({ passing: 0, animations: 0, words: 0, current: ["vespers"] });
  await expect(page.locator(".pray-now-label")).toHaveText("Pray Vespers");
});

test.describe("under reduced motion", () => {
  test.use({ reducedMotion: "reduce" });
  test("the light does not move: the new hour comes at once", async ({ page }) => {
    await holdTheLight(page);
    await page.clock.pauseAt(new Date("2026-03-15T12:59:58-04:00"));
    await openDatedPage(page, `/?date=${testDate}`);
    await page.clock.runFor(3000);
    await page.clock.resume();
    await expect(page.locator(".pray-now-label")).toHaveText("Pray None");
    expect(await page.evaluate(() => window.lightAnimations.length)).toBe(0);
    expect(await homeAtRest(page)).toEqual({ passing: 0, animations: 0, words: 0, current: ["none"] });
  });
});

test("a page hidden at the turn of the hour is corrected on its return, without moving the light", async ({ page }) => {
  await holdTheLight(page);
  await page.addInitScript(() => {
    window.pageHidden = false;
    Object.defineProperty(document, "hidden", { get: () => window.pageHidden });
    Object.defineProperty(document, "visibilityState", { get: () => (window.pageHidden ? "hidden" : "visible") });
  });
  await page.clock.pauseAt(new Date("2026-03-15T12:59:58-04:00"));
  await openDatedPage(page, `/?date=${testDate}`);
  await page.evaluate(() => { window.pageHidden = true; });
  await page.clock.runFor(3000);
  await page.clock.resume();
  await page.evaluate(() => {
    window.pageHidden = false;
    document.dispatchEvent(new Event("visibilitychange"));
  });
  await expect(page.locator(".pray-now-label")).toHaveText("Pray None");
  expect(await page.evaluate(() => window.lightAnimations.length)).toBe(0);
  expect(await homeAtRest(page)).toEqual({ passing: 0, animations: 0, words: 0, current: ["none"] });
});

test("a turn found late, after a sleeping timer, corrects home without moving the light", async ({ page }) => {
  await holdTheLight(page);
  await page.clock.install({ time: new Date("2026-03-15T12:00:00-04:00") });
  await openDatedPage(page, `/?date=${testDate}`);
  await page.clock.setSystemTime(new Date("2026-03-15T18:00:00-04:00"));
  await page.clock.runFor("01:01");
  await expect(page.locator(".pray-now-label")).toHaveText("Pray Vespers");
  expect(await page.evaluate(() => window.lightAnimations.length)).toBe(0);
});

test("the light leaves Compline at midnight", async ({ page }) => {
  await holdTheLight(page);
  await page.clock.pauseAt(new Date("2026-07-29T23:59:58-04:00"));
  await openDatedPage(page, "/?date=2026-07-29");
  await page.clock.runFor(3000);
  await page.clock.resume();
  // Only the one pool dies; the invitation's words stay.
  await lightAt(page, 700);
  await expect(page.locator(".home-hour-link.is-passing")).toHaveCount(1);
  expect(await page.evaluate(() => document.querySelectorAll(".pray-now-words").length)).toBe(0);
  await lightAt(page, 1400);
  expect(await homeAtRest(page)).toEqual({ passing: 0, animations: 0, words: 0, current: [] });
});

test("the light gathers on Lauds at two", async ({ page }) => {
  await holdTheLight(page);
  await page.clock.pauseAt(new Date("2026-07-30T01:59:58-04:00"));
  await openDatedPage(page, "/?date=2026-07-30");
  await page.clock.runFor(3000);
  await page.clock.resume();
  await lightAt(page, 300);
  await expect(page.locator(".home-hour-link.is-passing")).toHaveCount(1);
  await expect(page.locator(".pray-now-label")).toHaveText("Pray Compline");
  await lightAt(page, 1400);
  await expect(page.locator(".pray-now-label")).toHaveText("Pray Lauds");
  expect(await homeAtRest(page)).toEqual({ passing: 0, animations: 0, words: 0, current: ["lauds"] });
});

test("Compline hands on to tomorrow's Lauds", async ({ page }) => {
  await page.goto("/compline/2026-10-07");
  const next = page.locator(".next-hour");
  await expect(next).toHaveAttribute("href", "/lauds/2026-10-08");
  await expect(next.locator(".continuation-label")).toHaveText("Tomorrow");
});

// The end of the hour's text reaches the screen.
async function atHourEnd(page) {
  return page.evaluate(() => document.querySelector(".hour-end-mark").getBoundingClientRect().top < innerHeight);
}

test("scrolling through an hour in seconds does not mark it prayed", async ({ page }) => {
  await page.clock.pauseAt(new Date("2026-10-07T21:00:00"));
  await page.goto("/compline/2026-10-07");
  for (let i = 0; i < 3 && !(await atHourEnd(page)); i++) {
    await scrollHourBy(page, 3000);
    await page.clock.runFor(1000);
  }
  await page.evaluate(() => scrollTo(0, document.body.scrollHeight));
  // Waiting at the end reads only the end.
  await page.clock.runFor(120_000);
  await page.goto("/?date=2026-10-07");
  await expect(page.locator(".home-hour-link.is-prayed")).toHaveCount(0);
});

test("an hour read through at a praying pace is marked prayed on home", async ({ page }) => {
  await page.clock.pauseAt(new Date("2026-10-07T21:00:00"));
  await page.goto("/compline/2026-10-07");
  for (let i = 0; i < 60 && !(await atHourEnd(page)); i++) {
    await page.clock.runFor(20_000);
    await scrollHourBy(page, 400);
  }
  await page.clock.runFor(2000);
  await page.goto("/?date=2026-10-07");
  const compline = page.locator('.home-hour-link[data-hour="compline"]');
  await expect(compline).toHaveClass(/is-prayed/);
  await expect(compline.locator(".home-hour-prayed .sr-only")).toHaveText("Prayed");
  await expect(page.locator(".home-hour-link.is-prayed")).toHaveCount(1);
  // Another day's home is not marked.
  await page.goto("/?date=2026-10-06");
  await expect(page.locator(".home-hour-link.is-prayed")).toHaveCount(0);
});

// A swipe that carries the page past the place being prayed, scrolled back a
// moment later, still lets the words passed over be read (presentation::Reading).
test("an hour prayed through with swipes that overshoot is still marked prayed", async ({ page }) => {
  await page.clock.pauseAt(new Date("2026-10-07T21:00:00"));
  await page.goto("/compline/2026-10-07");
  for (let i = 0; i < 60 && !(await atHourEnd(page)); i++) {
    await page.clock.runFor(20_000);
    await scrollHourBy(page, 1200);
    await page.clock.runFor(2000);
    if (await atHourEnd(page)) break;
    await scrollHourBy(page, -800);
  }
  await page.clock.runFor(30_000);
  await page.goto("/?date=2026-10-07");
  await expect(page.locator('.home-hour-link[data-hour="compline"]')).toHaveClass(/is-prayed/);
});

// The cross under the last Amen takes its gold (presentation::EndLeaf). The
// hour is read through at a praying pace until the cross's top first peeps in,
// and the watch marks the hour with only its top 8px showing; the gold waits
// until the cross stands whole. The clock is paused between steps and no step
// shows more than those 8px, so the mark and the whole cross never meet before
// the test stands there.
async function prayToTheCross(page, day, hour) {
  for (let i = 0; i < 80; i++) {
    await page.clock.runFor(20_000);
    const dy = await page.evaluate(() => {
      const r = document.querySelector(".hour-end-mark").getBoundingClientRect();
      return Math.min(400, r.top - (innerHeight - 8));
    });
    if (dy <= 0) break;
    await scrollHourBy(page, dy);
  }
  const marked = () => page.evaluate(([d, h]) => (JSON.parse(localStorage.getItem("office-prayed") || "{}")[d] || []).includes(h), [day, hour]);
  for (let i = 0; i < 30 && !(await marked()); i++) await page.clock.runFor(5000);
  expect(await marked()).toBe(true);
}

// Stands the whole cross on the screen, 20px above its foot.
async function standAtTheCross(page) {
  await page.evaluate(() => {
    const r = document.querySelector(".hour-end-mark").getBoundingClientRect();
    scrollBy({ top: r.bottom - innerHeight + 20, behavior: "instant" });
  });
}

// The leaf's opacity, and the transitions running on it.
async function endLeaf(page) {
  return page.evaluate(() => {
    const end = document.querySelector(".hour-end-mark");
    const style = getComputedStyle(end, "::after");
    return {
      content: style.content,
      opacity: style.opacity,
      fades: document.getAnimations()
        .filter((a) => a.effect && a.effect.target === end && a.effect.pseudoElement === "::after")
        .map((a) => ({ property: a.transitionProperty, duration: a.effect.getTiming().duration, easing: a.effect.getTiming().easing })),
    };
  });
}

test("the end cross follows the farewell and return of Alleluia", async ({ page }) => {
  const end = page.locator(".hour-end");
  const points = end.locator(".hour-end-point");
  for (const [path, count] of [
    ["/vespers/2026-01-17", 0],
    ["/vespers/2026-02-07", 2],
    ["/vespers/2035-02-24", 2], // St Matthias holds the evening.
    ["/vespers/2026-02-08", 0],
    ["/lauds/2026-04-12", 2],
    ["/sext/2026-04-12", 0],
    ["/vespers/2026-04-12", 2],
    ["/lauds/2026-04-18", 2],
    ["/vespers/2026-04-18", 0],
    ["/lauds/2026-04-19", 0],
  ]) {
    await page.goto(path, { waitUntil: "domcontentloaded" });
    await expect(end.locator(".hour-end-mark"), path).toBeVisible();
    await expect(end, path).toHaveAttribute("aria-hidden", "true");
    await expect(points, path).toHaveCount(count);
  }
});

test("the end cross prints in exact colour, without its gold leaf, Alleluia or not", async ({ page }) => {
  await page.emulateMedia({ media: "print" });
  const cross = page.locator(".hour-end-mark");
  for (const path of ["/vespers/2026-01-17", "/vespers/2026-02-07"]) {
    await page.goto(path);
    await expect(cross, path).toHaveCSS("print-color-adjust", "exact");
    expect(await cross.evaluate((el) => getComputedStyle(el, "::after").content), path).toBe("none");
  }
  // The headpiece's sun prints too, and the way on does not.
  await page.goto("/lauds/2026-02-07");
  await expect(page.locator(".hour-header .ornament-headpiece")).toHaveCSS("print-color-adjust", "exact");
  await expect(page.locator(".hour-continuation")).toBeHidden();
});

test("two gilt points flank the end cross in Nave and Apse", async ({ page }, testInfo) => {
  const end = page.locator(".hour-end");
  await page.emulateMedia({ reducedMotion: "reduce" });
  for (const colorScheme of ["light", "dark"]) {
    await page.emulateMedia({ colorScheme });
    await page.goto("/lauds/2026-04-12");
    const [left, cross, right] = await end.locator(":scope > span").evaluateAll((marks) =>
      marks.map((el) => {
        const r = el.getBoundingClientRect();
        return { left: r.left, right: r.right, middle: r.y + r.height / 2 };
      }),
    );
    expect(left.right).toBeLessThan(cross.left);
    expect(right.left - cross.right).toBeCloseTo(cross.left - left.right, 1);
    expect(left.middle).toBeCloseTo(cross.middle, 1);
    expect(right.middle).toBeCloseTo(cross.middle, 1);
    await testInfo.attach(`alleluia-${colorScheme}`, { body: await end.screenshot(), contentType: "image/png" });
  }
  await page.emulateMedia({ media: "print" });
  await expect(end.locator(".hour-end-point").first()).toHaveCSS("opacity", "1");
});

test("the end cross takes its gold once the hour is marked and the cross stands whole", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.clock.pauseAt(new Date("2026-10-07T21:00:00"));
  await page.goto("/compline/2026-10-07");
  const cross = page.locator(".hour-end-mark");
  // Scrolled through in seconds and left standing at the cross: not prayed, no gold.
  await page.evaluate(() => scrollTo(0, document.body.scrollHeight));
  await page.clock.runFor(10_000);
  await expect(cross).not.toHaveClass(/is-gilding|is-gilt/);
  expect((await endLeaf(page)).opacity).toBe("0");
  await page.goto("/compline/2026-10-07");
  // Opened again and prayed through: the hour is marked as the cross peeps in, and the cross keeps its paint.
  await prayToTheCross(page, "2026-10-07", "compline");
  await page.clock.runFor(5000);
  await expect(cross).not.toHaveClass(/is-gilding|is-gilt/);
  expect(await endLeaf(page)).toEqual({ content: '""', opacity: "0", fades: [] });
  // The cross stands whole: the gold comes up evenly by opacity over Tempo's gild.
  await standAtTheCross(page);
  await expect(cross).toHaveClass(/is-gilding/);
  expect((await endLeaf(page)).fades).toEqual([{ property: "opacity", duration: 2000, easing: "cubic-bezier(0.4, 0, 0.2, 1)" }]);
  await expect.poll(async () => (await endLeaf(page)).opacity, { timeout: 5000 }).toBe("1");
  // Once: scrolled away and back, it stands gilt with nothing moving.
  await scrollHourBy(page, -1500);
  await page.clock.runFor(2000);
  await standAtTheCross(page);
  expect(await endLeaf(page)).toEqual({ content: '""', opacity: "1", fades: [] });
});

test("an hour prayed before opens with its cross gilt, and nothing moves", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.clock.pauseAt(new Date("2026-10-07T21:30:00"));
  await page.addInitScript(() => localStorage.setItem("office-prayed", JSON.stringify({ "2026-10-07": ["compline"] })));
  // Gilt before app.js could run: the page's own script under the cross lays it.
  await page.route("**/app.js*", (route) => route.abort());
  await page.goto("/compline/2026-10-07");
  const cross = page.locator(".hour-end-mark");
  await expect(cross).toHaveClass(/is-gilt/);
  await standAtTheCross(page);
  expect(await endLeaf(page)).toEqual({ content: '""', opacity: "1", fades: [] });
  // Another hour of the day, not prayed, keeps its paint.
  await page.goto("/vespers/2026-10-07");
  await expect(page.locator(".hour-end-mark")).not.toHaveClass(/is-gilt/);
  expect((await endLeaf(page)).opacity).toBe("0");
});

test("a bare hour's cross takes no leaf, prayed or not", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.clock.pauseAt(new Date("2026-11-02T09:00:00"));
  // All Souls' Lauds, the Office of the Dead.
  await page.goto("/lauds/2026-11-02");
  const cross = page.locator(".hour-end-mark");
  await expect(cross).toHaveClass(/is-bare/);
  await prayToTheCross(page, "2026-11-02", "lauds");
  await standAtTheCross(page);
  await page.clock.runFor(3000);
  await expect(cross).not.toHaveClass(/is-gilding|is-gilt/);
  expect((await endLeaf(page)).content).toBe("none");
  // Reopened, prayed: still no leaf.
  await page.reload();
  await expect(page.locator(".hour-end-mark")).not.toHaveClass(/is-gilt/);
  expect((await endLeaf(page)).content).toBe("none");
});

test("an hour ending in a bare section takes no leaf", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.clock.pauseAt(new Date("2026-11-01T19:00:00"));
  // Vespers of All Saints, then Vespers of the Dead: not a bare hour, but it ends bare.
  await page.goto("/vespers/2026-11-01");
  await expect(page.locator("body")).not.toHaveClass(/hour-bare/);
  const cross = page.locator(".hour-end-mark");
  await expect(cross).toHaveClass("hour-end-mark is-bare");
  await prayToTheCross(page, "2026-11-01", "vespers");
  await standAtTheCross(page);
  await page.clock.runFor(3000);
  await expect(cross).not.toHaveClass(/is-gilding|is-gilt/);
  expect((await endLeaf(page)).content).toBe("none");
});

test("under reduced motion the end cross is simply gilt", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.clock.pauseAt(new Date("2026-10-07T21:00:00"));
  await page.goto("/compline/2026-10-07");
  await prayToTheCross(page, "2026-10-07", "compline");
  expect((await endLeaf(page)).opacity).toBe("0");
  await standAtTheCross(page);
  await expect(page.locator(".hour-end-mark")).toHaveClass(/is-gilding/);
  // No fade: the gild's own transition is never declared under reduced motion (its curve
  // would show here, as the site-wide reduce block shortens durations but sets no curve), and
  // whatever that block leaves is no motion.
  const gate = await page.evaluate(() => {
    const style = getComputedStyle(document.querySelector(".hour-end-mark"), "::after");
    return { curve: style.transitionTimingFunction, delay: style.transitionDelay };
  });
  expect(gate).toEqual({ curve: "ease", delay: "0s" });
  const now = await endLeaf(page);
  expect(now.fades.every((f) => f.duration < 1 && f.easing !== "cubic-bezier(0.4, 0, 0.2, 1)")).toBe(true);
  await expect.poll(async () => (await endLeaf(page)).opacity, { timeout: 500 }).toBe("1");
});

// The page hidden as a phone locks or another app comes forward.
async function hidePage(page) {
  await page.evaluate(() => {
    Object.defineProperty(document, "visibilityState", { configurable: true, get: () => "hidden" });
    document.dispatchEvent(new Event("visibilitychange"));
    delete document.visibilityState;
  });
}

// The page closed by the browser or the system in the background: hidden as the phone locks, then
// gone with no word to the page (no pagehide, no visibilitychange of an unload), as a discarded tab
// or an installed app closed by the system is. `lose` takes the page away. Its silence is set up
// before the page's own script listens (Chromium calls a target's listeners in the order they
// were added, capturing or not), so the page must be opened after `losable`.
async function losable(page) {
  await page.addInitScript(() => {
    const silence = (e) => { if (window.__lost) e.stopImmediatePropagation(); };
    window.addEventListener("pagehide", silence, true);
    document.addEventListener("visibilitychange", silence, true);
  });
}
async function losePage(page, lose) {
  await hidePage(page);
  await page.evaluate(() => { window.__lost = true; });
  await lose();
}

// The first line of the office below the hairline, and how far below it it begins.
async function readingLine(page) {
  return page.evaluate(() => {
    const edge = document.querySelector(".hour-scroll-progress").getBoundingClientRect().bottom;
    const line = [...document.querySelectorAll(".office-hour .elements p, .office-hour .elements h3")]
      .find((l) => l.getClientRects().length && l.getBoundingClientRect().bottom > edge);
    return `${line.textContent.trim().slice(0, 40)} @${Math.round(line.getBoundingClientRect().top - edge)}`;
  });
}

test("an hour the browser closed opens again at the reader's place, already there", { tag: "@webkit" }, async ({ page }) => {
  await losable(page);
  const hour = "/vespers/2026-11-13";
  await page.goto(hour);
  await page.evaluate(() => document.querySelectorAll(".psalm")[2].querySelectorAll("p")[3].scrollIntoView());
  const place = await readingLine(page);
  // The tab discarded, or the installed app closed: opened again from home's link.
  const context = page.context();
  await losePage(page, () => page.close());
  const again = await context.newPage();
  await again.addInitScript(() => {
    window.__shown = [];
    const look = () => {
      if (document.body && getComputedStyle(document.body).visibility === "visible") window.__shown.push(scrollY);
      if (window.__shown.length < 5) requestAnimationFrame(look);
    };
    requestAnimationFrame(look);
  });
  await again.goto("/?date=2026-11-13");
  await again.evaluate((href) => { const a = document.createElement("a"); a.href = href; document.body.append(a); a.click(); }, hour);
  await again.waitForURL(hour);
  await again.waitForLoadState("load");
  expect(await readingLine(again)).toBe(place);
  // Shown first at the place: nothing moved to reach it.
  const shown = await again.evaluate(() => window.__shown);
  expect(shown[0]).toBeGreaterThan(1000);
  expect(new Set(shown).size).toBe(1);
  // Left by the page's own link, the hour opens at its top on a deliberate return.
  await again.locator(".day-hours-link").evaluate((a) => a.click());
  await again.waitForURL(/\?date=|\/$/);
  expect(await again.evaluate(() => localStorage.getItem("office-place"))).toBeNull();
  await again.goto(hour);
  expect(await again.evaluate(() => scrollY)).toBe(0);
});

for (const [width, colorScheme, reducedMotion] of [[390, "light", "no-preference"], [360, "dark", "reduce"]]) {
  test(`the restored place stroke stays in the gutter until the reader scrolls (${width}px)`, { tag: "@webkit" }, async ({ page, browserName }, testInfo) => {
    await page.emulateMedia({ colorScheme, reducedMotion });
    await losable(page);
    await page.goto("/vespers/2026-11-13");
    const stroke = page.locator(".place-stroke");
    await expect(stroke).toHaveCount(0);
    const line = width === 390
      ? page.locator(".psalm").nth(2).locator(".verse.numbered").nth(2)
      : page.locator(".collect .plain-line:visible").first();
    await line.evaluate((el) => el.scrollIntoView());
    await losePage(page, () => page.goto("/about"));
    if (width === 360) {
      await page.evaluate(() => localStorage.setItem("office-text-size", "large"));
      await page.setViewportSize({ width, height: 780 });
    }
    await page.goto("/vespers/2026-11-13");
    await page.evaluate(() => document.fonts.ready);
    await expect(stroke).toHaveCount(0);
    const geometry = () => line.evaluate((el) => [scrollY, document.body.scrollHeight, el.getBoundingClientRect().toJSON()]);
    const before = await geometry();
    await expect(stroke).toBeVisible();
    await expect(page.locator("html")).not.toHaveAttribute("data-place-settling", "");
    await expect(stroke).toHaveAttribute("aria-hidden", "true");
    expect(await geometry()).toEqual(before);
    const mark = await stroke.boundingBox();
    expect(mark.x).toBeGreaterThan(0);
    expect(mark.x + mark.width).toBeLessThan(before[2].left);
    expect(mark.y).toBeGreaterThanOrEqual(before[2].top);
    expect(mark.y).toBeLessThan(before[2].bottom);
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(width);
    await testInfo.attach(`place-${colorScheme}`, { body: await page.screenshot(), contentType: "image/png" });
    await page.keyboard.press("Shift");
    await page.evaluate(() => window.scrollBy(0, 2));
    await expect(stroke).toHaveCSS("opacity", "1");
    if (reducedMotion === "reduce") {
      expect(await page.evaluate(() => {
        window.dispatchEvent(new KeyboardEvent("keydown", { key: "PageDown" }));
        return document.querySelector(".place-stroke") === null;
      })).toBe(true);
    } else {
      await page.emulateMedia({ media: "print" });
      await expect(stroke).toBeHidden();
      await page.emulateMedia({ media: "screen" });
      await page.evaluate(() => {
        window.addEventListener("animationstart", (e) => {
          if (e.target.matches(".place-stroke")) window.__lifted = true;
        });
      });
      if (browserName === "webkit") {
        // Playwright's mobile WebKit has no mouse wheel.
        await page.evaluate(() => window.dispatchEvent(new Event("touchmove")));
        await scrollHourBy(page, 120);
      } else {
        await page.mouse.wheel(0, 120);
      }
      await expect.poll(() => page.evaluate(() => window.__lifted)).toBe(true);
    }
    await expect(stroke).toHaveCount(0);
  });
}

test("the restored place stroke survives a tap and reflow until a touch drag", { tag: "@webkit" }, async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await losable(page);
  const hour = "/vespers/2026-11-13";
  await page.goto(hour);
  const psalms = page.locator(".psalm");
  await psalms.nth(2).locator(".verse.numbered").nth(2).evaluate((el) => el.scrollIntoView());
  await losePage(page, () => page.goto("/about"));
  await page.goto(hour);
  await page.evaluate(() => document.fonts.ready);
  await page.touchscreen.tap(10, 300);
  const stroke = page.locator(".place-stroke");
  await expect(stroke).toBeVisible();
  const top = () => stroke.evaluate((el) => el.getBoundingClientRect().top + scrollY);
  const before = await top();
  await psalms.first().evaluate((el) => { el.style.paddingBottom = "100px"; });
  await expect.poll(top).toBeGreaterThan(before + 80);
  await page.evaluate(() => {
    window.dispatchEvent(new Event("touchstart"));
    window.dispatchEvent(new Event("touchmove"));
  });
  await expect(stroke).toHaveCount(0);
});

test("an hour's place is kept only within the limit, and not once prayed", async ({ page }) => {
  await losable(page);
  const hour = "/vespers/2026-11-13";
  const reopened = async (change) => {
    await page.goto(hour);
    await page.evaluate(() => document.querySelectorAll(".psalm")[2].scrollIntoView());
    await losePage(page, () => page.goto("/about"));
    await page.evaluate(change);
    await page.goto(hour);
    return page.evaluate(() => scrollY);
  };
  expect(await reopened(() => {})).toBeGreaterThan(1000);
  expect(await reopened(() => {
    const kept = JSON.parse(localStorage.getItem("office-place"));
    kept.at -= 46 * 60 * 1000;
    localStorage.setItem("office-place", JSON.stringify(kept));
  })).toBe(0);
  await expect(page.locator(".place-stroke")).toHaveCount(0);
  expect(await reopened(() => localStorage.setItem("office-prayed", JSON.stringify({ "2026-11-13": ["vespers"] })))).toBe(0);
  await expect(page.locator(".place-stroke")).toHaveCount(0);
  await page.evaluate(() => localStorage.removeItem("office-prayed"));
  // Another day's Vespers, and another hour, open at their tops.
  await reopened(() => {});
  await losePage(page, () => page.goto("/vespers/2026-11-14"));
  expect(await page.evaluate(() => scrollY)).toBe(0);
  await page.goto("/compline/2026-11-13");
  expect(await page.evaluate(() => scrollY)).toBe(0);
});

test("an hour left by Back, a typed address or a closed tab keeps no place; a reload keeps it", async ({ page, browserName }) => {
  const hour = "/vespers/2026-11-13";
  const context = page.context();
  // Safari before 26 first: it tells the page nothing of Back (no Navigation API).
  for (const navigationApi of [false, true]) {
    const tab = navigationApi ? page : await context.newPage();
    if (!navigationApi) await tab.addInitScript(() => { delete Window.prototype.navigation; delete window.navigation; });
    const scrolled = () => tab.evaluate(() => document.querySelectorAll(".psalm")[2].querySelectorAll("p")[3].scrollIntoView());
    await tab.goto("/about");
    await tab.goto(hour);
    expect(await tab.evaluate(() => "navigation" in window)).toBe(navigationApi);
    await scrolled();
    // The phone locked a moment and taken up again; then Back.
    await hidePage(tab);
    await tab.goBack();
    await tab.waitForURL(/\/about/);
    await tab.goto(hour);
    expect(await tab.evaluate(() => scrollY), `Back, Navigation API ${navigationApi}`).toBe(0);
    await expect(tab.locator(".place-stroke")).toHaveCount(0);
    // A typed address.
    await scrolled();
    await hidePage(tab);
    await tab.goto("/about");
    await tab.goto(hour);
    expect(await tab.evaluate(() => scrollY), `typed address, Navigation API ${navigationApi}`).toBe(0);
    // The browser's own reload opens again at the place.
    await scrolled();
    const place = await readingLine(tab);
    await tab.reload();
    await tab.waitForLoadState("load");
    expect(await readingLine(tab), `reload, Navigation API ${navigationApi}`).toBe(place);
    // The tab closed by the reader. Playwright's WebKit closes a page without the storage its
    // pagehide writes reaching the other tabs (in a probe, not even a bare pagehide's mark), so
    // only Chromium shows it here.
    await scrolled();
    await hidePage(tab);
    if (browserName === "chromium") {
      // runBeforeUnload can return before pagehide marks the saved place as gone.
      await Promise.all([tab.waitForEvent("close"), tab.close({ runBeforeUnload: true })]);
      const again = await context.newPage();
      await again.goto(hour);
      expect(await again.evaluate(() => scrollY), `closed tab, Navigation API ${navigationApi}`).toBe(0);
      await again.close();
    } else {
      await tab.close();
    }
  }
});

test("a place in a chant score is found by the words it sets, at another width", async ({ page }) => {
  await losable(page);
  await page.addInitScript(() => localStorage.setItem("office-chant", "on"));
  await page.setViewportSize({ width: 390, height: 800 });
  const hour = "/vespers/2026-09-08";
  await page.goto(hour);
  await page.waitForLoadState("load");
  const score = page.locator(".hymn .chant-score").nth(2);
  await score.evaluate((s) => s.scrollIntoView());
  const label = await score.locator(".sr-only").textContent();
  await losePage(page, () => page.goto("/about"));
  const kept = await page.evaluate(() => JSON.parse(localStorage.getItem("office-place")));
  expect(kept.words).toBe(label.replace(/\s+/g, " ").trim().slice(0, 60));
  // Opened again on a wider screen, where the score is laid out anew.
  await page.setViewportSize({ width: 700, height: 800 });
  await page.goto(hour);
  await page.waitForLoadState("load");
  const top = await page.evaluate(() => {
    const edge = document.querySelector(".hour-scroll-progress").getBoundingClientRect().bottom;
    return [...document.querySelectorAll(".office-hour .elements .chant-score")]
      .find((s) => s.getClientRects().length && s.getBoundingClientRect().bottom > edge)?.querySelector(".sr-only")?.textContent;
  });
  expect(top).toBe(label);
});

test("a place hidden by another prayer form or the Martyrology opens where the way now shown says it", async ({ page }) => {
  await losable(page);
  await page.addInitScript(() => {
    if (!localStorage.getItem("office-prayer-form")) localStorage.setItem("office-prayer-form", "priest");
    if (!localStorage.getItem("office-martyrology")) localStorage.setItem("office-martyrology", "on");
  });
  const hour = "/prime/2026-10-29";
  const LINES = ".office-hour .elements :is(p, h2:not(.sr-only), h3, h4, summary, .chant-score)";
  const said = (l) => l.textContent.replace(/\s+/g, " ").trim().slice(0, 60);
  // Kept at `pick`'s line, the page lost, and `change` made elsewhere meanwhile: the first line
  // below the hairline when the hour opens again.
  const reopened = async (pick, change) => {
    await page.goto(hour);
    const index = await page.evaluate(([LINES, pick]) => {
      const all = [...document.querySelectorAll(LINES)];
      const line = new Function("all", `return (${pick})(all)`)(all);
      line.scrollIntoView();
      return all.indexOf(line);
    }, [LINES, pick.toString()]);
    expect(index).toBeGreaterThan(0);
    await losePage(page, () => page.goto("/about"));
    const kept = await page.evaluate(() => JSON.parse(localStorage.getItem("office-place")));
    expect(kept.line).toBe(index);
    await page.evaluate(change);
    await page.goto(hour);
    await page.waitForLoadState("load");
    return page.evaluate(([LINES, saidSource]) => {
      const said = new Function(`return ${saidSource}`)();
      const edge = document.querySelector(".hour-scroll-progress").getBoundingClientRect().bottom;
      const all = [...document.querySelectorAll(LINES)];
      const line = all.find((l) => l.getClientRects().length && l.getBoundingClientRect().bottom > edge);
      return { index: all.indexOf(line), words: said(line), at: Math.abs(Math.round(line.getBoundingClientRect().top - edge)) };
    }, [LINES, said.toString()]).then((top) => ({ ...top, kept: kept.words }));
  };
  // The priest's greeting's answer; in the private form, that passage's own first line, which
  // stands before it on the page.
  const greeting = await reopened(
    (all) => all.find((l) => l.closest('.leader-slot > [data-leaders~="priest"]')?.parentElement.querySelector(':scope > [data-leaders~="private"]') && /with thy spirit/.test(l.textContent)),
    () => localStorage.setItem("office-prayer-form", "private"),
  );
  const privateFirst = await page.evaluate(([LINES]) => {
    const all = [...document.querySelectorAll(LINES)];
    const way = all.map((l) => l.closest('.leader-slot > [data-leaders~="priest"]')?.parentElement.querySelector(':scope > [data-leaders~="private"]'))
      .find((w, i) => w && /with thy spirit/.test(all[i].textContent));
    return all.indexOf(way.querySelector("p"));
  }, [LINES]);
  expect(greeting.index).toBe(privateFirst);
  expect(greeting.at).toBeLessThanOrEqual(1);
  // The deacon's second Amen after the Confession; in the private form, the same words where it
  // says them, its own second Amen.
  await page.evaluate(() => localStorage.setItem("office-prayer-form", "deacon"));
  const amen = (form) => `(all) => {
    const way = document.querySelector('.leader-slot[data-leader-slot="confession"] > [data-leaders~="${form}"]');
    return all.filter((l) => way.contains(l) && /^℟\\.(?:Response\\.)?\\s*Amen\\.$/.test(l.textContent.replace(/\\s+/g, " ").trim()))[1];
  }`;
  const confession = await reopened(amen("deacon"), () => localStorage.setItem("office-prayer-form", "private"));
  const privateAmen = await page.evaluate(([LINES, pick]) => {
    const all = [...document.querySelectorAll(LINES)];
    return all.indexOf(new Function("all", `return (${pick})(all)`)(all));
  }, [LINES, amen("private")]);
  expect(confession.index).toBe(privateAmen);
  expect(confession.at).toBeLessThanOrEqual(1);
  // A day in the Martyrology; with the Martyrology off, the line said in its place.
  await page.evaluate(() => localStorage.setItem("office-prayer-form", "priest"));
  const martyrology = await reopened(
    (all) => all.filter((l) => l.closest('[data-martyrology-variant="on"]'))[5],
    () => localStorage.setItem("office-martyrology", "off"),
  );
  expect(await page.evaluate(([LINES, i]) => !!document.querySelectorAll(LINES)[i].closest('[data-martyrology-variant="off"]'), [LINES, martyrology.index])).toBe(true);
  expect(martyrology.at).toBeLessThanOrEqual(1);
});

test("an hour reopened at its place can still be marked prayed", async ({ page }) => {
  await losable(page);
  await page.clock.pauseAt(new Date("2026-10-07T21:00:00"));
  const hour = "/compline/2026-10-07";
  const readOn = async (until) => {
    for (let i = 0; i < 60 && !(await until()); i++) {
      await page.clock.runFor(20_000);
      await scrollHourBy(page, 400);
    }
  };
  await page.goto(hour);
  // Half the hour read at a praying pace; then the phone locks and the page is lost.
  const half = await page.evaluate(() => {
    const r = document.querySelector(".office-hour .elements").getBoundingClientRect();
    return r.top + scrollY + r.height / 2;
  });
  await readOn(() => page.evaluate((y) => scrollY > y, half));
  await losePage(page, async () => {
    const kept = await page.evaluate(() => JSON.parse(localStorage.getItem("office-place")));
    // The stretches read, as start and end pairs: the first begins at the hour's first word.
    expect(kept.spans.length % 2).toBe(0);
    expect(kept.spans[0]).toBe(0);
    expect(kept.spans[1]).toBeGreaterThan(0);
    await page.goto("/about");
  });
  await page.goto(hour);
  expect(await page.evaluate(() => scrollY)).toBeGreaterThan(1000);
  // The rest read at the place: the whole hour has been prayed.
  await readOn(() => atHourEnd(page));
  await page.clock.runFor(2000);
  await page.goto("/?date=2026-10-07");
  await expect(page.locator('.home-hour-link[data-hour="compline"]')).toHaveClass(/is-prayed/);
});

test("returning to the ordo, the month is first shown at the day chosen", async ({ page }) => {
  await page.addInitScript(() => {
    window.__shown = [];
    const look = () => {
      if (document.body && getComputedStyle(document.body).visibility === "visible") window.__shown.push(scrollY);
      if (window.__shown.length < 5) requestAnimationFrame(look);
    };
    requestAnimationFrame(look);
  });
  await page.goto("/?date=2026-11-20");
  await page.locator('[data-nav="calendar"]').first().evaluate((a) => a.click());
  await page.waitForURL(/\/calendar\/2026\/11#d-2026-11-20$/);
  await page.waitForLoadState("load");
  await expect(page.locator("#d-2026-11-20")).toBeInViewport();
  const shown = await page.evaluate(() => window.__shown);
  expect(shown[0]).toBeGreaterThan(500);
});

test("the home invitation catches up when the clock jumps past a sleeping timer", async ({
  page,
}) => {
  // A sleeping phone or frozen PWA stops timer delays without stopping the
  // clock; the refresh must notice the wall clock rather than wait out a
  // timeout set at the previous hour.
  await page.clock.install({ time: new Date("2026-03-15T12:00:00-04:00") });
  await openDatedPage(page, `/?date=${testDate}`);
  await expect(page.locator(".pray-now-label")).toHaveText("Pray Sext");

  await page.clock.setSystemTime(new Date("2026-03-15T18:00:00-04:00"));
  await page.clock.runFor("01:01");

  await expect(page.locator(".pray-now-label")).toHaveText("Pray Vespers");
  await expect(page.locator('.home-hour-link[aria-current="time"]')).toHaveAttribute(
    "data-hour",
    "vespers",
  );
});

test("the foreground home keeps previous-day Compline current across midnight", async ({
  page,
}) => {
  await page.clock.install({ time: new Date("2026-07-29T23:59:00-04:00") });
  await openDatedPage(page, "/?date=2026-07-29");

  const invitation = page.locator(".pray-now");
  await expect(invitation.locator(".pray-now-label")).toHaveText("Pray Compline");
  await expect(invitation).toHaveAttribute("href", "/compline/2026-07-29");
  await expect(page.locator('.home-hour-link[aria-current="time"]')).toHaveAttribute(
    "data-hour",
    "compline",
  );

  await page.clock.fastForward("02:00");

  await expect(invitation.locator(".pray-now-label")).toHaveText("Pray Compline");
  await expect(invitation).toHaveAttribute("href", "/compline/2026-07-29");
  await expect(page.locator('.home-hour-link[aria-current="time"]')).toHaveCount(0);
  await expect(page.getByRole("link", { name: "Go to today" })).toBeVisible();
});

test("the niche's cross stands clear under the lining at every desktop width", async ({ page }) => {
  // The cross was once placed from the head's height: where the head
  // flattens (tablets, narrow windows) the lining ran through it.
  for (const width of [701, 820, 1024, 1280, 1440, 1920]) {
    await page.setViewportSize({ width, height: 1100 });
    await openDatedPage(page, `/?date=${testDate}`);
    const air = await page.evaluate(() => {
      const zoom = Number(getComputedStyle(document.querySelector(".home-hero")).zoom) || 1;
      const lining = document.querySelector(".home-lining").getBoundingClientRect();
      const crown = document.querySelector(".home-crown").getBoundingClientRect();
      const heading = document.querySelector("#home-date-heading").getBoundingClientRect();
      // The lining's band, its gap and its inner hairline take 11px.
      return { above: (crown.top - lining.top) / zoom - 11, below: (heading.top - crown.bottom) / zoom };
    });
    expect(air.above, `${width}px: under the lining`).toBeGreaterThanOrEqual(6);
    expect(air.below, `${width}px: over the date`).toBeGreaterThanOrEqual(12);
  }
});

test("an upright tablet's niche fills the page and keeps the hours in view", async ({ page }) => {
  // At a laptop's size it took two-thirds of an iPad's width and left a third
  // of the screen bare below it. Upright, the niche is a lancet: narrower
  // than the screen, but it takes the screen's height down to "Change date".
  // (With the Night band a 12.9" iPad's lancet takes 58% of its width.)
  for (const [width, height] of [[820, 1180], [834, 1194], [1024, 1366]]) {
    await page.setViewportSize({ width, height });
    await openDatedPage(page, `/?date=${testDate}`);
    const niche = await page.evaluate(() => {
      const hero = document.querySelector(".home-hero").getBoundingClientRect();
      const meta = document.querySelector(".home-date-nav > summary").getBoundingClientRect();
      return {
        share: hero.width / innerWidth,
        height: hero.height / innerHeight,
        metaBottom: meta.bottom,
        overflow: document.documentElement.scrollWidth - innerWidth,
      };
    });
    expect(niche.share, `${width}x${height}`).toBeGreaterThan(0.55);
    expect(niche.height, `${width}x${height}: the niche takes the height`).toBeGreaterThan(0.75);
    expect(niche.metaBottom, `${width}x${height}: "Change date" in view`).toBeLessThan(height);
    expect(niche.overflow, `${width}x${height}`).toBeLessThanOrEqual(0);
  }
});

// A laptop's 768px keeps "Change date" in view: the Night's band, Matins not
// yet a target, is one line in the glossed table, not a row.
test("a 768px laptop keeps Change date above the fold", async ({ page }) => {
  for (const [width, height] of [[1366, 768], [1024, 768], [1280, 800]]) {
    await page.setViewportSize({ width, height });
    await openDatedPage(page, `/?date=${testDate}`);
    const meta = await page.evaluate(() => document.querySelector(".home-day-meta").getBoundingClientRect().bottom);
    expect(meta, `${width}x${height}: "Change date" in view`).toBeLessThanOrEqual(height);
  }
});

// The wide niche's measures on the glass: the zoom (--niche-zoom) is the
// hero's drawn width over its own, and a gloss's size is its computed size
// at that zoom.
async function nicheOnGlass(page) {
  return page.evaluate(() => {
    const hero = document.querySelector(".home-hero");
    const zoom = hero.getBoundingClientRect().width / hero.offsetWidth;
    const bottom = (selector) => document.querySelector(selector).getBoundingClientRect().bottom;
    const notes = [...document.querySelectorAll(".home-hour-link-note")];
    return {
      zoom,
      notes: notes.filter((note) => note.checkVisibility()).length,
      smallestNote: Math.min(...notes.map((note) => parseFloat(getComputedStyle(note).fontSize) * zoom)),
      date: bottom("#home-date-heading"),
      feast: bottom(".feast"),
      pray: bottom(".pray-now"),
      hours: Math.max(...[...document.querySelectorAll(".home-hour-link")].map((link) => link.getBoundingClientRect().bottom)),
      overflow: document.documentElement.scrollWidth - innerWidth,
    };
  });
}

// A laptop's niche once kept only the hour that is now glossed, and a short
// window lost the evening hours under the fold. Every gloss is at least 12px
// on the glass, whatever the zoom. One test a size: sixteen fresh arrivals in
// one test ran past its 30s on a busy runner.
for (const [width, height] of [[1280, 800], [1180, 820], [1024, 768], [820, 1180], [768, 1024], [701, 900], [1440, 900], [1920, 1080]]) {
  test(`the wide niche glosses every hour and keeps the day and the hours above the fold, at ${width}x${height}`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    for (const date of [testDate, "2026-12-04"]) {
      await openDatedPage(page, `/?date=${date}`);
      const niche = await nicheOnGlass(page);
      const at = `${width}x${height} ${date}`;
      expect(niche.notes, `${at}: every hour glossed, Matins too`).toBe(8);
      expect(niche.smallestNote, `${at}: glosses legible`).toBeGreaterThanOrEqual(12);
      for (const part of ["date", "feast", "pray", "hours"]) {
        expect(niche[part], `${at}: ${part} above the fold`).toBeLessThanOrEqual(height);
      }
      expect(niche.overflow, at).toBeLessThanOrEqual(0);
    }
  });
}

test("in the wide niche, the current Day hour's gloss shares every other hour's size", async ({ page }) => {
  await page.clock.setFixedTime(new Date("2026-03-15T10:00:00-04:00"));
  for (const [width, height] of [[1024, 768], [1280, 1200]]) {
    await page.setViewportSize({ width, height });
    await page.goto(`/?date=${testDate}`);
    await expect(page.locator('.home-hour-link[data-hour="terce"]')).toHaveClass(/is-current/);
    const sizes = await page.evaluate(() =>
      [...document.querySelectorAll(".home-hour-link-note")].map((note) => getComputedStyle(note).fontSize),
    );
    expect(new Set(sizes).size, `${width}x${height}: ${sizes.join(", ")}`).toBe(1);
  }
});

test("the wide niche scales by one computed zoom, never under its least", async ({ page }) => {
  // One formula, not a table of steps: the height left under the chrome over
  // the niche's own, capped by a share of the width; 0.96 at least on its
  // side (0.9 upright), eased down where a laptop's window is too short for
  // the hours at that (1024x700: the hours' 44.125rem in the height under
  // the header, less a rem).
  const zooms = [];
  for (const [width, height, least] of [[1024, 700, 0.85], [1280, 800, 0.96], [1440, 900, 0.96], [1920, 1200, 0.96], [768, 900, 0.9], [820, 1180, 0.9]]) {
    await page.setViewportSize({ width, height });
    await openDatedPage(page, `/?date=${testDate}`);
    const { zoom } = await nicheOnGlass(page);
    expect(zoom, `${width}x${height}`).toBeGreaterThanOrEqual(least - 0.005);
    expect(zoom, `${width}x${height}`).toBeLessThanOrEqual(1.5);
    zooms.push(zoom);
  }
  // A taller screen of one width never gets a smaller niche.
  await page.setViewportSize({ width: 1440, height: 1000 });
  await openDatedPage(page, `/?date=${testDate}`);
  const taller = (await nicheOnGlass(page)).zoom;
  await page.setViewportSize({ width: 1440, height: 1100 });
  await openDatedPage(page, `/?date=${testDate}`);
  expect((await nicheOnGlass(page)).zoom).toBeGreaterThanOrEqual(taller);
  expect(new Set(zooms.map((z) => z.toFixed(2))).size).toBeGreaterThan(2);
});

test("a laptop's browser window keeps every hour above the fold on the heaviest day", async ({ page }) => {
  // The niche's least eases down where 0.96 would leave the evening hours and
  // Matins under the fold: 1366x768 and 1280x800 screens less a browser's
  // chrome. Every gloss keeps 12px on the glass.
  for (const [width, height] of [[1366, 657], [1280, 690], [1024, 600]]) {
    await page.setViewportSize({ width, height });
    await openDatedPage(page, "/?date=2026-05-26");
    const { hours, gloss } = await page.evaluate(() => ({
      hours: document.querySelector(".home-hour-links").getBoundingClientRect().bottom,
      // Each gloss's size on the glass: its font times every zoom it is drawn
      // under, its own included (the niche's, and its stand back to 12px).
      gloss: Math.min(...Array.from(document.querySelectorAll(".home-hour-link-note"), (note) => {
        let zoom = 1;
        for (let el = note; el; el = el.parentElement) zoom *= parseFloat(getComputedStyle(el).zoom) || 1;
        return parseFloat(getComputedStyle(note).fontSize) * zoom;
      })),
    }));
    expect(hours, `${width}x${height}`).toBeLessThanOrEqual(height);
    expect(gloss, `${width}x${height}`).toBeGreaterThanOrEqual(11.95);
  }
});

test("the wide niche sets the hours one to a line where its heaviest day fits them, a glossed table below", async ({ page }) => {
  // Upright from 1000px high; on its side from 1203px, where the list's
  // heaviest day fits at the least zoom (below that it was clamped and ran
  // under the fold).
  const rows = async () =>
    page.evaluate(() => {
      const top = (hour) => Math.round(document.querySelector(`.home-hour-link[data-hour="${hour}"]`).getBoundingClientRect().top);
      return { lauds: top("lauds"), prime: top("prime"), terce: top("terce"), none: top("none") };
    });
  for (const [width, height, list] of [[1280, 800, false], [1180, 820, false], [1728, 1030, false], [1920, 1080, false], [1920, 1200, false], [1920, 1210, true], [820, 1180, true]]) {
    await page.setViewportSize({ width, height });
    await openDatedPage(page, `/?date=${testDate}`);
    const at = await rows();
    if (list) {
      expect(at.prime, `${width}x${height}: Prime under Lauds`).toBeGreaterThan(at.lauds + 20);
      expect(at.none, `${width}x${height}: None under Terce`).toBeGreaterThan(at.terce + 40);
    } else {
      expect(Math.abs(at.prime - at.lauds), `${width}x${height}: Lauds and Prime share a row`).toBeLessThanOrEqual(1);
      expect(Math.abs(at.none - at.terce), `${width}x${height}: Terce and None share a row`).toBeLessThanOrEqual(1);
    }
  }
});

// Where the zoom was held at its least, the colophon's tailpiece or words were
// sliced by the fold; where the niche fitted, a pixel or three of scroll
// remained. The colophon is now wholly in view or wholly below. One test a
// size: eighteen fresh arrivals in one test, each now rastering home's paint
// again when the wall first lays it, ran past a test's 30s on a busy runner.
for (const [width, height] of [[1280, 800], [1180, 820], [1470, 830], [1440, 900], [1728, 1030], [1680, 1050], [1920, 1080], [820, 1180], [1024, 768]]) {
  test(`the fold never cuts through the wide home's colophon, and a fitted niche never scrolls, at ${width}x${height}`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    for (const date of [testDate, "2026-12-13"]) {
      await openDatedPage(page, `/?date=${date}`);
      const at = `${width}x${height} ${date}`;
      const foot = await page.evaluate(() => {
        const footer = document.querySelector("footer").getBoundingClientRect();
        return { top: footer.top, bottom: footer.bottom, scroll: document.documentElement.scrollHeight - innerHeight };
      });
      const whole = foot.bottom <= height + 0.5;
      expect(whole || foot.top >= height - 0.5, `${at}: colophon cut by the fold`).toBe(true);
      if (whole) expect(foot.scroll, `${at}: no stray scroll`).toBeLessThanOrEqual(0);
    }
  });
}

test("a phone on its side keeps the day and the invitation above the fold", async ({ page }) => {
  // The niche's least zoom once left only the date and feast in view on a
  // phone turned sideways; its small words still keep 12px on the glass.
  for (const [width, height] of [[844, 390], [932, 430]]) {
    await page.setViewportSize({ width, height });
    for (const date of [testDate, "2026-12-13"]) {
      await openDatedPage(page, `/?date=${date}`);
      const at = `${width}x${height} ${date}`;
      const view = await page.evaluate(() => {
        const hero = document.querySelector(".home-hero");
        const zoom = hero.getBoundingClientRect().width / hero.offsetWidth;
        const glass = (el) => parseFloat(getComputedStyle(el).fontSize) * zoom * (parseFloat(getComputedStyle(el).zoom) || 1);
        return {
          pray: document.querySelector(".pray-now").getBoundingClientRect().bottom,
          smallest: Math.min(...[...document.querySelectorAll(".home-hour-link-note, .home-hour-group-label, .home-date-weekday")].map(glass)),
        };
      });
      expect(view.pray, `${at}: "Pray" above the fold`).toBeLessThanOrEqual(height);
      expect(view.smallest, `${at}: small words legible`).toBeGreaterThanOrEqual(11.95);
    }
  }
});

test("the zoomed niche's hand-ruled joints fall between the periods", async ({ page }) => {
  // The joints were placed from client rects, measured on the glass, in the
  // zoomed table's own pixels: under zoom they drifted off the joints.
  for (const [width, height] of [[1280, 800], [820, 1180], [1920, 1080]]) {
    await page.setViewportSize({ width, height });
    await openDatedPage(page, `/?date=${testDate}`);
    await expect(page.locator(".home-hour-links.is-ruled")).toHaveCount(1);
    const drift = await page.evaluate(() => {
      const joints = [...document.querySelectorAll(".home-hour-links > svg.home-rules path.r-inner")];
      const groups = [...document.querySelectorAll(".home-hour-group")].slice(1);
      return joints.map((joint, i) => {
        const box = joint.getBoundingClientRect();
        return Math.abs((box.top + box.bottom) / 2 - groups[i].getBoundingClientRect().top);
      });
    });
    expect(drift.length, `${width}x${height}`).toBe(3);
    for (const d of drift) expect(d, `${width}x${height}: joint on the period's edge`).toBeLessThanOrEqual(2);
  }
});

test("the wide home by night is one sky inside the niche and a plain wall round it", async ({ page }) => {
  for (const [width, height] of [[1280, 800], [820, 1180]]) {
    await page.setViewportSize({ width, height });
    await openDatedPage(page, `/?date=${testDate}`, "dark");
    // The stars stand in the vault (the sky's own box inside the lining), in
    // both looks, so the crown's play has them; they show by night.
    await expect(page.locator(".home-vault-stars svg.home-stars")).toHaveCount(1);
    const night = await page.evaluate(() => ({
      wall: getComputedStyle(document.body, "::before").display,
      sky: getComputedStyle(document.querySelector(".home-sky")).display,
      shown: getComputedStyle(document.querySelector(".home-vault-stars")).visibility,
      stars: document.querySelectorAll(".home-vault-stars svg.home-stars path, .home-vault-stars svg.home-stars use").length,
    }));
    expect(night.shown, `${width}x${height}: the stars show by night`).toBe("visible");
    expect(night.wall, `${width}x${height}: the margins' starfield is off`).toBe("none");
    expect(night.sky, `${width}x${height}`).not.toBe("none");
    expect(night.stars, `${width}x${height}: the head has its stars`).toBeGreaterThan(5);
  }
});

test("home's day stands clear of the lining's hairline, up the head as at its sides", async ({ page }) => {
  // The ordo's names are long and the head narrows as it rises: a name once
  // ran over the hairline at the jambs and, on tall phones with the versicle
  // under the feast, a date or a name crossed it further up the arch. A probe
  // clipped as the hairline is finds where it runs, so the test holds no
  // figures of the arch.
  for (const [width, height, dates] of [
    [320, 740, ["2026-11-02", "2026-04-18", "2026-06-11"]],
    [390, 844, ["2026-11-02", "2026-04-18", "2026-06-11"]],
    [412, 915, ["2026-10-02", "2026-06-11"]],
    [430, 932, ["2026-11-02", "2026-06-12"]],
  ]) {
    await page.setViewportSize({ width, height });
    for (const date of dates) {
      // Opened as today, so the versicle takes the head's spare height.
      await page.clock.setFixedTime(new Date(`${date}T15:56:00-04:00`));
      await openDatedPage(page, `/?date=${date}`);
      const crossing = await page.evaluate(() => {
        const lining = document.querySelector(".home-lining");
        const hairline = getComputedStyle(lining, "::after");
        const probe = document.createElement("div");
        Object.assign(probe.style, { position: "absolute", top: hairline.top, right: hairline.right, bottom: hairline.bottom, left: hairline.left, clipPath: hairline.clipPath, pointerEvents: "auto" });
        lining.append(probe);
        const on = (x, y) => document.elementsFromPoint(x, y).includes(probe);
        // Each line of the day, grown by its clear air, must not reach the hairline.
        const air = 8;
        const crossing = [];
        const words = document.createTreeWalker(document.querySelector(".home-day-head"), NodeFilter.SHOW_TEXT);
        for (let node = words.nextNode(); node; node = words.nextNode()) {
          if (!node.textContent.trim() || !node.parentElement.checkVisibility()) continue;
          // The screen reader's copy of the date is clipped to nothing.
          if (node.parentElement.closest(".sr-only")) continue;
          const range = document.createRange();
          range.selectNodeContents(node);
          for (const line of range.getClientRects()) {
            const [left, right, top] = [line.left - air, line.right + air, line.top - air];
            let touches = false;
            for (let x = left; x <= right && !touches; x += 0.5) touches = on(x, top);
            for (let y = top; y <= line.bottom && !touches; y += 0.5) touches = on(left, y) || on(right, y);
            if (touches) crossing.push(node.textContent.trim());
          }
        }
        probe.remove();
        return crossing;
      });
      expect(crossing, `${width}x${height} ${date}`).toEqual([]);
    }
  }
});

test("a feast's familiar name is set apart in italic and never broken", async ({ page }) => {
  // A break inside it would leave half the parenthesis at a line's end.
  for (const [width, height] of [[320, 740], [390, 844], [430, 932]]) {
    await page.setViewportSize({ width, height });
    await openDatedPage(page, "/?date=2026-11-02");
    const alias = await page.locator(".home .feast-alias").evaluate((node) => ({
      text: node.textContent,
      italic: getComputedStyle(node).fontStyle,
      lines: node.getClientRects().length,
    }));
    expect(alias, `${width}x${height}`).toEqual({ text: "(All Souls\u2019 Day)", italic: "italic", lines: 1 });
  }
  // A name without one is set whole.
  await openDatedPage(page, `/?date=${testDate}`);
  await expect(page.locator(".home .feast-alias")).toHaveCount(0);
});

// One test per text size: nine wide pages each. As one test of 27 page loads it
// ran close to the 30 s budget and timed out on a loaded CI runner.
for (const size of ["small", "default", "large"]) {
  test(`a wide hour's header keeps its links on the brand's line, with none stranded (${size} text)`, async ({ page }) => {
    // The prayer's softened field once reached past the column and, with Large
    // text at the 1000px threshold, past the viewport. About is reached from
    // every wide hour (#927), beside the brand with Ordo and Reminders.
    await page.addInitScript((s) => localStorage.setItem("office-text-size", s), size);
    for (const width of [701, 820, 999, 1000, 1030, 1099, 1100, 1280, 1920]) {
      await page.setViewportSize({ width, height: 900 });
      await openDatedPage(page, `/vespers/${testDate}`);
      const header = await page.evaluate(() => {
        const links = [...document.querySelectorAll(".site-menu nav a")].filter((a) => a.getClientRects().length);
        // Links on one baseline have boxes a pixel or two apart in height
        // (Reminders is set smaller); a new row begins a whole line lower.
        const tops = links.map((a) => a.getBoundingClientRect().top).sort((a, b) => a - b);
        const about = [...document.querySelectorAll(".site-header [data-nav='about']")].filter((a) => a.getClientRects().length);
        const shell = document.querySelector(".site-nav-shell").getBoundingClientRect();
        const brand = document.querySelector(".site-brand").getBoundingClientRect();
        return {
          rows: tops.filter((top, i) => i === 0 || top - tops[i - 1] > 8).length,
          overflow: document.documentElement.scrollWidth - innerWidth,
          about: about.length,
          aboutInside: about.every((a) => a.getBoundingClientRect().right <= shell.right),
          // On the brand's line or the links', never stranded on one of its own.
          aboutPlaced: about.every((a) => [brand, links[0].getBoundingClientRect()].some((r) => Math.abs(a.getBoundingClientRect().bottom - r.bottom) < 8)),
        };
      });
      expect(header.rows, `${width}px ${size} text`).toBe(1);
      expect(header.overflow, `${width}px ${size} text`).toBe(0);
      expect(header.about, `${width}px ${size} text`).toBe(1);
      expect(header.aboutInside, `${width}px ${size} text`).toBe(true);
      expect(header.aboutPlaced, `${width}px ${size} text`).toBe(true);
    }
  });
}

// The room is drawn before the deferred script arrives. A long verse
// and a recovery link that our local clock does not need used to push
// the invitation down for that first frame.
test("home keeps the day and the invitation still while the script loads", { tag: "@webkit" }, async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  const serverDay = await serverTodaySlug(page);
  const positions = () => page.evaluate(() => {
    return [".home-date-link", ".home-prayer-card h2", ".pray-now", ".home-hour-links"].map(selector => {
      const { y, height } = document.querySelector(selector).getBoundingClientRect();
      return [y, height];
    });
  });
  // The server's own day needs the recovery link when viewed from a
  // different local date, including when that copy came from the cache.
  const localDay = serverDay === "2026-12-13" ? "2026-12-14" : "2026-12-13";
  for (const [date, today] of [["2026-12-08", "2026-12-13"], ["2026-12-13", "2026-12-13"], [serverDay, localDay]]) {
    await page.clock.setFixedTime(new Date(`${today}T10:00:00-05:00`));
    let release;
    const ready = new Promise(resolve => { release = resolve; });
    await page.route("**/static/app.js*", async route => { await ready; await route.continue(); });
    await page.goto(`/?date=${date}`, { waitUntil: "commit" });
    await page.locator(".home-crown-tap").waitFor({ state: "attached" });
    // In WebKit, fonts.ready can wait for the load event that the held
    // deferred script prevents. Wait for home's three preloaded faces directly.
    await page.evaluate(async () => {
      await Promise.all([
        document.fonts.load('16px "EB Garamond"'),
        document.fonts.load('italic 16px "EB Garamond"'),
        document.fonts.load('16px "Office Cross"', "✠"),
      ]);
    });
    const before = await positions();
    const recovery = await page.locator(".not-today-notice a").evaluateAll(links => links.map(a => a.getAttribute("href")));
    release();
    expect(recovery, date).toEqual(date === today ? [] : [`/?date=${today}`]);
    await page.waitForLoadState("load");
    await expect(page.locator(".home-hour-links.is-ruled")).toHaveCount(1);
    await page.evaluate(() => document.fonts.ready);
    expect(await positions(), date).toEqual(before);
    await page.unroute("**/static/app.js*");
  }
});

test("home's frieze ends inside both jambs and its controls stay thumb sized", { tag: "@webkit" }, async ({ page }) => {
  for (const [width, height, theme] of [[320, 740, "light"], [390, 844, "dark"], [844, 390, "light"], [820, 1180, "dark"]]) {
    await page.setViewportSize({ width, height });
    await openDatedPage(page, `/?date=${testDate}`, theme);
    const view = await page.evaluate(() => {
      const box = selector => document.querySelector(selector).getBoundingClientRect();
      const hero = box(".home-hero");
      const band = box(".home-prayer-card > h2");
      const lining = box(".home-lining");
      return {
        left: band.left - hero.left, right: hero.right - band.right,
        joint: band.top - lining.bottom,
        targets: [".home-date-link", ".pray-now", ".home-date-nav > summary"].map(selector => box(selector).height),
      };
    });
    const at = `${width}×${height} ${theme}`;
    expect(Math.abs(view.left - view.right), at).toBeLessThan(0.5);
    expect(view.left, at).toBeGreaterThanOrEqual(-0.5);
    expect(view.left, at).toBeLessThan(1.5);
    expect(Math.abs(view.joint), at).toBeLessThan(0.5);
    expect(Math.min(...view.targets), at).toBeGreaterThanOrEqual(43.9);
  }
});

// Home marks the reader's own hour before its first paint, as the theme is
// set: not the server's hour, corrected once the deferred script runs.
test("home marks the device's hour before its script runs", async ({ page }) => {
  await page.clock.setFixedTime(new Date("2026-03-15T10:00:00-04:00"));
  await page.addInitScript(() => localStorage.setItem("office-prayed", JSON.stringify({ "2026-03-15": ["compline"] })));
  let release;
  const ready = new Promise((resolve) => { release = resolve; });
  await page.route("**/static/app.js*", async (route) => { await ready; await route.continue(); });
  await page.goto(`/?date=${testDate}`, { waitUntil: "commit" });
  await expect(page.locator(".pray-now-label")).toHaveText("Pray Terce");
  await expect(page.locator(".pray-now")).toHaveAttribute("href", `/terce/${testDate}`);
  // The gloss is the hour's from the first paint, so the tablet never grows when app.js comes.
  await expect(page.locator(".pray-now-gloss")).toHaveText("Mid-morning prayer");
  await expect(page.locator(".pray-now-gloss")).toBeVisible();
  await expect(page.locator('.home-hour-link[aria-current="time"]')).toHaveAttribute("data-hour", "terce");
  await expect(page.locator(".home-hour-link.is-current")).toHaveCount(1);
  // A future Compline mark must not darken even the first paint at Terce.
  await expect(page.locator("html")).not.toHaveAttribute("data-after-compline", "");
  release();
  await page.waitForLoadState("load");
  await expect(page.locator(".pray-now-label")).toHaveText("Pray Terce");
  await page.unroute("**/static/app.js*");
});

// The wall first's held layers, in style.css's order: the wall's field, the
// lining, the cross, the stars' host, the invitation's wash, the ruled lines.
async function heldLayers(page) {
  return page.evaluate(() => {
    const opacity = (selector, pseudo) => getComputedStyle(document.querySelector(selector), pseudo).opacity;
    return [opacity("body", "::before"), opacity(".home-lining"), opacity(".home-crown"), opacity(".home-vault-stars"), opacity(".pray-now", "::before"), opacity(".home-rules")];
  });
}

// The wall first (style.css): on a fresh arrival home's paint is held until
// all of it is to hand and then laid as one coat. The words never wait, the
// CSS rules the pen replaces stand down meanwhile so no line is seen twice, and
// a page turn from another of the Office's pages holds nothing.
test("home's paint is laid as one coat on a fresh arrival, and never held on a page turn", async ({ page }) => {
  let script, wash;
  const scriptGoes = new Promise((resolve) => { script = resolve; });
  const washComes = new Promise((resolve) => { wash = resolve; });
  await page.route("**/static/app.js*", async (route) => { await scriptGoes; await route.continue(); });
  await page.route("**/static/tablet.webp*", async (route) => { await washComes; await route.continue(); });
  // Hold layout.html's 6s hang-failsafe while this test deliberately holds
  // app.js (the failsafe itself is covered by the hang test below), so a slow
  // parallel runner cannot release wall-first before the held read runs (#985).
  await page.addInitScript(() => {
    const realSetTimeout = window.setTimeout;
    window.setTimeout = function (fn, delay, ...rest) {
      if (delay === 6000 && !window.officeWallFirst) return 0;
      return realSetTimeout.call(this, fn, delay, ...rest);
    };
  });
  await page.goto(`/?date=${testDate}`, { waitUntil: "commit" });
  const root = page.locator("html");
  await expect(page.locator("#home-date-heading")).toBeVisible();
  await expect(root).toHaveClass(/\bwall-first\b/);
  // Read the held rules atomically with wall-first still on <html>, polling in
  // case .pray-now's border-color transition is still settling under load.
  await expect.poll(() => page.evaluate(() => {
    const prayNow = document.querySelector(".pray-now");
    const heading = document.querySelector(".home-prayer-card h2");
    if (!prayNow || !heading) return null;
    return [
      document.documentElement.classList.contains("wall-first"),
      getComputedStyle(prayNow).borderTopColor,
      getComputedStyle(prayNow, "::after").content,
      getComputedStyle(heading).boxShadow,
    ];
  })).toEqual([true, "rgba(0, 0, 0, 0)", "none", "none"]);
  const paint = () => heldLayers(page);
  script();
  await expect(page.locator(".home-hour-links.is-ruled")).toHaveCount(1);
  expect(await paint()).toEqual(["0", "0", "0", "0", "0", "0"]);
  // app.js has taken the wall over (it says so on window) and holds it for the wash.
  await page.waitForFunction(() => window.officeWallFirst === true);
  await expect(root).toHaveClass(/\bwall-first\b/);
  wash();
  await expect(root).not.toHaveClass(/\bwall-first\b/);
  await expect.poll(paint).toEqual(["1", "1", "1", "1", "1", "1"]);
  await expect(root).not.toHaveClass(/\bwall-coat\b/);
  await page.unroute("**/static/app.js*");
  await page.unroute("**/static/tablet.webp*");

  await page.addInitScript(() => {
    document.addEventListener("readystatechange", () => {
      if (document.readyState === "interactive") window.heldOnArrival = document.documentElement.classList.contains("wall-first");
    });
  });
  await page.goto("/about");
  await page.locator(".site-brand").click();
  await page.waitForURL((url) => url.pathname === "/");
  expect(await page.evaluate(() => window.heldOnArrival)).toBe(false);
});

// The hold wins over every look's own figure for its layers: a black day by
// night sets the cross at 0,6,0. Each layer comes in on the coat's beat.
test("home's paint is held whole on a black day by night, and every layer comes in on the coat", { tag: "@webkit" }, async ({ page }) => {
  await page.emulateMedia({ colorScheme: "dark" });
  let wash;
  const washComes = new Promise((resolve) => { wash = resolve; });
  await page.route("**/static/tablet.webp*", async (route) => { await washComes; await route.continue(); });
  await page.goto("/?date=2026-11-02", { waitUntil: "domcontentloaded" });
  await expect(page.locator(".home-hero.day-color-black")).toHaveCount(1);
  await expect(page.locator("html")).toHaveClass(/\bwall-first\b/);
  await expect(page.locator(".home-hour-links.is-ruled")).toHaveCount(1);
  expect(await heldLayers(page)).toEqual(["0", "0", "0", "0", "0", "0"]);
  // The coat is off only once it is laid: a busy WebKit starts a transition
  // at its next frame, later than the tempo, and the cross was still at 0
  // when the class went. Here the cross's coat runs well past its tempo.
  const late = await page.addStyleTag({ content: ":root.wall-coat body.page-home .home-crown { transition-duration: 1.5s !important; }" });
  wash();
  await expect(page.locator("html")).not.toHaveClass(/\bwall-(first|coat)\b/);
  expect((await heldLayers(page))[2]).toBe("1");
  await late.evaluate((tag) => tag.remove());
  await page.unroute("**/static/tablet.webp*");
  const beats = await page.evaluate(() => {
    document.documentElement.classList.add("wall-coat");
    const beat = (selector, pseudo) => {
      const cs = getComputedStyle(document.querySelector(selector), pseudo);
      return `${cs.transitionProperty} ${cs.transitionDuration}`;
    };
    const all = [beat("body", "::before"), beat(".home-lining"), beat(".home-crown"), beat(".home-vault-stars"), beat(".pray-now", "::before"), beat(".home-rules")];
    document.documentElement.classList.remove("wall-coat");
    return all;
  });
  expect(beats).toEqual(Array(6).fill("opacity 0.24s"));
});

// A script that never answers holds load, and app.js never takes the paint
// over: the pre-paint script lets it go by itself.
test("home's paint is let go when app.js hangs", async ({ page }) => {
  await page.route("**/static/app.js*", () => {});
  await page.goto(`/?date=${testDate}`, { waitUntil: "commit" });
  await expect(page.locator("#home-date-heading")).toBeVisible();
  await expect(page.locator("html")).toHaveClass(/\bwall-first\b/);
  await expect(page.locator("html")).not.toHaveClass(/\bwall-first\b/, { timeout: 9000 });
  // Without app.js nothing is ruled by hand: the CSS rules stand again.
  expect(await page.locator(".home-crown").evaluate((el) => getComputedStyle(el).opacity)).toBe("1");
  expect(await page.locator(".pray-now").evaluate((el) => getComputedStyle(el).borderTopColor)).not.toBe("rgba(0, 0, 0, 0)");
});

// A press is seen: a tap marks the control at once, and one that opens a page
// keeps the mark until the page goes; an ordo row is pressed as one control.
// Reported from the page, which is leaving when the mark matters.
test("a tapped ordo row and a tapped hour show their press at once", async ({ browser }) => {
  const context = await browser.newContext({ viewport: { width: 390, height: 844 }, hasTouch: true });
  const page = await context.newPage();
  const seen = [];
  await page.exposeFunction("reportPress", (note) => seen.push(note));
  await page.goto("/calendar/2026/09");
  await page.evaluate(() => {
    new MutationObserver((records) => records.forEach((r) => {
      if (r.target.classList.contains("is-pressed")) window.reportPress(r.target.id || r.target.className);
    })).observe(document.body, { subtree: true, attributes: true, attributeFilter: ["class"] });
  });
  const row = page.locator("#d-2026-09-20");
  await row.scrollIntoViewIfNeeded();
  // The row's date leads to the day; the rest of the row opens its details.
  const box = await row.locator(".day-mobile-date").boundingBox();
  await page.touchscreen.tap(box.x + box.width / 2, box.y + box.height / 2);
  await page.waitForURL(/\?date=2026-09-20/);
  expect(seen).toContain("d-2026-09-20");
  // After app.js's own listener: keep the page, and say how the hour stood.
  await page.evaluate(() => document.addEventListener("click", (e) => {
    const link = e.target.closest(".home-hour-link");
    if (!link) return;
    e.preventDefault();
    window.reportPress((link.classList.contains("is-pressed") ? "pressed " : "plain ") + getComputedStyle(link).transitionDuration);
  }));
  seen.length = 0;
  await page.locator(".home-hour-link[data-hour='vespers']").tap();
  await expect.poll(() => seen.find((note) => note.startsWith("pressed") || note.startsWith("plain"))).toMatch(/^pressed 0s/);
  await context.close();
});

test("a link chosen in the open phone menu puts the menu away before the page goes", { tag: "@webkit" }, async ({ page }) => {
  await page.goto(`/vespers/${testDate}`);
  await page.getByText("Menu", { exact: true }).click();
  await expect(page.locator(".site-menu-panel")).toBeVisible();
  const seen = [];
  await page.exposeFunction("reportMenu", (note) => seen.push(note));
  await page.evaluate(() => document.addEventListener("click", () => {
    window.reportMenu(getComputedStyle(document.querySelector(".site-menu-panel")).display);
  }));
  await page.locator('.site-menu nav a[data-nav="calendar"]').click();
  await page.waitForURL(/\/calendar/);
  expect(seen).toEqual(["none"]);
});

test("the brand on today's home stays put", async ({ page, baseURL }) => {
  // Today's home is the server's (its clock is fixed); the browser keeps the same day.
  await page.clock.setFixedTime(SERVER_NOW);
  // The server's today is the reader's zone's, as a returning reader's
  // cookie names it; without it, between midnight in UTC and midnight in
  // New York the server's home is tomorrow's and not the browser's today.
  await page.context().addCookies([{ name: "tz", value: "America/New_York", url: baseURL }]);
  await page.goto("/");
  await expect(page.locator(".site-brand")).toHaveAttribute("aria-current", "page");
  let navigations = 0;
  page.on("framenavigated", () => { navigations += 1; });
  // app.js's document listener cancels the link's own navigation: a window
  // listener, heard after it, sees whether it did.
  await page.evaluate(() => {
    window.brandClick = new Promise((resolve) => addEventListener("click", (e) => resolve(e.defaultPrevented), { once: true }));
  });
  await page.locator(".site-brand").click();
  expect(await page.evaluate(() => window.brandClick)).toBe(true);
  expect(navigations).toBe(0);
});

// A day asked for comes to rest with the day before it in view under the
// pinned month heading, and its gold lets go once the reader scrolls. The
// second day is asked for in place (the same page, a new #d-…): the browser's
// own scroll brings it to rest, and it is read there too, at the hashchange
// (heard before app.js's), so nothing after it may be what puts it right.
test("the ordo shows the day before a day asked for, and lets the asked day go", { tag: "@webkit" }, async ({ page }) => {
  await page.addInitScript(() => addEventListener("hashchange", () => {
    const day = document.getElementById(location.hash.slice(1));
    window.landed = {
      heading: day.closest(".month").querySelector("h2").getBoundingClientRect().bottom,
      before: day.previousElementSibling.getBoundingClientRect().top,
      ground: getComputedStyle(day.lastElementChild).backgroundColor,
    };
  }));
  for (const [width, day, before] of [[390, "14", "13"], [1280, "22", "21"]]) {
    await page.setViewportSize({ width, height: 900 });
    // The new width laid out, as it is long before a reader asks for a day.
    await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
    await page.goto(`/calendar/2026/09#d-2026-09-${day}`);
    await page.evaluate(() => document.fonts.ready);
    const place = await page.evaluate(([day, before]) => ({
      heading: document.getElementById(`d-2026-09-${day}`).closest(".month").querySelector("h2").getBoundingClientRect().bottom,
      before: document.getElementById(`d-2026-09-${before}`).getBoundingClientRect().top,
    }), [day, before]);
    expect(place.before, `${width}px`).toBeGreaterThanOrEqual(place.heading - 2);
    if (day === "22") {
      await expect.poll(() => page.evaluate(() => window.landed)).toBeTruthy();
      const landed = await page.evaluate(() => window.landed);
      expect(landed.before, `${width}px, as the browser landed`).toBeGreaterThanOrEqual(landed.heading - 2);
      expect(landed.ground, "gold as the browser landed").not.toBe("rgba(0, 0, 0, 0)");
    }
    const ground = () => page.locator(`#d-2026-09-${day} > td`).last().evaluate((td) => getComputedStyle(td).backgroundColor);
    expect(await ground()).not.toBe("rgba(0, 0, 0, 0)");
    // The reader's own scroll (mobile WebKit has no wheel to send).
    await page.evaluate(() => { window.dispatchEvent(new WheelEvent("wheel", { deltaY: 240 })); window.scrollBy(0, 240); });
    await expect.poll(ground).toBe("rgba(0, 0, 0, 0)");
  }
});

// Through the wall: a page turn is Tempo's turn, the old page gone in 90ms
// before the next comes up in 210ms, so two pages are never seen at once;
// the beam stands where both pages show it, and goes with its page where the
// reader had scrolled it away. Reduced motion is a cut.
test("a page turn goes through the wall, and the beam stands where both pages show it", { tag: "@webkit" }, async ({ page }) => {
  await page.addInitScript(() => addEventListener("pagereveal", (e) => {
    if (!e.viewTransition) { sessionStorage.setItem("turn", "none"); return; }
    e.viewTransition.ready.then(() => {
      const turn = document.getAnimations().map((a) => {
        const t = a.effect.getTiming();
        return `${a.effect.pseudoElement} ${a.animationName} ${t.duration}/${t.delay}`;
      }).sort();
      // The last page's beam, under the new one: it must not be drawn (#926).
      sessionStorage.setItem("old-beam", getComputedStyle(document.documentElement, "::view-transition-old(site-header)").display);
      sessionStorage.setItem("turn", JSON.stringify(turn));
    });
  }));
  const turn = async () => {
    await expect.poll(() => page.evaluate(() => sessionStorage.getItem("turn"))).not.toBeNull();
    const seen = await page.evaluate(() => sessionStorage.getItem("turn"));
    await page.evaluate(() => sessionStorage.removeItem("turn"));
    return seen === "none" ? null : JSON.parse(seen);
  };
  await page.goto(`/?date=${testDate}`);
  await page.evaluate(() => sessionStorage.removeItem("turn"));
  await page.locator(".home-hour-link[data-hour='vespers']").click();
  await page.waitForURL(/\/vespers\//);
  const fromHome = await turn();
  // An engine without cross-document view transitions cuts, as before.
  test.skip(fromHome === null, "no cross-document view transitions in this engine");
  expect(fromHome).toContain("::view-transition-old(root) vt-leave 90/0");
  expect(fromHome).toContain("::view-transition-new(root) vt-arrive 210/90");
  // The beam was in view on both pages: held, so it neither fades nor moves,
  // and only the new page's is drawn: the old one, left standing over it,
  // set every word of the header twice a pixel apart until the turn ended.
  expect(fromHome.filter((a) => a.includes("(site-header)")), JSON.stringify(fromHome)).toEqual([]);
  expect(await page.evaluate(() => sessionStorage.getItem("old-beam"))).toBe("none");
  // At the foot of a long hour the beam is out of sight: it comes up with the next page.
  await page.locator("a.next-hour").scrollIntoViewIfNeeded();
  await expect.poll(() => page.locator(".site-header").evaluate((el) => el.getBoundingClientRect().bottom)).toBeLessThanOrEqual(0);
  await page.locator("a.next-hour").click();
  await page.waitForURL(/\/compline\//);
  expect(await turn()).toContain("::view-transition-new(site-header) vt-arrive 210/90");
});

test("under reduced motion a page turn is a cut", async ({ browser }) => {
  const context = await browser.newContext({ reducedMotion: "reduce", viewport: { width: 390, height: 844 } });
  const page = await context.newPage();
  await page.addInitScript(() => addEventListener("pagereveal", (e) => sessionStorage.setItem("turn", e.viewTransition ? "turn" : "cut")));
  await page.goto(`/?date=${testDate}`);
  await page.locator(".home-hour-link[data-hour='vespers']").click();
  await page.waitForURL(/\/vespers\//);
  await expect.poll(() => page.evaluate(() => sessionStorage.getItem("turn"))).toBe("cut");
  await context.close();
});

// Light under the finger: a pressed hour lies under home's pool of light, the
// hour that is now deepens its pool and its words withdraw; bare words dim; a
// pressed ordo row is lit, and its rail runs the row's height. No hover pool.
test("a pressed row takes the pool of light and bare words dim", { tag: "@webkit" }, async ({ page }) => {
  await page.clock.setFixedTime(new Date("2026-03-15T12:30:00-04:00"));
  await page.goto(`/?date=${testDate}`);
  const pool = (hour) => page.locator(`.home-hour-link[data-hour='${hour}']`).evaluate((el) => getComputedStyle(el, "::after").opacity);
  const press = (selector, on) => page.locator(selector).first().evaluate((el, on) => el.classList.toggle("is-pressed", on), on);
  // The server lights the hour by the runner's real clock and the page's script
  // moves the light to the fixed clock's Sext, so the pools may still be fading
  // (--tempo-touch-out) when the page has loaded: wait for them to rest.
  await expect.poll(() => pool("vespers")).toBe("0");
  await expect.poll(() => pool("sext")).toBe("1");
  await press(".home-hour-link[data-hour='vespers']", true);
  expect(await pool("vespers")).toBe("0.7");
  await press(".home-hour-link[data-hour='vespers']", false);
  await press(".home-hour-link[data-hour='sext']", true);
  expect(await page.locator(".home-hour-link[data-hour='sext'] .home-hour-link-name").evaluate((el) => getComputedStyle(el).opacity)).toBe("0.7");
  await press(".home-hour-link[data-hour='sext']", false);
  // The tablet's inner rule (the hand-ruled day course, or the CSS rule before it is ruled) takes
  // the accent, and its wash deepens.
  const tablet = () => page.locator(".pray-now").evaluate((el) => {
    const day = el.querySelector(".home-rules .r-day");
    return {
      rule: day ? getComputedStyle(day).fill : getComputedStyle(el, "::after").borderTopColor,
      wash: getComputedStyle(el, "::before").backgroundColor,
    };
  });
  const atRest = await tablet();
  await press(".pray-now", true);
  const pressed = await tablet();
  expect(pressed.rule).not.toBe(atRest.rule);
  expect(pressed.wash).not.toBe(atRest.wash);
  await press(".pray-now", false);
  await press(".home-introduction, .home-date-nav > summary", true);
  expect(await page.locator(".home-introduction, .home-date-nav > summary").first().evaluate((el) => getComputedStyle(el).opacity)).toBe("0.7");
  // Released, the light goes over Tempo's touch: 200ms.
  expect(await page.locator(".home-hour-link[data-hour='vespers']").evaluate((el) => getComputedStyle(el, "::after").transitionDuration.split(",")[0].trim())).toBe("0.2s");

  await page.goto("/calendar/2026/09");
  const row = page.locator("#d-2026-09-20");
  await row.scrollIntoViewIfNeeded();
  await row.evaluate((el) => el.classList.add("is-pressed"));
  expect(await row.evaluate((el) => getComputedStyle(el, "::after").opacity)).toBe("1");
  // The rail runs the row's height inside its rule (it grows there over 120ms).
  await expect.poll(() => row.evaluate((el) => Math.abs(parseFloat(getComputedStyle(el, "::before").height) - el.clientHeight))).toBeLessThan(0.5);
});

// Rose Sundays (Gaudete, Laetare, #1106): warm rose-tinted plaster beneath Nave's
// arch and a faint rose light beneath Apse's vault, without touching neighboring
// days or ordinary violet Sundays and keeping AA text contrast on crowded days.
test("home tints the plaster on Gaudete and Laetare Sundays in Nave and Apse without hurting contrast", { tag: "@webkit" }, async ({ page }) => {
  const sample = async (date, theme, width) => {
    await page.setViewportSize({ width, height: width > 700 ? 900 : 844 });
    const tz = date.startsWith("2026-12") ? "-05:00" : "-04:00";
    await page.clock.setFixedTime(new Date(`${date}T10:00:00${tz}`));
    await openDatedPage(page, `/?date=${date}`, theme);
    return page.evaluate(() => {
      const hero = document.querySelector(".home-hero");
      const heroStyle = getComputedStyle(hero);
      const bodyStyle = getComputedStyle(document.body);
      const rgb = (color) => {
        const ctx = document.createElement("canvas").getContext("2d");
        ctx.fillStyle = color;
        const m = ctx.fillStyle.match(/^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i);
        if (!m) throw new Error(`Expected opaque hex color from ${JSON.stringify(color)}, got ${JSON.stringify(ctx.fillStyle)}`);
        return [parseInt(m[1], 16), parseInt(m[2], 16), parseInt(m[3], 16)];
      };
      const lum = ([r, g, b]) => {
        const lin = (c) => {
          const s = c / 255;
          return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
        };
        return 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);
      };
      const ratio = (fg, bg) => {
        const l1 = lum(fg), l2 = lum(bg);
        return (Math.max(l1, l2) + 0.05) / (Math.min(l1, l2) + 0.05);
      };
      const colorOf = (sel) => {
        const el = document.querySelector(sel);
        if (!el) return null;
        const m = getComputedStyle(el).color.match(/\d+/g);
        return m ? m.slice(0, 3).map(Number) : null;
      };
      const isDark =
        document.documentElement.getAttribute("data-theme") === "dark" ||
        (document.documentElement.getAttribute("data-theme") !== "light" && window.matchMedia("(prefers-color-scheme: dark)").matches);
      const bgToken = isDark
        ? heroStyle.getPropertyValue("--sky-low").trim()
        : heroStyle.getPropertyValue("--niche-ground").trim() || heroStyle.getPropertyValue("--surface").trim();
      const bg = rgb(bgToken);
      return {
        isRose: hero.classList.contains("day-color-rose"),
        nicheGround: heroStyle.getPropertyValue("--niche-ground").trim(),
        nicheWarm: heroStyle.getPropertyValue("--niche-warm").trim(),
        panelGlow: heroStyle.getPropertyValue("--panel-glow").trim(),
        nicheNightGlow: heroStyle.getPropertyValue("--niche-night-glow").trim(),
        sky: heroStyle.getPropertyValue("--sky").trim(),
        skyLow: heroStyle.getPropertyValue("--sky-low").trim(),
        chapelPool: bodyStyle.getPropertyValue("--chapel-pool").trim(),
        contrasts: {
          date: ratio(colorOf(".home h1"), bg),
          weekday: ratio(colorOf(".home-date-weekday"), bg),
          feast: ratio(colorOf(".home .feast"), bg),
          octave: colorOf(".home .octave-note") ? ratio(colorOf(".home .octave-note"), bg) : null,
          fast: colorOf(".home .penitential-badge") ? ratio(colorOf(".home .penitential-badge"), bg) : null,
          also: colorOf(".home .commemorations-label") ? ratio(colorOf(".home .commemorations-label"), bg) : null,
        },
      };
    });
  };

  // Nave: phone and wide desktop.
  for (const width of [390, 1280]) {
    const gaudete = await sample("2026-12-13", "light", width);
    const laetare = await sample("2026-03-22", "light", width);
    const saturday = await sample("2026-12-12", "light", width);
    const advent2 = await sample("2026-12-06", "light", width);
    const lent3 = await sample("2026-03-15", "light", width);
    expect(gaudete.isRose).toBe(true);
    expect(laetare.isRose).toBe(true);
    expect(saturday.isRose).toBe(false);
    expect(advent2.isRose).toBe(false);
    expect(lent3.isRose).toBe(false);
    expect(gaudete.nicheGround).toBe("#f7eae1");
    expect(laetare.nicheGround).toBe("#f7eae1");
    expect(saturday.nicheGround).toBe("");
    expect(advent2.nicheGround).toBe("");
    expect(gaudete.nicheWarm).not.toBe(advent2.nicheWarm);
    expect(gaudete.chapelPool).not.toBe(advent2.chapelPool);
    for (const [dayName, data] of [["Gaudete", gaudete], ["Laetare", laetare]]) {
      for (const [label, c] of Object.entries(data.contrasts)) {
        if (c !== null) expect(c, `Nave ${width}px ${dayName} ${label}`).toBeGreaterThanOrEqual(4.5);
      }
    }
  }

  // Apse: phone and wide desktop.
  for (const width of [390, 1280]) {
    const gaudete = await sample("2026-12-13", "dark", width);
    const laetare = await sample("2026-03-22", "dark", width);
    const advent2 = await sample("2026-12-06", "dark", width);
    expect(gaudete.skyLow).toBe("#443b45");
    expect(laetare.skyLow).toBe("#443b45");
    expect(advent2.skyLow).toBe("#2f474d");
    expect(gaudete.panelGlow).not.toBe(advent2.panelGlow);
    expect(gaudete.nicheNightGlow).not.toBe("");
    expect(gaudete.chapelPool).not.toBe(advent2.chapelPool);
    for (const [dayName, data] of [["Gaudete", gaudete], ["Laetare", laetare]]) {
      for (const [label, c] of Object.entries(data.contrasts)) {
        if (c !== null) expect(c, `Apse ${width}px ${dayName} ${label}`).toBeGreaterThanOrEqual(4.5);
      }
    }
  }

  // Device dark scheme under Default theme exercises the @media (prefers-color-scheme: dark) rules.
  await page.emulateMedia({ colorScheme: "dark" });
  const defaultDarkGaudete = await sample("2026-12-13", "default", 390);
  expect(defaultDarkGaudete.skyLow).toBe("#443b45");
  await page.emulateMedia({ colorScheme: "light" });
});

// Apse after Compline (#1110): once Compline is marked prayed, Apse on Home settles
// into a deeper blue for the rest of that night (including 00:00–01:59 across
// midnight) and restores its usual light at 02:00 Lauds. Merely opening Compline
// changes nothing; stars stay clear; Nave, Triduum, and unrelated dates keep their rules.
test("Apse settles into a deeper blue after Compline until Lauds and leaves Nave and other days alone", { tag: "@webkit" }, async ({ page }) => {
  const readState = () =>
    page.evaluate(() => {
      const root = getComputedStyle(document.documentElement);
      const hero = document.querySelector(".home-hero");
      const heroStyle = getComputedStyle(hero);
      const stars = document.querySelector(".home-stars");
      const darkMeta = document.querySelector('meta[name="theme-color"][media*="dark"]');
      return {
        settled: document.documentElement.hasAttribute("data-after-compline"),
        bg: root.getPropertyValue("--bg").trim(),
        sky: heroStyle.getPropertyValue("--sky").trim(),
        skyLow: heroStyle.getPropertyValue("--sky-low").trim(),
        archGround: heroStyle.getPropertyValue("--arch-ground").trim(),
        tabletWash: heroStyle.getPropertyValue("--tablet-wash").trim(),
        chapelPool: getComputedStyle(document.body).getPropertyValue("--chapel-pool").trim(),
        themeColorDark: darkMeta ? darkMeta.getAttribute("content") : null,
        starsDisplay: stars ? getComputedStyle(stars).display : null,
        starsOpacity: stars ? parseFloat(getComputedStyle(stars).opacity) : null,
        hourLinks: document.querySelectorAll(".home-hour-link[href]").length,
      };
    });

  // Opening Compline without praying it leaves Home unchanged.
  await page.clock.install({ time: new Date("2026-10-07T21:00:00-04:00") });
  await openDatedPage(page, "/compline/2026-10-07", "dark");
  await openDatedPage(page, "/?date=2026-10-07", "dark");
  const before = await readState();
  expect(before.settled).toBe(false);
  expect(before.bg).toBe("#121c28");
  expect(before.skyLow).toBe("#2f474d");
  expect(before.archGround).toBe("#192436");
  expect(before.themeColorDark).toBe("#121c28");

  // Once Compline is marked prayed, Apse settles on phone and desktop while keeping stars clear and every hour reachable.
  await page.evaluate(() => localStorage.setItem("office-prayed", JSON.stringify({ "2026-10-07": ["compline"] })));
  await page.reload();
  await expect(page.locator(".home-stars")).toHaveCount(1);
  const after = await readState();
  expect(after.settled).toBe(true);
  expect(after.bg).toBe("#0d1522");
  expect(after.sky).toBe("#172536");
  expect(after.skyLow).toBe("#1e3142");
  expect(after.archGround).toBe("#131d2d");
  expect(after.themeColorDark).toBe("#0d1522");
  expect(after.starsDisplay).not.toBe("none");
  expect(after.starsOpacity).toBeGreaterThan(0);
  expect(after.hourLinks).toBe(7);

  // Desktop wide layout also settles its chapel pool and plaster.
  await page.setViewportSize({ width: 1280, height: 900 });
  const afterDesk = await readState();
  expect(afterDesk.settled).toBe(true);
  expect(afterDesk.chapelPool).not.toBe(before.chapelPool);
  await page.setViewportSize({ width: 390, height: 844 });

  // Default theme with dark OS scheme also settles via @media (prefers-color-scheme: dark).
  await page.emulateMedia({ colorScheme: "dark" });
  await openDatedPage(page, "/?date=2026-10-07", "default");
  const defaultDark = await readState();
  expect(defaultDark.settled).toBe(true);
  expect(defaultDark.bg).toBe("#0d1522");
  expect(defaultDark.skyLow).toBe("#1e3142");
  expect(defaultDark.themeColorDark).toBe("#0d1522");
  await page.emulateMedia({ colorScheme: "light" });

  // Unrelated calendar dates are untouched even on a settled night.
  await openDatedPage(page, "/?date=2026-10-06", "dark");
  expect((await readState()).settled).toBe(false);
  await openDatedPage(page, "/?date=2026-10-09", "dark");
  expect((await readState()).settled).toBe(false);

  // Nave is untouched even when Compline has been prayed.
  await openDatedPage(page, "/?date=2026-10-07", "dark");
  await choosePreference(page, "Nave");
  // The theme changes after the wall fades, which can outlast the menu closing.
  await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
  const naveAfter = await readState();
  expect(naveAfter.bg).toBe("#faf3e9");
  expect(naveAfter.archGround).toBe("#f6eddf");
  expect(naveAfter.themeColorDark).toBe("#faf3e9");
  await choosePreference(page, "Apse");
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  expect((await readState()).bg).toBe("#0d1522");

  // Across midnight (00:30): both the new calendar day's home and yesterday's tab stay settled.
  await page.clock.setSystemTime(new Date("2026-10-08T00:30:00-04:00"));
  await openDatedPage(page, "/?date=2026-10-08", "dark");
  expect((await readState()).settled).toBe(true);
  await openDatedPage(page, "/?date=2026-10-07", "dark");
  expect((await readState()).settled).toBe(true);

  // Lauds restores the usual light even if the reader has already prayed both days' Compline.
  await page.evaluate(() => localStorage.setItem("office-prayed", JSON.stringify({
    "2026-10-07": ["compline"], "2026-10-08": ["compline"],
  })));
  await page.clock.setSystemTime(new Date("2026-10-08T01:59:00-04:00"));
  await openDatedPage(page, "/?date=2026-10-08", "dark");
  expect((await readState()).settled).toBe(true);
  await page.clock.fastForward("02:00");
  await expect(page.locator(".pray-now-label")).toHaveText("Pray Lauds");
  await expect(page.locator('.home-hour-link[data-hour="compline"]')).toHaveClass(/is-prayed/);
  await expect.poll(async () => (await readState()).settled).toBe(false);
  expect((await readState()).bg).toBe("#121c28");
  expect((await readState()).skyLow).toBe("#2f474d");
  expect((await readState()).themeColorDark).toBe("#121c28");

  // Triduum (Good Friday) keeps stars hidden and tablet wash transparent while settling the night.
  await page.clock.setSystemTime(new Date("2026-04-10T21:00:00-04:00"));
  await page.evaluate(() => localStorage.setItem("office-prayed", JSON.stringify({ "2026-04-10": ["compline"] })));
  await openDatedPage(page, "/?date=2026-04-10", "dark");
  await expect(page.locator(".home-stars")).toHaveCount(1);
  const triduum = await readState();
  expect(triduum.settled).toBe(true);
  expect(triduum.bg).toBe("#0d1522");
  expect(triduum.starsDisplay).toBe("none");
  expect(triduum.tabletWash).toBe("transparent");

  // Rose Sunday + after Compline combines the settled night with a softened rose horizon.
  await page.clock.setSystemTime(new Date("2026-12-13T21:00:00-05:00"));
  await page.evaluate(() => localStorage.setItem("office-prayed", JSON.stringify({ "2026-12-13": ["compline"] })));
  await openDatedPage(page, "/?date=2026-12-13", "dark");
  const roseNight = await readState();
  expect(roseNight.settled).toBe(true);
  expect(roseNight.skyLow).toBe("#302a3b");
});
