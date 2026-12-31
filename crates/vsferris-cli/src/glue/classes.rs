// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! A C# class for every Rust type marked `#[vsferris::class]`, with an override per method.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use anyhow::{Context, Result, bail};

use super::imports::BaseCall;
use super::spec::{self, Code, Param, Passing};
use super::types::{self, Ownership};

#[derive(Default)]
struct Class {
    base: Option<String>,
    ancestors: Vec<String>,
    constructor: Option<(String, Vec<Param>)>,
    interfaces: Vec<String>,
    required: Vec<Required>,
    stubs: BTreeSet<String>,
    overrides: Vec<Override>,
    registered: Option<String>,
    // The exports of `#[derive(Saved)]`.
    save: Option<String>,
    load: Option<String>,
}

impl Class {
    fn derives(&self, kind: &str) -> bool {
        self.base
            .iter()
            .chain(&self.ancestors)
            .any(|level| level.trim_start_matches("global::") == kind)
    }

    fn name_in_game<'a>(&'a self, id: &'a str) -> &'a str {
        self.registered.as_deref().unwrap_or(id)
    }

    // An entity behavior names itself unless the mod says otherwise.
    fn named_by_default(&self, required: &Required) -> bool {
        required.member == "PropertyName" && self.derives(ENTITY_BEHAVIOR)
    }
}

const ENTITY_BEHAVIOR: &str = "Vintagestory.API.Common.Entities.EntityBehavior";

// What the game looks up by name, and how it is told. A block behavior is also a collectible
// behavior, so it comes first.
const REGISTRIES: &[(&str, &str)] = &[
    ("Vintagestory.API.Common.Item", "api.RegisterItemClass"),
    ("Vintagestory.API.Common.Block", "api.RegisterBlockClass"),
    (
        "Vintagestory.API.Common.BlockEntity",
        "api.RegisterBlockEntityClass",
    ),
    (
        "Vintagestory.API.Common.Entities.Entity",
        "api.RegisterEntity",
    ),
    (
        "Vintagestory.API.Common.BlockBehavior",
        "api.RegisterBlockBehaviorClass",
    ),
    (
        "Vintagestory.API.Common.BlockEntityBehavior",
        "api.RegisterBlockEntityBehaviorClass",
    ),
    (
        "Vintagestory.API.Common.CollectibleBehavior",
        "api.RegisterCollectibleBehaviorClass",
    ),
    (ENTITY_BEHAVIOR, "api.RegisterEntityBehaviorClass"),
    (
        "Vintagestory.API.Common.CropBehavior",
        "api.RegisterCropBehavior",
    ),
];

const AI_TASK: &str = "Vintagestory.API.Common.AiTaskBase";

/// An export the game calls on its own: the fields its name carries, and where it is.
struct Hook {
    // The side of an event, or the period of a repeated call in milliseconds.
    when: String,
    class: String,
    name: String,
    export: String,
}

fn hooks(exports: &[(String, &str)], tag: &str) -> Result<Vec<Hook>> {
    exports
        .iter()
        .filter_map(|(export, name)| name.strip_prefix(tag).map(|rest| (export, rest)))
        .map(|(export, rest)| {
            let mut fields = rest.split('|');
            let (Some(when), Some(class), Some(name)) =
                (fields.next(), fields.next(), fields.next())
            else {
                bail!("malformed export {tag}{rest}");
            };
            Ok(Hook {
                when: when.to_owned(),
                class: class.to_owned(),
                name: name.to_owned(),
                export: export.clone(),
            })
        })
        .collect()
}

impl Hook {
    fn label(&self) -> String {
        if self.class.is_empty() {
            self.name.clone()
        } else {
            format!("{}.{}", self.class, self.name)
        }
    }

    /// The mod system holding the method, as a condition that also names it.
    fn system(&self) -> String {
        format!(
            "if (api.ModLoader.GetModSystem<Classes.{}>() is IVsfObject {{ Instance: not 0 }} {})",
            self.class, self.export
        )
    }

