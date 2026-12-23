// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! Work on other CPU cores, so that a slow computation does not stall the game.
//!
//! The game runs a mod on one thread. [`background`](crate::background) runs a plain function on
//! another, with its input copied over, and hands the result back on the game's thread. The function
//! cannot use the game: read what it needs first.
//!
//! # Examples
//!
//! ```rust,no_run
//! use vsferris::prelude::*;
//!
//! fn longest(words: Vec<String>) -> usize {
//!     words.iter().map(String::len).max().unwrap_or(0)
//! }
//!
//! fn count(api: Api) {
//!     let words = vec!["ferris".to_string(), "crab".to_string()];
//!     vsferris::background(&api, words, longest, |length| info!("longest: {length}"));
//! }
//! ```

use std::cell::RefCell;
use std::mem::ManuallyDrop;

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::api::common::Api;
use crate::rt::{Arg, Slot, closure, rt_import};

/// Runs `work` on another core, then `done` with its result on the game's main thread.
///
/// Use it for what would otherwise make the server stutter: long path searches, simulating many
/// creatures, generating noise. `work` runs apart from the game and from the rest of the mod: it is
/// a plain function that captures nothing, sees only its input, and any call into the game fails.
/// Gather what it needs first, and act on the world in `done`.
///
/// Several jobs run at once, on up to half of the machine's cores. A job that panics is logged and
/// its `done` never runs.
pub fn background<I, O>(
    api: impl Arg<Api>,
    input: I,
    work: fn(I) -> O,
    done: impl FnOnce(O) + 'static,
) where
    I: Serialize + DeserializeOwned,
    O: Serialize + DeserializeOwned,
{
    let host = rt_import!(
        "job",
        fn(api: u32, trampoline: u32, work: u32, input: u32, length: u32, done: u32)
    );
    let input = serde_json::to_vec(&input).expect("the input of a job can be serialised");
    let done = RefCell::new(Some(done));
    let done = closure(move |slots| {
        // SAFETY: the host passes the bytes `run` returned, allocated through `vsf_alloc`.
        let output = unsafe { <Vec<u8> as Slot>::load(slots) };
        let output = serde_json::from_slice(&output).expect("the result of a job can be read back");
        if let Some(done) = done.borrow_mut().take() {
            done(output);
        }
    });
    let api = api.arg();
    let trampoline: fn(usize, &[u8]) -> Vec<u8> = run::<I, O>;
    // SAFETY: the pointer and length describe `input`, which outlives the call.
    unsafe {
        host(
            api.raw(),
            trampoline as usize as u32,
            work as usize as u32,
            input.as_ptr() as usize as u32,
            input.len() as u32,
            done,
        );
    }
}

// Knows the types of one kind of job; the host only carries bytes.
fn run<I: DeserializeOwned, O: Serialize>(work: usize, input: &[u8]) -> Vec<u8> {
    // SAFETY: `background` passed a `fn(I) -> O` alongside this instantiation.
    let work: fn(I) -> O = unsafe { std::mem::transmute(work as *const ()) };
    let input = serde_json::from_slice(input).expect("the input of a job can be read back");
    serde_json::to_vec(&work(input)).expect("the result of a job can be serialised")
}

/// Runs one job, in an instance of the module that has nothing but its input.
#[unsafe(no_mangle)]
extern "C" fn vsf_job(trampoline: usize, work: usize, pointer: *mut u8, length: usize) -> u64 {
    // SAFETY: the host passes the trampoline `background` gave it, and an input it allocated
    // through `vsf_alloc`, which this takes back.
    let (trampoline, input) = unsafe {
        let trampoline: fn(usize, &[u8]) -> Vec<u8> = std::mem::transmute(trampoline as *const ());
        (trampoline, Vec::from_raw_parts(pointer, length, length))
    };
    let output = ManuallyDrop::new(trampoline(work, &input).into_boxed_slice());
    ((output.as_ptr() as usize as u64) << 32) | output.len() as u64
}
