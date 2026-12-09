---
type: evidence
title: Production audition measurements
description: Timings and parity checks for the Row Home editor-to-audition workflow and full renders.
---

# Production audition measurements

The initial I28 acceptance runs used Debian 13 x86-64, CPython 3.13.5 and an AMD EPYC 9V74 with nine logical CPUs visible. Row Home cast a baritone and harp for a 10-second render. The cold run fitted a new shape table. The warm run reused that table with its input record. Both synthesised all audio.

| Full Row Home render stage | Cold fit | Warm fit |
| --- | ---: | ---: |
| Validation, shapes and voice planning | 168.88 s | 0.17 s |
| Lead synthesis | 2.84 s | 3.36 s |
| Instrumental synthesis | 11.12 s | 12.83 s |
| Mix and save | 7.95 s | 8.87 s |
| Total | 190.78 s | 25.23 s |

The Chromium acceptance run opened a portable score, moved the second “row” from quarter-note beat 1 to 1.25 and raised it from `mf` to `f`. Playback began **5.53 seconds** after the edit, including JSON export, validation and rendering with a warm shape cache. The audition command took **3.96 seconds**, including 2.63 seconds of vocal synthesis. The 3.06-second excerpt reused the harp stem byte for byte and the edited plan had no unresolved vocal shortfalls. The unedited lead, harp stem, mix and cue timeline matched I27 with identical fitted shapes.

## Full release productions

The coverage-instrumented acceptance build refitted one lead singer per production on the same workspace. Times exclude release encoding.

| Full render stage | Wild Rover, 173.66 s, four instrumentalists | Danny Boy, 152.35 s, seven instrumentalists |
| --- | ---: | ---: |
| Validation, shapes and voice planning | 209.68 s | 212.53 s |
| Lead synthesis | 81.93 s | 77.99 s |
| Instrumental synthesis | 98.01 s | 232.27 s |
| Mix and save | 150.11 s | 119.23 s |
| Total | 539.73 s | 642.02 s |

The local I28 package's Danny Boy HTML and Wild Rover FLAC matched the local I27 package byte for byte. The editor HTML added the selected line's audition command. See the [operator procedure](../../user/README.md#plan-and-audition-a-line).
