#!/usr/bin/env python3
"""Re-run an iOS run once when GitHub's Mac, not the change, is what failed (ios-retry.yml).

Two failures count: a job no macOS runner ever took, and a simulator that did not boot (the
iPad's, after the phone's tests, only when those passed). Every macOS job that failed must have failed that way: a test
failure, a changed screenshot, a build error or a time limit anywhere else is never re-run, since
an app that hangs looks just like a slow machine. Only a first attempt is re-run, and only while
its branch has no newer run: a re-run joins the workflow's concurrency group, where it would
cancel the newer commit's checks.

scripts/ci_gate.py asks the same question (`mac_never_started`), so a publisher waits for the
re-run instead of taking the first attempt's failure for the answer.

  ios_retry.py RUN_ID   in GitHub Actions, with GH_TOKEN (actions: write, checks: read,
                        contents: read, pull-requests: write)
"""

import json
import os
import re
import sys
import urllib.parse
import urllib.request

API = "https://api.github.com"
WORKFLOW = "ios.yml"
# ios.yml's jobs that only pass on what the macOS jobs did.
DOWNSTREAM = {"Compare and publish the screenshots", "Report the screenshot comparison", "iOS"}
BOOT_STEPS = {"Boot the phone simulator", "Boot the iPad simulator"}
NOT_ACQUIRED = "The job was not acquired by Runner"
PASSED = {"success", "skipped"}
MARKER = "<!-- ios-retry -->"


def reason(job, annotations):
    """Why GitHub's Mac is to blame for this failed job, or None if it is not."""
    failed = [s for s in job.get("steps") or [] if s.get("conclusion") not in PASSED | {None}]
    if failed:
        # The first step to fail decides; the ones after it only follow. A boot the job's own limit
        # cut off is "cancelled": earlier steps used up the time.
        first = failed[0]
        booting = first["name"] in BOOT_STEPS and first["conclusion"] == "failure"
        return "its simulator did not boot" if booting else None
    if job.get("steps"):
        return None
    if any(NOT_ACQUIRED in (a.get("message") or "") for a in annotations(job["id"])):
        return "no macOS runner took it"
    return None


def mac_never_started(jobs, annotations):
    """{job name: reason} when every failed macOS job failed for want of a working Mac, else {}."""
    failed = [j for j in jobs if j["name"] not in DOWNSTREAM
              and j.get("conclusion") not in PASSED | {None}]
    reasons = [(j["name"], reason(j, annotations)) for j in failed]
    return dict(reasons) if all(why for _, why in reasons) else {}


class Client:
    def __init__(self, repo, token):
        self.repo, self.token = repo, token

    def call(self, path, method="GET", body=None):
        request = urllib.request.Request(
            f"{API}/repos/{self.repo}/{path}", method=method,
            data=None if body is None else json.dumps(body).encode(),
            headers={"Accept": "application/vnd.github+json", "X-GitHub-Api-Version": "2022-11-28",
                     "Authorization": f"Bearer {self.token}"})
        with urllib.request.urlopen(request, timeout=30) as resp:
            text = resp.read()
        return json.loads(text) if text else None

    def run(self, run_id):
        return self.call(f"actions/runs/{run_id}")

    def jobs(self, run_id):
        return self.call(f"actions/runs/{run_id}/jobs?per_page=100")["jobs"]

    def annotations(self, job_id):
        return self.call(f"check-runs/{job_id}/annotations?per_page=100")

    def newer(self, run):
        """Whether the branch has a later run of the workflow, which a re-run could cancel."""
        head_branch = run.get("head_branch") or ""
        if not head_branch:
            return False
        path = f"actions/workflows/{WORKFLOW}/runs?branch={urllib.parse.quote(head_branch, safe='')}&per_page=20"
        return any(r["id"] > run["id"] for r in self.call(path)["workflow_runs"])

    def rerun_failed(self, run_id):
        self.call(f"actions/runs/{run_id}/rerun-failed-jobs", "POST")

    def comment(self, number, body):
        """Writes the pull request's one comment on re-runs, over the last if there is one."""
        page = 1
        while comments := self.call(f"issues/{number}/comments?per_page=100&page={page}"):
            for c in comments:
                if c["user"]["type"] == "Bot" and MARKER in (c["body"] or ""):
                    self.call(f"issues/comments/{c['id']}", "PATCH", {"body": body})
                    return
            page += 1
        self.call(f"issues/{number}/comments", "POST", {"body": body})


def retry(client, run_id):
    """Re-runs the run's failed jobs if they are the Mac's fault; says what it did."""
    run = client.run(run_id)
    if run["path"].split("@")[0].rsplit("/", 1)[-1] != WORKFLOW:
        return f"not {WORKFLOW}'s run"
    if run["status"] != "completed" or run["conclusion"] != "failure":
        return f"nothing to do: the run is {run['conclusion'] or run['status']}"
    if run["run_attempt"] != 1:
        return f"not re-run: this was attempt {run['run_attempt']}, and a run is re-run once"
    if (run.get("head_repository") or {}).get("full_name") != client.repo:
        return "not re-run: a fork's run"
    reasons = mac_never_started(client.jobs(run_id), client.annotations)
    if not reasons:
        return "not re-run: something other than GitHub's Mac failed"
    head_branch = run.get("head_branch") or ""
    queued = re.match(r"gh-readonly-queue/.+/pr-(\d+)-", head_branch)
    is_merge_group = run.get("event") == "merge_group" or queued is not None
    why = "; ".join(f"**{name}**: {what}" for name, what in sorted(reasons.items()))
    if is_merge_group:
        # GitHub deletes the ephemeral gh-readonly-queue branch as soon as a failing entry is
        # evicted, so re-running would always fail checkout and waste a Mac. Still tell the PR.
        numbers = [int(queued[1])] if queued else [pr["number"] for pr in run.get("pull_requests") or []]
        said = (f"{MARKER}\nGitHub's Mac failed before tests ran on {run['head_sha'][:7]}, not a test failure "
                f"([the iOS run]({run['html_url']}); {why}). The merge queue dropped this pull request "
                "and deleted its temporary queue branch, so the run was not re-run: queue it again "
                "(**Merge when ready**).")
        for number in numbers:
            client.comment(number, said)
        return f"not re-run: merge_group branch evicted. {why}."
    if client.newer(run):
        return "not re-run: its branch has a newer run"
    client.rerun_failed(run_id)
    said = (f"{MARKER}\nGitHub's Mac failed on {run['head_sha'][:7]}, not a test, so "
            f"[the iOS run]({run['html_url']}) was re-run once. {why}.")
    numbers = [pr["number"] for pr in run.get("pull_requests") or []]
    for number in numbers:
        client.comment(number, said)
    return f"re-run once. {why}."


if __name__ == "__main__":
    said = retry(Client(os.environ["GITHUB_REPOSITORY"], os.environ["GH_TOKEN"]), sys.argv[1])
    print(said)
    if summary := os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(summary, "a") as f:
            f.write(said + "\n")
