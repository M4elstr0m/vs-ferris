# 0026. Override names are checked in a constant

- Status: accepted
- Date: 2026-12-22

## Context

A misspelled override fell through the chain of class macros to `Object`, so the error named the wrong class, pointed at the whole block and suggested nothing.

## Decision

Each class macro also yields the list of its overridable names and its parent's list. `#[class]` and `#[implements]` emit a constant per method that looks the name up, spanned at the method, and panics with the class, the name and the nearest match. The end of the macro chain expands to nothing.

## Consequences

The message is our own (E0080) and names what was meant. It costs a few strings at compile time and nothing in the built mod.
