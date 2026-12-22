# Initial instructions

Recorded on 2026-12-22. This file is a frozen record of where the project started. **Never edit it.** Later decisions belong in [ADRs](adr/).

## Goal

Create `vs-ferris`: a whole modding API for Vintage Story in Rust, so that someone who knows nothing about C# can write mods entirely in Rust.

- Idiomatic Rust **and** idiomatic Vintage Story. It is acceptable if the result ends up looking like a Bevy architecture.
- Very logical, with no boilerplate and no strange types to pass into each call.
- A glowing Sting (the sword glows blue near certain creatures) is the test case, not the goal. The author's own mods come later.

## Project rules

- Use `git`. The project is named `vs-ferris`.
- Use `just` (justfiles). The author is on Arch Linux; cross-platform support is wanted.
- No CI, ever, even if the project is later connected to GitHub.
- Keep every decision as an ADR.
- Keep `CLAUDE.md` and related files so a new Claude instance does not start from scratch.
- Generate API documentation similar to the Vintage Story modding API docs.
- Work mostly autonomously after the initial questions.

## Answers to the initial questions

**Runtime.** "I was thinking native libraries, but mods should not be cross compiled: a mod is just a single zip in Vintage Story. Our Rust API would simply build mods into the format they already were before; we are not creating a new mod format, just changing how building mods works."

**Doc comments.** The author's global "no doc comments" rule does not apply to this project. Put docs where they are relevant.

**Attribution.** The global rule against Claude co-author lines does not apply here either; they are allowed.

**Commits.** Commit as you go, with professional sizes and conventional names (`feat:`, `fix:`, and so on). The same naming applies to branches and pull requests.

**.NET SDK.** Installed by the author with pacman on the day the project started.

## Starting environment

- Vintage Story 1.22.7 in `~/Games/VintageStory/installed` (targets .NET 10)
- Rust 1.100.1, just 1.58.0, git 2.56.1, .NET SDK 10.0.116
