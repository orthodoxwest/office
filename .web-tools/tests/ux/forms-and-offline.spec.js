import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";
import { testDate, choosePreference, serverTodaySlug, captureUsage, choosePrayerForm } from "../helpers.js";

test("home and the service worker use one stamped copy of each painted texture", { tag: "@webkit" }, async ({ browser, baseURL }) => {
  const context = await browser.newContext({ serviceWorkers: "allow", baseURL, viewport: { width: 390, height: 844 } });
  try {
    const page = await context.newPage();
    await page.goto(`/?date=${testDate}`);
    const { loaded, cached } = await page.evaluate(async () => {
      await navigator.serviceWorker.ready;
      const texture = (url) => /^\/static\/[^/]+\.(webp|png|jpg)$/.test(new URL(url).pathname);
      const loaded = performance.getEntriesByType("resource").map(entry => entry.name).filter(texture);
      const names = await caches.keys();
      const keys = await Promise.all(names.map(async name => (await caches.open(name)).keys()));
      return { loaded, cached: keys.flat().map(request => request.url).filter(texture) };
    });
    expect(cached).toHaveLength(10);
    for (const url of cached) expect(url).toMatch(/\.webp\?v=[a-f0-9]{12}$/);
    for (const name of ["plaster-panel", "tablet", "pigment"]) {
      expect(loaded.some(url => url.includes(`/${name}.webp?`))).toBe(true);
    }
    for (const url of loaded) expect(cached).toContain(url);
  } finally {
    await context.close();
  }
});

test("service worker does not cache the usage report", { tag: "@webkit" }, async ({ browser, baseURL }) => {
  const context = await browser.newContext({ serviceWorkers: "allow", baseURL });
  const page = await context.newPage();
  await page.goto("/admin/usage?days=7");
  await page.evaluate(() => navigator.serviceWorker.ready);
  await page.reload();
  expect(await page.evaluate(async () => {
    const names = await caches.keys();
    for (const name of names) {
      const keys = await (await caches.open(name)).keys();
      if (keys.some(key => new URL(key.url).pathname === "/admin/usage")) return true;
    }
    return false;
  })).toBe(false);
  await context.setOffline(true);
  await expect(page.goto("/admin/usage?days=7")).rejects.toThrow();
  await context.close();
});

test("what follows Prime is a Settings choice, nothing by default, that holds offline", async ({ browser, baseURL, browserName }) => {
  test.skip(browserName === "webkit", "Playwright's WebKit fails any navigation once context.setOffline(true) is set, even one its service worker would answer; service-worker offline emulation works only in Chromium");
  const context = await browser.newContext({ serviceWorkers: "allow", baseURL });
  try {
    const page = await context.newPage();
    // Keep the September 8 reading, but visit its next occurrence:
    // precache intentionally prunes historical pages as the real clock moves.
    const now = new Date();
    const year = now.getFullYear() + (now >= new Date(now.getFullYear(), 8, 8) ? 1 : 0);
    const prime = `/prime/${year}-09-07`;
    const reading = page.getByRole("heading", { name: "Martyrology for tomorrow, September 8", exact: true });
    const rubric = page.locator(".elements").getByText("this may laudably be done");
    await page.goto(prime);
    await page.evaluate(() => navigator.serviceWorker.ready);
    await page.reload();
    // Off by default, with no rubric pointing to a missing reading (#960).
    await expect(rubric).toHaveCount(0);
    await expect(reading).toBeHidden();
    expect(await page.evaluate(() => localStorage.getItem("office-martyrology"))).toBeNull();
    for (const button of await page.locator('.martyrology-option[data-martyrology-choice="off"]').all()) {
      await expect(button).toHaveAttribute("aria-pressed", "true");
    }

    const chapter = page.getByRole("heading", { name: "Chapter Office", exact: true });
    await expect(chapter).toBeHidden();

    await choosePreference(page, "Martyrology", ".martyrology-option");
    await expect(reading).toBeVisible();
    await expect(rubric).toHaveCount(0);
    await expect(chapter).toBeHidden();
    await expect(page.locator(".elements")).not.toContainText("Thomas of Villanova");
    // Remembered, and the same page serves all three settings, offline too.
    await context.setOffline(true);
    await page.reload();
    await expect(page.locator("html")).toHaveAttribute("data-martyrology", "on");
    await expect(reading).toBeVisible();
    // The Chapter Office reads the Martyrology within it, and its Blessing ends
    // with the faithful departed in place of Prime's own versicle.
    await choosePreference(page, "Chapter", ".martyrology-option");
    await expect(page.locator("html")).toHaveAttribute("data-martyrology", "chapter");
    await expect(reading).toBeVisible();
    await expect(chapter).toBeVisible();
    await expect(page.getByRole("heading", { name: "Short Lesson", exact: true })).toBeVisible();
    await expect(page.locator(".elements").getByText("May the souls of the faithful, through the mercy of God, rest in peace.", { exact: true })).toBeHidden();
    expect(await page.evaluate(() => localStorage.getItem("office-martyrology"))).toBe("chapter");
    await choosePreference(page, "Nothing", ".martyrology-option");
    await expect(rubric).toHaveCount(0);
    await expect(reading).toBeHidden();
    await expect(chapter).toBeHidden();
    expect(await page.evaluate(() => localStorage.getItem("office-martyrology"))).toBe("off");
  } finally {
    await context.close();
  }
});

