# 0063. Hovering says what can be written

- Status: accepted
- Date: 2026-12-26

## Context

`#[vsferris::class(ModSystem)]` takes methods by the game's names, and nothing where they are written said which exist. Hovering `ModSystem` showed the hidden macro that shares the name. A new author could not find `start_client_side` without already knowing of it.

## Decision

- The generator writes a page for each class that can be derived from and each interface: every method, inherited ones included, with the first sentence of the game's documentation, and what the constructor receives.
- In rust-analyzer only, the name inside `class(..)` and `implements(..)` resolves to that page, so hovering shows it and typing completes it. The compiler sees no change.
- Classes of the game's content, of which there are thousands, only name what they inherit; full descriptions everywhere weighed 17 MB instead of 5.
- The documentation of each attribute says what goes in its parentheses and in the item it is put on.

## Consequences

An attribute added later documents both. Method names inside the block are still not completed: the editor offers that for traits, and these are plain `impl` blocks.
