# 0036. A screen is what it shows

- Status: accepted
- Date: 2026-12-23

## Context

A dialog took a `GuiDialog` subclass, a hot key registered and handled by hand, a redraw through `rust_state` and the instance kept somewhere to open it.

## Decision

`#[vsferris::screen(key = J)]` on an `impl` block with `fn view(&self) -> Panel` writes the dialog class. The type gets `open`, `close`, `toggle`, `is_open`, `update` (which redraws) and `refresh`. `Panel` no longer takes a key; `compose` does. For anything finer than text and buttons, a mod derives from `GuiDialog` as before.

The game registers a dialog's hot key code as soon as it is not null, so the generator lets `toggle_key_combination_code` return nothing.

## Consequences

The server tests compile screens and cannot run them: none has been seen on a client. `just client-check` opens one of each kind.
