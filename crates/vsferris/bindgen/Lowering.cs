// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

using System.Text;

namespace Bindgen;

// Builds the Rust body of one host call: arguments spread over wasm parameters, then the result.
internal sealed class Lowering
{
    private readonly StringBuilder before = new();
    private readonly StringBuilder after = new();
    private readonly List<string> signature = new();
    private readonly List<string> arguments = new();
    private int count;

    public void Pass(string type, string expression)
    {
        signature.Add("p" + count++ + ": " + type);
        arguments.Add(expression);
    }

    public void Before(string statement) => before.Append("        ").Append(statement).Append('\n');

    private static string Wasm(Kind kind) => kind.Shape switch
    {
        Shape.I64 or Shape.U64 or Shape.Pointer => "i64",
        Shape.Enum => kind.Is64BitEnum ? "i64" : "i32",
        Shape.F32 => "f32",
        Shape.F64 => "f64",
        _ => "i32",
    };

    private static string Scalar(Kind kind, string value) => kind.Shape switch
    {
        Shape.I32 => value,
        Shape.F32 or Shape.F64 => value,
        Shape.I64 => value,
        Shape.Pointer => value + ".0 as i64",
        Shape.Enum => kind.Def != null ? value + ".0" : value,
        _ => value + " as " + Wasm(kind),
    };

    /// <summary>An argument typed as callers pass it (see Types.Argument).</summary>
    public void Argument(Param param, string name)
    {
        var kind = param.Kind;
        var optional = param.NullDefault;
        switch (kind.Shape)
        {
            case Shape.Str:
                Before($"let {name} = crate::rt::{(optional ? "optional_str" : "str_parts")}({name});");
                Pass("u32", name + ".0");
                Pass("u32", name + ".1");
                return;
            case Shape.Array when kind.Items[0].Shape == Shape.Str:
                Before($"let {name} = crate::rt::{(optional ? "optional_strs" : "str_array")}({name});");
                Pass("u32", name + ".ptr()");
                Pass("u32", name + ".len()");
                return;
            case Shape.Array when optional:
                Before($"let {name} = crate::rt::optional_slice({name});");
                Pass("u32", name + ".0");
                Pass("u32", name + ".1");
                return;
            case Shape.Array:
                Before($"let mut {name} = {name};");
                Before($"let {name}_parts = crate::rt::ArrayArg::parts(&mut {name});");
                Pass("u32", name + "_parts.0");
                Pass("u32", name + "_parts.1");
                return;
            case Shape.Value:
                Value(kind, name, optional);
                return;
            case Shape.Nullable:
                Pass("i32", name + ".is_some() as i32");
                Pass(Wasm(kind.Items[0]), Scalar(kind.Items[0], name + ".unwrap_or_default()"));
                return;
            case Shape.Delegate:
                Pass("u32", name);
                return;
            case Shape.Generic:
                Pass("u32", $"crate::rt::raw({name})");
                return;
            case Shape.Object or Shape.List or Shape.Map or Shape.Set:
                Before($"let {name} = crate::rt::Arg::<{Types.Bare(kind)}>::arg({name});");
                Pass("u32", name + ".raw()");
                return;
            default:
                Pass(Wasm(kind), Scalar(kind, name));
                return;
        }
    }

    /// <summary>An argument Rust already owns, as overrides receive them, being handed back to the host.</summary>
    public void Owned(Param param, string name, bool required)
    {
        var kind = param.Kind;
        switch (kind.Shape)
        {
            case Shape.Str:
                Before($"let {name} = crate::rt::str_parts(&{name});");
                Pass("u32", name + ".0");
                Pass("u32", name + ".1");
                return;
            case Shape.Array when kind.Items[0].Shape == Shape.Str:
                Before($"let {name}_refs: Vec<&str> = {name}.iter().map(String::as_str).collect();");
                Before($"let {name} = crate::rt::str_array(&{name}_refs);");
                Pass("u32", name + ".ptr()");
                Pass("u32", name + ".len()");
                return;
            case Shape.Array:
                Before($"let {name}_parts = crate::rt::slice_parts(&{name});");
                Pass("u32", name + "_parts.0");
                Pass("u32", name + "_parts.1");
                return;
            case Shape.Value:
                Value(kind, name, false);
                return;
            case Shape.Nullable:
                Pass("i32", name + ".is_some() as i32");
                Pass(Wasm(kind.Items[0]), Scalar(kind.Items[0], name + ".unwrap_or_default()"));
                return;
            default:
                if (kind.IsReference)
                    Pass("u32", required ? $"crate::rt::raw(&{name})" : $"crate::rt::raw_option(&{name})");
                else Pass(Wasm(kind), Scalar(kind, name));
                return;
        }
    }

