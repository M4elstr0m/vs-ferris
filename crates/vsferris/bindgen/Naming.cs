// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

using System.Reflection;
using System.Text.RegularExpressions;

namespace Bindgen;

// How the game's names read in Rust: no Hungarian prefixes, no `get_`, no shorthand.
internal static class Naming
{
    private static readonly Dictionary<string, string> Types = new()
    {
        ["Vintagestory.API.Common.ICoreAPI"] = "Api",
        ["Vintagestory.API.Server.ICoreServerAPI"] = "ServerApi",
        ["Vintagestory.API.Client.ICoreClientAPI"] = "ClientApi",
        ["Vintagestory.API.Common.IWorldAccessor"] = "World",
        ["Vintagestory.API.Server.IServerWorldAccessor"] = "ServerWorld",
        ["Vintagestory.API.Client.IClientWorldAccessor"] = "ClientWorld",
    };

    private static readonly Dictionary<string, string> Words = new()
    {
        ["anim"] = "animation", ["anims"] = "animations", ["attr"] = "attribute", ["bh"] = "behavior",
        ["capi"] = "client_api", ["cur"] = "current", ["desc"] = "description", ["diff"] = "difference",
        ["dim"] = "dimension", ["dir"] = "direction", ["dt"] = "delta_time", ["elem"] = "element",
        ["fp"] = "first_person", ["hor"] = "horizontal", ["msg"] = "message", ["obj"] = "object",
        ["plr"] = "player", ["rel"] = "relative", ["rnd"] = "random", ["rot"] = "rotation",
        ["sapi"] = "server_api", ["sel"] = "selection", ["tex"] = "texture", ["tf"] = "transform",
        ["tmp"] = "temporary", ["tp"] = "third_person", ["val"] = "value", ["vert"] = "vertical",
    };

    private static readonly Dictionary<string, string> Events = new()
    {
        ["PlayerCreate"] = "player_first_join",
        ["PlayerJoin"] = "player_connecting",
        ["PlayerNowPlaying"] = "player_loaded",
        ["PlayerReady"] = "player_ready",
        ["BreakBlock"] = "block_breaking",
        ["DidBreakBlock"] = "block_broken",
        ["DidPlaceBlock"] = "block_placed",
        ["DidUseBlock"] = "block_used",
        ["GameWorldSave"] = "world_save",
    };

    // `get_int` reads as a lookup, a method called `int` as a conversion.
    private static readonly HashSet<string> KeepsGet = new()
    {
        "int", "long", "float", "double", "bool", "string", "bytes", "byte", "decimal", "number",
    };

    // After `get`, these make a phrase that means nothing on its own.
    private static readonly HashSet<string> Prepositions = new()
    {
        "or", "as", "by", "at", "and", "if", "with", "from", "to", "for", "of", "in", "on",
    };

    private static readonly Dictionary<Type, string> Primitives = new()
    {
        [typeof(bool)] = "bool", [typeof(byte)] = "u8", [typeof(sbyte)] = "i8", [typeof(short)] = "i16",
        [typeof(ushort)] = "u16", [typeof(int)] = "i32", [typeof(uint)] = "u32", [typeof(long)] = "i64",
        [typeof(ulong)] = "u64", [typeof(float)] = "f32", [typeof(double)] = "f64", [typeof(string)] = "str",
    };

    /// <summary>The Rust name of a member, before any overload suffix.</summary>
    public static string Member(string name)
    {
        var words = Names.Snake(name).Split('_').ToList();
        for (var i = 0; i < words.Count; i++)
        {
            var next = i + 1 < words.Count ? words[i + 1] : null;
            var word = words[i];
            if (word == "col" && next is "sel" or "box" or "boxes") words[i] = "collision";
            else if (word == "col") words[i] = "column";
            else if (word == "coll" && next == "obj") words[i] = "collectible";
            else if (word == "coll") words[i] = "collision";
            else if (word == "inv" && next is not ("gauss" or "matrix" or "mat")) words[i] = "inventory";
            else if (word == "mul" && i > 0 && next is not ("with" or "quat")) words[i] = "multiplier";
            else if (Words.TryGetValue(word, out var full)) words[i] = full;
        }
        return string.Join('_', words);
    }

    public static string Event(Type declaring, string name) =>
        declaring.FullName == "Vintagestory.API.Server.IServerEventAPI" && Events.TryGetValue(name, out var renamed)
            ? renamed
            : Member(name);

    /// <summary>A method's name: `GetBlock` is `block` unless something nearby already is.</summary>
    public static string Method(Type declaring, string name, Family family)
    {
        var full = Member(name);
        if (name.StartsWith("op_", StringComparison.Ordinal)) return Operator(name);
        if (full == "clone") return "deep_clone";
        if (!full.StartsWith("get_", StringComparison.Ordinal)) return full;
        var bare = full[4..];
        var first = bare.Split('_')[0];
        var keep = KeepsGet.Contains(first) || Prepositions.Contains(first) || char.IsDigit(bare[0])
            || Names.Identifier(bare) != bare || Namer.IsReserved(bare) || family.Has(declaring, bare);
        return keep ? full : bare;
    }

    private static string Operator(string name) => name switch
    {
        "op_Addition" => "sum",
        "op_Subtraction" => "difference",
        "op_Multiply" => "product",
        "op_Division" => "quotient",
        "op_Modulus" => "remainder",
        "op_Equality" => "equal",
        "op_Inequality" => "not_equal",
        "op_UnaryNegation" => "negated",
        _ => Names.Snake(name),
    };

