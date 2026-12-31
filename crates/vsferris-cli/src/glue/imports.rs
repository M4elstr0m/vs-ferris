// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! One C# method per binding a mod uses, matching the wasm signature the Rust side declares.

use std::fmt::Write;

use anyhow::{Context, Result, bail, ensure};

use super::delegates::Delegates;
use super::spec::{self, Code, Param, Passing};
use super::types::{self, Ownership};

/// A base-class member some override calls through `this.base()`.
pub struct BaseCall {
    pub kind: String,
    pub member: String,
    pub parameters: Vec<Param>,
    pub result: Code,
    /// The classes Rust names the call on; anything derived from one of them needs the call.
    pub levels: Vec<String>,
}

#[derive(Default)]
pub struct Imports {
    pub methods: String,
    pub base_calls: Vec<BaseCall>,
}

struct Binding<'a> {
    kind: &'a str,
    type_name: &'a str,
    member: &'a str,
    parameters: Vec<Param>,
    result: Code,
    flags: &'a str,
    generics: usize,
    overload: &'a str,
}

impl<'a> Binding<'a> {
    fn parse(text: &'a str) -> Result<Self> {
        let mut fields = text.split('|');
        let mut next = || fields.next().context("a field is missing");
        let kind = next()?;
        let type_name = next()?;
        let member = next()?;
        let parameters = spec::parameters(next()?)?;
        let result = spec::code(next()?)?;
        let flags = next()?;
        let generics = next().map_or(0, |names| names.split(';').count());
        let overload = next().unwrap_or_default();
        Ok(Self {
            kind,
            type_name,
            member,
            parameters,
            result,
            flags,
            generics,
            overload,
        })
    }

    fn is_base(&self) -> bool {
        self.kind.starts_with('B')
    }

    fn has_instance(&self) -> bool {
        self.is_base() || matches!(self.kind, "M" | "G" | "P" | "I" | "J" | "A" | "X")
    }

    fn is_hidden(&self) -> bool {
        !self.is_base() && self.flags.contains('!')
    }

    fn is_struct(&self) -> bool {
        !self.is_base() && self.flags.contains('%')
    }

    fn is_field(&self) -> bool {
        !self.is_base() && self.flags.contains('f')
    }

    fn what(&self) -> String {
        let short = self.type_name.rsplit('.').next().unwrap_or(self.type_name);
        format!("{short}.{}", self.member)
    }
}

#[derive(Default)]
struct Signature {
    parameters: Vec<String>,
}

impl Signature {
    fn add(&mut self, wasm: &str) -> String {
        let name = format!("p{}", self.parameters.len());
        self.parameters.push(format!("{wasm} {name}"));
        name
    }
}

struct Argument {
    /// What the C# call is given.
    value: String,
    /// The same without `ref` or `out`.
    plain: String,
    code: Code,
    /// Where a `ref` or `out` result goes.
    address: Option<String>,
    /// Gives Rust what the call wrote into an array it lent as writable.
    copy_back: Option<String>,
    /// The `BinaryReader` the call is made over, for a `ref BinarySpanReader`.
    reader: Option<String>,
}

pub(super) fn verbatim(name: &str) -> String {
    const KEYWORDS: &[&str] = &[
        "abstract",
        "as",
        "base",
        "bool",
        "break",
        "byte",
        "case",
        "catch",
        "char",
        "checked",
        "class",
        "const",
        "continue",
        "decimal",
        "default",
        "delegate",
        "do",
        "double",
        "else",
        "enum",
        "event",
        "explicit",
        "extern",
        "false",
        "finally",
        "fixed",
        "float",
        "for",
        "foreach",
        "goto",
        "if",
        "implicit",
        "in",
        "int",
        "interface",
        "internal",
        "is",
        "lock",
        "long",
        "namespace",
        "new",
        "null",
        "object",
        "operator",
        "out",
        "override",
        "params",
        "private",
        "protected",
        "public",
        "readonly",
        "ref",
        "return",
        "sbyte",
        "sealed",
        "short",
        "sizeof",
        "stackalloc",
        "static",
        "string",
        "struct",
        "switch",
        "this",
        "throw",
        "true",
        "try",
        "typeof",
        "uint",
        "ulong",
        "unchecked",
        "unsafe",
        "ushort",
        "using",
        "virtual",
        "void",
        "volatile",
        "while",
    ];
    if KEYWORDS.contains(&name) {
        format!("@{name}")
    } else {
        name.to_owned()
    }
}

