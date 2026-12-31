# Architecture decision records

One file per decision, numbered in order. A decision is never rewritten: to change it, add a new record and mark the old one "Superseded by NNNN".

Each record has: status, date, context, decision, consequences.

| # | Decision |
|---|---|
| [0001](0001-record-decisions.md) | Record every decision as an ADR |
| [0002](0002-compile-rust-to-csharp.md) | Compile Rust to WebAssembly, then to C#, then to a normal mod DLL |
| [0003](0003-self-contained-mods.md) | Every mod is self-contained |
| [0004](0004-tooling.md) | just, no CI, cross-platform, pinned targets |
| [0005](0005-git-and-docs-conventions.md) | Git, attribution and documentation conventions |
| [0006](0006-command-name.md) | The command is `vsferris` |
| [0007](0007-api-follows-vintage-story.md) | The API follows Vintage Story's shape, not an ECS (superseded) |
| [0008](0008-handles-not-references.md) | Game objects are handles and copied values (superseded) |
| [0009](0009-runtime-model.md) | One instance per side, queued re-entrancy, contained panics (superseded) |
| [0010](0010-host-boundary.md) | One generic host call with a shared operation list (superseded) |
| [0011](0011-testing.md) | Compare the translator, test the API on a real server |
| [0012](0012-reference-docs.md) | The API reference is rustdoc |
| [0013](0013-generate-the-api-from-the-game.md) | Generate the whole API from the game's assemblies |
| [0014](0014-imports-describe-themselves.md) | Imports describe themselves; each mod gets only the C# it uses |
| [0015](0015-objects-are-owned-handles.md) | Game objects are owned handles |
| [0016](0016-derive-from-csharp-classes.md) | Rust types derive from C# classes |
| [0017](0017-one-instance-and-contained-failures.md) | One instance per mod behind one lock, failures contained |
| [0018](0018-verifying-generated-code.md) | Compile every binding, and measure the boundary |
| [0019](0019-bind-other-mods.md) | Bind the DLLs a mod keeps in `libs/` |
| [0020](0020-background-jobs.md) | Heavy work runs in module instances of its own |
| [0021](0021-rust-conveniences-at-the-boundary.md) | Writable arrays, `try_call` and `rand` |
| [0022](0022-bind-every-member.md) | Every member is bound, through a late route where C# cannot name it |
| [0023](0023-target-wasi.md) | Mods compile for `wasm32-wasip1`, and the host is their operating system |
| [0024](0024-mpl-and-publishing.md) | MPL 2.0, and crates that can be published |
| [0025](0025-lean-and-shared-builds.md) | Mods share one compiled API, and new projects build lean |
| [0026](0026-check-override-names-in-constants.md) | Override names are checked in a constant |
| [0027](0027-in-game-tests-and-dev-commands.md) | Tests that run inside the game, and commands for daily work |
| [0028](0028-shortcuts-for-common-tasks.md) | A few shortcuts over the generated API |
| [0029](0029-runnable-examples-and-client-check.md) | Examples that test themselves, and a self-check for the client |
| [0030](0030-end-to-end-tests.md) | End to end tests: tests that wait, and players of their own |
| [0031](0031-rust-themed-examples.md) | Examples themed on Rust |
| [0032](0032-push-finished-work.md) | Finished work is pushed |
| [0033](0033-rust-names.md) | The API is named the way Rust names things |
| [0034](0034-nothing-registered-by-hand.md) | Nothing is registered by hand |
| [0035](0035-messages-and-saved-state.md) | Messages and saved state are types |
| [0036](0036-screens.md) | A screen is what it shows |
| [0037](0037-commands-and-templates.md) | Commands for daily work, renamed, and project templates |
| [0038](0038-updates-from-github-releases.md) | Updates come from GitHub releases |
| [0039](0039-the-reference-reads-like-std.md) | The reference reads like the standard library's |
| [0040](0040-the-games-libraries-bind-as-mods-do.md) | The game's libraries bind as mods do |
| [0041](0041-the-reference-from-a-terminal.md) | The reference is searched from a terminal, and new mods say how |
| [0042](0042-the-template-is-picked-in-ratatui.md) | The template is picked in a ratatui picker |
| [0043](0043-a-mod-is-pinned-to-the-tools-api.md) | A mod is pinned to the API its tool was built with |
| [0044](0044-names-are-recorded.md) | Rust names are recorded, so that a game update cannot move them |
| [0045](0045-what-an-update-broke.md) | The tool says what a game update broke |
| [0046](0046-the-website-is-a-book-and-a-reference.md) | The website is a book with the API reference beside it |
| [0047](0047-mistakes-stop-at-check.md) | A mod's mistakes stop at `check`, and text keys are checked strings |
| [0048](0048-releases-are-made-from-this-machine.md) | Releases are made from the maintainer's machine, without CI |
| [0049](0049-descriptions-are-always-keys.md) | A command description and a hot key name are always text keys |
| [0050](0050-a-mod-exports-functions.md) | A mod offers ordinary C# methods and events |
| [0051](0051-the-client-check-is-one-written-list.md) | The client check is one session and a written list |
| [0052](0052-the-benchmark-has-a-csharp-twin.md) | The benchmark has a C# twin |
| [0053](0053-the-runtime-is-tuned-to-the-benchmark.md) | The runtime is tuned to the benchmark |
| [0054](0054-fast-maps-are-chosen-by-name.md) | Fast maps are chosen by name |
| [0055](0055-common-methods-have-chosen-names.md) | Common methods have chosen names |
| [0056](0056-text-keys-are-left-to-the-compiler-in-editors.md) | Text keys are left to the compiler in editors |
| [0057](0057-event-names-are-listed-for-editors.md) | Event names are listed for editors |
| [0058](0058-new-and-init-start-a-repository.md) | New and init start a repository |
| [0059](0059-the-generated-api-is-written-as-many-files.md) | The generated API is written as many files |
| [0060](0060-a-release-description-lists-no-changes.md) | A release description lists no changes |
| [0061](0061-checks-follow-what-changed.md) | Checks follow what changed |
| [0062](0062-a-person-gets-a-viewer-and-colour-a-pipe-gets-text.md) | A person gets a viewer and colour, a pipe gets text |
| [0063](0063-hovering-says-what-can-be-written.md) | Hovering says what can be written |
| [0064](0064-method-names-complete-in-class-blocks.md) | Method names complete in class blocks |
| [0065](0065-a-mod-that-uses-nothing-still-builds.md) | A mod that uses nothing still builds |
| [0066](0066-main-follows-1-23.md) | Main follows 1.23 from its release candidates |
| [0067](0067-bytes-are-read-from-where-the-stream-is.md) | Bytes are read from where the stream is |