    /// <summary>`from_str` or `to_vec3d` for a conversion operator.</summary>
    public static string Conversion(MethodInfo method) =>
        method.ReturnType == method.DeclaringType
            ? "from_" + TypeToken(method.GetParameters()[0].ParameterType)
            : "to_" + TypeToken(method.ReturnType);

    /// <summary>How a type is spelled inside an overload's name.</summary>
    public static string TypeToken(Type type)
    {
        if (type.IsByRef) type = type.GetElementType();
        if (type.IsArray) return TypeToken(type.GetElementType()) + "s";
        if (Primitives.TryGetValue(type, out var primitive)) return primitive;
        var name = type.Name.Split('`')[0];
        if (name is "ReadOnlySpan" or "Span") return "slice";
        return Names.Snake(Bare(type, Acronyms(name)));
    }

    /// <summary>`ICoreServerAPI` is `ServerApi`, `EnumAppSide` is `AppSide`.</summary>
    public static string TypeName(Type type) =>
        Types.TryGetValue(type.FullName ?? "", out var chosen) ? chosen : Bare(type, Prefixed(type));

    /// <summary>The name a type keeps when the shorter one belongs to another.</summary>
    public static string Prefixed(Type type) => Acronyms(Names.TypeName(type));

    public static bool Chosen(Type type) => Types.ContainsKey(type.FullName ?? "");

    private static string Bare(Type type, string name)
    {
        if (type.IsInterface && name.Length > 2 && name[0] == 'I' && char.IsUpper(name[1])) return name[1..];
        if (type.IsEnum && name.Length > 4 && name.StartsWith("Enum", StringComparison.Ordinal) && char.IsUpper(name[4])) return name[4..];
        return name;
    }

    private static string Acronyms(string name) =>
        Regex.Replace(name, "([A-Z])([A-Z]+)(?=[A-Z][a-z]|[^A-Za-z]|$)", m => m.Groups[1].Value + m.Groups[2].Value.ToLowerInvariant());

    /// <summary>`x, y, z` in an overload's name is `xyz`.</summary>
    public static List<string> Coordinates(IReadOnlyList<string> parameters)
    {
        var result = new List<string>();
        for (var i = 0; i < parameters.Count; i++)
        {
            var (stem, axis) = Axis(parameters[i]);
            if (axis == null)
            {
                result.Add(parameters[i]);
                continue;
            }
            var axes = axis;
            while (i + 1 < parameters.Count && Axis(parameters[i + 1]) is var (otherStem, other) && other != null && otherStem == stem)
            {
                axes += other;
                i++;
            }
            var prefix = stem is "" or "pos" ? "" : stem + "_";
            result.Add(axes.Length > 1 ? prefix + axes : parameters[i]);
        }
        return result;
    }

    private static (string Stem, string Axis) Axis(string name)
    {
        if (name.Length == 0 || name[^1] is not ('x' or 'y' or 'z')) return (null, null);
        var stem = name[..^1].TrimEnd('_');
        return stem.Length == 0 || name[^2] == '_' || stem.EndsWith("pos", StringComparison.Ordinal)
            ? (stem, name[^1..])
            : (null, null);
    }
}

/// <summary>Every name a type, its parents and its children already give to something other than a getter.</summary>
internal sealed class Family
{
    private const BindingFlags Own = BindingFlags.DeclaredOnly | BindingFlags.Instance | BindingFlags.Static
        | BindingFlags.Public | BindingFlags.NonPublic;

    private readonly Dictionary<Type, HashSet<string>> taken = new();

    public Family(IEnumerable<Type> types)
    {
        foreach (var type in types)
        {
            var names = Declared(type).ToList();
            foreach (var related in Ancestors(type).Append(type))
            {
                Of(related).UnionWith(names);
                // A parent's name hides the child's getter just the same.
                if (related != type) Of(type).UnionWith(Declared(related));
            }
        }
    }

    public bool Has(Type type, string name) => taken.TryGetValue(Definition(type), out var names) && names.Contains(name);

    private HashSet<string> Of(Type type)
    {
        type = Definition(type);
        if (!taken.TryGetValue(type, out var names)) taken[type] = names = new();
        return names;
    }

    private static Type Definition(Type type) => type.IsGenericType ? type.GetGenericTypeDefinition() : type;

    private static IEnumerable<Type> Ancestors(Type type)
    {
        for (var current = type.BaseType; current != null && current != typeof(object); current = current.BaseType)
            yield return current;
        foreach (var inherited in type.GetInterfaces()) yield return inherited;
    }

    private static IEnumerable<string> Declared(Type type)
    {
        if (type.Namespace == null && type.Assembly == typeof(object).Assembly) yield break;
        foreach (var member in Definition(type).GetMembers(Own))
        {
            var visible = member switch
            {
                MethodInfo method => !method.IsSpecialName && !method.IsPrivate && !method.Name.StartsWith("Get", StringComparison.Ordinal),
                FieldInfo field => !field.IsPrivate && !field.IsLiteral,
                PropertyInfo property => property.GetAccessors(true).Any(a => !a.IsPrivate),
                EventInfo => true,
                _ => false,
            };
            if (visible && !member.Name.Contains('<') && !member.Name.Contains('.')) yield return Naming.Member(member.Name);
        }
    }
}
