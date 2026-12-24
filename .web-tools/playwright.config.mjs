import { defineConfig } from "@playwright/test";
import { SERVER_NOW } from "./tests/now.js";

const baseURL = process.env.PLAYWRIGHT_BASE_URL || "http://127.0.0.1:18159";
const externalServer = Boolean(process.env.PLAYWRIGHT_EXTERNAL_SERVER);
// The server runs from the checkout, where cargo puts the binary unless CARGO_TARGET_DIR says otherwise.
const targetDir = process.env.CARGO_TARGET_DIR || "target";
const serverCommand = `${targetDir}/release/office serve 127.0.0.1:18159`;
// Separate CI invocations must retain both reports and their failure traces.
const outputRoot = process.env.PLAYWRIGHT_SUITE
  ? `../output/playwright/${process.env.PLAYWRIGHT_SUITE}`
  : "../output/playwright";

export default defineConfig({
  testDir: "./tests",
  outputDir: `${outputRoot}/test-results`,
  fullyParallel: true,
  forbidOnly: Boolean(process.env.CI),
  // A test that only passes on a retry is a flake to fix, not a pass.
  retries: 0,
  workers: process.env.CI ? 1 : undefined,
  reporter: [
    ["line"],
    ["html", { outputFolder: `${outputRoot}/report`, open: "never" }],
  ],
  expect: {
    toHaveScreenshot: {
      animations: "disabled",
      caret: "hide",
      maxDiffPixelRatio: 0.0005,
    },
  },
  use: {
    baseURL,
    locale: "en-US",
    timezoneId: "America/New_York",
    serviceWorkers: "block",
    trace: "retain-on-failure",
    screenshot: "only-on-failure",
  },
  webServer: externalServer
    ? undefined
    : {
        command: `mkdir -p output/playwright && ${serverCommand}`,
        cwd: "..",
        env: {
          ...process.env,
          OFFICE_USAGE_DB: process.env.OFFICE_USAGE_DB || "output/playwright/usage.sqlite",
          // The server's clock stands still (apps/office-web web_time.rs), so
          // what it renders for "now" never turns with the hour the suite runs.
          OFFICE_NOW: SERVER_NOW,
        },
        url: baseURL,
        reuseExistingServer: !process.env.CI,
        timeout: 120_000,
      },
  projects: [
    {
      name: "mobile-chromium",
      use: {
        browserName: "chromium",
        viewport: { width: 390, height: 844 },
        hasTouch: true,
        isMobile: true,
        colorScheme: "light",
      },
    },
    // Safari's engine runs the behaviour suite only: pixel snapshots differ
    // between engines by design, and the visual suite pins Chromium's. Needs
    // `npx playwright install webkit` locally (the CI container has it).
    {
      name: "mobile-webkit",
      testIgnore: "visual.spec.js",
      // The CI shards allow four workers. With four WebKit pages competing
      // for raster time, a single crown screenshot can take over two seconds.
      workers: process.env.CI ? 2 : undefined,
      // WebKit lays out the long hours some three times slower than Chromium.
      timeout: 60_000,
      use: {
        browserName: "webkit",
        viewport: { width: 390, height: 844 },
        hasTouch: true,
        isMobile: true,
        colorScheme: "light",
      },
    },
  ],
});
