import { expect, test } from "@playwright/test";

const home = "/?date=2026-04-12";
const lauds = "/lauds/2026-04-12";
const key = "office-first-light";
const marker = page => page.evaluate(k => localStorage.getItem(k), key);

async function visit(page, local, path) {
  // New York is four hours behind UTC on all the dates used here.
  await page.clock.setFixedTime(new Date(local + "-04:00"));
  await page.goto(path);
  await page.evaluate(() => document.fonts.ready);
}

test("first light follows the fast, local midnight and the reader's first page", { tag: "@webkit" }, async ({ page }) => {
  await page.emulateMedia({ colorScheme: "dark" });
  await visit(page, "2026-03-15T09:00", "/?date=2026-03-15");
  expect(await marker(page)).toBe("2026-04-12");
  await visit(page, "2026-04-11T23:59", "/vespers/2026-04-11");
  await expect(page.locator(".first-light")).toHaveCount(0);
  await page.goto(home); // A look ahead still leaves it for the return.
  expect(await marker(page)).toBe("2026-04-12");
  await visit(page, "2026-04-12T00:01", home);
  const head = page.locator(".home-hero");
  await expect(head).toHaveClass(/first-light/);
  expect(await marker(page)).toBe("seen:2026-04-12");
  const stars = await head.locator(".home-stars path[data-y]").evaluateAll(paths =>
    paths.map(path => parseFloat(path.style.getPropertyValue("--light-delay"))));
  expect(Math.min(...stars)).toBeLessThan(Math.max(...stars));
  await expect(head).not.toHaveClass(/first-light/);
  await expect(page.locator(".first-light-glow, .first-light-lining, .home-stars [style*='--light-delay']")).toHaveCount(0);
  await page.goto(lauds);
  await expect(page.locator(".first-light")).toHaveCount(0);
  await page.reload();
  await expect(page.locator(".first-light")).toHaveCount(0);
});

test("opening Compline after the Vigil spends the light even when interrupted", async ({ page }) => {
  await visit(page, "2026-04-10T10:00", "/terce/2026-04-10");
  await visit(page, "2026-04-12T01:00", "/compline/2026-04-11");
  await expect(page.locator(".hour-header")).toHaveClass(/first-light/);
  await expect(page.locator(".elements")).toBeVisible();
  await page.goto(home);
  expect(await marker(page)).toBe("seen:2026-04-12");
  await expect(page.locator(".first-light")).toHaveCount(0);
});

test("a reminder can open the first hour as late as Low Sunday", async ({ page }) => {
  await visit(page, "2026-04-10T10:00", "/?date=2026-04-10");
  await visit(page, "2026-04-19T06:00", lauds); // A dated page from the past.
  expect(await marker(page)).toBe("2026-04-12");
  await page.goto("/lauds/2026-04-19");
  await expect(page.locator(".hour-header")).toHaveClass(/first-light/);
  await page.emulateMedia({ reducedMotion: "reduce" });
  await expect(page.locator(".first-light")).toHaveCount(0);
});

test("no first light for a new reader, a different year's fast or a late return", async ({ page }) => {
  await visit(page, "2026-04-12T09:00", lauds);
  await expect(page.locator(".first-light")).toHaveCount(0);
  await visit(page, "2026-04-10T10:00", "/?date=2026-04-10");
  await visit(page, "2026-04-20T06:00", "/lauds/2026-04-20");
  await expect(page.locator(".first-light")).toHaveCount(0);
  await visit(page, "2027-05-02T09:00", "/lauds/2027-05-02");
  await expect(page.locator(".first-light")).toHaveCount(0);
});

test("reduced motion opens directly on the settled page for the whole octave", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await visit(page, "2026-04-07T10:00", "/?date=2026-04-07");
  await visit(page, "2026-04-12T05:00", lauds);
  expect(await marker(page)).toBe("seen:2026-04-12");
  await expect(page.locator(".first-light")).toHaveCount(0);
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.goto(home);
  await expect(page.locator(".first-light")).toHaveCount(0);
});

test("an earlier calendar page during Lent counts, and returning via the Ordo staggers the stars", { tag: "@webkit" }, async ({ page }) => {
  await page.emulateMedia({ colorScheme: "dark" });
  await visit(page, "2026-04-10T10:00", "/?date=2025-04-10");
  expect(await marker(page)).toBe("2026-04-12");
  await visit(page, "2026-04-12T00:10", "/calendar/2026/04");
  await page.locator(".site-brand").click();
  await expect(page.locator(".home-hero")).toHaveClass(/first-light/);
  const field = page.locator(".home-stars");
  const before = await field.getAttribute("data-key");
  async function expectStagger() {
    const delays = await field.locator("path[data-y]").evaluateAll(stars =>
      stars.map(star => parseFloat(star.style.getPropertyValue("--light-delay"))));
    expect(Math.min(...delays)).toBeLessThan(Math.max(...delays));
  }
  await expectStagger();
  await page.setViewportSize({ width: 360, height: 760 });
  await expect(field).not.toHaveAttribute("data-key", before);
  await expectStagger();

  // Move the civil clock west across midnight and return again.
  await visit(page, "2026-04-11T23:20", "/?date=2026-04-11");
  expect(await marker(page)).toBe("seen:2026-04-12");
  await visit(page, "2026-04-12T00:05", lauds);
  await expect(page.locator(".first-light")).toHaveCount(0);
});
