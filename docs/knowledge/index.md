---
okf_version: "0.2"
---

# Knowledge base

How Concert works today and which parts of the approved design remain to be built.

Provenance: refactored from the repository's own documents on the `legato-experiments` branch at commit `24020e2`: `README.md` (upstream, unchanged since `d581a30`), `film/CAST.md`, `film/WORLD.md` and `docs/register-and-compromise.md` (status "design agreed", dated 2026-11-26). Further decisions were taken from the commit history and from the owner.

* [Architecture](architecture.md) - the modules, what each hides, how a build flows from score to page; read before changing any module
* [Conversational authoring audit](cli-audit.md) - native command evidence, skill requirements and remaining deployment gaps
* [Tech stack](tech-stack.md) - languages, runtimes and tools chosen for each component, with the reason
* [Open questions](open-questions.md) - unresolved questions and known risks; read before planning work
* [Platforms](platforms.md) - the delivered file and the browsers it targets
* [Voice model](voice-model.md) - how the physical model of the singing voice works, and the intelligibility evidence for it
* [Singer profile](singer-profile.md) - who is singing, independent of any song: the profile fields that exist, capacity today, personas as overlays
* [Description](description/index.md) - the approved design for describing songs, arrangements, performances, singers and instruments as data, and the score format evidence; not yet built
* [Performance](performance/index.md) - feasibility of a sung performance, compromises, timing, model corrections and listening verdicts
* [Singer identity and musical expression](expression/index.md) - evidence, public recordings, dimensionality and proposed interpretation of musical intent
* [Film](film/index.md) - the drawing APIs for people, places, weather and the red thread
* [Room processor parity](room-parity.md) - audio-parity limits, the Python fixtures and the native and browser benchmark results
* [Rust production parity](production-parity.md) - the complete Row Home render, offline editing and end-to-end measurements
* [Dry vocal synthesis parity](vocal-parity.md) - the Danny Boy phrase fixture, sample tolerances and Python measurements for the shared voice engine
