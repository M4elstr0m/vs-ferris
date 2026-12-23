# How it works

```text
your Rust  --cargo-->  WebAssembly  --translator-->  C#  --dotnet-->  DLL  -->  mod zip
```

One command, `vsferris build`, does all of it.

1. **The API is generated on your machine.** The first build reads the game's assemblies and its documentation and writes the Rust bindings from them. They match the version you play.
2. **cargo compiles your mod to WebAssembly.** WebAssembly is used as a compact, well defined form of your program. No WebAssembly runtime ships with your mod.
3. **The translator turns that module into C#.** Each Rust function becomes C# code.
4. **The tool writes the glue.** It looks at what your mod actually uses and writes the C# that connects it: a subclass for each of your types, a method for each game call.
5. **.NET compiles one DLL**, which is zipped with your `modinfo.json` and assets.

The game loads the result like any mod. .NET compiles it to machine code as it does for C# mods.

## While the game runs

A game object in Rust is a small handle to the real C# object, so passing one around is cheap and changing it changes the game. `Vec3d` and `BlockPos` are plain Rust values.

When the game calls one of your overrides, the generated subclass calls your translated method. A panic is logged and contained there, and the game carries on with its usual behaviour. A game call that throws is logged and answers with a default, or you catch it with `try_call`.

## What calls cost

Measured on one Linux machine, after .NET has optimised hot code:

| Call | About |
|---|---|
| Rust arithmetic and memory access, one loop turn | 1 ns |
| Reading a game property | under 5 ns |
| The game calling a Rust override | 30 ns |
| Block id at a position | 40 ns |
| A method of a generic type | 80 ns |
| A string returned from the game | 150 ns |

In the first seconds of a server, before .NET has recompiled hot code, the same calls cost up to ten times more.

## When the game updates

The API is generated from the installed game, so most changes show when you build: a member that was removed or changed type is a compile error. What the compiler cannot see is what you name in text, such as Harmony patches and reflection by name; those fail while the game runs. Zips built earlier may need building again, as C# mods do.

The design decisions behind all of this are recorded in the repository, under [`docs/adr`](https://github.com/M4elstr0m/vs-ferris/tree/main/docs/adr).
