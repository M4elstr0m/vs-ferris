// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

using System.Globalization;
using System.Reflection;
using System.Text;

namespace Bindgen;

internal sealed partial class Emitter
{
    // Other mods' DLLs that are bound, which the mod's C# must then reference.
    public List<string> Libraries { get; init; } = new();

    // What `use vsferris::prelude::*;` brings in, as the paths the generator writes.
    public HashSet<string> Prelude { get; init; } = new();

    private readonly Model model;
    private readonly string output;
    private readonly Dictionary<TypeDef, StringBuilder> code = new();
    private readonly SortedSet<string> imports = new(StringComparer.Ordinal);
    private readonly Dictionary<TypeDef, List<MethodInfo>> extensions = new();
    private readonly Dictionary<string, int[]> coverage = new();
    // Every delegate type the API takes, by its C# name, with the feature that reaches it.
    private readonly SortedDictionary<string, (Kind Kind, string Feature)> delegates = new(StringComparer.Ordinal);
    private readonly Dictionary<string, string> delegateNames = new(StringComparer.Ordinal);
    private readonly NameBook book;
    private readonly Namer delegateNamer;

    public Emitter(Model model, string output, NameBook book)
    {
        this.model = model;
        this.output = output;
        this.book = book;
        delegateNamer = new Namer(book, "delegates");
    }

    private Family family;

    public void Run()
    {
        family = new Family(model.Types.Select(t => t.Clr).Concat(model.Wrappers.Keys));
        CollectExtensions();
        foreach (var type in model.Types) Guard(type.Clr.FullName, () => EmitType(type));
        foreach (var type in model.Enums) EmitEnum(type);
        foreach (var type in model.Wrappers.Values.OrderBy(t => t.Path, StringComparer.Ordinal))
            Guard(type.Clr.FullName, () => EmitWrapper(type));
        EmitSubclassing();
        WriteBindings();
        WriteCheck();
        WriteReport();
        WriteMembers();
        book.Save(Path.Combine(output, "names.txt"));
    }

    private void Guard(string what, Action emit)
    {
        try
        {
            emit();
        }
        catch (Exception exception)
        {
            throw new InvalidOperationException("while binding " + what, exception);
        }
    }

    private void CollectExtensions()
    {
        foreach (var type in model.Types.Where(t => t.IsStatic))
        {
            foreach (var method in type.Clr.GetMethods(BindingFlags.Public | BindingFlags.Static | BindingFlags.DeclaredOnly))
            {
                if (!method.IsDefined(typeof(System.Runtime.CompilerServices.ExtensionAttribute))) continue;
                var first = method.GetParameters().FirstOrDefault()?.ParameterType;
                if (first == null || !model.ByType.TryGetValue(first, out var target) || target.IsStatic || target.Clr.IsEnum) continue;
                if (!Model.Implies(target.Feature, type.Feature)) continue;
                if (!extensions.TryGetValue(target, out var list)) extensions[target] = list = new();
                list.Add(method);
            }
        }
    }

    private void Count(Type assemblyOf, bool bound)
    {
        var name = assemblyOf.Assembly.GetName().Name;
        if (!coverage.TryGetValue(name, out var counts)) coverage[name] = counts = new int[2];
        counts[0]++;
        if (bound) counts[1]++;
    }

    private void Skip(MemberInfo member, string reason)
    {
        model.Skipped.Add(new Skip
        {
            Member = member.DeclaringType.FullName + "." + member.Name,
            Reason = reason,
            Assembly = member.DeclaringType.Assembly.GetName().Name,
        });
        Count(member.DeclaringType, false);
    }

    private static void Doc(StringBuilder text, string summary, string fallback, string indent)
    {
        foreach (var line in (summary ?? fallback).Split('\n'))
        {
            var trimmed = line.TrimEnd();
            text.Append(indent).Append("///");
            if (trimmed.Length > 0) text.Append(' ').Append(trimmed);
            text.Append('\n');
        }
    }

    // The game's name stays searchable where Rust's says it differently.
    private static void Alias(StringBuilder text, string rust, string game, string indent = "    ")
    {
        var plain = Names.Snake(game);
        var name = rust.StartsWith("r#", StringComparison.Ordinal) ? rust[2..] : rust;
        if (name == game || name.StartsWith(plain, StringComparison.Ordinal) || name.StartsWith("set_" + plain, StringComparison.Ordinal)) return;
        text.Append(indent).Append("#[doc(alias = \"").Append(game).Append("\")]\n");
    }

    private void Import(string spec, string rust, string obsolete = null)
    {
        imports.Add(spec);
        Name(spec, rust, obsolete);
    }

    private static string SpecFlags(bool hidden, bool onStruct) => (hidden ? "!" : "") + (onStruct ? "%" : "");

    private static string Spec(string kind, Type type, string member, IEnumerable<string> parameters, string result, string flags = "") =>
        $"{kind}|{Names.CSharp(type)}|{member}|{string.Join(",", parameters)}|{result}|{flags}";

    private static bool Visible(MethodBase method, bool external) =>
        method.IsPublic || (!external && (method.IsFamily || method.IsFamilyOrAssembly));

    private static bool Visible(FieldInfo field, bool external) =>
        field.IsPublic || (!external && (field.IsFamily || field.IsFamilyOrAssembly));

    // ---- One type ----

