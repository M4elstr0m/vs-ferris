// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

using System.Reflection;
using System.Text;

namespace Bindgen;

// For every type a mod can derive from or implement, a macro that turns a Rust method into the
// export backing one C# override. Each virtual member is generated once, where C# introduces it,
// and a class falls back to its parent's macro for everything it inherits.
internal sealed partial class Emitter
{
    private readonly StringBuilder macros = new();
    private readonly StringBuilder baseCalls = new();
    // What an editor shows for the name inside `#[class(..)]` and `#[implements(..)]`.
    private readonly StringBuilder baseHints = new();
    private readonly StringBuilder interfaceHints = new();
    private readonly List<string> checks = new();
    private readonly StringBuilder checkRust = new();
    private readonly Dictionary<TypeDef, ClassInfo> classes = new();
    private ClassInfo objectClass;
    private readonly SortedSet<string> notDerivable = new(StringComparer.Ordinal);
    private readonly SortedSet<string> notOverridable = new(StringComparer.Ordinal);
    private int checkedClasses;
    private readonly Dictionary<TypeDef, List<TypeDef>> below = new();

    private const char Entry = '\u001f';
    private const char Field = '\u001e';

    // One method or accessor a mod can override.
    private sealed class Member
    {
        public string Kind;
        public TypeDef Owner;
        public Type Declaring;
        public string Name;
        public string Key;
        public List<Param> Parameters = new();
        public Kind Result;
        public bool Abstract;
        public string Access = "public";
        public string Rust;
        public string Doc;
    }

    private sealed class ClassInfo
    {
        public TypeDef Type;
        public ClassInfo Parent;
        public Namer Names;
        public List<Member> Introduced = new();
        // Every virtual slot inherited or introduced, with whether it is still abstract here.
        public Dictionary<string, (Member Member, bool Abstract, string Stub)> Slots = new();
        public bool Checked;
    }

    private static string Slot(MethodInfo method)
    {
        var definition = method.GetBaseDefinition();
        return definition.Module.Name + ":" + definition.MetadataToken;
    }

    private void EmitSubclassing()
    {
        EmitObjectClass();
        var concrete = model.Types.Where(t => !t.External && !t.IsStatic && !t.IsStruct && !t.Clr.IsInterface)
            .OrderBy(Depth).ThenBy(t => t.Path, StringComparer.Ordinal).ToList();
        foreach (var type in concrete)
        {
            for (var parent = type.Base; parent != null; parent = parent.Base)
            {
                if (!below.TryGetValue(parent, out var list)) below[parent] = list = new();
                list.Add(type);
            }
        }
        foreach (var type in concrete) Guard("the subclass macro of " + type.Clr.FullName, () => EmitClass(type));
        foreach (var type in model.Types.Where(t => !t.External && t.Clr.IsInterface))
            Guard("the interface macro of " + type.Clr.FullName, () => EmitInterface(type));
    }

    private static int Depth(TypeDef type)
    {
        var depth = 0;
        for (var current = type.Clr; current != null; current = current.BaseType) depth++;
        return depth;
    }

    private void EmitObjectClass()
    {
        objectClass = new ClassInfo { Names = new Namer(book, ClassScope(typeof(object))) };
        var method = typeof(object).GetMethod("ToString");
        var member = new Member
        {
            Kind = "m",
            Declaring = typeof(object),
            Name = "ToString",
            Key = Slot(method),
            Result = new Kind { Shape = Shape.Str, Clr = typeof(string) },
            Rust = objectClass.Names.Claim("m:ToString()", "to_string"),
        };
        objectClass.Introduced.Add(member);
        objectClass.Slots[member.Key] = (member, false, null);

        var arms = new StringBuilder();
        ClassArms(arms, typeof(object), Array.Empty<Param>(), "", "crate::rt::Object", new List<string>());
        Arm(arms, member);
        WriteMacro("Object", "", arms, "", new[] { member });
        Check("n|C0|global::System.Object|||", "Object");
        Check("o|C0" + Tail(member) + "|with_this", "Object::" + member.Rust);
        CheckRust("Object", null, "global::System.Object", new() { member }, Array.Empty<Param>());
        checkedClasses = 1;
    }

    private static string Access(MethodBase method) => method.IsPublic ? "public" : "protected";

    private static string PropertyAccess(PropertyInfo property) =>
        property.GetGetMethod(true)?.IsPublic == true || property.GetSetMethod(true)?.IsPublic == true ? "public" : "protected";

    private static bool Overridable(MethodBase method) => method.IsPublic || method.IsFamily || method.IsFamilyOrAssembly;

    private static ConstructorInfo ChooseConstructor(Type type)
    {
        var usable = type.GetConstructors(BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic)
            .Where(c => Overridable(c) && Model.Usable(c))
            .OrderBy(Model.IsDeprecated).ToList();
        return usable.FirstOrDefault(c => c.GetParameters().Length == 0)
            ?? usable.Where(c => !Model.IsDeprecated(c)).OrderByDescending(c => c.GetParameters().Length).FirstOrDefault()
            ?? usable.FirstOrDefault();
    }

