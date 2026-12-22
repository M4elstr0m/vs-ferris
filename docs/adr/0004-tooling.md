# 0004. just, no CI, cross-platform, pinned targets

- Status: accepted
- Date: 2026-12-22

## Decision

- Task runner: `just`. The author uses Arch Linux; recipes must also work on Windows and macOS, so they call `cargo` and `dotnet` rather than shell scripts.
- No CI, ever. `just check` is the gate, run locally before merging.
- Target: Vintage Story 1.22.7, .NET 10.
- The game is found through the `VINTAGE_STORY` environment variable (the convention used by C# mod templates), falling back to common install paths.
- Licence: none chosen. `Cargo.toml` says `MIT OR Apache-2.0` as the Rust default; **the author has not confirmed this** and must before publishing.

## Consequences

Cross-platform support is designed for but only verified on Linux until someone runs it elsewhere.