    private void EmitType(TypeDef type)
    {
        var text = new StringBuilder();
        code[type] = text;
        var gate = type.Feature == null ? "" : $"#[cfg(feature = \"{type.Feature}\")]\n";
        var cs = Names.CSharp(type.Clr);
        Doc(text, type.Docs.Type(type.Clr), $"`{type.Clr.FullName}`.", "");
        if (type.IsStatic)
        {
            text.Append(gate).Append("pub struct ").Append(type.Rust).Append(";\n\n");
        }
        else
        {
            var parent = type.Base?.Path ?? "crate::rt::Object";
            var ancestors = type.Ancestors.Where(a => a != type).Select(a => a.Path).Distinct().ToList();
            text.Append(gate).Append("#[derive(Clone, Debug, PartialEq, Eq, Hash)]\n#[repr(transparent)]\n");
            if (type.Rust != Names.TypeName(type.Clr)) text.Append("#[doc(alias = \"").Append(Names.TypeName(type.Clr)).Append("\")]\n");
            text.Append("pub struct ").Append(type.Rust).Append("(pub(crate) ").Append(parent).Append(");\n\n");
            text.Append(gate).Append("crate::cs_class!(").Append(type.Rust).Append(", ").Append(parent)
                .Append(", \"").Append(cs).Append("\", [").Append(string.Join(", ", ancestors)).Append("]);\n\n");
        }

        var body = new StringBuilder();
        var sources = new List<Type> { type.Clr };
        if (type.Clr.IsInterface) sources.AddRange(FlattenedInterfaces(type));
        sources.AddRange(GenericBases(type));
        var namer = new Namer(book, Keys.Scope(type.Clr),
            Keys.Live(sources, type.Clr, extensions.GetValueOrDefault(type)));

        if (!type.IsStatic && !type.Clr.IsInterface && !type.Clr.IsAbstract) EmitConstructors(type, body, namer);
        foreach (var source in sources)
        {
            EmitConstants(type, source, body, namer);
            EmitProperties(type, source, body, namer);
            EmitFields(type, source, body, namer);
            EmitEvents(type, source, body, namer);
        }
        foreach (var source in sources) EmitMethods(type, source, body, namer);
        foreach (var method in extensions.GetValueOrDefault(type) ?? new())
            EmitMethod(type, method, body, namer, extension: true);

        if (body.Length > 0)
            text.Append(gate).Append("impl ").Append(type.Rust).Append(" {\n").Append(body).Append("}\n\n");
    }

    /// <summary>Generic classes between a type and its bound parent: they have no type of their own,
    /// so their members are bound on each class that closes them.</summary>
    private List<Type> GenericBases(TypeDef type)
    {
        var bases = new List<Type>();
        if (type.Clr.IsInterface || type.IsStatic) return bases;
        for (var current = type.Clr.BaseType; current != null && current != typeof(object); current = current.BaseType)
        {
            if (model.ByType.ContainsKey(current)) break;
            if (current.IsGenericType && !current.ContainsGenericParameters && Model.IsPublicType(current)) bases.Add(current);
        }
        return bases;
    }

    // A non-public member of a generic class is out of reach of an accessor.
    private static bool OnlyPublic(TypeDef type, Type source) => type.External || source.IsGenericType;

    /// <summary>Interfaces whose members are not reachable through the Deref chain.</summary>
    private IEnumerable<Type> FlattenedInterfaces(TypeDef type)
    {
        var chain = new HashSet<Type>();
        for (var current = type.Base; current != null; current = current.Base)
        {
            chain.Add(current.Clr);
            foreach (var inherited in current.Clr.GetInterfaces()) chain.Add(inherited);
        }
        return type.Clr.GetInterfaces()
            .Where(i => !chain.Contains(i) && Model.IsPublicType(i) && !i.ContainsGenericParameters
                && !i.IsGenericType && (i.Namespace ?? "").StartsWith("Vintagestory", StringComparison.Ordinal))
            .OrderBy(i => i.FullName, StringComparer.Ordinal);
    }

    private void EmitEnum(TypeDef type)
    {
        var text = new StringBuilder();
        code[type] = text;
        var gate = type.Feature == null ? "" : $"#[cfg(feature = \"{type.Feature}\")]\n";
        var underlying = Enum.GetUnderlyingType(type.Clr);
        var repr = underlying == typeof(long) || underlying == typeof(ulong) ? "i64" : "i32";
        Doc(text, type.Docs.Type(type.Clr), $"`{type.Clr.FullName}`.", "");
        text.Append(gate).Append("#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]\n");
        if (type.Rust != Names.TypeName(type.Clr)) text.Append("#[doc(alias = \"").Append(Names.TypeName(type.Clr)).Append("\")]\n");
        text.Append("pub struct ").Append(type.Rust).Append("(pub ").Append(repr).Append(");\n\n");
        text.Append(gate).Append("#[allow(non_upper_case_globals)]\nimpl ").Append(type.Rust).Append(" {\n");
        var seen = new HashSet<string>();
        var names = new List<string>();
        foreach (var field in type.Clr.GetFields(BindingFlags.Public | BindingFlags.Static))
        {
            var name = Names.Identifier(field.Name);
            if (!seen.Add(name)) continue;
            var raw = field.GetRawConstantValue();
            var value = repr == "i64"
                ? (underlying == typeof(ulong) ? unchecked((long)Convert.ToUInt64(raw)) : Convert.ToInt64(raw)).ToString(CultureInfo.InvariantCulture)
                : (underlying == typeof(uint) ? unchecked((int)Convert.ToUInt32(raw)) : (int)Convert.ToInt64(raw)).ToString(CultureInfo.InvariantCulture);
            names.Add($"({value}, \"{field.Name}\")");
            Doc(text, type.Docs.Member(field), $"`{field.Name}`.", "    ");
            text.Append("    pub const ").Append(name).Append(": Self = Self(").Append(value).Append(");\n");
            Count(type.Clr, true);
        }
        text.Append("}\n\n");
        text.Append(gate).Append("crate::cs_enum!(").Append(type.Rust).Append(", ").Append(repr)
            .Append(", \"").Append(Names.CSharp(type.Clr)).Append("\", [").Append(string.Join(", ", names)).Append("]);\n\n");
    }

