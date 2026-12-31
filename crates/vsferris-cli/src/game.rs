// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

use std::path::{Path, PathBuf};
use std::{env, fs};

use anyhow::{Context, Result, anyhow, bail};

use crate::locate;

/// The folder holding the game, from `VINTAGE_STORY` or the usual places.
pub fn install_dir() -> Result<PathBuf> {
    locate::install_dir().map_err(|message| anyhow!(message))
}

/// The version the game in `folder` marks itself with, an empty file in its assets.
pub fn version(folder: &Path) -> Option<String> {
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

/// Where `vsferris` keeps what all mods can share.
pub fn cache_dir() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        env::home_dir().map(|home| home.join("Library/Caches"))
    } else {
        env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .or_else(|| env::home_dir().map(|home| home.join(".cache")))
    };
    base.map(|base| base.join("vsferris"))
}

/// The game's data folder, which holds `Mods`, saves and logs.
pub fn data_dir() -> Result<PathBuf> {
    let base = if cfg!(windows) {
        env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        env::home_dir().map(|home| home.join("Library/Application Support"))
    } else {
        env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| env::home_dir().map(|home| home.join(".config")))
    };
    let path = base
        .context("cannot find your home folder")?
        .join("VintagestoryData");
    if !path.is_dir() {
        bail!("{} does not exist; pass --data-path", path.display());
    }
    Ok(path)
}
