# 0065. A mod that uses nothing still builds

- Status: accepted
- Date: 2026-12-31

## Context

Rust links a crate only if something refers to it. A mod that lists `vsferris` and has no code using it yet (a project being sketched out, with only `mod` lines) compiles to a module without the runtime. The C# host calls into the runtime, so the build failed with a page of C# errors about missing `export_vsf_*` members.

## Decision

When the module has no runtime, the glue gives the host one whose members do nothing, and the build says that nothing in the mod uses vsferris yet.

## Consequences

The mod builds, loads and does nothing. No class, command or event can exist without referring to `vsferris`, so there is nothing the stand-in could leave out.