    // ---- Parameters ----

    private List<Param> Parameters(MethodBase method, TypeDef type, out string reason)
    {
        var list = new List<Param>();
        reason = null;
        var used = new HashSet<string> { "this", "host", "value", "ret", "slots", "handler" };
        foreach (var info in method.GetParameters())
        {
            var param = model.Parameter(info, type, out reason);
            if (param == null) return null;
            var name = Names.Identifier(Naming.Member(param.Name));
            while (!used.Add(name)) name += "_";
            param.Name = name;
            list.Add(param);
        }
        return list;
    }

    private static List<(string, string)> Signature(IEnumerable<Param> parameters) =>
        parameters.Select(p => (p.Name.Trim('_'), Naming.TypeToken(p.Kind.Clr))).ToList();

    // ---- Calls ----

    private sealed class Call
    {
        public string Kind;
        public Type Declaring;
        public string Member;
        public string Receiver;
        public string Flags = "";
        public bool Instance;
        public List<Param> Parameters = new();
        public Kind Result;
        public bool ResultRequired;
        public string Name;
        public Type[] Generics = Type.EmptyTypes;
        // Tells overloads of a generic method apart at run time.
        public string Overload;
        public string Doc;
        public bool Deprecated;
        public string Obsolete;
    }

    private void EmitCall(TypeDef type, Call call, StringBuilder body)
    {
        var lowering = new Lowering();
        var arguments = new List<string>();
        var outputs = new List<(string, string)>();
        var outputTypes = new List<string>();
        var codes = new List<string>();

        if (call.Instance) lowering.Self("crate::rt::raw(self)");
        if (call.Receiver != null) codes.Add(call.Receiver);
        foreach (var generic in call.Generics)
        {
            var name = "type_" + Names.Snake(generic.Name);
            lowering.Before($"let {name} = crate::rt::str_parts(<{generic.Name} as crate::rt::TypeArgument>::NAME);");
            lowering.Pass("u32", name + ".0");
            lowering.Pass("u32", name + ".1");
        }

        foreach (var param in call.Parameters)
        {
            codes.Add(param.Code);
            if (param.Out || param.ByRef)
            {
                var owned = Types.Owned(param.Kind, false);
                if (param.ByRef)
                {
                    arguments.Add($"{param.Name}: &mut {owned}");
                    lowering.Reference(param.Name, param.Kind.Width, true, owned);
                }
                else
                {
                    lowering.Reference(param.Name, param.Kind.Width, false, owned);
                    outputs.Add((param.Name, owned));
                    outputTypes.Add(owned);
                }
                continue;
            }
            if (param.Kind.Shape == Shape.Delegate)
            {
                Delegate(param.Kind, type.Feature);
                arguments.Add($"{param.Name}: {ClosureBound(param.Kind)}");
                lowering.Before(Closure(param.Kind, param.Name));
                lowering.Argument(param, param.Name);
                continue;
            }
            arguments.Add($"{param.Name}: {Types.Argument(param)}");
            lowering.Argument(param, param.Name);
        }

        // The game's null collections read as empty ones.
        var resultType = Types.Owned(call.Result, call.ResultRequired || call.Result.Shape is Shape.List or Shape.Map or Shape.Set);
        var spec = Spec(call.Kind, call.Declaring, call.Member, codes, call.Result.Code,
            call.Flags + (call.Generics.Length > 0 ? "|" + string.Join(";", call.Generics.Select(g => g.Name)) + "|" + call.Overload : ""));
        Import(spec, $"{type.Rust}::{call.Name}", call.Obsolete);

        var returns = new List<string>();
        if (call.Result.Shape != Shape.Void) returns.Add(resultType);
        returns.AddRange(outputTypes);
        var signature = returns.Count switch
        {
            0 => "",
            1 => " -> " + returns[0],
            _ => " -> (" + string.Join(", ", returns) + ")",
        };

        Doc(body, call.Doc, $"`{call.Declaring.Name}.{call.Member}`.", "    ");
        Alias(body, call.Name, call.Member);
        if (call.Deprecated) body.Append("    #[deprecated]\n");
        body.Append("    #[inline]\n    pub fn ").Append(call.Name);
        if (call.Generics.Length > 0)
            body.Append('<').Append(string.Join(", ", call.Generics.Select(g => g.Name + ": " + Bound(g, call)))).Append('>');
        body.Append('(');
        if (call.Instance) arguments.Insert(0, "&self");
        body.Append(string.Join(", ", arguments)).Append(')').Append(signature).Append(" {\n");
        body.Append(lowering.Build(spec, call.Result, resultType, outputs, $"{type.Rust}::{call.Name}"));
        body.Append("    }\n\n");
    }

