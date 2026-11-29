---
type: evidence
title: Listening verdicts
description: The owner's listening judgements on Danny Boy builds and experiments, used to calibrate feasibility thresholds and compromise costs.
---

# Listening verdicts

Feasibility thresholds and compromise costs are set from listening verdicts, not chosen once by eye. Each verdict is recorded with the plan measures for its line, so a threshold change can be checked against every earlier judgement. Recording the plan measures beside each verdict is not yet built.

Build and experiment labels (E1, E2, G1, G2, V1, `dbfix`, `dboh`) name renders made during the experiments.

## Danny Boy at 1.75×

- Lines 1, 2 and 7 good; lines 4, 12 and 13 unintelligible.
- Forcing the warm colour on every line (E2) did not help.
- With the model corrections (G1, G2): lines 4, 12 and 13 intelligible, with or without `keepcons`.
- The clipping on "mountain side" was fixed by `fit`.
- Line 4, default voice:
  - "bide" lacked its D until `relcoda` and `finallen`;
  - "I" sounded "Ar" until the diphthong onset rule;
  - "'tis you" had a hiss-click until `siblip` (0.5 better than 0.7) and `fricrel`;
  - "and I" sounded hurried until `td-prevocalic`;
  - "I must" sounded clipped until short diphthongs glided on (V1, judged fine).

## Danny Boy at 1.0×

- E1: lines 4, 12 and 13 good.
- Full female build with the five model corrections (`dbfix`): intelligibility fell verse by verse, and the last verse was hardly intelligible. The original female build was acceptable. Cause not yet isolated; see [open questions](../open-questions.md).
- Female singer with the fitted vowel table at source revision `e6d8b64696d774b993f49cec19b12323b6e91213`, ghost persona, lines 12–15 (score indices): the owner judged B clearest. B retains the pressure-law correction and raises only `burstgain` from 0.3 to 1.0. The V in “above” and “love” dropped out and “peace” sounded like “pee-cee” across the variants. In the full baseline mix the ghost voice was faint against the band, while the earlier balance was good.
  - To reproduce B at that revision, run `uv run --locked concert-perform` and `uv run --locked concert-fit --singer female` in a clean build, then `BIDE_LEGATO='{"burstgain":1.0}' uv run --locked concert-sing --lines 12,13,14,15 --persona --out build/i5-b.wav`.
  - Keep the ghost lines and B as listening references for I6. The accepted full mix used none of the four optional corrections. The comparison clips carry their source revision and render commands.
- In the follow-up with `burstgain` 1.0, delayed nasal preparation and suspended phonation during internal breaths, the owner heard an improvement in the V in “above” and “love”. The owner heard an abrupt transition before “until” and asked for a little more ghost vocal in the mix. The follow-up used the same female singer, fitted vowel table and ghost persona as B. Its timing left 240 ms after “peace” and its fully engaged ghost effect retained 90% of the direct vocal.
- The owner accepted the full 1.0× female performance after shortening the gap after “peace” from 240 to 160 ms and lifting the direct ghost voice by a further 0.9 dB at full effect. The render uses the I5 defaults, the middle-aged, ageing and ghost personas, and the current per-singer vowel fit. To reproduce from the revision containing this verdict, run `make package` with the default settings. The accepted `build/mix.wav` SHA-256 is `e22d706b2cb2a66c861bce2ca353e79ab82e864a1045d8c4968654d51a48e375`. Use “above me”, “love me” and “peace until” in lines 12, 14 and 15 (score indices) for I6 validation.
