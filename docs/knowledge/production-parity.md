---
type: reference
title: Rust production parity
description: End-to-end parity and runtime measurements for the prepared Row Home production.
---

# Rust production parity

The ten-second Row Home production has a baritone, a harp and the default stereo room. The native binary and browser worker use the same prepared packet and Rust renderer. Score resolution and voice fitting occur at build time. The offline editor sends changed syllable starts and dynamics to the Rust phrase planner and remasters the complete mix.

The Python baseline and the Rust outputs use the same audio clock. The comparison covers the original production and a revised timing plan. Both Rust hosts matched the Python floating-point stereo master with a peak sample residual of `5.96e-8`. The original native WAV matched the Python 16-bit master within one least-significant bit. The CI check also sends the exact packet from an offline browser edit to the native command and compares both hosts' revised audio.

| Path | Original full render | Time to first listen | Observed peak memory |
| --- | ---: | ---: | ---: |
| Python on Linux, reusing fitted shapes | 32.91 s to write the WAV | 32.91 s to WAV available | 380.5 MiB maximum child RSS |
| Native Rust on Linux, prepared packet | 2.63 s renderer time | 2.78 s to WAV available | 84.1 MiB process RSS |
| Rust Wasm in headless Chromium, prepared packet | 4.62 s renderer time | 5.52 s from Play to original playback, 4.92 s after an edit | 95.1 MiB Wasm linear memory, 668.4 MiB sampled browser process-tree RSS |

These are single-run measurements. The Linux Python command includes score resolution and WAV writing. The Rust renderer timings begin after packet decode and stop before host output handling. The browser's playback timing includes worker startup and producing the audio buffer. Its process-tree RSS includes Chromium outside the audio worker. Python has no in-browser baseline. Voice fitting took 219 s in the cold reference build and is excluded from these runtime comparisons.

`make rust-verify` checks the original and edited application paths against the short reference. The production renderer currently takes a prepared voice-and-harp packet with one mix segment and the default room. The general authoring and rendering commands remain available through `concert`.