    // A type that only names a choice may be any class, a mod's own included; one whose values
    // cross the boundary must wrap a C# object.
    private static string Bound(Type generic, Call call)
    {
        var used = call.Result.Shape == Shape.Generic || Mentions(call.Result.Clr, generic)
            || call.Parameters.Any(p => Mentions(p.Kind.Clr, generic));
        return used ? "crate::rt::ObjectType" : "crate::rt::TypeArgument";
    }

    private static bool Mentions(Type type, Type generic) =>
        type == generic
        || (type.HasElementType && Mentions(type.GetElementType(), generic))
        || (type.IsGenericType && type.GetGenericArguments().Any(a => Mentions(a, generic)));

    // ---- Constructors, properties, fields ----

    private void EmitConstructors(TypeDef type, StringBuilder body, Namer namer)
    {
        var external = type.External;
        var constructors = type.Clr.GetConstructors(BindingFlags.Instance | BindingFlags.Public)
            .Where(Model.Usable)
            .OrderBy(Model.IsDeprecated).ThenBy(c => c.GetParameters().Length).ThenBy(c => c.ToString(), StringComparer.Ordinal)
            .ToList();
        namer.Allow("new");
        foreach (var constructor in constructors)
        {
            var parameters = Parameters(constructor, type, out var reason);
            if (parameters == null)
            {
                Skip(constructor, reason);
                continue;
            }
            var shortName = "new";
            foreach (var variant in Variants(constructor, parameters, constructors))
            {
                EmitCall(type, new Call
                {
                    Kind = "C",
                    Declaring = type.Clr,
                    Member = "new",
                    Parameters = variant.Parameters,
                    Result = new Kind { Shape = Shape.Object, Clr = type.Clr, Def = type },
                    ResultRequired = true,
                    Name = shortName = variant.Suffix.Length == 0
                        ? namer.Claim(Keys.Method(constructor, variant.Parameters.Count, type.Clr), "new", Signature(variant.Parameters))
                        : namer.ClaimFull(Keys.Method(constructor, variant.Parameters.Count, type.Clr), "new", shortName,
                            Signature(variant.Parameters), Optional(parameters)),
                    Doc = type.Docs.Member(constructor),
                    Deprecated = Model.IsDeprecated(constructor),
                    Obsolete = Model.ObsoleteMessage(constructor),
                }, body);
            }
            Count(type.Clr, true);
        }
    }

    private static List<(string, string)> Optional(IReadOnlyList<Param> parameters) =>
        Signature(parameters.Reverse().TakeWhile(p => p.Optional).Reverse());

    // Optional parameters give two forms: the short one with C#'s defaults and `_with` for all.
    private static IEnumerable<(List<Param> Parameters, string Suffix)> Variants(
        MethodBase method, List<Param> parameters, IEnumerable<MethodBase> siblings)
    {
        var required = parameters.Count;
        while (required > 0 && parameters[required - 1].Optional) required--;
        if (required == parameters.Count)
        {
            yield return (parameters, "");
            yield break;
        }

        var prefix = method.GetParameters().Take(required).Select(p => p.ParameterType).ToArray();
        var ambiguous = siblings.Any(other =>
        {
            if (other == method) return false;
            var theirs = other.GetParameters();
            if (theirs.Length < required) return false;
            if (!theirs.Take(required).Select(p => p.ParameterType).SequenceEqual(prefix)) return false;
            return theirs.Skip(required).All(p => p.IsOptional || p.IsDefined(typeof(ParamArrayAttribute)));
        });
        if (ambiguous)
        {
            yield return (parameters, "");
            yield break;
        }
        yield return (parameters.Take(required).ToList(), "");
        yield return (parameters, "_with");
    }

    private void EmitConstants(TypeDef type, Type source, StringBuilder body, Namer namer)
    {
        foreach (var field in source.GetFields(Model.Declared).Where(f => f.IsLiteral && Visible(f, OnlyPublic(type, source)) && Model.Usable(f)))
        {
            var value = field.GetRawConstantValue();
            var (rust, literal) = Literal(field.FieldType, value);
            if (rust == null)
            {
                Skip(field, "constant of an unsupported type");
                continue;
            }
            var name = namer.Claim(Keys.Constant(field, type.Clr), Naming.Member(field.Name)).ToUpperInvariant().Replace("R#", "");
            Doc(body, type.Docs.Member(field), $"`{source.Name}.{field.Name}`.", "    ");
            body.Append("    pub const ").Append(name).Append(": ").Append(rust).Append(" = ").Append(literal).Append(";\n\n");
            Count(source, true);
        }
    }

    private static (string, string) Literal(Type type, object value)
    {
        if (value == null) return (null, null);
        var invariant = CultureInfo.InvariantCulture;
        if (type == typeof(string)) return ("&str", Quote((string)value));
        if (type == typeof(bool)) return ("bool", (bool)value ? "true" : "false");
        if (type.IsEnum) return ("i64", Convert.ToInt64(value).ToString(invariant));
        if (type == typeof(float))
        {
            var f = (float)value;
            return ("f32", float.IsFinite(f) ? f.ToString("R", invariant) + "f32" : float.IsNaN(f) ? "f32::NAN" : f > 0 ? "f32::INFINITY" : "f32::NEG_INFINITY");
        }
        if (type == typeof(double))
        {
            var d = (double)value;
            return ("f64", double.IsFinite(d) ? d.ToString("R", invariant) + "f64" : double.IsNaN(d) ? "f64::NAN" : d > 0 ? "f64::INFINITY" : "f64::NEG_INFINITY");
        }
        if (type == typeof(char)) return ("char", "'\\u{" + ((int)(char)value).ToString("x") + "}'");
        var name = Type.GetTypeCode(type) switch
        {
            TypeCode.SByte => "i8",
            TypeCode.Byte => "u8",
            TypeCode.Int16 => "i16",
            TypeCode.UInt16 => "u16",
            TypeCode.Int32 => "i32",
            TypeCode.UInt32 => "u32",
            TypeCode.Int64 => "i64",
            TypeCode.UInt64 => "u64",
            _ => null,
        };
        return name == null ? (null, null) : (name, Convert.ToString(value, invariant));
    }