    private void EmitClass(TypeDef type)
    {
        var info = new ClassInfo { Type = type };
        var parent = type.Base;
        while (parent != null && !classes.ContainsKey(parent)) parent = parent.Base;
        info.Parent = parent == null ? objectClass : classes[parent];
        foreach (var (key, value) in info.Parent.Slots) info.Slots[key] = value;
        classes[type] = info;

        // Levels between this class and its bound parent that have no bindings of their own.
        var levels = new List<Type>();
        for (var current = type.Clr; current != null && current != typeof(object) && current != info.Parent.Type?.Clr; current = current.BaseType)
            levels.Insert(0, current);

        var introduced = new List<Member>();
        var concreted = new List<Member>();
        var record = IsRecord(type.Clr);
        if (!record)
        {
            foreach (var level in levels) Collect(info, level, introduced, concreted);
        }
        info.Names = info.Parent.Names.Copy(ClassScope(type.Clr), introduced.Select(Key).ToHashSet());
        foreach (var descendant in below.GetValueOrDefault(type) ?? new())
            info.Names.Hold(book.Scope(ClassScope(descendant.Clr)));
        foreach (var member in introduced.OrderByDescending(m => m.Abstract).ThenBy(m => m.Parameters.Count))
        {
            member.Rust ??= info.Names.Claim(Key(member), Stem(member), Signature(member.Parameters));
        }
        info.Introduced = introduced.OrderBy(m => m.Rust, StringComparer.Ordinal).ToList();

        var gate = type.Feature == null ? "" : $"#[cfg(feature = \"{type.Feature}\")]\n";
        EmitBaseCalls(type, info, info.Introduced.Where(m => !m.Abstract).Concat(concreted).ToList(), gate);

        var arms = new StringBuilder();
        // A base call to such a member would not compile, so these classes are not offered.
        var forbidden = ForbidsBaseCalls(type.Clr);
        if (forbidden) model.Skipped.Add(new Skip
        {
            Member = type.Clr.FullName + " (subclassing)",
            Reason = "overrides a member the game forbids calling",
            Assembly = type.Clr.Assembly.GetName().Name,
        });
        var constructor = type.Clr.IsSealed || forbidden || record ? null : ChooseConstructor(type.Clr);
        var parameters = constructor == null ? null : Parameters(constructor, type, out _);
        if (parameters != null && parameters.Any(p => p.ByRef || p.Out)) parameters = null;
        if (parameters == null && !type.Clr.IsSealed)
            notDerivable.Add(type.Clr.FullName + (record ? ": a C# record, which only a record can derive from"
                : forbidden ? ": the game forbids calling a member it overrides"
                : constructor == null ? ": no public or protected constructor" : ": its constructor cannot be called from Rust"));
        if (parameters != null)
        {
            var entries = new List<string>();
            foreach (var (member, isAbstract, stub) in info.Slots.Values)
            {
                if (!isAbstract) continue;
                if (member != null)
                    entries.Add(string.Join(Field, "R", member.Rust, member.Kind, member.Name, string.Join(",", member.Parameters.Select(p => p.OverrideCode))));
                else if (stub != null) entries.Add(string.Join(Field, "S", stub));
            }
            if (info.Slots.Values.All(s => !s.Abstract || s.Member != null || s.Stub != null))
            {
                entries.Sort(StringComparer.Ordinal);
                var required = string.Join(Entry, entries);
                var makers = parameters.Select(p => p.Kind.Shape == Shape.Delegate ? Delegate(p.Kind, type.Feature) : null).ToList();
                ClassArms(arms, type.Clr, parameters, required, type.Path, makers);
                AddCheck(info, parameters, required);
                WriteClassHint(info, gate, parameters);
            }
        }
        foreach (var member in info.Introduced) Arm(arms, member);
        var fallback = info.Parent.Type == null ? "Object" : info.Parent.Type.Rust;
        var inherited = new List<Member>();
        for (var level = info.Parent; level != null; level = level.Parent) inherited.AddRange(level.Introduced);
        WriteMacro(type.Rust, gate, arms, fallback, info.Introduced, inherited);

        var parents = new List<string>();
        for (var level = info.Parent; level != null && level != objectClass; level = level.Parent)
            if (level.Introduced.Count > 0) parents.Add($"`{level.Type.Rust}`");
        if (info.Introduced.Count > 0) DocumentOverrides(type, info.Introduced, parents);
    }

    private void Collect(ClassInfo info, Type level, List<Member> introduced, List<Member> concreted)
    {
        var type = info.Type;
        foreach (var method in level.GetMethods(Model.Declared).Where(m => !m.IsStatic && m.IsVirtual && !m.IsSpecialName).OrderBy(m => m.ToString(), StringComparer.Ordinal))
        {
            var definition = method.GetBaseDefinition();
            if (definition.DeclaringType == typeof(object) && method.Name != "ToString") continue;
            if (method.Name == "Finalize" || Model.IsUnusable(method)) continue;
            var key = Slot(method);
            if (info.Slots.TryGetValue(key, out var existing))
            {
                if (method.IsFinal) info.Slots.Remove(key);
                else
                {
                    info.Slots[key] = (existing.Member, method.IsAbstract, existing.Stub);
                    if (existing.Abstract && !method.IsAbstract && existing.Member != null) concreted.Add(existing.Member);
                }
                continue;
            }
            if (method.IsFinal) continue;
            // A narrower return type takes a new slot in the runtime, but it is the same member.
            var narrowed = method.IsDefined(typeof(System.Runtime.CompilerServices.PreserveBaseOverridesAttribute))
                ? Shadowed(info, method) : default;
            if (narrowed.Key != null) info.Slots.Remove(narrowed.Key);
            if (!Overridable(method))
            {
                if (method.IsAbstract) info.Slots[key] = (null, true, null);
                continue;
            }
            var member = Describe(type, method, "m", level, method.Name);
            if (member == null) notOverridable.Add(level.FullName + "." + method.Name + (method.IsGenericMethodDefinition ? " (generic)" : ""));
            if (member != null)
            {
                member.Key = key;
                member.Rust = narrowed.Member?.Rust;
                introduced.Add(member);
            }
            info.Slots[key] = (member, method.IsAbstract, member == null ? Stub(method, null) : null);
        }
        foreach (var property in level.GetProperties(Model.Declared).OrderBy(p => p.Name, StringComparer.Ordinal))
        {
            if (Model.IsUnusable(property)) continue;
            if (property.GetIndexParameters().Length > 0)
            {
                CollectIndexer(info, level, property, introduced, concreted);
                continue;
            }
            foreach (var accessor in new[] { property.GetGetMethod(true), property.GetSetMethod(true) })
            {
                if (accessor == null || accessor.IsStatic || !accessor.IsVirtual) continue;
                var key = Slot(accessor);
                if (info.Slots.TryGetValue(key, out var existing))
                {
                    if (accessor.IsFinal) info.Slots.Remove(key);
                    else
                    {
                        info.Slots[key] = (existing.Member, accessor.IsAbstract, existing.Stub);
                        if (existing.Abstract && !accessor.IsAbstract && existing.Member != null) concreted.Add(existing.Member);
                    }
                    continue;
                }
                if (accessor.IsFinal) continue;
                if (!Overridable(accessor))
                {
                    if (accessor.IsAbstract) info.Slots[key] = (null, true, null);
                    continue;
                }
                var getter = accessor.Name.StartsWith("get_", StringComparison.Ordinal);
                var member = DescribeAccessor(type, property, accessor, getter, getter ? "g" : "s", level);
                if (member != null)
                {
                    member.Key = key;
                    introduced.Add(member);
                }
                info.Slots[key] = (member, accessor.IsAbstract, null);
            }
        }
        foreach (var handled in level.GetEvents(Model.Declared))
        {
            var add = handled.GetAddMethod(true);
            if (add == null || !add.IsVirtual || !add.IsAbstract) continue;
            info.Slots[Slot(add)] = (null, true, $"{Access(add)} override event {Names.CSharp(handled.EventHandlerType)} {handled.Name};");
        }
    }

