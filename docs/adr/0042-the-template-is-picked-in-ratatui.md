# 0042. The template is picked in a ratatui picker

- Status: accepted
- Date: 2026-12-23

## Context

`new` and `init` asked which template to start with by printing a numbered list, which says nothing about what each one is like.

## Decision

- In a terminal they show an inline picker drawn with ratatui: the templates, what each is, and beside them the code it starts with when there is room. Escape creates nothing.
- Without a terminal, and with `--template`, nothing changes. A terminal that cannot be drawn on gets the numbered question.
- ratatui is used with its crossterm backend only.

## Consequences

A cold build of the tool takes 24 s instead of 18, on six cores, and the binary is 5.2 MB instead of 4.7. It starts as fast. The tool compiles 97 packages instead of 51.
