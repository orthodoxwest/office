import { expect, test as base } from "@playwright/test";
import { SERVER_NOW } from "./now.js";

export { expect };

// Playwright's test, with every browser context's clock started at the
// server's (SERVER_NOW) and running on from there. On the host's clock a page a
// test opens by date became the browser's today when that day came round, and
// showed what only today's page shows (the ordo's gold row) or lost what it
// never shows (home's "not today" notice).
//
// Only Date moves: timers, frames and performance.now stay the browser's own,
// and a test that sets page.clock overrides this. A context that allows
// service workers keeps the host's clock, since a worker cannot be given
// another and must agree with its page on the day. Those tests take their day
// from the page (helpers.js deviceTodaySlug).
export const test = base.extend({
  browser: [async ({ browser }, use) => {
    const newContext = browser.newContext;
    browser.newContext = async function (options) {
      const context = await newContext.call(this, options);
      if (options?.serviceWorkers !== "allow") {
        await context.addInitScript(startClock, Date.parse(SERVER_NOW) - Date.now());
      }
      return context;
    };
    await use(browser);
    browser.newContext = newContext;
  }, { scope: "worker" }],
});

// Runs in the page, before its own scripts.
function startClock(offset) {
  const HostDate = window.Date;
  const now = () => HostDate.now() + offset;
  window.Date = new Proxy(HostDate, {
    construct: (target, args, newTarget) => Reflect.construct(target, args.length ? args : [now()], newTarget),
    apply: () => new HostDate(now()).toString(),
    get: (target, key, receiver) => (key === "now" ? now : Reflect.get(target, key, receiver)),
  });
}
