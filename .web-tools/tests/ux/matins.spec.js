import { expect, test } from "@playwright/test";
import { openDatedPage } from "../helpers.js";

const advent = "/preview/matins/2026-11-29";

test("Matins offers just this day's sections, including with an explicit prayer form", { tag: "@webkit" }, async ({ page }) => {
  await openDatedPage(page, advent + "?form=priest");
  const summary = page.locator(".matins-sections > summary");
  const index = page.getByRole("navigation", { name: "Jump to section" });
  await expect(index).toBeHidden();
  await summary.press("Enter");
  const links = index.getByRole("link");
  const headings = page.locator(".elements > h2:not(.session-prayers-heading)");
  await expect(links).toHaveText(await headings.allTextContents());
  await expect(page.locator(".hour-scroll-tick")).toHaveCount(await headings.count());

  const second = index.getByRole("link", { name: "Second Nocturn" });
  await second.press("Escape");
  await expect(summary).toBeFocused();
  await summary.press("Enter");
  await second.press("Enter");
  await expect(index).toBeHidden();
  const target = headings.filter({ hasText: "Second Nocturn" });
  await expect(target).toBeFocused();
  await expect(target).toBeInViewport({ ratio: 1 });
  expect((await target.boundingBox()).y).toBeGreaterThan(4);

  await openDatedPage(page, "/preview/matins/2026-04-10");
  await summary.click();
  await expect(links).toHaveText(["Tenebrae", "First Nocturn", "Second Nocturn", "Third Nocturn", "Collect"]);
  await expect(page.locator(".matins-lauds-shortcut")).toHaveCount(0);
});

test("Matins gives each section its own touch target inside the Christmas frame", { tag: "@webkit" }, async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem("office-text-size", "large"));
  await openDatedPage(page, "/preview/matins/2026-12-25", "dark");
  await page.locator(".matins-sections > summary").click();
  for (const width of [320, 390, 1024]) {
    await page.setViewportSize({ width, height: 844 });
    // Even when the title needs two lines, its caret stays with the words.
    const lines = await page.locator(".session-prayers > summary").first().evaluate(el => {
      const style = getComputedStyle(el);
      return (el.getBoundingClientRect().height - parseFloat(style.paddingTop) - parseFloat(style.paddingBottom)) / parseFloat(style.lineHeight);
    });
    expect(lines).toBeLessThan(2.1);
    const boxes = await page.locator(".hour-context-controls summary:visible, .matins-jump-nav a, .matins-view-link").evaluateAll(
      els => els.map(el => el.getBoundingClientRect().toJSON()),
    );
    expect(boxes.length).toBeGreaterThan(9);
    for (const [i, box] of boxes.entries()) {
      expect(box.height).toBeGreaterThanOrEqual(44);
      expect(box.left).toBeGreaterThanOrEqual(0);
      expect(box.right).toBeLessThanOrEqual(width);
      for (const other of boxes.slice(0, i)) {
        expect(box.left >= other.right || box.right <= other.left || box.top >= other.bottom || box.bottom <= other.top).toBe(true);
      }
    }
  }
  await page.emulateMedia({ media: "print" });
  await expect(page.locator(".matins-sections summary")).toBeHidden();
  await expect(page.locator(".matins-lauds-shortcut a")).toBeHidden();
  await expect(page.locator(".lesson-heading").first()).toBeVisible();
});

