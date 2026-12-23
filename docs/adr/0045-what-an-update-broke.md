# 0045. The tool says what a game update broke

- Status: accepted
- Date: 2026-12-23

## Context

After a game update a mod that no longer compiles shows only Rust errors: a method that does not exist, with no word of what became of it.

## Decision

- The generator writes `members.txt` beside the bindings: every import and export a mod could contain, its Rust name, and what the game marks `[Obsolete]`, errors included.
- A release build writes `vsferris.lock` in the project: the game version and what the compiled mod uses of the game. It is meant to be committed.
- `vsferris check` and every build compare that list with the installed game, and print what is gone or changed and what is newly deprecated, with the game's message or the closest members. They do so also when the mod no longer compiles.
- Late-bound members ([0022](0022-bind-every-member.md)) each get an import of their own name, so that the compiled mod lists them too. The call is the same.

## Alternatives

- A command of its own: it would have to be known about at the moment `check` is what one runs.
- Comparing two installs of the game: the old one is usually gone.

## Consequences

- Only what was built once after this decision is known.
- Members reached by name at run time (`call_dynamic`, patches) are not in the list.
