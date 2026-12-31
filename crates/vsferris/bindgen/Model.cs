// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

using System.Reflection;
using System.Runtime.CompilerServices;

namespace Bindgen;

internal sealed class TypeDef
{
    public Type Clr;
    public string Rust;
    // The name without the number that keeps it apart from types in other modules.
    public string Unnumbered;
    public string[] Module;
    public string Feature;
    public Docs Docs;
    public bool External;
    public TypeDef Base;
    public List<TypeDef> Ancestors = new();
    public string Path => "crate::" + string.Join("::", Module) + "::" + Rust;
    public bool IsStatic => Clr.IsClass && Clr.IsAbstract && Clr.IsSealed;
    public bool IsStruct => Clr.IsValueType && !Clr.IsEnum;
    public bool IsGeneric => Clr.IsGenericTypeDefinition;
}

internal sealed class Skip
{
    public string Member;
    public string Reason;
    public string Assembly;
}

internal sealed class Model
{
    public const BindingFlags Declared = BindingFlags.DeclaredOnly | BindingFlags.Instance | BindingFlags.Static
        | BindingFlags.Public | BindingFlags.NonPublic;

    private static readonly HashSet<string> Mirrored = new()
    {
        "Vintagestory.API.MathTools.Vec3d",
        "Vintagestory.API.MathTools.Vec3f",
        "Vintagestory.API.MathTools.Vec3i",
        "Vintagestory.API.MathTools.BlockPos",
    };

    // Types from outside the game that its signatures cannot do without.
    private static readonly string[] Externals =
    {
        "System.IO.Stream", "System.IO.MemoryStream", "System.IO.BinaryReader", "System.IO.BinaryWriter",
        "System.IO.TextWriter", "System.Text.StringBuilder", "System.Random", "System.DateTime",
        "System.TimeSpan", "System.Guid", "System.Exception",
        "Newtonsoft.Json.Linq.JToken", "Newtonsoft.Json.Linq.JContainer", "Newtonsoft.Json.Linq.JObject",
        "Newtonsoft.Json.Linq.JArray", "Newtonsoft.Json.Linq.JValue",
        "OpenTK.Mathematics.Vector2", "OpenTK.Mathematics.Vector3", "OpenTK.Mathematics.Vector4",
        "OpenTK.Mathematics.Matrix4", "SkiaSharp.SKBitmap", "SkiaSharp.SKColor",
    };

    public readonly List<TypeDef> Types = new();
    public readonly Dictionary<Type, TypeDef> ByType = new();
    public readonly List<TypeDef> Enums = new();
    // Generic types, by definition: their Rust twins take the type arguments.
    public readonly Dictionary<Type, TypeDef> Wrappers = new();
    public readonly List<Skip> Skipped = new();
    public readonly Dictionary<string, int[]> Coverage = new();

    // Every type the assemblies export, bound or not.
    public List<Type> Exported { get; } = new();

    public void AddAssembly(Assembly assembly, string feature, Docs docs, string[] under = null)
    {
        foreach (var type in assembly.GetExportedTypes().OrderBy(t => t.FullName, StringComparer.Ordinal))
        {
            Exported.Add(type);
            Add(type, feature, docs, external: false, under);
        }
    }

    public void AddExternal()
    {
        var none = new Docs("");
        foreach (var name in Externals)
        {
            var type = Type.GetType(name)
                ?? AppDomain.CurrentDomain.GetAssemblies().Select(a => a.GetType(name)).FirstOrDefault(t => t != null)
                ?? LoadByNamespace(name);
            if (type == null) Console.Error.WriteLine($"warning: external type {name} not found");
            else Add(type, null, none, external: true);
        }
    }

    private static Type LoadByNamespace(string name)
    {
        var parts = name.Split('.');
        for (var count = parts.Length - 1; count > 0; count--)
        {
            try
            {
                var assembly = Assembly.Load(new AssemblyName(string.Join(".", parts.Take(count))));
                var type = assembly.GetType(name);
                if (type != null) return type;
            }
            catch (FileNotFoundException) { }
        }
        return null;
    }

