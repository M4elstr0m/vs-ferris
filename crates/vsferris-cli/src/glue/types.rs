// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! C# spellings of type codes, and the expressions that move values through wasm parameters and
//! slots.

use super::spec::Code;

const DATASTRUCTURES: &str = "global::Vintagestory.API.Datastructures";

/// Runs `body` over a `BinaryReader` on the bytes of the `ref BinarySpanReader` named `span`.
pub fn with_binary_reader(span: &str, reader: &str, body: &str) -> String {
    format!(
        "{DATASTRUCTURES}.BinarySpanReaderExtensions.ActAsBinaryReader(ref {span}, {reader} => {body});"
    )
}

/// Makes `call`, which takes `ref {name}`, over the bytes left in the `BinaryReader` `source`.
pub fn with_span_reader(source: &str, name_in_call: &str, call: &str) -> String {
    format!(
        "{DATASTRUCTURES}.BinarySpanReaderExtensions.UnsafeActAsBinarySpanReader({source}, \
         (ref {DATASTRUCTURES}.BinarySpanReader {name_in_call}) => {call})"
    )
}

/// How C# spells the type.
pub fn name(code: &Code) -> String {
    match code {
        Code::Void => "void".into(),
        Code::Scalar(scalar) => match scalar {
            'z' => "bool",
            'b' => "sbyte",
            'B' => "byte",
            'h' => "short",
            'H' => "ushort",
            'i' => "int",
            'I' => "uint",
            'l' => "long",
            'L' => "ulong",
            'f' => "float",
            'd' => "double",
            _ => "char",
        }
        .into(),
        Code::Text => "string".into(),
        Code::Array(element) => format!("{}[]", name(element)),
        Code::Data => format!("{DATASTRUCTURES}.SerializedData"),
        Code::SpanReader => format!("{DATASTRUCTURES}.BinarySpanReader"),
        Code::Span { writable, element } => format!(
            "System.{}Span<{}>",
            if *writable { "" } else { "ReadOnly" },
            name(element)
        ),
        Code::Nullable(inner) => format!("{}?", name(inner)),
        Code::Enum { name, .. }
        | Code::Vector(name)
        | Code::Delegate { name, .. }
        | Code::Generic(name)
        | Code::Pointer(name)
        | Code::TypeToken(name)
        | Code::Open(name)
        | Code::Object(name) => name.clone(),
    }
}

/// The type of a value passed directly as one wasm value.
pub fn wasm(code: &Code) -> &'static str {
    match code {
        Code::Scalar('l' | 'L') | Code::Enum { wide: true, .. } | Code::Pointer(_) => "long",
        Code::Scalar('f') => "float",
        Code::Scalar('d') => "double",
        _ => "int",
    }
}

/// A direct wasm value as the C# value.
pub fn lift(code: &Code, value: &str) -> String {
    match code {
        Code::Scalar(scalar) => match scalar {
            'z' => format!("{value} != 0"),
            'i' | 'l' | 'f' | 'd' => value.to_owned(),
            _ => format!("unchecked(({}){value})", name(code)),
        },
        Code::Enum { name, .. } => format!("unchecked(({name}){value})"),
        Code::Pointer(name) => format!("unchecked(({name})(nint){value})"),
        _ => value.to_owned(),
    }
}

/// A C# value as a direct wasm value.
pub fn lower(code: &Code, value: &str) -> String {
    match code {
        Code::Scalar(scalar) => match scalar {
            'z' => format!("({value}) ? 1 : 0"),
            'I' => format!("unchecked((int)({value}))"),
            'L' => format!("unchecked((long)({value}))"),
            _ => value.to_owned(),
        },
        Code::Enum { wide, .. } => {
            format!(
                "unchecked(({})({value}))",
                if *wide { "long" } else { "int" }
            )
        }
        Code::Pointer(_) => format!("unchecked((long)(nint)({value}))"),
        _ => value.to_owned(),
    }
}

