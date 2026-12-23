// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! What a mod offers other mods, C# ones included: functions they call with
//! [`#[export]`](macro@crate::export), and events they subscribe to with
//! [`#[event]`](macro@crate::event). An export is a call into your mod; an event is your mod
//! telling whoever listens.
//!
//! ```rust,ignore
//! /// Gives a player one of the models.
//! #[vsferris::export]
//! fn set_model(player_uid: &str, model: &str) -> Result<(), String> {
//!     // ..
//! }
//! ```
//!
//! A C# mod references your DLL (it is in the zip `vsferris build` writes), lists your mod under
//! `dependencies` in its `modinfo.json`, and calls it like any other method. For a mod whose id is
//! `crabmodels`:
//!
//! ```text
//! VsFerris.crabmodels.CrabmodelsApi.SetModel(player.PlayerUID, "crab");
//! ```
//!
//! The class is named after the mod id, the method and its parameters after the function, in C#'s
//! spelling, and the doc comment goes with it.
//!
//! # Events
//!
//! ```rust,ignore
//! /// A crab arrived.
//! #[vsferris::event]
//! struct CrabAdded {
//!     name: String,
//!     total: i32,
//! }
//!
//! CrabAdded { name, total }.fire();
//! ```
//!
//! ```text
//! VsFerris.crabmodels.CrabmodelsApi.CrabAdded += (name, total) => { /* .. */ };
//! ```
//!
//! `fire` runs every subscriber before it returns. One that throws is logged and the others still
//! run. A subscriber may call back into your mod, so let go of any `RefCell` borrow before firing.
//! Subscribers only listen: they cannot change or cancel anything. A mod's own code needs no event
//! to hear of something; call a function.
//!
//! # Rust mods
//!
//! Another Rust mod puts your zip in its `libs` folder and uses the class like any other mod's:
//! it calls the functions and subscribes to the events. It binds the C# signatures, which lack
//! Rust's `Option`: text that may be null arrives empty, and a position that may be null fails.
//!
//! # Types
//!
//! | Rust | C# |
//! |---|---|
//! | `bool`, `i32`, `i64`, `f32`, `f64` and the other numbers | `bool`, `int`, `long`, `float`, `double` |
//! | `&str` or `String` | `string` |
//! | a game object, such as `Entity` or `&ItemStack` | the game's type |
//! | a game enum | the enum |
//! | [`BlockPos`], [`Vec3d`], [`Vec3f`], [`Vec3i`] | the same |
//! | `&[i32]` or `Vec<String>`, of numbers or text | `int[]`, `string[]` |
//! | `Option<T>` | `T?` for numbers and enums, else `T` that may be null |
//! | `Result<T, E>` as the answer | `T`, and an `InvalidOperationException` holding the error |
//!
//! A `null` where the function has no `Option`, or a panic, reaches the caller as an
//! `InvalidOperationException`.
//!
//! The fields of an event take the same types, `Result` aside.
//!
//! Call from `StartServerSide`, `StartClientSide` or later: before that the game's API is not
//! there for the function to use. Keep what the functions share in a `thread_local!`: a mod runs
//! on one thread at a time.

use std::fmt::Display;

use crate::math::{BlockPos, Vec3d, Vec3f, Vec3i};
use crate::rt::{ObjectType, Slot};

