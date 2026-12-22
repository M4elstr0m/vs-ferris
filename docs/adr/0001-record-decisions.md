# 0001. Record every decision as an ADR

- Status: accepted
- Date: 2026-12-22

## Context

The author wants a trace of every decision, and the project will be built across many Claude sessions that do not share memory.

## Decision

Every design, tooling or convention decision gets a record in `docs/adr/`, listed in its index.

## Consequences

A new session can learn why the code looks the way it does without guessing or re-arguing settled points.
