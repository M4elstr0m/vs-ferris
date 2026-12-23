// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! Typed messages between server and clients, without declaring C# packet types.
//!
//! [`#[vsferris::message]`](macro@crate::message) does all of this for a struct; a [`Channel`] by hand
//! is for what it does not cover, such as one type on two channels or a name another mod expects.
//!
//! # Examples
//!
//! ```rust,no_run
//! use vsferris::prelude::*;
//!
//! const SCORES: Channel<u32> = Channel::new("mymod:scores");
//!
//! // Call once on each side, when it starts.
//! fn start(api: Api) {
//!     SCORES.register(&api);
//!     if let Some(server) = api.as_server() {
//!         SCORES.on_client_message(&server, |player, score| {
//!             player.tell(&format!("{score} points"));
//!         });
//!     }
//! }
//! ```

use std::marker::PhantomData;

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::api::common::Api;
use crate::api::server::ServerPlayer;
use crate::rt::{Arg, Slot, closure, raw, rt_import, str_parts};

/// A named channel carrying one type of message.
///
/// Declare it as a constant, register it on both sides, then send and receive through it.
pub struct Channel<T> {
    name: &'static str,
    message: PhantomData<fn(T) -> T>,
}

impl<T> Clone for Channel<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Channel<T> {}

impl<T: Serialize + DeserializeOwned + 'static> Channel<T> {
    /// A channel with a name unique among mods, conventionally `modid:purpose`.
    pub const fn new(name: &'static str) -> Self {
        Self {
            name,
            message: PhantomData,
        }
    }

    pub(crate) fn name(self) -> &'static str {
        self.name
    }

    /// Call once on each side, when it starts.
    pub fn register(self, api: impl Arg<Api>) {
        let host = rt_import!("net_register", fn(api: u32, name: u32, length: u32));
        let api = api.arg();
        let name = str_parts(self.name);
        unsafe { host(api.raw(), name.0, name.1) }
    }

    fn receive(self, api: u32, run: impl Fn(*mut u64) + 'static) {
        let host = rt_import!(
            "net_receive",
            fn(api: u32, name: u32, length: u32, handler: u32)
        );
        let name = str_parts(self.name);
        unsafe { host(api, name.0, name.1, closure(run)) }
    }

    fn decode(self, text: String) -> Option<T> {
        serde_json::from_str(&text)
            .map_err(|error| log::error!("bad message on {}: {error}", self.name))
            .ok()
    }

    /// Handles messages arriving on the server, with the player who sent each one.
    pub fn on_client_message(
        self,
        api: impl Arg<Api>,
        handler: impl Fn(ServerPlayer, T) + 'static,
    ) {
        let api = api.arg();
        self.receive(api.raw(), move |slots| {
            // SAFETY: the host writes the player and the message.
            let (player, text) = unsafe {
                (
                    <ServerPlayer as Slot>::load(slots),
                    <String as Slot>::load(slots.add(1)),
                )
            };
            if let Some(message) = self.decode(text) {
                handler(player, message);
            }
        });
    }

    /// Handles messages arriving on a client from the server.
    pub fn on_server_message(self, api: impl Arg<Api>, handler: impl Fn(T) + 'static) {
        let api = api.arg();
        self.receive(api.raw(), move |slots| {
            // SAFETY: the host writes the message.
            let text = unsafe { <String as Slot>::load(slots) };
            if let Some(message) = self.decode(text) {
                handler(message);
            }
        });
    }

    fn send(self, operation: i32, player: u32, message: &T) {
        let host = rt_import!(
            "net_send",
            fn(operation: i32, name: u32, length: u32, player: u32, text: u32, text_length: u32)
        );
        match serde_json::to_string(message) {
            Ok(json) => {
                let name = str_parts(self.name);
                let text = str_parts(&json);
                unsafe { host(operation, name.0, name.1, player, text.0, text.1) }
            }
            Err(error) => log::error!("cannot send on {}: {error}", self.name),
        }
    }

    /// Sends to one player. Server side only.
    pub fn send_to(self, player: &ServerPlayer, message: &T) {
        self.send(0, raw(player), message);
    }

    /// Sends to every player. Server side only.
    pub fn broadcast(self, message: &T) {
        self.send(1, 0, message);
    }

    /// Sends to the server. Client side only.
    pub fn send_to_server(self, message: &T) {
        self.send(2, 0, message);
    }
}
