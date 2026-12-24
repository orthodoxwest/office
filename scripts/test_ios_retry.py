#!/usr/bin/env python3
"""Tests for scripts/ios_retry.py: only a Mac that never started is re-run, and only once."""

import pathlib
import re
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import ios_retry  # noqa: E402

IOS = (pathlib.Path(__file__).resolve().parent.parent / ".github/workflows/ios.yml").read_text()
MAC, STORE = "Build, unit tests and snapshots", "App Store / probe screenshots"
SHA = "a" * 40


def job(name, conclusion="success", failed_step=None, id=1):
    steps = [] if conclusion == "cancelled" and not failed_step else [{"name": "Set up job", "conclusion": "success"}]
    if failed_step:
        steps += [{"name": failed_step, "conclusion": "failure"}, {"name": "Upload", "conclusion": "failure"}]
    return {"id": id, "name": name, "conclusion": conclusion, "steps": steps}


GATE = job("iOS", "failure", "Summarize iOS check")


class Stand(ios_retry.Client):
    def __init__(self, jobs, newer=False, message="The job was not acquired by Runner of type hosted", **run):
        self.repo = "o/r"
        self.job_list, self.has_newer, self.message = jobs, newer, message
        self.the_run = {"path": ".github/workflows/ios.yml", "status": "completed", "conclusion": "failure",
                        "event": "pull_request", "run_attempt": 1, "head_repository": {"full_name": "o/r"},
                        "head_branch": "b", "head_sha": SHA, "html_url": "https://x/1",
                        "pull_requests": [{"number": 5}], **run}
        self.reruns, self.comments = 0, []

    def run(self, run_id):
        return self.the_run

    def jobs(self, run_id):
        return self.job_list

    def annotations(self, job_id):
        return [{"message": self.message}]

    def newer(self, run):
        return self.has_newer

    def rerun_failed(self, run_id):
        self.reruns += 1

    def comment(self, number, body):
        self.comments.append((number, body))


class RetryTest(unittest.TestCase):
    def reruns(self, *args, **kwargs):
        stand = Stand(*args, **kwargs)
        ios_retry.retry(stand, 1)
        self.assertEqual(len(stand.comments), stand.reruns)
        return stand.reruns

    def test_a_job_no_mac_took_is_rerun_and_the_pull_request_told(self):
        stand = Stand([job(STORE, "skipped"), job(MAC, "cancelled"), GATE])
        ios_retry.retry(stand, 1)
        self.assertEqual(stand.reruns, 1)
        self.assertEqual(stand.comments[0][0], 5)
        self.assertIn(MAC, stand.comments[0][1])

    def test_a_run_of_the_merge_queue_comments_without_rerunning(self):
        for extra in [
            dict(event="merge_group", pull_requests=[], head_branch="gh-readonly-queue/master/pr-1198-" + SHA),
            dict(event="pull_request", pull_requests=[], head_branch="gh-readonly-queue/master/pr-1198-" + SHA),
            dict(event="merge_group", pull_requests=[{"number": 1198}], head_branch=None),
        ]:
            with self.subTest(**extra):
                stand = Stand([job(MAC, "cancelled"), GATE], **extra)
                said = ios_retry.retry(stand, 1)
                self.assertEqual(stand.reruns, 0)
                self.assertIn("not re-run", said)
                self.assertEqual(len(stand.comments), 1)
                self.assertEqual(stand.comments[0][0], 1198)
                self.assertIn("queue it again", stand.comments[0][1])
                self.assertIn("Merge when ready", stand.comments[0][1])

    def test_missing_head_branch_does_not_crash(self):
        stand = Stand([job(MAC, "cancelled"), GATE], head_branch=None)
        ios_retry.retry(stand, 1)
        self.assertEqual(stand.reruns, 1)
        self.assertEqual(len(stand.comments), 1)
        client = ios_retry.Client("o/r", "tok")
        self.assertFalse(client.newer({"id": 1, "head_branch": None}))

    def test_a_simulator_that_did_not_boot_is_rerun(self):
        self.assertEqual(self.reruns([job(MAC, "failure", "Boot the iPad simulator"), GATE]), 1)

    def test_anything_that_ran_the_app_or_built_it_is_not(self):
        for step in ["Build the app and its tests", "Run unit tests and render phone snapshots", "Render iPad snapshots"]:
            self.assertIn(f"- name: {step}\n", IOS)
            self.assertEqual(self.reruns([job(MAC, "failure", step), GATE]), 0, step)
            # Nor beside a job whose Mac never started.
            self.assertEqual(self.reruns([job(MAC, "failure", step), job(STORE, "cancelled"), GATE]), 0, step)

    def test_an_ipad_that_did_not_boot_is_only_after_a_phone_whose_tests_passed(self):
        def steps(phone, ipad):
            return [{"name": "Run unit tests and render phone snapshots", "conclusion": phone},
                    {"name": "Boot the iPad simulator", "conclusion": ipad}]
        mac = job(MAC, "failure")
        for phone, ipad, expected in [("success", "failure", 1), ("failure", "failure", 0), ("success", "cancelled", 0)]:
            self.assertEqual(self.reruns([{**mac, "steps": steps(phone, ipad)}, GATE]), expected, (phone, ipad))

    def test_changed_screenshots_are_not(self):
        self.assertIn("- name: Fail if the screenshots differ\n", IOS)
        report = job("Compare and publish the screenshots", "failure", "Fail if the screenshots differ")
        self.assertEqual(self.reruns([job(MAC), report, GATE]), 0)

    def test_a_job_cancelled_for_another_reason_is_not(self):
        self.assertEqual(self.reruns([job(MAC, "cancelled"), GATE], message="The operation was canceled."), 0)

    def test_only_the_first_attempt_of_the_branchs_newest_run_here_is(self):
        jobs = [job(MAC, "cancelled"), GATE]
        self.assertEqual(self.reruns(jobs, run_attempt=2), 0)
        self.assertEqual(self.reruns(jobs, newer=True), 0)
        self.assertEqual(self.reruns(jobs, conclusion="cancelled"), 0)
        self.assertEqual(self.reruns(jobs, head_repository={"full_name": "fork/r"}), 0)

    def test_the_names_are_ios_ymls(self):
        for name in ios_retry.DOWNSTREAM:
            self.assertRegex(IOS, rf"(?m)^    name: {re.escape(name)}$")
        for step in ios_retry.BOOT_STEPS:
            body = IOS.split(f"- name: {step}\n")[1].split("- name:")[0]
            commands = [line.strip() for line in body.split("run: |")[1].split("\n\n")[0].splitlines() if line.strip()]
            self.assertEqual([c for c in commands if not c.startswith(("echo ", "start="))],
                             [f'./screenshots.sh booted "${"PHONE" if "phone" in step else "IPAD"}"'])


if __name__ == "__main__":
    unittest.main()
