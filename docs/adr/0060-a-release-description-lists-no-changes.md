# 0060. A release description lists no changes

- Status: accepted
- Date: 2026-12-24

## Context

A release description carried sections such as "New" and "Fixes", written by hand in `docs/release-notes/` or taken from the commits. The maintainer wants a description that reads the same for every release.

## Decision

- The description is the header, how to install, the link comparing with the last release, and where to ask.
- `docs/release-notes/` and the list made from commits are removed.

## Consequences

What changed is read from the comparison link. A release that needs something said, such as how to move a mod, has it added on GitHub by hand. Published releases keep their text.
