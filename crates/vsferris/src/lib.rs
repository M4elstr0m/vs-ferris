// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! Write Vintage Story mods in Rust.
//!
//! The whole game API is here, generated from the installed game: [`api`] for the official modding
//! API, and `game_content` and friends for what ships with it. A mod derives from C# classes with
//! [`macro@class`]:
//!
//! ```ignore
//! use vsferris::prelude::*;
//!
//! #[derive(Default)]
//! struct Hello;
//!
//! #[vsferris::class(ModSystem)]
//! impl Hello {
//!     fn start_server_side(&self, api: ServerApi) {
//!         api.logger().notification("Hello from Rust", &[]);
//!     }
//! }
//! ```

#![allow(
    clippy::all,
    deprecated,
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    rustdoc::all,
    unused,
    unexpected_cfgs
)]

// Generated code names the crate as its users do.
extern crate self as vsferris;

pub mod collections;
pub mod commands;
mod conveniences;
mod errors;
pub mod math;
pub mod messages;
#[cfg(feature = "survival")]
pub mod microblock;
pub mod network;
pub mod patch;
pub mod prelude;
pub mod reflect;
pub mod rt;
pub mod saved;
pub mod screens;
pub mod storage;
mod task;
pub mod testing;
pub mod ui;

include!(concat!(env!("OUT_DIR"), "/bindings.rs"));

/// Where the build wrote the descriptions of every binding, for the build tool's tests.
#[doc(hidden)]
pub const GENERATED_DIR: &str = env!("OUT_DIR");

pub use errors::{GameError, try_call};
pub use messages::Message;
pub use rt::{Null, Object, Subscription, Type, class_of, client_api, null, on, server_api};
pub use saved::Saved;
pub use screens::Screen;
pub use task::background;
pub use vsferris_macros::{
    Saved, class, command, every, implements, message, on, on_message, screen, t, test,
};

// What the macros name, so that a mod depends on nothing else.
#[doc(hidden)]
pub mod __private {
    pub use serde;
    pub use serde_json;
}
