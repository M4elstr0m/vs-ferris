// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! Chat commands, written as functions.
//!
//! # Usage
//!
//! The parameters of a [`#[command]`](macro@crate::command) function are what the player types, chosen
//! by their type. A `ServerPlayer` is whoever typed it, and an `Option` may be left out.
//!
//! | Parameter | The player types |
//! |---|---|
//! | `i32`, `i64`, `f32`, `f64` | a number |
//! | `bool` | `on` or `off` |
//! | `String` | one word; a parameter named `rest` takes the rest of the line |
//! | `Option<T>` | `T`, or nothing |
//! | `ServerPlayer` | nothing: it is the caller |
//! | `TextCommandCallingArgs` | nothing: it is the whole call |
//!
//! What the function returns is the answer: a `String`, nothing, a `Result` whose error is shown as
//! one, or a `TextCommandResult` built by hand.
//!
//! # Examples
//!
//! ```rust,no_run,standalone_crate
//! use vsferris::prelude::*;
//!
//! #[vsferris::command("heal", "Heals you", privilege = "controlserver")]
//! fn heal(player: ServerPlayer, amount: Option<i32>) -> Result<String, String> {
//!     let entity = player.entity().ok_or("you have no body")?;
//!     let health = entity
//!         .behavior_as::<EntityBehaviorHealth>()
//!         .ok_or("you cannot be healed")?;
//!     let amount = amount.unwrap_or(5);
//!     health.set_health((health.health() + amount as f32).min(health.max_health()));
//!     Ok(format!("healed {amount}"))
//! }
//! ```

use crate::api::common::{ChatCommandApi, IChatCommand};
use crate::api::common::{TextCommandCallingArgs, TextCommandResult};
use crate::api::config::Lang;
use crate::api::server::ServerPlayer;
use crate::rt::{Object, OptionSlot, value_of};

/// What a command answers with.
pub trait Reply {
    /// The answer as the game takes it.
    fn reply(self) -> TextCommandResult;
}

impl Reply for TextCommandResult {
    fn reply(self) -> TextCommandResult {
        self
    }
}

impl Reply for () {
    fn reply(self) -> TextCommandResult {
        TextCommandResult::success()
    }
}

impl Reply for String {
    fn reply(self) -> TextCommandResult {
        TextCommandResult::success_with(&self, crate::null)
    }
}

impl Reply for &str {
    fn reply(self) -> TextCommandResult {
        TextCommandResult::success_with(self, crate::null)
    }
}

impl<T: Reply, E: std::fmt::Display> Reply for Result<T, E> {
    fn reply(self) -> TextCommandResult {
        match self {
            Ok(answer) => answer.reply(),
            Err(error) => TextCommandResult::error(&error.to_string()),
        }
    }
}

#[doc(hidden)]
pub fn create(commands: &ChatCommandApi, name: &str) -> IChatCommand {
    assert!(
        commands.get(name).is_none(),
        "a command named /{name} already exists, so this one needs another name"
    );
    commands.create_with_name(name)
}

#[doc(hidden)]
pub fn caller(call: &TextCommandCallingArgs) -> ServerPlayer {
    call.caller()
        .and_then(|caller| caller.player())
        .and_then(|player| player.cast())
        .expect("the command requires a player")
}

#[doc(hidden)]
pub fn required<T: OptionSlot>(call: &TextCommandCallingArgs, index: i32) -> T {
    value_of(call.get_at(index)).expect("the parser gives a value")
}

#[doc(hidden)]
pub fn optional<T: OptionSlot>(call: &TextCommandCallingArgs, index: i32) -> Option<T> {
    if call.parsers().get(index as usize)?.is_missing() {
        return None;
    }
    value_of(call.get_at(index))
}

// A description that is a language key, such as `mymod:command-hello`, is translated.
#[doc(hidden)]
pub fn described(text: &str) -> String {
    if text.contains(':') && !text.contains(char::is_whitespace) {
        Lang::get(text, &[])
    } else {
        text.to_owned()
    }
}

#[doc(hidden)]
pub fn argument<T: Clone + Into<Object>>(value: &T) -> Object {
    value.clone().into()
}
