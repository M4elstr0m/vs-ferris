use std::env;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};

const API_ASSEMBLY: &str = "VintagestoryAPI.dll";

/// The folder holding the game, from `VINTAGE_STORY` or the usual places.
pub fn install_dir() -> Result<PathBuf> {
    if let Some(path) = env::var_os("VINTAGE_STORY").map(PathBuf::from) {
        if path.join(API_ASSEMBLY).is_file() {
            return Ok(path);
        }
        bail!(
            "VINTAGE_STORY is {}, which has no {API_ASSEMBLY}",
            path.display()
        );
    }
    candidates()
        .into_iter()
        .find(|path| path.join(API_ASSEMBLY).is_file())
        .context("cannot find Vintage Story; set VINTAGE_STORY to its install folder")
}

fn candidates() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Some(app_data) = env::var_os("APPDATA").map(PathBuf::from) {
        paths.push(app_data.join("Vintagestory"));
    }
    if let Some(home) = env::home_dir() {
        for relative in [
            "Games/VintageStory/installed",
            "Games/vintagestory",
            ".local/share/vintagestory",
            "ApplicationData/vintagestory",
        ] {
            paths.push(home.join(relative));
        }
    }
    paths.extend(
        [
            "/opt/vintagestory",
            "/usr/share/vintagestory",
            "/Applications/Vintage Story.app",
        ]
        .map(PathBuf::from),
    );
    paths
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
