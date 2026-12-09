---
type: evidence
title: Dry vocal synthesis parity
description: The Danny Boy reference phrase, accepted sample errors and Python benchmark procedure.
---

# Dry vocal synthesis parity

The first renderer slice uses the lead in Danny Boy, line 12, “And kneel and say an Ave there for me”. The reference boundary is [the voice engine](../../src/concert/voice/engine.py)'s `render_line` return. It gives the first sample on the production clock and mono binary64 samples at 44,100 Hz. The microphone filter, placement in the audition window, mixing and WAV encoding happen after this boundary.

The fixture supplies the fitted shapes, rounded and persona-shaped control tracks on the original production clock, selected phoneme segments and breaths, and the resolved renderer settings and voice controls. Keep the original zero-based line index (11). The Python random stream is seeded from `7000 + 13 * line_index + variation_seed` (default variation seed zero). The port must reproduce the Python stream and preserve where the model draws from it, including Gaussian draws. Keep the variable internal sample clock and the renderer's conversion to 44,100 Hz.

## Acceptance

Both the native build and the browser worker must pass independently against the same Python capture.

- Return finite mono samples at 44,100 Hz with exactly the same first sample index and frame count.
- Maximum absolute sample error must be at most `1e-6 × P`, where `P` is the maximum absolute sample in the Python phrase. This sets the peak error limit 120 dB below the reference peak.
- In each consecutive 100 ms window (4,410 samples, including the shorter final window), residual RMS must be at most `max(1e-8 × P, 1e-4 × reference window RMS)`. The local limit is 80 dB below the signal RMS in active windows, with an absolute floor for quiet passages.

Compare the returned samples directly at matching indices. Apply no gain correction, polarity change, alignment search, resampling or trimming. The two amplitude limits catch both isolated spikes and sustained differences such as changed breath noise or release tails. Use the listening WAV to diagnose a failed comparison. The numerical gate determines parity for this port of the same DSP. This gate covers the one dry phrase. Full-production and revised-excerpt acceptance are later I31 work.

## Reproduce the Python baseline

From the repository root on Linux, start in a shell with the locked Python environment and default model switches. Use a fresh benchmark directory to make the cold run fit the shapes. Keep the same audition build for the warm run so the planner can check its fit stamp and reuse the table.

```sh
unset BIDE_LEGATO
mkdir -p build/i31
uv run --locked concert audition songs/danny-boy/production.json --fit --line 12 \
  --build build/i31/plan --out build/i31/danny-boy-line-12.wav
cp build/i31/plan/stage-timings.json build/i31/cold.json
uv run --locked concert audition songs/danny-boy/production.json --line 12 \
  --build build/i31/plan --out build/i31/danny-boy-line-12-warm.wav
cp build/i31/plan/stage-timings.json build/i31/warm.json
cmp build/i31/danny-boy-line-12.wav build/i31/danny-boy-line-12-warm.wav

uv run --locked python benchmarks/i31_voice.py capture build/i31/plan build/i31/fixture
uv run --locked python benchmarks/i31_voice.py replay build/i31/fixture build/i31/python
uv run --locked python benchmarks/i31_voice.py check build/i31/fixture build/i31/python
```

The audition timings distinguish score and shape preparation (including fitting on the cold run), voice planning, and synthesis with audition preparation and placement. Time to WAV is wall time inside the audition operation through the completed listening file. The replay times the engine call after input decoding, including its own random, tract and resampling work, with floating-point output complete. It records process peak RSS on Linux, including Python, decoded inputs and output. Run capture and replay sequentially with other rendering idle.

The [benchmark](../../benchmarks/i31_voice.py) writes the resolved `inputs.json` and a reference `voice.json` containing the clock and SHA-256 hashes of the inputs and waveform. Both target hosts can run the checker by writing an output directory with the four clock fields (`sample_rate_hz`, `channel_count`, `first_sample`, `frames`) in `voice.json` and consecutive little-endian binary64 mono samples in `mono.f64le`. These files are benchmark fixtures. The shared production-plan interface is part of the subsequent renderer work.

## Python measurements

Measured on Linux x86-64 (AMD EPYC 9V45) with CPython 3.13.5 from production code at `dcc6048e902d3959d436d9ca8f2955e9a0122d28`. These are single cold and warm audition runs. The warm run reused the female fit.

| Audition stage | Cold (s) | Warm (s) |
| --- | ---: | ---: |
| Score and shape preparation | 117.029 | 0.010 |
| Voice planning after shapes were ready | 27.742 | 27.079 |
| Total planning, including validation | 145.420 | 27.776 |
| Audition synthesis and placement | 5.791 | 5.682 |
| Time to WAV | 151.248 | 33.494 |

The WAVs were byte-identical. The engine returned 349,621 samples (7.928 s), starting at sample 4,305,700. The listening WAV includes padding and runs for 7.978 s. The three prepared engine passes took 5.321, 5.206 and 5.256 s (median 5.256 s), with a process peak RSS of 130.4 MiB.

