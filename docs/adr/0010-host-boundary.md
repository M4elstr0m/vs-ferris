# 0010. One generic host call with a shared operation list

- Status: superseded by 0013 and 0014
- Date: 2026-12-22

## Decision

- The module imports two functions only: `vsferris.call(op, pointer, length)` and `vsferris.take(pointer)`.
- Arguments and replies use a small binary codec (`vsferris-abi` in Rust, `Wire.cs` in C#).
- Operations are listed once, in `vsferris-abi`. The tool generates the C# enum from that list.
- A hash of the list is compared at load, so a mod built against a different crate version refuses to run with a clear message.
- The mod's own data (config, save data, attributes, network messages) is JSON through `serde`.
- Events come back through one export, addressed by handler id.

## Consequences

Adding an API function touches three places: the list, a Rust method, a C# case. The argument order in the last two must match and is only checked by tests. Each call allocates on both sides, which is fine for ordinary mod logic and not for per-block loops; bulk operations will need their own calls.
