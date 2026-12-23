// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

namespace Bindgen;

// The Rust spelling of each kind, in the two directions it travels.
internal static class Types
{
    /// <summary>A value Rust owns: what calls return, and what overrides and closures receive.</summary>
    public static string Owned(Kind kind, bool required) => kind.Shape switch
    {
        Shape.Void => "()",
        Shape.Array => "Vec<" + Owned(kind.Items[0], true) + ">",
        Shape.Nullable => "Option<" + Owned(kind.Items[0], true) + ">",
        _ when kind.IsReference || kind.Shape == Shape.Generic => required ? Bare(kind) : "Option<" + Bare(kind) + ">",
        _ => Bare(kind),
    };

    /// <summary>The type itself, without any optionality.</summary>
    public static string Bare(Kind kind) => kind.Shape switch
    {
        Shape.Void => "()",
        Shape.Bool => "bool",
        Shape.I8 => "i8",
        Shape.U8 => "u8",
        Shape.I16 => "i16",
        Shape.U16 => "u16",
        Shape.I32 => "i32",
        Shape.U32 => "u32",
        Shape.I64 => "i64",
        Shape.U64 => "u64",
        Shape.F32 => "f32",
        Shape.F64 => "f64",
        Shape.Char => "char",
        Shape.Pointer => "crate::rt::NativePtr",
        Shape.Str => "String",
        Shape.Enum => kind.Def?.Path ?? (kind.Is64BitEnum ? "i64" : "i32"),
        Shape.Value => "crate::math::" + kind.Clr.Name,
        Shape.Array => "Vec<" + Bare(kind.Items[0]) + ">",
        Shape.Nullable => "Option<" + Bare(kind.Items[0]) + ">",
        Shape.List => "crate::collections::List<" + Element(kind.Items[0]) + ">",
        Shape.Map => "crate::collections::Map<" + Element(kind.Items[0]) + ", " + Element(kind.Items[1]) + ">",
        Shape.Set => "crate::collections::Set<" + Element(kind.Items[0]) + ">",
        Shape.Generic => kind.Clr.Name,
        Shape.Delegate => "crate::rt::Object",
        _ => ObjectPath(kind),
    };

    private static string ObjectPath(Kind kind)
    {
        if (kind.Def is { IsGeneric: true })
            return kind.Def.Path + "<" + string.Join(", ", kind.Items.Select(Bare)) + ">";
        if (kind.Def != null) return kind.Def.Path;
        return kind.Clr == typeof(Type) ? "crate::rt::Type" : "crate::rt::Object";
    }

    private static string Element(Kind kind) => Bare(kind);

    /// <summary>What a caller passes to a host function.</summary>
    public static string Argument(Param param)
    {
        var kind = param.Kind;
        var text = kind.Shape switch
        {
            Shape.Str => "&str",
            Shape.Array when kind.Items[0].Shape == Shape.Str => "&[&str]",
            // A trait argument could not be left as `None`.
            Shape.Array when param.NullDefault => "&[" + Bare(kind.Items[0]) + "]",
            Shape.Array => "impl crate::rt::ArrayArg<" + Bare(kind.Items[0]) + ">",
            Shape.Generic => "&" + kind.Clr.Name,
            Shape.Object or Shape.List or Shape.Map or Shape.Set => "impl crate::rt::Arg<" + Bare(kind) + ">",
            _ => Owned(kind, true),
        };
        if (param.NullDefault && kind.Shape is Shape.Str or Shape.Value or Shape.Array) text = "Option<" + text + ">";
        return text;
    }

    private static readonly string[] ServiceSuffixes = { "API", "Api", "Accessor", "Manager", "Logger", "Calendar", "Registry" };

    /// <summary>Interfaces the game never hands over as null.</summary>
    public static bool IsService(Type type) =>
        type.IsInterface && (type.Name == "IModLoader"
            || ServiceSuffixes.Any(suffix => type.Name.Split('`')[0].EndsWith(suffix, StringComparison.Ordinal)));

    /// <summary>Whether a closure argument can be assumed present.</summary>
    public static bool PresentInCallbacks(Type type) =>
        IsService(type)
        || type.Name.EndsWith("Player", StringComparison.Ordinal)
        || type.Name.EndsWith("Args", StringComparison.Ordinal)
        || type.Name is "Entity" or "EntityAgent" or "BlockSelection";

    // Set by the constructor the game calls, so never missing while a mod can see them.
    private static readonly HashSet<string> AlwaysSet = new()
    {
        "AiTaskBase.entity", "EntityBehavior.entity", "BlockEntity.Block", "BlockEntityBehavior.Block",
        "BlockBehavior.block", "CollectibleBehavior.collObj",
    };

    public static bool PresentInReturns(Type returned, Type declaring, string member, string read = null)
    {
        if (read != null && AlwaysSet.Contains(declaring.Name + "." + read)) return true;
        if (returned == declaring && !member.StartsWith("Get", StringComparison.Ordinal)) return true;
        if (IsService(returned)) return true;
        if (returned.Name is "EntityPos" or "SyncedTreeAttribute") return true;
        if (returned.Name.EndsWith("Parser", StringComparison.Ordinal) || returned.Name.EndsWith("Builder", StringComparison.Ordinal)) return true;
        if (member is "GetBlock") return true;
        return member.StartsWith("Create", StringComparison.Ordinal)
            || member.StartsWith("Clone", StringComparison.Ordinal)
            || member.StartsWith("With", StringComparison.Ordinal);
    }
}
