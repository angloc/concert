---
type: open-questions
title: Open questions
description: Unresolved questions and known risks in the voice model, the singer profile, the performance design, song neutrality and delivery; read before planning work.
---

# Open questions

## Conversational authoring

- **Deployment.** The [ReCLI plug-in installer](https://github.com/angloc/recli/blob/main/docs/plugins/README.md) selects binaries from releases. Confirm how to mount the matching resource tree and skill references read-only and how to detect a user skill shadowing the installed one. Check space and time limits for large takes before committing to an operating envelope.
- **Comparison.** Establish whether ordinary workspace tools and native auditions suffice for matched playback across voices. Check gain handling and passage alignment before adding a musical command. See the [audit](cli-audit.md).

## Voice model

- **Persona overlays and feasibility.** The ghost persona raises formants (K 0.77), uses Rd 1.0 and adds breath noise. Whether a persona overlay should face the same feasibility test as other performance choices remains open. See [singer profile](singer-profile.md).

## Singer profile

- **Profile fields.** The [singer profile](singer-profile.md) declares range, register zones, vibrato, a breath-noise gain and pitch agility. These fields could extend the model:

  | Group | Fields | Exists today? |
  |---|---|---|
  | Identity | name, voice type, notes | name and description |
  | Tract | K or length range, larynx-lowering capacity in cm, a vowel table refitted for that tract; later the pharynx-to-mouth proportion | K, `LH` and a fitted shape table per singer exist; no range |
  | Registers | per register: pitch range, width of the transition zone, Rd range and mapping, spectral tilt, noise, default vibrato | transition zones are declared, with a single Rd mapping |
  | Range | a cost for notes in the extended range | comfortable and outer limits are declared |
  | Tuning skill | which vowels can have F1 tuned to pitch, maximum jaw opening, vowel-modification tolerance per vowel | partly: `ftune` and `MAXJ` in `src/concert/voice/tuning.py` |
  | Dynamics | soft floor and loud ceiling by pitch and register | partly: `lev` and the per-vowel level offsets |
  | Breath | phrase length at a medium level, breath noise | the profile supplies a breath-noise gain and the performance sets breaths |
  | Agility | fastest pitch change and articulation rate; minimum gesture durations | a declared limit for pitch slides and shared articulator time constants |
  | Extended regimes | fry, breathy, whisper, pressed, falsetto, each with availability and range | partly: breath, noise and fry |
  | Permissions | forbid, permit or mandate per compromise id | yes |

- **Example profiles.** Sketches beyond the current cast: a castrato-like voice (as understood from accounts, a boy's light larynx in an adult-sized body: K near 1 with a high pitch, a light source and strong formant tuning); an extended-technique vocalist (a wide range and many source regimes with a flexible tract; the engine has breath, noise and fry, not the full set).
- **Calibration of registers and source.** The tract side can be calibrated by sweeping the model, as `src/concert/voice/tuning.py` does for jaw opening. Register and source behaviour would have to come from published voice research or from listening verdicts; none of it is checked against real voices. The model is a simplified acoustic synthesis, so whether a profile sounds like, say, a castrato cannot be validated by measurement.

## Performance

- **Singer identity and direction.** Which differences between [singer profiles](singer-profile.md#voice-identity) can listeners hear across independent takes? Which responses to effort are shared, habitual or under the author’s control? The [deferred programme](../expressive-singing-research.md) investigates these questions. Which combinations of delivery cues and how many independent controls best transfer across singers, words and styles? Are matched /nd/ endings and within-word changes sufficiently represented and cleared for reuse? The [matched pilot](expression/pilot.md) found a repeatable phrase contrast. The [word study](expression/words.md) found that short windows and shared word boundaries cannot establish independent effort and connection effects. Can a cleared source supply repeated, locally directed and independently aligned English singing?

- **Order of repairs.** When a syllable is infeasible, a candidate order of repairs, cheapest first: vowel modification within tolerance; a per-note tract adjustment within range; a phonation or level change; stronger consonants; a mix change; last, a melody change, which would need the user's consent. The mix and melody changes are not in the [compromise inventory](performance/compromise-inventory.md), and consent for a melody change is not covered by [decision 0004](../decisions/0004-shortfall-default.md).

## Description model

- **Breadth across genres.** Round-trip evidence covers Western tonal folk song and a single unpitched bodhrán part. Drum kit, broader unpitched notation, guitar tablature, microtonal pitch, swing feel and chart-only music are untested (deferred increment I19).
- **Vocal techniques.** Belting, growl, rap delivery and throat singing are outside what the tract and glottis models can do; songs in genres that need them are limited by the voice model, not by the score format.
- **Recordings for calibration.** Measuring a profile from recordings needs recordings with the singer's consent and clear rights. A profile measured from a named person's voice is a question of likeness as well as of technique (deferred increment I18).

## Bowed strings

- **Residual bow artefacts and timbre.** Reduced stochastic bow-friction variation helped the cello's low open C and G and the viola's highest staccato notes in the dry range probes. Some cello bubbling and viola scratch remained in listening review. The profiles can change register colour, but the instruments still share a single-string exciter and fixed body responses. Investigate per-string behaviour, sympathetic vibration and coupling through the bridge to improve timbre. See [instrumental performance](description/model.md#instrumental-performance).

## Delivery

- **Checking the picture automatically.** The end-to-end tests check that the player keeps drawing, not what it draws. Comparing screenshots was too flaky: headless WebKit sometimes captures the WebGL canvas as black. A visual check of the film and of the video export is deferred while video is not a focus.
- **Video as a deliverable.** Whether the MP4 export (increment I1) should be a release deliverable, or stay a developer tool.
- **Safari and mobile coverage.** CI runs Playwright's WebKit build, which is not Safari. Real Safari on macOS and iOS, and other mobile browsers, are tested by hand. Autoplay unlocking, element fullscreen on iPhone and the size of the page (about 12 MB) are the known risks there.
