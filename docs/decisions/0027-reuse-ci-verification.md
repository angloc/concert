# 0027: Reuse verification after landing an identical tree

## Status

Superseded by 0032

## Context

Pull requests and pushes to the default branch both trigger CI. The full check prepares a toolchain, renders the complete film audio and runs the three browser engines. A push can land a tree already verified by the same workflow on its pull request. The owner requested faster feedback and reuse where the merge introduces no change to the tested inputs.

## Decision

Run a separate fast check on pull requests and keep the existing full verification as the merge gate. Report pytest setup and call timings as part of the full check.

For a push, first look for a successful pull request run of this workflow for the pushed commit or the second parent of a two-parent merge. The candidate commit and the landed commit must have the same tree. The candidate run must have recorded the same checked-out tree, version tag, Python build and hosted runner image and architecture in its successful attempt. Use the normal full verification when the API or its evidence is unavailable or the inputs differ. Squashes and rewritten commits qualify only if an existing run also meets these conditions. Releases still build and verify with their release version.

## Consequences

The [CI workflow](../../.github/workflows/ci.yml) owns the lookup and keeps the final required `ci` check. The exception to [the delivery policy](../../policy/release.md) allows its `verify` job to reuse that evidence for a push and gives the job read access to Actions run and artifact metadata. Full pull request and release verification still run `make verify`.