All three passes were byte-identical to the capture. Applying the normal microphone filter, placement and encoding to the captured samples reproduced the audition WAV byte for byte. The gate rejected an incorrect start index, a waveform shifted by one sample, a wrong rate or channel count, truncation, a gain change, a non-finite sample and a single spike. A sustained error in a quiet window passed the peak limit and failed the local RMS limit.

| Reference file | SHA-256 |
| --- | --- |
| `voice.json` | `6c981b4c59ab0faa760d7d162d51e19f0d38073d96d8924622d2b3b94bfcbbd2` |
| `inputs.json` | `6c4d44634465f971419934ef939c57d839b4f6e7a3f3ac2a4a1f9f3d33b253b7` |
| `mono.f64le` | `072672242d543d6750e0075b23e675f6d8e5024b1044c2d04d60aaf09e3c63ce` |

## Native and browser renderers

Run `make voice-verify` on Linux after capturing the fixture. The [pinned toolchain](../../benchmarks/rust-toolchain.toml) selects Rust and the WebAssembly target. The benchmark uses the locked Python environment and Playwright Chromium. Set `VOICE_FIXTURE` if the capture is in another directory.

Both hosts execute the same [Rust implementation](../../benchmarks/voice/src/). Python resolves gestures, tract geometry and aerodynamics, and supplies the time-varying control frames, tables and random state at the start of audio-rate synthesis. Rust generates the glottal pulses, aspiration and frication, propagates the pressure waves through the oral and nasal tracts, resamples to 44.1 kHz and applies note-level loudness correction. The packet carries control-rate data. The browser worker runs without a Python runtime after loading the packet. Browser-side preparation from fitted shapes and score controls is not yet built.

The renderer retains the same MT19937 and Gaussian state as Python at the handoff. The glottal area, aspiration and frication buffers retain the original binary32 rounding. Both hosts return their own frame count and first sample. The checker compares their returned waveforms with the frozen Python reference.

## Cross-target measurements

Three sequential passes per host on the same Linux x86-64 machine. Rust used release builds and the browser used Chromium 159.0.8154.6. The preparation estimate adds one separately measured control-frame preparation to the median render. Packet encoding, decoding, transfer, process startup, vocal fitting, performance planning and WAV writing sit outside these timings.

| Host | Render passes (s) | Median render (s) | Separate Python control preparation (s) | Estimated total from frozen performance controls (s) |
| --- | --- | ---: | ---: | ---: |
| Python | 5.581, 5.271, 5.313 | 5.313 | included | 5.313 |
| Native Rust | 0.208, 0.159, 0.162 | 0.162 | 0.515 | 0.677 |
| Chromium Wasm worker | 0.413, 0.204, 0.204 | 0.204 | 0.483 | 0.687 |

Compared with Python's full synthesis call, the estimated totals were **7.8× faster** for native Rust and **7.7× faster** for Chromium Wasm. Native peak RSS was 37.4 MiB, compared with 135.5 MiB for Python. The worker's linear-memory high-water mark was 48.9 MiB. The sampled Chromium process tree used 515.6 MiB including the browser, with shared pages potentially counted more than once.

Both targets passed the original gate at all 349,621 frames. The largest absolute sample error was `1.150e-9` for native and `5.792e-9` for Wasm, against a limit of `0.3248` in the renderer's raw amplitude units. The largest local RMS errors were `4.151e-11` and `1.867e-10` times their respective limits. Chromium recorded 49 animation frames and a trusted click during the workload.

## Offline audition

Run `make voice-audition` after capturing the Danny Boy fixture above. Open `build/danny-boy-line-12-offline.html` directly in a browser and press **Play**. The file carries the control packet, WebAssembly module and worker. The worker renders the fixed phrase on each play, and Web Audio plays the returned mono signal at a peak of −3 dBFS. The page can stop or replay the phrase and runs without a network connection.

## Replanning an edited phrase

The [saved-plan audition](../user/README.md#plan-and-audition-a-line) can reuse feasibility search results when a single line changes. In Danny Boy line 12, moving the fifth syllable by an eighth of a beat and raising its dynamics required a new search for line 12. The other 15 lead lines reused their results. The derived tracks, diagnostics, reductions, timeline and completed listening WAV matched the full replan byte for byte.

With fitted shapes already available, the median of three full replans was 4.408 s for planning and 9.931 s to the completed WAV. With the saved plan, the medians were 1.116 s and 6.743 s. Both auditions used the normal Python synthesiser. The measurement starts with the edited document and excludes preparing the original saved plan.

A larger timing edit moved the second syllable earlier by three eighths of a beat. It changed the pitch context for later phrases. The saved-plan audition searched lines 12 to 16 again and matched the full replan byte for byte.
