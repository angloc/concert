---
type: evidence
title: Conversational authoring audit
description: What the native command and file tools can do for an assistant, the evidence and the remaining distribution and skill gaps.
---

# Conversational authoring audit

The [native CLI](../../crates/cli/) can complete a direction and recording cycle with authored files. The [ReCLI deployment](architecture.md#conversational-authoring) is **not yet built**. These results used a local Linux binary copied outside the checkout with separate resource and workspace directories. They do not qualify Alpine, a ReCLI installation or a live MCP client.

## Workflow coverage

| Request | Existing interface | Implication for skills and delivery |
| --- | --- | --- |
| Find or author a production | File listing, [song procedure](../user/README.md#author-a-song), `catalogue`, `check --json` | Use ordinary files. Check which song and arrangement the production actually opens. |
| Arrange and cast | [Cast and instrument settings](../user/formats-v1.md), check report and dry tracks | Edit the production or arrangement. A tenor substitution selected the tenor profile and changed the audition. Extend guidance on selecting players and comparing casts. |
| Find a word and inspect its reading | [Word lookup](../user/README.md#compare-authored-readings), `plan --production` | Filter the plan with `jq`. The Liverpool lead has three “bound” events at `7:5/2`, `19:1/2` and `25:3/2`. The second is on line index 8. Stress and emphasis have sources. The report does not supply a complete inheritance trace for every numeric value. |
| Change pronunciation, timing or emphasis | [Written overrides](../user/formats-v1.md#inspect-the-interpretation), guide and sparse performance files | Preserve other settings and check the resulting events. Reference checks cover accent and occurrence selection, joins and sparse defaults. |
| Compare, save or undo | [Comparison procedure](../user/README.md#compare-authored-readings) and ordinary file copies | Keep named variants. The positional audition emits raw PCM. Use WAV for listening. No single matched-gain comparison or undo command exists. Check gain and timing before describing a pair as matched. |
| Record, remix and export | [Production procedure](../user/README.md#check-render-and-listen) | Render reads the production. It has no `--prosody` input. A preview document alone does not update a production. Use authored changes for a recording. |
| Reopen or distribute | Relative descriptors and installed named resources | Record the distribution identity separately. The command rejects `--version` and the build manifest’s format version cannot identify the software release. Resolve this before publishing the executable. |

## Reference exercise

Use the [existing CLI tests](../../crates/cli/tests/check.rs) for regression coverage. In particular, `outside_checkout`, `sparse_and_guided`, `written_structure` and `sources_and_errors` cover resource resolution, planning, validation, recording, remix and replacement. The following observations supplement those tests without another CI render.

- Copying [Row Home](../../songs/row-home/) unchanged selected the installed song. Explicit relative song and arrangement references selected the workspace files. The same installed resources served both variants. Moving the executable away from the resources and setting `CONCERT_PATH` to their parent reproduced the original plan’s `structure` and dry PCM. This lets the plug-in mount data separately from the executable.
- Adding 3 dB to the second “row” at `2:1` changed its reported charge from 0.12 to 3.12 dB. The dry audition, vocal stem, accompanied WAV and mix changed. The harp stem remained byte-identical. Both dry WAVs held 138,266 samples. The [mono writer](../../crates/production/src/lib.rs) uses a fixed scale. Neither clip needed individual peak normalisation. Using the first take as backing for the changed production failed the recording-input check.
- Remix with unchanged settings reproduced the second master byte for byte. FLAC export reported 441,000 stereo frames at 44.1 kHz. Reopening a copy at another path reproduced the plan’s `structure` and dry audition exactly. Returning to the first production reproduced its original audition.
- A separate candidate with 13 dB failed with `invalid-setting` at `/phrases/0/syllables/2:1/gain_db`. The original descriptors and performance retained their checksums.

## Distribution gaps

The [release workflow](../../.github/workflows/release.yml) publishes the [media package](platforms.md). The native distribution, installed skill lookup and self-contained documentation still need qualification. The current [operating skill](../../skills/operate/SKILL.md) and authoring skills use checkout-relative links. Check those links after packaging. See [deployment questions](open-questions.md#conversational-authoring) for the ReCLI boundary.
