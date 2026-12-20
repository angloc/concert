---
type: reference
title: Rust production parity
description: End-to-end parity and runtime measurements for the prepared Row Home production.
---

# Rust production parity

## Prepared packets

The ten-second Row Home production has a baritone, a harp and the default stereo room. The native binary and browser worker use the same prepared packet and Rust renderer. Score resolution and voice fitting occur at build time. The offline editor sends changed syllable starts and dynamics to the Rust phrase planner and remasters the complete mix.

The Python baseline and the Rust outputs use the same audio clock. The comparison covers the original production and a revised timing plan. Both Rust hosts matched the Python floating-point stereo master with a peak sample residual of `5.96e-8`. The original native WAV matched the Python 16-bit master within one least-significant bit. The CI check also sends the exact packet from an offline browser edit to the native command and compares both hosts' revised audio.

| Path | Original full render | Time to first listen | Observed peak memory |
| --- | ---: | ---: | ---: |
| Python on Linux, reusing fitted shapes | 32.91 s to write the WAV | 32.91 s to WAV available | 380.5 MiB maximum child RSS |
| Native Rust on Linux, prepared packet | 2.63 s renderer time | 2.78 s to WAV available | 84.1 MiB process RSS |
| Rust Wasm in headless Chromium, prepared packet | 4.62 s renderer time | 5.52 s from Play to original playback, 4.92 s after an edit | 95.1 MiB Wasm linear memory, 668.4 MiB sampled browser process-tree RSS |

These are single-run measurements. The Linux Python command includes score resolution and WAV writing. The Rust renderer timings begin after packet decode and stop before host output handling. The browser's playback timing includes worker startup and producing the audio buffer. Its process-tree RSS includes Chromium outside the audio worker. Python has no in-browser baseline. Voice fitting took 219 s in the cold reference build and is excluded from these runtime comparisons.

`make rust-verify` checks the original and edited application paths against the short reference. The production renderer currently takes a prepared voice-and-harp packet with one mix segment and the default room. The general authoring and rendering commands remain available through `concert`.

## Authored requests

`concert-native OPERATION INPUT [OUTPUT]` reads one score or JSON request from a file or from standard input with `-`. Failures produce a diagnostic on standard error and a non-zero exit status. The [engine](../../crates/engine/) owns the request types. The [offline worker](../../src/concert/prosody/source-worker.js) shows how to assemble them from the bundled resources.

| Operation | Request | Result |
| --- | --- | --- |
| `check` | Production path with optional repeated `--resource-path` and `--json` or [`--structure`](../user/formats-v1.md#inspect-the-written-clock) | [Check report](../user/formats-v1.md#check-report). JSON includes failures on standard output. Human errors go to standard error. |
| `catalogue` | Original ABC, MusicXML or MXL bytes | JSON title and parts with IDs, names, bar counts and written note counts |
| `resolve`, `plan` | `PhraseSources` with ABC voice ID, lexicon, accent and score coordinates | Written syllables or timed phones on standard output as JSON |
| `fit` | `SingerDesign` with profile and resolved targets | Compiled singer file |
| `preview` | `Preview` with singer, arc and line | Mono audio file |
| `mix` | `Production` with phrases, arrangement, harp and performance | Stereo audio file and performed phone events on standard output as JSON |

Audio files contain little-endian 32-bit floating point samples at 44,100 Hz, left channel followed by right for stereo. The mixer supports a single segment up to 16 seconds. The editor loads precompiled singers.

`make editor-diction-verify` [compares native check](../../benchmarks/verify_check.py) with Python for equivalent ABC and MusicXML, bundled productions and invalid references, including both streams and exit status in a temporary directory with an empty executable search path. It also compares both hosts with the Python score and phone planners. `make verify-editor` loads the compressed Bach score through the embedded `score_catalogue` Wasm export with no imports, compares its output byte for byte with the native catalogue and checks all 165 note entries. It captures the packaged worker's actual input and compares a native preview and both Row Home mixes. Phone events and frame counts must match exactly. Each sample must agree within 0.000001 absolute amplitude. The worker must also reproduce the [saved PCM signatures](../../benchmarks/fixtures/editor-pcm.json) exactly. The edit moves the second syllable by an eighth of a quarter note and sets it to forte. Reset and replay must recover the original signature. The [session test](../../crates/engine/tests/audition.rs) checks that this edit reuses the second phrase and that a changed calibration invalidates it.

## Handover to Rust

For each row, capture a small input and its Python result, identify the reference command, source revision and settings with the fixture, then run both paths. Switch each caller once its results match. Retain the independent fixture and remove Python code and tests only when no caller or unique assertion depends on them.

| Operation | Reference | Required agreement |
| --- | --- | --- |
| Load and check | `concert check` on equivalent ABC and MusicXML and invalid variants | Exact positions, parts, lyrics, marks, diagnostics and exit status |
| Catalogue, defaults and audition | `concert plan` and `concert audition` with omitted and explicit performance | Exact resolved events and frames, [vocal tolerances](vocal-parity.md#acceptance) |
| Singer and instrument models | Singer profiles and targets, harp and guitar reference renders | Exact compiled singer bytes and unchanged existing PCM signatures |
| Render, remix and export | `concert render`, `concert remix` and `concert export` with fixed seeds | Exact channels and frames, floating samples within 0.000001 and 16-bit output within one quantisation step |

## Offline playback measurements

Run `make prosody` and then `node baseline/tests/measure_editor.mjs build/production-prosody.html`. Set `CONCERT_CHROMIUM` to use a standalone browser. The script opens a fresh offline context, selects Row Home, plays the full mix twice, raises the second syllable by one dynamic step, plays it, resets the line and plays again. It then switches to another singer in the Wild Rover ensemble.

| Boundary | Elapsed time |
| --- | ---: |
| Navigation to enabled audition control on the opening page | 232 ms |
| Row Home selection to enabled mix | 33 ms |
| First full mix | 1,717 ms |
| Warm replay of the cached audio buffer | 16 ms |
| First playback after the loudness edit | 634 ms |
| First playback after reset | 616 ms |

These results came from one run on the same Linux host with headless Chromium 158.0.8127.0. Playback timings run from the button click to the first animation frame showing playback after Web Audio starts. They exclude device latency. Warm replay bypasses the engine. Editing reuses eligible plans and renders a new mix. Compilation and browser warm-up can also affect the difference between the first and subsequent renders.
