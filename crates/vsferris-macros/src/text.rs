// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! Looks a mod's own text keys up in its English language file while the mod compiles.

use std::path::Path;

use proc_macro2::Span;
use serde_json::Value;
use syn::LitStr;

use crate::data::mod_id;
use crate::relaxed;

/// A key of a language file, with its domain.
pub struct Text {
    pub key: String,
    /// The files the answer came from, which cargo must watch.
    pub files: Vec<String>,
}

// rust-analyzer keeps an expansion until the Rust code of the call changes, so a key added to the
// language file would stay an error in the editor. The compiler, run on each save, checks it.
pub(crate) fn in_editor() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|path| Some(path.file_name()?.to_str()?.starts_with("rust-analyzer")))
        .unwrap_or(false)
}

/// Fails when a key of the mod's own is not in `assets/<modid>/lang/en.json`, or its text expects
/// more arguments than `given`. Keys of other domains are left to the game.
pub fn lookup(key: &str, given: usize, span: Span) -> syn::Result<Text> {
    let (id, manifest) = mod_id()?;
    let fail = |why: String| Err(syn::Error::new(span, why));
    let (domain, name) = key.split_once(':').unwrap_or((&id, key));
    let full = format!("{domain}:{name}");
    let mut files = vec![manifest];
    // The API's own examples stand in no mod, and other domains are not the mod's to check.
    if id == "vsferris" || domain != id || in_editor() {
        return Ok(Text { key: full, files });
    }

    let shown = format!("assets/{id}/lang/en.json");
    let folder = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
    let path = Path::new(&folder).join(&shown);
    let Ok(contents) = std::fs::read_to_string(&path) else {
        return fail(format!("there is no {shown} to hold the text `{name}`"));
    };
    files.push(path.display().to_string());
    let Ok(Value::Object(texts)) = relaxed::parse(&contents) else {
        return fail(format!("{shown} is not a JSON object"));
    };
    let found = texts.iter().find(|(written, _)| {
        let written = written.strip_prefix(&format!("{id}:")).unwrap_or(written);
        match written.strip_suffix('*') {
            Some(start) => name.starts_with(start),
            None => written == name,
        }
    });
    let Some((_, text)) = found else {
        return fail(format!("{shown} has no text `{name}`"));
    };
    let wanted = text.as_str().map_or(0, arguments_of);
    if wanted > given {
        return fail(format!(
            "the text `{name}` takes {wanted} argument(s), and {given} are given"
        ));
    }
    Ok(Text { key: full, files })
}

/// The key the game shows `what` from, with its domain and the files to watch. It is always a key
/// of the language files, never the text itself.
pub fn label(written: &LitStr, what: &str, like: &str) -> syn::Result<(LitStr, Vec<String>)> {
    let value = written.value();
    let explain = |why: &str| {
        syn::Error::new(
            written.span(),
            format!("{why}{what} is a key of assets/<modid>/lang/en.json, such as \"{like}\""),
        )
    };
    if value.is_empty() || value.contains(char::is_whitespace) {
        return Err(explain("this is the text itself: "));
    }
    let text = lookup(&value, 0, written.span())
        .map_err(|error| syn::Error::new(error.span(), format!("{error}: {}", explain(""))))?;
    Ok((LitStr::new(&text.key, written.span()), text.files))
}

// `{1}`, `{0:0.0}` and the plural `{p0:egg|eggs}` name arguments, counted from zero.
fn arguments_of(text: &str) -> usize {
    text.split('{')
        .skip(1)
        .filter_map(|rest| {
            let rest = rest.strip_prefix('p').unwrap_or(rest);
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            let closed = rest[digits.len()..].starts_with(['}', ':']);
            digits.parse::<usize>().ok().filter(|_| closed)
        })
        .map(|index| index + 1)
        .max()
        .unwrap_or(0)
}
