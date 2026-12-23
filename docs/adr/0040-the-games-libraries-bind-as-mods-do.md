# 0040. The game's libraries bind as mods do

- Status: accepted
- Date: 2026-12-23

## Context

The game ships OpenGL, OpenAL, GLFW, SQLite, protobuf and Harmony. A mod reaches them in C# by referencing the DLL, and `libs/` did the same in Rust only in name: the build failed on `0Harmony` and `protobuf-net`, whose names are not C# identifiers.

## Decision

- A library's C# alias is its file name with other characters replaced, and the generated C# declares it.
- A type that had to be numbered apart from a namesake in another module (`Gl4`) is also exported under its plain name where its own module has no other (`Gl`).
- A generic method that takes a pointer is bound through reflection, which accepts an address for one.

## Consequences

With all six bound, 136,487 of 136,498 members work. The rest return a reference or a `Span`, which Rust cannot hold. Binding them all makes the first build about 96 s, so a mod copies in only what it uses.
