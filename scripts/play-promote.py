#!/usr/bin/env python3
"""Move the Android app up Google Play's tracks: Closed testing, Internal hold, production.

Run by .github/workflows/play.yml and .github/workflows/play-promote.yml; see apps/android/README.md
("Publishing from CI", "Promoting to production"). Every merge goes straight to Closed testing
(`alpha`, via play.yml) so testers get it as soon as Google reviews it, while Internal testing
(`internal`) holds one Closed-testing build back so Play's API can still promote it after --min-age
hours even when newer merges have replaced Closed testing.

  upload-tracks  Used by play.yml before uploading --version-code. Chooses `alpha,internal` when
                 Internal testing does not already hold a tested build newer than production, or
                 `alpha` alone when it does (leaving the held build undisturbed), and stamps the
                 release name ("0.1.<code> tested from YYYY-MM-DDTHH:MMZ").
  auto           Once a day. If production has a staged rollout this script started at least
                 --stage-hours ago, finish it (all users); while it is younger, wait. Otherwise,
                 pick the newest build on Closed testing or held on Internal testing that is newer
                 than production's and has been on Closed testing at least --min-age hours, and
                 release it to --rollout of users. A halted rollout, or a staged one started
                 elsewhere, is left alone, and nothing newer goes out until it is finished, resumed
                 or replaced in Play Console. Then (unless production is halted), if Closed testing
                 has a build newer than production and either Internal testing holds nothing newer
                 than production or Closed testing's build is already mature and newer than the
                 held one, copy Closed testing's build (with its original `tested from` timestamp)
                 to Internal testing so newer merges cannot evict it before promotion.
  manual         Release --version-code (default: Closed testing's newest) to --rollout of users now.

Nothing is rebuilt: each track gets a bundle Play already has, by its version code. Play's API can
release only a bundle some track still holds, which is why Internal testing holds one build back
while Closed testing takes every merge immediately. Only Internal testing releases carrying a
`tested from` timestamp count as held Closed-testing builds (an unstamped direct internal upload is
never promoted to production and is replaced by the next Closed-testing hold).

Production's release notes are the note files under release-notes/ added since production's newest
completed build (scripts/release_notes.py): a staged, halted or replaced release may never reach
everyone, so its notes go again with the next. Each run writes production's completed build as the
step output `live`, and the workflow's next step tags it (android/0.1.<code>). A release is named
with the time it entered Closed testing or started rolling out ("0.1.120 tested from
2026-11-12T15:00Z", "0.1.120 staged 2026-11-12T15:00Z"), which is how a later run knows its age; a
build put on Closed testing some other way counts as a day old. Google's review comes out of those
times. --dry-run reads Play and says what it would do.

Needs PLAY_SERVICE_ACCOUNT_JSON (the Play upload's service account).
"""

from __future__ import annotations

import argparse
import datetime as dt
import json
import os
import re
import sys

import release_notes

PACKAGE = "org.orthodoxwest.office"
API = f"https://androidpublisher.googleapis.com/androidpublisher/v3/applications/{PACKAGE}"
TESTING = "alpha"  # Closed testing
INTERNAL = "internal"  # Holds one Closed-testing build back for promotion
PRODUCTION = "production"
STAGED = re.compile(r"staged (\d{4}-\d\d-\d\dT\d\d:\d\dZ)")
TESTED = re.compile(r"tested from (\d{4}-\d\d-\d\dT\d\d:\d\dZ)")


def log(msg: str) -> None:
    print(msg, flush=True)


def summary(msg: str) -> None:
    log(msg)
    path = os.environ.get("GITHUB_STEP_SUMMARY")
    if path:
        with open(path, "a", encoding="utf-8") as f:
            f.write(msg + "\n")