    private static string Quote(string value)
    {
        var text = new StringBuilder("\"");
        foreach (var c in value)
        {
            if (c is '"' or '\\') text.Append('\\').Append(c);
            else if (c < ' ' || c > '~') text.Append("\\u{").Append(((int)c).ToString("x")).Append('}');
            else text.Append(c);
        }
        return text.Append('"').ToString();
    }

    private bool IsOverride(MethodInfo method, TypeDef type)
    {
        var declaring = method.GetBaseDefinition().DeclaringType;
        return declaring != method.DeclaringType
            && (type.Base != null || declaring == typeof(object) || GenericBases(type).Contains(declaring));
    }

    private void EmitProperties(TypeDef type, Type source, StringBuilder body, Namer namer)
    {
        foreach (var property in source.GetProperties(Model.Declared).Where(Model.Usable).OrderBy(p => p.Name, StringComparer.Ordinal))
        {
            var getter = property.GetGetMethod(true);
            var setter = property.GetSetMethod(true);
            if (getter != null && !Visible(getter, OnlyPublic(type, source))) getter = null;
            if (setter != null && !Visible(setter, OnlyPublic(type, source))) setter = null;
            if (setter != null && setter.ReturnParameter.GetRequiredCustomModifiers().Any(m => m.Name == "IsExternalInit")) setter = null;
            var accessor = getter ?? setter;
            if (accessor == null || property.Name.Contains('.')) continue;
            if (IsOverride(accessor, type)) continue;

            var indexes = property.GetIndexParameters();
            var kind = model.Classify(property.PropertyType, type, out var reason);
            if (kind == null || kind.Span || kind.Shape == Shape.Generic)
            {
                Skip(property, reason ?? (kind.Span ? "returns a Span" : "generic"));
                continue;
            }
            var parameters = new List<Param>();
            if (indexes.Length > 0)
            {
                parameters = Parameters(accessor, type, out reason);
                if (parameters == null)
                {
                    Skip(property, reason);
                    continue;
                }
                if (accessor == setter) parameters.RemoveAt(parameters.Count - 1);
            }
            var isStatic = accessor.IsStatic;
            var indexed = indexes.Length > 0;
            var stem = indexed ? "at" : Naming.Member(property.Name);
            Count(source, true);

            if (getter != null)
            {
                EmitCall(type, new Call
                {
                    Kind = indexed ? "I" : isStatic ? "g" : "G",
                    Declaring = source,
                    Member = property.Name,
                    Flags = SpecFlags(!getter.IsPublic, type.IsStruct),
                    Instance = !isStatic,
                    Parameters = parameters,
                    Result = kind,
                    ResultRequired = Types.PresentInReturns(property.PropertyType, source, "", property.Name),
                    Name = namer.Claim(Keys.Get(property, type.Clr), indexed ? "get_at" : stem, Signature(parameters)),
                    Doc = type.Docs.Member(property),
                    Deprecated = Model.IsDeprecated(property),
                    Obsolete = Model.ObsoleteMessage(property),
                }, body);
            }
            if (setter == null) continue;
            var given = new List<Param>(parameters) { Assigned(kind) };
            EmitCall(type, new Call
            {
                Kind = indexed ? "J" : isStatic ? "p" : "P",
                Declaring = source,
                Member = property.Name,
                Flags = SpecFlags(!setter.IsPublic, type.IsStruct),
                Instance = !isStatic,
                Parameters = given,
                Result = new Kind { Shape = Shape.Void, Clr = typeof(void) },
                Name = namer.Claim(Keys.Set(property, type.Clr), "set_" + stem, Signature(given)),
                Doc = type.Docs.Member(property),
                Deprecated = Model.IsDeprecated(property),
                Obsolete = Model.ObsoleteMessage(property),
            }, body);
        }
    }

    // The value of a setter: anything that can hold null accepts it.
    private static Param Assigned(Kind kind) => new()
    {
        Name = "value",
        Kind = kind,
        NullDefault = kind.Shape is Shape.Str or Shape.Array,
    };

