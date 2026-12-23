# 0053. The runtime is tuned to the benchmark

- Status: accepted
- Date: 2026-12-23

## Context

The benchmark (ADR 0052) showed where a Rust mod paid far more than the same mod in C#: calls through generics, `sin` and `cos`, text and bytes, lists, and every call into the mod. The aim was to bring each row as close to C# as it goes without changing what a mod author writes.

## Decision

- **Entering the mod.** A `System.Threading.Lock`; releases are looked for only when one was queued; the running object is one pointer the host saves and restores in memory, in place of a stack and two calls into the module. The tables of objects and closures hand out what they hold without counting it again, since nothing is released during a call.
- **Small blocks.** The API sets a global allocator with free lists by size (the `allocator` feature, on by default). A mod that wants its own turns it off.
- **Text.** The C# string made from an address is kept, and handed out again while the bytes there still spell it.
- **Generic methods.** Each call site keeps the method closed over its type arguments.
- **Lists.** An iterator reads up to eight elements a call.
- **Translated code.** Memory is read directly after one bounds check, and the module's own `sin`, `cos`, `pow` and their kind are replaced by .NET's.
- **Build.** Mods are compiled with link-time optimisation, which costs no build time worth naming (45 s for a first build with and without it).

## Consequences

- A change made to a game list while a Rust loop reads it may not be seen by the loop. C# forbids the change outright.
- `sin` and its kind may differ in the last bit from Rust compiled natively, and match what C# mods compute.
- What remains has a floor: a call into the game is a few nanoseconds where C# inlines it away, the game calling the mod takes a lock and crosses into translated code, text and arrays are copied, and a member of a generic class still goes through reflection with its values boxed.
