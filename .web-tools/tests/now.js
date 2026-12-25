// The instant the test server's clock is fixed at (OFFICE_NOW; see
// playwright.config.mjs and scripts/test-visual.sh). A date no test opens, so
// that no test's page is today by chance. Each browser's clock starts there too
// (tests/test.js) and runs on; a test that needs it to stand still pins it
// (page.clock.setFixedTime(SERVER_NOW)).
export const SERVER_NOW = "2026-08-26T15:00:00-04:00";

// SERVER_NOW's day in New York, the reporting zone, `offsetDays` away.
export function serverDay(offsetDays = 0) {
  return new Date(Date.parse(SERVER_NOW) + offsetDays * 864e5).toLocaleDateString("en-CA", { timeZone: "America/New_York" });
}