test("After Prime on a held date keeps the closing or continues straight to Chapter", { tag: "@webkit" }, async ({ page }) => {
  await page.goto("/prime/2026-05-28");
  const closing = page.locator('[data-martyrology-variant="off on"]');
  const chapter = page.getByRole("heading", { name: "Chapter Office", exact: true });
  await expect(closing).toContainText("May the souls of the faithful");
  await expect(closing).toBeVisible();
  await choosePreference(page, "Martyrology", ".martyrology-option");
  await expect(closing).toBeVisible();
  await expect(chapter).toBeHidden();
  await choosePreference(page, "Chapter", ".martyrology-option");
  await expect(closing).toBeHidden();
  await expect(chapter).toBeVisible();
  await expect(page.locator(".elements")).not.toContainText(/Martyrology for tomorrow|this may laudably be done/);
});

test("All Souls at Prime shows the announcement only with the Martyrology", { tag: "@webkit" }, async ({ page }) => {
  await page.goto("/prime/2026-11-02");
  const reading = page.locator('[data-martyrology-variant="on chapter"]');
  const conclusion = page.locator(".elements").getByText("The righteous shall be had", { exact: false }).first();
  await expect(reading).toBeHidden();
  await expect(conclusion).toBeVisible();
  await choosePreference(page, "Martyrology", ".martyrology-option");
  await expect(reading).toBeVisible();
  await expect(reading).toContainText(/Commemoration of All the Faithful Departed[\s\S]*Martyrology for tomorrow, November 3/);
  await choosePreference(page, "Chapter", ".martyrology-option");
  await expect(reading).toBeVisible();
  await expect(page.getByRole("heading", { name: "Chapter Office", exact: true })).toHaveCount(0);
  await expect(conclusion).toBeVisible();
  await choosePreference(page, "Nothing", ".martyrology-option");
  await expect(reading).toBeHidden();
  await expect(conclusion).toBeVisible();
});

test("ferial posture cues follow the prayer form without repeating the Marian rubric", async ({ page }) => {
  const cues = page.locator(".sigil-text .posture:visible");
  await page.goto("/compline/2026-03-02");
  await expect(cues).toHaveCount(0);
  for (const form of ["deacon", "priest"]) {
    await choosePrayerForm(page, form);
    await expect(cues).toHaveText(["Kneel.", "Stand."]);
    await expect(page.locator(".versicle-line .sigil-text:has(.posture)")).toHaveText(["Kneel. Kyrie, eleison.", "Stand. Let us bless the Lord."]);
    await expect(page.locator('[data-leader-slot="marian-kneeling"] .rubric:visible')).toHaveCount(1);
  }
  await choosePrayerForm(page, "private");
  await expect(cues).toHaveCount(0);
  await page.goto("/lauds/2026-10-31");
  await expect(cues).toHaveText(["Kneel.", "Stand."]);
  await expect(page.locator(".all-line .sigil-text:has(.posture)")).toHaveText("Kyrie, eleison. Kneel.");
  await page.goto("/vespers/2026-10-31");
  await expect(cues).toHaveCount(0);
});

