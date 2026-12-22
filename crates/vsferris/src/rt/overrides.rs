// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! Tells a mod author, at compile time, that a method overrides nothing.

/// The methods of a class that Rust can override, and those of its parents.
pub struct Overrides {
    pub class: &'static str,
    pub names: &'static [&'static str],
    pub parent: Option<&'static Overrides>,
}

const LONGEST: usize = 80;
const ROOM: usize = 256;

impl Overrides {
    /// Fails the build unless `wanted` can be overridden, naming the nearest method that can.
    pub const fn check(&self, wanted: &str) {
        let wanted = wanted.as_bytes();
        let mut nearest: &str = "";
        let mut best = wanted.len() / 3 + 2;
        let mut class = Some(self);
        while let Some(current) = class {
            let mut index = 0;
            while index < current.names.len() {
                let name = current.names[index];
                if same(wanted, name.as_bytes()) {
                    return;
                }
                let distance = distance(wanted, name.as_bytes());
                if distance < best {
                    best = distance;
                    nearest = name;
                }
                index += 1;
            }
            class = current.parent;
        }

        let mut message = Message {
            bytes: [0; ROOM],
            length: 0,
        };
        message.push(b"`");
        message.push(self.class.as_bytes());
        message.push(b"` has no overridable method named `");
        message.push(wanted);
        message.push(b"`");
        if !nearest.is_empty() {
            message.push(b"; did you mean `");
            message.push(nearest.as_bytes());
            message.push(b"`?");
        } else {
            message.push(b".");
        }
        message.push(b" Helper methods belong in a separate `impl` block.");
        let (text, _) = message.bytes.split_at(message.length);
        match core::str::from_utf8(text) {
            Ok(text) => panic!("{}", text),
            Err(_) => panic!("a method overrides nothing"),
        }
    }
}

struct Message {
    bytes: [u8; ROOM],
    length: usize,
}

impl Message {
    const fn push(&mut self, text: &[u8]) {
        let mut index = 0;
        while index < text.len() && self.length < ROOM {
            self.bytes[self.length] = text[index];
            self.length += 1;
            index += 1;
        }
    }
}

const fn same(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut index = 0;
    while index < left.len() {
        if left[index] != right[index] {
            return false;
        }
        index += 1;
    }
    true
}

// Levenshtein distance, as far as a constant can compute it.
const fn distance(left: &[u8], right: &[u8]) -> usize {
    if left.len() >= LONGEST || right.len() >= LONGEST {
        return LONGEST;
    }
    let mut row = [0usize; LONGEST];
    let mut column = 0;
    while column <= right.len() {
        row[column] = column;
        column += 1;
    }
    let mut x = 1;
    while x <= left.len() {
        let mut diagonal = row[0];
        row[0] = x;
        let mut y = 1;
        while y <= right.len() {
            let above = row[y];
            let changed = diagonal + (left[x - 1] != right[y - 1]) as usize;
            let grown = 1 + if above < row[y - 1] {
                above
            } else {
                row[y - 1]
            };
            row[y] = if changed < grown { changed } else { grown };
            diagonal = above;
            y += 1;
        }
        x += 1;
    }
    row[right.len()]
}
