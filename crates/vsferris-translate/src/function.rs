// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

use std::collections::BTreeSet;
use std::fmt::Write;

use anyhow::{Context, Result, bail};
use wasmparser::{BlockType, FuncType, FunctionBody, Operator, ValType};

use crate::module::Module;
use crate::names::{cs_type, delegate_name, function_name, return_type, suffix};
use crate::operators;

enum Kind {
    Function,
    Block,
    Loop,
    If,
    Else,
}

struct Frame {
    kind: Kind,
    label: u32,
    params: Vec<ValType>,
    results: Vec<ValType>,
    height: usize,
    targeted: bool,
}

struct Translator<'m, 'a> {
    module: &'m Module<'a>,
    locals: Vec<ValType>,
    stack: Vec<ValType>,
    frames: Vec<Frame>,
    slots: BTreeSet<(usize, &'static str, &'static str)>,
    code: String,
    next_label: u32,
    reachable: bool,
    skipped_depth: u32,
}

macro_rules! line {
    ($translator:expr, $($format:tt)*) => {{
        $translator.code.push_str("        ");
        let _ = writeln!($translator.code, $($format)*);
    }};
}

// A module carries a math library of its own, translated instruction by instruction. .NET has
// these built in, and they are what a C# mod calls.
fn built_in_math(name: &str, signature: &FuncType) -> Option<(&'static str, usize)> {
    let (method, arguments) = match name {
        "sin" | "sinf" => ("Sin", 1),
        "cos" | "cosf" => ("Cos", 1),
        "tan" | "tanf" => ("Tan", 1),
        "asin" | "asinf" => ("Asin", 1),
        "acos" | "acosf" => ("Acos", 1),
        "atan" | "atanf" => ("Atan", 1),
        "atan2" | "atan2f" => ("Atan2", 2),
        "exp" | "expf" => ("Exp", 1),
        "log" | "logf" => ("Log", 1),
        "log2" | "log2f" => ("Log2", 1),
        "log10" | "log10f" => ("Log10", 1),
        "pow" | "powf" => ("Pow", 2),
        _ => return None,
    };
    let number = if name.ends_with('f') {
        ValType::F32
    } else {
        ValType::F64
    };
    let fits = signature.params().len() == arguments
        && signature.params().iter().all(|ty| *ty == number)
        && signature.results() == [number];
    fits.then_some((method, arguments))
}

pub fn translate(module: &Module<'_>, index: u32, body: &FunctionBody<'_>) -> Result<String> {
    let signature = module.function_type(index);
    let built_in = module
        .names
        .get(&index)
        .and_then(|name| built_in_math(name, signature));
    if let Some((method, arguments)) = built_in {
        let single = signature.results() == [ValType::F32];
        let (ty, class) = if single {
            ("float", "MathF")
        } else {
            ("double", "Math")
        };
        let parameters: Vec<String> = (0..arguments).map(|i| format!("{ty} l{i}")).collect();
        let passed: Vec<String> = (0..arguments).map(|i| format!("l{i}")).collect();
        return Ok(format!(
            "    private {ty} {}({}) => {class}.{method}({});\n\n",
            function_name(module, index),
            parameters.join(", "),
            passed.join(", ")
        ));
    }
    let mut locals = signature.params().to_vec();
    let param_count = locals.len();
    for local in body.get_locals_reader()? {
        let (count, ty) = local?;
        locals.extend(std::iter::repeat_n(ty, count as usize));
    }

    let mut translator = Translator {
        module,
        locals,
        stack: Vec::new(),
        frames: vec![Frame {
            kind: Kind::Function,
            label: 0,
            params: Vec::new(),
            results: signature.results().to_vec(),
            height: 0,
            targeted: false,
        }],
        slots: BTreeSet::new(),
        code: String::new(),
        next_label: 1,
        reachable: true,
        skipped_depth: 0,
    };

    let mut reader = body.get_operators_reader()?;
    while !reader.eof() {
        let operator = reader.read()?;
        translator
            .operator(&operator)
            .with_context(|| format!("in function {}", function_name(module, index)))?;
    }

    let mut out = String::new();
    let params = translator.locals[..param_count]
        .iter()
        .enumerate()
        .map(|(i, ty)| Ok(format!("{} l{i}", cs_type(*ty)?)))
        .collect::<Result<Vec<_>>>()?;
    writeln!(
        out,
        "    private {} {}({})\n    {{",
        return_type(signature.results())?,
        function_name(module, index),
        params.join(", ")
    )?;
    writeln!(out, "        Enter();")?;
    for (i, ty) in translator.locals.iter().enumerate().skip(param_count) {
        writeln!(out, "        {} l{i} = default;", cs_type(*ty)?)?;
    }
    for (depth, suffix, ty) in &translator.slots {
        writeln!(out, "        {ty} s{depth}{suffix} = default;")?;
    }
    out.push_str(&translator.code);
    out.push_str("        throw Trap(\"unreachable\");\n    }\n\n");
    Ok(out)
}

