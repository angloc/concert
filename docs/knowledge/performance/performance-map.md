---
type: architecture
title: Written and sung syllables
description: How the proposed editor maps lyrics to a performance, validates edits and preserves reversible assignments.
---

# Written and sung syllables

**Current scope.** The bundled editor previews, applies and restores joins, splits and boundary moves. One ruler projects onset and release onto the singer’s clock. It interpolates beat guides between written anchors and draws one span per source position. A split exposes an internal division. A drag previews geometry locally and submits one proposal on release. Inspection supplies the validated durations for display and audition. Cancellation restores the last inspected spans. The vowel interval drives paired targets and natural diphthongs through the same singer. Named performances share their own history across roles and resume from a local save. [Decision 0039](../../decisions/0039-sung-assignments.md) supports the [songwriter specification](../../i33-specification.md#editing-a-sung-performance). The [planner](sung-words.md) resolves the original words before changing their sung assignments.

## Ownership

The shared engine owns alignment and returns a resolved view to both hosts.

```mermaid
flowchart TD
  Score["Written lyrics, notes and cues"] --> Map["Performance map"]
  Document["Performance and cast edits"] --> Map
  Map --> Planner["Pronunciation and timing"]
  Voice["Singer, accent and guide"] --> Planner
  Planner --> View["Effective values, sources and conflicts"]
  View --> Native["Native audition"]
  View --> Panel["Ruler and articulation panel"]
  Panel --> Draft["Proposed edit"]
  Draft --> Map
```

- The [score reader](../../../crates/engine/src/score/) owns spelling, punctuation, part, voice, verse, lyric occurrences, note identities, ties and [exact written time](../../decisions/0038-exact-score-time.md). Keep these immutable through performance edits.
- The [assignment module](../../../crates/engine/src/assignment/) hides how written occurrences, sung identities and note spans correspond. Given a score, performance, singer role and candidate operation, it returns a validated mapping or diagnostics. The editor retains the original choices below each mapping. Removing the mapping restores those choices. Inspection returns written positions, sung units, pitch spans and cue times.
- The [performance planner](../../../crates/engine/src/) owns pronunciation, stress, emphasis, consonant and vowel budgets, clock conversion and [feasibility](feasibility.md). Extend its inspection result with the effective value, source, applicability and reset result for each editable field. Use the same resolution for [native](../../../crates/cli/) and [offline](../../../crates/wasm/) auditions.
- The [editor](../../../src/concert/prosody/) owns selection, gestures, text entry, draft revision and history. Its recovery component, [performances.js](../../../src/concert/prosody/performances.js), saves and restores the working document, history and view for a performance. The audio renderer reads only a validated plan.

## Mapping and identity

A performance identifies its source production, score revision and cast roles. Use a distinct performance identity so two interpretations of one production can coexist. Address a written occurrence by part, voice, verse, phrase anchor and source occurrence within the phrase. Qualify repeated bars and words using [score coordinates](../description/coordinates.md). Resolve within the selected cast role. A spelling, screen index or time in seconds alone cannot identify an occurrence.

By default follow the score and inherited performance. Store authored replacements only for affected spans. Each replacement has an ordered source range, the source reading and assignments needed for restoration, an ordered sung reading with stable local identities, and a correspondence to note spans. Keep original overrides available but inactive where displaced. Preserve prior mappings if the author edits a mapped span again. Distinguish a mapping inherited from the production from an explicit instruction to sing the written syllables separately.

| Written source | Sung units | Note coverage |
|---|---|---|
| I, am | I'm | One unit visits both pitches in order |
| fire | fi, er | Each unit takes a successive portion of one note |
| nia | nia with two vowel targets | One unit and one pitch span with internal movement |
| nia | ni, a | Two units share a pitch span with an explicit boundary |

A sung unit can cover several whole notes and parts of notes. Express a division within a note as an exact fraction of its written duration. The mapping partitions the selected written spans in order, without duplication or unintended omissions. Preserve pitch changes, ties, rests and the enclosing clock. Silence belongs to the performed timing layer. A shorter release leaves the written duration available. A tie does not itself introduce another syllable.

Keep existing written references stable. Project a written occurrence onto its mapped span for inspection and highlight every contributing occurrence for a sung selection. For a cue that needs a unique acoustic event, resolve the specified boundary or report the ambiguity before applying the edit. Never pick a new target by renumbering following syllables.

## Validation and restoration

One candidate becomes one history entry only after the shared planner accepts it.

```mermaid
stateDiagram-v2
  Committed --> Draft: Select an operation
  Draft --> Checking: Preview
  Checking --> Draft: Explain conflicts
  Checking --> Playable: Valid candidate
  Playable --> Draft: Revise
  Playable --> Committed: Apply once
  Draft --> Committed: Cancel
  Checking --> Committed: Cancel
  Playable --> Committed: Cancel
```

1. Check the source revision, active role, adjacent occurrences and legal span. Reject a crossing of voices, verses, phrase limits or intervening rests. Keep the last valid performance playable. Discard stale worker replies by draft revision.
2. Build the proposed spelling and sung divisions. Resolve a supplied or suggested reading against the accent, lexicon and guide. Validate sounds against the **new sung count** and note coverage against the **original score**. A contraction may change spelling. Require ordinary guide-only edits to agree with their assigned spelling.
3. Retain unambiguous overrides by identity. For a split, do not guess which child inherits a primary stress or timed change. For a join, surface competing dynamics, boundaries and stresses. Report source, candidate and affected fields. Keep unresolved choices in the draft until the author resolves them. Preserve the original even when an instruction is explicitly set aside.
4. Resolve timing and neighbouring consonants, check permissions, rests, attainable transitions and cue ownership. Show a remedy for an infeasible edit. Replan affected phrases and adjoining transitions only. Keep unrelated assignments, random variation and later cues stable.
5. Commit atomically. Undo restores the previous document state. **Restore original** uses the saved source mapping even without history. If restoration would displace newer local edits, preview that loss first. Resetting a single parameter leaves the mapping and other choices intact.

## Shared controls

The offline editor builds the accented word from the shared inspection result. It translates validated guide accents into sparse choices and asks the worker to inspect each potential reset. A revision check discards responses for superseded drafts. Resolve each control using [performance precedence](../../decisions/0035-performance-defaults.md). For reset, omit just that field and recompute with all remaining draft inputs. Return the actual fallback or a conflict. Preserve an explicit choice equal to the fallback.

- **Stress.** Keep a sparse stress choice per sung syllable. An absent value inherits. Unstressed is an explicit value. Project effective stress onto the sung spelling. Derive the accent, underline, selection and accessible label at display time. Preserve lexical accents separately. Word emphasis acts chiefly on the stressed syllable, with explicit syllable exceptions. Keep musical accents independent.
- **Time.** Resolve phrase tempo and phrasing on the shared clock before applying local deviations. Recompute inherited positions and check explicit constraints when the clock changes. Convert a drag or numerical edit to the same authored constraint. Keep the other edge fixed for a resize and the duration fixed for a move. Derive duration from the edges. Budget the whole onset, vowel and coda within them. Distinguish a planned breath from unused time. Check adjacent attacks and releases before accepting overlap or time borrowing.
- **Dynamics.** Resolve written, phrase and local dynamics into the singer's expression and retain gain as a separate acoustic adjustment. A rod gesture and its dB readout edit the same adjustment against that baseline. Preserve a legacy musical level and its timbral effect. Never convert an amplitude adjustment into a second musical instruction.
- **Vowels.** Resolve target menus from the active accent and singer. Audition candidates through the same voice at the selected pitch. Place the transition within the vowel time remaining after consonants. For normalised start and finish satisfying `0 ≤ start ≤ finish ≤ 1`, the midpoint is `(start + finish) / 2` and the width is `finish − start`. A band drag preserves width. Its pointer owns the interval until release or cancellation. Disable both endpoint sliders during the drag so a second touch cannot commit the moving interval. Cancellation restores both endpoints. Recheck the physical time after a tempo or duration change. Interpolate the tract controls within the singer's limits. Report infeasible speed, including an impossible zero-width jump. Keep renewed attack and energy separation independent of transition width and automatic pending listening evidence.

## Portable edits and local recovery

The [portable document](../../user/formats-v1.md) carries mappings for all vocal roles. Export the embedded score and its identity, performance identity, all cast roles, sparse choices and reversible source information. Keep generated defaults, rendered sound, selection and undo history out of the export. Revalidate before replacing an open performance. Reject missing roles, stale anchors, contradictory readings and unsupported formats without partial import. Give an imported performance a new identity and distinct name on collision. Use the lead at the top level when exporting so selection never changes the portable music.

Read existing prosody versions 1–3. Preserve legacy explicit timings, musical levels, offsets, gains, contractions and vowel pairs. Keep an old turn percentage as its original division unless the author changes it. Do not invent an authored transition width. Decode existing guide marks using the original accent rules. Merge agreeing explicit choices once and report discrepancies. Preserve an explicit unstressed choice. Verify equivalent playback before and after migration.

The editor writes all open bundled performances to one browser storage key scoped to the editor path. One atomic replacement preserves the previous snapshot if a write fails. Check for another window’s changes before replacing it. Validate every cast and selection and walk each history stack from the current edits before resuming. Maintain an independent history per performance, spanning its cast. Undo across roles returns to the affected selection. A fresh commit clears only that performance's redo path. Keep text-field undo local. Save the last valid document, undo and redo state and last selection together after each transaction. Duplicating creates a new identity and independent history. Validate recovered data like an import. If storage is unavailable or a write fails, keep the in-memory document, show its unsaved status and offer export. User-initiated JSON transfer remains independent of the browser and HTML file location.