class Play:
    def __init__(self, key_json: str):
        # Imported here so the tests run without the Google client.
        from google.auth.transport.requests import AuthorizedSession
        from google.oauth2 import service_account

        creds = service_account.Credentials.from_service_account_info(
            json.loads(key_json), scopes=["https://www.googleapis.com/auth/androidpublisher"]
        )
        self.http = AuthorizedSession(creds)
        self.edit = self._call("POST", "/edits")["id"]

    def _call(self, method: str, path: str, body: dict | None = None) -> dict:
        r = self.http.request(method, API + path, json=body)
        if r.status_code >= 400:
            sys.exit(f"::error::Play API {method} {path}: {r.status_code} {r.text}")
        return r.json() if r.content else {}

    def track(self, name: str) -> list[dict]:
        return self._call("GET", f"/edits/{self.edit}/tracks/{name}").get("releases", [])

    def put(self, track: str, release: dict) -> None:
        self._call("PUT", f"/edits/{self.edit}/tracks/{track}", {"track": track, "releases": [release]})

    def commit(self) -> None:
        self._call("POST", f"/edits/{self.edit}:commit")

    def abandon(self) -> None:
        self.http.request("DELETE", API + f"/edits/{self.edit}")


def codes(release: dict) -> list[int]:
    return [int(c) for c in release.get("versionCodes", [])]


def newest(releases: list[dict], statuses: tuple[str, ...]) -> tuple[int, dict] | None:
    """The highest version code among releases in the given statuses, with its release."""
    best = None
    for r in releases:
        if r.get("status") in statuses:
            for c in codes(r):
                if best is None or c > best[0]:
                    best = (c, r)
    return best


def now() -> dt.datetime:
    return dt.datetime.now(dt.timezone.utc)


def named_at(release: dict, pattern: re.Pattern) -> dt.datetime | None:
    """When this workflow made a release, from its name; None for one made elsewhere."""
    m = pattern.search(release.get("name", ""))
    return dt.datetime.strptime(m.group(1), "%Y-%m-%dT%H:%MZ").replace(tzinfo=dt.timezone.utc) if m else None


def tested_name(code: int, at: dt.datetime) -> str:
    return f"0.1.{code} tested from {at:%Y-%m-%dT%H:%MZ}"


def held_tested(releases: list[dict]) -> tuple[int, dict, dt.datetime] | None:
    """The newest completed build on Internal testing that carries a `tested from` timestamp."""
    best = None
    for r in releases:
        if r.get("status") == "completed":
            since = named_at(r, TESTED)
            if since is None:
                continue
            for c in codes(r):
                if best is None or c > best[0]:
                    best = (c, r, since)
    return best


def notes_between(shipped: int, commit: str | None) -> list[dict]:
    """Play's release notes for the build of `commit`: the notes added since `shipped`, production's
    newest completed build (0: none). A build not on master gets the standing line."""
    if commit is None:
        return [{"language": "en-US", "text": release_notes.DEFAULT_NOTES}]
    base = release_notes.commit_of(shipped) if shipped else None
    if shipped and base is None:
        base = release_notes.latest_tag("android", commit)
    return [{"language": "en-US", "text": release_notes.release_text("android", base, commit)}]


def release_of(code: int, fraction: float, notes: list[dict]) -> dict:
    """A production release of `code`."""
    rel: dict = {"versionCodes": [str(code)], "status": "completed"}
    if notes:
        rel["releaseNotes"] = notes
    if fraction < 1:
        rel["status"], rel["userFraction"] = "inProgress", fraction
        rel["name"] = f"0.1.{code} staged {now():%Y-%m-%dT%H:%MZ}"
    return rel


