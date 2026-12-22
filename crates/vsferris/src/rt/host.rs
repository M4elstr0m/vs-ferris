// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! Logging, panics and the game's two API objects.

use std::sync::Once;

use super::{ObjectType, rt_import, str_parts};
use crate::api::client::ICoreClientAPI;
use crate::api::server::ICoreServerAPI;

#[doc(hidden)]
#[track_caller]
pub fn outside_game() -> ! {
    panic!("this only works inside the game")
}

/// Severity of a log line.
#[derive(Clone, Copy, Debug)]
pub enum Level {
    Error,
    Warning,
    Notification,
    Debug,
}

/// Writes to the game's log under the mod's name. The `log` crate's macros do the same.
pub fn log(level: Level, message: &str) {
    let host = rt_import!("log", fn(level: i32, text: u32, length: u32));
    let text = str_parts(message);
    unsafe { host(level as i32, text.0, text.1) }
}

fn api<T: ObjectType>(side: i32) -> Option<T> {
    let host = rt_import!("api", fn(side: i32) -> u32);
    super::object(unsafe { host(side) })
}

/// The server API, once a mod system has started on the server.
pub fn server_api() -> Option<ICoreServerAPI> {
    api(0)
}

#[doc(hidden)]
pub fn run_test(test: fn(ICoreServerAPI)) {
    test(server_api().expect("tests run on the server"));
}

#[doc(hidden)]
pub fn run_plain_test(test: fn()) {
    test();
}

/// The client API, once a mod system has started on the client.
pub fn client_api() -> Option<ICoreClientAPI> {
    api(1)
}

struct Logger;

impl log::Log for Logger {
    fn enabled(&self, _: &log::Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &log::Record<'_>) {
        let level = match record.level() {
            log::Level::Error => Level::Error,
            log::Level::Warn => Level::Warning,
            log::Level::Info => Level::Notification,
            log::Level::Debug | log::Level::Trace => Level::Debug,
        };
        self::log(level, &record.args().to_string());
    }

    fn flush(&self) {}
}

/// Run once by the host before anything else.
#[unsafe(no_mangle)]
extern "C" fn vsf_init() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        // Relative paths mean what they do to C#.
        if let Some(directory) = std::env::var_os("PWD") {
            let _ = std::env::set_current_dir(directory);
        }
        std::panic::set_hook(Box::new(|panic| {
            log(Level::Error, &panic.to_string());
        }));
        if log::set_logger(&Logger).is_ok() {
            log::set_max_level(log::LevelFilter::Debug);
        }
    });
}
