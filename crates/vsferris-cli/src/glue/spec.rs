// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! The type codes written by the binding generator into import and export names.

use anyhow::{Context, Result, bail};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Code {
    Void,
    Scalar(char),
    Text,
    Enum {
        name: String,
        wide: bool,
    },
    Vector(String),
    Array(Box<Code>),
    /// A `Span` or `ReadOnlySpan` an override receives, crossing as an array.
    Span {
        writable: bool,
        element: Box<Code>,
    },
    Nullable(Box<Code>),
    /// The game's `SerializedData`, crossing as its bytes.
    Data,
    /// A `ref BinarySpanReader`, crossing as a `BinaryReader` over the same bytes.
    SpanReader,
    Delegate {
        name: String,
        parameters: Vec<Param>,
        result: Box<Code>,
    },
    Generic(String),
    /// A type argument of a generic override, which Rust receives as a value.
    TypeToken(String),
    /// Part of a generic override's signature that mentions its type arguments.
    Open(String),
    /// A native address, spelled as the C# pointer or handle type.
    Pointer(String),
    Object(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Passing {
    Value,
    Ref,
    Out,
    In,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Param {
    pub passing: Passing,
    pub code: Code,
}

struct Reader<'a> {
    rest: &'a str,
}

impl Reader<'_> {
    fn next(&mut self) -> Result<char> {
        let mut characters = self.rest.chars();
        let next = characters.next().context("a type code ends early")?;
        self.rest = characters.as_str();
        Ok(next)
    }

    fn eat(&mut self, expected: char) -> bool {
        match self.rest.strip_prefix(expected) {
            Some(rest) => {
                self.rest = rest;
                true
            }
            None => false,
        }
    }

    fn braced(&mut self) -> Result<String> {
        if !self.eat('{') {
            bail!("expected a type name at {}", self.rest);
        }
        let end = self.rest.find('}').context("unclosed type name")?;
        let name = self.rest[..end].to_owned();
        self.rest = &self.rest[end + 1..];
        Ok(name)
    }

    fn code(&mut self) -> Result<Code> {
        Ok(match self.next()? {
            'v' => Code::Void,
            scalar @ ('z' | 'b' | 'B' | 'h' | 'H' | 'i' | 'I' | 'l' | 'L' | 'f' | 'd' | 'c') => {
                Code::Scalar(scalar)
            }
            '$' => Code::Text,
            'e' => Code::Enum {
                name: self.braced()?,
                wide: false,
            },
            'E' => Code::Enum {
                name: self.braced()?,
                wide: true,
            },
            'V' => Code::Vector(self.braced()?),
            'a' => Code::Array(Box::new(self.code()?)),
            span @ ('S' | 'R') => {
                if !self.eat('a') {
                    bail!("a span of nothing at {}", self.rest);
                }
                Code::Span {
                    writable: span == 'S',
                    element: Box::new(self.code()?),
                }
            }
            '?' => Code::Nullable(Box::new(self.code()?)),
            'Q' => match self.code()? {
                Code::Array(element) if *element == Code::Scalar('B') => Code::Data,
                _ => bail!("serialized data that is not bytes at {}", self.rest),
            },
            'W' => match self.code()? {
                Code::Object(_) => Code::SpanReader,
                _ => bail!("a span reader that is not an object at {}", self.rest),
            },
            'F' => {
                let name = self.braced()?;
                if !self.eat('(') {
                    bail!("a delegate without parameters at {}", self.rest);
                }
                let mut parameters = Vec::new();
                while !self.eat(')') {
                    parameters.push(self.param()?);
                    self.eat(',');
                }
                Code::Delegate {
                    name,
                    parameters,
                    result: Box::new(self.code()?),
                }
            }
            'g' => Code::Generic(self.braced()?),
            't' => Code::TypeToken(self.braced()?),
            'x' => Code::Open(self.braced()?),
            'p' => Code::Pointer(self.braced()?),
            'o' => Code::Object(self.braced()?),
            other => bail!("unknown type code {other}"),
        })
    }

    fn param(&mut self) -> Result<Param> {
        let passing = if self.eat('>') {
            Passing::Out
        } else if self.eat('&') {
            Passing::Ref
        } else if self.eat('^') {
            Passing::In
        } else {
            Passing::Value
        };
        Ok(Param {
            passing,
            code: self.code()?,
        })
    }
}

pub fn code(text: &str) -> Result<Code> {
    let mut reader = Reader { rest: text };
    let code = reader.code()?;
    if !reader.rest.is_empty() {
        bail!("trailing text in the type code {text}");
    }
    Ok(code)
}

pub fn parameters(text: &str) -> Result<Vec<Param>> {
    let mut reader = Reader { rest: text };
    let mut parameters = Vec::new();
    while !reader.rest.is_empty() {
        parameters.push(reader.param()?);
        reader.eat(',');
    }
    Ok(parameters)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delegates_with_generic_type_names() {
        let text = "F{global::System.Func<global::A,global::B>}(o{global::A},&i)o{global::B},d";
        let parsed = parameters(text).unwrap();
        assert_eq!(parsed.len(), 2);
        let Code::Delegate { parameters, .. } = &parsed[0].code else {
            panic!("not a delegate");
        };
        assert_eq!(parameters[1].passing, Passing::Ref);
        assert_eq!(parsed[1].code, Code::Scalar('d'));
    }

    #[test]
    fn nested_codes() {
        assert_eq!(
            code("?V{global::X.Vec3d}").unwrap(),
            Code::Nullable(Box::new(Code::Vector("global::X.Vec3d".into())))
        );
        assert!(code("ii").is_err());
    }
}
