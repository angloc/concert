# Project plan

## I34.2: Package the native command, resources and skills

Benefit: A songwriter can use the same Concert distribution on a clean machine and in an Alpine sandbox.

Deliver:
- Build a versioned native archive for the ReCLI target. Include the read-only resources, examples, schemas and linked documentation in the [specification](docs/i34-specification.md#skills-and-references).
- Provide the Concert entry skill and package the existing specialist skills with discoverable names. Resolve the [audit gaps](docs/knowledge/cli-audit.md#distribution-gaps). Identify the executable and resource set from the release.
- Reuse the release checksums, file checks and short fixture. Keep full media checks on tags.

Docs: change README.md, change docs/user/README.md, add docs/installer/README.md

Publishes: native Concert archive alongside the existing media

Acceptance:
- Extract outside the checkout on the target platform. Check `concert --version` against the tag. Resolve installed resources with no build environment. Check and audition Row Home from a writable copy.
- Follow the entry skill to the command procedure and format reference without repository access. Check the packaged links and release identity.

Read first: [CLI audit](docs/knowledge/cli-audit.md), [platforms](docs/knowledge/platforms.md), [distribution decision](docs/decisions/0043-recli-authoring.md)

## I34.3: Qualify the ReCLI installation

Benefit: An assistant can operate Concert through an existing ReCLI connection.

Deliver:
- Register the release in ReCLI using its plug-in conventions. Verify installation of resource directories and skill discovery alongside other plug-ins.
- Document deployment, version selection, background jobs and private file transfer.

Docs: change docs/installer/README.md, change docs/user/README.md

Publishes: none

Acceptance:
- Discover the entry skill and run the packaged command through ReCLI MCP. Copy a read-only example, check it, submit a render through the batch queue and retrieve the result after reconnecting.
- Verify workspace isolation, read-only resources and error reporting for failed jobs. Reuse ReCLI's deployment checks.

Read first: [architecture](docs/knowledge/architecture.md#conversational-authoring), [deployment questions](docs/knowledge/open-questions.md#conversational-authoring)

## I34.4: Direct and compare readings

Benefit: A listener can choose and reverse a change to one occurrence of a word.

Deliver:
- Add direction, diction and audition skills. Reuse native inspection and validation, file operations and named alternatives. Extend the CLI only for demonstrated musical gaps.

Docs: change docs/user/README.md

Publishes: updated skills in the native archive

Acceptance:
- Locate the second “bound” in Liverpool. Explain its settings and distinguish inherited values. Compare two readings of a short fixture at a common gain. Save the selection, reopen it and restore the original.
- Verify a rejected edit and a concurrent source change leave the original intact. Reject stale accompaniment.

Read first: [CLI audit](docs/knowledge/cli-audit.md), [sung words](docs/knowledge/performance/sung-words.md)

## I34.5: Author and produce a song

Benefit: A songwriter can take a brief through to a checked recording and lossless export.

Deliver:
- Complete the arranging, casting, instrument and production guidance. Use shared procedures for authoring, recording, mix changes and export.

Docs: change docs/user/README.md

Publishes: updated skills in the native archive

Acceptance:
- From a short authorised score, prepare a production with lyrics and accompaniment. Change the singer, check the resulting plan, render, remix and export through ReCLI.
- Verify unchanged stem hashes on remix and decoded audio against the selected master using the existing checks.

Read first: [description model](docs/knowledge/description/model.md), [production evidence](docs/knowledge/production-parity.md)

## I34.6: Qualify project portability

Benefit: Another assistant or a local user can continue a saved production without its chat or server session.

Deliver:
- Document transfer of authored inputs, alternatives, custom resources and release identity between a private workspace and the standalone CLI.

Docs: change docs/user/README.md

Publishes: none

Acceptance:
- Reopen an exported project under a different root with matching resources, no saved take and no conversation. Reproduce the musical plan and seeded audio. Restore the earlier reading.
- Transfer a local revision back to a fresh workspace. Identify missing resources or version mismatches before recording.

Read first: [workspace ownership](docs/knowledge/architecture.md#conversational-authoring), [CLI audit](docs/knowledge/cli-audit.md)

## Deferred

Decide separately how to integrate, synchronise and serve the offline editor. The [conversational workflow](docs/i34-specification.md) must work without a running editor.

Repeat the [articulation checks](docs/knowledge/production-parity.md#articulation-checks) on a physical touchscreen before and after resuming a named performance. Check second-finger cancellation on a vowel endpoint, separation of neighbours, stability below gain and the sound of Apply and Undo. Record differences from the browser checks. Keep the historical repertoire signatures pending wider listening review.

[Singer Identity and Musical Expression](docs/expressive-singing-research.md) owns the open listening and calibration studies, including the [voice comparisons](docs/knowledge/singer-profile.md#voice-identity). Resume them separately from delivery. Bring an adopted finding into the relevant product increment under [decision 0041](docs/decisions/0041-independent-expression-research.md).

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
- Reuse the [shared measurements](docs/expressive-singing-research.md#independent-work-plan) for pitch, vowel formants, vibrato and source estimates when calibrating an individual profile.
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
Read first: [reader comparison](docs/knowledge/description/score-format.md#native-reader-comparison), [proposed readers](docs/decisions/0036-native-score-readers.md), [decision 0016](docs/decisions/0016-score-format.md)