    private static (string Key, Member Member) Shadowed(ClassInfo info, MethodInfo method)
    {
        var codes = method.GetParameters().Select(p => Names.CSharp(p.ParameterType)).ToList();
        foreach (var (key, slot) in info.Slots)
        {
            if (slot.Member?.Name == method.Name && slot.Member.Kind == "m"
                && slot.Member.Parameters.Select(p => Names.CSharp(p.Kind.Clr)).SequenceEqual(codes))
                return (key, slot.Member);
        }
        return default;
    }

    private static bool IsRecord(Type type) => type.GetMethod("<Clone>$") != null;

    // Overriding or hiding, the forbidden declaration is what `base.X()` would resolve to.
    private static bool ForbidsBaseCalls(Type type)
    {
        static string Signature(MethodInfo method) =>
            method.Name + "(" + string.Join(",", method.GetParameters().Select(p => p.ParameterType.FullName)) + ")";

        for (var current = type; current?.BaseType != null; current = current.BaseType)
        {
            var forbidden = current.GetMethods(Model.Declared)
                .Where(m => !m.IsStatic && Model.IsUnusable(m)).Select(Signature).ToList();
            if (forbidden.Count == 0) continue;
            for (var parent = current.BaseType; parent != null && parent != typeof(object); parent = parent.BaseType)
            {
                if (parent.GetMethods(Model.Declared).Any(m => m.IsVirtual && forbidden.Contains(Signature(m)))) return true;
            }
        }
        return false;
    }

    private void CollectIndexer(ClassInfo info, Type level, PropertyInfo property, List<Member> introduced, List<Member> concreted)
    {
        foreach (var accessor in new[] { property.GetGetMethod(true), property.GetSetMethod(true) })
        {
            if (accessor == null || accessor.IsStatic || !accessor.IsVirtual) continue;
            var key = Slot(accessor);
            if (info.Slots.TryGetValue(key, out var existing))
            {
                if (accessor.IsFinal) info.Slots.Remove(key);
                else
                {
                    info.Slots[key] = (existing.Member, accessor.IsAbstract, existing.Stub);
                    if (existing.Abstract && !accessor.IsAbstract && existing.Member != null) concreted.Add(existing.Member);
                }
                continue;
            }
            if (accessor.IsFinal) continue;
            var kind = accessor.Name.StartsWith("get_", StringComparison.Ordinal) ? "xg" : "xs";
            var member = Overridable(accessor) ? Describe(info.Type, accessor, kind, level, property.Name) : null;
            if (member != null)
            {
                member.Access = PropertyAccess(property) + "/" + member.Access;
                member.Key = key;
                introduced.Add(member);
            }
            info.Slots[key] = (member, accessor.IsAbstract, null);
        }
    }

    private void AddCheck(ClassInfo info, IReadOnlyList<Param> parameters, string required)
    {
        var id = "C" + checkedClasses++;
        // Members introduced by ancestors that could not be instantiated are verified here.
        var members = new List<Member>(info.Introduced);
        for (var current = info.Parent; current != null && current != objectClass && !current.Checked; current = current.Parent)
        {
            members.AddRange(current.Introduced);
            current.Checked = true;
        }
        info.Checked = true;
        members.AddRange(info.Slots.Values.Where(s => s.Abstract && s.Member != null && !members.Contains(s.Member)).Select(s => s.Member));
        members = members.Where(m => info.Slots.TryGetValue(m.Key, out var slot) && slot.Member == m)
            .GroupBy(m => m.Rust).Select(g => g.First()).ToList();

        Check($"n|{id}|{Names.CSharp(info.Type.Clr)}|{string.Join(",", parameters.Select(p => p.Code))}|{required}|{Ancestors(info.Type.Clr)}", info.Type.Rust);
        foreach (var member in members) Check("o|" + id + Tail(member) + "|with_this", $"{info.Type.Rust}::{member.Rust}");
        CheckRust(info.Type.Rust, info.Type, Names.CSharp(info.Type.Clr), members, parameters);
    }

    /// <summary>Rust that overrides each member once, so that every macro arm is type-checked.</summary>
    // Only an editor expands these, so the compile check does it in its place.
    private void CheckOffered(string gate, string macro) =>
        checkRust.Append(gate).Append("const _: () = {\n    #[allow(unused_imports)]\n    use vsferris::prelude::*;\n    vsferris::__vs_").Append(macro).Append("!(@editor []);\n};\n");

