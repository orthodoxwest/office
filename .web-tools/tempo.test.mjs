// Run by make lint-js. Rust's render_blocks::tempo tests check the token
// definitions. This check covers their consumers, including multiline calls.
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { test } from "node:test";

const swift = "apps/ios/Office";
const kotlin = "apps/android/app/src/main/kotlin/org/orthodoxwest/office";
const web = "apps/office-web/static";

// Each entry exempts one occurrence in one file. Duplicates and stale
// exceptions fail. Avoid exempting a screen or an entire animation API.
const exceptions = {
  "style.css": [
    // The bar tracks successive scroll samples linearly.
    "transform 0.08s linear",
    // Theme change dims the room while the vault swaps at half time.
    "background-color 200ms ease, border-color 200ms ease, color 200ms ease, box-shadow 200ms ease, opacity 100ms ease",
    "var(--vault-dip, opacity 100ms ease)",
    // Reduced motion keeps end events working on browsers that require a duration.
    "animation-duration: 0.01ms !important",
    "transition-duration: 0.01ms !important",
    // First light is one choreographed sequence shared with the native artwork.
    "first-light-mark 1.8s ease-in-out",
    "first-light-glow 1.9s ease-in-out both",
    "first-light-star 650ms ease-in-out var(--light-delay, 0ms) both",
    "first-light-arch 1.7s ease-in-out 180ms both",
    "first-light-travel 1.7s ease-in-out 180ms both",
    "first-light-rule 1.68s ease-in-out 180ms both",
    // About and Usage follow the horologium's clock, including its station markers.
    ".about-horologium-stars { transition: opacity 0.45s ease",
    ".about-horologium-star { fill: var(--ornament); transition: opacity 0.25s ease",
    "transform 0.2s ease, opacity 0.2s ease, background 0.2s ease, border-color 0.2s ease",
    ".usage-horo-stars { transition: opacity 0.45s ease",
    ".usage-horo-sign { transition: opacity 0.25s ease",
    ".usage-horo-stop::after { transition: transform 0.2s ease, opacity 0.2s ease, border-color 0.2s ease",
  ],
  // The readout travels with the horologium's short or long sweep.
  "app.js": [
    "var VAULT_FADE_MS = 100", // theme change waits for the vault dip above
    "var duration = Math.abs(targetAngle - startAngle) > 100 ? 620 : 420",
    'duration: duration, easing: "ease-out"',
  ],
  "usage.js": ["const dur = Math.abs(target - start) > 100 ? 540 : 360"],
  "AboutScreen.swift": [".easeOut(duration: move.duration)", ".timingCurve(0.25, 0.1, 0.25, 1, duration: 0.45)"],
  "AboutScreen.kt": ["tween(duration, easing = FastOutSlowInEasing)", "tween(durationMillis = 450, easing = FastOutSlowInEasing)"],
  // Hour light advances a linear clock through the engine's own keyframes.
  "HomeScreen.kt": ["tween(total, easing = LinearEasing)"],
  // The crown play, first light and hour light sample their own clocks.
  // Their frame data and JS setTimeout watchdogs are outside the timing
  // APIs checked below. These literal sleeps also serve as timers.
  "FirstLight.swift": [".seconds(2)"], // release the welcome artwork
  "Chrome.swift": [".milliseconds(400)"], // suppress a brief loading message
  "MainActivity.kt": ["delay(400)"],
  "FeastScreens.swift": [".milliseconds(250)"], // search debounce
  "FeastScreens.kt": ["delay(250)"],
  "HourScreen.swift": [".milliseconds(20)", ".seconds(1)", ".seconds(5)"], // next frame, reading clock, screen sleep check
  "HourScreen.kt": ["delay(600)", "delay(5_000)"], // stop tracking placement, clear announcement
  "Prayed.kt": ["delay(1000)"], // reading clock
  "OfficeViewModel.kt": ["delay(60_000)"], // minute refresh
};

