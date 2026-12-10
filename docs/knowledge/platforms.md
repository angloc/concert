---
type: reference
title: Platforms
description: The files a release delivers and the platforms they target, with how each platform is tested.
---

# Platforms

## All platforms

* `bide_<version>.html` - the film and the song in one self-contained page; open it in a browser, press the ball of red wool, sound on
* `wild-rover_<version>.flac` - the whole four-verse performance as lossless stereo audio for a FLAC-capable player
* `prosody-editor_<version>.html` - one offline editor for syllable timing and dynamics, with portable JSON documents

* `row-home-editor_<version>.html` - the bundled Row Home score and Rust engine for editing and rendering a stereo production offline

Tested by: the release `build` job checks the file list and checksums, decodes the Wild Rover master and compares it with the source mix. The `verify` CI job exercises these paths with a ten-second production.

## Evergreen browsers

Current Chrome, Edge, Firefox and Safari, desktop and mobile, using only features at Baseline 2025 ([decision 0013](../decisions/0013-browser-target.md)).

Tested by: the `verify` CI and release `build` jobs, which run the end-to-end tests in `tests/e2e/` against their packaged pages in Chromium, Firefox and WebKit through Playwright, the editor workflow in Chromium, and the Baseline 2025 check of the HTML assets; real Safari on macOS and iOS by hand.

The Row Home production playback test uses Chromium with networking disabled. The native Rust reference is verified on Linux with an empty executable search path.
