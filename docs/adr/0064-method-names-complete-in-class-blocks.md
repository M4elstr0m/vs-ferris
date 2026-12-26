# 0064. Method names complete in class blocks

- Status: accepted
- Date: 2026-12-26

## Context

ADR 0063 lists what can be written on hover, but typing `fn st` in a `class(..)` block offered nothing: an editor completes method names in trait implementations only, and these are plain `impl` blocks.

## Decision

- In rust-analyzer only, the `class` and `implements` attributes also read the block as the implementation of a hidden trait holding every method of the base. The block's methods go in without their bodies, so that what is typed inside one is completed where it stands.
- It is made from tokens, not from the parsed block, which does not parse while a name is being typed.
- Each class macro adds its own methods to the trait and hands on to its parent's, so no method is written twice.
- Signatures name what the prelude brings in by its name and everything else by its full path: an editor writes a path as it stands, and what is inserted has to compile.
- The compile check expands every trait, which no build would otherwise do.

## Consequences

Accepting a completion writes all the parameters, of which the author may delete those not used; `this` is not written. Hovering a method's name shows what the game says of it. A clean build of a mod takes about 1.5 s more (35.7 s to 37.2 s, one measurement each) for 3.6 MB more of generated macros, and rust-analyzer used about 0.2 GB more. The mod built is the same. Only rust-analyzer was tried.
