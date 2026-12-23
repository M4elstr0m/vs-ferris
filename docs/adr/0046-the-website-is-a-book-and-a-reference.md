# 0046. The website is a book with the API reference beside it

- Status: accepted
- Date: 2026-12-23

## Context

The website was six hand written showcase pages: no tutorials, no guide, and no reference a reader could browse without installing everything.

## Decision

- The site's sources are in `site/` on `main`: an mdBook (pages for what, why and how, and tutorials) plus the guide, split from `docs/guide.md` at build time.
- Tutorial code and assets are included from the example mods, which have tests in the game, so a page cannot drift from code that works.
- The reference is rustdoc of `vsferris` without its content features: the game's API and what vs-ferris adds, with no source pages. The game's content mods are several times larger and are left to `cargo doc` on the reader's machine.
- `just site-publish` builds into the `gh-pages` worktree. No CI. The build fails on a broken link or on a path from the machine that built it.

## Consequences

Publishing needs mdBook and the game. `gh-pages` is generated, about 130 MB, and each publish adds to its history. The reference carries the game's own documentation text, which is Anego Studios' and not under the MPL.
