// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

using System.Reflection;

namespace Bindgen;

// What a binding is called in the names file: the member and the parameters Rust passes to it, so
// that a method gaining an optional parameter keeps the name of its shorter form.
internal static class Keys
{
    private const BindingFlags Declared = BindingFlags.Instance | BindingFlags.Static | BindingFlags.Public
        | BindingFlags.NonPublic | BindingFlags.DeclaredOnly;

    // Two assemblies may each have a type of one name.
    public static string Scope(Type type) => type.Assembly.GetName().Name + "::" + type.FullName;

    public static string Method(MethodBase method, int passed, Type owner)
    {
        var generics = method.IsGenericMethodDefinition ? "`" + method.GetGenericArguments().Length : "";
        var result = method.Name is "op_Implicit" or "op_Explicit" ? ":" + ((MethodInfo)method).ReturnType : "";
        return From(method, owner) + method.Name + generics + "(" + Types(method.GetParameters().Take(passed)) + ")" + result;
    }

    public static string Get(MemberInfo member, Type owner) => "get " + From(member, owner) + member.Name + Indexes(member);

    public static string Set(MemberInfo member, Type owner) => "set " + From(member, owner) + member.Name + Indexes(member);

    public static string Constant(FieldInfo field, Type owner) => "const " + From(field, owner) + field.Name;

    public static string Event(MemberInfo member, Type owner) => "event " + From(member, owner) + member.Name;

    private static string From(MemberInfo member, Type owner) =>
        member.DeclaringType == owner ? "" : member.DeclaringType + "::";

    private static string Types(IEnumerable<ParameterInfo> parameters) =>
        string.Join(",", parameters.Select(p => Spelled(p.ParameterType)));

    // Rust passes a `BinaryReader` for the reader 1.23 reads saved bytes with, so the name stays.
    private static string Spelled(Type type) => type.ToString() == "Vintagestory.API.Datastructures.BinarySpanReader&"
        ? typeof(BinaryReader).ToString()
        : type.ToString();

    private static string Indexes(MemberInfo member) =>
        member is PropertyInfo property && property.GetIndexParameters() is { Length: > 0 } indexes
            ? "[" + Types(indexes) + "]"
            : "";

    // Every key the members of these types could be bound under.
    public static HashSet<string> Live(IEnumerable<Type> sources, Type owner, IEnumerable<MethodInfo> extensions = null)
    {
        var live = new HashSet<string>();
        foreach (var source in sources)
        {
            foreach (var method in source.GetMethods(Declared).Cast<MethodBase>().Concat(source.GetConstructors(Declared)))
                Add(method);
            foreach (var property in source.GetProperties(Declared))
            {
                live.Add(Get(property, owner));
                live.Add(Set(property, owner));
            }
            foreach (var field in source.GetFields(Declared))
            {
                live.Add(Get(field, owner));
                live.Add(Set(field, owner));
                live.Add(Constant(field, owner));
                live.Add(Event(field, owner));
            }
            foreach (var handled in source.GetEvents(Declared)) live.Add(Event(handled, owner));
        }
        foreach (var method in extensions ?? Enumerable.Empty<MethodInfo>()) Add(method);
        return live;

        void Add(MethodBase method)
        {
            var count = method.GetParameters().Length;
            var required = count;
            while (required > 0 && method.GetParameters()[required - 1].IsOptional) required--;
            for (var passed = required; passed <= count; passed++) live.Add(Method(method, passed, owner));
        }
    }
}
