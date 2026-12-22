// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! Carrying on after a call into the game fails.

use std::fmt;

use crate::rt::{rt_import, string};

/// What went wrong in the game, as C# described it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameError(pub String);

impl fmt::Display for GameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for GameError {}

/// Runs `calls`, catching what goes wrong in them: a C# exception, or a panic.
///
/// Without this, a call that throws is logged and answers with a default, and a panic ends the
/// whole callback. Use it around what may fail, such as calls into other mods by reflection.
/// What was being changed when a panic cut in stays half changed: a `RefCell` borrowed inside
/// `calls` is still borrowed afterwards.
///
/// ```ignore
/// if let Err(error) = vsferris::try_call(|| other_mod.call_dynamic("Register", &[race])) {
///     warn!("the other mod refused: {error}");
/// }
/// ```
pub fn try_call<T>(calls: impl FnOnce() -> T) -> Result<T, GameError> {
    let host = rt_import!("try", fn(run: u32) -> i64);
    let mut calls = Some(calls);
    let mut result = None;
    let mut run = || result = calls.take().map(|calls| calls());
    let mut erased: &mut dyn FnMut() = &mut run;
    // SAFETY: the host calls `vsf_run` with this pointer only while this frame is alive.
    let error = unsafe { host((&raw mut erased) as usize as u32) };
    // A null string means that nothing went wrong.
    let failed = error as u32 != u32::MAX;
    if failed {
        return Err(GameError(string(error)));
    }
    result.ok_or_else(|| GameError("the calls did not run".to_owned()))
}

#[unsafe(no_mangle)]
extern "C" fn vsf_run(run: *mut &mut dyn FnMut()) {
    // SAFETY: the host passes back what `try_call` gave it.
    unsafe { (*run)() }
}
