// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! Write Vintage Story mods in Rust.
//!
//! A mod is an ordinary Rust library. `vsferris build` turns it into an ordinary mod zip, and the
//! game loads it like any other mod.
//!
//! # A whole mod
//!
//! ```rust,no_run,standalone_crate
//! use vsferris::prelude::*;
//!
//! #[vsferris::on(player_loaded)]
//! fn greet(player: ServerPlayer) {
//!     player.tell(&format!("Hello, {}!", player.name()));
//! }
//!
//! #[vsferris::command("where", "where-cmd-desc")]
//! fn whereabouts(player: ServerPlayer) -> String {
//!     match player.entity() {
//!         Some(entity) => format!("{:?}", entity.pos().xyz()),
//!         None => "nowhere".into(),
//!     }
//! }
//! ```
//!
//! There is nothing to register and no class to write: the build finds what the attributes mark.
//!
//! # How a mod is shaped
//!
//! | To | Write |
//! |---|---|
//! | react to something happening | [`#[on(event)]`](macro@on) on a function |
//! | add a chat command | [`#[command]`](macro@command); its parameters are what the player types |
//! | do something repeatedly | [`#[every(500ms)]`](macro@every) |
//! | add an item, block, creature behavior or AI task | [`#[class(Base)]`](macro@class) on an `impl` |
//! | implement a C# interface | [`#[implements(Interface)]`](macro@implements) |
//! | talk between server and client | [`#[message]`](macro@message) and [`#[on_message]`](macro@on_message) |
//! | let other mods, C# ones included, call you | [`#[export]`](macro@export), see [`exports`] |
//! | tell other mods that something happened | [`#[event]`](macro@event), see [`exports`] |
//! | show a dialog | [`#[screen]`](macro@screen), see [`screens`] |
//! | keep state in the save | [`#[derive(Saved)]`](derive@Saved), see [`saved`] |
//! | translate a text | [`t!`] |
//! | test inside the game | [`#[test]`](macro@test), see [`testing`] |
//!
//! # Finding things
//!
//! The game's API is in [`api`], and what the game's own mods add is in `game_content` and its
//! neighbours. Names are Rust's (`ServerApi`, not `ICoreServerAPI`; `entities_around`, not
//! `GetEntitiesAround`), and the search box also takes the game's. Every item shows the C# it stands
//! for, with a link to the official reference where that covers it.
//!
//! In a terminal, `vsferris api <words>` searches the same, and `vsferris guide` prints the guide.
//! Tutorials and the guide are also on the [website](https://m4elstr0m.github.io/vs-ferris/).
//!
//! # Values and objects
//!
//! A game object is a handle: cloning it is cheap and both refer to the same C# object. There is no
//! null; what may be missing is an [`Option`], and `x.cast::<T>()` asks whether an object is a `T`.
//!
//! [`Vec3d`](math::Vec3d), [`Vec3f`](math::Vec3f), [`Vec3i`](math::Vec3i) and
//! [`BlockPos`](math::BlockPos) are plain values, so arithmetic on them never leaves the mod.
//!
//! ```rust
//! use vsferris::prelude::*;
//!
//! let feet = BlockPos::new(10, 120, -4);
//! assert_eq!(feet.down().up(), feet);
//! assert_eq!(feet.manhattan_distance(feet.offset(2, 0, 1)), 3);
//! ```
//!
//! # When something fails
//!
//! A panic, or an exception of the game's, ends the call that raised it and is logged; the mod and the
//! server go on. [`try_call`] catches it where the mod wants to carry on itself.
//!
//! # What leaves the mod
//!
//! Calling the game has a cost, from nothing for a property read to some 150 ns for a string. Keep
//! what a hot loop needs in Rust values, and give long computations to [`background`].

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
// The website's reference has no source pages, and no content mods: see site/build.py.
#![cfg_attr(vsferris_site, doc(html_no_source))]
#![cfg_attr(
    vsferris_site,
    doc = "\nThis online reference holds the game's API and what vs-ferris adds. The classes of the \
           game's own mods (`game_content` and its neighbours) are only in the reference built on \
           your machine."
)]

// Generated code names the crate as its users do.
extern crate self as vsferris;

pub mod collections;
pub mod commands;
mod conveniences;
mod errors;
pub mod exports;
pub mod math;
pub mod messages;
#[cfg(feature = "survival")]
pub mod microblock;
pub mod network;
pub mod patch;
pub mod prelude;
pub mod reflect;
#[doc(hidden)]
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
    Saved, class, command, event, every, export, implements, message, on, on_message, screen, t,
    test,
};

// What the macros name, so that a mod depends on nothing else.
#[doc(hidden)]
pub mod __private {
    pub use crate::__bases as bases;
    pub use crate::__interfaces as interfaces;
    pub use crate::{__ClientEvents, __ServerEvents};
    pub use serde;
    pub use serde_json;
    pub use vsferris_macros::__override_call;
}
