// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! Keeping `serde` values in the save game and in mod configuration files, and reading them from
//! JSON assets.
//!
//! # Usage
//!
//! | Kept | Read | Written |
//! |---|---|---|
//! | with the world (server side) | [`load`] | [`save`] |
//! | in the mod's configuration folder | [`load_config`], [`config_or_default`] | [`save_config`] |
//! | as a JSON asset of a mod | [`load_asset`], [`load_assets`] | |
//!
//! For the fields of a block entity, a behavior or a mod system, [`Saved`](crate::saved) is shorter.
//!
//! # Examples
//!
//! ```rust,no_run
//! use vsferris::storage;
//!
//! #[derive(Default, serde::Serialize, serde::Deserialize)]
//! struct Settings {
//!     greeting: String,
//! }
//!
//! fn start() {
//!     // Read, or written with its defaults for the player to edit.
//!     let settings: Settings = storage::config_or_default("mymod.json");
//!
//!     let visits: u32 = storage::load("mymod:visits").unwrap_or(0);
//!     storage::save("mymod:visits", &(visits + 1));
//! }
//! ```

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::api::common::Api;
use crate::api::datastructures::JsonObject;
use crate::rt::{rt_import, str_parts, string};

fn read(configuration: bool, name: &str) -> Option<String> {
    let host = rt_import!(
        "storage_read",
        fn(configuration: i32, name: u32, length: u32, found: u32) -> i64
    );
    let name = str_parts(name);
    let mut found = 0u32;
    let text = string(unsafe {
        host(
            configuration as i32,
            name.0,
            name.1,
            (&raw mut found) as usize as u32,
        )
    });
    (found != 0).then_some(text)
}

fn write(configuration: bool, name: &str, value: &impl Serialize) {
    let host = rt_import!(
        "storage_write",
        fn(configuration: i32, name: u32, length: u32, text: u32, text_length: u32)
    );
    match serde_json::to_string_pretty(value) {
        Ok(json) => {
            let name = str_parts(name);
            let text = str_parts(&json);
            unsafe { host(configuration as i32, name.0, name.1, text.0, text.1) }
        }
        Err(error) => log::error!("cannot store {name}: {error}"),
    }
}

/// Reads a JSON asset, such as `"mymod:config/quests.json"`, as written by any mod or the game.
pub fn load_asset<T: DeserializeOwned>(api: &Api, location: &str) -> Option<T> {
    let asset = api.assets().try_get(location)?;
    JsonObject::from_json(&asset.to_text()).to()
}

/// Reads every JSON asset whose path starts with `path`, such as `"config/quests/"`, from every
/// mod, with where each one came from. Files that do not fit `T` are logged and left out.
pub fn load_assets<T: DeserializeOwned>(api: &Api, path: &str) -> Vec<(String, T)> {
    api.assets()
        .many(path)
        .iter()
        .filter_map(|asset| {
            let location = asset.location()?.to_string();
            let value = JsonObject::from_json(&asset.to_text()).to()?;
            Some((location, value))
        })
        .collect()
}

impl JsonObject {
    /// Reads this JSON, such as a block's `attributes`, into any `serde` type.
    pub fn to<T: DeserializeOwned>(&self) -> Option<T> {
        decode("a JSON value", Some(self.to_string()))
    }
}

fn decode<T: DeserializeOwned>(name: &str, text: Option<String>) -> Option<T> {
    serde_json::from_str(&text?)
        .map_err(|error| log::error!("cannot read {name}: {error}"))
        .ok()
}

/// Reads a value kept in the save game. Server side only.
pub fn load<T: DeserializeOwned>(key: &str) -> Option<T> {
    decode(key, read(false, key))
}

/// Keeps a value in the save game, under a key private to this mod. Server side only.
pub fn save<T: Serialize>(key: &str, value: &T) {
    write(false, key, value);
}

/// Reads a JSON file from the `ModConfig` folder.
pub fn load_config<T: DeserializeOwned>(file_name: &str) -> Option<T> {
    decode(file_name, read(true, file_name))
}

/// Reads the mod's settings, first writing the defaults if there is no file for players to edit.
/// A file that cannot be read is logged, left alone and replaced by the defaults in memory.
pub fn config_or_default<T: Default + Serialize + DeserializeOwned>(file_name: &str) -> T {
    match read(true, file_name) {
        Some(text) => decode(file_name, Some(text)).unwrap_or_default(),
        None => {
            let defaults = T::default();
            save_config(file_name, &defaults);
            defaults
        }
    }
}

/// Writes a JSON file to the `ModConfig` folder.
pub fn save_config<T: Serialize>(file_name: &str, value: &T) {
    write(true, file_name, value);
}
