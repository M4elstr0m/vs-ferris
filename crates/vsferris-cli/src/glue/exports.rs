// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! The public C# class holding what a mod marked `#[vsferris::export]` and `#[vsferris::event]`.

use std::collections::BTreeSet;
use std::fmt::Write;

use anyhow::{Context, Result, bail, ensure};

use super::imports::verbatim;
use super::spec::{self, Code};
use super::types::{self, Ownership};

struct Value {
    code: Code,
    /// A reference that may be null; a value type says so in its code.
    nullable: bool,
}

impl Value {
    fn parse(text: &str) -> Result<Self> {
        let (nullable, text) = match text.strip_prefix('~') {
            Some(text) => (true, text),
            None => (false, text),
        };
        Ok(Self {
            code: spec::code(text)?,
            nullable,
        })
    }

    fn declared(&self) -> String {
        let name = types::name(&self.code);
        if self.nullable {
            format!("{name}?")
        } else {
            name
        }
    }
}

struct Export<'a> {
    name: &'a str,
    docs: &'a str,
    fallible: bool,
    result: Value,
    parameters: Vec<(&'a str, Value)>,
}

impl<'a> Export<'a> {
    fn parse(record: &'a str) -> Result<Self> {
        let mut fields = record.split('\u{1f}');
        let mut next = || fields.next().context("a record of an export ends early");
        let (name, docs, result) = (next()?, next()?, next()?);
        let (fallible, result) = match result.strip_prefix('!') {
            Some(result) => (true, result),
            None => (false, result),
        };
        let result = Value::parse(result)?;
        let mut parameters = Vec::new();
        while let Some(parameter) = fields.next() {
            let code = fields.next().context("a parameter without a type")?;
            parameters.push((parameter, Value::parse(code)?));
        }
        Ok(Self {
            name,
            docs,
            fallible,
            result,
            parameters,
        })
    }
}

// `set_model` is C#'s `SetModel`, and as a parameter `setModel`.
fn pascal(name: &str) -> String {
    name.split('_')
        .flat_map(|word| {
            let mut letters = word.chars();
            letters
                .next()
                .map(|first| first.to_ascii_uppercase())
                .into_iter()
                .chain(letters)
        })
        .collect()
}

fn camel(name: &str) -> String {
    let mut letters = pascal(name).chars().collect::<Vec<_>>();
    if let Some(first) = letters.first_mut() {
        *first = first.to_ascii_lowercase();
    }
    letters.into_iter().collect()
}

/// The name of the class that holds the exports of the mod `id`.
pub fn class_name(id: &str) -> String {
    format!("{}Api", pascal(id))
}

fn documentation(docs: &str) -> String {
    if docs.trim().is_empty() {
        return String::new();
    }
    let lines: String = docs
        .lines()
        .map(|line| {
            let line = line
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            format!("    /// {line}\n")
        })
        .collect();
    format!("    /// <summary>\n{lines}    /// </summary>\n")
}

