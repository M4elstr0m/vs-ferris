// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

using System.Globalization;
using System.Reflection;

namespace Bindgen;

// A declaration as the game's own source would write it, for the documentation.
internal static class CSharpSyntax
{
    private static readonly Dictionary<string, string> Keywords = new()
    {
        ["System.Void"] = "void", ["System.Boolean"] = "bool", ["System.Byte"] = "byte",
        ["System.SByte"] = "sbyte", ["System.Int16"] = "short", ["System.UInt16"] = "ushort",
        ["System.Int32"] = "int", ["System.UInt32"] = "uint", ["System.Int64"] = "long",
        ["System.UInt64"] = "ulong", ["System.Single"] = "float", ["System.Double"] = "double",
        ["System.Decimal"] = "decimal", ["System.Char"] = "char", ["System.String"] = "string",
        ["System.Object"] = "object",
    };

    private static readonly Dictionary<string, string> Operators = new()
    {
        ["op_Addition"] = "+", ["op_Subtraction"] = "-", ["op_Multiply"] = "*", ["op_Division"] = "/",
        ["op_Modulus"] = "%", ["op_Equality"] = "==", ["op_Inequality"] = "!=", ["op_LessThan"] = "<",
        ["op_GreaterThan"] = ">", ["op_LessThanOrEqual"] = "<=", ["op_GreaterThanOrEqual"] = ">=",
        ["op_UnaryNegation"] = "-", ["op_UnaryPlus"] = "+", ["op_LogicalNot"] = "!",
        ["op_BitwiseAnd"] = "&", ["op_BitwiseOr"] = "|", ["op_ExclusiveOr"] = "^",
    };

    public static string Name(Type type)
    {
        if (type.IsByRef) return Name(type.GetElementType());
        if (type.IsPointer) return Name(type.GetElementType()) + "*";
        if (type.IsArray) return Name(type.GetElementType()) + "[" + new string(',', type.GetArrayRank() - 1) + "]";
        if (type.IsGenericParameter) return type.Name;
        if (Nullable.GetUnderlyingType(type) is { } value) return Name(value) + "?";
        if (type.FullName != null && Keywords.TryGetValue(type.FullName, out var keyword)) return keyword;
        var name = type.Name.Split('`')[0];
        if (type.IsGenericType)
        {
            var arguments = type.GetGenericArguments();
            var own = type.Name.IndexOf('`') is var tick and >= 0 ? int.Parse(type.Name[(tick + 1)..]) : 0;
            if (own > 0) name += "<" + string.Join(", ", arguments.TakeLast(own).Select(Name)) + ">";
        }
        return type.IsNested ? Name(type.DeclaringType) + "." + name : name;
    }

    public static string Declaration(MemberInfo member) => member switch
    {
        Type type => Of(type),
        ConstructorInfo constructor => $"{Access(constructor)}{constructor.DeclaringType.Name.Split('`')[0]}({Parameters(constructor)})",
        MethodInfo method => Of(method),
        PropertyInfo property => Of(property),
        FieldInfo field => Of(field),
        EventInfo handled => $"{Modifiers(handled.AddMethod)}event {Name(handled.EventHandlerType)} {handled.Name};",
        _ => member.Name,
    };

    private static string Of(Type type)
    {
        var kind = type.IsInterface ? "interface"
            : type.IsEnum ? "enum"
            : type.IsValueType ? "struct"
            : type.IsAbstract && type.IsSealed ? "static class"
            : type.IsAbstract ? "abstract class"
            : "class";
        var parents = new List<Type>();
        if (type.IsClass && type.BaseType != null && type.BaseType != typeof(object)) parents.Add(type.BaseType);
        if (!type.IsEnum && !type.IsValueType)
        {
            var inherited = type.BaseType?.GetInterfaces() ?? Type.EmptyTypes;
            var all = type.GetInterfaces().Except(inherited).ToList();
            parents.AddRange(all.Where(one => !all.Any(other => other != one && other.GetInterfaces().Contains(one))));
        }
        var list = parents.Count == 0 ? "" : " : " + string.Join(", ", parents.Select(Name));
        return $"namespace {type.Namespace};\n\npublic {kind} {Name(type)}{list}";
    }