    fn call(&self) -> String {
        let Hook { class, export, .. } = self;
        let label = self.label();
        if class.is_empty() {
            format!("        Vsf.Run(\"{label}\", () => Vsf.Guest.{export}());\n")
        } else {
            format!(
                "        {}\n            Vsf.Run(\"{label}\", () => Vsf.Guest.{export}({export}.Instance));\n",
                self.system()
            )
        }
    }

    fn repeated(&self) -> String {
        let Hook {
            when,
            class,
            export,
            ..
        } = self;
        let label = self.label();
        if class.is_empty() {
            format!(
                "        api.Event.RegisterGameTickListener(_ => Vsf.Run(\"{label}\", () => Vsf.Guest.{export}()), {when});\n"
            )
        } else {
            format!(
                "        {}\n            api.Event.RegisterGameTickListener(_ => Vsf.Run(\"{label}\", {export}, \
                 slots => Vsf.Guest.{export}({export}.Instance, slots)), {when});\n",
                self.system()
            )
        }
    }
}

/// The mod system that registers the mod's classes and calls what it declared, if anything.
fn automatic_system(
    classes: &BTreeMap<String, Class>,
    events: &[Hook],
    repeated: &[Hook],
) -> String {
    let mut registrations = String::new();
    let mut behaviors = String::new();
    for (id, class) in classes {
        let name = class.name_in_game(id);
        let call = REGISTRIES
            .iter()
            .find(|(kind, _)| class.derives(kind))
            .map(|(_, call)| format!("{call}(\"{name}\", typeof(Classes.{id}))"))
            .or_else(|| {
                class.derives(AI_TASK).then(|| {
                    format!(
                        "global::Vintagestory.GameContent.AiTaskRegistry.Register<Classes.{id}>(\"{name}\")"
                    )
                })
            });
        if let Some(call) = call {
            // The game keeps one name per entity behavior and ignores a second one, so this
            // waits until the mod has had its own say.
            let into = if class.derives(ENTITY_BEHAVIOR) {
                &mut behaviors
            } else {
                &mut registrations
            };
            let _ = writeln!(into, "        {call};");
        }
    }

    let on = |side: &str| -> String {
        events
            .iter()
            .filter(|event| event.when == side)
            .map(Hook::call)
            .collect()
    };

    // Messages get their channels before anything can send one.
    let (server, client) = (on("register_server"), on("register_client"));
    if !server.is_empty() {
        let _ = write!(
            registrations,
            "        if (api.Side == global::Vintagestory.API.Common.EnumAppSide.Server)\n        {{\n{server}        }}\n        \
             else\n        {{\n{client}        }}\n"
        );
    }

    let mut server = on("server");
    for hook in repeated {
        let in_block_entity = classes
            .get(&hook.class)
            .is_some_and(|class| class.derives(BLOCK_ENTITY));
        if !in_block_entity {
            server.push_str(&hook.repeated());
        }
    }
    for (id, class) in classes {
        if let (true, Some(save), Some(load)) =
            (class.derives(MOD_SYSTEM), &class.save, &class.load)
        {
            let _ = write!(
                server,
                "        if (api.ModLoader.GetModSystem<Classes.{id}>() is IVsfObject {{ Instance: not 0 }} {save})\n            \
                 Vsf.Keep(api, \"{id}\",\n                \
                 tree => Vsf.Run(\"{id} save\", tree, slots => Vsf.Guest.{save}({save}.Instance, slots)),\n                \
                 tree => Vsf.Run(\"{id} load\", tree, slots => Vsf.Guest.{load}({save}.Instance, slots)));\n"
            );
        }
    }

    let mut methods = String::new();
    for (signature, body) in [
        (
            "Start(global::Vintagestory.API.Common.ICoreAPI api)",
            registrations,
        ),
        (
            "AssetsFinalize(global::Vintagestory.API.Common.ICoreAPI api)",
            behaviors,
        ),
        (
            "StartServerSide(global::Vintagestory.API.Server.ICoreServerAPI api)",
            server,
        ),
        (
            "StartClientSide(global::Vintagestory.API.Client.ICoreClientAPI api)",
            on("client"),
        ),
    ] {
        if !body.is_empty() {
            let _ = write!(
                methods,
                "    public override void {signature}\n    {{\n{body}    }}\n\n"
            );
        }
    }

    if methods.is_empty() {
        return String::new();
    }
    // Before the mod's own systems (0.1), so that what they register themselves replaces this.
    format!(
        "public sealed class VsfAuto : global::Vintagestory.API.Common.ModSystem\n{{\n    \
         public override double ExecuteOrder() => 0;\n\n{methods}}}\n\n"
    )
}

