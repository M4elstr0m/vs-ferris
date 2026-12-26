# 0062. A person gets a viewer and colour, a pipe gets text

- Status: accepted
- Date: 2026-12-26

## Context

`vsferris api` and `guide` printed plain text, which a person scrolls through and searches again from the shell. The same output is read by scripts and by agents, which the `CLAUDE.md` of a new mod sends to these commands.

## Decision

- When standard input and output are both terminals, `api` and `guide` open one viewer: a search box, the results and the chosen one in full. `--print` keeps them from it.
- Otherwise they print what they printed before, byte for byte.
- Colour goes only to a terminal, and `NO_COLOR` or `TERM=dumb` leaves it out. The accent is the orange of the crab, in every command and in `--help`.
- The viewer is drawn with `ratatui`, which the template picker already uses; Markdown and code are highlighted by a few lines of our own, not a library.

## Consequences

The viewer takes the whole screen, so what was read is gone after it, unless Enter printed it. The highlighting knows only what the guide and the generated documentation use.