    private void Add(Type type, string feature, Docs docs, bool external, string[] under = null)
    {
        if (ByType.ContainsKey(type) || type.IsDefined(typeof(CompilerGeneratedAttribute))) return;
        if (IsUnusable(type))
        {
            Skipped.Add(new Skip { Member = type.FullName, Reason = "type is marked unusable", Assembly = type.Assembly.GetName().Name });
            return;
        }
        if (typeof(Delegate).IsAssignableFrom(type)) return;
        if (type.IsEnum && type.ContainsGenericParameters) return;
        var definition = new TypeDef
        {
            Clr = type,
            Rust = Naming.TypeName(type),
            // A namespace named after its assembly is not said twice.
            Module = under == null ? Names.Module(type.Namespace)
                : under.Concat(Names.Module(type.Namespace).SkipWhile((part, i) => i == 0 && part == under[^1])).ToArray(),
            Feature = feature,
            Docs = docs,
            External = external,
        };
        if (Mirrored.Contains(type.FullName)) definition.Rust += "Ref";
        if (type.IsGenericTypeDefinition)
        {
            Wrappers[type] = definition;
            return;
        }
        ByType[type] = definition;
        (type.IsEnum ? Enums : Types).Add(definition);
    }

    public static bool IsUnusable(MemberInfo member)
    {
        foreach (var attribute in member.CustomAttributes)
        {
            if (attribute.AttributeType != typeof(ObsoleteAttribute)) continue;
            if (attribute.ConstructorArguments.Count == 2 && attribute.ConstructorArguments[1].Value is true) return true;
        }
        return false;
    }

    // The message of `[Obsolete]`, on one line; null without the attribute.
    public static string ObsoleteMessage(MemberInfo member)
    {
        var attribute = member.CustomAttributes.FirstOrDefault(a => a.AttributeType == typeof(ObsoleteAttribute));
        if (attribute == null) return null;
        var message = attribute.ConstructorArguments.Count > 0 ? attribute.ConstructorArguments[0].Value as string : null;
        return string.IsNullOrWhiteSpace(message) ? "marked obsolete" : string.Join(" ", message.Split((char[])null, StringSplitOptions.RemoveEmptyEntries));
    }

    public static bool IsDeprecated(MemberInfo member) =>
        member.CustomAttributes.Any(a => a.AttributeType == typeof(ObsoleteAttribute));

    public static bool Usable(MemberInfo member) =>
        !IsUnusable(member) && !member.IsDefined(typeof(CompilerGeneratedAttribute)) && !member.Name.Contains('<');

    public void Resolve(NameBook book)
    {
        // Type names double as macro names, so they are unique across all modules.
        var taken = new HashSet<string> { "Object", "Type", "Option", "Vec", "String", "Box", "Result", "Some", "None" };
        var wrappers = Wrappers.Values.OrderBy(t => t.Clr.FullName, StringComparer.Ordinal).ToList();
        var ordered = Types.Concat(Enums).Concat(wrappers)
            .OrderBy(d => Rank(d.Clr))
            .ThenByDescending(d => Naming.Chosen(d.Clr))
            .ThenByDescending(d => d.Rust == Naming.Prefixed(d.Clr))
            .ThenBy(d => d.Clr.IsEnum)
            .ThenBy(d => d.Clr.FullName, StringComparer.Ordinal)
            .ToList();
        // A type keeps its recorded name; a new one takes what is left.
        var recorded = book.Scope("types");
        var named = new HashSet<TypeDef>();
        foreach (var definition in ordered)
        {
            if (!recorded.TryGetValue(Keys.Scope(definition.Clr), out var name) || !taken.Add(name)) continue;
            var numbered = name.TrimEnd('0', '1', '2', '3', '4', '5', '6', '7', '8', '9');
            if (numbered != name && (numbered == definition.Rust || numbered == Naming.Prefixed(definition.Clr) || numbered == "Engine" + definition.Rust))
                definition.Unnumbered = numbered;
            definition.Rust = name;
            named.Add(definition);
        }
        foreach (var definition in ordered.Where(d => !named.Contains(d)))
        {
            var wanted = definition.Rust;
            if (taken.Add(wanted)) continue;
            definition.Rust = Naming.Prefixed(definition.Clr);
            if (definition.Rust != wanted && taken.Add(definition.Rust)) continue;
            if (Rank(definition.Clr) == 2) definition.Rust = "Engine" + wanted;
            var unnumbered = wanted = definition.Rust;
            for (var index = 2; !taken.Add(definition.Rust); index++) definition.Rust = wanted + index;
            if (definition.Rust != unnumbered) definition.Unnumbered = unnumbered;
        }
        foreach (var definition in ordered) book.Record("types", Keys.Scope(definition.Clr), definition.Rust);

        foreach (var definition in wrappers)
        {
            for (var current = definition.Clr.BaseType; current != null && current != typeof(object); current = current.BaseType)
            {
                if (!Visible(definition, current)) continue;
                definition.Base ??= ByType[current];
                definition.Ancestors.Add(ByType[current]);
            }
            definition.Ancestors.AddRange(definition.Clr.GetInterfaces().Where(i => Visible(definition, i)).Select(i => ByType[i]));
        }

        foreach (var definition in Types)
        {
            var type = definition.Clr;
            if (type.IsInterface)
            {
                var interfaces = type.GetInterfaces().Where(i => Visible(definition, i)).Select(i => ByType[i]).ToList();
                definition.Ancestors.AddRange(interfaces);
                definition.Base = interfaces
                    .OrderByDescending(i => i.Clr.GetInterfaces().Length)
                    .ThenByDescending(i => i.Clr.GetMembers().Length)
                    .ThenBy(i => i.Rust, StringComparer.Ordinal)
                    .FirstOrDefault();
            }
            else if (!definition.IsStruct && !definition.IsStatic)
            {
                for (var current = type.BaseType; current != null && current != typeof(object); current = current.BaseType)
                {
                    if (!Visible(definition, current)) continue;
                    definition.Base ??= ByType[current];
                    definition.Ancestors.Add(ByType[current]);
                }
                definition.Ancestors.AddRange(type.GetInterfaces().Where(i => Visible(definition, i)).Select(i => ByType[i]));
            }
        }
    }

