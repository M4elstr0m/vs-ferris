use std::rc::Rc;
use std::time::Duration;

use vsferris_abi::{Op, Reader, Writer};

use crate::entity::Entity;
use crate::host;
use crate::math::BlockPos;
use crate::player::Player;
use crate::runtime::{Shared, add_handler, remove_handler};

/// Identifies a tick listener or delayed callback so that it can be cancelled.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ListenerId(u32);

/// A block a player broke or placed.
#[derive(Clone, Copy, Debug)]
pub struct BlockChange {
    /// Who did it.
    pub player: Player,
    /// Where.
    pub position: BlockPos,
}

/// Something a player said in chat.
#[derive(Clone, Debug)]
pub struct ChatLine {
    /// Who said it.
    pub player: Player,
    /// What was said.
    pub message: String,
}

/// Creates a handler that decodes an event and passes it to the mod.
pub(crate) fn listener<M: 'static, E: 'static>(
    system: &Rc<Shared<M>>,
    decode: impl Fn(&mut Reader<'_>) -> E + 'static,
    handler: impl Fn(&mut M, E) + 'static,
) -> u32 {
    let system = system.clone();
    add_handler(move |reader| {
        let event = decode(reader);
        system.with(|system| {
            handler(system, event);
            Vec::new()
        })
    })
}

macro_rules! subscriptions {
    ($(
        $(#[$doc:meta])*
        $name:ident($event:ty) = $kind:literal, $decode:expr;
    )+) => {
        $(
            $(#[$doc])*
            pub fn $name(&mut self, handler: impl Fn(&mut M, $event) + 'static) {
                let id = listener(&self.system, $decode, handler);
                host::send(Op::Subscribe, Writer::new().u32(id).str($kind));
            }
        )+
    };
}

macro_rules! timers {
    () => {
        /// Runs a method repeatedly, passing the seconds elapsed since its last run.
        pub fn register_game_tick_listener(
            &mut self,
            interval: Duration,
            handler: impl Fn(&mut M, f32) + 'static,
        ) -> ListenerId {
            let id = listener(
                &self.system,
                |reader: &mut Reader<'_>| reader.read_f32(),
                handler,
            );
            host::send(
                Op::RegisterTickListener,
                Writer::new().u32(id).i32(millis(interval)),
            );
            ListenerId(id)
        }

        /// Runs a method once, after a delay.
        pub fn register_callback(
            &mut self,
            delay: Duration,
            handler: impl Fn(&mut M) + 'static,
        ) -> ListenerId {
            let id = listener(&self.system, |_| (), move |system, ()| handler(system));
            host::send(
                Op::RegisterCallback,
                Writer::new().u32(id).i32(millis(delay)),
            );
            ListenerId(id)
        }

        /// Cancels a tick listener or a callback that has not run yet.
        pub fn unregister(&mut self, listener: ListenerId) {
            host::send(Op::Unregister, Writer::new().u32(listener.0));
            remove_handler(listener.0);
        }
    };
}

fn millis(duration: Duration) -> i32 {
    i32::try_from(duration.as_millis()).unwrap_or(i32::MAX)
}

fn block_change(reader: &mut Reader<'_>) -> BlockChange {
    BlockChange {
        player: Player::read(reader),
        position: BlockPos::read(reader),
    }
}

/// Server-side events, reached through `api.event()`.
pub struct ServerEvents<M> {
    pub(crate) system: Rc<Shared<M>>,
}

impl<M: 'static> ServerEvents<M> {
    timers!();

    subscriptions! {
        /// A player connected.
        player_join(Player) = "PlayerJoin", Player::read;
        /// A player finished loading and is in the world.
        player_now_playing(Player) = "PlayerNowPlaying", Player::read;
        /// A player left.
        player_leave(Player) = "PlayerLeave", Player::read;
        /// A player died.
        player_death(Player) = "PlayerDeath", Player::read;
        /// A player said something.
        player_chat(ChatLine) = "PlayerChat", |reader: &mut Reader<'_>| ChatLine {
            player: Player::read(reader),
            message: reader.read_string(),
        };
        /// A player broke a block.
        did_break_block(BlockChange) = "DidBreakBlock", block_change;
        /// A player placed a block.
        did_place_block(BlockChange) = "DidPlaceBlock", block_change;
        /// An entity appeared in the world.
        on_entity_spawn(Entity) = "EntitySpawn", Entity::read;
        /// An entity left the world.
        on_entity_despawn(Entity) = "EntityDespawn", Entity::read;
    }
}

/// Client-side events, reached through `api.event()`.
pub struct ClientEvents<M> {
    pub(crate) system: Rc<Shared<M>>,
}

impl<M: 'static> ClientEvents<M> {
    timers!();

    subscriptions! {
        /// The world finished loading and the local player is in it.
        level_finalize(()) = "LevelFinalize", |_: &mut Reader<'_>| ();
    }
}
