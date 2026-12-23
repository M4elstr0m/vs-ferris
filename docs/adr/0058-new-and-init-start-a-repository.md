# 0058. New and init start a repository

- Status: accepted
- Date: 2026-12-23

## Decision

`vsferris new` and `init` run `git init` in the project, as `cargo new` does, unless the folder is already in a repository. Nothing is committed. Without git installed, the project is written all the same.