/// A type an exported function can take.
#[diagnostic::on_unimplemented(
    message = "an exported function cannot take or answer a `{Self}`",
    note = "it takes numbers, `bool`, text, game objects, game enums, positions, `Option`s of them \
            and `Vec`s of numbers or text: see `vsferris::exports`"
)]
pub trait Argument: Slot {
    /// The pieces of the type code, which the build joins.
    #[doc(hidden)]
    const CODE: [&'static str; 4];
}

/// What an exported function can answer: nothing, an [`Argument`], or a `Result` of either.
#[diagnostic::on_unimplemented(
    message = "an exported function cannot answer a `{Self}`",
    note = "see `vsferris::exports`"
)]
pub trait Returned {
    #[doc(hidden)]
    const CODE: [&'static str; 5];
    /// # Safety
    /// `slots` must have room for the answer.
    #[doc(hidden)]
    unsafe fn give(self, slots: *mut u64);
}

macro_rules! scalars {
    ($($type:ty => $code:literal),+) => {
        $(
            impl Argument for $type {
                const CODE: [&'static str; 4] = ["", "", $code, ""];
            }
            impl Argument for Option<$type> {
                const CODE: [&'static str; 4] = ["?", "", $code, ""];
            }
            impl Argument for Vec<$type> {
                const CODE: [&'static str; 4] = ["a", "", $code, ""];
            }
        )+
    };
}

scalars!(
    bool => "z", i8 => "b", u8 => "B", i16 => "h", u16 => "H", i32 => "i", u32 => "I",
    i64 => "l", u64 => "L", f32 => "f", f64 => "d"
);

// Those C# holds by reference: the same layout when absent, and `~` for the build to mark the type
// as one that may be null.
macro_rules! references {
    ($($type:ty),+) => {
        $(
            impl Argument for $type {
                const CODE: [&'static str; 4] = ["", "", <$type as Slot>::CODE, ""];
            }
            impl Argument for Option<$type> {
                const CODE: [&'static str; 4] = ["~", "", <$type as Slot>::CODE, ""];
            }
        )+
    };
}

references!(String, Vec3d, Vec3f, Vec3i, BlockPos);

impl Argument for Vec<String> {
    const CODE: [&'static str; 4] = ["", "", <Vec<String> as Slot>::CODE, ""];
}

impl<T: ObjectType> Argument for T {
    const CODE: [&'static str; 4] = {
        assert!(
            !T::GENERIC,
            "an exported function cannot take or answer a generic C# type"
        );
        ["", "o{", T::CS_NAME, "}"]
    };
}

impl<T: ObjectType> Argument for Option<T> {
    const CODE: [&'static str; 4] = {
        let code = <T as Argument>::CODE;
        ["~", code[1], code[2], code[3]]
    };
}

impl<T: Argument> Returned for T {
    const CODE: [&'static str; 5] = {
        let code = <T as Argument>::CODE;
        ["", code[0], code[1], code[2], code[3]]
    };
    unsafe fn give(self, slots: *mut u64) {
        unsafe { self.store(slots) }
    }
}

impl Returned for () {
    const CODE: [&'static str; 5] = ["", "", "", "v", ""];
    unsafe fn give(self, _slots: *mut u64) {}
}

// A first slot says whether the second holds the answer or the error.
unsafe fn refuse(error: impl Display, slots: *mut u64) {
    unsafe {
        *slots = 1;
        error.to_string().store(slots.add(1));
    }
}

impl<T: Argument, E: Display> Returned for Result<T, E> {
    const CODE: [&'static str; 5] = {
        let code = <T as Argument>::CODE;
        ["!", code[0], code[1], code[2], code[3]]
    };
    unsafe fn give(self, slots: *mut u64) {
        match self {
            Ok(value) => unsafe {
                *slots = 0;
                value.store(slots.add(1));
            },
            Err(error) => unsafe { refuse(error, slots) },
        }
    }
}

impl<E: Display> Returned for Result<(), E> {
    const CODE: [&'static str; 5] = ["!", "", "", "v", ""];
    unsafe fn give(self, slots: *mut u64) {
        match self {
            Ok(()) => unsafe { *slots = 0 },
            Err(error) => unsafe { refuse(error, slots) },
        }
    }
}

#[doc(hidden)]
pub const fn length(parts: &[&str]) -> usize {
    let (mut total, mut part) = (0, 0);
    while part < parts.len() {
        total += parts[part].len();
        part += 1;
    }
    total
}

#[doc(hidden)]
pub const fn joined<const N: usize>(parts: &[&str]) -> [u8; N] {
    let mut out = [0; N];
    let (mut at, mut part) = (0, 0);
    while part < parts.len() {
        let bytes = parts[part].as_bytes();
        let mut byte = 0;
        while byte < bytes.len() {
            out[at] = bytes[byte];
            at += 1;
            byte += 1;
        }
        part += 1;
    }
    out
}
