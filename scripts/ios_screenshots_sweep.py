#!/usr/bin/env python3
"""List the screenshots branches no open pull request needs (ios-screenshots-cleanup.yml).

ios.yml pushes a pull request's iOS screenshots to ci/ios-screenshots/<head branch>, and a manual
store-size or probe run's to the same name with -store or -probe. Such a branch goes once every
pull request from that head branch is closed. One whose head never had a pull request stays
(master's, and a branch still being worked on). Prints one branch a line.

  git ls-remote --heads REMOTE 'refs/heads/ci/ios-screenshots/*' | ios_screenshots_sweep.py
"""

import json
import os
import sys
import urllib.request

PREFIX = "refs/heads/ci/ios-screenshots/"
KEEP = {"master"}


def heads(name):
    """The head branches a screenshots branch could belong to: its own name, or without a suffix."""
    return [name] + [name.removesuffix(s) for s in ("-store", "-probe") if name.endswith(s)]


def stale(refs, states):
    """The refs to delete. `states` maps a head branch to the set of its pull requests' states."""
    gone = []
    for ref in refs:
        if not ref.startswith(PREFIX):
            continue
        names = heads(ref.removeprefix(PREFIX))
        if KEEP & set(names):
            continue
        found = set().union(*(states.get(n, set()) for n in names))
        if found == {"closed"}:
            gone.append(ref)
    return gone


def pull_states(repo, token):
    """{head branch: states of the pull requests from it}, forks' left out."""
    states, page = {}, 1
    while True:
        request = urllib.request.Request(
            f"https://api.github.com/repos/{repo}/pulls?state=all&per_page=100&page={page}",
            headers={"Accept": "application/vnd.github+json", "Authorization": f"Bearer {token}"})
        with urllib.request.urlopen(request, timeout=30) as resp:
            pulls = json.load(resp)
        for p in pulls:
            if (p["head"]["repo"] or {}).get("full_name") == repo:
                states.setdefault(p["head"]["ref"], set()).add(p["state"])
        if len(pulls) < 100:
            return states
        page += 1


if __name__ == "__main__":
    listed = [line.split("\t")[1].strip() for line in sys.stdin if "\t" in line]
    for branch in stale(listed, pull_states(os.environ["GITHUB_REPOSITORY"], os.environ["GH_TOKEN"])):
        print(branch)