/// Something to do after a method of the game's, whether or not the mod overrides it too.
struct After {
    member: &'static str,
    declarations: &'static str,
    arguments: &'static str,
    statements: String,
}

const BLOCK_ENTITY: &str = "Vintagestory.API.Common.BlockEntity";
const MOD_SYSTEM: &str = "Vintagestory.API.Common.ModSystem";

fn afterwards(id: &str, class: &Class, repeated: &[Hook]) -> Result<Vec<After>> {
    let mut after = Vec::new();
    let call = |what: &str, export: &str, tree: &str| {
        format!("Vsf.Run(\"{id} {what}\", {tree}, slots => Vsf.Guest.{export}(instance, slots));")
    };
    if class.derives(BLOCK_ENTITY) {
        let ticks: String = repeated
            .iter()
            .filter(|hook| hook.class == id)
            .map(|hook| {
                format!(
                    "            RegisterGameTickListener(_ => Vsf.Run(\"{}\", this, slots => Vsf.Guest.{}(instance, slots)), {});\n",
                    hook.label(),
                    hook.export,
                    hook.when
                )
            })
            .collect();
        if !ticks.is_empty() {
            after.push(After {
                member: "Initialize",
                declarations: "global::Vintagestory.API.Common.ICoreAPI a0",
                arguments: "a0",
                statements: format!(
                    "if (instance != 0 && a0.Side == global::Vintagestory.API.Common.EnumAppSide.Server)\n        {{\n{ticks}        }}"
                ),
            });
        }
    }
    let (Some(save), Some(load)) = (&class.save, &class.load) else {
        return Ok(after);
    };
    if class.derives(BLOCK_ENTITY) {
        after.push(After {
            member: "ToTreeAttributes",
            declarations: "global::Vintagestory.API.Datastructures.ITreeAttribute a0",
            arguments: "a0",
            statements: format!("if (instance != 0) {}", call("save", save, "a0")),
        });
        after.push(After {
            member: "FromTreeAttributes",
            declarations: "global::Vintagestory.API.Datastructures.ITreeAttribute a0, global::Vintagestory.API.Common.IWorldAccessor a1",
            arguments: "a0, a1",
            statements: format!("if (instance != 0) {}", call("load", load, "a0")),
        });
    } else if class.derives(ENTITY_BEHAVIOR) {
        let tree = format!(
            "entity.Attributes.GetOrAddTreeAttribute(\"{}:{id}\")",
            "vsf"
        );
        after.push(After {
            member: "Initialize",
            declarations: "global::Vintagestory.API.Common.Entities.EntityProperties a0, global::Vintagestory.API.Datastructures.JsonObject a1",
            arguments: "a0, a1",
            statements: format!("if (instance != 0) {}", call("load", load, &tree)),
        });
        after.push(After {
            member: "ToBytes",
            declarations: "bool a0",
            arguments: "a0",
            statements: format!("if (instance != 0 && !a0) {}", call("save", save, &tree)),
        });
    } else if !class.derives(MOD_SYSTEM) {
        bail!(
            "`{id}` derives `Saved`, which only a BlockEntity, an EntityBehavior or a ModSystem can use"
        );
    }
    Ok(after)
}

struct Required {
    rust: String,
    kind: String,
    member: String,
    parameters: Vec<Param>,
    declaring: Option<String>,
    by: String,
}

struct Override {
    export: String,
    kind: String,
    declaring: String,
    member: String,
    parameters: Vec<Param>,
    result: Code,
    access: String,
    with_this: bool,
}

impl Override {
    fn satisfies(&self, required: &Required) -> bool {
        self.kind == required.kind
            && self.member == required.member
            && self.parameters == required.parameters
            && required
                .declaring
                .as_ref()
                .is_none_or(|declaring| *declaring == self.declaring)
    }

