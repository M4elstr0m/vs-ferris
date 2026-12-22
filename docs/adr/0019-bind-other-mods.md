# 0019. Bind the DLLs a mod keeps in `libs/`

- Status: accepted
- Date: 2026-12-22
- Adds to: 0013

## Context

Mods often build on other mods (races, armour, libraries). Reflection reaches them, but untyped, and it cannot derive from their classes.

## Decision

- A project's `libs/` folder holds the other mods' zips or DLLs. The tool passes it to the API's build in `VSFERRIS_BIND`; editors get it from `.cargo/config.toml`.
- The generator binds them like the game's assemblies, under `vsferris::mods::{assembly}`, subclassing included.
- The compiled module carries the list of DLLs in a custom section, from which the tool writes the C# references. One source of truth, however the folder was named.
- A project with `libs/` builds in `target/bound`, so that its bindings do not replace the plain ones.
- `vsferris server` installs the zips in `libs/` beside the mod.

## Consequences

- The mod must also name the other one in `modinfo.json`.
- A DLL that needs a further DLL needs that one in `libs/` too.
- A different version of the other mod at run time can break the typed calls, as for any C# mod.