impl Translator<'_, '_> {
    fn slot(&mut self, depth: usize, ty: ValType) -> Result<String> {
        let suffix = suffix(ty)?;
        self.slots.insert((depth, suffix, cs_type(ty)?));
        Ok(format!("s{depth}{suffix}"))
    }

    fn push(&mut self, ty: ValType) -> Result<String> {
        let name = self.slot(self.stack.len(), ty)?;
        self.stack.push(ty);
        Ok(name)
    }

    fn pop(&mut self) -> Result<String> {
        let ty = self.stack.pop().context("value stack underflow")?;
        self.slot(self.stack.len(), ty)
    }

    fn pop_many(&mut self, count: usize) -> Result<Vec<String>> {
        let mut values = (0..count).map(|_| self.pop()).collect::<Result<Vec<_>>>()?;
        values.reverse();
        Ok(values)
    }

    fn block_type(&self, ty: BlockType) -> (Vec<ValType>, Vec<ValType>) {
        match ty {
            BlockType::Empty => (Vec::new(), Vec::new()),
            BlockType::Type(result) => (Vec::new(), vec![result]),
            BlockType::FuncType(index) => {
                let signature = &self.module.types[index as usize];
                (signature.params().to_vec(), signature.results().to_vec())
            }
        }
    }

    fn open(&mut self, kind: Kind, ty: BlockType) -> Result<u32> {
        let (params, results) = self.block_type(ty);
        let label = self.next_label;
        self.next_label += 1;
        let height = self.stack.len() - params.len();
        self.frames.push(Frame {
            kind,
            label,
            params,
            results,
            height,
            targeted: false,
        });
        Ok(label)
    }

    fn return_statement(&mut self, results: &[ValType]) -> Result<String> {
        let start = self.stack.len() - results.len();
        let values = results
            .iter()
            .enumerate()
            .map(|(i, ty)| self.slot(start + i, *ty))
            .collect::<Result<Vec<_>>>()?;
        Ok(match values.as_slice() {
            [] => "depth--; return;".to_owned(),
            [value] => format!("depth--; return {value};"),
            _ => format!("depth--; return ({});", values.join(", ")),
        })
    }

    fn branch(&mut self, relative_depth: u32) -> Result<String> {
        let index = self.frames.len() - 1 - relative_depth as usize;
        let frame = &mut self.frames[index];
        if matches!(frame.kind, Kind::Function) {
            let results = frame.results.clone();
            return self.return_statement(&results);
        }
        frame.targeted = true;
        let (label, height) = (frame.label, frame.height);
        let types = match frame.kind {
            Kind::Loop => frame.params.clone(),
            _ => frame.results.clone(),
        };
        let start = self.stack.len() - types.len();
        let mut statement = String::new();
        if start != height {
            for (i, ty) in types.iter().enumerate() {
                let target = self.slot(height + i, *ty)?;
                let source = self.slot(start + i, *ty)?;
                write!(statement, "{target} = {source}; ")?;
            }
        }
        write!(statement, "goto L{label};")?;
        Ok(statement)
    }

    fn skip(&mut self, operator: &Operator<'_>) -> bool {
        match operator {
            Operator::Block { .. } | Operator::Loop { .. } | Operator::If { .. } => {
                self.skipped_depth += 1;
                true
            }
            Operator::Else => self.skipped_depth > 0,
            Operator::End if self.skipped_depth > 0 => {
                self.skipped_depth -= 1;
                true
            }
            Operator::End => false,
            _ => true,
        }
    }

