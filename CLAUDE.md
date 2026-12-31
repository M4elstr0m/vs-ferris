# vs-ferris

Write Vintage Story mods entirely in Rust. Mods build into ordinary mod zips.

**Read first:** [docs/STATUS.md](docs/STATUS.md) (what works, what is unverified, what is next), then [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). Decisions are in [docs/adr/](docs/adr/). [docs/INITIAL.md](docs/INITIAL.md) records the original request and **must never be edited**.

## Rules

- The command is `vsferris` (never `ferris`). The project is `vs-ferris`.
- No CI. Check what a change can break, no more (ADR 0061): `just check` before merging a change to `crates/`, `examples/`, `Cargo.toml`, `Cargo.lock` or the `justfile`; `just smoke` after touching the host, translator or API (it needs the game); `cargo test --package vsferris-cli` after `docs/guide.md`. Other docs and scripts need neither: try what changed (a script without letting it publish).
- Never run `just release` with `--draft` or `--publish` unless the user asks for that release (docs/release.md).
- Never run `just client-check` or `vsferris play` without `--dry-run`: they open a game window.
- Commit as you go, Conventional Commits, one coherent change each. Branches `type/short-description`, merged into `main` with `--no-ff`. When a piece of work is finished, checked and merged, push `main` (and `gh-pages` if it changed) without asking (ADR 0032). Co-author lines are allowed here.
- Record every decision as a new ADR and list it in the ADR index.
- Hand-written public API items get doc comments (generated ones carry the game's). Elsewhere, comment only what is not obvious.
- No em dashes or spaced hyphens as sentence connectors, in prose or comments.
- Never read or write the real game data folder (`~/.config/VintagestoryData`) from tests.
- Keep the mod-facing API free of boilerplate, lifetimes and .NET concepts.
- Before ending a session, update `docs/STATUS.md`.

## Layout

| Path | What |
|---|---|
| `crates/vsferris` | The API mod authors use; `bindgen/` generates most of it from the game |
| `crates/vsferris-macros` | The attributes: `class`, `on`, `every`, `command`, `message`, `screen`, `export`, `event`, `Saved`, `t!` |
| `crates/vsferris-translate` | WebAssembly to C# |
| `crates/vsferris-cli` | The `vsferris` command; `src/glue` writes each mod's C#, `host/` holds its runtime, `templates/` what `new` writes |
| `crates/vsferris-cli/tests/features` | What needs no registration, tested inside the game |
| `examples/smoke` | Server test mod |
| `examples/pincer` | The test case from the original request, rethemed |
| `examples/{conch,borrowck,ferris,bugtracker}` | Small complete mods with their own end to end tests |
| `examples/clientcheck` | What only a client can show; a person runs it with `just client-check` |
| `examples/tour` | The code of the guide |
| `examples/bench` | What calls cost, in Rust and in a C# twin (`just bench`) |
| `scripts/release.py` | `just release`: the packages and the GitHub release (ADR 0048) |
| `site` | The website; its tutorials include `examples`, so keep their `ANCHOR` lines (ADR 0046) |
| `crates/vsferris-cli/tests/otherlib`, `tests/bridge` | A C# mod and the Rust mod that binds it, run by `just smoke` |
| `crates/vsferris-cli/tests/rockpool`, `tests/caller` | A Rust library mod and the C# mod that calls it, run by `just smoke` |
| `scripts/client_check.py`, `tests/enginecheck` | `just client-check`: what a person checks at the game (docs/client-test.md) |
| `crates/vsferris-cli/tests/update.rs` | `otherlib` as an updated game: names stay, `check` reports, run by `just smoke` |

## Changing the API

- Almost everything is generated (ADR 0013): to bind something better or differently, change `crates/vsferris/bindgen`, then `just bindings`.
- Hand-written additions go in `crates/vsferris/src`. A function of the runtime is declared with `rt_import!` and implemented as `rt_{name}` in `host/`.
- What the generator cannot write as a fixed call (generics, non-public types) goes through `bindgen/Dynamic.cs`, `rt/dynamic.rs` and `host/Invoke.cs`.
- A type code or value layout lives on both sides (see "The boundary" in `docs/ARCHITECTURE.md`): change them together.
- Add a check to `examples/smoke` if a server without players can exercise it, then `just check && just smoke`.
- After adding a member to a hand-written extension of `Object`, check that no game class has a member of the same name: it would hide it (`State` hid `state`).

## Running things

- Tests never open a window: they use the dedicated server only, never the client.
- Example mods are themed on Rust (Ferris, crabs, bugs, the borrow checker), never on someone else's fiction.
- Keep benchmarks small, and do not run heavy jobs side by side.
- A test server that outlives its test holds port 42499; stop only the process you started.

## Game facts learned the hard way

- The API is generated from the installed game, found through `VINTAGE_STORY` or the usual install folders. `main` targets 1.23 (ADR 0066; .NET 10). Its `VintagestoryAPI.xml` documents the API.
- Entity behaviors run in list order. To change damage, a behavior must come before `health` (patch with `add` at `/server/behaviors/0`).
- Timers registered during start-up all fire on the first tick once loading ends, if it took longer than their delay. Chain them.
- `BlockBehavior.OnBlockBroken` is obsolete; the API uses `OnBlockRemoved`.
- Survival assets are in the `game` domain (`game:entities/lore/drifter.json`).
- Entity AI only runs near a player, so a test that expects it brings one in (`test.join`).
- The server handles a player's packets in order, which test players rely on. A game update can change the protocol: `host/Players.cs` is then what breaks.
- Since 1.23 a test player asks for a login token before identifying, and sends each packet's exact bytes.
- Since 1.23 the game refuses to read or write a mod's settings under a path with `..` in it.
- Game creatures' behavior lists and damage multipliers move between versions: tests do not patch them by index.
- A game update changes the bindings. `just names` records what it adds in `bindgen/names.txt` (read the diff), then `just check` shows what broke.
- An entity type JSON needs `client.behaviors`, even an empty one, or the asset loader throws.
- .NET optimises hot code late during server start-up; measure with `DOTNET_TC_CallCountingDelayMs=0` or wait.
