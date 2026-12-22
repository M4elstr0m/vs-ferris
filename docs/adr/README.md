# Architecture decision records

One file per decision, numbered in order. A decision is never rewritten: to change it, add a new record and mark the old one "Superseded by NNNN".

Each record has: status, date, context, decision, consequences.

| # | Decision |
|---|---|
| [0001](0001-record-decisions.md) | Record every decision as an ADR |
| [0002](0002-compile-rust-to-csharp.md) | Compile Rust to WebAssembly, then to C#, then to a normal mod DLL |
| [0003](0003-self-contained-mods.md) | Every mod is self-contained |
| [0004](0004-tooling.md) | just, no CI, cross-platform, pinned targets |
| [0005](0005-git-and-docs-conventions.md) | Git, attribution and documentation conventions |
| [0006](0006-command-name.md) | The command is `vsferris` |
