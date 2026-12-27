---
type: architecture
title: Expression in the shared planner
description: Proposed separation between estimating audible changes, authoring musical intent and rendering constrained gestures in both hosts.
---

# Expression in the shared planner

The extension below is **not yet built**. The [current implementation assessment](evidence.md) describes the working controls. [Decision 0040](../../decisions/0040-expressive-controls.md) proposes the boundary between research and the shared engine.

The [joint research plan](../../expressive-singing-research.md) is deferred. The [specification](../../i33-specification.md#singer-identity-and-musical-expression) sets the author’s objectives. The following design describes how a reviewed finding could reach both hosts without adding a second planner.

```mermaid
flowchart TD
  S[Score and lyrics] --> P[Shared performance planner]
  D[Authored directions] --> P
  B[Singer habits] --> P
  F[Singer physiology] --> P
  P --> G[Timed vocal gestures]
  G --> V[Voice synthesis]
  F --> V
  R[Seeded variation] --> V
```

The [singer profile](../singer-profile.md) supplies physical capabilities to planning and synthesis. A future profile could also describe habitual responses to pitch, effort and duration. For example, it could specify how vibrato develops on a sustained vowel. Resolve these defaults in the planner within physical limits, respecting explicit directions such as straight tone. Keep the songwriter’s intent in the performance so that recasting recomputes the gestures. Preserve the current mapping for existing readings. Keep variation reproducible and separate from the singer’s stable characteristics.

## Boundaries

| Owner | Input, decision and output |
| --- | --- |
| [Shared offline studies](../../../benchmarks/expression/) | A rights manifest, contrast definitions and grouped splits produce estimates of singer and interpretation effects, a [rank assessment](dimensions.md), uncertainty estimates and candidate tests. Keep raw recordings outside the repository. Publish only cleared evidence. No corpus access or fitting during installation, CI, rendering or editing. |
| [Hosts](../../../src/concert/prosody/) and [native command](../../../crates/cli/) | Send versioned musical intent and score references. An import adapter preserves old readings even if their controls disappear. Each selected control needs a musical name, neutral behaviour, scope, limits, reset and accessible equivalent. Persist intent and any required interpretation revision. Never save coordinates tied to one fit. |
| [Engine](../../../crates/engine/src/) | Resolve inherited and explicit choices once per sung assignment. Interpret a direction in its phrase, accent, register and neighbour context. Map to attainable targets for timing, effort and movement. These are internal quantities. The number of exposed controls remains open. |
| [Voice](../../../crates/voice/src/gestures/) | Realise feasible segment boundaries, source and tract trajectories using the existing singer. Measure the rendered result against intended cues. Keep perceptual estimation outside the real-time path. |

## Resolving a proposal

1. Resolve the [written mapping](../performance/performance-map.md), lexical stress, musical dynamics and local choices. Keep explicit neutral values distinct from inheritance. Count a joined syllable once and retain all its note anchors.
2. Reserve written rests, final pitch, next attack, synchronisation cues and explicit edits. Interpret the remaining freedom within the existing [feasibility rules](../performance/feasibility.md). A direction may coordinate source colour and level, glide and closure, but may not spend the same duration twice. Apply gain once independently. A locked release fixes the endpoint while permitting feasible changes within it.
3. Validate the whole affected span, including adjoining sounds. Return effective intervals, any constrained dimension and its cause. If the request cannot be honoured, identify the conflicting choice and retain the previous applied reading. No silent displacement of a neighbour, change of word or host-specific repair.
4. Audition and commit the same resolved plan. Include the interpretation revision and affected context in plan identity. Reuse unaffected plans and preserve outgoing random state. Exercise undo, reset, export, reload and native versus worker audio. Require an explicit compatibility decision and listening evidence before replacing old interpretations or reference signatures.

Keep discovery, realisation and compatibility separate. Estimate directions without the editor or renderer. Compare candidate mappings against human targets, reporting any limits of the voice model. Benchmark the current interface only once the candidate designs are fixed. Preserve old readings through versioned interpretation or a verified conversion. If conversion is lossy, retain the original reading and disclose the difference before migration. No legacy parameter requires a corresponding visible control.
