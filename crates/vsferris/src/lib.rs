//! Write Vintage Story mods in Rust.
//!
//! The API follows the game's own shape: a mod is a type implementing [`ModSystem`], event
//! handlers are its methods, and game objects are small handles you can copy around.
//!
//! ```no_run
//! use vsferris::prelude::*;
//!
//! #[derive(Default)]
//! struct Greeter {
//!     joined: u32,
//! }
//!
//! impl ModSystem for Greeter {
//!     fn start_server_side(&mut self, api: &mut ServerApi<Self>) {
//!         api.event().player_join(Self::greet);
//!     }
//! }
//!
//! impl Greeter {
//!     fn greet(&mut self, player: Player) {
//!         self.joined += 1;
//!         player.send_message(&format!("Welcome, visitor number {}", self.joined));
//!     }
//! }
//!
//! vsferris::mod_system!(Greeter);
//! # fn main() {}
//! ```
//!
//! Mods are built with the `ferris` command, which turns them into ordinary Vintage Story mod
//! zips.

#![warn(missing_docs)]

mod behavior;
mod command;
mod data;
mod entity;
mod events;
mod host;
mod math;
mod network;
mod player;
mod runtime;
mod system;
pub mod world;

pub use behavior::{
    BlockBehavior, CollectibleBehavior, Damage, EntityBehavior, Handling, Interaction,
};
pub use command::{ChatCommand, CommandCall, TextCommandResult, privilege};
pub use entity::Entity;
pub use events::{BlockChange, ChatLine, ClientEvents, ListenerId, ServerEvents};
pub use math::{BlockPos, Vec3};
pub use network::{Channel, Network};
pub use player::{ItemStack, Player};
pub use system::{Api, ClientApi, ModSystem, ServerApi, Side};

/// Everything a typical mod needs.
pub mod prelude {
    pub use crate::{
        Api, BlockBehavior, BlockChange, BlockPos, Channel, ChatLine, ClientApi,
        CollectibleBehavior, CommandCall, Damage, Entity, EntityBehavior, Handling, Interaction,
        ItemStack, ModSystem, Player, ServerApi, Side, TextCommandResult, Vec3, privilege, world,
    };
    pub use log::{debug, error, info, warn};
    pub use std::time::Duration;
}

#[doc(hidden)]
pub mod __private {
    pub use crate::runtime::load;
}

/// Declares the mod's entry point. Use it once, with your [`ModSystem`] type.
#[macro_export]
macro_rules! mod_system {
    ($system:ty) => {
        #[cfg(target_arch = "wasm32")]
        #[unsafe(no_mangle)]
        extern "C" fn ferris_load(side: i32) {
            $crate::__private::load::<$system>(side);
        }
    };
}
