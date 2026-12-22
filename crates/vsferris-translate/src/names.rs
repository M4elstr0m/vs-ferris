// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

use anyhow::{Result, bail};
use wasmparser::{FuncType, ValType};

use crate::module::Module;

const MAX_NAME_LENGTH: usize = 120;

pub fn cs_type(ty: ValType) -> Result<&'static str> {
    Ok(match ty {
        ValType::I32 => "int",
        ValType::I64 => "long",
        ValType::F32 => "float",
        ValType::F64 => "double",
        other => bail!("unsupported value type: {other:?}"),
    })
}

pub fn suffix(ty: ValType) -> Result<&'static str> {
    Ok(match ty {
        ValType::I32 => "i",
        ValType::I64 => "l",
        ValType::F32 => "f",
        ValType::F64 => "d",
        other => bail!("unsupported value type: {other:?}"),
    })
}

pub fn return_type(results: &[ValType]) -> Result<String> {
    let types = results
        .iter()
        .map(|ty| cs_type(*ty))
        .collect::<Result<Vec<_>>>()?;
    Ok(match types.as_slice() {
        [] => "void".to_owned(),
        [ty] => (*ty).to_owned(),
        _ => format!("({})", types.join(", ")),
    })
}

/// Structurally equal signatures share one delegate type, as `call_indirect` requires.
pub fn delegate_name(signature: &FuncType) -> Result<String> {
    let mut name = "Fn_".to_owned();
    for ty in signature.params() {
        name.push_str(suffix(*ty)?);
    }
    name.push('_');
    for ty in signature.results() {
        name.push_str(suffix(*ty)?);
    }
    Ok(name)
}

/// Imports map to members that the hand-written host implements; other functions keep their
/// Rust path so that C# stack traces stay readable.
pub fn function_name(module: &Module<'_>, index: u32) -> String {
    if let Some(import) = module.imports.get(index as usize) {
        return crate::import_member(index as usize, import.module, import.name);
    }
    match module.names.get(&index) {
        Some(symbol) => {
            let demangled = format!("{:#}", rustc_demangle::demangle(symbol));
            let mut name = identifier(&demangled.replace("::", "_"));
            name.truncate(MAX_NAME_LENGTH);
            format!("f{index}_{name}")
        }
        None => format!("f{index}"),
    }
}

pub fn identifier(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}