    private void EmitFields(TypeDef type, Type source, StringBuilder body, Namer namer)
    {
        var events = source.GetEvents(Model.Declared).Select(e => e.Name).ToHashSet();
        foreach (var field in source.GetFields(Model.Declared).OrderBy(f => f.Name, StringComparer.Ordinal))
        {
            if (field.IsLiteral || field.IsSpecialName || !Visible(field, OnlyPublic(type, source)) || !Model.Usable(field) || events.Contains(field.Name)) continue;
            var kind = model.Classify(field.FieldType, type, out var reason);
            if (kind == null || kind.Shape == Shape.Generic)
            {
                EmitDynamicField(type, field, body, namer);
                continue;
            }
            Count(source, true);
            var stem = Naming.Member(field.Name);
            // A field behind a property of the same name.
            if (namer.Taken(Names.Identifier(stem))) stem += "_field";
            var hidden = !field.IsPublic;
            var writable = !field.IsInitOnly;

            EmitCall(type, new Call
            {
                Kind = field.IsStatic ? "g" : "G",
                Declaring = source,
                Member = field.Name,
                Flags = SpecFlags(hidden, type.IsStruct) + (hidden ? "f" : ""),
                Instance = !field.IsStatic,
                Result = kind.Shape == Shape.Delegate ? new Kind { Shape = Shape.Object, Clr = field.FieldType } : kind,
                ResultRequired = Types.PresentInReturns(field.FieldType, source, "", field.Name),
                Name = namer.Claim(Keys.Get(field, type.Clr), stem),
                Doc = type.Docs.Member(field),
                Deprecated = Model.IsDeprecated(field),
                Obsolete = Model.ObsoleteMessage(field),
            }, body);

            if (!writable) continue;
            var given = new List<Param> { Assigned(kind) };
            EmitCall(type, new Call
            {
                Kind = field.IsStatic ? "p" : "P",
                Declaring = source,
                Member = field.Name,
                Flags = SpecFlags(hidden, type.IsStruct) + (hidden ? "f" : ""),
                Instance = !field.IsStatic,
                Parameters = given,
                Result = new Kind { Shape = Shape.Void, Clr = typeof(void) },
                Name = namer.Claim(Keys.Set(field, type.Clr), "set_" + stem, Signature(given)),
                Doc = type.Docs.Member(field),
                Deprecated = Model.IsDeprecated(field),
                Obsolete = Model.ObsoleteMessage(field),
            }, body);

            if (kind.Shape == Shape.Delegate && !hidden)
                EmitSubscription(type, source, field.Name, kind, field.IsStatic, namer.Claim(Keys.Event(field, type.Clr), "add_" + stem), type.Docs.Member(field), body);
        }
    }

    private void EmitEvents(TypeDef type, Type source, StringBuilder body, Namer namer)
    {
        foreach (var handled in source.GetEvents(Model.Declared).Where(Model.Usable).OrderBy(e => e.Name, StringComparer.Ordinal))
        {
            var add = handled.GetAddMethod(true);
            if (add == null || !add.IsPublic || handled.Name.Contains('.') || IsOverride(add, type)) continue;
            var kind = model.Classify(handled.EventHandlerType, type, out var reason);
            if (kind == null || kind.Shape != Shape.Delegate)
            {
                Skip(handled, reason ?? "event handler with an unsupported signature");
                continue;
            }
            Count(source, true);
            var stem = Naming.Event(source, handled.Name);
            if (!stem.StartsWith("on_", StringComparison.Ordinal)) stem = "on_" + stem;
            EmitSubscription(type, source, handled.Name, kind, add.IsStatic, namer.Claim(Keys.Event(handled, type.Clr), stem), type.Docs.Member(handled), body);
        }
    }

    private void EmitSubscription(TypeDef type, Type source, string member, Kind kind, bool isStatic, string name, string doc, StringBuilder body)
    {
        var spec = Spec(isStatic ? "a" : "A", source, member, new[] { kind.Code }, "o{global::System.Object}", SpecFlags(false, type.IsStruct));
        Import(spec, $"{type.Rust}::{name}");
        Doc(body, doc, $"Subscribes to `{source.Name}.{member}`.", "    ");
        Alias(body, name, member);
        body.Append("    #[inline]\n    pub fn ").Append(name).Append('(').Append(isStatic ? "" : "&self, ")
            .Append("handler: ").Append(ClosureBound(kind)).Append(") -> crate::rt::Subscription {\n");
        body.Append("        let host = crate::import!(\"").Append(spec).Append("\", fn(")
            .Append(isStatic ? "p0: u32" : "p0: u32, p1: u32").Append(") -> u32);\n");
        body.Append("        ").Append(Closure(kind, "handler")).Append('\n');
        body.Append("        let value = unsafe { host(").Append(isStatic ? "handler" : "crate::rt::raw(self), handler").Append(") };\n");
        body.Append("        crate::rt::Subscription::from_raw(value)\n    }\n\n");
    }

    // ---- Methods ----

    private void EmitMethods(TypeDef type, Type source, StringBuilder body, Namer namer)
    {
        var methods = source.GetMethods(Model.Declared)
            .Where(m => Visible(m, OnlyPublic(type, source)) && Model.Usable(m) && !m.Name.Contains('.'))
            .Where(m => !m.IsSpecialName || m.Name.StartsWith("op_", StringComparison.Ordinal))
            .Where(m => m.Name != "Finalize" && m.Name != "MemberwiseClone" && m.Name != "<Clone>$")
            .Where(m => !IsOverride(m, type))
            .OrderBy(Model.IsDeprecated)
            .ThenBy(m => !m.IsPublic)
            // A plain overload keeps the plain name over its generic twin.
            .ThenBy(m => m.IsGenericMethodDefinition)
            // `WithDescription` is named before its `WithDesc` shorthand.
            .ThenBy(m => Naming.Member(m.Name) != Names.Snake(m.Name))
            // Operators read `vector * scalar` before `scalar * vector`.
            .ThenBy(m => m.Name.StartsWith("op_", StringComparison.Ordinal) && m.GetParameters()[0].ParameterType != m.DeclaringType)
            .ThenBy(m => m.GetParameters().Count(p => !p.IsOptional))
            .ThenBy(m => m.GetParameters().Count(p => p.ParameterType.IsPrimitive || p.ParameterType == typeof(string)))
            .ThenBy(m => m.ToString(), StringComparer.Ordinal)
            .ToList();
        foreach (var method in methods) EmitMethod(type, method, body, namer, extension: false, methods);
    }