    fn explicit(&self) -> bool {
        matches!(self.kind.as_str(), "im" | "ig" | "is")
    }
}

fn entries(class: &mut Class, text: &str, by: &str) -> Result<()> {
    for entry in text.split('\u{1f}').filter(|e| !e.is_empty()) {
        let fields: Vec<&str> = entry.split('\u{1e}').collect();
        match fields.as_slice() {
            ["S", code] => {
                class.stubs.insert((*code).to_owned());
            }
            ["R", rust, kind, member, parameters, rest @ ..] => class.required.push(Required {
                rust: (*rust).to_owned(),
                kind: (*kind).to_owned(),
                member: (*member).to_owned(),
                parameters: spec::parameters(parameters)?,
                declaring: rest.first().map(|d| (*d).to_owned()),
                by: by.to_owned(),
            }),
            _ => bail!("malformed class entry {entry}"),
        }
    }
    Ok(())
}

// What starts the name of an export holding a `#[vsferris::test]`.
const TEST_PREFIX: &str = "t|";

/// The time limit in seconds and the name of the test an export holds, if it holds one.
pub fn test_export(export: &str) -> Option<(u32, &str)> {
    let (limit, name) = export.strip_prefix(TEST_PREFIX)?.split_once('|')?;
    Some((limit.parse().ok()?, name))
}

pub fn names(exports: &[(String, &str)]) -> Result<Vec<String>> {
    Ok(parse(exports)?
        .iter()
        .map(|(id, class)| class.name_in_game(id).to_owned())
        .collect())
}

fn parse(exports: &[(String, &str)]) -> Result<BTreeMap<String, Class>> {
    let mut classes: BTreeMap<String, Class> = BTreeMap::new();
    for (export, name) in exports {
        if !name.contains('|')
            || name.starts_with(TEST_PREFIX)
            || name.starts_with("e|")
            || name.starts_with("r|")
            || name.starts_with("x|")
        {
            continue;
        }
        // Stubs are C# and may contain anything but the separators, so split from the ends.
        let mut head = name.splitn(3, '|');
        let (Some(tag), Some(id), Some(rest)) = (head.next(), head.next(), head.next()) else {
            bail!("malformed export {name}");
        };
        let class = classes.entry(id.to_owned()).or_default();
        match tag {
            "g" => class.registered = Some(rest.to_owned()),
            "s" if rest == "save" => class.save = Some(export.clone()),
            "s" => class.load = Some(export.clone()),
            "n" => {
                let (base, rest) = rest.split_once('|').context("malformed class export")?;
                let (constructor, rest) = rest.split_once('|').context("malformed class export")?;
                let (list, ancestors) = rest.rsplit_once('|').context("malformed class export")?;
                class.base = Some(base.to_owned());
                class.ancestors = ancestors
                    .split(';')
                    .filter(|a| !a.is_empty())
                    .map(str::to_owned)
                    .collect();
                class.constructor = Some((export.clone(), spec::parameters(constructor)?));
                entries(class, list, base)?;
            }
            "i" => {
                let (interface, list) =
                    rest.split_once('|').context("malformed interface export")?;
                class.interfaces.push(interface.to_owned());
                entries(class, list, interface)?;
            }
            "o" => {
                let fields: Vec<&str> = rest.split('|').collect();
                let [kind, declaring, member, parameters, result, access, mode] = fields[..] else {
                    bail!("malformed override export {name}");
                };
                class.overrides.push(Override {
                    export: export.clone(),
                    kind: kind.to_owned(),
                    declaring: declaring.to_owned(),
                    member: member.to_owned(),
                    parameters: spec::parameters(parameters)?,
                    result: spec::code(result)?,
                    access: access.to_owned(),
                    with_this: mode == "with_this",
                });
            }
            _ => bail!("unknown export {name}"),
        }
    }
    Ok(classes)
}

