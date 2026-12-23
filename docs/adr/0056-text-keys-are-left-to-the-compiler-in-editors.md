# 0056. Text keys are left to the compiler in editors

- Status: accepted
- Date: 2026-12-23

## Context

`t!` and `#[command]` read `assets/<modid>/lang/en.json` while expanding. rust-analyzer keeps an expansion until the Rust code of the call changes, so a key written first in Rust and then in the language file stayed an error in the editor until its server was restarted, although the build was fine.

## Decision

When the macros are expanded by rust-analyzer (the expanding program's name starts with `rust-analyzer`), a mod's own keys are not checked. The compiler checks them, and editors run it on each save.

In the same pass, for editors: tests are compiled under `cfg(rust_analyzer)` too, so they are not greyed out, and the runtime's traits are hidden from completion.

## Consequences

- A wrong key is reported on save instead of while typing.
- Where an editor does not check on save, it shows up at the next `vsferris check`.
