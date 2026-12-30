"""Exercise CI decisions against real Git history and controlled GitHub evidence."""

import os
import subprocess
from pathlib import Path

import pytest
import yaml

from concert_tools import ROOT


@pytest.fixture
def ci(tmp_path):
    """Run the CI workflow's shell steps against a temporary repository."""
    repo = tmp_path / "repo"
    repo.mkdir()

    def git(*args):
        return subprocess.check_output(["git", *args], cwd=repo, text=True).strip()

    git("init", "-q", "-b", "main")
    git("config", "user.name", "Test")
    git("config", "user.email", "test@example.com")
    git("commit", "-qm", "Base", "--allow-empty")
    base = git("rev-parse", "HEAD")
    git("switch", "-qc", "feature")
    (repo / "work").write_text("feature")
    git("add", "work")
    git("commit", "-qm", "Feature")
    head = git("rev-parse", "HEAD")
    git("commit", "-qm", "Empty", "--allow-empty")
    empty = git("rev-parse", "HEAD")
    git("switch", "-q", "main")
    git("merge", "-q", "--no-ff", "--no-edit", "feature")
    merge = git("rev-parse", "HEAD")
    git("switch", "-qc", "squash", base)
    (repo / "other").write_text("change from the base branch")
    git("add", "other")
    git("commit", "-qm", "Other")
    git("merge", "--squash", "feature")
    git("commit", "-qm", "Squashed feature")
    squash = git("rev-parse", "HEAD")

    workflow = yaml.safe_load(Path(ROOT, ".github/workflows/ci.yml").read_text())
    stub = tmp_path / "gh"
    stub.write_text("""#!/usr/bin/env python3
import os
import sys

args = sys.argv
case = os.environ["CASE"]
if any(arg.endswith("/actions/artifacts") for arg in args):
    if case == "unavailable":
        sys.exit(1)
    assert "--paginate" in args
    assert f"name=verified-ci-tree-{os.environ['TREE']}" in args
    if case in {"match", "other-workflow", "other-tree", "landed"}:
        print("42", os.environ["HEAD"], sep="\t")
elif any(arg.endswith("/actions/runs/42") for arg in args):
    print("other.yml" if case == "other-workflow" else ".github/workflows/ci.yml")
elif any("/git/commits/" in arg for arg in args):
    print("unrelated" if case in {"other-tree", "landed"} else os.environ["TREE"])
elif any("/commits/" in arg and arg.endswith("/pulls") for arg in args):
    if case == "landed":
        print(os.environ["HEAD"])
""")
    stub.chmod(0o755)

    def run(job, step_id, landing, *, case="miss", before="base", branch_head="head"):
        step = next(s for s in workflow["jobs"][job]["steps"] if s.get("id") == step_id)
        refs = {
            "base": base,
            "head": head,
            "empty": empty,
            "merge": merge,
            "squash": squash,
        }
        sha = refs[landing]
        tree = git("rev-parse", f"{sha}^{{tree}}")
        git("checkout", "-q", "--detach", sha)
        output = tmp_path / "output"
        output.write_text("")
        result = subprocess.run(
            ["bash", "-euo", "pipefail", "-c", step["run"]],
            cwd=repo,
            env={
                **os.environ,
                "BASE": refs[before] if before else "",
                "CASE": case,
                "GITHUB_OUTPUT": str(output),
                "GITHUB_REPOSITORY": "example/concert",
                "GITHUB_SHA": sha,
                "HEAD": head,
                "PATH": f"{tmp_path}{os.pathsep}{os.environ['PATH']}",
                "PR_HEAD": refs[branch_head] if branch_head else "",
                "TREE": tree,
            },
            check=False,
        )
        return result.returncode, output.read_text().splitlines()

    return run


@pytest.mark.parametrize(
    ("landing", "before", "unchanged"),
    [
        ("empty", "head", True),
        ("empty", "base", False),
        ("merge", "base", False),
        ("merge", None, False),
        ("empty", None, True),
        ("merge", "head", True),
    ],
)
def test_no_file_change_uses_the_integration_baseline(ci, landing, before, unchanged):
    status, outputs = ci("tree", "tree", landing, before=before)
    assert status == 0
    assert f"unchanged={str(unchanged).lower()}" in outputs


@pytest.mark.parametrize(
    ("case", "landing", "branch_head", "expected"),
    [
        ("match", "merge", "", ["reuse=true"]),
        ("match", "head", "head", ["reuse=true"]),
        ("match", "empty", "", ["reuse=true"]),
        ("other-workflow", "merge", "", []),
        ("other-tree", "empty", "", []),
        ("landed", "squash", "", ["reuse=true"]),
        ("other-tree", "squash", "", []),
        ("miss", "head", "head", []),
    ],
)
def test_both_events_reuse_only_matching_ci_evidence(
    ci, case, landing, branch_head, expected
):
    assert ci("verify", "reuse", landing, case=case, branch_head=branch_head) == (
        0,
        expected,
    )


def test_ci_does_not_recheck_when_evidence_lookup_fails(ci):
    status, outputs = ci("verify", "reuse", "head", case="unavailable")
    assert status != 0
    assert outputs == []
