# 0038. Updates come from GitHub releases

- Status: accepted
- Date: 2026-12-23

## Context

The tool is installed from GitHub, and nothing told its user that a newer one existed.

## Decision

- A release is a GitHub release tagged `vX.Y.Z`, matching the workspace version of the commit it tags.
- In a terminal, every command compares the running version with the last release seen. When that is more than a day old, a second process asks GitHub, so no command waits for the network. A failed question is not repeated that day.
- The question goes through `curl`, then through `gh`, whose login can see a private repository.
- `vsferris upgrade` runs `cargo install --git` at the release's tag. A tool built from a folder is told to update the folder instead.
- `VSFERRIS_NO_UPDATE_CHECK` turns the daily question off.

## Consequences

A newer release is mentioned from the second command after it is seen. A release whose tag does not match its version would report itself outdated forever. Upgrading the tool does not move existing mods to the new API: `cargo update -p vsferris` does.
