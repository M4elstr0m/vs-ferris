# 0047. A mod's mistakes stop at `check`, and text keys are checked strings

- Status: accepted
- Date: 2026-12-23

## Context

Trying a first mod as a newcomer showed mistakes that built and only failed in the game, or not at all: a misspelled override far from the real name, a missing `#[class]`, a wrong class name in JSON, a misspelled text key. Overrides also had to list every parameter, and a type with no overrides needed an empty `impl`. Command descriptions had to repeat the mod id (`"hello:command-hello"`) to be translated, while `t!` did not.

An enum of text keys was considered in place of the strings of `t!`.

## Decision

- Every `&self` method of a `#[class]` block is an override. Any other name is an error; a method of the mod's own is `#[helper]` or in a plain `impl`.
- An override takes the parameters it uses, matched by the game's names (leading and trailing underscores ignored), or all of them in order under any names.
- `#[class]` can stand on the struct of a type that overrides nothing.
- Keys stay strings, and `t!` looks the mod's own keys up in `assets/<modid>/lang/en.json` while compiling, with the number of arguments, as `format!` checks its text.
- A command description or hot key name without spaces is such a key; the mod id is added for the author.
- `check` and `build` compare the class names of item, block and entity types with the mod's: a name that is a type of the mod's without `#[class]`, or is close to a registered one and is not the game's, is an error. A test run counts the game's "no such class registered" as an error.

An enum would be a second list of the keys next to the language file, kept in step by hand or by code generation in every mod, and it could not name the texts of the game or of other mods. Checking the string against the file catches the same mistakes with one source of truth.

## Consequences

A mod with an own `&self` method not marked `#[helper]` stops compiling. Texts in other domains are not checked. A wrong class name that is nothing like any of the mod's is only found by a test run. The JSON reader is kept twice, in the macros and in the tool, and a test keeps the copies the same.
