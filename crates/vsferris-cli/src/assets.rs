// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! Finds the mistakes in asset files that would only show when the game loads them.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Result, bail};
use serde_json::Value;

use crate::relaxed;

/// A class an item, block or entity type asks the game for.
pub struct Reference {
    pub file: PathBuf,
    pub name: String,
}

// The folders whose files describe things that have a class.
const TYPES: &[&str] = &["blocktypes", "itemtypes", "entities"];

/// Reads every `.json` file under a mod's `assets` folder, and returns the classes its types name.
pub fn check(folder: &Path) -> Result<Vec<Reference>> {
    let mut problems = Vec::new();
    let mut references = Vec::new();
    for path in json_files(folder)? {
        let text = fs::read_to_string(&path)?;
        match relaxed::parse(&text) {
            Ok(value) => {
                // `assets/<domain>/<category>/..`
                let category = path.strip_prefix(folder).ok().and_then(|p| p.iter().nth(1));
                if TYPES.iter().any(|t| category.is_some_and(|c| c == *t)) {
                    let mut names = Vec::new();
                    classes(&value, &mut names);
                    references.extend(names.into_iter().map(|name| Reference {
                        file: path.clone(),
                        name,
                    }));
                }
            }
            Err((at, expected)) => {
                let before = &text[..at];
                let line = before.matches('\n').count() + 1;
                let column = before.chars().rev().take_while(|&c| c != '\n').count() + 1;
                problems.push(format!(
                    "{}:{line}:{column}: expected {expected}",
                    path.display()
                ));
            }
        }
    }
    if problems.is_empty() {
        return Ok(references);
    }
    problems.sort();
    bail!("{}", problems.join("\n"))
}

