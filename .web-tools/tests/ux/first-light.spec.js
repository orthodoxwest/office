import { expect, test } from "@playwright/test";

const key = "office-first-light";
const marker = page => page.evaluate(k => localStorage.getItem(k), key);

// The server sends only the current and neighbouring seasons. Travel with
// that window, keeping the civil dates independent of the runner's time zone.
let previous, easter, next;
test.beforeAll(async ({ request }) => {
  const html = await (await request.get("/about")).text();
  const dates = html.match(/data-first-light="([^"]+)"/)[1];
  [previous, easter, next] = dates.split(",").map(season => season.split(" ")[1]);
});

function day(offset) {
  const date = new Date(easter);
  date.setUTCDate(date.getUTCDate() + offset);
  return date.toISOString().slice(0, 10);
}

async function visit(page, date, time, path = "/?date=" + date) {
  // All these visits fall in New York's daylight saving time.
  await page.clock.setFixedTime(new Date(date + "T" + time + "-04:00"));
  await page.goto(path);
  await page.evaluate(() => document.fonts.ready);
}

// Let the painter run a frame at a time while the field loads or changes.
// A busy WebKit can otherwise spend the whole two seconds between assertions.
async function expectStagger(page, previousKey) {
  const field = page.locator(".home-hero.first-light .home-stars");
  await expect.poll(async () => {
    await page.clock.runFor(32);
    return field.evaluateAll(([svg], old) => !!svg && svg.dataset.key !== old, previousKey);
  }).toBe(true);
  const delays = await field.locator("path[data-y]").evaluateAll(stars =>
    stars.map(star => parseFloat(star.style.getPropertyValue("--light-delay"))));
  expect(Math.min(...delays)).toBeLessThan(Math.max(...delays));
  return field.getAttribute("data-key");
}

test("first light follows the fast, local midnight and the reader's first page", { tag: "@webkit" }, async ({ page }) => {
  await page.clock.pauseAt(new Date(easter));
  await page.emulateMedia({ colorScheme: "dark" });
  await visit(page, day(-21), "09:00");
  expect(await marker(page)).toBe(easter);
  await visit(page, day(-1), "23:59", "/vespers/" + day(-1));
  await expect(page.locator(".first-light")).toHaveCount(0);
  await page.goto("/?date=" + easter); // A look ahead still leaves it for the return.
  expect(await marker(page)).toBe(easter);
  await visit(page, easter, "00:01");
  const head = page.locator(".home-hero");
  await expectStagger(page);
  expect(await marker(page)).toBe("seen:" + easter);
  await page.clock.runFor(2000);
  await expect(head).not.toHaveClass(/first-light/);
  await expect(page.locator(".first-light-glow, .first-light-lining, .home-stars [style*='--light-delay']")).toHaveCount(0);
  await page.goto("/lauds/" + easter);
  await expect(page.locator(".first-light")).toHaveCount(0);
  await page.reload();
  await expect(page.locator(".first-light")).toHaveCount(0);
});

test("opening Compline after the Vigil spends the light even when interrupted", async ({ page }) => {
  await visit(page, day(-2), "10:00", "/terce/" + day(-2));
  await visit(page, easter, "01:00", "/compline/" + day(-1));
  await expect(page.locator(".hour-header")).toHaveClass(/first-light/);
  await expect(page.locator(".elements")).toBeVisible();
  await page.goto("/?date=" + easter);
  expect(await marker(page)).toBe("seen:" + easter);
  await expect(page.locator(".first-light")).toHaveCount(0);
});

test("a reminder can open the first hour as late as Low Sunday", async ({ page }) => {
  await visit(page, day(-2), "10:00");
  await visit(page, day(7), "06:00", "/lauds/" + easter); // A dated page from the past.
  expect(await marker(page)).toBe(easter);
  await page.goto("/lauds/" + day(7));
  await expect(page.locator(".hour-header")).toHaveClass(/first-light/);
  await page.emulateMedia({ reducedMotion: "reduce" });
  await expect(page.locator(".first-light")).toHaveCount(0);
});

test("no first light for a new reader, a different year's fast or a late return", async ({ page }) => {
  await visit(page, easter, "09:00", "/lauds/" + easter);
  await expect(page.locator(".first-light")).toHaveCount(0);
  await visit(page, day(-2), "10:00");
  await visit(page, day(8), "06:00", "/lauds/" + day(8));
  await expect(page.locator(".first-light")).toHaveCount(0);
  await visit(page, next, "09:00", "/lauds/" + next);
  await expect(page.locator(".first-light")).toHaveCount(0);
});

test("reduced motion opens directly on the settled page for the whole octave", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await visit(page, day(-5), "10:00");
  await visit(page, easter, "05:00", "/lauds/" + easter);
  expect(await marker(page)).toBe("seen:" + easter);
  await expect(page.locator(".first-light")).toHaveCount(0);
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.goto("/?date=" + easter);
  await expect(page.locator(".first-light")).toHaveCount(0);
});

test("an earlier calendar page during Lent counts, and returning via the Ordo staggers the stars", { tag: "@webkit" }, async ({ page }) => {
  await page.clock.pauseAt(new Date(easter));
  await page.emulateMedia({ colorScheme: "dark" });
  await visit(page, day(-2), "10:00", "/?date=" + previous);
  expect(await marker(page)).toBe(easter);
  await visit(page, easter, "00:10", "/calendar/" + easter.slice(0, 7).replace("-", "/"));
  await page.locator(".site-brand").click();
  const before = await expectStagger(page);
  await page.clock.runFor(1000);
  await page.setViewportSize({ width: 360, height: 760 });
  await expectStagger(page, before);

  // Move the civil clock west across midnight and return again.
  await visit(page, day(-1), "23:20");
  expect(await marker(page)).toBe("seen:" + easter);
  await visit(page, easter, "00:05", "/lauds/" + easter);
  await expect(page.locator(".first-light")).toHaveCount(0);
});