    // Who gets a contested short name: the API, then the game's mods, then its engine.
    private static int Rank(Type type) => type.Assembly.GetName().Name switch
    {
        "VintagestoryLib" => 2,
        "VSEssentials" or "VSSurvivalMod" or "VSCreativeMod" => 1,
        _ => 0,
    };

    private bool Visible(TypeDef from, Type type) =>
        ByType.TryGetValue(type, out var to) && Implies(from.Feature, to.Feature);

    /// <summary>Whether enabling one cargo feature also enables the other.</summary>
    public static bool Implies(string from, string to) =>
        to == null || from == to
        || (from == "survival" && to == "essentials")
        || (from == "creative" && to is "survival" or "essentials");

    /// <summary>Classifies a C# type, or returns null with the reason it cannot cross.</summary>
    public Kind Classify(Type type, TypeDef context, out string reason, int depth = 0)
    {
        reason = null;
        var byRef = type.IsByRef;
        if (byRef) type = type.GetElementType();
        if (depth > 3) { reason = "type nests too deeply"; return null; }

        var primitive = Primitive(type);
        if (primitive != null) return new Kind { Shape = primitive.Value, Clr = type };
        if (type == typeof(void)) return new Kind { Shape = Shape.Void, Clr = type };
        if (type == typeof(string)) return new Kind { Shape = Shape.Str, Clr = type };
        // An address crosses as a number.
        if ((type.IsPointer && IsPublicType(type)) || type == typeof(IntPtr) || type == typeof(UIntPtr))
            return new Kind { Shape = Shape.Pointer, Clr = type };
        if (type.IsByRefLike) return Span(type, byRef, context, ref reason, depth);
        if (!IsPublicType(type)) { reason = "uses a type that is not public"; return null; }
        if (type.IsGenericParameter) return new Kind { Shape = Shape.Generic, Clr = type };

        var nullable = System.Nullable.GetUnderlyingType(type);
        if (nullable != null)
        {
            var inner = Classify(nullable, context, out reason, depth + 1);
            if (inner == null) return null;
            if (inner.IsPrimitive || inner.Shape == Shape.Enum) return new Kind { Shape = Shape.Nullable, Clr = type, Items = new[] { inner } };
            // A nullable struct boxes to its value or to null, which is how objects already cross.
            return Opaque(type, nullable, context);
        }
        if (type.ContainsGenericParameters) { reason = "open generic type"; return null; }
        if (type.IsEnum)
        {
            var known = ByType.TryGetValue(type, out var enumeration) && Implies(context?.Feature, enumeration.Feature);
            return new Kind { Shape = Shape.Enum, Clr = type, Def = known ? enumeration : null };
        }
        if (Mirrored.Contains(type.FullName)) return new Kind { Shape = Shape.Value, Clr = type };

        if (type.IsArray)
        {
            if (type.GetArrayRank() != 1) return Opaque(type, type, context);
            var element = Classify(type.GetElementType(), context, out reason, depth + 1);
            if (element == null) return null;
            if (element.IsPrimitive || element.Shape == Shape.Str)
                return new Kind { Shape = Shape.Array, Clr = type, Items = new[] { element } };
            if (element.Shape == Shape.Delegate) return Opaque(type, type, context);
            return new Kind { Shape = Shape.List, Clr = type, Items = new[] { element } };
        }

        if (typeof(Delegate).IsAssignableFrom(type)) return ClassifyDelegate(type, context, depth) ?? Opaque(type, type, context);

        if (ByType.TryGetValue(type, out var definition) && Implies(context?.Feature, definition.Feature) && !definition.IsStatic)
            return new Kind { Shape = Shape.Object, Clr = type, Def = definition };

        return Collection(type, context, depth) ?? Wrapper(type, context, depth) ?? Opaque(type, type, context);
    }

