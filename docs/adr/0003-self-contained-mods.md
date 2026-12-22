# 0003. Every mod is self-contained

- Status: accepted
- Date: 2026-12-22

## Context

The C# host could ship once as a "library mod" that other mods depend on, or be compiled into each mod.

## Decision

Compile the host into each mod's DLL, under a namespace derived from the mod id.

## Consequences

- A vs-ferris mod has no dependency to install, and two mods built with different vs-ferris versions cannot conflict.
- Each mod carries its own copy of the host (small), and a host fix reaches a mod only when it is rebuilt.
