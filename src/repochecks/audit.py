"""Apply Decision 0042 to the unfiltered pip-audit report."""

import json
import subprocess
import sys
from datetime import UTC, date, datetime

_EXPIRES = date(2027, 1, 22)
_ACCEPTED = ("pillow", "13.0.0", "CVE-2026-137940", [])


def check(today: date) -> int:
    """Accept only the reviewed finding while the audit lists no fix."""
    result = subprocess.run(
        [
            sys.executable,
            "-m",
            "pip_audit",
            "--skip-editable",
            "--progress-spinner",
            "off",
            "--format",
            "json",
        ],
        stdout=subprocess.PIPE,
        text=True,
        check=False,
    )
    findings = []
    try:
        for dep in json.loads(result.stdout)["dependencies"]:
            if dep == {
                "name": "concert",
                "skip_reason": "distribution marked as editable",
            }:
                continue
            if "skip_reason" in dep:
                print("Audit incomplete:", dep)
                return 1
            for vuln in dep["vulns"]:
                finding = (
                    dep["name"],
                    dep["version"],
                    vuln["id"],
                    vuln["fix_versions"],
                )
                print(*finding[:3], "fix versions:", finding[3])
                findings.append(finding)
    except (ValueError, KeyError, TypeError):
        print("Invalid pip-audit report")
        return 1
    if today < _EXPIRES and result.returncode == 1 and findings == [_ACCEPTED]:
        print("Accepted under Decision 0042 until", _EXPIRES, "UTC")
        return 0
    print(
        "Audit outside Decision 0042. Review findings, update Pillow and remove the exception."
    )
    return 1


if __name__ == "__main__":
    sys.exit(check(datetime.now(UTC).date()))
