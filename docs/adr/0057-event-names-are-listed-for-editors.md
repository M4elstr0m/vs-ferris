# 0057. Event names are listed for editors

- Status: accepted
- Date: 2026-12-23

## Context

`#[vsferris::on(name)]` turns `name` into the method `on_name`. rust-analyzer completes what an attribute is given only when the expansion holds it unchanged, so nothing was offered inside the parentheses.

## Decision

- The generator writes the enums `__ServerEvents` and `__ClientEvents`, hidden, with one variant for each event, documented as the method is, with the handler it takes.
- Under `cfg(rust_analyzer)` only, `#[on]` names the variant as written.
- Variants, because editors offer them nowhere else: constants in a module would show up in completion all over a mod.

## Consequences

- Completion and hover inside `#[on]`. The compiler never sees the reference, so builds are unchanged.
- In an editor, a misspelled event is also reported while typing.
