// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! Finds the mistakes in asset files that would only show when the game loads them. The game reads
//! relaxed JSON: comments, trailing commas, bare names and single quotes.

use std::fs;
use std::path::Path;

use anyhow::{Result, bail};

/// Checks every `.json` file under a folder.
pub fn check(folder: &Path) -> Result<()> {
    let mut problems = Vec::new();
    let mut pending = vec![folder.to_owned()];
    while let Some(path) = pending.pop() {
        if path.is_dir() {
            for entry in fs::read_dir(&path)? {
                pending.push(entry?.path());
            }
        } else if path.extension().is_some_and(|e| e == "json") {
            let text = fs::read_to_string(&path)?;
            if let Err((at, expected)) = parse(&text) {
                let before = &text[..at];
                let line = before.matches('\n').count() + 1;
                let column = before.chars().rev().take_while(|&c| c != '\n').count() + 1;
                problems.push(format!(
                    "{}:{line}:{column}: expected {expected}",
                    path.display()
                ));
            }
        }
    }
    if problems.is_empty() {
        return Ok(());
    }
    problems.sort();
    bail!("{}", problems.join("\n"))
}

type Failure = (usize, &'static str);

fn parse(text: &str) -> Result<(), Failure> {
    let mut reader = Reader {
        text,
        at: 0,
        depth: 0,
    };
    reader.skip();
    reader.eat('\u{feff}');
    reader.value()?;
    reader.skip();
    match reader.peek() {
        None => Ok(()),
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

    fn value(&mut self) -> Result<(), Failure> {
        self.skip();
        match self.peek() {
            Some('{') => self.sequence('}', "`,` or `}`", |reader| {
                reader.name()?;
                reader.skip();
                if !reader.eat(':') {
                    return reader.fail("`:`");
                }
                reader.value()
            }),
            Some('[') => self.sequence(']', "`,` or `]`", Self::value),
            Some('"' | '\'') => self.string(),
            _ => self.word("a value"),
        }
    }

    fn sequence(
        &mut self,
        end: char,
        expected: &'static str,
        item: impl Fn(&mut Self) -> Result<(), Failure>,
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

    fn name(&mut self) -> Result<(), Failure> {
        match self.peek() {
            Some('"' | '\'') => self.string(),
            _ => self.word("a name"),
        }
    }

    fn string(&mut self) -> Result<(), Failure> {
        let start = self.at;
        let quote = self.next();
        loop {
            match self.next() {
                Some('\\') => {
                    self.next();
                }
                Some(c) if Some(c) == quote => return Ok(()),
                Some(_) => {}
                None => return Err((start, "a closing quote for this string")),
            }
        }
    }

    // A number, `true`, `null`, or a name without quotes.
    fn word(&mut self, expected: &'static str) -> Result<(), Failure> {
        let length = self
            .rest()
            .find(|c: char| !(c.is_alphanumeric() || "_-+.$".contains(c)))
            .unwrap_or(self.rest().len());
        if length == 0 {
            return self.fail(expected);
        }
        self.at += length;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_game_reads_passes() {
        let relaxed =
            "\u{feff}{ // a comment\n  code: 'stick', \"list\": [1, -2.5e3, true,], /* and */ }";
        assert_eq!(parse(relaxed), Ok(()));
    }

    #[test]
    fn mistakes_are_found_where_they_are() {
        assert_eq!(parse("{ \"a\": 1 \"b\": 2 }"), Err((9, "`,` or `}`")));
        assert_eq!(parse("[1, 2"), Err((5, "`,` or `]`")));
        assert_eq!(parse("{ a 1 }"), Err((4, "`:`")));
        assert_eq!(parse("{}}"), Err((2, "the end of the file")));
        assert_eq!(
            parse("[\"open]"),
            Err((1, "a closing quote for this string"))
        );
    }
}