    private Kind Span(Type type, bool byRef, TypeDef context, ref string reason, int depth)
    {
        if (type.FullName == "Vintagestory.API.Datastructures.SerializedData")
        {
            var item = new Kind { Shape = Shape.U8, Clr = typeof(byte) };
            return new Kind { Shape = Shape.Array, Clr = typeof(byte[]), Items = new[] { item }, Wrap = Wrap.Data };
        }
        if (byRef && type.FullName == "Vintagestory.API.Datastructures.BinarySpanReader")
        {
            var reader = Classify(typeof(BinaryReader), context, out reason, depth);
            if (reader != null) reader.Wrap = Wrap.Reader;
            return reader;
        }
        if (type.IsGenericType && (type.GetGenericTypeDefinition() == typeof(Span<>) || type.GetGenericTypeDefinition() == typeof(ReadOnlySpan<>)))
        {
            var element = type.GetGenericArguments()[0];
            if (element == typeof(char) && type.GetGenericTypeDefinition() == typeof(ReadOnlySpan<>))
                return new Kind { Shape = Shape.Str, Clr = typeof(string), Span = true };
            var item = element.IsGenericParameter ? null : Classify(element, context, out _, depth + 1);
            var writable = type.GetGenericTypeDefinition() == typeof(Span<>);
            if (item != null && (item.IsPrimitive || item.Shape == Shape.Str))
                return new Kind { Shape = Shape.Array, Clr = element.MakeArrayType(), Items = new[] { item }, Span = true, WritableSpan = writable };
            if (item != null && item.Shape is Shape.Object or Shape.Enum)
                return new Kind { Shape = Shape.List, Clr = element.MakeArrayType(), Items = new[] { item }, Span = true, WritableSpan = writable };
        }
        reason = "stack-only type such as Span";
        return null;
    }

    // A generic type whose arguments are all values Rust can name.
    private Kind Wrapper(Type type, TypeDef context, int depth)
    {
        if (!type.IsGenericType || !Wrappers.TryGetValue(type.GetGenericTypeDefinition(), out var wrapper)
            || !Implies(context?.Feature, wrapper.Feature))
            return null;
        var items = type.GetGenericArguments().Select(a => Classify(a, context, out _, depth + 1)).ToArray();
        if (items.Any(i => i == null || !(i.IsPrimitive || i.Shape is Shape.Str or Shape.Enum or Shape.Object or Shape.Value
            or Shape.List or Shape.Map or Shape.Set)))
            return null;
        return new Kind { Shape = Shape.Object, Clr = type, Def = wrapper, Items = items };
    }

    private Kind Opaque(Type declared, Type lookup, TypeDef context)
    {
        var known = ByType.TryGetValue(lookup, out var definition) && Implies(context?.Feature, definition.Feature);
        return new Kind { Shape = Shape.Object, Clr = declared, Def = known ? definition : null };
    }