test("the Final Antiphon kneeling rubric follows the prayer form and civil day", async ({ page }) => {
  await page.goto("/compline/2026-11-23");
  const rubric = page.locator('[data-leader-slot="marian-kneeling"] .rubric:visible');
  await expect(rubric).toHaveText("The Antiphon is said kneeling.");
  for (const form of ["deacon", "priest"]) {
    await choosePrayerForm(page, form);
    await expect(rubric).toHaveText("The Antiphon is said kneeling, the Officiant alone rising at the Collect.");
  }
  await page.goto("/vespers/2026-11-28");
  await expect(page.locator(".marian-antiphon")).toBeVisible();
  await expect(page.locator('[data-leader-slot="marian-kneeling"]')).toHaveCount(0);
});

test('prayer forms switch complete sequences and keep reports and print consistent', { tag: "@webkit" }, async ({ page, context }) => {
  await page.goto(`/compline/${testDate}`);
  const prayers = page.locator('.elements');
  await expect(page.locator('.leader-selector > summary')).toHaveText(/^Prayer form:\s+Private$/i, { useInnerText: true });
  expect((await prayers.innerText()).match(/I confess to God Almighty/gi)).toHaveLength(1);
  await context.setOffline(true);
  await choosePrayerForm(page, 'deacon');
  expect((await prayers.innerText()).match(/I confess to God Almighty/gi)).toHaveLength(1);
  expect(await prayers.innerText()).toContain('Sir, ask a blessing');
  expect(await prayers.innerText()).not.toContain('Lord, grant a blessing');
  expect(await prayers.innerText()).not.toContain('your sins');
  await expect(page.locator('.prayer-speaker:visible')).toHaveText(['All']);
  await choosePrayerForm(page, 'priest');
  expect((await prayers.innerText()).match(/I confess to God Almighty/gi)).toHaveLength(2);
  expect(await prayers.innerText()).toContain('thee, father');
  expect(await prayers.innerText()).toContain('Sir, ask a blessing');
  expect(await prayers.innerText()).toContain('remission of your sins');
  const speakers = ['Priest', 'People', 'Priest', 'People', 'Priest', 'People', 'Priest', 'People'];
  await expect(page.locator('.prayer-speaker:visible')).toHaveText(speakers);
  await expect(page.locator('.prayer-turn:visible').nth(2)).toContainText('Amen.');
  const report = page.locator('.report-issue:visible a');
  const body = new URL(await report.getAttribute('href')).searchParams.get('body');
  expect(body).toContain('?form=priest');
  expect(body).toContain('Priest');
  await page.emulateMedia({ media: 'print' });
  await expect(page.locator('.prayer-speaker:visible')).toHaveText(speakers);
  expect((await prayers.innerText()).match(/I confess to God Almighty/gi)).toHaveLength(2);
  await expect(page.locator('.leader-selector')).not.toBeVisible();
  await page.emulateMedia({ media: 'screen' });
  await choosePrayerForm(page, 'private');
  expect((await prayers.innerText()).match(/I confess to God Almighty/gi)).toHaveLength(1);
  expect(await prayers.innerText()).not.toContain('The Lord be with you');
});

test('prayer form persists and explicit review links override it without changing another tab', async ({ page, context }) => {
  await page.goto(`/compline/${testDate}`);
  await choosePrayerForm(page, 'priest');
  await page.reload();
  await expect(page.locator('.leader-selector > summary')).toHaveText(/^Prayer form:\s+Priest$/i, { useInnerText: true });
  const other = await context.newPage();
  // Avoid Chromium cross-document transition stalls with multiple test tabs.
  await other.emulateMedia({ reducedMotion: 'reduce' });
  await other.goto(`/lauds/${testDate}?form=deacon`);
  await expect(other.locator('html')).toHaveAttribute('data-leader', 'deacon');
  expect(await other.evaluate(() => localStorage.getItem('office-prayer-form'))).toBe('priest');
  await other.locator('.next-hour').click();
  await expect(other).toHaveURL(/\/prime\/.*form=deacon/);
  await other.bringToFront();
  await expect(other.locator('html')).toHaveAttribute('data-leader', 'deacon');
  await choosePrayerForm(other, 'private');
  await expect(page.locator('html')).toHaveAttribute('data-leader', 'priest');
  await page.reload();
  await expect(page.locator('html')).toHaveAttribute('data-leader', 'private');
  await other.close();
});

