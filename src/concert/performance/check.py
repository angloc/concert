"""Report the resolved resources and findings of an authored production."""

import json
import sys
from collections.abc import Sequence
from pathlib import Path

from concert.diction.singer import profile_path
from concert.performance.authoring import InputError, at_source, read_document
from concert.performance.production import Production
from concert.performance.render import validate_references
from concert.score.check import Diagnostic


def _resources(production: Production) -> dict[str, str]:
    paths = dict(production.documents)
    for name in (
        "score",
        "arrangement",
        "performance",
        "band_performance",
        "cues",
        "lexicon",
        "accent",
    ):
        if name in production.audio:
            paths["instrumental_score" if name == "arrangement" else name] = (
                production.path(name)
            )
    paths["voice"] = profile_path(production.audio["singer"]).resolve()
    return {name: str(path) for name, path in paths.items()}


def _cast(production: Production) -> dict[str, dict]:
    cast = {}
    for name, member in production.cast.items():
        selected = {
            field: member[field]
            for field in (
                "part",
                "score",
                "accent",
                "performance",
                "instrument",
                "sections",
            )
            if field in member
        }
        if "voice" in member:
            selected["voice"] = str(profile_path(member["voice"]).resolve())
        elif "arrangement" in production.audio:
            selected["score"] = str(production.path("arrangement"))
            selected["performance"] = str(production.path("band_performance"))
        cast[name] = selected
    return cast


def _score_finding(finding: Diagnostic) -> dict:
    return {
        "file": str(finding.file),
        "part": finding.part,
        "position": finding.position.anchor,
        "severity": finding.severity,
        "code": finding.code,
        "message": finding.message,
    }


def run(path: Path, resource_paths: Sequence[Path], *, as_json: bool) -> bool:
    """Print the versioned check report and return whether checks passed."""
    path = path.resolve()
    report = {
        "format_version": 1,
        "production": str(path),
        "lead": None,
        "resources": {},
        "cast": {},
        "diagnostics": [],
    }
    findings = report["diagnostics"]
    try:
        with at_source(path):
            production = Production.load(
                path, resource_paths=resource_paths, check_inputs=True
            )
            report.update(
                resources=_resources(production),
                cast=_cast(production),
                lead=production.lead or None,
            )
            files = report["resources"]
            if "cues" in files:
                read_document(Path(files["cues"]), "cues", check=True)
            performances = {files["performance"]}
            if "band_performance" in files:
                performances.add(files["band_performance"])
            performances.update(
                member["performance"]
                for member in report["cast"].values()
                if "performance" in member
            )
            for performance in sorted(performances):
                read_document(Path(performance), "performance", check=True)
            findings.extend(
                _score_finding(finding)
                for finding in production.check_scores(whole_cast=True)
            )
            if all(finding["severity"] != "error" for finding in findings):
                validate_references(production)
    except InputError as error:
        findings.append(
            {
                "file": str(error.file),
                "field": error.field,
                "severity": "error",
                "code": error.code,
                "message": error.message,
            }
        )
    report["ok"] = not any(finding["severity"] == "error" for finding in findings)
    if as_json:
        print(json.dumps(report, indent=2, ensure_ascii=False))
    else:
        _print_report(report)
    return report["ok"]


def _print_report(report: dict) -> None:
    if report["resources"]:
        print("Resources")
        for name, value in report["resources"].items():
            print(f"  {name}: {value}")
    if report["cast"]:
        print("Cast")
        for name, member in report["cast"].items():
            print(f"  {name}: {member['part']}")
            for field, value in member.items():
                if field != "part":
                    print(f"    {field}: {value}")
    for finding in report["diagnostics"]:
        location = finding["file"]
        if "position" in finding:
            location += f" ({finding['part']}, {finding['position']})"
        elif finding["field"]:
            location += f"#{finding['field']}"
        print(
            f"{location}: {finding['severity']} [{finding['code']}] {finding['message']}",
            file=sys.stderr if finding["severity"] == "error" else sys.stdout,
        )
    status = "passed" if report["ok"] else "failed"
    print(
        f"Production checks {status}: {report['production']}",
        file=sys.stdout if report["ok"] else sys.stderr,
    )
