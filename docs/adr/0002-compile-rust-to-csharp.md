# 0002. Compile Rust to WebAssembly, then to C#, then to a normal mod DLL

- Status: accepted
- Date: 2026-12-22

## Context

Vintage Story loads C# code mods packaged as one zip that works on every operating system. The author wants mods written fully in Rust, **built into that existing format**, with **no cross-compilation**. The author initially had native libraries in mind, but a native library is machine code: a single zip working everywhere would need one binary per OS and CPU, which is cross-compilation. The two wishes conflict, and the packaging requirement was stated as the firm one.

## Options considered

| Option | Why not |
|---|---|
| Native library called through P/Invoke | Needs a build per platform. A memory bug crashes the game. |
| `rustc_codegen_clr` (Rust straight to .NET) | Experimental, needs a pinned nightly. |
| `dotnet-webassembly`, saving a DLL (version 2.1.0) | Threw `NotSupportedException` while saving a module with a function table, which every Rust module has. |
| `dotnet-webassembly`, compiling when the game starts | Ships a third-party DLL in every mod and hides errors until runtime. |

## Decision

1. `cargo` builds the mod for `wasm32-unknown-unknown` (stable Rust).
2. Our translator (`crates/vsferris-translate`) turns the module into C# source.
3. `dotnet build` compiles that source, plus our hand-written C# host, into one DLL.
4. The DLL, `modinfo.json` and assets are zipped. Players and servers see an ordinary mod.

WebAssembly is only an intermediate form. Nothing interprets it at runtime.

## Consequences

- One zip runs everywhere the game does. Nothing is cross-compiled and no third-party runtime ships.
- Mod authors need the Rust toolchain and the .NET SDK, but never write C#.
- A Rust panic surfaces as a catchable .NET exception. Stack traces keep Rust function names.
- Guest code cannot use threads, files or sockets directly; the host must offer what mods need.
- Crates that require native code or OS access do not work.
- We own the translator. Its correctness is guarded by a differential test (native versus translated results).
- Performance is that of JIT-compiled C# with bounds-checked arrays, not native Rust.
- Should native libraries ever be wanted, only the build pipeline and host boundary change; the mod-facing Rust API need not.