    fn else_branch(&mut self) -> Result<()> {
        if self.reachable {
            let jump = self.branch(0)?;
            line!(self, "{jump}");
        }
        let frame = self.frames.last_mut().context("else without if")?;
        frame.kind = Kind::Else;
        let (label, height, params) = (frame.label, frame.height, frame.params.clone());
        self.stack.truncate(height);
        line!(self, "E{label}:;");
        for (i, ty) in params.iter().enumerate() {
            let slot = self.push(*ty)?;
            line!(self, "{slot} = p{label}_{i};");
        }
        self.reachable = true;
        Ok(())
    }

    fn end(&mut self) -> Result<()> {
        if matches!(self.frames.last(), Some(Frame { kind: Kind::If, .. })) {
            self.else_branch()?;
        }
        let frame = self.frames.pop().context("unbalanced end")?;
        if matches!(frame.kind, Kind::Function) {
            if self.reachable {
                let statement = self.return_statement(&frame.results)?;
                line!(self, "{statement}");
            }
            return Ok(());
        }
        let jumped_to = frame.targeted && !matches!(frame.kind, Kind::Loop);
        if jumped_to {
            line!(self, "L{}:;", frame.label);
        }
        self.reachable = self.reachable || jumped_to;
        self.stack.truncate(frame.height);
        for ty in &frame.results {
            self.push(*ty)?;
        }
        Ok(())
    }

    fn call(&mut self, target: String, params: &[ValType], results: &[ValType]) -> Result<()> {
        let arguments = self.pop_many(params.len())?.join(", ");
        match results {
            [] => line!(self, "{target}({arguments});"),
            [ty] => {
                let slot = self.push(*ty)?;
                line!(self, "{slot} = {target}({arguments});");
            }
            _ => {
                let slots = results
                    .iter()
                    .map(|ty| self.push(*ty))
                    .collect::<Result<Vec<_>>>()?;
                line!(self, "({}) = {target}({arguments});", slots.join(", "));
            }
        }
        Ok(())
    }