    private void EmitMethod(TypeDef type, MethodInfo method, StringBuilder body, Namer namer, bool extension, List<MethodInfo> siblings = null)
    {
        var parameters = Parameters(method, type, out var reason);
        if (parameters == null)
        {
            if (!EmitDynamicMethod(type, method, body, namer, extension, siblings) && !extension) Skip(method, reason);
            return;
        }
        var generics = method.IsGenericMethodDefinition ? method.GetGenericArguments() : Type.EmptyTypes;
        var result = model.Classify(method.ReturnType, type, out reason);
        // A returned Span is handed over as a copy of what it views.
        if (result is { Span: true })
        {
            if (result.Shape == Shape.Array && method.IsPublic) result.Open = "R" + result.Code;
            else (result, reason) = (null, "returns a Span");
        }
        var spans = parameters.Any(p => p.Kind.Span);
        if (spans && !method.IsPublic) (result, reason) = (null, "non-public member taking a Span");
        var wrapped = parameters.Any(p => p.Kind.Wrap != Wrap.None);
        if (wrapped && !method.IsPublic) (result, reason) = (null, "non-public member taking a stack-only type");
        // A generic method is called by reflection, which cannot be given a stack-only value.
        if (generics.Length > 0 && (spans || wrapped))
        {
            if (extension) return;
            if (siblings != null && siblings.Any(other => other != method && ServedByArrays(method, other)))
                Count(method.DeclaringType, true);
            else Skip(method, "generic member taking a stack-only type");
            return;
        }
        if (result == null)
        {
            if (!EmitDynamicMethod(type, method, body, namer, extension, siblings) && !extension) Skip(method, reason);
            return;
        }
        if (method.ReturnType.IsByRef)
        {
            if (!extension) Skip(method, "returns a reference");
            return;
        }
        if (result.Shape == Shape.Delegate) result = new Kind { Shape = Shape.Object, Clr = method.ReturnType };

        var receiver = !method.IsStatic;
        if (extension)
        {
            parameters.RemoveAt(0);
            receiver = true;
        }

        var stem = StemOf(type, method);
        var plain = Names.Snake(method.Name);
        if (stem != plain && namer.Taken(stem) && !namer.Taken(plain) && !plain.StartsWith("get_", StringComparison.Ordinal) && !method.IsSpecialName)
            stem = plain;
        if (namer.Taken(stem) && stem.StartsWith("set_", StringComparison.Ordinal) && method.ReturnType == method.DeclaringType)
            stem = "with_" + stem[4..];
        if (!extension) Count(method.DeclaringType, true);
        // An array overload already serves the same calls.
        if (spans && siblings != null && siblings.Any(other => other != method && SameButSpans(method, other))) return;
        var shortName = stem;
        // An extension's first parameter is `self`, which its variants no longer list.
        var self = extension ? 1 : 0;
        foreach (var variant in Variants(method, parameters.ToList(), siblings?.Where(s => s.Name == method.Name) ?? Enumerable.Empty<MethodBase>()))
        {
            var full = variant.Suffix.Length > 0;
            var key = Keys.Method(method, variant.Parameters.Count + self, type.Clr);
            EmitCall(type, new Call
            {
                Kind = extension ? "S" : generics.Length > 0 ? (method.IsStatic ? "x" : "X") : method.IsStatic ? "S" : "M",
                Declaring = method.DeclaringType,
                Member = method.Name,
                Receiver = extension ? "o{" + Names.CSharp(type.Clr) + "}" : null,
                Flags = SpecFlags(!method.IsPublic, type.IsStruct && !extension),
                Instance = receiver,
                Parameters = variant.Parameters,
                Result = result,
                // Looking a block up by its code finds nothing for unknown codes.
                ResultRequired = Types.PresentInReturns(method.ReturnType, type.Clr, method.Name)
                    && !(method.Name == "GetBlock" && method.GetParameters().Any(p => p.ParameterType.Name == "AssetLocation")),
                Name = shortName = full && generics.Length == 0
                    ? namer.ClaimFull(key, stem, shortName, Signature(variant.Parameters), Optional(parameters))
                    : namer.Claim(key, stem + variant.Suffix + (generics.Length > 0 && namer.Taken(stem + variant.Suffix) ? "_as" : ""), Signature(variant.Parameters)),
                Generics = generics,
                Overload = string.Join(",", method.GetParameters().Select(p => p.ParameterType.Name)),
                Doc = type.Docs.Member(method),
                Deprecated = Model.IsDeprecated(method),
                Obsolete = Model.ObsoleteMessage(method),
            }, body);
        }
    }

    private string StemOf(TypeDef type, MethodInfo method) =>
        method.Name is "op_Implicit" or "op_Explicit"
            ? Naming.Conversion(method)
            : Naming.Method(method.IsDefined(typeof(System.Runtime.CompilerServices.ExtensionAttribute)) ? type.Clr : method.DeclaringType, method.Name, family);

