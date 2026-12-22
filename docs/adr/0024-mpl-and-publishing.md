# 0024. MPL 2.0, and crates that can be published

- Status: accepted
- Date: 2026-12-22

## Context

The author asked for a licence that keeps vs-ferris open source, always free and ad free, with attribution. The runtime in `crates/vsferris-cli/host` and the API are compiled into every mod, and every mod links the game's proprietary assemblies.

## Decision

- **Mozilla Public License 2.0.** Anyone who changes a vs-ferris file and passes it on must publish that change and keep the notices. A mod may have any licence and may link the game.
- GPL was rejected: a mod holding a GPL runtime and linking a proprietary game could not be distributed without a custom linking exception.
- No open source licence can forbid charging money or showing ads. That part of the request cannot be met by a FOSS licence; what is guaranteed is that the code stays free to get.
- Every hand-written source file carries the SPDX identifier and the author's copyright line.
- Every built mod holds `vsferris.txt`, which names the author, the licence and the source. This does for mod authors what MPL section 3.2 asks of them.
- What `vsferris new` and `init` write belongs to whoever ran it, under any licence.
- The four crates package cleanly for crates.io. **Nothing is published** until the author says so. The command line tool keeps its own copy of `locate.rs`, checked by a test, because a published crate cannot reach into another.
- A new mod depends on the API as the tool was installed: by version from crates.io, by git from `cargo install --git`, by path from a checkout.

## Consequences

Someone may sell a fork or a mod built with vs-ferris, and must still publish their changes to vs-ferris itself. Supersedes the licence line of ADR 0004.