fn check(classes: &BTreeMap<String, Class>) -> Result<()> {
    let mut problems = String::new();
    for (id, class) in classes {
        if reserved(id) {
            let _ = writeln!(problems, "`{id}` is a name vs-ferris uses: rename the type");
        }
        if class.base.is_none() {
            let _ = writeln!(
                problems,
                "`{id}` needs #[vsferris::class] on one of its impl blocks"
            );
        }
        for required in &class.required {
            if !class.overrides.iter().any(|o| o.satisfies(required))
                && !class.named_by_default(required)
            {
                let _ = writeln!(
                    problems,
                    "`{id}` must define `fn {}(&self, ..)`: {} requires it",
                    required.rust,
                    required.by.trim_start_matches("global::")
                );
            }
        }
    }
    if !problems.is_empty() {
        bail!("{}", problems.trim_end());
    }
    Ok(())
}

fn modifier(passing: Passing) -> &'static str {
    match passing {
        Passing::Value => "",
        Passing::Ref => "ref ",
        Passing::Out => "out ",
        Passing::In => "in ",
    }
}

fn declarations(parameters: &[Param]) -> String {
    let list: Vec<String> = parameters
        .iter()
        .enumerate()
        .filter(|(_, p)| !matches!(p.code, Code::TypeToken(_)))
        .map(|(i, p)| format!("{}{} a{i}", modifier(p.passing), types::name(&p.code)))
        .collect();
    list.join(", ")
}

fn arguments(parameters: &[Param]) -> String {
    let list: Vec<String> = parameters
        .iter()
        .enumerate()
        .filter(|(_, p)| !matches!(p.code, Code::TypeToken(_)))
        .map(|(i, p)| {
            let modifier = if p.passing == Passing::In {
                ""
            } else {
                modifier(p.passing)
            };
            format!("{modifier}a{i}")
        })
        .collect();
    list.join(", ")
}

/// The body of one override: into Rust if the object is ready, else what the base class does.
fn body(id: &str, method: &Override, parameters: &[Param], fallback: &str) -> String {
    let mut defaults = String::new();
    let mut writes = String::new();
    let mut reads = String::new();
    let mut guest = format!("Vsf.Guest.{}(instance, call.Slots);", method.export);
    // Slot 0 carries `this`, whether or not the method asks for it.
    let mut at = 1;
    if method.with_this {
        writes.push_str("                        Vsf.PutObject(call.Slots, this);\n");
    }
    for (i, parameter) in parameters.iter().enumerate() {
        let address = format!("call.Slots + {}", at * 8);
        // A property setter's value is C#'s `value`, not a parameter of its own.
        let is_value = matches!(method.kind.as_str(), "s" | "is")
            || (method.kind == "xs" && i + 1 == parameters.len());
        let local = if is_value {
            "value".to_owned()
        } else {
            format!("a{i}")
        };
        if parameter.passing == Passing::Out {
            let _ = writeln!(defaults, "        {local} = default;");
        }
        if parameter.code == Code::SpanReader {
            let reader = format!("vsfReader{i}");
            let lent = format!("{{ Vsf.PutObject({address}, {reader}); {guest} }}");
            guest = types::with_binary_reader(&local, &reader, &lent);
            at += types::width(&parameter.code);
            continue;
        }
        let _ = writeln!(
            writes,
            "                        {}",
            types::write(&parameter.code, &address, &local)
        );
        if let Code::Span {
            writable: true,
            element,
        } = &parameter.code
        {
            let array = types::read(&Code::Array(element.clone()), &address, Ownership::Taken);
            let _ = writeln!(reads, "                        {array}.CopyTo({local});");
        }
        if matches!(parameter.passing, Passing::Ref | Passing::Out) {
            let _ = writeln!(
                reads,
                "                        {local} = {};",
                types::read(&parameter.code, &address, Ownership::Taken)
            );
        }
        at += types::width(&parameter.code);
    }
    let returned = if method.result == Code::Void {
        "return;".to_owned()
    } else {
        format!(
            "return {};",
            types::read(
                &method.result,
                &format!("call.Slots + {}", at * 8),
                Ownership::Taken
            )
        )
    };
    let slots = at + types::width(&method.result);
    format!(
        "{{\n{defaults}        if (instance != 0)\n        {{\n            lock (Vsf.Gate)\n            {{\n                \
         var call = Vsf.Begin({slots});\n                try\n                {{\n{writes}                        \
         {guest}\n{reads}                        {returned}\n                }}\n                \
         catch (global::System.Exception e)\n                {{\n                    Vsf.Fail(call, \"{id}.{}\", e);\n                }}\n                \
         finally\n                {{\n                    Vsf.End(call);\n                }}\n            }}\n        }}\n        \
         {fallback}\n        }}",
        method.member
    )
}

