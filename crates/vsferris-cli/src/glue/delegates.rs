// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! C# delegates that run Rust closures.

use std::collections::HashMap;
use std::fmt::Write;

use super::spec::{Code, Param, Passing};
use super::types::{self, Ownership};

#[derive(Default)]
pub struct Delegates {
    known: HashMap<String, usize>,
    source: String,
}

impl Delegates {
    pub fn source(&self) -> &str {
        &self.source
    }

    /// The name of the method turning a closure id into this delegate type.
    pub fn get(&mut self, name: &str, parameters: &[Param], result: &Code) -> String {
        let key = format!("{name} {parameters:?} {result:?}");
        let next = self.known.len();
        let index = *self.known.entry(key).or_insert(next);
        if index == next {
            self.write(index, name, parameters, result);
        }
        format!("Delegates.D{index}")
    }

    fn write(&mut self, index: usize, name: &str, parameters: &[Param], result: &Code) {
        let mut declared = Vec::new();
        let mut defaults = String::new();
        let mut writes = String::new();
        let mut reads = String::new();
        let mut at = 0;
        for (i, parameter) in parameters.iter().enumerate() {
            let modifier = match parameter.passing {
                Passing::Value => "",
                Passing::Ref => "ref ",
                Passing::Out => "out ",
                Passing::In => "in ",
            };
            declared.push(format!("{modifier}{} a{i}", types::name(&parameter.code)));
            let address = format!("call.Slots + {}", at * 8);
            if parameter.passing == Passing::Out {
                let _ = writeln!(defaults, "            a{i} = default;");
            } else {
                let _ = writeln!(
                    writes,
                    "                    {}",
                    types::write(&parameter.code, &address, &format!("a{i}"))
                );
            }
            if matches!(parameter.passing, Passing::Ref | Passing::Out) {
                let _ = writeln!(
                    reads,
                    "                    a{i} = {};",
                    types::read(&parameter.code, &address, Ownership::Taken)
                );
            }
            at += types::width(&parameter.code);
        }
        let returns = *result != Code::Void;
        let returned = if returns {
            format!(
                "                    return {};\n",
                types::read(
                    result,
                    &format!("call.Slots + {}", at * 8),
                    Ownership::Taken
                )
            )
        } else {
            String::new()
        };
        let slots = (at + types::width(result)).max(1);
        let _ = write!(
            self.source,
            "    internal static {name} D{index}(int id)\n    {{\n        var closure = new Closure(id);\n        \
             return ({}) =>\n        {{\n{defaults}            lock (Vsf.Gate)\n            {{\n                \
             var call = Vsf.Begin({slots});\n                try\n                {{\n{writes}                    \
             Vsf.Invoke(closure.Id, call.Slots);\n{reads}{returned}                }}\n                \
             catch (Exception e)\n                {{\n                    Vsf.Fail(call, \"a callback\", e);\n                    \
             return{};\n                }}\n                finally\n                {{\n                    \
             Vsf.End(call);\n                }}\n            }}\n        }};\n    }}\n\n",
            declared.join(", "),
            fallback(result),
        );
    }
}

// What the delegate answers when the Rust closure fails.
fn fallback(result: &Code) -> String {
    match result {
        Code::Void => String::new(),
        // The game reads a command's result without checking that there is one.
        Code::Object(class) if class.ends_with(".TextCommandResult") => {
            format!(" {class}.Error(\"the command failed; see the server log\")")
        }
        _ => " default".to_owned(),
    }
}