def output(name: str, value: str) -> None:
    path = os.environ.get("GITHUB_OUTPUT")
    if path:
        with open(path, "a", encoding="utf-8") as f:
            f.write(f"{name}={value}\n")


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("mode", choices=["auto", "manual", "upload-tracks"])
    ap.add_argument("--min-age", type=float, default=24.0, help="hours a build is on Closed testing before production gets it (auto)")
    ap.add_argument("--rollout", type=float, default=0.2, help="share of users for a new release, above 0 and at most 1")
    ap.add_argument("--stage-hours", type=float, default=40.0, help="hours a staged rollout runs before it is finished (auto)")
    ap.add_argument("--version-code", type=int, default=0, help="the build to release (manual; default Closed testing's newest) or upload (upload-tracks)")
    ap.add_argument("--notes", default="", help="What's new (manual); empty uses the notes in release-notes/ since production's last completed build")
    ap.add_argument("--dry-run", action="store_true")
    args = ap.parse_args()
    if args.mode == "upload-tracks":
        if not args.version_code:
            sys.exit("::error::--version-code is required for upload-tracks")
        play = Play(os.environ["PLAY_SERVICE_ACCOUNT_JSON"])
        try:
            production = play.track(PRODUCTION)
            internal = play.track(INTERNAL)
        finally:
            play.abandon()
        live = newest(production, ("completed", "inProgress", "halted"))
        live_code = live[0] if live else 0
        held = held_tested(internal)
        held_code = held[0] if held else 0
        tracks = TESTING if held_code > live_code else f"{TESTING},{INTERNAL}"
        name = tested_name(args.version_code, now())
        log(f"Production: {live_code or 'nothing'}; Internal hold: {held_code or 'nothing'} -> tracks={tracks}, name={name}")
        output("tracks", tracks)
        output("name", name)
        return
    if not 0 < args.rollout <= 1:
        sys.exit(f"::error::rollout must be above 0 and at most 1, not {args.rollout}")
    custom_notes = args.notes.strip()
    if len(custom_notes) > release_notes.LIMITS["android"]:
        sys.exit(f"::error::Release notes are {len(custom_notes)} characters; Play takes at most {release_notes.LIMITS['android']}")

    play = Play(os.environ["PLAY_SERVICE_ACCOUNT_JSON"])
    testing, production = play.track(TESTING), play.track(PRODUCTION)
    live = newest(production, ("completed", "inProgress", "halted"))
    live_code = live[0] if live else 0
    # The notes count from what everyone has: a staged, halted or rejected release may not reach them.
    shipped = (newest(production, ("completed",)) or (0, None))[0]
    log(f"Closed testing: {[(r.get('status'), codes(r)) for r in testing]}")
    log(f"Production: {[(r.get('status'), codes(r), r.get('userFraction')) for r in production]}")

    def emit_tag(code: int) -> None:
        if code and not args.dry_run and not release_notes.has_tag("android", f"0.1.{code}", code):
            output("live", str(code))

    release = None
    halted: list[dict] = []
    held: tuple[int, dict, dt.datetime] | None = None
    on_testing = newest(testing, ("completed",))
    if args.mode == "manual":
        code = args.version_code or (newest(testing, ("completed", "inProgress")) or (0, None))[0]
        if not code:
            sys.exit("::error::Closed testing has no release to promote")
        if code < live_code:
            sys.exit(f"::error::Production already has {live_code}, newer than {code}")
        notes = ([{"language": "en-US", "text": custom_notes}] if custom_notes
                 else notes_between(shipped, release_notes.commit_of(code)))
        release = release_of(code, args.rollout, notes)
        message = f"Releasing {code} to {args.rollout:.0%} of production"
    else:
        internal = play.track(INTERNAL)
        held = held_tested(internal)
        log(f"Internal hold: {held[0] if held else 'nothing'}")
        halted = [r for r in production if r.get("status") == "halted"]
        staged = [r for r in production if r.get("status") == "inProgress"]
        if halted:
            summary(f"Production's rollout of {codes(halted[0])} is halted; nothing promoted until it is resumed or replaced.")
        elif staged:
            started = named_at(staged[0], STAGED)
            if started is None:
                summary(f"Production's staged rollout of {codes(staged[0])} was started outside this workflow; "
                        "finish or replace it in Play Console, or with a manual run, and promotion resumes.")
            elif now() - started < dt.timedelta(hours=args.stage_hours):
                summary(f"The staged rollout of {codes(staged[0])} started {started:%Y-%m-%d %H:%M} UTC; "
                        f"it is finished once it has run {args.stage_hours:g} hours.")
            else:
                release = {k: v for k, v in staged[0].items() if k != "userFraction"} | {"status": "completed"}
                message = f"Finishing the staged rollout of {codes(staged[0])}: all users now get it"
        else:
            candidates: dict[int, tuple[dict, dt.datetime | None]] = {}
            if held and held[0] > live_code:
                candidates[held[0]] = (held[1], held[2])
            if on_testing and on_testing[0] > live_code:
                t_code, t_rel = on_testing
                t_since = named_at(t_rel, TESTED)  # None: put there by hand, or manual upload
                if t_code not in candidates or (t_since is not None and (candidates[t_code][1] is None or t_since < candidates[t_code][1])):
                    candidates[t_code] = (t_rel, t_since)
            min_age = dt.timedelta(hours=args.min_age)
            mature = [c for c, (_, since) in candidates.items() if since is None or now() - since >= min_age]
            if mature:
                code = max(mature)
                release = release_of(code, args.rollout, notes_between(shipped, release_notes.commit_of(code)))
                message = f"Releasing {code} to {args.rollout:.0%} of production after its day on Closed testing"
            elif candidates:
                code, (_, since) = min(candidates.items(), key=lambda kv: (kv[1][1], kv[0]))
                summary(f"{code} reached Closed testing {since:%Y-%m-%d %H:%M} UTC; production gets it once it "
                        f"has been there {args.min_age:g} hours.")
            else:
                summary(f"Nothing to promote: production has {live_code or 'nothing'}, and Closed testing nothing newer.")

    # Holding back: keep a Closed-testing build on Internal testing so Play's API can still promote
    # it once it has spent --min-age hours on Closed testing even if newer merges have replaced
    # Closed testing. Refresh when nothing newer than production is held, or when Closed testing's
    # newest build is already mature and newer than the held one.
    hold = None
    if args.mode == "auto" and not halted and on_testing:
        alpha_code, alpha_rel = on_testing
        out = max([live_code, *codes(release or {})])
        held_code = held[0] if held else 0
        if alpha_code > out:
            alpha_since = named_at(alpha_rel, TESTED)
            min_age = dt.timedelta(hours=args.min_age)
            alpha_mature = alpha_since is None or now() - alpha_since >= min_age
            if held_code <= out or (alpha_code > held_code and alpha_mature):
                since = alpha_since if alpha_since is not None else now() - min_age
                hold = {"versionCodes": [str(alpha_code)], "status": "completed", "name": tested_name(alpha_code, since)}
                if alpha_rel.get("releaseNotes"):
                    hold["releaseNotes"] = alpha_rel["releaseNotes"]

    if release is None and hold is None:
        play.abandon()
        emit_tag(shipped)
        return
    if args.dry_run:
        if release:
            summary(f"Dry run: {message}")
            log(json.dumps(release, indent=2))
        if hold:
            summary(f"Dry run: holding {codes(hold)[0]} on Internal testing")
            log(json.dumps(hold, indent=2))
        play.abandon()
        return
    if release:
        play.put(PRODUCTION, release)
    if hold:
        play.put(INTERNAL, hold)
    play.commit()
    if hold:
        summary(f"Holding {codes(hold)[0]} on Internal testing until production catches up.")
    if release is None:
        emit_tag(shipped)
        return
    new = live_code not in codes(release)
    # A staged rollout was already reviewed when started; finishing it reaches everyone now.
    emit_tag(max(codes(release)) if (not new and release.get("status") == "completed") else shipped)
    summary(f"{message}." + (" Google reviews it before it reaches anyone." if new else ""))
    if release.get("releaseNotes"):
        summary("What's new:\n\n" + release["releaseNotes"][0]["text"])

if __name__ == "__main__":
    main()
