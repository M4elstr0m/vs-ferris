// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! End to end tests: what `#[vsferris::test]` functions run with, under `vsferris test`.
//!
//! A test is a function of nothing, of the [server API](ServerApi) or of a [`Test`], and may
//! be `async`. While it waits, the server goes on ticking, so that timers fire, block entities
//! update and creatures think. It can bring in players of its own with [`Test::join`]: each one
//! connects to the server and speaks the game's protocol, as a person's game does.
//!
//! ```rust,no_run,standalone_crate
//! # use vsferris::prelude::*;
//! #[vsferris::test]
//! async fn a_player_is_greeted(test: Test) {
//!     let ferris = test.join("Ferris").await;
//!     ferris.say("/greet").await;
//!     ferris.hears("Hello, Ferris").await;
//! }
//! ```
//!
//! What only a player's own game does is not here: screens, the HUD, hot keys, rendering, and
//! the client side of the mod.

use std::cell::{Cell, RefCell};
use std::fmt::Debug;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use crate::api::common::entities::Entity;
use crate::api::common::{EntityPlayer, GameMode, ItemStack};
use crate::api::server::{ServerApi, ServerPlayer};
use crate::math::{BlockPos, Vec3d};
use crate::messages::Message;
use crate::network::Channel;
use crate::rt::{object, rt_import, server_api, str_parts, string};

const UP: i32 = 4;
const JOINING: i32 = 0;
const LOST: i32 = 2;

/// The test being run. Cheap to copy.
#[derive(Clone, Copy)]
pub struct Test(());

impl Test {
    /// The server the test runs on.
    pub fn api(self) -> ServerApi {
        server_api().expect("tests run on the server")
    }

    /// A spot above ground near spawn for blocks and creatures of this test's own: no other test
    /// of the run gets it, up to 49 tests. Creatures and dropped items are removed when a test
    /// ends; blocks stay.
    pub fn origin(self) -> BlockPos {
        let host = rt_import!("test_origin", fn(axis: i32) -> i32);
        let [x, y, z] = [0, 1, 2].map(|axis| unsafe { host(axis) });
        BlockPos::new(x, y, z)
    }

    /// Lets the server run for this long.
    pub async fn wait(self, duration: Duration) {
        let end = self.now() + duration.as_millis() as i64;
        waiting_for(format!("{duration:?} to pass"));
        while self.now() < end {
            next_tick().await;
        }
    }

    /// Lets the server run for this many ticks.
    pub async fn ticks(self, count: u32) {
        waiting_for(format!("{count} ticks"));
        for _ in 0..count {
            next_tick().await;
        }
    }

    /// Waits until `condition` holds, looking once a tick.
    pub async fn until(self, mut condition: impl FnMut() -> bool) {
        waiting_for("a condition to hold".to_owned());
        while !condition() {
            next_tick().await;
        }
    }

    /// Brings a player into the game, in survival mode, standing at [`Test::origin`].
    ///
    /// A name is 1 to 16 letters, digits, `-` or `_`. Joining again under the same name in one
    /// test is the same player coming back; other tests get a player who has never been.
    pub async fn join(self, name: &str) -> TestPlayer {
        let host = rt_import!("bot_join", fn(name: u32, length: u32) -> i32);
        assert!(
            (1..=16).contains(&name.len())
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'),
            "`{name}` is not a player name: use 1 to 16 letters, digits, `-` or `_`"
        );
        let text = str_parts(name);
        let player = TestPlayer {
            id: unsafe { host(text.0, text.1) },
            name: name.to_owned(),
            heard: Cell::new(0),
        };
        waiting_for(format!("{name} to join"));
        while player.state() == JOINING {
            next_tick().await;
        }
        if player.state() == LOST {
            panic!("{name} could not join: {}", player.why_lost());
        }
        if let Some(data) = player.server().world_data() {
            data.set_current_game_mode(GameMode::Survival);
        }
        player.move_to(self.origin().center()).await;
        player
    }

    fn now(self) -> i64 {
        self.api().world().elapsed_milliseconds()
    }
}

/// A player of a test. What it does goes through the network to the server, and each action
/// returns once the server has handled it.
pub struct TestPlayer {
    id: i32,
    name: String,
    heard: Cell<i32>,
}

impl TestPlayer {
    /// The name the player joined with.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The player as the server has it, to look at or to change.
    pub fn server(&self) -> ServerPlayer {
        let host = rt_import!("bot_player", fn(bot: i32) -> u32);
        object(unsafe { host(self.id) })
            .unwrap_or_else(|| panic!("{} is no longer on the server", self.name))
    }

    /// The player's body in the world.
    pub fn entity(&self) -> EntityPlayer {
        self.server()
            .entity()
            .unwrap_or_else(|| panic!("{} has no body", self.name))
    }

    /// Where the player stands.
    pub fn position(&self) -> Vec3d {
        self.entity().pos().xyz()
    }

    /// Puts the player somewhere else and waits until it is there.
    pub async fn move_to(&self, position: Vec3d) {
        self.entity()
            .teleport_to_double(position.x, position.y, position.z);
        waiting_for(format!("{} to arrive", self.name));
        while self.position().distance_to(position) > 1.5 {
            next_tick().await;
        }
    }