test('prayer-form metrics record the rendered form and subsequent switches only on office pages', async ({ page }) => {
  const bodies = [];
  await captureUsage(page, bodies);
  const today = await serverTodaySlug(page);
  bodies.length = 0;
  await page.goto(`/lauds/${today}`);
  await page.locator('.hour-header h1').click();
  await expect.poll(() => bodies.some(body => body.includes('prayer-form:private'))).toBe(true);
  await choosePrayerForm(page, 'priest');
  await expect.poll(() => bodies.some(body => body.includes('prayer-form:priest'))).toBe(true);
  await choosePrayerForm(page, 'deacon');
  await expect.poll(() => bodies.some(body => body.includes('prayer-form:deacon'))).toBe(true);
  const count = bodies.length;
  await choosePrayerForm(page, 'private');
  await page.waitForTimeout(150);
  expect(bodies).toHaveLength(count);
  await page.goto('/');
  await page.locator('.site-brand').click();
  await expect.poll(() => bodies.some(body => body.startsWith('site '))).toBe(true);
  expect(bodies.filter(body => body.startsWith('site ')).every(body => !body.includes('prayer-form:'))).toBe(true);
});

test('an hour with a score reports whether its chant notation is shown, and no other page does', async ({ page }) => {
  const bodies = [];
  await captureUsage(page, bodies);
  const today = await serverTodaySlug(page);
  // Compline closes with a scored Marian antiphon on every day but the Triduum's.
  await page.goto(`/compline/${today}`);
  const scored = await page.locator('[data-chant-variant="on"]').count() > 0;
  await page.locator('.hour-header h1').click();
  await expect.poll(() => bodies.some(body => body.startsWith('compline '))).toBe(true);
  expect(bodies[0].includes(' chant:off ')).toBe(scored);
  expect(bodies[0]).not.toContain('chant:on');
  if (scored) {
    await choosePreference(page, 'On', '.chant-option');
    await expect.poll(() => bodies.some(body => body.includes(' chant:on '))).toBe(true);
  }
  await page.goto('/');
  await page.locator('.site-brand').click();
  await expect.poll(() => bodies.some(body => body.startsWith('site '))).toBe(true);
  expect(bodies.filter(body => body.startsWith('site ')).every(body => !body.includes('chant:'))).toBe(true);
});

test('cached prayer pages include every form and preserve an explicit form through redirects', async ({ browser, baseURL, browserName }) => {
  test.skip(browserName === "webkit", "Playwright's WebKit fails any navigation once context.setOffline(true) is set, even one its service worker would answer; service-worker offline emulation works only in Chromium");
  const context = await browser.newContext({ serviceWorkers: 'allow', baseURL });
  try {
    const page = await context.newPage();
    const today = await serverTodaySlug(page);
    const compline = `/compline/${today}`;
    await page.goto(compline);
    // Home registered the worker, so it can activate before this page exists and never claim it;
    // reload once active so this page is controlled, and wait for the cached copy before offline.
    await page.evaluate(() => navigator.serviceWorker.ready);
    await page.reload();
    await expect.poll(() => page.evaluate(async (path) => Boolean(await caches.match(path)), compline), { timeout: 15000 }).toBe(true);
    await context.setOffline(true);
    await page.goto(`/compline?date=${today}&form=priest`);
    await expect(page.locator('html')).toHaveAttribute('data-leader', 'priest');
    expect((await page.locator('.elements').innerText()).match(/I confess to God Almighty/gi)).toHaveLength(2);
    await choosePrayerForm(page, 'private');
    expect((await page.locator('.elements').innerText()).match(/I confess to God Almighty/gi)).toHaveLength(1);
  } finally { await context.close(); }
});

