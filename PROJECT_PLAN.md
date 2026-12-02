# Project plan

## I10: Wild Rover
Benefit: a second song, sung by the baritone in the Irish accent, built by the same song-neutral pipeline.
Deliver:
- Extend the ABC score and arrangement in `songs/wild-rover/` from the accepted excerpt to the full song. The audio production definition selects the score, arrangement and performance.
- Carry forward the pub-band line-up and playing from the [accepted excerpt](docs/knowledge/performance/listening-verdicts.md#wild-rover-verse-and-chorus).
- The baritone's permissions and the style's mandates.
- Preflight run before the full render.
Docs: change README.md
Publishes: add Wild Rover audio in the agreed release format
Acceptance:
- The ordinary production entry point builds Wild Rover audio without song-specific engine code. Confirm the release audio format before publication.
- Preflight passes, or its warnings are accepted, before the full render.
- The score check passes, or its warnings are accepted, before the full render.
Read first: [description model](docs/knowledge/description/model.md), [open questions](docs/knowledge/open-questions.md), [decision 0007](docs/decisions/0007-songs-and-singers-in-folders.md), [performance feasibility](docs/knowledge/performance/feasibility.md)

## Deferred

### I20: Video production
Benefit: a film can use a production's shared musical cues or its own elapsed timing.
Deliver:
- A video script for shots, cast, action and transitions, designed against a second visual work. Support a video-only production on elapsed time.
- Playback and export for the selected production, with renderer, authoring tools and release media chosen for the work.
Docs: change README.md
Publishes: none
Acceptance:
- A second visual work demonstrates the video script and its timing through playback and export.
- Musical cues and fixed elapsed-time cues resolve as specified by the production timeline.
Read first: [description model](docs/knowledge/description/model.md), [film](docs/knowledge/film/index.md), [decision 0024](docs/decisions/0024-production-timeline.md)

### I18: Singer profiles measured from recordings
Benefit: a singer profile, and the voice model behind it, can be checked against real singing and calibrated from it.
Deliver:
- A measurement pipeline over recordings, using established analysis tools: pitch, formants per vowel, vibrato and source estimates.
- Profiles measured from recordings.
- A comparison that measures a render and a recording on the same quantities.
Docs: none
Publishes: none
Acceptance:
- For one consenting singer: a profile measured from recordings, a render from that profile, and a report of the measured differences between the render and the recordings.
- The singer's written consent and the rights to the recordings are recorded.
Read first: [singer profile](docs/knowledge/singer-profile.md), [voice model](docs/knowledge/voice-model.md), [decision 0020](docs/decisions/0020-measurable-singer-profiles.md), [open questions](docs/knowledge/open-questions.md)

### I19: Notation breadth across genres
Benefit: songs in other genres can be written and read without loss.
Deliver:
- Round trips like the score format evidence for drum kit and other unpitched percussion, guitar tablature, microtonal pitch, swing feel and chart-only music.
- A fix or a decision record for each loss.
Docs: none
Publishes: none
Acceptance:
- For each case, a fixture reads into the score model and back to MusicXML, and the losses are listed.
- Each loss is fixed or recorded in a decision.
Read first: [score format evidence](docs/knowledge/description/score-format.md), [decision 0016](docs/decisions/0016-score-format.md)