fn argument(
    index: usize,
    parameter: &Param,
    signature: &mut Signature,
    before: &mut String,
    delegates: &mut Delegates,
    generic: bool,
) -> Result<Argument> {
    let code = &parameter.code;
    let local = format!("a{index}");
    if *code == Code::SpanReader {
        let handle = signature.add("int");
        let value = format!("ref vsfReader{index}");
        return Ok(Argument {
            plain: value.clone(),
            value,
            code: code.clone(),
            address: None,
            copy_back: None,
            reader: Some(format!("(global::System.IO.BinaryReader)Vsf.Get({handle})")),
        });
    }
    if matches!(parameter.passing, Passing::Ref | Passing::Out) {
        let address = signature.add("int");
        let value = if parameter.passing == Passing::Out {
            let _ = writeln!(before, "        {} {local} = default;", types::name(code));
            format!("out {local}")
        } else {
            let read = types::read(code, &address, Ownership::Borrowed);
            let _ = writeln!(before, "        {} {local} = {read};", types::name(code));
            format!("ref {local}")
        };
        return Ok(Argument {
            value,
            plain: local,
            code: code.clone(),
            address: Some(address),
            copy_back: None,
            reader: None,
        });
    }

    let mut copy_back = None;

    let value = match code {
        Code::Text => {
            let (pointer, length) = (signature.add("int"), signature.add("int"));
            format!("Vsf.Str({pointer}, {length})")
        }
        Code::Array(element) => {
            let (pointer, length) = (signature.add("int"), signature.add("int"));
            if **element == Code::Text {
                format!("Vsf.Strings({pointer}, {length})")
            } else {
                let read = match element.as_ref() {
                    Code::Scalar('c') => format!("Vsf.Chars({pointer}, {length})"),
                    _ => format!(
                        "Vsf.ReadArray<{}>({pointer}, {length})",
                        types::name(element)
                    ),
                };
                let _ = writeln!(before, "        var {local} = {read};");
                copy_back = Some(format!("Vsf.CopyBack({local}, {pointer}, {length});"));
                local.clone()
            }
        }
        Code::Vector(name) => {
            let present = signature.add("int");
            let component = match types::vector_kind(name) {
                "Vec3d" => "double",
                "Vec3f" => "float",
                _ => "int",
            };
            let count = if types::vector_kind(name) == "BlockPos" {
                4
            } else {
                3
            };
            let components: Vec<String> = (0..count)
                .map(|i| signature.add(if i == 3 { "int" } else { component }))
                .collect();
            format!(
                "({present} != 0 ? new {name}({}) : null)",
                components.join(", ")
            )
        }
        Code::Nullable(inner) => {
            let present = signature.add("int");
            let value = signature.add(types::wasm(inner));
            format!(
                "({present} != 0 ? ({})({}) : null)",
                types::name(code),
                types::lift(inner, &value)
            )
        }
        Code::Delegate {
            name,
            parameters,
            result,
        } => {
            let closure = signature.add("int");
            format!("{}({closure})", delegates.get(name, parameters, result))
        }
        Code::Object(name) => {
            let handle = signature.add("int");
            let object = format!("Vsf.Get({handle})");
            if generic {
                object
            } else {
                types::cast(name, &object)
            }
        }
        Code::Generic(_) | Code::Open(_) => {
            let handle = signature.add("int");
            format!("Vsf.Get({handle})")
        }
        Code::TypeToken(_) => {
            let handle = signature.add("int");
            format!("(Type)Vsf.Get({handle})")
        }
        Code::Span { .. } => bail!("a span parameter outside an override"),
        Code::Data => {
            let (pointer, length) = (signature.add("int"), signature.add("int"));
            let bytes = format!("Vsf.ReadArray<byte>({pointer}, {length})");
            format!("new {}({bytes})", types::name(code))
        }
        Code::SpanReader => bail!("a span reader is handled before"),
        Code::Scalar(_) | Code::Enum { .. } | Code::Pointer(_) => {
            let value = signature.add(types::wasm(code));
            types::lift(code, &value)
        }
        Code::Void => bail!("a parameter of type void"),
    };
    Ok(Argument {
        plain: value.clone(),
        value,
        code: code.clone(),
        address: None,
        copy_back,
        reader: None,
    })
}

