# Initial instructions

Recorded on 2026-12-22. This file is a frozen record of where the project started. **Never edit it.** (It was edited once, on 2026-12-23, at the author's request, to take out personal details.) Later decisions belong in [ADRs](adr/).

## Goal

Create `vs-ferris`: a whole modding API for Vintage Story in Rust, so that someone who knows nothing about C# can write mods entirely in Rust.

- Idiomatic Rust **and** idiomatic Vintage Story. It is acceptable if the result ends up looking like a Bevy architecture.
- Very logical, with no boilerplate and no strange types to pass into each call.
- An item that glows when certain creatures are near is the test case, not the goal. The author's own mods come later.

## Project rules

- Use `git`. The project is named `vs-ferris`.
- Use `just` (justfiles). Cross-platform support is wanted.
- No CI, ever, even if the project is later connected to GitHub.
- Keep every decision as an ADR.
- Keep `CLAUDE.md` and related files so a new Claude instance does not start from scratch.
- Generate API documentation similar to the Vintage Story modding API docs.
- Work mostly autonomously after the initial questions.

## Answers to the initial questions

**Runtime.** "I was thinking native libraries, but mods should not be cross compiled: a mod is just a single zip in Vintage Story. Our Rust API would simply build mods into the format they already were before; we are not creating a new mod format, just changing how building mods works."

**Doc comments.** Put docs where they are relevant.

**Attribution.** Claude co-author lines are allowed.

**Commits.** Commit as you go, with professional sizes and conventional names (`feat:`, `fix:`, and so on). The same naming applies to branches and pull requests.

## Starting environment

- Vintage Story 1.22.7 (targets .NET 10)
- Rust 1.100.1, just 1.58.0, git 2.56.1, .NET SDK 10.0.116
