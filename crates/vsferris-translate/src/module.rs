// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

use std::collections::HashMap;

use anyhow::{Result, bail, ensure};
use wasmparser::{
    CompositeInnerType, ConstExpr, DataKind, ElementItems, ElementKind, ExternalKind, FuncType,
    FunctionBody, KnownCustom, Name, Operator, Parser, Payload, TypeRef,
};

const LIBRARIES_SECTION: &str = "vsferris.libraries";
const EXPORTS_SECTION: &str = "vsferris.exports";

#[derive(Default)]
pub struct Module<'a> {
    pub types: Vec<FuncType>,
    pub imports: Vec<Import<'a>>,
    pub function_types: Vec<u32>,
    pub bodies: Vec<FunctionBody<'a>>,
    pub globals: Vec<Global>,
    pub memory: Option<Memory>,
    pub table_size: u64,
    pub elements: Vec<Element>,
    pub data: Vec<Data<'a>>,
    pub exports: Vec<(&'a str, u32)>,
    pub start: Option<u32>,
    pub names: HashMap<u32, &'a str>,
    /// Paths of the DLLs the module's bindings were generated from, besides the game's.
    pub libraries: Vec<String>,
    /// The records of the functions other mods may call, as the module's attributes wrote them.
    pub api: String,
}

pub struct Import<'a> {
    pub module: &'a str,
    pub name: &'a str,
    pub type_index: u32,
}

pub struct Global {
    pub ty: wasmparser::ValType,
    pub mutable: bool,
    pub init: Constant,
}

pub struct Memory {
    pub initial_pages: u64,
    pub maximum_pages: Option<u64>,
}

pub struct Element {
    pub offset: u32,
    pub functions: Vec<u32>,
}

pub struct Data<'a> {
    pub offset: u32,
    pub bytes: &'a [u8],
}

#[derive(Clone, Copy)]
pub enum Constant {
    I32(i32),
    I64(i64),
    F32(u32),
    F64(u64),
}

impl<'a> Module<'a> {
    pub fn parse(wasm: &'a [u8]) -> Result<Self> {
        wasmparser::validate(wasm)?;
        let mut module = Self::default();
        for payload in Parser::new(0).parse_all(wasm) {
            module.read(payload?)?;
        }
        Ok(module)
    }

    pub fn function_type(&self, function: u32) -> &FuncType {
        let type_index = match self.imports.get(function as usize) {
            Some(import) => import.type_index,
            None => self.function_types[function as usize - self.imports.len()],
        };
        &self.types[type_index as usize]
    }

    fn read(&mut self, payload: Payload<'a>) -> Result<()> {
        match payload {
            Payload::TypeSection(reader) => {
                for group in reader {
                    for sub_type in group?.into_types() {
                        match sub_type.composite_type.inner {
                            CompositeInnerType::Func(func) => self.types.push(func),
                            _ => bail!("garbage-collected types are not supported"),
                        }
                    }
                }
            }
            Payload::ImportSection(reader) => {
                for import in reader.into_imports() {
                    let import = import?;
                    let TypeRef::Func(type_index) = import.ty else {
                        bail!(
                            "only functions can be imported, found {}::{}",
                            import.module,
                            import.name
                        );
                    };
                    self.imports.push(Import {
                        module: import.module,
                        name: import.name,
                        type_index,
                    });
                }
            }
            Payload::FunctionSection(reader) => {
                for type_index in reader {
                    self.function_types.push(type_index?);
                }
            }
            Payload::TableSection(reader) => {
                ensure!(reader.count() <= 1, "only one table is supported");
                for table in reader {
                    self.table_size = table?.ty.initial;
                }
            }
            Payload::MemorySection(reader) => {
                ensure!(reader.count() <= 1, "only one memory is supported");
                for memory in reader {
                    let memory = memory?;
                    ensure!(!memory.memory64, "64-bit memory is not supported");
                    self.memory = Some(Memory {
                        initial_pages: memory.initial,
                        maximum_pages: memory.maximum,
                    });
                }
            }
            Payload::GlobalSection(reader) => {
                for global in reader {
                    let global = global?;
                    self.globals.push(Global {
                        ty: global.ty.content_type,
                        mutable: global.ty.mutable,
                        init: constant(&global.init_expr)?,
                    });
                }
            }
            Payload::ExportSection(reader) => {
                for export in reader {
                    let export = export?;
                    if export.kind == ExternalKind::Func {
                        self.exports.push((export.name, export.index));
                    }
                }
            }
            Payload::StartSection { func, .. } => self.start = Some(func),
            Payload::ElementSection(reader) => {
                for element in reader {
                    let element = element?;
                    let ElementKind::Active { offset_expr, .. } = element.kind else {
                        bail!("passive element segments are not supported");
                    };
                    let ElementItems::Functions(items) = element.items else {
                        bail!("expression element segments are not supported");
                    };
                    self.elements.push(Element {
                        offset: offset(&offset_expr)?,
                        functions: items.into_iter().collect::<Result<_, _>>()?,
                    });
                }
            }
            Payload::DataSection(reader) => {
                for data in reader {
                    let data = data?;
                    let DataKind::Active { offset_expr, .. } = data.kind else {
                        bail!("passive data segments are not supported");
                    };
                    self.data.push(Data {
                        offset: offset(&offset_expr)?,
                        bytes: data.data,
                    });
                }
            }
            Payload::CodeSectionEntry(body) => self.bodies.push(body),
            Payload::CustomSection(custom) if custom.name() == LIBRARIES_SECTION => {
                let list = std::str::from_utf8(custom.data())?;
                self.libraries.extend(list.lines().map(str::to_owned));
            }
            Payload::CustomSection(custom) if custom.name() == EXPORTS_SECTION => {
                self.api.push_str(std::str::from_utf8(custom.data())?);
            }
            Payload::CustomSection(custom) => {
                if let KnownCustom::Name(reader) = custom.as_known() {
                    for name in reader {
                        if let Name::Function(map) = name? {
                            for naming in map {
                                let naming = naming?;
                                self.names.insert(naming.index, naming.name);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
}

fn constant(expr: &ConstExpr<'_>) -> Result<Constant> {
    Ok(match expr.get_operators_reader().read()? {
        Operator::I32Const { value } => Constant::I32(value),
        Operator::I64Const { value } => Constant::I64(value),
        Operator::F32Const { value } => Constant::F32(value.bits()),
        Operator::F64Const { value } => Constant::F64(value.bits()),
        other => bail!("unsupported constant expression: {other:?}"),
    })
}

fn offset(expr: &ConstExpr<'_>) -> Result<u32> {
    match constant(expr)? {
        Constant::I32(value) => Ok(value as u32),
        _ => bail!("segment offsets must be 32-bit integers"),
    }
}
