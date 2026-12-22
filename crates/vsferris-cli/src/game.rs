// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

use std::env;
use std::path::PathBuf;

use anyhow::{Context, Result, anyhow, bail};

use crate::locate;

/// The folder holding the game, from `VINTAGE_STORY` or the usual places.
pub fn install_dir() -> Result<PathBuf> {
    locate::install_dir().map_err(|message| anyhow!(message))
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
