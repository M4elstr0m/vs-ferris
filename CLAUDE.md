# vs-ferris

Write Vintage Story mods entirely in Rust. Mods build into ordinary mod zips.

**Read first:** [docs/STATUS.md](docs/STATUS.md) (what works, what is unverified, what is next), then [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). Decisions are in [docs/adr/](docs/adr/). [docs/INITIAL.md](docs/INITIAL.md) records the original request and **must never be edited**.

## Rules

- The command is `vsferris` (never `ferris`). The project is `vs-ferris`.
- No CI. `just check` before merging; `just smoke` after touching the host, translator or API (it needs the game).
- Commit as you go, Conventional Commits, one coherent change each. Branches `type/short-description`, merged into `main` with `--no-ff`. Do not push unless asked. Co-author lines are allowed here.
- Record every decision as a new ADR and list it in the ADR index.
- Public API items get doc comments. Elsewhere, comment only what is not obvious.
- No em dashes or spaced hyphens as sentence connectors, in prose or comments.
- Never read or write the author's game data folder (`~/.config/VintagestoryData`) from tests.
- Keep the mod-facing API free of boilerplate, lifetimes and .NET concepts.
- Before ending a session, update `docs/STATUS.md`.

## Layout

| Path | What |
|---|---|
| `crates/vsferris` | The API mod authors use |
| `crates/vsferris-abi` | Operation list and binary codec |
| `crates/vsferris-translate` | WebAssembly to C# |
| `crates/vsferris-cli` | The `vsferris` command; `host/` holds the C# compiled into every mod |
| `examples/sting` | The test case from the original request |
| `examples/smoke` | Server test mod |

## Adding an API function

1. Add a name to `operations!` in `crates/vsferris-abi/src/lib.rs`.
2. Add the Rust method in `crates/vsferris`, with a doc comment.
3. Add the `case` in `crates/vsferris-cli/host/Requests.cs` (read arguments in the order written).
4. Add a check to `examples/smoke` if a server without players can exercise it.
5. `just check && just smoke`.

Events go in `events.rs` plus `host/Events.cs`; behavior hooks in `behavior.rs` plus `host/Behaviors.cs`.

## Game facts learned the hard way

- The game is at `~/Games/VintageStory/installed` (1.22.7, .NET 10). `VintagestoryAPI.xml` there documents the API.
- Entity behaviors run in list order. To change damage, a behavior must come before `health` (patch with `add` at `/server/behaviors/0`).
- Timers registered during start-up all fire on the first tick once loading ends, if it took longer than their delay. Chain them.
- `BlockBehavior.OnBlockBroken` is obsolete; the API uses `OnBlockRemoved`.
- Survival assets are in the `game` domain (`game:entities/lore/drifter.json`).