    private void CheckRust(string macro, TypeDef type, string csharp, List<Member> members, IReadOnlyList<Param> parameters)
    {
        var gate = type?.Feature == null ? "" : $"#[cfg(feature = \"{type.Feature}\")]\n";
        var name = "Check" + macro;
        var path = type?.Path ?? "crate::rt::Object";
        CheckOffered(gate, macro);
        checkRust.Append(gate).Append("#[derive(Default)]\nstruct ").Append(name).Append(";\n");
        checkRust.Append(gate).Append("#[vsferris::class(").Append(macro).Append(")]\nimpl ").Append(name).Append(" {\n");
        if (parameters.Count > 0)
        {
            checkRust.Append("    fn new(").Append(string.Join(", ", parameters.Select((p, i) => "_a" + i + ": " + Public(CallbackArgument(p)))))
                .Append(") -> Self {\n        Self\n    }\n");
        }
        foreach (var member in members)
        {
            checkRust.Append("    fn ").Append(member.Rust).Append("(&self, this: &").Append(Public(path));
            foreach (var param in member.Parameters) checkRust.Append(", ").Append(param.Name).Append(": ").Append(Public(ParameterType(param)));
            checkRust.Append(')').Append(Public(ResultType(member))).Append(" {\n        unimplemented!()\n    }\n");
        }
        checkRust.Append("}\n\n");
    }

    private static string Public(string type) => type.Replace("crate::", "vsferris::");

    private void EmitInterface(TypeDef type)
    {
        var members = new List<Member>();
        var stubs = new List<string>();
        var interfaces = new[] { type.Clr }.Concat(type.Clr.GetInterfaces().Where(Model.IsPublicType).OrderBy(i => i.FullName, StringComparer.Ordinal));
        foreach (var source in interfaces)
        {
            var explicitName = Names.CSharp(source);
            foreach (var method in source.GetMethods(Model.Declared).Where(m => m.IsAbstract && !m.IsStatic && !m.IsSpecialName).OrderBy(m => m.ToString(), StringComparer.Ordinal))
            {
                if (!method.IsPublic) return;
                var member = Describe(type, method, "im", source, method.Name);
                if (member != null) members.Add(member);
                else
                {
                    var stub = Stub(method, explicitName);
                    if (stub == null) return;
                    stubs.Add(stub);
                }
            }
            foreach (var property in source.GetProperties(Model.Declared).OrderBy(p => p.Name, StringComparer.Ordinal))
            {
                var getter = property.GetGetMethod(true);
                var setter = property.GetSetMethod(true);
                if (!(getter?.IsAbstract == true || setter?.IsAbstract == true)) continue;
                var described = new List<Member>();
                var expressible = property.GetIndexParameters().Length == 0;
                if (expressible && getter != null) described.Add(DescribeAccessor(type, property, getter, true, "ig", source));
                if (expressible && setter != null) described.Add(DescribeAccessor(type, property, setter, false, "is", source));
                if (expressible && described.All(m => m != null)) members.AddRange(described);
                else
                {
                    var indexes = property.GetIndexParameters();
                    var name = indexes.Length > 0
                        ? "this[" + string.Join(", ", indexes.Select(p => Names.CSharp(p.ParameterType) + " " + Names.Verbatim(p.Name))) + "]"
                        : property.Name;
                    stubs.Add($"{Names.CSharp(property.PropertyType)} {explicitName}.{name} {{ {(getter != null ? "get => default; " : "")}{(setter != null ? "set { } " : "")}}}");
                }
            }
            foreach (var handled in source.GetEvents(Model.Declared))
            {
                if (handled.GetAddMethod(true)?.IsAbstract != true) continue;
                stubs.Add($"event {Names.CSharp(handled.EventHandlerType)} {explicitName}.{handled.Name} {{ add {{ }} remove {{ }} }}");
            }
        }

        var names = new Namer(book, "interface:" + Keys.Scope(type.Clr), members.Select(Key).ToHashSet());
        foreach (var member in members.OrderBy(m => m.Parameters.Count))
            member.Rust = names.Claim(Key(member), Stem(member), Signature(member.Parameters));
        members = members.OrderBy(m => m.Rust, StringComparer.Ordinal).ToList();

        var gate = type.Feature == null ? "" : $"#[cfg(feature = \"{type.Feature}\")]\n";
        var entries = members.Select(m => string.Join(Field, "R", m.Rust, m.Kind, m.Name, string.Join(",", m.Parameters.Select(p => p.Code)), Names.CSharp(m.Declaring)))
            .Concat(stubs.Select(s => string.Join(Field, "S", s))).ToList();
        entries.Sort(StringComparer.Ordinal);
        var marker = $"|{Names.CSharp(type.Clr)}|{string.Join(Entry, entries)}";

        var arms = new StringBuilder();
        arms.Append("    (@implements $t:ty, $id:literal) => {\n        const _: () = {\n");
        arms.Append("            #[unsafe(export_name = concat!(\"i|\", $id, ").Append(Quote(marker)).Append("))]\n");
        arms.Append("            extern \"C\" fn shim() {}\n        };\n    };\n");
        foreach (var member in members) Arm(arms, member);
        WriteMacro(type.Rust, gate, arms, null, members);

        var id = "C" + checkedClasses++;
        checks.Add($"n|{id}|global::System.Object|||");
        Check($"i|{id}|{Names.CSharp(type.Clr)}|{string.Join(Entry, entries)}", type.Rust);
        foreach (var member in members) Check("o|" + id + Tail(member) + "|with_this", $"{type.Rust}::{member.Rust}");

        CheckOffered(gate, type.Rust);
        checkRust.Append(gate).Append("#[derive(Default)]\nstruct Check").Append(type.Rust).Append(";\n");
        checkRust.Append(gate).Append("#[vsferris::class]\nimpl Check").Append(type.Rust).Append(" {}\n");
        checkRust.Append(gate).Append("#[vsferris::implements(").Append(type.Rust).Append(")]\nimpl Check").Append(type.Rust).Append(" {\n");
        foreach (var member in members)
        {
            checkRust.Append("    fn ").Append(member.Rust).Append("(&self, this: &").Append(Public(type.Path));
            foreach (var param in member.Parameters) checkRust.Append(", ").Append(param.Name).Append(": ").Append(Public(ParameterType(param)));
            checkRust.Append(')').Append(Public(ResultType(member))).Append(" {\n        unimplemented!()\n    }\n");
        }
        checkRust.Append("}\n\n");

        if (members.Count > 0) DocumentOverrides(type, members, new List<string>());
        WriteInterfaceHint(type, gate, members);
    }

