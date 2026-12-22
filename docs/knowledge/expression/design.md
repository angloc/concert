---
type: architecture
title: Expression in the shared planner
description: Proposed separation between estimating audible changes, authoring musical intent and rendering constrained gestures in both hosts.
---

# Expression in the shared planner

The extension below is **not yet built**. The [current implementation assessment](evidence.md) describes the working controls. [Decision 0040](../../decisions/0040-expressive-controls.md) proposes the boundary between research and the shared engine.

The [research plan](../../expressive-singing-research.md) runs on its own schedule. The two paths meet only when a reviewed interpretation is adopted. The current editor and performance formats remain the delivery baseline.

```mermaid
flowchart LR
  subgraph Research
    A[Cleared paired takes] --> B[Measured differences]
    B --> C[Candidate directions]
    C --> D[Listening and transfer tests]
  end
  D -. reviewed rule .-> M[Interpretation]
  N[Native request] --> R[Resolve authored choices]
  W[Offline worker] --> R
  R --> M
  M --> P[Bounded phrase plan]
  P --> V[Voice gestures]
  P --> H[Host diagnostics]
```

## Boundaries

| Owner | Input, decision and output |
| --- | --- |
| Offline study, intended path `benchmarks/expression/` (not yet built) | A rights manifest, contrast definitions and grouped splits produce a reproducible [rank assessment](dimensions.md), uncertainty estimates and candidate tests. Keep raw recordings outside the repository. Publish only cleared evidence. No corpus access or fitting during installation, CI, rendering or editing. |
| [Hosts](../../../src/concert/prosody/) and [native command](../../../crates/cli/) | Send versioned musical intent and score references. An import adapter preserves old readings even if their controls disappear. Each selected control needs a musical name, neutral behaviour, scope, limits, reset and accessible equivalent. Persist intent and any required interpretation revision. Never save coordinates tied to one fit. |
| [Engine](../../../crates/engine/src/) | Resolve inherited and explicit choices once per sung assignment. Interpret a direction in its phrase, accent, register and neighbour context. Map to attainable targets for timing, effort and movement. These are internal quantities. The number of exposed controls remains open. |
| [Voice](../../../crates/voice/src/gestures/) | Realise feasible segment boundaries, source and tract trajectories using the existing singer. Measure the rendered result against intended cues. Keep perceptual estimation outside the real-time path. |

## Resolving a proposal

1. Resolve the [written mapping](../performance/performance-map.md), lexical stress, musical dynamics and local choices. Keep explicit neutral values distinct from inheritance. Count a joined syllable once and retain all its note anchors.
2. Reserve written rests, final pitch, next attack, synchronisation cues and explicit edits. Interpret the remaining freedom within the existing [feasibility rules](../performance/feasibility.md). A direction may coordinate source colour and level, glide and closure, but may not spend the same duration twice. Apply gain once independently. A locked release fixes the endpoint while permitting feasible changes within it.
3. Validate the whole affected span, including adjoining sounds. Return effective intervals, any constrained dimension and its cause. If the request cannot be honoured, identify the conflicting choice and retain the previous applied reading. No silent displacement of a neighbour, change of word or host-specific repair.
4. Audition and commit the same resolved plan. Include the interpretation revision and affected context in plan identity. Reuse unaffected plans and preserve outgoing random state. Exercise undo, reset, export, reload and native versus worker audio. Require an explicit compatibility decision and listening evidence before replacing old interpretations or reference signatures.

Keep discovery, realisation and compatibility separate. Estimate directions without the editor or renderer. Compare candidate mappings against human targets, reporting any limits of the voice model. Benchmark the current interface only once the candidate designs are fixed. Preserve old readings through versioned interpretation or a verified conversion. If conversion is lossy, retain the original reading and disclose the difference before migration. No legacy parameter requires a corresponding visible control.
