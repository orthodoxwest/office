import { expect, test } from "@playwright/test";
import { testDate } from "../helpers.js";

const home = `/?date=${testDate}`;
const hour = `/compline/${testDate}`;
const texture = /\/static\/(sky-wash|plaster(?:-wide|-panel)?)\.(?:webp|jpg)\b/;

for (const { name, path, system, stored, width, height, expected } of [
  { name: "stored Apse home", path: home, system: "light", stored: "dark", expected: ["plaster", "plaster-panel", "sky-wash"] },
  { name: "system Apse wide home", path: home, system: "dark", width: 1200, expected: ["plaster-panel", "plaster-wide", "sky-wash"] },
  { name: "Apse narrow hour", path: hour, system: "dark", expected: [] },
  { name: "Apse wide hour", path: hour, system: "dark", width: 1200, expected: [] },
  { name: "Apse portrait tablet home", path: home, system: "dark", width: 1000, height: 1200, expected: ["plaster", "plaster-panel", "sky-wash"] },
  { name: "Apse portrait tablet hour", path: hour, system: "dark", width: 1000, height: 1200, expected: [] },
  { name: "Apse About", path: "/about", system: "dark", expected: [] },
  { name: "Apse Privacy without a wall", path: "/privacy", system: "dark", expected: [] },
  { name: "stored Nave home", path: home, system: "dark", stored: "light", expected: [] },
  { name: "system Nave home", path: home, system: "light", expected: [] },
]) {
  test(`cold texture preloads on ${name}`, { tag: "@webkit" }, async ({ page }) => {
    if (width) await page.setViewportSize({ width, height: height || 800 });
    await page.emulateMedia({ colorScheme: system });
    if (stored) await page.addInitScript(value => localStorage.setItem("office-theme", value), stored);

    const requests = [];
    const warnings = [];
    page.on("request", request => {
      if (texture.test(request.url())) requests.push(request.url());
    });
    page.on("console", message => {
      if (/preload/i.test(message.text()) && texture.test(message.text())) warnings.push(message.text());
    });

    if (expected.length) {
      // Even with CSS held, all the images should already be on the wire.
      let release;
      const ready = new Promise(resolve => { release = resolve; });
      await page.route("**/style.css?*", async route => {
        await ready;
        await route.continue();
      });
      try {
        await page.goto(path, { waitUntil: "commit" });
        await expect.poll(() => requests.length).toBe(expected.length);
      } finally {
        release();
      }
      await page.waitForLoadState();
    } else {
      await page.goto(path);
    }

    const links = await page.locator('link[rel="preload"][as="image"]').evaluateAll(nodes => nodes.map(link => link.href));
    expect(links.map(url => url.match(texture)?.[1]).sort()).toEqual(expected);
    for (const url of links) expect(url).toMatch(/\.webp\?v=[a-f0-9]{12}$/);
    if (expected.length) {
      await expect.poll(() => requests.slice().sort()).toEqual(links.slice().sort());
      // Chromium warns of an unused preload by its own timer, some seconds
      // after load. No event says it has decided, so this one waits.
      await page.waitForTimeout(4000);
      expect(warnings).toEqual([]);
    } else {
      expect(requests.filter(url => url.includes("sky-wash"))).toEqual([]);
    }
  });
}