fn json_files(folder: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let mut pending = vec![folder.to_owned()];
    while let Some(path) = pending.pop() {
        if path.is_dir() {
            for entry in fs::read_dir(&path)? {
                pending.push(entry?.path());
            }
        } else if path.extension().is_some_and(|e| e == "json") {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

// The names in `class`, `entityClass`, their `ByType` forms and the lists of behaviors.
fn classes(value: &Value, names: &mut Vec<String>) {
    let Value::Object(object) = value else {
        return;
    };
    for (key, value) in object {
        let key = key.to_ascii_lowercase();
        match (key.as_str(), value) {
            ("class" | "entityclass", Value::String(name)) => names.push(name.clone()),
            ("classbytype" | "entityclassbytype", Value::Object(variants)) => {
                names.extend(
                    variants
                        .values()
                        .filter_map(|v| v.as_str())
                        .map(str::to_owned),
                );
            }
            ("behaviors" | "entitybehaviors", Value::Array(behaviors)) => {
                names.extend(
                    behaviors
                        .iter()
                        .filter_map(|b| b.get("name").and_then(Value::as_str))
                        .map(str::to_owned),
                );
            }
            _ => {}
        }
    }
}

// What is wrong with a class name that is none of the game's. `registered` are the names the mod
// gives the game, and `types` those its sources declare.
fn mistake(name: &str, registered: &[String], types: &[String]) -> Option<String> {
    if registered.iter().any(|r| r == name) {
        return None;
    }
    if types.iter().any(|t| t == name) {
        return Some(format!(
            "`{name}` is a type of the mod that the game is not told about: put \
             #[vsferris::class] on it"
        ));
    }
    let close = registered
        .iter()
        .find(|r| r.eq_ignore_ascii_case(name) || distance(r, name) <= name.len().min(9) / 4)?;
    Some(format!(
        "the mod registers no class `{name}`; did you mean `{close}`?"
    ))
}

fn distance(left: &str, right: &str) -> usize {
    let right: Vec<char> = right.chars().collect();
    let mut row: Vec<usize> = (0..=right.len()).collect();
    for (x, a) in left.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = x + 1;
        for (y, b) in right.iter().enumerate() {
            let above = row[y + 1];
            row[y + 1] = (diagonal + usize::from(a != *b)).min(row[y].min(above) + 1);
            diagonal = above;
        }
    }
    row[right.len()]
}

/// Fails when the mod's assets ask for a class by a name the game will not find. A name the game's
/// own assets use is one of the game's, however much it looks like one of the mod's.
pub fn check_classes(
    references: &[Reference],
    registered: &[String],
    project: &Path,
    game: &Path,
) -> Result<()> {
    let mut types = Vec::new();
    source_types(&project.join("src"), &mut types);
    let mut suspects: Vec<(&Reference, String)> = references
        .iter()
        .filter_map(|r| Some((r, mistake(&r.name, registered, &types)?)))
        .collect();
    if suspects.is_empty() {
        return Ok(());
    }
    let games = game_classes(&game.join("assets"));
    suspects.retain(|(reference, _)| !games.contains(&reference.name));
    if suspects.is_empty() {
        return Ok(());
    }
    let report: Vec<String> = suspects
        .iter()
        .map(|(reference, why)| format!("{}: {why}", reference.file.display()))
        .collect();
    bail!("{}", report.join("\n"))
}

// The structs and enums a mod declares, as far as a look at its lines can tell.
fn source_types(folder: &Path, types: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for path in entries.filter_map(Result::ok).map(|e| e.path()) {
        if path.is_dir() {
            source_types(&path, types);
        } else if let Ok(source) = fs::read_to_string(&path) {
            for line in source.lines() {
                let mut words = line.split_whitespace();
                while let Some(word) = words.next() {
                    if matches!(word, "struct" | "enum") {
                        types.extend(words.next().map(|name| {
                            name.chars()
                                .take_while(|c| c.is_alphanumeric() || *c == '_')
                                .collect()
                        }));
                    }
                }
            }
        }
    }
}

fn game_classes(assets: &Path) -> BTreeSet<String> {
    let mut names = Vec::new();
    for file in json_files(assets).unwrap_or_default() {
        if let Some(value) = fs::read_to_string(file)
            .ok()
            .and_then(|text| relaxed::parse(&text).ok())
        {
            classes(&value, &mut names);
        }
    }
    names.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_game_reads_passes() {
        let relaxed =
            "\u{feff}{ // a comment\n  code: 'stick', \"list\": [1, -2.5e3, true,], /* and */ }";
        let read = relaxed::parse(relaxed).unwrap();
        assert_eq!(
            read,
            serde_json::json!({ "code": "stick", "list": [1, -2500.0, true] })
        );
    }

    #[test]
    fn mistakes_are_found_where_they_are() {
        let failure = |text| relaxed::parse(text).unwrap_err();
        assert_eq!(failure("{ \"a\": 1 \"b\": 2 }"), (9, "`,` or `}`"));
        assert_eq!(failure("[1, 2"), (5, "`,` or `]`"));
        assert_eq!(failure("{ a 1 }"), (4, "`:`"));
        assert_eq!(failure("{}}"), (2, "the end of the file"));
        assert_eq!(failure("[\"open]"), (1, "a closing quote for this string"));
    }

    #[test]
    fn the_macros_read_assets_the_same_way() {
        let copy = Path::new(env!("CARGO_MANIFEST_DIR")).join("../vsferris-macros/src/relaxed.rs");
        if let Ok(copy) = fs::read_to_string(copy) {
            assert_eq!(
                copy,
                include_str!("relaxed.rs"),
                "keep the two files the same"
            );
        }
    }

    #[test]
    fn asset_types_name_their_classes() {
        let block = relaxed::parse(
            "{ class: 'Lever', entityClass: 'Counter', behaviors: [{ name: 'Sticky' }],
               classByType: { '*-up': 'UpLever' }, attributes: { class: 'not this' } }",
        )
        .unwrap();
        let mut names = Vec::new();
        classes(&block, &mut names);
        names.sort();
        assert_eq!(names, ["Counter", "Lever", "Sticky", "UpLever"]);
    }

    #[test]
    fn a_wrong_class_name_is_told_apart_from_the_games() {
        let mine = ["Gadget".to_owned()];
        let types = ["Widget".to_owned()];
        let told = |name| mistake(name, &mine, &types);
        assert!(told("Gadget").is_none() && told("ItemSword").is_none());
        assert!(told("Gadgett").unwrap().contains("did you mean `Gadget`"));
        assert!(told("Widget").unwrap().contains("#[vsferris::class]"));
    }
}
