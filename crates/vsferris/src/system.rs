use std::any::Any;
use std::cell::OnceCell;
use std::ops::{Deref, DerefMut};
use std::rc::Rc;

use serde::Serialize;
use serde::de::DeserializeOwned;
use vsferris_abi::{Op, Writer};

use crate::behavior::{self, BlockBehavior, CollectibleBehavior, EntityBehavior};
use crate::command::ChatCommand;
use crate::data;
use crate::events::{ClientEvents, ServerEvents};
use crate::host;
use crate::network::Network;
use crate::runtime::Shared;

/// Which half of the game the code is running in. Single player runs both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// The authoritative world simulation.
    Server,
    /// What one player sees and controls.
    Client,
}

/// The entry point of a mod, like `ModSystem` in C#.
///
/// Each side gets its own value, so server and client state never mix.
pub trait ModSystem: Default + 'static {
    /// Runs on both sides before assets load. Register behaviors and channels here.
    fn start(&mut self, api: &mut Api<Self>) {
        let _ = api;
    }

    /// Runs on both sides once JSON assets are available.
    fn assets_loaded(&mut self, api: &mut Api<Self>) {
        let _ = api;
    }

    /// Runs on the server. Register commands and events here.
    fn start_server_side(&mut self, api: &mut ServerApi<Self>) {
        let _ = api;
    }

    /// Runs on the client.
    fn start_client_side(&mut self, api: &mut ClientApi<Self>) {
        let _ = api;
    }

    /// The game is unloading the mod.
    fn dispose(&mut self) {}

    /// The server API, for use inside handlers. It plays the role of the `sapi` field a C# mod
    /// keeps around.
    ///
    /// # Panics
    ///
    /// On the client, or before [`ModSystem::start`].
    fn server_api() -> ServerApi<Self> {
        ServerApi(current(Side::Server))
    }

    /// The client API, for use inside handlers.
    ///
    /// # Panics
    ///
    /// On the server, or before [`ModSystem::start`].
    fn client_api() -> ClientApi<Self> {
        ClientApi(current(Side::Client))
    }
}

/// What both sides can do, like `ICoreAPI`.
pub struct Api<M> {
    system: Rc<Shared<M>>,
    side: Side,
}

impl<M: ModSystem> Api<M> {
    /// The side this API belongs to.
    pub fn side(&self) -> Side {
        self.side
    }

    /// Registers a behavior that items and blocks can list in their JSON by `name`.
    pub fn register_collectible_behavior(
        &mut self,
        name: &str,
        behavior: impl CollectibleBehavior,
    ) {
        let id = behavior::collectible_handler(behavior);
        host::send(
            Op::RegisterCollectibleBehavior,
            Writer::new().u32(id).str(name),
        );
    }

    /// Registers a behavior that blocks can list in their JSON by `name`.
    pub fn register_block_behavior(&mut self, name: &str, behavior: impl BlockBehavior) {
        let id = behavior::block_handler(behavior);
        host::send(Op::RegisterBlockBehavior, Writer::new().u32(id).str(name));
    }

    /// Registers a behavior that entities can list in their JSON by `name`.
    pub fn register_entity_behavior<B: EntityBehavior>(&mut self, name: &str) {
        let id = behavior::entity_handler::<B>();
        host::send(Op::RegisterEntityBehavior, Writer::new().u32(id).str(name));
    }

    /// Network channels.
    pub fn network(&mut self) -> Network<M> {
        Network {
            system: self.system.clone(),
        }
    }

    /// Reads a JSON file from the game's `ModConfig` folder.
    pub fn load_mod_config<T: DeserializeOwned>(&self, file_name: &str) -> Option<T> {
        data::load(Op::ConfigRead, file_name)
    }

    /// Writes a JSON file to the game's `ModConfig` folder.
    pub fn store_mod_config<T: Serialize>(&self, value: &T, file_name: &str) {
        data::store(Op::ConfigWrite, file_name, value);
    }
}

/// What the server can do, like `ICoreServerAPI`.
pub struct ServerApi<M>(Api<M>);

impl<M: ModSystem> ServerApi<M> {
    /// Server events and timers.
    pub fn event(&mut self) -> ServerEvents<M> {
        ServerEvents {
            system: self.0.system.clone(),
        }
    }

    /// Starts defining a `/name` chat command.
    pub fn chat_command(&mut self, name: &str) -> ChatCommand<M> {
        ChatCommand::new(self.0.system.clone(), name)
    }

    /// Reads a value saved with the world.
    pub fn get_data<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        data::load(Op::SaveDataGet, key)
    }

    /// Saves a value inside the world's save file.
    pub fn store_data<T: Serialize>(&self, key: &str, value: &T) {
        data::store(Op::SaveDataSet, key, value);
    }
}

/// What a client can do, like `ICoreClientAPI`.
pub struct ClientApi<M>(Api<M>);

impl<M: ModSystem> ClientApi<M> {
    /// Client events and timers.
    pub fn event(&mut self) -> ClientEvents<M> {
        ClientEvents {
            system: self.0.system.clone(),
        }
    }
}

macro_rules! extends_api {
    ($($api:ident),+) => {$(
        impl<M> Deref for $api<M> {
            type Target = Api<M>;
            fn deref(&self) -> &Api<M> {
                &self.0
            }
        }

        impl<M> DerefMut for $api<M> {
            fn deref_mut(&mut self) -> &mut Api<M> {
                &mut self.0
            }
        }
    )+};
}

extends_api!(ServerApi, ClientApi);

fn api<M>(system: &Rc<Shared<M>>, side: Side) -> Api<M> {
    Api {
        system: system.clone(),
        side,
    }
}

thread_local! {
    static LOADED: OnceCell<(Rc<dyn Any>, Side)> = const { OnceCell::new() };
}

fn current<M: ModSystem>(expected: Side) -> Api<M> {
    let (system, side) = LOADED
        .with(|loaded| loaded.get().cloned())
        .expect("the mod has not started");
    assert_eq!(side, expected, "this API belongs to the other side");
    let system = system
        .downcast::<Shared<M>>()
        .expect("asked for the API of another mod system");
    api(&system, side)
}

pub(crate) fn start<M: ModSystem>(system: &Rc<Shared<M>>, side: Side) {
    LOADED.with(|loaded| {
        let _ = loaded.set((system.clone(), side));
    });
    let mut api = api(system, side);
    system.with(|system| system.start(&mut api));
}

pub(crate) fn assets_loaded<M: ModSystem>(system: &Rc<Shared<M>>, side: Side) {
    let mut api = api(system, side);
    system.with(|system| system.assets_loaded(&mut api));
}

pub(crate) fn start_side<M: ModSystem>(system: &Rc<Shared<M>>, side: Side) {
    let api = api(system, side);
    match side {
        Side::Server => system.with(|system| system.start_server_side(&mut ServerApi(api))),
        Side::Client => system.with(|system| system.start_client_side(&mut ClientApi(api))),
    };
}
