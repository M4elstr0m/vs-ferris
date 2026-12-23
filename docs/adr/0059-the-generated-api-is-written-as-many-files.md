# 0059. The generated API is written as many files

- Status: accepted
- Date: 2026-12-23

## Context

The generator wrote the whole API into one `bindings.rs` of 59 MB and 1.3 million lines. An editor hands no file past 50 MB to its language server, so going to a definition opened plain text: no colours, no hover, no going further.

## Decision

- `bindings.rs` holds only the modules; their code is in `bindings/*.rs`, pulled in with `include!`.
- A file has at most 10,000 lines, cut between items. Files of `macro_rules!` have at most 2,000, because rust-analyzer highlights those more than ten times more slowly (11 s for 10,000 lines, under 1 s for 2,000).
- Module paths do not change, so no mod changes.
- The examples written for the documentation are compiled by `just bindings`. Nothing did before, and `SoundType`, which one of them uses, was missing from the prelude.

## Consequences

In VSCodium's language server, a file highlights in about a second or less. A tool that reads the generated code has to follow the includes, as `vsferris api` does.
