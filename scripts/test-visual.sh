#!/usr/bin/env bash
# Run the visual shard from ci.yml with the same browser build and fonts.
set -euo pipefail
cd "$(dirname "$0")/.."

if ! command -v docker >/dev/null 2>&1; then
    echo "make test-visual requires Docker on PATH" >&2
    exit 1
fi

version=$(node -e '
  const { packages } = require("./.web-tools/package-lock.json");
  const version = packages["node_modules/playwright-core"]?.version ||
    packages["node_modules/@playwright/test"]?.version;
  if (!/^\d+\.\d+\.\d+$/.test(version)) throw Error("Invalid Playwright version in lockfile");
  console.log(version);
')

# Build and serve in the same image so neither the host nor Jammy needs to
# load a binary linked against another system's glibc. Keep host builds intact.
rust=rust:$(sed -n 's/^ARG RUST_VERSION=//p' Dockerfile)-bookworm
cache=office-visual-$(printf %s "$PWD" | cksum | cut -d' ' -f1)
docker run --rm -v "$PWD:/src:ro" -w /src -v "$cache:/cache" \
    -e CARGO_HOME=/cache/cargo -e CARGO_TARGET_DIR=/cache/target \
    "$rust" cargo build --locked --release -p office-cli

# Share only the container's loopback network. No published host port. The
# server's clock is fixed as the Playwright config fixes it (tests/now.js).
now=$(sed -n 's/^export const SERVER_NOW = "\(.*\)";$/\1/p' .web-tools/tests/now.js)
server=$(docker run --rm --init -d -v "$PWD/data:/src/data:ro" -w /src -v "$cache:/cache:ro" \
    -e OFFICE_USAGE_DB=/tmp/usage.sqlite -e OFFICE_NOW="$now" \
    "$rust" /cache/target/release/office serve 127.0.0.1:18159)
trap 'docker stop "$server" >/dev/null' EXIT

# Match CI's Chromium architecture even on Apple Silicon. Mount only the
# inputs, so this also works before the first npm install on the host.
snapshots=tests/visual.spec.js-snapshots
mode=ro
update=none
if [ "${UPDATE:-}" = 1 ]; then
    mode=rw
    update=changed
fi
mkdir -p output/playwright/visual
docker run --rm --init -i --platform linux/amd64 --network "container:$server" \
    -w /work/.web-tools \
    -v "$PWD/.web-tools/package.json:/work/.web-tools/package.json:ro" \
    -v "$PWD/.web-tools/package-lock.json:/work/.web-tools/package-lock.json:ro" \
    -v "$PWD/.web-tools/playwright.config.mjs:/work/.web-tools/playwright.config.mjs:ro" \
    -v "$PWD/.web-tools/tests:/work/.web-tools/tests:ro" \
    -v "$PWD/.web-tools/$snapshots:/work/.web-tools/$snapshots:$mode" \
    -v /work/.web-tools/node_modules \
    -v "$PWD/output/playwright/visual:/work/output/playwright/visual" \
    -e CI=1 -e PLAYWRIGHT_EXTERNAL_SERVER=1 -e PLAYWRIGHT_SUITE=visual \
    -e HOME=/tmp -e UPDATE_SNAPSHOTS="$update" \
    "mcr.microsoft.com/playwright:v${version}-jammy" sh -se <<'SH'
# Run as the caller so new reports and snapshots have the right owner.
uid=$(stat -c %u ../output/playwright/visual)
gid=$(stat -c %g ../output/playwright/visual)
chown "$uid:$gid" node_modules
exec setpriv --reuid="$uid" --regid="$gid" --clear-groups sh -ec '
    npm ci
    exec npm run test:ux -- tests/visual.spec.js --project=mobile-chromium --workers=2 --update-snapshots="$UPDATE_SNAPSHOTS"
'
SH
