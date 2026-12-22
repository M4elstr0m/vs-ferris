# 0032. Finished work is pushed

- Status: accepted
- Date: 2026-12-23
- Changes: [0005](0005-git-and-docs-conventions.md)

## Context

ADR 0005 said that Claude does not push unless asked. Finished work then sat on one machine while GitHub showed an old version. The author asked for it to be pushed every time.

## Decision

Once a piece of work is finished, passes its checks and is merged into `main`, it is pushed, `gh-pages` with it if that changed. Unfinished branches stay local.

## Consequences

What GitHub shows is what is done. Everything else in 0005 stands.