pub fn vector_kind(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

/// How many 8-byte slots a value takes.
pub fn width(code: &Code) -> usize {
    match code {
        Code::Void => 0,
        Code::Vector(_) => 5,
        Code::Nullable(_) => 2,
        _ => 1,
    }
}

/// A statement putting a C# value into the slot at `address`, giving Rust what it allocates.
pub fn write(code: &Code, address: &str, value: &str) -> String {
    match code {
        Code::Void => String::new(),
        Code::Scalar('z') => format!("Vsf.PutBool({address}, {value});"),
        Code::Scalar('f') => format!("Vsf.PutFloat({address}, {value});"),
        Code::Scalar('d') => format!("Vsf.PutDouble({address}, {value});"),
        Code::Scalar('L') => format!("Vsf.Put({address}, unchecked((long)({value})));"),
        Code::Scalar(_) => format!("Vsf.Put({address}, {value});"),
        Code::Enum { .. } => format!("Vsf.Put({address}, unchecked((long)({value})));"),
        Code::Text => format!("Vsf.PutString({address}, {value});"),
        Code::Pointer(_) => format!("Vsf.Put({address}, {});", lower(code, value)),
        Code::Data => write(
            &Code::Array(Box::new(Code::Scalar('B'))),
            address,
            &format!("{value}.AsBinaryReader().RemainingBytes.ToArray()"),
        ),
        // Only an override receives one, and it lends the reader instead.
        Code::SpanReader => String::new(),
        Code::Span { element, .. } => write(
            &Code::Array(element.clone()),
            address,
            &format!("{value}.ToArray()"),
        ),
        Code::Vector(_) => format!("Vsf.PutValue({address}, {value});"),
        Code::Array(element) => match element.as_ref() {
            Code::Text => format!("Vsf.PutStrings({address}, {value});"),
            Code::Scalar('c') => format!("Vsf.PutChars({address}, {value});"),
            _ => format!("Vsf.PutArray<{}>({address}, {value});", name(element)),
        },
        Code::Nullable(inner) => format!(
            "{{ var optional = ({})({value}); Vsf.PutBool({address}, optional.HasValue); if (optional.HasValue) {{ {} }} }}",
            name(code),
            write(inner, &format!("{address} + 8"), "optional.Value")
        ),
        Code::TypeToken(name) => format!("Vsf.PutObject({address}, typeof({name}));"),
        Code::Delegate { .. } | Code::Generic(_) | Code::Open(_) | Code::Object(_) => {
            format!("Vsf.PutObject({address}, {value});")
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ownership {
    /// Rust keeps what is in the slot.
    Borrowed,
    /// Rust gave it up: the host frees it.
    Taken,
}

/// An expression reading the slot at `address` as the C# type.
pub fn read(code: &Code, address: &str, ownership: Ownership) -> String {
    let taken = ownership == Ownership::Taken;
    match code {
        // Spans are only ever written, and copied back with `CopyTo`.
        Code::Void | Code::Span { .. } | Code::SpanReader => "default".into(),
        Code::Data => format!(
            "new {}({})",
            name(code),
            read(
                &Code::Array(Box::new(Code::Scalar('B'))),
                address,
                ownership
            )
        ),
        Code::Scalar(scalar) => match scalar {
            'z' => format!("Vsf.Slot({address}) != 0"),
            'i' => format!("Vsf.SlotInt({address})"),
            'l' => format!("Vsf.Slot({address})"),
            'f' => format!("Vsf.SlotFloat({address})"),
            'd' => format!("Vsf.SlotDouble({address})"),
            _ => format!("unchecked(({})Vsf.Slot({address}))", name(code)),
        },
        Code::Enum { name, .. } => format!("unchecked(({name})Vsf.Slot({address}))"),
        Code::Pointer(name) => format!("unchecked(({name})(nint)Vsf.Slot({address}))"),
        Code::Text if taken => format!("Vsf.TakeString({address})"),
        Code::Text => format!("Vsf.BorrowString({address})"),
        Code::Vector(vector) => format!("Vsf.Slot{}({address})", vector_kind(vector)),
        Code::Array(element) => {
            let verb = if taken { "Take" } else { "Borrow" };
            match element.as_ref() {
                Code::Text => format!("Vsf.{verb}Strings({address})"),
                Code::Scalar('c') => format!("Vsf.{verb}Chars({address})"),
                _ => format!("Vsf.{verb}Array<{}>({address})", name(element)),
            }
        }
        Code::Nullable(inner) => format!(
            "(Vsf.Slot({address}) != 0 ? ({})({}) : null)",
            name(code),
            read(inner, &format!("{address} + 8"), ownership)
        ),
        Code::Delegate { name, .. }
        | Code::Generic(name)
        | Code::TypeToken(name)
        | Code::Open(name)
        | Code::Object(name) => {
            let value = if taken { "Take" } else { "Get" };
            cast(name, &format!("Vsf.{value}(Vsf.SlotInt({address}))"))
        }
    }
}

/// An object handle's value as the type a signature asks for.
pub fn cast(name: &str, value: &str) -> String {
    if name == "global::System.Object" {
        value.to_owned()
    } else {
        format!("Vsf.As<{name}>({value})")
    }
}
