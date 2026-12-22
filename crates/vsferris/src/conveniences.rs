// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! What C# gets from implicit conversions and operators.

use crate::api::common::{AssetLocation, TextCommandResult};
use crate::rt::null;

/// As in C#, a string without a domain is one of the game's own.
impl PartialEq<str> for AssetLocation {
    fn eq(&self, other: &str) -> bool {
        let code = self.to_string();
        match other.split_once(':') {
            Some(_) => code == other,
            None => code.strip_prefix("game:") == Some(other),
        }
    }
}

impl PartialEq<&str> for AssetLocation {
    fn eq(&self, other: &&str) -> bool {
        *self == **other
    }
}

/// A command handler's success, with what it says: `"done".into()`.
impl From<&str> for TextCommandResult {
    fn from(message: &str) -> Self {
        TextCommandResult::success_with(message, null)
    }
}

impl From<String> for TextCommandResult {
    fn from(message: String) -> Self {
        message.as_str().into()
    }
}
