# 0029 Offline HTML assembly

## Status

Accepted

## Context

The film and the prosody editor both ship as single pages for offline use. The source needs to name the scripts and styles each page uses. The film also carries audio and choreography, while the editor needs editable vocal score data.

## Decision

Build both pages with a shared Jinja2 shell and Python helpers for local CSS and JavaScript. Keep each page’s resource list in its own source template. Ship one versioned editor with bundled score catalogues and include the current catalogue in JSON exports. This lets users reopen documents without a server or a separate score file.

## Consequences

The offline page builder in `concert.page.offline` owns template rendering and asset inlining. The film and editor keep their own runtime code. The release job publishes the already tested pages from `dist/`.
