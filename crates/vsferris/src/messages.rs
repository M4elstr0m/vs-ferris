// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! Typed messages that name their own channel: see [`Message`].
//!
//! # Usage
//!
//! Server and client are separate programs, even in single player. A struct marked
//! [`#[vsferris::message]`](macro@crate::message) can cross between them; its channel is registered on
//! both sides by the build.
//!
//! A function marked [`#[vsferris::on_message]`](macro@crate::on_message) receives it: with a
//! `ServerPlayer` parameter it runs on the server, without on the client.
//!
//! # Examples
//!
//! ```rust,no_run,standalone_crate
//! use vsferris::prelude::*;
//!
//! #[vsferris::message]
//! struct Squash {
//!     bugs: u32,
//! }
//!
//! #[vsferris::message]
//! struct Tally {
//!     squashed: u32,
//! }
//!
//! // On the server: a player's game asked, and gets an answer.
//! #[vsferris::on_message]
//! fn squash(player: ServerPlayer, order: Squash) {
//!     Tally { squashed: order.bugs }.send_to(&player);
//! }
//!
//! // On the client.
//! #[vsferris::on_message]
//! fn show(tally: Tally) {
//!     info!("{} squashed", tally.squashed);
//! }
//! ```

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::api::server::ServerPlayer;
use crate::network::Channel;

/// A struct that travels between server and clients; make one with `#[vsferris::message]`, and
/// receive it with `#[vsferris::on_message]`.
pub trait Message: Serialize + DeserializeOwned + Sized + 'static {
    /// `modid:TypeName`.
    const CHANNEL: &'static str;

    /// The channel that carries this message, for what the methods here do not cover.
    fn channel() -> Channel<Self> {
        Channel::new(Self::CHANNEL)
    }

    /// Sends to one player. Server side only.
    fn send_to(&self, player: &ServerPlayer) {
        Self::channel().send_to(player, self);
    }

    /// Sends to every player. Server side only.
    fn broadcast(&self) {
        Self::channel().broadcast(self);
    }

    /// Sends to the server. Client side only.
    fn send_to_server(&self) {
        Self::channel().send_to_server(self);
    }
}
