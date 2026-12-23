# 0051. The client check is one session and a written list

- Status: accepted
- Date: 2026-12-23
- Changes: [0029](0029-runnable-examples-and-client-check.md)

## Context

What runs only on a client was spread over a self-checking mod and loose notes of what had never run: screens seen, but not dialogs over blocks, shaders, particles, the examples' rendering, joining a server, or any call into OpenGL, OpenAL or GLFW.

## Decision

- [client-test.md](../client-test.md) lists what a person does and should see: first in one world, then joined to a server.
- `just client-check` builds and loads `clientcheck`, `pincer`, `bugtracker` and `tests/enginecheck` together. `scripts/client_check.py` copies the game's OpenTK libraries into `enginecheck/libs`; they are never committed.

## Consequences

`enginecheck` builds only where the game is installed, and is outside `just check` and `just smoke`.