fn method(id: &str, class: &Class, method: &Override, wrapped: bool) -> String {
    let is_abstract = method.explicit() || class.required.iter().any(|r| method.satisfies(r));
    let void = method.result == Code::Void;
    let fallback = match (is_abstract, void) {
        (true, true) => String::new(),
        (true, false) => "return default;".to_owned(),
        (false, true) => format!("base.{}({});", method.member, arguments(&method.parameters)),
        (false, false) => format!(
            "return base.{}({});",
            method.member,
            arguments(&method.parameters)
        ),
    };
    let head = if method.explicit() {
        format!(
            "{} {}.{}",
            types::name(&method.result),
            method.declaring,
            method.member
        )
    } else {
        format!(
            "{} override {} {}",
            method.access,
            types::name(&method.result),
            method.member
        )
    };
    let head = if wrapped {
        format!(
            "private {} Vsf{}",
            types::name(&method.result),
            method.member
        )
    } else {
        head
    };
    format!(
        "    {head}({})\n    {}\n\n",
        declarations(&method.parameters),
        body(id, method, &method.parameters, &fallback)
    )
}

/// A property or indexer, from whichever of its accessors Rust overrides.
fn property(id: &str, class: &Class, accessors: &[&Override]) -> String {
    let first = accessors[0];
    let indexer = first.kind.starts_with('x');
    let getter = accessors.iter().find(|a| a.kind.ends_with('g'));
    let setter = accessors.iter().find(|a| !a.kind.ends_with('g'));
    let indexes: &[Param] = match (indexer, getter, setter) {
        (true, Some(get), _) => &get.parameters,
        (true, None, Some(set)) => &set.parameters[..set.parameters.len() - 1],
        _ => &[],
    };
    let value = match (getter, setter) {
        (Some(get), _) => types::name(&get.result),
        (None, Some(set)) => set
            .parameters
            .last()
            .map(|p| types::name(&p.code))
            .unwrap_or_default(),
        (None, None) => String::new(),
    };
    let (property_access, _) = first
        .access
        .split_once('/')
        .unwrap_or((&first.access, &first.access));
    let target = if indexer {
        format!("base[{}]", arguments(indexes))
    } else {
        format!("base.{}", first.member)
    };

    let part = |accessor: &Override| {
        let get = accessor.kind.ends_with('g');
        let is_abstract =
            accessor.explicit() || class.required.iter().any(|r| accessor.satisfies(r));
        let fallback = match (is_abstract, get) {
            (true, true) => "return default;".to_owned(),
            (true, false) => String::new(),
            (false, true) => format!("return {target};"),
            (false, false) => format!("{target} = value;"),
        };
        let access = accessor
            .access
            .split_once('/')
            .map_or("", |(property, own)| {
                if property == own || accessor.explicit() {
                    ""
                } else {
                    own
                }
            });
        (
            access.to_owned(),
            body(id, accessor, &accessor.parameters, &fallback),
        )
    };

    let mut parts = String::new();
    for (keyword, accessor, other) in [("get", getter, setter), ("set", setter, getter)] {
        if let Some(accessor) = accessor {
            let (access, body) = part(accessor);
            let _ = writeln!(parts, "        {access} {keyword}\n        {body}");
            // C# only allows a narrower accessor beside a wider one, so name both.
            if !access.is_empty() && other.is_none() {
                let forward = if keyword == "set" {
                    format!("        get => {target};")
                } else {
                    format!("        set => {target} = value;")
                };
                let _ = writeln!(parts, "{forward}");
            }
        }
    }

    let name = if indexer {
        format!("this[{}]", declarations(indexes))
    } else {
        first.member.clone()
    };
    let head = if first.explicit() {
        format!("{value} {}.{name}", first.declaring)
    } else {
        format!("{property_access} override {value} {name}")
    };
    format!("    {head}\n    {{\n{parts}    }}\n\n")
}