    private Kind ClassifyDelegate(Type type, TypeDef context, int depth)
    {
        if (type == typeof(Delegate) || type == typeof(MulticastDelegate) || depth > 0) return null;
        var invoke = type.GetMethod("Invoke");
        if (invoke == null) return null;
        var result = Classify(invoke.ReturnType, context, out _, depth + 1);
        if (result == null || result.Span || result.Wrap != Wrap.None || result.Shape is Shape.Delegate or Shape.Generic) return null;
        var parameters = new List<Param>();
        foreach (var info in invoke.GetParameters())
        {
            var param = Parameter(info, context, out _, depth + 1);
            if (param == null || param.Kind.Span || param.Kind.Wrap != Wrap.None || param.Kind.Shape is Shape.Generic) return null;
            parameters.Add(param);
        }
        if (parameters.Count > 16) return null;
        return new Kind { Shape = Shape.Delegate, Clr = type, Parameters = parameters.ToArray(), Result = result };
    }

    private Kind Collection(Type type, TypeDef context, int depth)
    {
        if (!type.IsGenericType) return null;
        var interfaces = type.GetInterfaces().ToList();
        if (type.IsInterface) interfaces.Add(type);
        Type Find(Type open) => interfaces.FirstOrDefault(i => i.IsGenericType && i.GetGenericTypeDefinition() == open);

        Kind Of(Shape shape, params Type[] elements)
        {
            var items = elements.Select(e => Classify(e, context, out _, depth + 1)).ToArray();
            if (items.Any(i => i == null || i.Shape is Shape.Delegate or Shape.Generic or Shape.Nullable)) return null;
            return new Kind { Shape = shape, Clr = type, Items = items };
        }

        var map = Find(typeof(IDictionary<,>)) ?? Find(typeof(IReadOnlyDictionary<,>));
        if (map != null) return Of(Shape.Map, map.GetGenericArguments());
        var set = Find(typeof(ISet<>));
        if (set != null) return Of(Shape.Set, set.GetGenericArguments());
        var sequence = Find(typeof(IEnumerable<>));
        if (sequence != null) return Of(Shape.List, sequence.GetGenericArguments()[0]);
        return null;
    }

    public static bool IsPublicType(Type type)
    {
        if (type.IsByRef || type.IsArray || type.IsPointer) return IsPublicType(type.GetElementType());
        if (type.IsGenericParameter) return true;
        if (type.IsGenericType && type.GetGenericArguments().Any(a => !IsPublicType(a))) return false;
        for (var current = type; current != null; current = current.DeclaringType)
        {
            if (!(current.IsPublic || current.IsNestedPublic)) return false;
        }
        return true;
    }

    public Param Parameter(ParameterInfo info, TypeDef context, out string reason, int depth = 0)
    {
        var type = info.ParameterType;
        var kind = Classify(type, context, out reason, depth);
        if (kind == null) return null;
        if (kind.Span && type.IsByRef && !info.IsIn) { reason = "ref or out Span"; return null; }
        var optional = false;
        var nullDefault = false;
        try
        {
            optional = info.HasDefaultValue && !type.IsByRef;
            nullDefault = optional && !type.IsValueType && info.RawDefaultValue == null;
        }
        catch (FormatException) { }
        return new Param
        {
            Name = info.Name ?? "value",
            Kind = kind,
            ByRef = type.IsByRef && !info.IsOut && !info.IsIn && kind.Wrap != Wrap.Reader,
            Out = type.IsByRef && info.IsOut && !info.IsIn,
            In = type.IsByRef && info.IsIn,
            Optional = optional,
            NullDefault = nullDefault,
        };
    }

    private static Shape? Primitive(Type type)
    {
        if (type.IsEnum) return null;
        return Type.GetTypeCode(type) switch
        {
            TypeCode.Boolean => Shape.Bool,
            TypeCode.SByte => Shape.I8,
            TypeCode.Byte => Shape.U8,
            TypeCode.Int16 => Shape.I16,
            TypeCode.UInt16 => Shape.U16,
            TypeCode.Int32 => Shape.I32,
            TypeCode.UInt32 => Shape.U32,
            TypeCode.Int64 => Shape.I64,
            TypeCode.UInt64 => Shape.U64,
            TypeCode.Single => Shape.F32,
            TypeCode.Double => Shape.F64,
            TypeCode.Char => Shape.Char,
            _ => null,
        };
    }
}
