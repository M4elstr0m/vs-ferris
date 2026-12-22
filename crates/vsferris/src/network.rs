use std::marker::PhantomData;
use std::rc::Rc;

use serde::Serialize;
use serde::de::DeserializeOwned;
use vsferris_abi::{Op, Reader, Writer};

use crate::host;
use crate::player::Player;
use crate::runtime::{Shared, add_handler};

/// A named channel carrying one type of message between server and clients.
///
/// Declare it once as a constant, register it in [`crate::ModSystem::start`], then send and
/// receive through it:
///
/// ```
/// use vsferris::prelude::*;
///
/// #[derive(serde::Serialize, serde::Deserialize)]
/// struct Warning {
///     distance: f64,
/// }
///
/// const WARNINGS: Channel<Warning> = Channel::new("mymod:warnings");
/// ```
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

impl<T: Serialize + DeserializeOwned> Channel<T> {
    /// A channel with a name unique among mods, conventionally `modid:purpose`.
    pub const fn new(name: &'static str) -> Self {
        Self {
            name,
            message: PhantomData,
        }
    }

    fn send(self, op: Op, arguments: Writer, message: &T) {
        match serde_json::to_string(message) {
            Ok(json) => host::send(op, arguments.str(self.name).str(&json)),
            Err(error) => log::error!("cannot send on {}: {error}", self.name),
        }
    }

    /// Sends to one player. Server side only.
    pub fn send_to(self, player: Player, message: &T) {
        self.send(Op::SendToPlayer, player.write(Writer::new()), message);
    }

    /// Sends to every player. Server side only.
    pub fn broadcast(self, message: &T) {
        self.send(Op::Broadcast, Writer::new(), message);
    }

    /// Sends to the server. Client side only.
    pub fn send_to_server(self, message: &T) {
        self.send(Op::SendToServer, Writer::new(), message);
    }
}

/// Channel registration and receiving, reached through `api.network()`.
pub struct Network<M> {
    pub(crate) system: Rc<Shared<M>>,
}

impl<M: 'static> Network<M> {
    /// Registers a channel. Both sides must do this, so call it from `start`.
    pub fn register_channel<T: Serialize + DeserializeOwned>(&mut self, channel: Channel<T>) {
        host::send(Op::RegisterChannel, Writer::new().str(channel.name));
    }

    fn receive<E: 'static, T: Serialize + DeserializeOwned + 'static>(
        &mut self,
        channel: Channel<T>,
        sender: impl Fn(&mut Reader<'_>) -> E + 'static,
        handler: impl Fn(&mut M, E, T) + 'static,
    ) {
        let system = self.system.clone();
        let id = add_handler(move |reader| {
            let sender = sender(reader);
            match serde_json::from_str(&reader.read_string()) {
                Ok(message) => system.with(|system| {
                    handler(system, sender, message);
                    Vec::new()
                }),
                Err(error) => {
                    log::error!("bad message on {}: {error}", channel.name);
                    Some(Vec::new())
                }
            }
        });
        let kind = format!("Message:{}", channel.name);
        host::send(Op::Subscribe, Writer::new().u32(id).str(&kind));
    }

    /// Handles messages arriving on the server, with the player who sent each one.
    pub fn on_client_message<T: Serialize + DeserializeOwned + 'static>(
        &mut self,
        channel: Channel<T>,
        handler: impl Fn(&mut M, Player, T) + 'static,
    ) {
        self.receive(channel, Player::read, handler);
    }

    /// Handles messages arriving on a client from the server.
    pub fn on_server_message<T: Serialize + DeserializeOwned + 'static>(
        &mut self,
        channel: Channel<T>,
        handler: impl Fn(&mut M, T) + 'static,
    ) {
        self.receive(
            channel,
            |_| (),
            move |system, (), message| handler(system, message),
        );
    }
}
