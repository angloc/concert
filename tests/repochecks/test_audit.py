"""Keep Decision 0042 limited to the reviewed dependency and advisory."""

import json
import subprocess
from datetime import date

import pytest

from repochecks import audit


@pytest.mark.parametrize(
    "change",
    [
        "accepted",
        "expired",
        "fixed",
        "version",
        "package",
        "other",
        "clean",
        "error",
        "missing",
        "skipped",
    ],
)
def test_audit_exception(monkeypatch, change):
    """Only one unpatched finding on the reviewed pin can pass before expiry."""
    today = date(2027, 1, 21)
    finding = {"id": "CVE-2026-137940", "fix_versions": []}
    package = {"name": "pillow", "version": "13.0.0", "vulns": [finding]}
    deps = [
        {"name": "concert", "skip_reason": "distribution marked as editable"},
        package,
    ]
    status = 1
    match change:
        case "expired":
            today = date(2027, 1, 22)
        case "fixed":
            finding["fix_versions"] = ["13.0.1"]
        case "version":
            package["version"] = "13.0.1"
        case "package":
            package["name"] = "other"
        case "other":
            package["vulns"].append({"id": "another", "fix_versions": []})
        case "clean":
            package["vulns"] = []
            status = 0
        case "error":
            status = 2
        case "skipped":
            deps.append({"name": "other", "skip_reason": "lookup failed"})

    def run(args, **kwargs):
        output = "" if change == "missing" else json.dumps({"dependencies": deps})
        return subprocess.CompletedProcess(args, status, output)

    monkeypatch.setattr(subprocess, "run", run)
    assert (audit.check(today) == 0) == (change == "accepted")