test("the ordo's current month and frontispiece are saved for offline use", async ({ browser, baseURL, browserName }) => {
  test.skip(browserName === "webkit", "Playwright's WebKit fails any navigation once context.setOffline(true) is set, even one its service worker would answer; service-worker offline emulation works only in Chromium");
  const context = await browser.newContext({ serviceWorkers: 'allow', baseURL });
  try {
    const page = await context.newPage();
    const today = await serverTodaySlug(page);
    const month = `/calendar/${today.slice(0, 4)}/${today.slice(5, 7)}`;
    const year = `/calendar/${today.slice(0, 4)}`;
    await page.goto(`/lauds/${today}`);
    // The navigations below are the worker's once it is active; this page need not be. Home
    // registered it, so its install can still be running when this page is requested, and
    // a page requested then is never claimed if the worker activates before the page
    // exists: its controllerchange never comes.
    await page.evaluate(() => navigator.serviceWorker.ready);
    // The month is in the install shell; the frontispiece follows in the top-up.
    await expect.poll(() => page.evaluate(async (paths) => {
      for (const path of paths) if (!(await caches.match(path))) return false;
      return true;
    }, [month, year]), { timeout: 15000 }).toBe(true);
    await context.setOffline(true);
    await page.goto('/calendar');
    await expect(page).toHaveURL(new RegExp(`${month}#d-${today}$`));
    await expect(page.locator(`#d-${today}`)).toBeVisible();
    await page.goto(year);
    await expect(page.getByRole('heading', { name: 'Tabula Temporaria', exact: true })).toBeVisible();
  } finally { await context.close(); }
});