    fn operator(&mut self, operator: &Operator<'_>) -> Result<()> {
        if !self.reachable && self.skip(operator) {
            return Ok(());
        }

        if let Some(numeric) = operators::numeric(operator) {
            let values = self.pop_many(numeric.inputs.len())?;
            let target = self.push(numeric.output)?;
            let mut expression = numeric.template.replace("{a}", &values[0]);
            if let Some(second) = values.get(1) {
                expression = expression.replace("{b}", second);
            }
            line!(self, "{target} = {expression};");
            return Ok(());
        }
        if let Some(load) = operators::load(operator) {
            let base = self.pop()?;
            let target = self.push(load.output)?;
            let address = format!("Address({base}, {}u)", load.offset);
            let expression = load.template.replace("{a}", &address);
            line!(self, "{target} = {expression};");
            return Ok(());
        }
        if let Some(store) = operators::store(operator) {
            let value = self.pop()?;
            let base = self.pop()?;
            line!(
                self,
                "{}(Address({base}, {}u), {}{value});",
                store.method,
                store.offset,
                store.cast
            );
            return Ok(());
        }

        match operator {
            Operator::Nop => {}
            Operator::Unreachable => {
                line!(self, "throw Trap(\"unreachable\");");
                self.reachable = false;
            }
            Operator::Block { blockty } => {
                self.open(Kind::Block, *blockty)?;
            }
            Operator::Loop { blockty } => {
                let label = self.open(Kind::Loop, *blockty)?;
                line!(self, "L{label}:;");
            }
            Operator::If { blockty } => {
                let condition = self.pop()?;
                let label = self.open(Kind::If, *blockty)?;
                let params = self.frames.last().context("missing frame")?.params.clone();
                let height = self.stack.len() - params.len();
                for (i, ty) in params.iter().enumerate() {
                    let slot = self.slot(height + i, *ty)?;
                    line!(self, "var p{label}_{i} = {slot};");
                }
                line!(self, "if ({condition} == 0) goto E{label};");
            }
            Operator::Else => self.else_branch()?,
            Operator::End => self.end()?,
            Operator::Br { relative_depth } => {
                let jump = self.branch(*relative_depth)?;
                line!(self, "{jump}");
                self.reachable = false;
            }
            Operator::BrIf { relative_depth } => {
                let condition = self.pop()?;
                let jump = self.branch(*relative_depth)?;
                line!(self, "if ({condition} != 0) {{ {jump} }}");
            }
            Operator::BrTable { targets } => {
                let selector = self.pop()?;
                line!(self, "switch ((uint){selector})");
                line!(self, "{{");
                for (case, target) in targets.targets().enumerate() {
                    let jump = self.branch(target?)?;
                    line!(self, "    case {case}u: {jump}");
                }
                let jump = self.branch(targets.default())?;
                line!(self, "    default: {jump}");
                line!(self, "}}");
                self.reachable = false;
            }
            Operator::Return => {
                let jump = self.branch(self.frames.len() as u32 - 1)?;
                line!(self, "{jump}");
                self.reachable = false;
            }
            Operator::Call { function_index } => {
                let signature = self.module.function_type(*function_index).clone();
                let target = function_name(self.module, *function_index);
                self.call(target, signature.params(), signature.results())?;
            }
            Operator::CallIndirect { type_index, .. } => {
                let signature = self.module.types[*type_index as usize].clone();
                let element = self.pop()?;
                let delegate = delegate_name(&signature)?;
                let target = format!("(({delegate})table[{element}])");
                self.call(target, signature.params(), signature.results())?;
            }
            Operator::Drop => {
                self.pop()?;
            }
            Operator::Select | Operator::TypedSelect { .. } => {
                let condition = self.pop()?;
                let second = self.pop()?;
                let ty = *self.stack.last().context("select on empty stack")?;
                let first = self.pop()?;
                let target = self.push(ty)?;
                line!(self, "{target} = {condition} != 0 ? {first} : {second};");
            }
            Operator::LocalGet { local_index } => {
                let target = self.push(self.locals[*local_index as usize])?;
                line!(self, "{target} = l{local_index};");
            }
            Operator::LocalSet { local_index } => {
                let value = self.pop()?;
                line!(self, "l{local_index} = {value};");
            }
            Operator::LocalTee { local_index } => {
                let ty = *self.stack.last().context("tee on empty stack")?;
                let value = self.slot(self.stack.len() - 1, ty)?;
                line!(self, "l{local_index} = {value};");
            }
            Operator::GlobalGet { global_index } => {
                let target = self.push(self.module.globals[*global_index as usize].ty)?;
                line!(self, "{target} = g{global_index};");
            }
            Operator::GlobalSet { global_index } => {
                let value = self.pop()?;
                line!(self, "g{global_index} = {value};");
            }
            Operator::I32Const { value } => {
                let target = self.push(ValType::I32)?;
                line!(self, "{target} = unchecked((int){}u);", *value as u32);
            }
            Operator::I64Const { value } => {
                let target = self.push(ValType::I64)?;
                line!(self, "{target} = unchecked((long){}ul);", *value as u64);
            }
            Operator::F32Const { value } => {
                let target = self.push(ValType::F32)?;
                line!(
                    self,
                    "{target} = BitConverter.UInt32BitsToSingle({}u);",
                    value.bits()
                );
            }
            Operator::F64Const { value } => {
                let target = self.push(ValType::F64)?;
                line!(
                    self,
                    "{target} = BitConverter.UInt64BitsToDouble({}ul);",
                    value.bits()
                );
            }
            Operator::MemorySize { .. } => {
                let target = self.push(ValType::I32)?;
                line!(self, "{target} = MemorySize();");
            }
            Operator::MemoryGrow { .. } => {
                let pages = self.pop()?;
                let target = self.push(ValType::I32)?;
                line!(self, "{target} = MemoryGrow({pages});");
            }
            Operator::MemoryCopy { .. } => {
                let arguments = self.pop_many(3)?.join(", ");
                line!(self, "MemoryCopy({arguments});");
            }
            Operator::MemoryFill { .. } => {
                let arguments = self.pop_many(3)?.join(", ");
                line!(self, "MemoryFill({arguments});");
            }
            other => bail!("unsupported WebAssembly instruction: {other:?}"),
        }
        Ok(())
    }
}
