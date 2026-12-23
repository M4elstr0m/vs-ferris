// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! State that outlives the server: see [`Saved`].
//!
//! # Usage
//!
//! Derive [`Saved`](derive@crate::Saved) on the type of a block entity, an entity behavior or a mod
//! system. Its `Cell` and `RefCell` fields are kept: with the block, with the entity, or with the
//! world. Numbers, `bool` and `String` are the game's own attributes; other types are stored as JSON
//! and need `serde`.
//!
//! # Examples
//!
//! ```rust,no_run,standalone_crate
//! use std::cell::Cell;
//! use vsferris::prelude::*;
//!
//! #[derive(Default, vsferris::Saved)]
//! struct Counter {
//!     visits: Cell<u32>,
//! }
//!
//! #[vsferris::class(BlockEntity, name = "Counter")]
//! impl Counter {
//!     #[every(1s)]
//!     fn count(&self, this: &BlockEntity) {
//!         self.visits.set(self.visits.get() + 1);
//!         this.mark_dirty();
//!     }
//! }
//! ```

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::api::datastructures::ITreeAttribute;

/// Kept in the save by the game, for a type with `#[derive(Saved)]`.
///
/// On a `BlockEntity` the fields are saved with the block, on an `EntityBehavior` with the entity,
/// and on a `ModSystem` with the world. Each field is written under its own name, so a renamed
/// field starts again from its default. Call `mark_dirty` on a block entity for the client to see a
/// change.
pub trait Saved {
    /// Writes every saved field into the tree.
    fn save_to(&self, tree: &ITreeAttribute);
    /// Reads back the fields the tree has, leaving the others alone.
    fn load_from(&self, tree: &ITreeAttribute);
}

#[doc(hidden)]
pub fn put<T: Serialize + ?Sized>(tree: &ITreeAttribute, key: &str, value: &T) {
    match serde_json::to_string(value) {
        Ok(json) => tree.set_string(key, &json),
        Err(error) => log::error!("cannot save {key}: {error}"),
    }
}

#[doc(hidden)]
pub fn take<T: DeserializeOwned>(tree: &ITreeAttribute, key: &str) -> Option<T> {
    if !tree.has_attribute(key) {
        return None;
    }
    serde_json::from_str(&tree.get_string(key))
        .map_err(|error| log::error!("cannot load {key}: {error}"))
        .ok()
}