test("a deploy carries the saved fortnight over, downloading only the pages it changed", async ({ browser, baseURL, browserName }) => {
  test.skip(browserName !== "chromium", "Playwright reports a service worker's own requests only in Chromium");
  const context = await browser.newContext({ serviceWorkers: "allow", baseURL });
  try {
    const page = await context.newPage();
    const today = await serverTodaySlug(page);
    await page.goto(`/lauds/${today}`);
    await page.evaluate(() => navigator.serviceWorker.ready);
    // The fortnight is saved once the day's top-up has stamped itself and dropped the buckets
    // older than its own.
    const stamped = () => page.evaluate(async () => {
      const meta = await caches.open("office-meta");
      return Boolean(await meta.match("/__precache-stamp")) && !(await meta.match("/__old-buckets"));
    });
    await expect.poll(stamped, { timeout: 60000 }).toBe(true);
    // Stand the saved pages in an earlier version's bucket, under tags another build gave them
    // (another context, the same bytes), as a deploy leaves them for the new worker, which
    // lists it at activation. Beside them, a newer version's bucket, as a deploy that is
    // installing while this worker finishes its run: never this worker's to drop.
    const saved = await page.evaluate(async () => {
      const current = (await caches.keys()).find((name) => name.startsWith("office-") && name !== "office-meta");
      const from = await caches.open(current);
      const earlier = await caches.open("office-earlier");
      const pages = [];
      for (const request of await from.keys()) {
        const response = await from.match(request);
        const tag = response.headers.get("ETag");
        if (!tag) continue;
        const headers = new Headers(response.headers);
        headers.set("ETag", tag.replace(/"[0-9a-f]+-/, '"0000000000000000-'));
        await earlier.put(request, new Response(await response.blob(), { status: response.status, headers }));
        pages.push(new URL(request.url).pathname);
      }
      await caches.delete(current);
      await (await caches.open("office-newer")).put("/newer", new Response("newer"));
      const meta = await caches.open("office-meta");
      await meta.delete("/__precache-stamp");
      const version = current.slice("office-".length);
      await meta.put("/__old-buckets", new Response(JSON.stringify({ version, buckets: ["office-earlier"] })));
      return pages;
    });
    expect(saved.length).toBeGreaterThan(100);
    const answers = [];
    context.on("response", (response) => {
      const url = new URL(response.url());
      if (url.origin === new URL(baseURL).origin && !url.pathname.startsWith("/static/") && !url.pathname.startsWith("/api/")) {
        answers.push({ path: url.pathname + url.search, status: response.status() });
      }
    });
    await page.evaluate(async () => (await navigator.serviceWorker.ready).active.postMessage({ type: "precache" }));
    await expect.poll(stamped, { timeout: 60000 }).toBe(true);
    // The earlier bucket is dropped once its pages are carried over, and every saved hour of the
    // days ahead was answered "not modified" rather than sent again.
    expect(await page.evaluate(() => caches.has("office-earlier"))).toBe(false);
    expect(await page.evaluate(() => caches.has("office-newer"))).toBe(true);
    // Of the pages saved earlier (a day that came into the window since was not).
    const ahead = answers.filter((a) => saved.includes(a.path) && /^\/(lauds|prime|terce|sext|none|vespers|compline)\/\d{4}-\d{2}-\d{2}$/.test(a.path) && a.path.slice(-10) > today);
    expect(ahead.length).toBeGreaterThan(80);
    expect(ahead.filter((a) => a.status !== 304)).toEqual([]);
    // A carried copy takes the tag the 304 gave it, this build's.
    const carriedTag = await page.evaluate(async (path) => (await caches.match(path)).headers.get("ETag"), `/compline/${today}`);
    expect(carriedTag).toMatch(/^W\/"[0-9a-f]{16}-[0-9a-f]{16}"$/);
    expect(carriedTag).not.toContain("0000000000000000-");
  } finally { await context.close(); }
});

test("a failed precache fetch keeps earlier buckets and leaves the day unstamped until it succeeds", async ({ browser, baseURL, browserName }) => {
  test.skip(browserName !== "chromium", "Playwright intercepts a service worker's own requests only in Chromium");
  const context = await browser.newContext({ serviceWorkers: "allow", baseURL });
  try {
    const page = await context.newPage();
    const today = await serverTodaySlug(page);
    await page.goto(`/lauds/${today}`);
    await page.evaluate(() => navigator.serviceWorker.ready);
    const stamped = () => page.evaluate(async () => {
      const meta = await caches.open("office-meta");
      return Boolean(await meta.match("/__precache-stamp")) && !(await meta.match("/__old-buckets"));
    });
    await expect.poll(stamped, { timeout: 60000 }).toBe(true);

    // Clear one cached page (/about) and simulate an older bucket waiting to be dropped.
    await page.evaluate(async () => {
      const current = (await caches.keys()).find((name) => name.startsWith("office-") && name !== "office-meta");
      const version = current.slice("office-".length);
      const cache = await caches.open(current);
      await cache.delete("/about");
      await cache.delete("/reminders");
      const earlier = await caches.open("office-earlier");
      await earlier.put("/about", new Response("earlier-about"));
      const meta = await caches.open("office-meta");
      await meta.delete("/__precache-stamp");
      await meta.put("/__old-buckets", new Response(JSON.stringify({ version, buckets: ["office-earlier"] })));
    });

    // Fail /about with HTTP 503 while /reminders succeeds; precache must cache /reminders,
    // leave /__precache-stamp unwritten, and keep office-earlier intact.
    let failAbout = true;
    let aboutHits = 0;
    await context.route("**/about", async (route) => {
      aboutHits += 1;
      if (failAbout) {
        await route.fulfill({ status: 503, contentType: "text/plain", body: "unavailable" });
      } else {
        await route.continue();
      }
    });
    await page.evaluate(async () => (await navigator.serviceWorker.ready).active.postMessage({ type: "precache" }));
    await expect.poll(() => page.evaluate(async () => {
      const current = (await caches.keys()).find((name) => name.startsWith("office-") && name !== "office-meta" && name !== "office-earlier");
      return Boolean(await (await caches.open(current)).match("/reminders"));
    }), { timeout: 15000 }).toBe(true);
    await expect.poll(() => aboutHits, { timeout: 15000 }).toBeGreaterThanOrEqual(1);
    // Asking for another top-up retries /about only if the first run finished unstamped.
    const hitsAfterFirst = aboutHits;
    await expect.poll(async () => {
      await page.evaluate(async () => (await navigator.serviceWorker.ready).active.postMessage({ type: "precache" }));
      return aboutHits;
    }, { timeout: 15000 }).toBeGreaterThan(hitsAfterFirst);
    expect(await page.evaluate(async () => {
      const meta = await caches.open("office-meta");
      return {
        stamped: Boolean(await meta.match("/__precache-stamp")),
        oldBucketsMeta: Boolean(await meta.match("/__old-buckets")),
        earlierKept: await caches.has("office-earlier"),
      };
    })).toEqual({ stamped: false, oldBucketsMeta: true, earlierKept: true });

    // Once /about recovers, the next precache completes, writes the stamp, and drops office-earlier.
    failAbout = false;
    await expect.poll(async () => {
      await page.evaluate(async () => (await navigator.serviceWorker.ready).active.postMessage({ type: "precache" }));
      return stamped();
    }, { timeout: 15000 }).toBe(true);
    expect(await page.evaluate(() => caches.has("office-earlier"))).toBe(false);
  } finally { await context.close(); }
});

test("a page beyond the saved fortnight waits for a slow server, and offline answers at once", async ({ browser, baseURL, browserName }) => {
  test.skip(browserName === "webkit", "Playwright routes a service worker's own fetches only in Chromium, and its WebKit fails any navigation once context.setOffline(true) is set");
  const context = await browser.newContext({ serviceWorkers: "allow", baseURL });
  try {
    const page = await context.newPage();
    const today = await serverTodaySlug(page);
    await page.goto(`/lauds/${today}`);
    // The navigations below are the worker's once it is active; avoid waiting on controllerchange,
    // which never fires if the worker activated before this page existed.
    await page.evaluate(() => navigator.serviceWorker.ready);
    // A month a year and more ahead is never precached; the server takes longer to
    // answer it than the worker once waited before calling the reader offline.
    const year = Number(today.slice(0, 4)) + 1;
    const far = `/calendar/${year}/07`;
    const asked = [];
    await context.route(`**${far}`, async route => {
      const held = route.request().headers()["if-none-match"];
      if (asked.length === 0) await new Promise(resolve => setTimeout(resolve, 4000));
      const answer = await route.fetch();
      asked.push({ held, status: answer.status() });
      await route.fulfill({ response: answer });
    });
    // The tag names the reader's hour (America/New_York, whole hours from UTC), so a check
    // made in the next hour is answered with the page.
    const hour = () => Math.floor(Date.now() / 3600000);
    const before = hour();
    const response = await page.goto(far);
    expect(response.status()).toBe(200);
    await expect(page.locator("#offline-heading")).toHaveCount(0);
    await expect(page.locator(`a[href^="/calendar/${year}"]`).first()).toBeAttached();
    // One fetch for the page, not a second racing it.
    expect(asked).toHaveLength(1);

    // Opened again, the saved copy shows at once and is checked by its tag: the server,
    // finding it unchanged, sends nothing.
    await page.goto(far);
    await expect.poll(() => asked.length).toBe(2);
    expect(asked[1].held).toMatch(/^W\/"/);
    expect(asked[1].status).toBe(hour() === before ? 304 : 200);

    // With no connection, a page the cache does not hold says so without waiting.
    await context.setOffline(true);
    const started = Date.now();
    await page.goto(`/calendar/${year}/08`);
    await expect(page.locator("#offline-heading")).toBeVisible();
    expect(Date.now() - started).toBeLessThan(2000);
    // A page it holds still opens offline.
    await page.goto(far);
    await expect(page.locator("#offline-heading")).toHaveCount(0);
  } finally { await context.close(); }
});

test('prayer-form controls fit both themes and narrow or wide reading', async ({ page }) => {
  await page.goto(`/compline/${testDate}`);
  for (const width of [320, 1280]) {
    await page.setViewportSize({ width, height: 900 });
    for (const theme of ['light', 'dark']) {
      await page.evaluate(value => document.documentElement.setAttribute('data-theme', value), theme);
      const selector = page.locator('.leader-selector');
      await selector.evaluate(element => { element.open = true; });
      for (const name of ['Praying privately', 'With others, led by a deacon', 'With others, led by a priest']) {
        await expect(selector.getByRole('radio', { name, exact: true })).toBeVisible();
      }
      // The picker lends its parts to the controls' grid, so its open panel is what is measured.
      const bounds = await selector.locator('fieldset').boundingBox();
      expect(bounds.x).toBeGreaterThanOrEqual(0);
      expect(bounds.x + bounds.width).toBeLessThanOrEqual(width);
      const labels = await selector.locator('label').evaluateAll(elements => elements.map(element => element.getBoundingClientRect().height));
      expect(labels.every(height => height >= 44)).toBe(true);
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
      const results = await new AxeBuilder({ page }).include('.leader-selector').analyze();
      expect(results.violations).toEqual([]);
    }
  }
});

test('prayer forms fall back safely with unavailable storage or scripting', { tag: "@webkit" }, async ({ page, browser, baseURL }) => {
  await page.addInitScript(() => {
    Object.defineProperty(window, 'localStorage', { get() { throw new Error('storage disabled'); } });
  });
  await page.goto(`/compline/${testDate}`);
  await expect(page.locator('html')).toHaveAttribute('data-leader', 'private');
  await choosePrayerForm(page, 'deacon');
  await expect(page).toHaveURL(/form=deacon/);
  await page.reload();
  await expect(page.locator('html')).toHaveAttribute('data-leader', 'deacon');

  const plain = await browser.newContext({ baseURL, javaScriptEnabled: false });
  try {
    const reader = await plain.newPage();
    await reader.goto(`/compline/${testDate}?form=priest`);
    await expect(reader.locator('.leader-selector > summary')).toHaveText(/^Prayer form:\s+Private$/i, { useInnerText: true });
    await reader.locator('.leader-selector > summary').click();
    await expect(reader.locator('.leader-selector input').first()).toBeDisabled();
    await expect(reader.locator('noscript p')).toContainText('The private form is shown');
    expect((await reader.locator('.elements').innerText()).match(/I confess to God Almighty/gi)).toHaveLength(1);
  } finally { await plain.close(); }
});

test('private greetings are not repeated after preces when switching offline or printing', async ({ context }) => {
  for (const [path, privateCount] of [
    ['/compline/2026-03-10', 2],
    ['/prime/2026-03-10', 2],
    ['/lauds/2026-11-02', 1],
    ['/vespers/2026-11-01', 3],
    ['/compline/2026-11-01', 1],
  ]) {
    // Each day in a page of its own, opened once the emulated outage is lifted: a page that
    // navigates while Playwright intercepts its network can fail in WebKit (#924).
    await context.setOffline(false);
    const page = await context.newPage();
    await page.goto(`${path}?form=private`);
    const prayers = page.locator('.elements');
    const countPrivateResponses = async () => {
      // The sigils and the words a screen reader says for them (Versicle., Response.) left out.
      const text = (await prayers.innerText()).replace(/[℣℟]\.|\b(?:Versicle|Response)\./g, '').replace(/\s+/g, ' ');
      return (text.match(/O Lord, hear my prayer\. And let my cry come unto thee\./g) || []).length;
    };
    expect(await countPrivateResponses()).toBe(privateCount);
    // The Chapter Office after Prime has its own greeting, shown only when chosen.
    const chapter = '[data-martyrology-variant~="chapter"]';
    const omittedGreeting = page.locator(
      `.leader-slot[data-leader-slot="greeting"][data-leaders="deacon priest"]:not(${chapter}):not(${chapter} *)`,
    );
    await expect(omittedGreeting).toHaveCount(1);
    await expect(omittedGreeting).not.toBeVisible();
    await context.setOffline(true);
    for (const form of ['deacon', 'priest']) {
      await choosePrayerForm(page, form);
      expect(await countPrivateResponses()).toBe(1);
      expect(await prayers.innerText()).toContain('The Lord be with you');
      await expect(omittedGreeting).toBeVisible();
    }
    await choosePrayerForm(page, 'private');
    expect(await countPrivateResponses()).toBe(privateCount);
    await page.emulateMedia({ media: 'print' });
    expect(await countPrivateResponses()).toBe(privateCount);
    await expect(omittedGreeting).not.toBeVisible();
    await page.emulateMedia({ media: 'screen' });
    await page.close();
  }
});

// Diurnal p. 313: the Our Father is entirely silent; the collect's body is
// spoken, and its conclusion is silent. These cues must survive both themes.
