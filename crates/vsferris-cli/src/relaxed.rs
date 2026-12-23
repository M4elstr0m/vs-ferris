// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! The relaxed JSON the game reads: comments, trailing commas, bare names and single quotes.

use serde_json::{Map, Value};

/// Where the text stops making sense, and what was expected there.
pub type Failure = (usize, &'static str);

pub fn parse(text: &str) -> Result<Value, Failure> {
    let mut reader = Reader {
        text,
        at: 0,
        depth: 0,
    };
    reader.skip();
    reader.eat('\u{feff}');
    let value = reader.value()?;
    reader.skip();
    match reader.peek() {
        None => Ok(value),
        Some(_) => reader.fail("the end of the file"),
    }
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
    depth: u32,
}

impl Reader<'_> {
    fn rest(&self) -> &str {
        &self.text[self.at..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn next(&mut self) -> Option<char> {
        let next = self.peek()?;
        self.at += next.len_utf8();
        Some(next)
    }

    fn eat(&mut self, wanted: char) -> bool {
        let found = self.peek() == Some(wanted);
        if found {
            self.next();
        }
        found
    }

    fn fail<T>(&self, expected: &'static str) -> Result<T, Failure> {
        Err((self.at, expected))
    }

    // Spaces and comments.
    fn skip(&mut self) {
        loop {
            let rest = self.rest();
            let trimmed = rest.trim_start();
            let skipped = if trimmed.len() < rest.len() {
                rest.len() - trimmed.len()
            } else if rest.starts_with("//") {
                rest.find('\n').unwrap_or(rest.len())
            } else if rest.starts_with("/*") {
                rest.find("*/").map_or(rest.len(), |end| end + 2)
            } else {
                return;
            };
            self.at += skipped;
        }
    }

    fn value(&mut self) -> Result<Value, Failure> {
        self.skip();
        match self.peek() {
            Some('{') => {
                let mut object = Map::new();
                self.sequence('}', "`,` or `}`", |reader| {
                    let name = reader.name()?;
                    reader.skip();
                    if !reader.eat(':') {
                        return reader.fail("`:`");
                    }
                    object.insert(name, reader.value()?);
                    Ok(())
                })?;
                Ok(Value::Object(object))
            }
            Some('[') => {
                let mut array = Vec::new();
                self.sequence(']', "`,` or `]`", |reader| {
                    array.push(reader.value()?);
                    Ok(())
                })?;
                Ok(Value::Array(array))
            }
            Some('"' | '\'') => self.string().map(Value::String),
            _ => {
                let word = self.word("a value")?;
                Ok(serde_json::from_str(word).unwrap_or_else(|_| Value::String(word.to_owned())))
            }
        }
    }

    fn sequence(
        &mut self,
        end: char,
        expected: &'static str,
        mut item: impl FnMut(&mut Self) -> Result<(), Failure>,
    ) -> Result<(), Failure> {
        self.next();
        self.depth += 1;
        if self.depth > 200 {
            return self.fail("less nesting");
        }
        loop {
            self.skip();
            if self.eat(end) {
                break;
            }
            item(self)?;
            self.skip();
            if self.eat(',') {
                continue;
            }
            if self.eat(end) {
                break;
            }
            return self.fail(expected);
        }
        self.depth -= 1;
        Ok(())
    }

    fn name(&mut self) -> Result<String, Failure> {
        match self.peek() {
            Some('"' | '\'') => self.string(),
            _ => self.word("a name").map(str::to_owned),
        }
    }

    fn string(&mut self) -> Result<String, Failure> {
        let start = self.at;
        let unclosed = (start, "a closing quote for this string");
        let quote = self.next();
        let mut text = String::new();
        loop {
            match self.next() {
                Some('\\') => match self.next().ok_or(unclosed)? {
                    'n' => text.push('\n'),
                    't' => text.push('\t'),
                    'r' => text.push('\r'),
                    'u' => {
                        let code = self.rest().get(..4).and_then(|hex| {
                            u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
                        });
                        if let Some(code) = code {
                            self.at += 4;
                            text.push(code);
                        }
                    }
                    other => text.push(other),
                },
                Some(c) if Some(c) == quote => return Ok(text),
                Some(c) => text.push(c),
                None => return Err(unclosed),
            }
        }
    }

    // A number, `true`, `null`, or a name without quotes.
    fn word(&mut self, expected: &'static str) -> Result<&str, Failure> {
        let length = self
            .rest()
            .find(|c: char| !(c.is_alphanumeric() || "_-+.$".contains(c)))
            .unwrap_or(self.rest().len());
        if length == 0 {
            return self.fail(expected);
        }
        let start = self.at;
        self.at += length;
        Ok(&self.text[start..self.at])
    }
}