    private void WriteClassHint(ClassInfo info, string gate, IReadOnlyList<Param> constructor)
    {
        var name = info.Type.Rust;
        var text = new StringBuilder($"# `#[vsferris::class({name})]`\n\n{About(info.Type)}\n\n");
        text.Append("## What you can write in the `impl` block\n\n");
        text.Append($"Take only the parameters you use, by these names. Declare `this: &{name}` after `&self` for the game's object; `this.base().method(..)` calls what you override. Methods of your own are marked `#[helper]` or go in a plain `impl`. Typing `fn` and the start of a name offers the methods below.\n\n");
        if (name == "ModSystem")
            text.Append("Methods marked `#[vsferris::on(..)]`, `#[command(..)]`, `#[every(..)]` or `#[on_message]` work here too.\n\n");
        if (name == "BlockEntity") text.Append("Methods marked `#[every(..)]` run while the block is loaded.\n\n");
        if (constructor.Count > 0)
        {
            var taken = string.Join(", ", constructor.Select(p => $"{p.Name}: {Short(ParameterType(p))}"));
            text.Append($"The game makes one with `({taken})`: take them in `fn new(..) -> Self`, or derive `Default`.\n\n");
        }

        // Members of the class and of every class above it that can still be overridden. The
        // classes of the game's content are thousands, so what they inherit is only named there:
        // repeating every description would weigh more than the editor should hold.
        var brief = info.Type.Clr.Assembly.GetName().Name != "VintagestoryAPI";
        var written = new HashSet<string>();
        for (var level = info; level != null && level != objectClass; level = level.Parent)
        {
            var members = level.Introduced
                .Where(m => info.Slots.TryGetValue(m.Key, out var slot) && slot.Member == m && written.Add(m.Rust))
                .OrderByDescending(m => info.Slots[m.Key].Abstract).ThenBy(m => m.Rust, StringComparer.Ordinal).ToList();
            if (members.Count == 0) continue;
            if (level != info) text.Append($"## From `{level.Type.Rust}`\n\n");
            if (brief && level != info)
                text.Append($"Hover `{level.Type.Rust}` in `class(..)` for what they do: ")
                    .Append(string.Join(", ", members.Select(m => $"`{m.Rust}`"))).Append(".\n");
            else
                foreach (var member in members) Describe(text, member, info.Slots[member.Key].Abstract);
            text.Append('\n');
        }

        WriteHint(baseHints, gate, name, text.ToString());
    }

    private void WriteInterfaceHint(TypeDef type, string gate, List<Member> members)
    {
        var text = new StringBuilder($"# `#[vsferris::implements({type.Rust})]`\n\n{About(type)}\n\n");
        text.Append($"## What you can write in the `impl` block\n\nTake only the parameters you use, by these names. The type also needs `#[vsferris::class]`. Typing `fn` and the start of a name offers the methods below.\n\n");
        foreach (var member in members) Describe(text, member, false);
        WriteHint(interfaceHints, gate, type.Rust, text.ToString());
    }

    private void Describe(StringBuilder text, Member member, bool required)
    {
        var parameters = string.Concat(member.Parameters.Select(p => $", {p.Name}: {Short(ParameterType(p))}"));
        text.Append($"- `fn {member.Rust}(&self{parameters}){Short(ResultType(member))}`");
        if (required) text.Append(" (required)");
        var says = FirstSentence(member.Doc);
        if (says.Length > 0) text.Append("  \n  ").Append(says);
        text.Append('\n');
    }

    private static string About(TypeDef type) => FirstSentence(type.Docs.Type(type.Clr));

    // Empty when the game says nothing, which the generated text shows by naming the member only.
    private static string FirstSentence(string doc)
    {
        if (string.IsNullOrEmpty(doc)) return "";
        var paragraph = doc.Split("\n\n")[0].Replace('\n', ' ').Trim();
        if (System.Text.RegularExpressions.Regex.IsMatch(paragraph, "^`[^` ]+`\\.$") || paragraph.StartsWith('#')) return "";
        var end = System.Text.RegularExpressions.Regex.Match(paragraph, "(?<!e\\.g|i\\.e)\\.\\s+(?=[A-Z])");
        return end.Success ? paragraph[..(end.Index + 1)] : paragraph;
    }

    private static void WriteHint(StringBuilder hints, string gate, string name, string text)
    {
        hints.Append(gate);
        foreach (var line in text.TrimEnd().Split('\n')) hints.Append("///").Append(line.Length > 0 ? " " : "").Append(line).Append('\n');
        // The closing brace on its own line is where a generated file may be cut.
        hints.Append("pub struct ").Append(name).Append(" {\n}\n\n");
    }

    private void DocumentOverrides(TypeDef type, List<Member> members, List<string> parents)
    {
        var attribute = type.Clr.IsInterface ? "implements" : "class";
        var text = new StringBuilder("///\n/// # Overridable in Rust\n///\n");
        var inherited = parents.Count == 0 ? ""
            : $", as can those of {string.Join(", ", parents)} (hover the name inside `class(..)` in an editor for the whole list)";
        text.Append($"/// With `#[vsferris::{attribute}({type.Rust})]` these can be written{inherited}. Take the parameters you use, by these names:\n///\n/// ```text\n");
        foreach (var member in members)
        {
            text.Append("/// fn ").Append(member.Rust).Append("(&self, this: &").Append(type.Rust);
            foreach (var param in member.Parameters) text.Append(", ").Append(param.Name).Append(": ").Append(Short(ParameterType(param)));
            text.Append(')').Append(Short(ResultType(member))).Append('\n');
        }
        text.Append("/// ```\n");
        var existing = code[type].ToString();
        var at = existing.IndexOf("#[", StringComparison.Ordinal);
        code[type].Insert(at, text.ToString());
    }

    private static string Short(string type) =>
        System.Text.RegularExpressions.Regex.Replace(type, "crate::(?:[a-z0-9_]+::)*", "");

