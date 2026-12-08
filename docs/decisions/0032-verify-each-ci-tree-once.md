# 0032 Verify each CI tree once

## Status

Accepted

## Context

Both pull requests and pushes to the default branch trigger CI. Full verification already includes the checks in the fast tier. Reopened pull requests, new commit metadata and landing a tested pull request can all present the same file tree again.

## Decision

Use one full CI verification for a changed tree. Compare a pull request's trial merge with its first parent. Compare a push with the pre-push tree so an empty last commit cannot hide earlier changes in the push. For a changed tree, queue verification jobs by tree and reuse a matching verification record when one exists. Record the tree after `make verify` succeeds. Only accept records from the CI workflow for the candidate, a related pull request or another head with the same files. Stop on lookup errors so a missing API response cannot trigger another build.

## Consequences

The [CI workflow](../../.github/workflows/ci.yml) retains the final `ci` check. The exception to the [delivery policy](../../policy/release.md) allows full verification to be omitted for a no-op or a tree with retained verification evidence. A failed verification can be retried, and expired or deleted evidence can require a fresh verification. CI reuses results by covered files, including the pinned toolchain files. It does not invalidate a result when the hosted runner image changes. Release builds still verify the exact tagged artefacts they publish.
