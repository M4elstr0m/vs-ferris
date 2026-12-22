// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

// Shared by the build script and the `vsferris` tool.
pub const API_ASSEMBLY: &str = "VintagestoryAPI.dll";

/// The folder holding the game, from `VINTAGE_STORY` or the usual places.
pub fn install_dir() -> Result<std::path::PathBuf, String> {
    use std::env;
    use std::path::PathBuf;

    if let Some(path) = env::var_os("VINTAGE_STORY").map(PathBuf::from) {
        if path.join(API_ASSEMBLY).is_file() {
            return Ok(path);
        }
        return Err(format!(
            "VINTAGE_STORY is {}, which has no {API_ASSEMBLY}",
            path.display()
        ));
    }
    let mut candidates = Vec::new();
    if let Some(app_data) = env::var_os("APPDATA").map(PathBuf::from) {
        candidates.push(app_data.join("Vintagestory"));
    }
    if let Some(home) = env::home_dir() {
        for relative in [
            "Games/VintageStory/installed",
            "Games/vintagestory",
            ".local/share/vintagestory",
            "ApplicationData/vintagestory",
        ] {
            candidates.push(home.join(relative));
        }
    }
    candidates.extend(
        [
            "/opt/vintagestory",
            "/usr/share/vintagestory",
            "/Applications/Vintage Story.app",
        ]
        .map(PathBuf::from),
    );
    candidates
        .into_iter()
        .find(|path| path.join(API_ASSEMBLY).is_file())
        .ok_or_else(|| {
            "cannot find Vintage Story; set VINTAGE_STORY to its install folder".to_owned()
        })
}
