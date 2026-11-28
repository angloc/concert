# 0024: Production definition and shared timeline

## Status

Accepted

## Context

The current build assembles one Danny Boy performance and its illustrated film. The audio stages have a separate score and interpretation, and the film already receives timing from the performance. The next work is on audio. Another song needs to build through the same entry point with its own inputs.

## Decision

Use a production as the top-level definition. It brings together a shared timeline and at least one script, audio or video. The performance remains the musical interpretation. The audio script selects the score, arrangement, performance, singer profiles and mix settings.

The resolved timeline provides an elapsed-time origin, duration and named cues. The performance supplies the tempo map for metric positions. A word cue resolves to the performed onset or end of the selected occurrence. Explicit elapsed-time cues keep their declared time.

Implement the audio path first. Keep the existing Danny Boy page on its film adapter. Define a video script when a second visual work can exercise the design, including elapsed timing for a video-only production.

## Consequences

The production definition is a project-wide build boundary. The tempo map in [decision 0018](0018-metric-clock.md) remains the source of elapsed time for metric positions. The [description model](../knowledge/description/model.md) defines how the resulting timeline and audio are used.