fn method(id: &str, export: &Export, member: &str) -> String {
    let name = pascal(export.name);
    let mut declarations = Vec::new();
    let mut writes = String::new();
    let mut at = 0;
    for (parameter, value) in &export.parameters {
        let code = &value.code;
        let parameter = verbatim(&camel(parameter));
        declarations.push(format!("{} {parameter}", value.declared()));
        let _ = writeln!(
            writes,
            "                {}",
            types::write(code, &format!("call.Slots + {}", at * 8), &parameter)
        );
        at += types::width(code);
    }
    let returned = &export.result.code;
    let void = *returned == Code::Void;
    let value_at = usize::from(export.fallible) * 8;
    let value = if void {
        String::new()
    } else {
        format!(
            " {}",
            types::read(
                returned,
                &format!("call.Slots + {value_at}"),
                Ownership::Taken
            )
        )
    };
    let answer = if export.fallible {
        format!(
            "                if (Vsf.Slot(call.Slots) != 0) failure = Vsf.TakeString(call.Slots + 8);\n                \
             else return{value};\n"
        )
    } else {
        format!("                return{value};\n")
    };
    let (declared, refused) = if export.fallible {
        (
            "            string failure = null;\n",
            "            throw new global::System.InvalidOperationException(failure);\n",
        )
    } else {
        ("", "")
    };
    let width = types::width(returned) + usize::from(export.fallible);
    let slots = at.max(width).max(1);
    let result = if void {
        "void".to_owned()
    } else {
        export.result.declared()
    };
    let rust = export.name;
    format!(
        "{}    public static {result} {name}({})\n    {{\n        lock (Vsf.Gate)\n        {{\n            \
         var call = Vsf.Begin({slots});\n{declared}            try\n            {{\n{writes}                \
         Vsf.Guest.{member}(call.Slots);\n{answer}            }}\n            \
         catch (global::System.Exception exception)\n            {{\n                \
         Vsf.Fail(call, \"{rust}\", exception);\n                \
         throw new global::System.InvalidOperationException(\"{id}: {rust} failed\", exception);\n            }}\n            \
         finally\n            {{\n                Vsf.End(call);\n            }}\n{refused}        }}\n    }}\n\n",
        documentation(export.docs),
        declarations.join(", "),
    )
}

/// Each event's delegate, its declaration in the class, and what the module calls to raise it.
fn event(id: &str, class: &str, event: &Export, member: Option<&str>) -> (String, String, String) {
    let name = event.name;
    let handler = format!("{name}Handler");
    let declarations: Vec<String> = event
        .parameters
        .iter()
        .map(|(field, value)| format!("{} {}", value.declared(), verbatim(&camel(field))))
        .collect();
    let delegate = format!(
        "#nullable enable\n{}public delegate void {handler}({});\n#nullable disable\n\n",
        documentation(event.docs),
        declarations.join(", ")
    );
    let received: Vec<String> = event
        .parameters
        .iter()
        .enumerate()
        .map(|(index, (_, value))| format!("{} a{index}", value.declared()))
        .collect();
    let passed: Vec<String> = (0..event.parameters.len())
        .map(|index| format!("a{index}"))
        .collect();
    let declaration = format!(
        "{}    public static event {handler}? {name};\n\n    \
         internal static void VsfRaise{name}({})\n    {{\n        var subscribers = {name};\n        \
         if (subscribers == null) return;\n        foreach ({handler} subscriber in subscribers.GetInvocationList())\n        \
         {{\n            try\n            {{\n                subscriber({});\n            }}\n            \
         catch (global::System.Exception exception)\n            {{\n                \
         Vsf.Any?.Logger.Error(\"{{0}}\", $\"[{id}] a subscriber of {name} threw: {{exception}}\");\n            }}\n        \
         }}\n    }}\n\n",
        documentation(event.docs),
        received.join(", "),
        passed.join(", "),
    );
    let mut at = 0;
    let read: Vec<String> = event
        .parameters
        .iter()
        .map(|(_, value)| {
            let read = types::read(&value.code, &format!("a0 + {}", at * 8), Ownership::Taken);
            at += types::width(&value.code);
            read
        })
        .collect();
    let raise = member.map_or_else(String::new, |member| {
        format!(
            "    private void {member}(int a0)\n    {{\n        Together();\n        \
             try {{ {class}.VsfRaise{name}({}); }}\n        \
             catch (global::System.Exception exception) {{ Vsf.Threw(\"{name}\", exception); }}\n    }}\n",
            read.join(", ")
        )
    });
    (delegate, declaration, raise)
}

/// The C# of a mod's public face.
#[derive(Default)]
pub struct Api {
    /// The class and the delegates of its events: nothing for a mod that offers nothing.
    pub public: String,
    /// The members of the guest module that raise the events.
    pub host: String,
}

