// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

namespace Bindgen;

internal enum Shape
{
    Void, Bool, I8, U8, I16, U16, I32, U32, I64, U64, F32, F64, Char,
    Str, Object, Enum, Value, Array, Nullable, Delegate, List, Map, Set, Generic, Pointer,
}

// A stack-only type of the game's that the host builds around what crosses.
internal enum Wrap
{
    None,
    // `SerializedData`, crossing as its bytes.
    Data,
    // `ref BinarySpanReader`, crossing as a `BinaryReader` over the same bytes.
    Reader,
}

// How one C# type crosses the boundary.
internal sealed class Kind
{
    public Shape Shape;
    public Type Clr;
    public TypeDef Def;
    public Kind[] Items = System.Array.Empty<Kind>();
    public Param[] Parameters = System.Array.Empty<Param>();
    public Kind Result;
    // A Span the game declares, crossing as the array it converts from.
    public bool Span;
    // Replaces the code of a generic method's parts, which only exist once C# names its types.
    public string Open;
    // A Span the game may write into.
    public bool WritableSpan;
    public Wrap Wrap;

    public bool IsPrimitive => Shape is >= Shape.Bool and <= Shape.Char;

    public bool IsReference => Shape is Shape.Object or Shape.List or Shape.Map or Shape.Set or Shape.Delegate;

    public int Width => Shape switch { Shape.Value => 5, Shape.Nullable => 2, Shape.Void => 0, _ => 1 };

    /// <summary>The type code understood by the glue generator and by the host's marshaller.</summary>
    public string Code => Wrap switch { Wrap.Data => "Q", Wrap.Reader => "W", _ => "" } + (Open ?? Shape switch
    {
        Shape.Void => "v",
        Shape.Bool => "z",
        Shape.I8 => "b",
        Shape.U8 => "B",
        Shape.I16 => "h",
        Shape.U16 => "H",
        Shape.I32 => "i",
        Shape.U32 => "I",
        Shape.I64 => "l",
        Shape.U64 => "L",
        Shape.F32 => "f",
        Shape.F64 => "d",
        Shape.Char => "c",
        Shape.Str => "$",
        Shape.Enum => (Is64BitEnum ? "E{" : "e{") + Names.CSharp(Clr) + "}",
        Shape.Value => "V{" + Names.CSharp(Clr) + "}",
        Shape.Array => "a" + Items[0].Code,
        Shape.Nullable => "?" + Items[0].Code,
        Shape.Delegate => "F{" + Names.CSharp(Clr) + "}("
            + string.Join(",", Parameters.Select(p => p.Code)) + ")" + Result.Code,
        Shape.Generic => "g{" + Clr.Name + "}",
        Shape.Pointer => "p{" + Names.CSharp(Clr) + "}",
        _ => "o{" + Names.CSharp(Clr) + "}",
    });

    public bool Is64BitEnum
    {
        get
        {
            var underlying = System.Enum.GetUnderlyingType(Clr);
            return underlying == typeof(long) || underlying == typeof(ulong);
        }
    }
}

internal sealed class Param
{
    public string Name;
    public Kind Kind;
    public bool ByRef;
    public bool Out;
    public bool In;
    public bool Optional;
    public bool NullDefault;

    // A reader is `ref` in C# only: Rust passes and receives it by value.
    public string Code => (Kind.Wrap == Wrap.Reader ? "&" : Out ? ">" : ByRef ? "&" : In ? "^" : "") + Kind.Code;

    /// <summary>As Code, but saying what a C# override has to declare.</summary>
    public string OverrideCode => Kind.Span && Kind.Shape == Shape.Array ? (Kind.WritableSpan ? "S" : "R") + Kind.Code : Code;
}