    // `makers` names, for each delegate parameter, the function turning a closure into it.
    private static void ClassArms(StringBuilder arms, Type clr, IReadOnlyList<Param> parameters, string entries, string path, List<string> makers)
    {
        var codes = string.Join(",", parameters.Select(p => p.Code));
        var types = parameters.Select(p => Macro(CallbackArgument(p))).ToList();
        var export = $"|{Names.CSharp(clr)}|{codes}|{entries}|{Ancestors(clr)}";
        var width = Math.Max(1, parameters.Sum(p => p.Kind.Width));
        var arguments = string.Concat(types.Select((t, i) => $", a{i}: {(makers[i] == null ? t : Macro(ClosureBound(parameters[i].Kind)))}"));

        foreach (var (arm, create) in new[] { ("@class", "<$t>::new"), ("@class_default", "") })
        {
            arms.Append("    (").Append(arm).Append(" $t:ty, $id:literal) => {\n        const _: () = {\n");
            arms.Append("            #[unsafe(export_name = concat!(\"n|\", $id, ").Append(Quote(export)).Append("))]\n");
            arms.Append("            extern \"C\" fn shim(slots: *const u64) -> u32 {\n                let _ = slots;\n                unsafe {\n");
            var index = 0;
            for (var i = 0; i < parameters.Count; i++)
            {
                if (create.Length > 0)
                    arms.Append("                    let a").Append(i).Append(" = <").Append(types[i]).Append(" as $crate::rt::Slot>::load(slots.add(").Append(index).Append("));\n");
                index += parameters[i].Kind.Width;
            }
            var state = create.Length > 0
                ? $"{create}({string.Join(", ", parameters.Select((_, i) => "a" + i))})"
                : "<$t as ::core::default::Default>::default()";
            arms.Append("                    $crate::rt::create(").Append(state).Append(")\n                }\n            }\n        };\n");
            arms.Append("        impl $t {\n            /// Creates the C# object around existing state.\n            #[allow(dead_code)]\n");
            arms.Append("            fn instantiate(self").Append(arguments).Append(") -> ").Append(Macro(path)).Append(" {\n");
            arms.Append("                let mut slots = [0u64; ").Append(width).Append("];\n                let _ = &mut slots;\n");
            for (var i = 0; i < parameters.Count; i++)
            {
                if (makers[i] != null)
                    arms.Append("                let a").Append(i).Append(" = Some($crate::delegates::").Append(makers[i]).Append("(a").Append(i).Append("));\n");
            }
            index = 0;
            for (var i = 0; i < parameters.Count; i++)
            {
                arms.Append("                unsafe { $crate::rt::Slot::lend(&a").Append(i).Append(", slots.as_mut_ptr().add(").Append(index).Append(")) };\n");
                index += parameters[i].Kind.Width;
            }
            arms.Append("                $crate::rt::instantiate(self, $id, &slots)\n            }\n        }\n    };\n");
        }
    }

    private static string Ancestors(Type type)
    {
        var names = new List<string>();
        for (var current = type.BaseType; current != null && current != typeof(object); current = current.BaseType)
            names.Add(Names.CSharp(current));
        return string.Join(';', names);
    }

    // An unknown name falls off the end of the chain silently; `@overrides` is what reports it.
    private void WriteMacro(string name, string gate, StringBuilder arms, string fallback, IReadOnlyList<Member> members,
        IReadOnlyList<Member> inherited = null)
    {
        var parent = string.IsNullOrEmpty(fallback) ? "::core::option::Option::None" : $"::core::option::Option::Some(&$crate::__vs_{fallback}!(@overrides))";
        macros.Append(gate).Append("#[doc(hidden)]\n#[macro_export]\nmacro_rules! __vs_").Append(name).Append(" {\n");
        macros.Append(arms);
        macros.Append("    (@overrides) => {\n        $crate::rt::Overrides {\n            class: ").Append(Quote(name))
            .Append(",\n            names: &[").Append(string.Join(", ", members.Select(m => Quote(m.Rust)))).Append("],\n            parent: ")
            .Append(parent).Append(",\n        }\n    };\n");
        macros.Append(string.IsNullOrEmpty(fallback)
            ? "    (@fn $($rest:tt)*) => {};\n"
            : $"    (@fn $($rest:tt)*) => {{\n        $crate::__vs_{fallback}!(@fn $($rest)*);\n    }};\n");
        // A member declared again would be in the trait twice, so such a class writes the whole list
        // itself, its own first.
        var again = inherited != null && inherited.Any(i => members.Any(m => m.Rust == i.Rust));
        OfferedArm(again ? null : fallback, again ? members.Concat(inherited).ToList() : members);
        macros.Append("}\n\n");
    }

    // What an editor offers while a method is being written: a trait of every method, which each
    // class adds its own to before handing on to its parent. The compiler never expands it.
    private void OfferedArm(string fallback, IReadOnlyList<Member> members)
    {
        var offered = new StringBuilder("$($items)*");
        foreach (var member in members.DistinctBy(m => m.Rust))
        {
            offered.Append("\n            ");
            if (!string.IsNullOrEmpty(member.Doc)) offered.Append("#[doc = ").Append(Quote(member.Doc)).Append("] ");
            offered.Append("fn ").Append(member.Rust).Append("(&self");
            foreach (var param in member.Parameters)
                offered.Append(", ").Append(param.Name).Append(": ").Append(Typed(ParameterType(param)));
            offered.Append(')').Append(Typed(ResultType(member))).Append(" { loop {} }");
        }
        macros.Append("    (@editor [$($items:tt)*]) => {\n        ");
        if (string.IsNullOrEmpty(fallback))
            macros.Append("#[allow(dead_code, unused_variables)]\n        trait __VsOverridable {\n            ")
                .Append(offered).Append("\n        }\n");
        else
            macros.Append($"$crate::__vs_{fallback}!(@editor [").Append(offered).Append("]);\n");
        macros.Append("    };\n");
    }

    // An editor writes a bare name as it stands and a path in full, so what the prelude brings in
    // goes by its name.
    private string Typed(string type) => System.Text.RegularExpressions.Regex.Replace(type, "crate::[A-Za-z0-9_:]+",
        path => Prelude.Contains(path.Value) ? Short(path.Value) : Macro(path.Value));

