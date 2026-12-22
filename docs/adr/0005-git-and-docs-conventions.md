# 0005. Git, attribution and documentation conventions

- Status: accepted
- Date: 2026-12-22

## Decision

- Conventional Commits (`feat:`, `fix:`, `docs:`, `refactor:`, `test:`, `chore:`), sized as one coherent change each.
- Branches are named `type/short-description`, merged into `main` with `--no-ff`. Pull request titles follow the same convention.
- Claude may commit on its own and may add co-author lines. It does not push unless asked.
- Public API items carry doc comments, because the reference documentation is generated from them. Internal code is commented only where the reason is not obvious.

These override the author's global rules on doc comments and co-author lines for this project only.