fn operator(member: &str, values: &[String], result: &Code) -> Result<String> {
    let name = member.strip_prefix("op_").unwrap_or(member);
    let (name, checked) = match name.strip_prefix("Checked") {
        Some(rest) => (rest, true),
        None => (name, false),
    };
    let binary = match name {
        "Addition" => Some("+"),
        "Subtraction" => Some("-"),
        "Multiply" => Some("*"),
        "Division" => Some("/"),
        "Modulus" => Some("%"),
        "BitwiseAnd" => Some("&"),
        "BitwiseOr" => Some("|"),
        "ExclusiveOr" => Some("^"),
        "LeftShift" => Some("<<"),
        "RightShift" => Some(">>"),
        "UnsignedRightShift" => Some(">>>"),
        "Equality" => Some("=="),
        "Inequality" => Some("!="),
        "LessThan" => Some("<"),
        "GreaterThan" => Some(">"),
        "LessThanOrEqual" => Some("<="),
        "GreaterThanOrEqual" => Some(">="),
        _ => None,
    };
    let expression = match (binary, values) {
        (Some(symbol), [left, right]) => format!("({left}) {symbol} ({right})"),
        (None, [value]) => match name {
            "UnaryNegation" => format!("-({value})"),
            "UnaryPlus" => format!("+({value})"),
            "LogicalNot" => format!("!({value})"),
            "OnesComplement" => format!("~({value})"),
            "Implicit" | "Explicit" => format!("({})({value})", types::name(result)),
            "True" => format!("(({value}) ? true : false)"),
            "False" => format!("(({value}) ? false : true)"),
            "Increment" => format!("Vsf.Increment({value})"),
            "Decrement" => format!("Vsf.Decrement({value})"),
            _ => bail!("the operator {member} is not supported"),
        },
        _ => bail!("the operator {member} is not supported"),
    };
    Ok(if checked {
        format!("checked({expression})")
    } else {
        expression
    })
}

// A non-public member is reached through an accessor the runtime resolves by name.
fn accessor(method: &str, binding: &Binding, values: &mut [String]) -> (String, String) {
    let type_name = binding.type_name;
    let by_ref = if binding.is_struct() { "ref " } else { "" };
    let is_static = !binding.has_instance();
    let name = format!("N{method}");
    let mut declared = vec![format!("{by_ref}{type_name} self")];

    let (kind, target, returns) = if binding.is_field() {
        let field = match binding.parameters.first() {
            Some(parameter) => types::name(&parameter.code),
            None => types::name(&binding.result),
        };
        let kind = if is_static { "StaticField" } else { "Field" };
        (kind, binding.member.to_owned(), format!("ref {field}"))
    } else {
        for (i, parameter) in binding.parameters.iter().enumerate() {
            let modifier = match parameter.passing {
                Passing::Value => "",
                Passing::Ref => "ref ",
                Passing::Out => "out ",
                Passing::In => "in ",
            };
            declared.push(format!("{modifier}{} a{i}", types::name(&parameter.code)));
        }
        let target = match binding.kind {
            "G" | "g" => format!("get_{}", binding.member),
            "P" | "p" => format!("set_{}", binding.member),
            "I" => "get_Item".into(),
            "J" => "set_Item".into(),
            _ => binding.member.to_owned(),
        };
        let kind = if is_static { "StaticMethod" } else { "Method" };
        (kind, target, types::name(&binding.result))
    };

    let declaration = format!(
        "    [UnsafeAccessor(UnsafeAccessorKind.{kind}, Name = \"{target}\")]\n    \
         private static extern {returns} {name}({});\n\n",
        declared.join(", ")
    );

    let this = if is_static {
        if binding.is_struct() {
            "ref Unsafe.NullRef<".to_owned() + type_name + ">()"
        } else {
            "null".to_owned()
        }
    } else if binding.is_struct() {
        format!("ref Unsafe.Unbox<{type_name}>(Vsf.Get(p0))")
    } else {
        format!("({type_name})Vsf.Get(p0)")
    };

    let call = if binding.is_field() {
        match values.first() {
            Some(value) => format!("{name}({this}) = {value}"),
            None => format!("{name}({this})"),
        }
    } else {
        let mut arguments = vec![this];
        arguments.extend(values.iter().cloned());
        format!("{name}({})", arguments.join(", "))
    };
    (declaration, call)
}