    private static string Macro(string type) => type.Replace("crate::", "$crate::");

    private static string ClassScope(Type type) => "class:" + Keys.Scope(type);

    private static string Key(Member member) =>
        $"{member.Kind}:{member.Name}({string.Join(",", member.Parameters.Select(p => (p.ByRef || p.Out ? "&" : "") + p.Kind.Clr))})";

    private string Stem(Member member)
    {
        if (member.Kind is "xg" or "xs") return member.Kind == "xg" ? "get_at" : "set_at";
        var name = member.Kind is "g" or "s"
            ? Naming.Member(member.Name)
            : Naming.Method(member.Declaring, member.Name.Split('<')[0], family);
        return member.Kind is "s" or "is" ? "set_" + name : name;
    }

    private Member Describe(TypeDef type, MethodInfo method, string kind, Type declaring, string name)
    {
        if (method.ReturnType.IsByRef) return null;
        if (method.IsGenericMethodDefinition) return DescribeGeneric(type, method, kind, declaring, name);
        var parameters = Parameters(method, type, out _);
        if (parameters == null || parameters.Any(p => p.Kind.Shape == Shape.Generic || (p.Kind.Span && (kind != "m" || p.Kind.Shape != Shape.Array || p.ByRef || p.Out)))) return null;
        var result = model.Classify(method.ReturnType, type, out _);
        if (result == null || result.Span || result.Shape == Shape.Generic) return null;
        if (result.Shape == Shape.Delegate) result = new Kind { Shape = Shape.Object, Clr = method.ReturnType };
        foreach (var param in parameters)
        {
            if (param.Kind.Shape == Shape.Delegate) param.Kind = new Kind { Shape = Shape.Object, Clr = param.Kind.Clr };
        }
        return new Member
        {
            Kind = kind,
            Owner = type,
            Declaring = declaring,
            Name = name,
            Parameters = parameters,
            Result = result,
            Abstract = method.IsAbstract,
            Access = Access(method),
            Doc = type.Docs.Member(method),
        };
    }

    // Rust receives the chosen types as values, and whatever mentions them as plain objects.
    private Member DescribeGeneric(TypeDef type, MethodInfo method, string kind, Type declaring, string name)
    {
        if (method.GetParameters().Any(p => p.ParameterType.IsByRef)) return null;
        var generics = method.GetGenericArguments();
        var used = new HashSet<string> { "this", "value" };
        var parameters = generics.Select(g => new Param
        {
            Name = Claim("type_" + Naming.Member(g.Name)),
            Kind = new Kind { Shape = Shape.Object, Clr = typeof(Type), Open = "t{" + g.Name + "}" },
        }).ToList();
        foreach (var info in method.GetParameters())
        {
            var param = info.ParameterType.ContainsGenericParameters
                ? new Param { Kind = Open(info.ParameterType) }
                : model.Parameter(info, type, out _);
            if (param == null || param.Kind.Span) return null;
            if (param.Kind.Shape == Shape.Delegate) param.Kind = new Kind { Shape = Shape.Object, Clr = param.Kind.Clr };
            param.Name = Claim(Names.Identifier(Naming.Member(info.Name ?? "value")));
            parameters.Add(param);
        }
        var result = method.ReturnType.ContainsGenericParameters ? Open(method.ReturnType) : model.Classify(method.ReturnType, type, out _);
        if (result == null || result.Span) return null;
        if (result.Shape == Shape.Delegate) result = new Kind { Shape = Shape.Object, Clr = method.ReturnType };
        return new Member
        {
            Kind = kind,
            Owner = type,
            Declaring = declaring,
            Name = name + "<" + string.Join(",", generics.Select(g => g.Name)) + ">",
            Parameters = parameters,
            Result = result,
            Abstract = method.IsAbstract,
            Access = Access(method),
            Doc = type.Docs.Member(method),
        };

        static Kind Open(Type open) => new() { Shape = Shape.Object, Clr = typeof(object), Open = "x{" + Names.CSharp(open) + "}" };

        string Claim(string wanted)
        {
            while (!used.Add(wanted)) wanted += "_";
            return wanted;
        }
    }

    private Member DescribeAccessor(TypeDef type, PropertyInfo property, MethodInfo accessor, bool getter, string kind, Type declaring)
    {
        var value = model.Classify(property.PropertyType, type, out _);
        if (value == null || value.Span || value.Shape == Shape.Generic || property.PropertyType.IsByRef) return null;
        if (value.Shape == Shape.Delegate) value = new Kind { Shape = Shape.Object, Clr = property.PropertyType };
        return new Member
        {
            Kind = kind,
            Owner = type,
            Declaring = declaring,
            Name = property.Name,
            Parameters = getter ? new() : new() { new Param { Name = "value_", Kind = value } },
            Result = getter ? value : new Kind { Shape = Shape.Void, Clr = typeof(void) },
            Abstract = accessor.IsAbstract,
            Access = PropertyAccess(property) + "/" + Access(accessor),
            Doc = type.Docs.Member(property),
        };
    }

    // A C# member with an empty body, for abstract members that cannot be expressed in Rust.
    private static string Stub(MethodInfo method, string explicitInterface)
    {
        var parameters = method.GetParameters();
        if (method.ReturnType.IsPointer || method.ReturnType.IsByRef || parameters.Any(p => p.ParameterType.IsPointer)) return null;
        var returns = method.ReturnType == typeof(void) ? "void" : Names.CSharp(method.ReturnType);
        var list = string.Join(", ", parameters.Select((p, i) =>
            (p.ParameterType.IsByRef ? p.IsOut ? "out " : p.IsIn ? "in " : "ref " : "") + Names.CSharp(p.ParameterType) + " a" + i));
        var generics = method.IsGenericMethodDefinition ? "<" + string.Join(",", method.GetGenericArguments().Select(g => g.Name)) + ">" : "";
        var outs = string.Concat(parameters.Select((p, i) => p.IsOut && p.ParameterType.IsByRef ? $"a{i} = default; " : ""));
        var body = method.ReturnType == typeof(void) ? $"{{ {outs}}}" : $"{{ {outs}return default; }}";
        var head = explicitInterface == null
            ? $"{Access(method)} override {returns} {method.Name}{generics}({list})"
            : $"{returns} {explicitInterface}.{method.Name}{generics}({list})";
        return head + " " + body;
    }