    /// Says something in chat. A message starting with `/` is a command, run with this player's
    /// privileges.
    pub async fn say(&self, message: &str) {
        let host = rt_import!("bot_chat", fn(bot: i32, text: u32, length: u32));
        let text = str_parts(message);
        unsafe { host(self.id, text.0, text.1) }
        self.handled().await;
    }

    /// Waits for a chat line containing `text` and returns it. Each line is looked at once, so
    /// that asking again waits for the next one.
    pub async fn hears(&self, text: &str) -> String {
        waiting_for(format!("{} to hear `{text}`", self.name));
        loop {
            while let Some(line) = self.line(self.heard.get()) {
                self.heard.set(self.heard.get() + 1);
                if line.contains(text) {
                    return line;
                }
            }
            next_tick().await;
        }
    }

    /// Every chat line the player has received so far.
    pub fn heard(&self) -> Vec<String> {
        (0..).map_while(|index| self.line(index)).collect()
    }

    /// Puts a stack into the player's selected hot bar slot.
    pub fn hold(&self, stack: &ItemStack) {
        let slot = self
            .server()
            .inventory_manager()
            .active_hotbar_slot()
            .expect("a player has a hot bar");
        slot.set_itemstack(stack);
        slot.mark_dirty();
    }

    /// Selects a hot bar slot, from 0.
    pub async fn select_slot(&self, slot: i32) {
        let host = rt_import!("bot_select", fn(bot: i32, slot: i32));
        unsafe { host(self.id, slot) }
        self.handled().await;
    }

    /// Right-clicks a block, as to open or use it.
    pub async fn use_block(&self, at: BlockPos) {
        let host = rt_import!(
            "bot_use_block",
            fn(bot: i32, stop: i32, x: i32, y: i32, z: i32, face: i32)
        );
        unsafe { host(self.id, 0, at.x, at.y, at.z, UP) }
        self.handled().await;
        unsafe { host(self.id, 1, at.x, at.y, at.z, UP) }
        self.handled().await;
    }

    /// Right-clicks with what is held, at nothing.
    pub async fn use_item(&self) {
        self.click(None, Duration::ZERO).await;
    }

    /// Right-clicks a block with what is held.
    pub async fn use_item_on(&self, at: BlockPos) {
        self.click(Some(at), Duration::ZERO).await;
    }

    /// Keeps the right button down with what is held, as to eat or to draw a bow.
    pub async fn use_item_for(&self, duration: Duration) {
        self.click(None, duration).await;
    }

    async fn click(&self, at: Option<BlockPos>, held: Duration) {
        let host = rt_import!(
            "bot_use_item",
            fn(bot: i32, stop: i32, attack: i32, targeted: i32, x: i32, y: i32, z: i32, face: i32)
        );
        let targeted = i32::from(at.is_some());
        let at = at.unwrap_or(BlockPos::new(0, 0, 0));
        unsafe { host(self.id, 0, 0, targeted, at.x, at.y, at.z, UP) }
        self.handled().await;
        Test(()).wait(held).await;
        unsafe { host(self.id, 1, 0, targeted, at.x, at.y, at.z, UP) }
        self.handled().await;
    }

    /// Breaks a block. The time mining takes is spent in a player's own game, so none passes.
    pub async fn break_block(&self, at: BlockPos) {
        self.change_block(false, at).await;
    }

    /// Places the held block at `at`.
    pub async fn place_block(&self, at: BlockPos) {
        self.change_block(true, at).await;
    }

    async fn change_block(&self, place: bool, at: BlockPos) {
        let host = rt_import!(
            "bot_break_or_place",
            fn(bot: i32, place: i32, x: i32, y: i32, z: i32, face: i32)
        );
        unsafe { host(self.id, i32::from(place), at.x, at.y, at.z, UP) }
        self.handled().await;
    }

    /// Left-clicks a creature within reach, with what is held.
    pub async fn attack(&self, entity: &Entity) {
        self.touch(entity, true).await;
    }

    /// Right-clicks a creature within reach.
    pub async fn interact(&self, entity: &Entity) {
        self.touch(entity, false).await;
    }

    async fn touch(&self, entity: &Entity, attack: bool) {
        let host = rt_import!("bot_touch", fn(bot: i32, entity: i64, attack: i32));
        unsafe { host(self.id, entity.entity_id(), i32::from(attack)) }
        self.handled().await;
    }

    /// Sends a message, as the mod's client side would.
    pub async fn send<M: Message>(&self, message: &M) {
        self.send_on(M::channel(), message).await;
    }

    /// Waits for the next message of this type the server sends this player.
    pub async fn receive<M: Message>(&self) -> M {
        self.receive_on(M::channel()).await
    }

