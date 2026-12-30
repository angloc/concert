# 0043: Use ReCLI for conversational authoring

## Status

Accepted

## Context

Concert already validates, plans and records authored files through its native command.
[ReCLI](https://github.com/angloc/recli/blob/main/docs/architecture.md) provides an authenticated MCP endpoint, isolated execution, private workspaces, background jobs and file transfer. Maintaining another service would duplicate those responsibilities and give musical edits a second persistence mechanism.

## Decision

Distribute the native command, resources, references and skills for installation as a [ReCLI sandbox plug-in](https://github.com/angloc/recli/blob/main/docs/plugins/README.md). Use the existing ReCLI MCP tools. The assistant interprets direction. Skills select procedures. The CLI and engine determine musical behaviour. Portable authored files in the user's sandbox are authoritative.

## Consequences

This decision is project-wide. Concert stays usable without ReCLI. Concert needs no MCP endpoint, client-specific adapter, application database or conversation state. ReCLI owns deployment registration. Concert owns compatible release assets and [skills](../../skills/). The [CLI](../../crates/cli/) must support each required musical operation independently of the assistant. Check ordinary file tools and existing commands before extending the CLI. A skill can guide an operation but cannot enforce permissions or provide transactional writes.
