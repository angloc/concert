# Rust application runtime

## Status

Accepted

## Context

Concert's native production workflow currently runs in Python. The vocal and room experiments run the same Rust synthesis code natively and in a browser worker. The offline editor needs to plan and play an edit locally, using the same rules as the native workflow.

## Decision

Use Rust for the application logic in both deployments. The native command and the browser worker share the production planner and audio engine. JavaScript handles the editor interface, browser file access and playback.

Use Python for build preparation, packaging, CI and parity reference runs. A build can use Python to prepare scores, fit voices or create fixtures for redistribution as data. When an operation is available to a user in the running application, its runtime implementation belongs in Rust.

## Consequences

The shared production planner and audio engine are the application boundary. Migrate them in measured slices. Keep the Python implementation available as a parity reference during migration, then switch each application entry point once its behaviour has been verified.

An offline editor bundles the input data and Rust WebAssembly that it needs to plan an edit and play it locally. Verify the complete edit-to-playback path with networking disabled. Verify native application workflows in an environment without a Python installation.
