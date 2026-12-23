# Why mod in Rust?

Vintage Story mods are written in C#, with JSON for everything that is data. That works well. vs-ferris is for people who would rather write Rust, or who already know it and do not want to learn .NET to change a game they like.

## What Rust gives you

**Missing values are visible.** Where the game may hand you nothing, you get an `Option`, and the compiler makes you say what happens then.

**Mistakes show up before the game starts.** A method name the class does not have, a parameter the game does not pass, and a text key that is not in your language file are all compile errors. `vsferris check` also reads your asset files for syntax errors and for class names that match nothing.

**Little ceremony.** No project file to maintain, no registration calls, no casts to get at the server API. An event is a function with an attribute.

**Tests are part of the job.** A test is an `async fn` that runs in a real world, with players, on a server with no window. See [Testing](guide/testing.md).

**Cargo.** `serde`, `rand` and other crates that stick to the standard library work in a mod.

## What it costs you

Be aware of these before you choose it:

- **Most community examples are in C#.** The API is the game's own, so they translate, but you do the translating. The guide has a [table of the common cases](guide/finding-things-in-the-api.md).
- **One more layer.** Your Rust is translated to C# before it is compiled. Stack traces name your Rust functions, but you cannot step through Rust in a C# debugger.
- **One lock per mod.** If the game calls your mod from several threads, the calls take turns.
- **No threads or sockets of your own.** `std::thread::spawn` and `std::net` do not work; [`background`](guide/heavy-work.md) covers heavy computation.
- **A slow first build.** The first build of the API takes about a minute. After that, rebuilding a small mod takes a few seconds.
- **It is young.** One author, one platform tested, a first release.

## When to write C# instead

Choose C# if you are adding to an existing C# mod, if your mod needs threads of its own, or if you want to follow the official tutorials line by line.
