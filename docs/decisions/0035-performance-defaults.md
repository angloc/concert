# Derive a performance from the score and save the exceptions

## Status

Accepted

## Context

[Performance rules](0019-performance-rules.md) can already interpret written dynamics, phrase shape and timing. Authors still have to supply phrase starts, mood, verse and colour. In the existing format an empty rules object enables automatic interpretation, while omitting the rules can select explicit timing. Removing an apparently neutral final stretch can therefore change the duration. Row Home also repeats the duration of written rests to keep its introduction and ending.

An editor that writes out every resolved value turns inherited choices into fixed ones. Changing a singer, an instrument profile or a score marking then leaves stale settings in the performance.

## Decision

Allow the author to omit the performance reference or supply only the supported format version. Both select the same automatic interpretation. Keep an explicit reference to an unavailable file an error. Preserve the meaning of existing authored documents, including the explicit mode without rules. Distinguish that mode during input conversion before resolving defaults.

The shared performance resolver applies these sources in order. Later sources override earlier ones for the fields they supply.

1. Engine defaults, including the standard expressive rules.
2. Singer and instrument profiles, including physical and playing defaults.
3. Written notation, including tempo, dynamics, articulation and rests.
4. Performance-wide interpretation, including player settings and rule weights.
5. Section and phrase settings.
6. Individual note, word and syllable edits.

Use the written score to establish the complete clock. Infer phrases from explicit markings, rests, punctuation and musical structure. Honour written phrase boundaries and explicit section assignments. Preserve named references that other documents need. Report unresolved names at their source. A rest alone cannot establish the author's name for a section.

## Consequences

The performance module owns inference, inheritance and override resolution for both hosts. The score reader preserves the evidence it needs. The instruments module owns the physical models and reads each instrument's characteristics from data. Existing timing, range and feasibility checks still apply.

The editor displays effective values and saves differences from the inherited result, retaining the metadata needed for portable edits. Compare a value with the result at its own scope before removing it. A zero offset or unity stretch can be a deliberate override. Reset removes the local edit and resolves again. Preserve structural anchors and explicit performance choices when opening an existing production.
