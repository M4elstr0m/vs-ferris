# Questions and limits

**Do players need anything?** No. They install the zip like any mod.

**Which game version?** 1.23, from its release candidate 1.23.0-rc.1 until the stable version, and 1.22.7. The API is generated from the installed game, so a mod is built for the version you have and is not promised to load on another. 1.23 has been tried on a dedicated server only, not yet with a game client. Other versions are untested.

**Windows and macOS?** Untested. Linux is what vs-ferris is developed and tested on.

**Can my mod use other mods?** Yes: put their zip or DLL in `libs/`. See [Other mods](guide/other-mods.md).

**Who owns my mod?** You, under any licence you like. What `vsferris new` writes is yours without conditions. vs-ferris itself is under the Mozilla Public License 2.0.

**Is this official?** No. vs-ferris is not affiliated with Anego Studios.

## Limits

- One lock per mod: calls from the game's threads take turns.
- `std::thread::spawn` and `std::net` do not work. Use `background` for heavy work and reflection for .NET's networking.
- What C# writes into an array passed to a Rust override is not copied back.
- A renamed `Saved` field starts again from its default.
- A call to a generic method or type costs about 80 ns, and a type argument the game rejects is only reported when the call runs.
- Test players run no client code: screens, rendering and sound have to be looked at in the game.

## Something broke

The C# that was built from your mod is left in `target/vsferris/<modid>/`, and the game's logs name your Rust functions. Report problems on [GitHub](https://github.com/M4elstr0m/vs-ferris/issues).
