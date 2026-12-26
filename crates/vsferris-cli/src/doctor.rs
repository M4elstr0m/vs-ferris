// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! `vsferris doctor`: is this machine ready to build mods?

use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::{Result, ensure};

use crate::{game, style};

const DOTNET_MAJOR: u32 = 10;

struct Check {
    what: &'static str,
    found: Result<String, String>,
}

pub fn doctor() -> Result<()> {
    let checks = [
        Check {
            what: "Vintage Story",
            found: the_game(),
        },
        Check {
            what: ".NET SDK",
            found: dotnet(),
        },
        Check {
            what: "Rust target wasm32-wasip1",
            found: wasm_target(),
        },
    ];
    let ok = style::paint(|palette| palette.good, "ok");
    let note = style::paint(|palette| palette.quiet, "note");
    for check in &checks {
        match &check.found {
            Ok(found) => println!("{ok}       {}: {found}", check.what),
            Err(problem) => {
                let missing = style::paint(|palette| palette.bad, "missing");
                println!("{missing}  {}: {problem}", check.what);
            }
        }
    }
    match game::data_dir() {
        Ok(data) => println!("{ok}       game data folder: {}", data.display()),
        Err(_) => println!("{note}     no game data folder yet; `install` needs --data-path"),
    }
    if let Some(cache) = game::cache_dir() {
        println!(
            "{note}     builds are shared in {} (safe to delete)",
            cache.display()
        );
    }
    ensure!(
        checks.iter().all(|check| check.found.is_ok()),
        "this machine is not ready yet"
    );
    println!("{}", style::paint(|palette| palette.strong, "Ready."));
    Ok(())
}

fn the_game() -> Result<String, String> {
    let folder = game::install_dir().map_err(|error| error.to_string())?;
    let version = game_version(&folder).unwrap_or_else(|| "unknown version".to_owned());
    Ok(format!("{version} in {}", folder.display()))
}

// The game marks its version with an empty file in its assets.
fn game_version(folder: &Path) -> Option<String> {
    fs::read_dir(folder.join("assets"))
        .ok()?
        .filter_map(Result::ok)
        .find_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            Some(
                name.strip_prefix("version-")?
                    .strip_suffix(".txt")?
                    .to_owned(),
            )
        })
}

fn output(program: &str, arguments: &[&str]) -> Option<String> {
    let output = Command::new(program).args(arguments).output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

fn dotnet() -> Result<String, String> {
    let needed = format!("install the .NET {DOTNET_MAJOR} SDK");
    let list = output("dotnet", &["--list-sdks"]).ok_or_else(|| needed.clone())?;
    newest_sdk(&list)
        .filter(|version| major(version) >= DOTNET_MAJOR)
        .ok_or(needed)
}

fn major(version: &str) -> u32 {
    version
        .split('.')
        .next()
        .and_then(|major| major.parse().ok())
        .unwrap_or(0)
}

fn newest_sdk(list: &str) -> Option<String> {
    list.lines()
        .filter_map(|line| line.split_whitespace().next())
        .max_by_key(|version| major(version))
        .map(str::to_owned)
}

fn wasm_target() -> Result<String, String> {
    let add = "run `rustup target add wasm32-wasip1`".to_owned();
    let folder = output(
        "rustc",
        &["--print", "target-libdir", "--target", "wasm32-wasip1"],
    )
    .ok_or_else(|| add.clone())?;
    let installed = fs::read_dir(folder.trim()).is_ok_and(|mut entries| entries.next().is_some());
    installed.then(|| "installed".to_owned()).ok_or(add)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_sdk_wins() {
        let list = "8.0.100 [/a]\n10.0.103 [/a]\n9.0.1 [/a]\n";
        assert_eq!(newest_sdk(list).as_deref(), Some("10.0.103"));
    }
}