fn constructor(id: &str, class: &Class) -> Result<String> {
    let (export, parameters) = class
        .constructor
        .as_ref()
        .context("a class without a constructor")?;
    let mut writes = String::new();
    let mut reads = Vec::new();
    let mut at = 0;
    for (i, parameter) in parameters.iter().enumerate() {
        let _ = writeln!(
            writes,
            "                    {}",
            types::write(
                &parameter.code,
                &format!("call.Slots + {}", at * 8),
                &format!("a{i}")
            )
        );
        reads.push(types::read(
            &parameter.code,
            &format!("slots + {}", at * 8),
            Ownership::Borrowed,
        ));
        at += types::width(&parameter.code);
    }
    let passed = arguments(parameters);
    let base = if passed.is_empty() {
        String::new()
    } else {
        format!(" : base({passed})")
    };
    Ok(format!(
        "    private readonly int instance;\n    [global::System.ThreadStatic] private static int pending;\n\n    \
         int IVsfObject.Instance => instance;\n\n    public {id}({}){base}\n    {{\n        lock (Vsf.Gate)\n        {{\n            \
         // Rust made this object itself when a state is already waiting.\n            \
         if (pending != 0)\n            {{\n                instance = pending;\n                pending = 0;\n                \
         return;\n            }}\n            var call = Vsf.Begin({});\n            try\n            {{\n{writes}                \
         instance = Vsf.Guest.{export}(call.Slots);\n            }}\n            catch (global::System.Exception e)\n            {{\n                \
         Vsf.Fail(call, \"new {id}\", e);\n            }}\n            finally\n            {{\n                Vsf.End(call);\n            \
         }}\n        }}\n    }}\n\n    ~{id}()\n    {{\n        if (instance != 0) Vsf.QueueRelease(false, instance);\n    }}\n\n    \
         internal static object Construct(int state, int slots)\n    {{\n        pending = state;\n        try\n        {{\n            \
         return new {id}({});\n        }}\n        finally\n        {{\n            pending = 0;\n        }}\n    }}\n\n",
        declarations(parameters),
        at.max(1),
        reads.join(", "),
    ))
}

struct BaseInterface {
    declaration: String,
    implementation: String,
}

fn base_interface(index: usize, call: &BaseCall) -> BaseInterface {
    let result = types::name(&call.result);
    let parameters = declarations(&call.parameters);
    let passed = arguments(&call.parameters);
    let member = &call.member;
    let (method, expression) = match call.kind.as_str() {
        "BG" => ("Get", format!("base.{member}")),
        "BS" => ("Set", format!("base.{member} = a0")),
        "BXG" => ("Get", format!("base[{passed}]")),
        "BXS" => {
            let indexes: Vec<String> = (0..call.parameters.len().saturating_sub(1))
                .map(|i| format!("a{i}"))
                .collect();
            (
                "Set",
                format!(
                    "base[{}] = a{}",
                    indexes.join(", "),
                    call.parameters.len().saturating_sub(1)
                ),
            )
        }
        _ => ("Call", format!("base.{member}({passed})")),
    };
    BaseInterface {
        declaration: format!(
            "internal unsafe interface IB{index}\n{{\n    {result} {method}({parameters});\n}}\n\n"
        ),
        implementation: format!("    {result} IB{index}.{method}({parameters}) => {expression};\n"),
    }
}

/// The C# of a mod's classes: the classes themselves, and what the host needs around them.
pub struct Generated {
    pub host: String,
    pub own: String,
}

// Names the code around a mod's classes uses for itself.
fn reserved(id: &str) -> bool {
    matches!(
        id,
        "Vsf" | "IVsfObject" | "GuestModule" | "Delegates" | "Construct"
    ) || id
        .strip_prefix("IB")
        .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()))
}