impl Imports {
    pub fn add(&mut self, method: &str, text: &str, delegates: &mut Delegates) -> Result<()> {
        let binding = Binding::parse(text)?;
        let mut signature = Signature::default();
        let mut before = String::new();
        let generic = binding.generics > 0;

        if binding.has_instance() {
            signature.add("int");
        }
        let type_names: Vec<String> = (0..binding.generics)
            .map(|_| {
                let (pointer, length) = (signature.add("int"), signature.add("int"));
                // A type argument's name is a constant of the module.
                format!("Vsf.Literal({pointer}, {length})")
            })
            .collect();

        // An extension method's receiver is described as its first parameter, and Rust passes it
        // as `self`: the two layouts coincide.
        let arguments = binding
            .parameters
            .iter()
            .enumerate()
            .map(|(i, p)| argument(i, p, &mut signature, &mut before, delegates, generic))
            .collect::<Result<Vec<_>>>()?;

        let call = if generic {
            self.generic(method, &binding, &type_names, &arguments, &mut before)
        } else if binding.kind == "BX" {
            base_generic(&binding, &arguments)
        } else if binding.is_base() {
            self.base_call(&binding, &arguments)
        } else if binding.kind == "A" || binding.kind == "a" {
            return self.subscription(method, &binding, signature, &arguments);
        } else {
            let mut values: Vec<String> = arguments.iter().map(|a| a.value.clone()).collect();
            // Two types may each declare the same conversion, which cast syntax cannot choose between.
            let conversion = matches!(binding.member, "op_Implicit" | "op_Explicit");
            if binding.is_hidden() || conversion {
                let (declaration, call) = accessor(method, &binding, &mut values);
                self.methods.push_str(&declaration);
                call
            } else {
                direct(&binding, &values)?
            }
        };

        let call = arguments
            .iter()
            .enumerate()
            .fold(call, |call, (i, argument)| match &argument.reader {
                Some(source) => types::with_span_reader(source, &format!("vsfReader{i}"), &call),
                None => call,
            });

        let mut after = String::new();
        for argument in &arguments {
            if let Some(copy_back) = &argument.copy_back {
                let _ = writeln!(after, "            {copy_back}");
            }
            if let Some(address) = &argument.address {
                let value = if generic {
                    match &argument.code {
                        Code::Object(_) | Code::Generic(_) => {
                            format!("values[{}]", &argument.plain[1..])
                        }
                        code => format!("({})values[{}]", types::name(code), &argument.plain[1..]),
                    }
                } else {
                    argument.plain.clone()
                };
                let _ = writeln!(
                    after,
                    "            {}",
                    types::write(&argument.code, address, &value)
                );
            }
        }

        let result = &binding.result;
        let (returns, statement) = match result {
            Code::Void => ("void", format!("{call};")),
            Code::Text => ("long", format!("return Vsf.Pack({call});")),
            Code::Vector(_)
            | Code::Array(_)
            | Code::Nullable(_)
            | Code::Span { .. }
            | Code::Data => {
                let address = signature.add("int");
                ("void", types::write(result, &address, &call))
            }
            Code::Object(_) | Code::Generic(_) | Code::Open(_) | Code::Delegate { .. } => {
                ("int", format!("return Vsf.Add({call});"))
            }
            Code::TypeToken(_) | Code::SpanReader => bail!("an unexpected result type"),
            Code::Scalar(_) | Code::Enum { .. } | Code::Pointer(_) => (
                types::wasm(result),
                format!("return {};", types::lower(result, &call)),
            ),
        };

        let fallback = if returns == "void" {
            ""
        } else {
            "\n            return default;"
        };
        let finally = if after.is_empty() {
            String::new()
        } else {
            format!("        finally\n        {{\n{after}        }}\n")
        };
        let _ = write!(
            self.methods,
            "    private {returns} {method}({})\n    {{\n        Together();\n{before}        try\n        {{\n            {statement}\n        }}\n        \
             catch (Exception e)\n        {{\n            Vsf.Threw(\"{}\", e);{fallback}\n        }}\n{finally}    }}\n\n",
            signature.parameters.join(", "),
            binding.what(),
        );
        Ok(())
    }

    fn generic(
        &mut self,
        method: &str,
        binding: &Binding,
        type_names: &[String],
        arguments: &[Argument],
        before: &mut String,
    ) -> String {
        let values: Vec<String> = arguments
            .iter()
            .map(|a| {
                if a.value.starts_with("out ") {
                    "null".to_owned()
                } else {
                    a.plain.clone()
                }
            })
            .collect();
        let _ = writeln!(
            before,
            "        var values = new object[] {{ {} }};",
            values.join(", ")
        );
        let target = if binding.has_instance() {
            "Vsf.Get(p0)"
        } else {
            "null"
        };
        let _ = writeln!(
            self.methods,
            "    private static readonly Vsf.OpenMethod generic_{method} = new(typeof({}), \"{}\", \"{}\");",
            binding.type_name, binding.member, binding.overload
        );
        let call = format!(
            "generic_{method}.Call({target}, new[] {{ {} }}, ref values)",
            type_names.join(", ")
        );
        match &binding.result {
            Code::Object(_) | Code::Generic(_) | Code::Void => call,
            code => format!("({}){call}", types::name(code)),
        }
    }