    /// Sends a message on a channel declared by hand, as the mod's client side would.
    pub async fn send_on<T>(&self, channel: Channel<T>, message: &T)
    where
        T: serde::Serialize + serde::de::DeserializeOwned + 'static,
    {
        let host = rt_import!(
            "bot_send",
            fn(bot: i32, channel: u32, length: u32, json: u32, json_length: u32)
        );
        let json = serde_json::to_string(message).expect("the message can be serialised");
        let name = str_parts(channel.name());
        let text = str_parts(&json);
        unsafe { host(self.id, name.0, name.1, text.0, text.1) }
        self.handled().await;
    }

    /// Waits for the next message the server sends this player on a channel.
    pub async fn receive_on<T>(&self, channel: Channel<T>) -> T
    where
        T: serde::Serialize + serde::de::DeserializeOwned + 'static,
    {
        let host = rt_import!(
            "bot_receive",
            fn(bot: i32, channel: u32, length: u32, found: u32) -> i64
        );
        let name = str_parts(channel.name());
        waiting_for(format!("{} to receive on {}", self.name, channel.name()));
        loop {
            let mut found = 0u32;
            let json =
                string(unsafe { host(self.id, name.0, name.1, (&raw mut found) as usize as u32) });
            if found != 0 {
                return serde_json::from_str(&json)
                    .unwrap_or_else(|error| panic!("bad message on {}: {error}", channel.name()));
            }
            next_tick().await;
        }
    }

    /// Asks to come back after dying, and waits until alive.
    pub async fn respawn(&self) {
        let host = rt_import!("bot_respawn", fn(bot: i32));
        unsafe { host(self.id) }
        self.handled().await;
        waiting_for(format!("{} to come back", self.name));
        while !self.entity().alive() {
            next_tick().await;
        }
    }

    /// Leaves the game, and waits until the server has let the player go.
    pub async fn leave(self) {
        let host = rt_import!("bot_leave", fn(bot: i32));
        unsafe { host(self.id) }
        Test(()).ticks(5).await;
    }

    fn state(&self) -> i32 {
        let host = rt_import!("bot_state", fn(bot: i32) -> i32);
        unsafe { host(self.id) }
    }

    fn why_lost(&self) -> String {
        let host = rt_import!("bot_lost", fn(bot: i32) -> i64);
        string(unsafe { host(self.id) })
    }

    fn line(&self, index: i32) -> Option<String> {
        let host = rt_import!("bot_heard", fn(bot: i32, index: i32, found: u32) -> i64);
        let mut found = 0u32;
        let line = string(unsafe { host(self.id, index, (&raw mut found) as usize as u32) });
        (found != 0).then_some(line)
    }

    // The server handles a player's packets in order: a mark sent after an action comes back
    // once the action is done.
    async fn handled(&self) {
        let mark = rt_import!("bot_mark", fn(bot: i32) -> i64);
        let acknowledged = rt_import!("bot_acknowledged", fn(bot: i32) -> i64);
        let sent = unsafe { mark(self.id) };
        waiting_for(format!("the server to hear {}", self.name));
        while unsafe { acknowledged(self.id) } < sent {
            if self.state() == LOST {
                panic!("{} was disconnected: {}", self.name, self.why_lost());
            }
            next_tick().await;
        }
    }
}

// Pending once: the runner polls again on the next tick, so nothing needs waking.
struct NextTick(bool);

impl Future for NextTick {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<()> {
        if std::mem::replace(&mut self.0, true) {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    }
}

fn next_tick() -> NextTick {
    NextTick(false)
}

type Body = Pin<Box<dyn Future<Output = ()>>>;

thread_local! {
    static RUNNING: RefCell<Option<(Body, i64)>> = const { RefCell::new(None) };
    static WAITING_FOR: RefCell<String> = const { RefCell::new(String::new()) };
}

fn waiting_for(what: String) {
    WAITING_FOR.set(what);
}

/// Advances a test by one tick; 1 when it is done. Called by what `#[vsferris::test]` writes.
#[doc(hidden)]
pub fn step(limit_seconds: u32, start: fn(Test) -> Body) -> i32 {
    let test = Test(());
    // Taken out while it runs: a test that panics is left behind rather than resumed.
    let (mut body, end) = RUNNING.take().unwrap_or_else(|| {
        waiting_for(String::new());
        (start(test), test.now() + i64::from(limit_seconds) * 1000)
    });
    if body
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
        .is_ready()
    {
        return 1;
    }
    if test.now() > end {
        panic!(
            "the test took more than {limit_seconds} s, waiting for {}",
            WAITING_FOR.take()
        );
    }
    RUNNING.set(Some((body, end)));
    0
}

/// What a test function may take.
#[doc(hidden)]
pub trait TestArgument {
    fn provide(test: Test) -> Self;
}

impl TestArgument for Test {
    fn provide(test: Test) -> Self {
        test
    }
}

impl TestArgument for ServerApi {
    fn provide(test: Test) -> Self {
        test.api()
    }
}

/// What a test function may return.
#[doc(hidden)]
pub trait Outcome {
    fn check(self);
}

impl Outcome for () {
    fn check(self) {}
}

impl<E: Debug> Outcome for Result<(), E> {
    #[track_caller]
    fn check(self) {
        if let Err(error) = self {
            panic!("the test returned an error: {error:?}");
        }
    }
}