pub fn generate(exports: &[(String, &str)], base_calls: &[BaseCall]) -> Result<Generated> {
    let classes = parse(exports)?;
    check(&classes)?;
    let repeated = hooks(exports, "r|")?;

    let interfaces: Vec<BaseInterface> = base_calls
        .iter()
        .enumerate()
        .map(|(i, call)| base_interface(i, call))
        .collect();
    let mut source: String = interfaces.iter().map(|i| i.declaration.as_str()).collect();
    let mut own = String::new();
    let mut types_by_id = String::new();
    let mut constructions = String::new();

    for (id, class) in &classes {
        let base = class.base.clone().unwrap_or_default();
        let mut parents = Vec::new();
        if base != "global::System.Object" {
            parents.push(base.clone());
        }
        parents.extend(class.interfaces.iter().cloned());
        parents.push("IVsfObject".to_owned());
        let needed: Vec<usize> = base_calls
            .iter()
            .enumerate()
            .filter(|(_, call)| {
                call.levels
                    .iter()
                    .any(|level| *level == base || class.ancestors.contains(level))
            })
            .map(|(i, _)| i)
            .collect();
        parents.extend(needed.iter().map(|i| format!("IB{i}")));
        let parents = if parents.is_empty() {
            String::new()
        } else {
            format!(" : {}", parents.join(", "))
        };

        let mut members = constructor(id, class)?;
        let after = afterwards(id, class, &repeated)?;
        let mut wrapped = vec![false; after.len()];
        let mut properties: BTreeMap<(String, String, String), Vec<&Override>> = BTreeMap::new();
        for overridden in &class.overrides {
            match overridden.kind.as_str() {
                "m" | "im" => {
                    let wrapper = after.iter().position(|after| {
                        overridden.kind == "m"
                            && overridden.member == after.member
                            && overridden.parameters.len() == after.arguments.split(',').count()
                    });
                    if let Some(at) = wrapper {
                        wrapped[at] = true;
                    }
                    members.push_str(&method(id, class, overridden, wrapper.is_some()));
                }
                _ => {
                    let indexes = match overridden.kind.as_str() {
                        "xg" => format!("{:?}", overridden.parameters),
                        "xs" => format!(
                            "{:?}",
                            &overridden.parameters[..overridden.parameters.len().saturating_sub(1)]
                        ),
                        _ => String::new(),
                    };
                    properties
                        .entry((
                            overridden.declaring.clone(),
                            overridden.member.clone(),
                            indexes,
                        ))
                        .or_default()
                        .push(overridden);
                }
            }
        }
        for (after, wrapped) in after.iter().zip(wrapped) {
            let inner = if wrapped {
                format!("Vsf{}", after.member)
            } else {
                format!("base.{}", after.member)
            };
            let _ = write!(
                members,
                "    public override void {}({})\n    {{\n        {inner}({});\n        {}\n    }}\n\n",
                after.member, after.declarations, after.arguments, after.statements
            );
        }
        for accessors in properties.values() {
            members.push_str(&property(id, class, accessors));
        }
        if class
            .required
            .iter()
            .any(|r| class.named_by_default(r) && !class.overrides.iter().any(|o| o.satisfies(r)))
        {
            let _ = writeln!(
                members,
                "    public override string PropertyName() => \"{}\";\n",
                class.name_in_game(id)
            );
        }
        for stub in &class.stubs {
            let _ = writeln!(members, "    {stub}\n");
        }
        for i in needed {
            members.push_str(&interfaces[i].implementation);
        }

        let _ = write!(
            own,
            "public unsafe class {id}{parents}\n{{\n{members}}}\n\n"
        );
        let _ = writeln!(types_by_id, "        \"{id}\" => typeof(Classes.{id}),");
        let _ = writeln!(
            constructions,
            "        \"{id}\" => Classes.{id}.Construct(state, slots),"
        );
    }

    let _ = write!(
        source,
        "internal static partial class Vsf\n{{\n    public static Type ClassType(string id) => id switch\n    {{\n{types_by_id}        \
         _ => throw new ArgumentException($\"no class {{id}}\"),\n    }};\n\n    \
         public static object Construct(string id, int state, int slots) => id switch\n    {{\n{constructions}        \
         _ => throw new ArgumentException($\"no class {{id}}\"),\n    }};\n}}\n"
    );
    source.push_str(&automatic_system(
        &classes,
        &hooks(exports, "e|")?,
        &repeated,
    ));
    Ok(Generated { host: source, own })
}
