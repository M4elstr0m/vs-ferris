# 0025. Mods share one compiled API, and new projects build lean

- Status: accepted
- Date: 2026-12-22

## Context

A hello world mod's build folder reached 2.4 GB after an editor check, a test and a build. The API compiles to hundreds of megabytes per target and profile, and because it is a path dependency its incremental cache added about a gigabyte more.

## Decision

- New projects set `debug = false` and `incremental = false` for the dev profile. A mod never runs as a native debug build.
- `vsferris build` compiles a mod that is its own workspace in a target folder under the user's cache (`~/.cache/vsferris` on Linux), shared by all mods. A `CARGO_TARGET_DIR` of the user's own wins; mods with `libs/` keep their own, as their API differs.
- The generated C# project stays in the mod's own `target/`.

## Consequences

The first mod takes as long as before and leaves about 0.4 GB in the cache and, after an editor check and a test, about 0.5 GB of its own. The next mod's first build takes seconds and adds megabytes. The cache grows with game and tool versions and can be deleted at any time.