    private static bool ServedByArrays(MethodInfo stackOnly, MethodInfo arrays)
    {
        static string Crossing(ParameterInfo parameter)
        {
            var type = parameter.ParameterType.IsByRef ? parameter.ParameterType.GetElementType() : parameter.ParameterType;
            if (type.FullName == "Vintagestory.API.Datastructures.SerializedData") return typeof(byte[]).ToString();
            return type.IsByRefLike && type.IsGenericType ? type.GetGenericArguments()[0] + "[]" : type.ToString();
        }

        return stackOnly.Name == arrays.Name && !arrays.GetParameters().Any(p => p.ParameterType.IsByRefLike)
            && stackOnly.GetParameters().Select(Crossing).SequenceEqual(arrays.GetParameters().Select(Crossing));
    }

    private static bool SameButSpans(MethodInfo spans, MethodInfo arrays)
    {
        if (spans.Name != arrays.Name) return false;
        var mine = spans.GetParameters();
        var theirs = arrays.GetParameters();
        if (mine.Length != theirs.Length) return false;
        for (var i = 0; i < mine.Length; i++)
        {
            var type = mine[i].ParameterType;
            if (type.IsByRefLike && type.IsGenericType) type = type.GetGenericArguments()[0].MakeArrayType();
            else if (type != theirs[i].ParameterType) return false;
            if (type != theirs[i].ParameterType) return false;
        }
        return true;
    }

    // ---- Closures ----

    /// <summary>The name of the function in `delegates` that makes this delegate type.</summary>
    private string Delegate(Kind kind, string feature)
    {
        var key = Names.CSharp(kind.Clr);
        if (!delegates.TryGetValue(key, out var known) || !Model.Implies(feature, known.Feature))
            delegates[key] = (kind, feature);
        if (!delegateNames.TryGetValue(key, out var name))
            delegateNames[key] = name = delegateNamer.Claim(key, Stem(kind.Clr));
        return name;

        static string Stem(Type type) => type.IsGenericType
            ? string.Join("_", new[] { Names.Snake(type.Name.Split('`')[0]) }.Concat(type.GetGenericArguments().Select(Stem)))
            : Names.Snake(type.Name.Replace("[]", "s"));
    }

    private void WriteDelegates(StringBuilder text)
    {
        text.Append("/// C# delegates running Rust closures, for constructors and reflection that take one.\n");
        text.Append("pub mod delegates {\n");
        foreach (var (cs, (kind, feature)) in delegates)
        {
            var name = delegateNames[cs];
            var spec = $"D|{cs}|create|{kind.Code}|o{{{cs}}}|";
            Import(spec, "delegates::" + name);
            if (feature != null) text.Append($"    #[cfg(feature = \"{feature}\")]\n");
            text.Append($"    /// The C# `{kind.Clr.Name.Split('`')[0]}` running `handler`.\n");
            text.Append("    #[inline]\n    pub fn ").Append(name).Append("(handler: ").Append(ClosureBound(kind)).Append(") -> crate::rt::Object {\n");
            text.Append("        let host = crate::import!(\"").Append(spec).Append("\", fn(p0: u32) -> u32);\n");
            text.Append("        ").Append(Closure(kind, "handler")).Append('\n');
            text.Append("        crate::rt::required(unsafe { host(handler) }, \"").Append(name).Append("\")\n    }\n\n");
        }
        text.Append("}\n\n");
    }

    private static string CallbackType(Param param) =>
        Types.Owned(param.Kind, !(param.ByRef || param.Out) && Types.PresentInCallbacks(param.Kind.Clr));

    private static string CallbackResult(Kind result) =>
        Types.Owned(result, result.Clr.Name.EndsWith("Result", StringComparison.Ordinal));

    private static string ClosureBound(Kind kind)
    {
        var parameters = kind.Parameters.Select(p => (p.ByRef || p.Out ? "&mut " : "") + CallbackType(p));
        var result = kind.Result.Shape == Shape.Void ? "" : " -> " + CallbackResult(kind.Result);
        return $"impl Fn({string.Join(", ", parameters)}){result} + 'static";
    }

    private static string Closure(Kind kind, string name)
    {
        var text = new StringBuilder($"let {name} = crate::rt::closure(move |slots: *mut u64| unsafe {{ ");
        var index = 0;
        var passed = new List<string>();
        var writeback = new StringBuilder();
        for (var i = 0; i < kind.Parameters.Length; i++)
        {
            var param = kind.Parameters[i];
            var type = CallbackType(param);
            if (param.Out) text.Append($"let mut x{i} = <{type} as Default>::default(); ");
            else text.Append($"let {(param.ByRef ? "mut " : "")}x{i} = <{type} as crate::rt::Slot>::load(slots.add({index})); ");
            passed.Add(param.ByRef || param.Out ? $"&mut x{i}" : $"x{i}");
            if (param.ByRef || param.Out) writeback.Append($"crate::rt::Slot::store(x{i}, slots.add({index})); ");
            index += param.Kind.Width;
        }
        var call = $"{name}({string.Join(", ", passed)})";
        text.Append(kind.Result.Shape == Shape.Void ? call + "; " : $"let result = {call}; ");
        text.Append(writeback);
        if (kind.Result.Shape != Shape.Void) text.Append($"crate::rt::Slot::store(result, slots.add({index})); ");
        return text.Append("});").ToString();
    }
}
