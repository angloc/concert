# 0033 Verify with short productions

## Status

Accepted

## Context

Full release renders took about 30 minutes out of a 36-minute I28 verification run. Concert tests synthesis, timing, pronunciation, packaging and playback. The catalogue supplies inputs for those tests and for listening reviews.

## Decision

Use the ten-second Row Home production for the ordinary verification package. Use its mix as the input to both FLAC encoders. Run the film and editor builders, the full test suite, the Baseline and documentation checks, and the 95% coverage gate. Use small inputs that exercise the distinct behaviours of each engine and configuration loader.

On a tag, require a successful CI check on the tagged commit and build the release package once. Check its checksums and release layout, decode the lossless master against the source mix, and exercise the published HTML files in the browser tests. Publish the tested files.

## Consequences

The [Makefile](../../Makefile) and [release workflow](../../.github/workflows/release.yml) implement this decision. The exception to [policy section 6](../../POLICY.md#6-use-the-makefile-as-the-development-interface) permits the test package to use representative media in `build/verification/`. The exception to the [release policy](../../policy/release.md#releases) permits the tag build to run `make verify-release` for artefact checks after ordinary CI has exercised the application suite. Decision [0032](0032-verify-each-ci-tree-once.md) still governs reuse of ordinary CI.
