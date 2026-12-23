// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! Dialogs described by what they show: see [`Screen`].
//!
//! # Usage
//!
//! A screen is a type with a `view` method returning a [`Panel`](crate::ui::Panel).
//! [`#[vsferris::screen]`](macro@crate::screen) on its `impl` gives the type `open`, `close`,
//! `toggle`, `is_open`, `update` (which draws it again) and `refresh`. With `key = J` the game binds a
//! hot key. Screens only exist on the client.
//!
//! For anything finer than text and buttons, derive from `GuiDialog`.
//!
//! # Examples
//!
//! ```rust,no_run,standalone_crate
//! use std::cell::Cell;
//! use vsferris::prelude::*;
//!
//! #[derive(Default)]
//! struct Tracker {
//!     squashed: Cell<u32>,
//! }
//!
//! #[vsferris::screen(key = J, name = "tracker-key-name")]
//! impl Tracker {
//!     fn view(&self) -> Panel {
//!         Panel::new()
//!             .title("Bug tracker")
//!             .text(format!("{} squashed", self.squashed.get()))
//!             .button("Close", Self::close)
//!     }
//! }
//!
//! fn a_bug_was_squashed() {
//!     Tracker::update(|screen| screen.squashed.set(screen.squashed.get() + 1));
//! }
//! ```

use std::any::TypeId;
use std::cell::RefCell;
use std::collections::HashMap;

use crate::api::client::{GlKeys, GuiDialog};
use crate::client_api;
use crate::commands::described;
use crate::rt::RustClass;
use crate::ui::Panel;

/// A dialog of the client's; `#[vsferris::screen]` implements it for your type.
///
/// What the screen knows lives in the type's `Cell` and `RefCell` fields, and [`view`] turns it
/// into a [`Panel`]. Change the fields through [`update`], which also redraws.
///
///
/// [`view`]: Screen::view
/// [`update`]: Screen::update
pub trait Screen: RustClass + Default + Sized {
    #[doc(hidden)]
    const SCREEN_ID: &'static str;

    /// What the screen shows now.
    fn view(&self) -> Panel;

    /// Called each time the screen opens.
    fn opened(&self) {}

    /// Called each time the screen closes.
    fn closed(&self) {}

    /// Opens the screen. This and the methods below do nothing on the server.
    fn open() {
        if let Some(dialog) = dialog::<Self>() {
            dialog.try_open();
        }
    }

    /// Closes the screen.
    fn close() {
        if let Some(dialog) = dialog::<Self>() {
            dialog.try_close();
        }
    }

    /// Closes the screen if it is open, and opens it if not.
    fn toggle() {
        if let Some(dialog) = dialog::<Self>()
            && !dialog.try_close()
        {
            dialog.try_open();
        }
    }

    /// Whether the screen is on the player's display.
    fn is_open() -> bool {
        dialog::<Self>().is_some_and(|dialog| dialog.is_opened())
    }

    /// Changes what the screen holds, then redraws it if it is open.
    fn update(change: impl FnOnce(&Self)) {
        if let Some(dialog) = dialog::<Self>()
            && let Some(screen) = dialog.rust_state::<Self>()
        {
            change(&screen);
            if dialog.is_opened() {
                draw::<Self>(&screen, &dialog);
            }
        }
    }

    /// Redraws the screen, for a view that reads something kept elsewhere.
    fn refresh() {
        Self::update(|_| {});
    }
}

thread_local! {
    static DIALOGS: RefCell<HashMap<TypeId, GuiDialog>> = RefCell::default();
}

fn dialog<S: Screen>() -> Option<GuiDialog> {
    DIALOGS.with_borrow(|dialogs| dialogs.get(&TypeId::of::<S>()).cloned())
}

#[doc(hidden)]
pub fn draw<S: Screen>(screen: &S, dialog: &GuiDialog) {
    let Some(api) = client_api() else { return };
    if let Some(composer) = screen.view().compose(&api, S::SCREEN_ID) {
        dialog.set_single_composer(&composer);
    }
}

#[doc(hidden)]
pub fn install<S: Screen>(dialog: GuiDialog, key: Option<(GlKeys, &str)>) {
    DIALOGS.with_borrow_mut(|dialogs| dialogs.insert(TypeId::of::<S>(), dialog));
    if let Some((key, name)) = key
        && let Some(api) = client_api()
    {
        api.input()
            .register_hot_key(S::SCREEN_ID, &described(name), key);
        api.input().set_hot_key_handler(S::SCREEN_ID, |_| {
            S::toggle();
            true
        });
    }
}