    // A generic method always has its types.
    private static string CallbackArgument(Param param) =>
        Types.Owned(param.Kind, Types.IsService(param.Kind.Clr) || param.Kind.Open?.StartsWith('t') == true);

    private static string ParameterType(Param param) =>
        (param.ByRef || param.Out || param.Kind.WritableSpan ? "&mut " : "") + CallbackArgument(param);

    // The game takes null here to mean that no key toggles the dialog.
    private static string Returned(Member member) => member.Name == "ToggleKeyCombinationCode"
        ? "Option<String>"
        : Types.Owned(member.Result, Types.IsService(member.Result.Clr));

    private static string ResultType(Member member) =>
        member.Result.Shape == Shape.Void ? "" : " -> " + Returned(member);

    private void Check(string export, string rust)
    {
        checks.Add(export);
        Name(export, rust);
    }

    private static string Tail(Member member)
    {
        var codes = string.Join(",", member.Parameters.Select(p => p.OverrideCode));
        return $"|{member.Kind}|{Names.CSharp(member.Declaring)}|{member.Name}|{codes}|{member.Result.Code}|{member.Access}";
    }

    private void EmitBaseCalls(TypeDef type, ClassInfo info, List<Member> members, string gate)
    {
        var parent = info.Parent.Type?.Path ?? "crate::rt::Object";
        baseCalls.Append(gate).Append("impl crate::rt::HasBase for ").Append(type.Path)
            .Append(" {\n    type Parent = ").Append(parent).Append(";\n}\n\n");
        if (members.Count == 0) return;
        baseCalls.Append(gate).Append("impl crate::rt::Base<").Append(type.Path).Append("> {\n");
        var used = new HashSet<string>();
        foreach (var member in members)
        {
            if (used.Add(member.Rust)) BaseMethod(baseCalls, member, type);
        }
        baseCalls.Append("}\n\n");
    }

    private void BaseMethod(StringBuilder text, Member member, TypeDef type)
    {
        var lowering = new Lowering();
        lowering.Self("crate::rt::raw(&self.0)");
        var arguments = new List<string> { "&self" };
        var codes = new List<string>();
        foreach (var param in member.Parameters)
        {
            codes.Add(param.Code);
            var owned = CallbackArgument(param);
            if (param.Kind.WritableSpan)
            {
                arguments.Add($"{param.Name}: &mut [{Types.Bare(param.Kind.Items[0])}]");
                lowering.Argument(param, param.Name);
                continue;
            }
            arguments.Add(param.Name + ": " + ParameterType(param));
            if (param.ByRef || param.Out)
            {
                // Out values travel both ways here: the override may have prepared them.
                lowering.Reference(param.Name, param.Kind.Width, true, owned);
                continue;
            }
            lowering.Owned(param, param.Name, !owned.StartsWith("Option<", StringComparison.Ordinal));
        }
        var resultType = Types.Owned(member.Result, Types.IsService(member.Result.Clr));
        var kind = member.Kind switch { "g" => "BG", "s" => "BS", "xg" => "BXG", "xs" => "BXS", _ => member.Name.EndsWith('>') ? "BX" : "B" };
        var spec = Spec(kind, type.Clr, member.Name, codes, member.Result.Code, member.Access);
        Import(spec, $"{type.Rust}::base().{member.Rust}");
        Doc(text, member.Doc, $"`base.{member.Name}`.", "    ");
        text.Append("    #[inline]\n    pub fn ").Append(member.Rust).Append('(').Append(string.Join(", ", arguments)).Append(')')
            .Append(member.Result.Shape == Shape.Void ? "" : " -> " + resultType).Append(" {\n");
        text.Append(lowering.Build(spec, member.Result, resultType, Array.Empty<(string, string)>(), $"{type.Rust}::{member.Rust}"));
        text.Append("    }\n\n");
    }

    private void Arm(StringBuilder arms, Member member)
    {
        var tail = Tail(member);
        arms.Append("    (@fn ").Append(member.Rust).Append(" $mode:ident $t:ty, $id:literal, $at:ident, [$($declared:tt)*]) => {\n        const _: () = {\n");
        arms.Append("            #[unsafe(export_name = concat!(\"o|\", $id, ").Append(Quote(tail)).Append(", \"|\", ::core::stringify!($mode)))]\n");
        arms.Append("            extern \"C\" fn shim(instance: u32, slots: *mut u64) {\n");
        arms.Append("                unsafe {\n                    $crate::rt::invoke::<$t>(instance, |object| {\n");
        var index = 1;
        var passed = new StringBuilder();
        var writeback = new StringBuilder();
        for (var i = 0; i < member.Parameters.Count; i++)
        {
            var param = member.Parameters[i];
            var byReference = param.ByRef || param.Out || param.Kind.WritableSpan;
            arms.Append("                        let ").Append(byReference ? "mut " : "").Append('a').Append(i).Append(" = <")
                .Append(Macro(CallbackArgument(param))).Append(" as $crate::rt::Slot>::load(slots.add(").Append(index).Append("));\n");
            passed.Append(", ").Append(param.Name).Append(byReference ? " = &mut a" : " = a").Append(i);
            if (byReference) writeback.Append("                        $crate::rt::Slot::store(a").Append(i).Append(", slots.add(").Append(index).Append("));\n");
            index += param.Kind.Width;
        }
        arms.Append("                        ").Append(member.Result.Shape == Shape.Void ? "" : "let result = ")
            .Append("$crate::__private::__override_call!([$($declared)*] $mode, <$t>::$at, object, slots").Append(passed).Append(");\n");
        arms.Append(writeback);
        if (member.Result.Shape != Shape.Void)
            arms.Append("                        $crate::rt::Slot::store(result, slots.add(").Append(index).Append("));\n");
        arms.Append("                    })\n                }\n            }\n        };\n    };\n");
    }
}