/// `members` are the module's exports and `fired` the events it raises: what C# calls each, and
/// its name.
pub fn generate(
    id: &str,
    records: &str,
    members: &[(String, &str)],
    fired: &[(String, &str)],
) -> Result<Api> {
    let mut delegates = String::new();
    let mut host = String::new();
    let mut methods = String::new();
    let mut names = BTreeSet::new();
    let class = class_name(id);
    for record in records.split('\u{1e}').filter(|record| !record.is_empty()) {
        let (is_event, record) = match record.strip_prefix('@') {
            Some(record) => (true, record),
            None => (false, record),
        };
        let export = Export::parse(record)?;
        let name = if is_event {
            export.name.to_owned()
        } else {
            pascal(export.name)
        };
        ensure!(
            names.insert(name.clone()) && name != class,
            "two exports or events are both `{name}` to C#: rename `{}`",
            export.name
        );
        if is_event {
            // An event the mod never fires has no import.
            let member = fired
                .iter()
                .find(|(_, fired)| *fired == export.name)
                .map(|(member, _)| member.as_str());
            let (delegate, declaration, raise) = event(id, &class, &export, member);
            delegates.push_str(&delegate);
            methods.push_str(&declaration);
            host.push_str(&raise);
            continue;
        }
        let wanted = format!("x|{}", export.name);
        let Some((member, _)) = members.iter().find(|(_, name)| *name == wanted) else {
            bail!("the module does not offer the exported `{}`", export.name);
        };
        methods.push_str(&method(id, &export, member));
    }
    if methods.is_empty() {
        return Ok(Api::default());
    }
    Ok(Api {
        public: format!(
            "{delegates}#nullable enable\n\
             /// <summary>What the mod {id} offers to other mods.</summary>\n\
             public static class {class}\n{{\n{methods}}}\n#nullable disable\n\n"
        ),
        host,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn members() -> Vec<(String, &'static str)> {
        vec![("export_3".to_owned(), "x|set_model")]
    }

    #[test]
    fn names_are_spelled_as_csharp_does() {
        let record = "set_model\u{1f}Sets it.\u{1f}!z\u{1f}player_uid\u{1f}$\u{1e}";
        let source = generate("crabmodels", record, &members(), &[])
            .unwrap()
            .public;
        assert!(source.contains("public static class CrabmodelsApi"));
        assert!(source.contains("public static bool SetModel(string playerUid)"));
        assert!(source.contains("/// Sets it."));
        assert!(source.contains("Vsf.Guest.export_3(call.Slots);"));
    }

    #[test]
    fn a_keyword_can_be_a_parameter() {
        let record = "set_model\u{1f}\u{1f}v\u{1f}object\u{1f}i\u{1e}";
        let source = generate("a", record, &members(), &[]).unwrap().public;
        assert!(source.contains("public static void SetModel(int @object)"));
    }

    #[test]
    fn what_may_be_null_says_so() {
        let record = "set_model\u{1f}\u{1f}~$\u{1f}player\u{1f}~$\u{1f}depth\u{1f}?i\u{1e}";
        let source = generate("a", record, &members(), &[]).unwrap().public;
        assert!(source.contains("public static string? SetModel(string? player, int? depth)"));
    }

    #[test]
    fn an_event_is_a_csharp_event_the_module_raises() {
        let record = "@CrabAdded\u{1f}A crab.\u{1f}v\u{1f}crab_name\u{1f}$\u{1f}total\u{1f}i\u{1e}";
        let fired = [("ev_CrabAdded".to_owned(), "CrabAdded")];
        let api = generate("rockpool", record, &[], &fired).unwrap();
        assert!(
            api.public
                .contains("public delegate void CrabAddedHandler(string crabName, int total);")
        );
        assert!(
            api.public
                .contains("public static event CrabAddedHandler? CrabAdded;")
        );
        assert!(api.host.contains("private void ev_CrabAdded(int a0)"));
        assert!(api.host.contains(
            "RockpoolApi.VsfRaiseCrabAdded(Vsf.TakeString(a0 + 0), Vsf.SlotInt(a0 + 8));"
        ));
    }

    #[test]
    fn a_mod_without_exports_has_no_class() {
        assert!(generate("a", "", &[], &[]).unwrap().public.is_empty());
    }
}
