// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

using System.Text;

namespace Bindgen;

internal static class Names
{
    private static readonly HashSet<string> Keywords = new()
    {
        "as", "break", "const", "continue", "crate", "else", "enum", "extern", "false", "fn", "for",
        "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return",
        "self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use", "where",
        "while", "async", "await", "dyn", "abstract", "become", "box", "do", "final", "macro",
        "override", "priv", "typeof", "unsized", "virtual", "yield", "try", "gen", "union", "raw",
    };

    public static string Snake(string name)
    {
        var text = new StringBuilder(name.Length + 8);
        for (var i = 0; i < name.Length; i++)
        {
            var c = name[i];
            if (!char.IsAsciiLetterOrDigit(c))
            {
                if (text.Length > 0 && text[^1] != '_') text.Append('_');
                continue;
            }
            if (char.IsUpper(c) && text.Length > 0 && text[^1] != '_')
            {
                var previous = name[i - 1];
                var next = i + 1 < name.Length ? name[i + 1] : '\0';
                if (char.IsLower(previous) || (char.IsUpper(previous) && char.IsLower(next))) text.Append('_');
                else if (char.IsDigit(previous) && char.IsLower(next)) text.Append('_');
            }
            text.Append(char.ToLowerInvariant(c));
        }
        var result = text.ToString().Trim('_');
        if (result.Length == 0) result = "value";
        if (char.IsDigit(result[0])) result = "n" + result;
        return result;
    }

    public static string Identifier(string name) => Keywords.Contains(name) ? name + "_" : name;

    public static string TypeName(Type type)
    {
        var name = type.Name;
        var tick = name.IndexOf('`');
        if (tick >= 0) name = name[..tick];
        for (var outer = type.DeclaringType; outer != null; outer = outer.DeclaringType)
        {
            var outerName = outer.Name;
            var outerTick = outerName.IndexOf('`');
            if (outerTick >= 0) outerName = outerName[..outerTick];
            name = outerName + name;
        }
        var clean = new string(name.Where(c => char.IsAsciiLetterOrDigit(c) || c == '_').ToArray());
        return clean.Length == 0 ? "Anonymous" : clean;
    }

    /// <summary>The Rust module path of a namespace, without the leading "Vintagestory".</summary>
    public static string[] Module(string space)
    {
        var parts = (space ?? "global").Split('.').ToList();
        if (parts.Count > 1 && parts[0] == "Vintagestory") parts.RemoveAt(0);
        else if (parts.Count == 1 && parts[0] == "Vintagestory") parts[0] = "engine";
        return parts.Select(part => Identifier(Snake(part))).ToArray();
    }

    /// <summary>The type as C# source spells it, fully qualified.</summary>
    // Full names two assemblies both define; C# then needs to be told which one is meant.
    public static readonly HashSet<string> Ambiguous = new();

    // The extern alias of an assembly, as the glue declares it.
    private static string Alias(string assembly)
    {
        var name = string.Concat(assembly.Select(c => char.IsLetterOrDigit(c) ? c : '_'));
        return char.IsDigit(name[0]) ? "_" + name : name;
    }

    public static string CSharp(Type type)
    {
        if (type.IsByRef) return CSharp(type.GetElementType());
        if (type.IsArray)
        {
            var ranks = new StringBuilder();
            while (type.IsArray)
            {
                ranks.Append('[').Append(',', type.GetArrayRank() - 1).Append(']');
                type = type.GetElementType();
            }
            return CSharp(type) + ranks;
        }
        if (type.IsPointer) return CSharp(type.GetElementType()) + "*";
        if (type.IsGenericParameter) return type.Name;
        if (type == typeof(void)) return "void";

        var chain = new List<Type>();
        for (var current = type; current != null; current = current.DeclaringType) chain.Insert(0, current);
        var arguments = type.IsGenericType ? type.GetGenericArguments() : Type.EmptyTypes;
        var used = 0;
        var text = new StringBuilder(Ambiguous.Contains(chain[0].FullName) ? Alias(type.Assembly.GetName().Name) + "::" : "global::");
        if (!string.IsNullOrEmpty(type.Namespace)) text.Append(type.Namespace).Append('.');
        for (var i = 0; i < chain.Count; i++)
        {
            if (i > 0) text.Append('.');
            var name = chain[i].Name;
            var tick = name.IndexOf('`');
            if (tick < 0)
            {
                text.Append(Verbatim(name));
                continue;
            }
            var count = int.Parse(name[(tick + 1)..]);
            text.Append(Verbatim(name[..tick])).Append('<');
            for (var j = 0; j < count && used < arguments.Length; j++, used++)
            {
                if (j > 0) text.Append(',');
                if (!type.IsGenericTypeDefinition) text.Append(CSharp(arguments[used]));
            }
            text.Append('>');
        }
        return text.ToString();
    }

    private static readonly HashSet<string> CSharpKeywords = new()
    {
        "abstract", "as", "base", "bool", "break", "byte", "case", "catch", "char", "checked", "class",
        "const", "continue", "decimal", "default", "delegate", "do", "double", "else", "enum", "event",
        "explicit", "extern", "false", "finally", "fixed", "float", "for", "foreach", "goto", "if",
        "implicit", "in", "int", "interface", "internal", "is", "lock", "long", "namespace", "new",
        "null", "object", "operator", "out", "override", "params", "private", "protected", "public",
        "readonly", "ref", "return", "sbyte", "sealed", "short", "sizeof", "stackalloc", "static",
        "string", "struct", "switch", "this", "throw", "true", "try", "typeof", "uint", "ulong",
        "unchecked", "unsafe", "ushort", "using", "virtual", "void", "volatile", "while",
    };

    public static string Verbatim(string name) => CSharpKeywords.Contains(name) ? "@" + name : name;
}