    fn base_call(&mut self, binding: &Binding, arguments: &[Argument]) -> String {
        let index = self
            .base_calls
            .iter()
            .position(|known| {
                known.kind == binding.kind
                    && known.member == binding.member
                    && known.parameters == binding.parameters
                    && known.result == binding.result
            })
            .unwrap_or_else(|| {
                self.base_calls.push(BaseCall {
                    kind: binding.kind.to_owned(),
                    member: binding.member.to_owned(),
                    parameters: binding.parameters.clone(),
                    result: binding.result.clone(),
                    levels: Vec::new(),
                });
                self.base_calls.len() - 1
            });
        self.base_calls[index]
            .levels
            .push(binding.type_name.to_owned());

        let method = match binding.kind {
            "BG" | "BXG" => "Get",
            "BS" | "BXS" => "Set",
            _ => "Call",
        };
        let values: Vec<&str> = arguments.iter().map(|a| a.value.as_str()).collect();
        format!("((IB{index})Vsf.Get(p0)).{method}({})", values.join(", "))
    }

    fn subscription(
        &mut self,
        method: &str,
        binding: &Binding,
        mut signature: Signature,
        arguments: &[Argument],
    ) -> Result<()> {
        ensure!(arguments.len() == 1, "an event takes one handler");
        let handler = &arguments[0].value;
        let member = verbatim(binding.member);
        let type_name = binding.type_name;
        let (setup, target) = match (binding.kind, binding.is_struct()) {
            ("a", _) => (String::new(), type_name.to_owned()),
            (_, true) => (
                "            var box = Vsf.Get(p0);\n".to_owned(),
                format!("Unsafe.Unbox<{type_name}>(box)"),
            ),
            _ => (
                format!("            var target = ({type_name})Vsf.Get(p0);\n"),
                "target".to_owned(),
            ),
        };
        if signature.parameters.is_empty() {
            signature.add("int");
        }
        let _ = write!(
            self.methods,
            "    private int {method}({})\n    {{\n        Together();\n        try\n        {{\n{setup}            var handler = {handler};\n            \
             {target}.{member} += handler;\n            return Vsf.Add(new Subscription(() => {target}.{member} -= handler));\n        }}\n        \
             catch (Exception e)\n        {{\n            Vsf.Threw(\"{}\", e);\n            return default;\n        }}\n    }}\n\n",
            signature.parameters.join(", "),
            binding.what(),
        );
        Ok(())
    }
}

// The type arguments of a generic `base.` call only arrive at run time.
fn base_generic(binding: &Binding, arguments: &[Argument]) -> String {
    let (types, values): (Vec<&Argument>, Vec<&Argument>) = arguments
        .iter()
        .partition(|a| matches!(a.code, Code::TypeToken(_)));
    let list = |items: Vec<&Argument>| {
        let items: Vec<&str> = items.iter().map(|a| a.value.as_str()).collect();
        items.join(", ")
    };
    let name = binding.member.split('<').next().unwrap_or(binding.member);
    let call = format!(
        "Vsf.CallBase(Vsf.Get(p0), \"{name}\", new Type[] {{ {} }}, new object[] {{ {} }})",
        list(types),
        list(values)
    );
    match &binding.result {
        Code::Object(_) | Code::Open(_) | Code::Void => call,
        code => format!("({}){call}", types::name(code)),
    }
}

fn direct(binding: &Binding, values: &[String]) -> Result<String> {
    let type_name = binding.type_name;
    let target = if !binding.has_instance() {
        type_name.to_owned()
    } else if binding.is_struct() {
        format!("Unsafe.Unbox<{type_name}>(Vsf.Get(p0))")
    } else if type_name == "global::System.Object" {
        "Vsf.Get(p0)".to_owned()
    } else {
        format!("(({type_name})Vsf.Get(p0))")
    };
    let member = verbatim(binding.member);
    let all = values.join(", ");
    Ok(match binding.kind {
        "C" => format!("new {type_name}({all})"),
        "D" => values
            .first()
            .context("a delegate without a closure")?
            .clone(),
        "S" if binding.member.starts_with("op_") => {
            operator(binding.member, values, &binding.result)?
        }
        "M" | "S" => format!("{target}.{member}({all})"),
        "G" | "g" => format!("{target}.{member}"),
        "P" | "p" => {
            let value = values.first().context("a setter without a value")?;
            format!("{target}.{member} = {value}")
        }
        "I" => format!("{target}[{all}]"),
        "J" => {
            let (value, indexes) = values.split_last().context("a setter without a value")?;
            format!("{target}[{}] = {value}", indexes.join(", "))
        }
        other => bail!("unknown kind of binding {other}"),
    })
}
