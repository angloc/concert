# 0042: Accept the Pillow ImageMath finding temporarily

## Status

Withdrawn

## Context

On 22 December 2026 the [Pillow advisory](https://github.com/advisories/GHSA-rr9w-vmjp-9cg9) listed no patched version for CVE-2026-137940. Integer division or remainder in ImageMath can crash a process handling particular signed pixel values. The locked development dependency music21 brings in Matplotlib and Pillow 13.0.0. Concert uses music21 for score processing. We found no ImageMath calls in Concert, music21 or Matplotlib. The offline editor contains no Pillow code.

## Decision

Accept this specific availability risk until 22 January 2027 at 00:00 UTC, subject to earlier removal when pip-audit reports a fix. Review the decision before introducing image arithmetic or changing the dependency chain. Retain the full report so that a published fix or another advisory stops verification. A permanent ignore would hide that signal.

## Consequences

The exception to [POLICY.md section 3](../../POLICY.md#3-reuse-before-building) covers only CVE-2026-137940 on Pillow 13.0.0 in the development environment. The [audit module](https://github.com/angloc/concert/blob/a0a7c72dcdaa319f21e4c60430808b305547c2a3/tools/repochecks/audit.py) checks one pip-audit result. Verification fails on expiry, a reported fix, any other finding, an incomplete audit or disappearance of the expected finding. When a fixed release is available, update the lock, restore the direct pip-audit command, remove the temporary module and tests, withdraw this decision and remove its exception links.
