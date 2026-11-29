"""Exercise the CI reuse decision with real Git state and stubbed GitHub API calls."""

import os
import subprocess
from pathlib import Path

import pytest
import yaml

from concert import ROOT


@pytest.fixture
def reuse(tmp_path):
    """Run the workflow's lookup with a local merge and controlled API evidence."""
    repo = tmp_path / "repo"
    repo.mkdir()

    def git(*args):
        return subprocess.check_output(["git", *args], cwd=repo, text=True).strip()

    git("init", "-q", "-b", "main")
    git("config", "user.name", "Test")
    git("config", "user.email", "test@example.com")
    git("commit", "-qm", "Base", "--allow-empty")
    git("switch", "-qc", "feature")
    (repo / "work").write_text("feature")
    git("add", "work")
    git("commit", "-qm", "Feature")
    feature = git("rev-parse", "HEAD")
    git("switch", "-q", "main")
    git("merge", "-q", "--no-ff", "--no-edit", "feature")
    merge = git("rev-parse", "HEAD")
    git("switch", "-qc", "changed", "HEAD^1")
    (repo / "other").write_text("independent change")
    git("add", "other")
    git("commit", "-qm", "Other work")
    git("merge", "-q", "--no-ff", "--no-edit", "feature")
    diff_merge = git("rev-parse", "HEAD")

    workflow = yaml.safe_load(Path(ROOT, ".github/workflows/ci.yml").read_text())
    steps = workflow["jobs"]["verify"]["steps"]
    script = next(step["run"] for step in steps if step.get("id") == "reuse")
    stub = tmp_path / "gh"
    stub.write_text(
        """#!/usr/bin/env python3
import os
import sys
args = sys.argv
if any("ci.yml/runs" in arg for arg in args):
    assert "event=pull_request" in args and "status=success" in args
    if os.environ["CASE"] == "unavailable":
        raise SystemExit(1)
    if f"head_sha={os.environ['PR_HEAD']}" in args:
        print("42", "2")
elif any(arg.endswith("/42/artifacts") for arg in args):
    if os.environ["CASE"] == "match":
        print("verified-ci-" + os.environ["FINGERPRINT"] + "-2")
    elif os.environ["CASE"] == "older-attempt":
        print("verified-ci-" + os.environ["FINGERPRINT"] + "-1")
    elif os.environ["CASE"] == "wrong-tree":
        print("verified-ci-" + "a" * 64 + "-2")
"""
    )
    stub.chmod(0o755)

    def run(case, landing):
        output = tmp_path / "output"
        output.write_text("")
        subprocess.run(
            ["bash", "-euo", "pipefail", "-c", script],
            cwd=repo,
            env={
                **os.environ,
                "CASE": case,
                "FINGERPRINT": "b" * 64,
                "GITHUB_OUTPUT": str(output),
                "GITHUB_REPOSITORY": "example/concert",
                "GITHUB_SHA": {
                    "direct": feature,
                    "merge": merge,
                    "changed": diff_merge,
                }[landing],
                "PATH": f"{tmp_path}{os.pathsep}{os.environ['PATH']}",
                "PR_HEAD": feature,
            },
            check=True,
        )
        return output.read_text()

    return run


@pytest.mark.parametrize(
    ("case", "landing", "expected"),
    [
        ("match", "merge", "reuse=true\n"),
        ("match", "direct", "reuse=true\n"),
        ("wrong-tree", "merge", ""),
        ("unavailable", "merge", ""),
        ("no-evidence", "merge", ""),
        ("older-attempt", "merge", ""),
        ("match", "changed", ""),
    ],
)
def test_main_reuses_only_exact_verification(reuse, case, landing, expected):
    assert reuse(case, landing) == expected