    private static string Of(MethodInfo method)
    {
        var parameters = Parameters(method);
        if (method.IsSpecialName && method.Name is "op_Implicit" or "op_Explicit")
            return $"public static {method.Name[3..].ToLowerInvariant()} operator {Name(method.ReturnType)}({parameters})";
        if (method.IsSpecialName && Operators.TryGetValue(method.Name, out var symbol))
            return $"public static {Name(method.ReturnType)} operator {symbol}({parameters})";
        var generics = method.IsGenericMethod ? "<" + string.Join(", ", method.GetGenericArguments().Select(Name)) + ">" : "";
        return $"{Modifiers(method)}{Name(method.ReturnType)} {method.Name}{generics}({parameters})";
    }

    private static string Of(PropertyInfo property)
    {
        var get = property.GetMethod;
        var set = property.SetMethod;
        // The more visible accessor speaks for the property.
        var main = get == null || (set != null && set.IsPublic && !get.IsPublic) ? set : get;
        var accessors = (get != null ? Accessor(get, main) + "get; " : "") + (set != null ? Accessor(set, main) + "set; " : "");
        var index = property.GetIndexParameters();
        var name = index.Length == 0 ? property.Name : $"this[{string.Join(", ", index.Select(p => Name(p.ParameterType) + " " + p.Name))}]";
        return $"{Modifiers(main)}{Name(property.PropertyType)} {name} {{ {accessors}}}";
    }

    private static string Accessor(MethodInfo accessor, MethodInfo main) =>
        accessor.Attributes.HasFlag(MethodAttributes.Public) == main.IsPublic && accessor.IsFamily == main.IsFamily
            ? ""
            : accessor.IsPublic ? "" : accessor.IsFamily || accessor.IsFamilyOrAssembly ? "protected " : "private ";

    private static string Of(FieldInfo field)
    {
        var access = field.IsPublic ? "public " : "protected ";
        if (field.DeclaringType.IsEnum) return $"{Name(field.DeclaringType)}.{field.Name} = {Literal(field.GetRawConstantValue())}";
        var kind = field.IsLiteral ? "const " : (field.IsStatic ? "static " : "") + (field.IsInitOnly ? "readonly " : "");
        var value = field.IsLiteral ? " = " + Literal(field.GetRawConstantValue()) : "";
        return $"{access}{kind}{Name(field.FieldType)} {field.Name}{value};";
    }

    private static string Access(MethodBase method) => method.IsPublic ? "public " : "protected ";

    private static string Modifiers(MethodInfo method)
    {
        var text = Access(method);
        if (method.IsStatic) return text + "static ";
        if (method.DeclaringType.IsInterface) return "";
        if (method.IsAbstract) return text + "abstract ";
        if (!method.IsVirtual || method.IsFinal) return text;
        return text + (method.Attributes.HasFlag(MethodAttributes.NewSlot) ? "virtual " : "override ");
    }

    private static string Parameters(MethodBase method)
    {
        var extension = method.IsStatic && method.IsDefined(typeof(System.Runtime.CompilerServices.ExtensionAttribute), false);
        return string.Join(", ", method.GetParameters().Select((parameter, at) =>
        {
            var type = parameter.ParameterType;
            var prefix = extension && at == 0 ? "this " : "";
            if (type.IsByRef) prefix += parameter.IsOut ? "out " : parameter.IsIn ? "in " : "ref ";
            if (parameter.IsDefined(typeof(ParamArrayAttribute), false)) prefix += "params ";
            var value = parameter.HasDefaultValue ? " = " + Literal(parameter.RawDefaultValue) : "";
            return $"{prefix}{Name(type)} {parameter.Name}{value}";
        }));
    }

    private static string Literal(object value) => value switch
    {
        null => "null",
        bool flag => flag ? "true" : "false",
        string text => "\"" + text.Replace("\\", "\\\\").Replace("\"", "\\\"").Replace("\n", "\\n").Replace("\r", "\\r") + "\"",
        char one => $"'\\u{(int)one:x4}'",
        float number => number.ToString(CultureInfo.InvariantCulture) + "f",
        IFormattable number => number.ToString(null, CultureInfo.InvariantCulture),
        _ => value.ToString(),
    };
}
