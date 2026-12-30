---
type: reference
title: Platforms
description: The files a release delivers and the platforms they target, with how each platform is tested.
---

# Platforms

## All platforms

* `bide_<version>.html` - the film and the song in one self-contained page; open it in a browser, press the ball of red wool, sound on
* `wild-rover_<version>.flac` - the whole four-verse performance as lossless stereo audio for a FLAC-capable player
* `prosody-editor_<version>.html` - one offline editor with portable prosody JSON, five bundled productions, singer previews and the full Row Home stereo mix

Tested by: the release `build` job checks the file list and checksums, decodes the Wild Rover master and compares it with the source mix. The `verify` CI job exercises these paths with a ten-second production.

## Linux x86-64

* `concert_<version>_linux_amd64.zip` - static musl executable, calibrated singers, accents, instruments, examples, schemas, skills and [documentation](../installer/README.md)

Tested by: the CI `verify` and release `build` jobs extract the ZIP, check version and links, then check and audition a writable Row Home copy in Alpine. Local tests use the same executable on the Linux host. ReCLI plug-in registration is separate.

## Evergreen browsers

Current Chrome, Edge, Firefox and Safari, desktop and mobile, using only features at Baseline 2025 ([decision 0013](../decisions/0013-browser-target.md)).

Tested by: the `verify` CI and release `build` jobs, which run the end-to-end tests in `tests/e2e/` against their packaged pages in Chromium, Firefox and WebKit through Playwright, the editor workflow in Chromium, and the Baseline 2025 check of the HTML assets; real Safari on macOS and iOS by hand.

The unified editor playback test uses Chromium with networking disabled, and the packaged editor's embedded worker is checked against the reference PCM. The native Rust reference is verified on Linux with an empty executable search path.
