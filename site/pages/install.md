# Install

## What you need

- **Vintage Story 1.23.0-rc.1 or 1.22.7**, installed. The API is generated from it, so your mod is built for the version you have.
- **Rust**, from [rustup](https://rustup.rs/).
- **The .NET 10 SDK.**

Linux is what vs-ferris is developed and tested on. Windows and macOS are untested.

## Install the tool

```bash
rustup target add wasm32-wasip1
```

```bash
cargo install vsferris-cli --git https://github.com/M4elstr0m/vs-ferris
```

```bash
vsferris doctor
```

`doctor` checks the game, .NET and the Rust target, and says what is missing. If the game is not found, set `VINTAGE_STORY` to its install folder.

## Updating

`vsferris upgrade` installs the latest [release](https://github.com/M4elstr0m/vs-ferris/releases), and the tool tells you when there is a newer one.

Each mod is pinned to the API your tool had when the mod was created, so updating the tool never breaks an existing mod. `vsferris check` in an older mod prints the line to change to move it forward.

Next: [your first mod](first-mod.md).
