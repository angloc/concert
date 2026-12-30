# Conversational authoring with ReCLI

A songwriter should be able to author a song, direct a performance, hear alternatives and take the project away. A second assistant or a person using the native command must be able to continue from the files alone.

The [ReCLI deployment](knowledge/architecture.md#conversational-authoring) is **not yet built**. The [CLI audit](knowledge/cli-audit.md) distinguishes current capabilities from deployment and product gaps. [Decision 0043](decisions/0043-recli-authoring.md) assigns responsibilities. The [plan](../PROJECT_PLAN.md) defines delivery order.

## User contract

1. **Start or resume.** Discover the available skills and installed resources. Identify the project and selected production in the private workspace. Open an existing production, import a portable project or copy a read-only example. Verify the resolved paths before editing.
2. **Author.** Write the score, words, lexicon and production. Select singers, accents and instruments. Add an arrangement, stage positions, pronunciation, performance and cues as required. Use the existing [authoring formats](user/formats-v1.md). Omit inherited defaults and retain explicit cancellations that affect the result.
3. **Inspect.** Locate the requested performer, section, phrase, word or syllable. Show repeated occurrences in context with written positions and performed times. Distinguish authored choices from resolved values. Report a source only where the report or files establish it. Clarify an ambiguous selection before changing it.
4. **Direct.** Translate the request into supported changes. Describe their scope, units and musical consequences. Stage an alternative separately. Check diagnostics and the affected plan. Leave the original intact on failure, cancellation or an intervening source change. Report the file and location of any rejected edit.
5. **Compare.** Offer short labelled audio files with the same passage, seed, accompaniment and listening gain unless the requested change affects one of them. Disclose any difference in conditions. Use the listener’s judgement to choose. Signal measurements alone cannot establish a preference.
6. **Keep or restore.** Save the chosen named alternative and retain the previous inputs for undo. Recheck the selected production after saving. Restore by selecting the previous files. Neither a chat transcript nor a pending job is required to recover the choice.
7. **Produce.** Render a fresh take when recording inputs change. Reuse verified stems for mix-only changes. Use ReCLI batch execution for long work. Report the job identifier and check completion before offering the output. Return requested audio or a project archive through ReCLI file transfer.
8. **Move.** Keep local references relative. Include the selected production, authored dependencies, custom resources, seeds and the identity of the required Concert distribution and installed resources. Reopen under a different workspace path with matching resources. Compare the musical plan and audio, excluding machine-specific paths. Do not require derived takes for reconstruction.

## Skills and references

Provide a `concert` entry skill with short discovery guidance. Load specialist instructions only when needed. Cover song writing, arranging, casting, direction, diction, audition, production and instrument design. Reuse the [song](../skills/author-song/SKILL.md), [instrument](../skills/author-instrument/SKILL.md) and [operating](../skills/operate/SKILL.md) skills. Give installed skills Concert-specific names so that generic operations remain unambiguous.

Keep each procedure in the [operator guide](user/README.md) and each field definition in the format reference or schema. Package these sources and resolve their links without a checkout. Skills explain when to use a procedure, how to interpret results and how to recover from errors. Use the [ReCLI core skill](https://github.com/angloc/recli/blob/main/builtin-skills/core/SKILL.md) for execution, discovery and file transfer.

## Boundaries

Use the existing ReCLI endpoint and ordinary command execution. Do not introduce a Concert protocol, assistant-specific file format or server-side editing session. Keep resources and skills compatible with the installed executable. The native workflow must work without the offline editor. Decisions about serving, connecting or synchronising that editor are deferred.
