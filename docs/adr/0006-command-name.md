# 0006. The command is `vsferris`

- Status: accepted
- Date: 2026-12-22

## Context

The build tool was first written as `ferris`. The author asked for `vsferris`, since the project is for Vintage Story.

## Decision

The command, its crate (`vsferris-cli`) and every internal name (imports, exports, generated namespaces, attribute prefix, work folders) use `vsferris`.

## Consequences

The `vsferris` binary and the `vsferris` library share a name, so the binary is excluded from `cargo doc`.