    private void Value(Kind kind, string name, bool optional)
    {
        if (optional)
        {
            Before($"let {name}_present = {name}.is_some() as i32;");
            Before($"let {name} = {name}.unwrap_or_default();");
            Pass("i32", name + "_present");
        }
        else Pass("i32", "1");
        var component = kind.Clr.Name switch { "Vec3d" => "f64", "Vec3f" => "f32", _ => "i32" };
        Pass(component, name + ".x");
        Pass(component, name + ".y");
        Pass(component, name + ".z");
        if (kind.Clr.Name == "BlockPos") Pass("i32", name + ".dimension");
    }

    /// <summary>A ref or out argument: the host reads and writes it through a small buffer.</summary>
    public void Reference(string name, int width, bool input, string type)
    {
        Before($"let mut {name}_slot = [0u64; {width}];");
        if (input) Before($"unsafe {{ crate::rt::Slot::lend({name}, {name}_slot.as_mut_ptr()) }};");
        Pass("u32", name + "_slot.as_mut_ptr() as u32");
        var load = $"unsafe {{ <{type} as crate::rt::Slot>::load({name}_slot.as_ptr()) }}";
        if (input) after.Append($"        *{name} = {load};\n");
    }

    public void Self(string expression) => Pass("u32", expression);

    public string Build(string spec, Kind result, string resultType, IReadOnlyList<(string Name, string Type)> outputs, string message)
    {
        var body = new StringBuilder();
        var direct = result.Shape != Shape.Void && result.Shape is not (Shape.Str or Shape.Value or Shape.Array or Shape.Nullable);
        var packed = result.Shape == Shape.Str;
        var buffered = result.Shape is Shape.Value or Shape.Array or Shape.Nullable;
        if (buffered)
        {
            Before($"let mut ret = [0u64; {result.Width}];");
            Pass("u32", "ret.as_mut_ptr() as u32");
        }
        var returns = packed ? " -> i64" : direct ? " -> " + (result.IsReference || result.Shape == Shape.Generic ? "u32" : Wasm(result)) : "";
        body.Append("        let host = crate::import!(\"").Append(spec).Append("\", fn(")
            .Append(string.Join(", ", signature)).Append(')').Append(returns).Append(");\n");
        body.Append(before);
        body.Append("        ").Append(returns.Length > 0 ? "let value = " : "").Append("unsafe { host(")
            .Append(string.Join(", ", arguments)).Append(") };\n");
        body.Append(after);

        string lifted = null;
        if (packed) lifted = "crate::rt::string(value)";
        else if (buffered) lifted = $"unsafe {{ <{resultType} as crate::rt::Slot>::load(ret.as_ptr()) }}";
        else if (direct) lifted = Lift(result, resultType, message);

        var results = new List<string>();
        if (lifted != null) results.Add(lifted);
        foreach (var (name, type) in outputs)
            results.Add($"unsafe {{ <{type} as crate::rt::Slot>::load({name}_slot.as_ptr()) }}");
        if (results.Count == 1) body.Append("        ").Append(results[0]).Append('\n');
        else if (results.Count > 1) body.Append("        (").Append(string.Join(", ", results)).Append(")\n");
        return body.ToString();
    }

    private static string Lift(Kind result, string type, string message)
    {
        if (result.Shape is Shape.List or Shape.Map or Shape.Set && !type.StartsWith("Option<", StringComparison.Ordinal))
            return "crate::rt::object(value).unwrap_or_default()";
        if (result.IsReference || result.Shape == Shape.Generic)
            return type.StartsWith("Option<", StringComparison.Ordinal)
                ? "crate::rt::object(value)"
                : $"crate::rt::required(value, \"{message}\")";
        return result.Shape switch
        {
            Shape.Bool => "value != 0",
            Shape.I32 or Shape.I64 or Shape.F32 or Shape.F64 => "value",
            Shape.Enum => result.Def != null ? $"{type}(value)" : "value",
            Shape.Char => "char::from_u32(value as u32).unwrap_or_default()",
            Shape.Pointer => "crate::rt::NativePtr(value as u64)",
            _ => "value as " + type,
        };
    }
}