// Include inline CSS in JS and custom properties. Zero switches motion off.
const cssTime = /(?<![\w.])(?!0(?:ms|s)\b)\d*\.?\d+(?:ms|s)\b/g;
// Also catch a local constant used to hide a literal at the call site.
const localTime = /\b\w+(?:(?:Duration|Delay|Fade)(?:Ms|Millis)?|_(?:IN|OUT|FADE|DURATION|DELAY)_MS)\s*=\s*\d/g;
const patterns = {
  css: [cssTime, /\bease(?:-in|-out|-in-out)?\b/g],
  js: [
    cssTime,
    localTime,
    /\b(?:dur|duration|delay|endDelay)["']?\s*[:=]\s*[-.\d]/g,
    /\b(?:dur|duration|delay)\s*=\s*[^;]*\?\s*\d+/g,
    /\.animate\([^;]*?,\s*\d+\s*\)/g,
    /\beasing\s*:\s*["']ease/g,
  ],
  swift: [
    localTime,
    /\.(?:easeInOut|easeIn|easeOut|linear|spring|smooth|bouncy|snappy)\s*\(/g,
    /\b(?:withAnimation|animation)\((?:[^(){}]*[?:,]\s*|\s*)(?:Animation)?\.(?:default|easeInOut|easeIn|easeOut|linear|spring|smooth|bouncy|snappy|interactiveSpring|interpolatingSpring)\b|\bwithAnimation\s*(?:\(\s*\))?\s*\{/g,
    /\b(?:duration|delay|response|withDuration)\s*:\s*[\d.]/g,
    /\.(?:delay|milliseconds|seconds|nanoseconds)\(\s*[\d.]/g,
    /\bBeat\s*\(/g,
  ],
  kt: [
    localTime,
    /\btween(?:<[^>]+>)?\s*\((?!\s*Tempo\.)/g,
    /\b(?:durationMillis|delayMillis)\s*=\s*\d/g,
    /\bdelay\s*\(\s*\d/g,
    /\bBeat\s*\(/g,
  ],
};

function violations(file, source) {
  const ext = file.split(".").at(-1);
  let code = source.replace(/\/\*[\s\S]*?\*\//g, " ");
  if (ext !== "css") code = code.replace(/^\s*\/\/.*$/gm, "");
  code = code.replace(/\s+/g, " ");
  for (const allowed of exceptions[file] || []) {
    assert.ok(code.includes(allowed), file + " has a stale timing exception: " + allowed);
    code = code.replace(allowed, " ");
  }
  if (ext === "css") code = code.replace(/--tempo-[\w-]+:\s*[\d.]+ms;/g, "");
  return patterns[ext].flatMap(pattern => Array.from(code.matchAll(pattern), match =>
    code.slice(Math.max(0, match.index - 32), match.index + 60)));
}

for (const [dir, files] of [
  [web, ["style.css", "app.js", "usage.js"]],
  [swift, readdirSync(swift).filter(file => file.endsWith(".swift") && file !== "Tempo.swift")],
  [kotlin, readdirSync(kotlin).filter(file => file.endsWith(".kt") && file !== "Tempo.kt")],
]) {
  test(dir + " takes its motion from Tempo", () => {
    assert.ok(files.length);
    for (const file of files) {
      assert.deepEqual(violations(file, readFileSync(dir + "/" + file, "utf8")), [], file + " needs a Tempo beat");
    }
  });
}

test("raw timings fail even across lines", () => {
  for (const [file, example] of [
    ["example.css", "animation: pulse 0.05s;"],
    ["example.css", "transition:\n opacity .15s, color 140ms;"],
    ["example.js", "el.animate(frames, {\n duration: 90 });"],
    ["example.js", "el.animate(frames, 120)"],
    ["Example.swift", "withAnimation(.easeIn(\n duration: 0.18)) {}"],
    ["Example.swift", "withAnimation(reduceMotion ? nil : .default)"],
    ["Example.swift", ".animation(still ? nil : .easeInOut, value: x)"],
    ["Example.swift", "Animation.timingCurve(0, 0, 1, 1, duration: 0.2)"],
    ["Example.kt", "tween<Float>(\n 180, delayMillis = 60)"],
    ["Example.kt", "delay(250)"],
    ["Example.kt", "const val MONTH_IN_MS = 140"],
  ]) assert.ok(violations(file, example).length, example);
});