test("a reader can resume at the Final Antiphon or go from the Collect straight into Lauds", { tag: "@webkit" }, async ({ page }) => {
  await openDatedPage(page, advent + "?form=deacon");
  const antiphon = page.locator(".elements > h2", { hasText: "Final Antiphon" });
  await antiphon.evaluate(el => window.scrollBy(0, el.getBoundingClientRect().top - 50));
  await page.reload();
  await page.evaluate(() => document.fonts.ready);
  await expect.poll(async () => Math.abs((await antiphon.boundingBox()).y - 50)).toBeLessThan(2);

  await expect(page.locator(".next-hour")).toHaveAttribute("href", "/lauds/2026-11-29?form=deacon");
  await expect(page.locator(".matins-lauds-shortcut + .rubric")).toContainText("If Matins is separated from Lauds");
  await page.getByRole("link", { name: "Continue with Lauds" }).click();
  await expect(page).toHaveURL(/\/lauds\/2026-11-29\?form=deacon#lauds-opening$/);
  await expect(page.locator("#lauds-opening")).toBeInViewport({ ratio: 1 });
  await expect(page.locator("#lauds-opening + *")).toContainText("make speed to save me");
});

test("Matins keeps sermon credits with their readings and sets a new response a stanza apart", async ({ page }) => {
  await openDatedPage(page, advent);
  const gaps = await page.locator(".lesson-attribution").evaluateAll(credits => credits.map(credit => {
    const next = credit.nextElementSibling;
    const reading = next.classList.contains("liturgical-gap") ? next.nextElementSibling : next;
    return (reading.getBoundingClientRect().top - credit.getBoundingClientRect().bottom) / parseFloat(getComputedStyle(credit).getPropertyValue("--line"));
  }));
  expect(gaps).toHaveLength(2);
  for (const gap of gaps) expect(gap).toBeCloseTo(0.3, 1);
  const responseStep = () => page.locator(".lesson + .liturgical-block").first().evaluate(el =>
    parseFloat(getComputedStyle(el).marginTop) / parseFloat(getComputedStyle(el).getPropertyValue("--line")),
  );
  expect(await responseStep()).toBeCloseTo(0.3, 1); // But thou, O Lord…
  await openDatedPage(page, "/preview/matins/2026-11-02");
  expect(await responseStep()).toBeCloseTo(0.45, 1); // No closing exchange on All Souls.
  await expect(page.locator(".elements > .rubric").first().locator(".rubric-prayed")).toHaveText(["Our Father", "Hail Mary", "I believe"]);
  await expect(page.locator(".gloss-term", { hasText: "secretly throughout" }).first()).toHaveAttribute("data-gloss", /whole prayer.*silently/);
});

// A summer feria, a saint's single lesson, a winter feria, Sunday,
// Tenebrae and the Office of the Dead. Each compares two complete pages.
for (const [day, pairs] of [["07-13", 1], ["05-27", 1], ["11-19", 3], ["11-29", 12], ["04-10", 9], ["11-02", 9]]) {
  test(`the Matins devotion keeps the lessons and responses in order on 2026-${day}`, async ({ page }) => {
    const date = "2026-" + day;
    await openDatedPage(page, "/preview/matins/" + date);
    const readings = page.locator(".elements > .lesson:not(.lesson-gospel), .elements > .short-responsory");
    const words = await readings.allTextContents();
    expect(words, date).toHaveLength(2 * pairs);
    await page.getByRole("link", { name: /Lessons & responsories/ }).click();
    await expect(page).toHaveURL("/preview/matins/lessons/" + date);
    await expect(readings).toHaveText(words);
    await expect(page.locator(".elements > :not(.section-heading, .lesson, .short-responsory)")).toHaveCount(0);
    await expect(page.locator(".lesson-gospel, .leader-selector, .matins-lauds-shortcut")).toHaveCount(0);
    await expect(page.locator(".matins-sections")).toHaveCount(pairs > 3 ? 1 : 0);
    await expect(page.getByRole("link", { name: "Full Matins" })).toHaveAttribute("href", "/preview/matins/" + date);
  });
}

test("the Matins devotion keeps its own place and carries the date and prayer form back", { tag: "@webkit" }, async ({ page }) => {
  await openDatedPage(page, advent + "?form=priest");
  await page.locator(".matins-view-link").click();
  await expect(page).toHaveURL(/\/preview\/matins\/lessons\/2026-11-29\?form=priest$/);
  if (await page.locator(".not-today-link").isVisible()) {
    await expect(page.locator(".not-today-link")).toHaveAttribute("href", /^\/preview\/matins\/lessons\//);
  }
  await expect(page.locator(".date-picker a").first()).toHaveAttribute("href", /^\/preview\/matins\/lessons\//);
  // A devotion never runs the full hour's completion tracker.
  expect(await page.evaluate(() => typeof window.officeReading)).toBe("undefined");
  await page.evaluate(() => localStorage.setItem("office-place", JSON.stringify({ hour: "lauds" })));
  const middle = page.locator(".lesson-heading").nth(5);
  await middle.evaluate(el => el.scrollIntoView());
  await page.reload();
  await page.evaluate(() => document.fonts.ready);
  await expect(middle).toBeInViewport();
  expect(await page.evaluate(() => JSON.parse(localStorage.getItem("office-place")))).toEqual({ hour: "lauds" });
  await page.locator(".matins-view-link").click();
  await expect(page).toHaveURL(advent + "?form=priest");
  await expect(page.locator(".leader-selector > summary")).toContainText("Priest");
});

test("the Matins reading guide and screen-reader cue explain the turn to the responsory", async ({ page }) => {
  await openDatedPage(page, "/preview/matins/lessons/2026-07-13");
  await page.locator(".reading-key summary").click();
  const key = page.locator(".reading-key-panel");
  await expect(key).toContainText("A daily devotion");
  await expect(key).toContainText("responsory");
  await expect(key).not.toContainText("psalm");
  await page.setViewportSize({ width: 320, height: 844 });
  await page.evaluate(() => { document.documentElement.style.fontSize = "200%"; });
  expect(await key.evaluate(el => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(1);
  await expect(page.locator(".short-responsory-opening .sr-only")).toHaveText("Responsory.");
  await openDatedPage(page, "/preview/matins/lessons/2026-01-18");
  await expect(page.locator(".preview-notice")).not.toContainText("not yet available");
  await expect(page.locator(".short-responsory-opening .sr-only")).toHaveCount(12);
});

test("the Matins devotion keeps an explicit form across a change of month", { tag: "@webkit" }, async ({ page }) => {
  await openDatedPage(page, "/preview/matins/lessons/2026-04-12?form=deacon");
  await page.evaluate(() => document.dispatchEvent(new Event("visibilitychange")));
  if (await page.locator(".not-today-link").isVisible()) {
    await expect(page.locator(".not-today-link")).toHaveAttribute("href", /\?form=deacon$/);
  }
  await page.locator("button.hour-meta-date").click();
  await page.getByRole("button", { name: "Next month" }).click();
  await page.locator('.date-picker-day[data-date="2026-05-01"]').click();
  await expect(page).toHaveURL("/preview/matins/lessons/2026-05-01?form=deacon");
  await page.locator(".matins-view-link").click();
  await expect(page).toHaveURL("/preview/matins/2026-05-01?form=deacon");
});

test("the undated Matins bookmark still knows which day's readings it shows", async ({ page }) => {
  await page.clock.setFixedTime(new Date("2026-07-01T12:00:00-04:00"));
  await openDatedPage(page, "/preview/matins/lessons");
  const day = await page.locator(".date-jump").getAttribute("value");
  await expect(page.locator('.date-picker [aria-selected="true"] a')).toHaveAttribute("data-date", day);
  if (day !== "2026-07-01") await expect(page.locator(".not-today-link")).toHaveAttribute("href", "/preview/matins/lessons/2026-07-01");
});

test("Matins navigation fits a small phone at 200% text", async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 667 });
  await openDatedPage(page, "/preview/matins/2026-12-25");
  await page.evaluate(() => { document.documentElement.style.fontSize = "200%"; });
  await page.locator(".site-menu > summary").click();
  await expect(page.locator(".site-menu-panel")).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(320);
  const panel = page.locator(".site-menu-panel");
  const clipped = await panel.evaluate(el => {
    const bounds = el.getBoundingClientRect();
    return [...el.querySelectorAll("a, button")].filter(item => {
      const box = item.getBoundingClientRect();
      return item.offsetWidth && (box.left < bounds.left || box.right > bounds.right || item.scrollWidth > item.clientWidth + 1);
    }).map(item => item.textContent);
  });
  expect(clipped).toEqual([]);
});

test("an invalid Matins devotion date leaves the error page usable", async ({ page }) => {
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  const response = await page.goto("/preview/matins/lessons/2026-02-31");
  expect(response.status()).toBe(400);
  await page.locator(".site-menu > summary").click();
  await expect(page.locator(".site-menu")).toHaveAttribute("open", "");
  expect(errors).toEqual([]);
});
