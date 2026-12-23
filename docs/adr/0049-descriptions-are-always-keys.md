# 0049. A command's description and a hot key's name are always text keys

- Status: accepted
- Date: 2026-12-23

## Context

ADR 0047 told a key from a sentence by looking for a space. The same argument then meant two things, and the documentation kept showing hard-coded sentences beside `t!`, which only takes keys.

## Decision

The description of `#[command]` and the `name` of `#[screen]` are keys of the language files. Text with a space, or nothing, is a compile error that shows an example key, such as `hello-cmd-desc` for the command `hello`. The mod's own keys are looked up as for `t!`. This replaces the fourth point of ADR 0047's decision.

## Consequences

Every command needs a line in `en.json`. A mod that passed a sentence stops compiling. The game's own registration methods (`register_hot_key`, `with_description`) still take any string.
