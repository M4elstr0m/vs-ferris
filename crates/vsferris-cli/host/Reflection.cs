// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

using System;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using System.Reflection.Emit;

namespace VsFerrisMod;

// Finding types and members by name, for casts, generics and the escape hatch.
internal static partial class Vsf
{
    private const BindingFlags Everything = BindingFlags.Instance | BindingFlags.Static | BindingFlags.Public
        | BindingFlags.NonPublic | BindingFlags.FlattenHierarchy;

    private static readonly ConcurrentDictionary<string, Type> Types = new();

    public static Type TryNamed(string name) => Types.TryGetValue(name, out var known) ? known : Resolve(name);

    public static Type Named(string name) => TryNamed(name) ?? throw new TypeLoadException($"there is no type {name}");

    // Accepts C# spelling: "global::", dots between nested types and <> around generic arguments.
    private static Type Resolve(string name)
    {
        // A class written in Rust, known to Rust only by its own name.
        if (name.StartsWith("rust:")) return ClassType(name["rust:".Length..]);
        var text = name.Replace("global::", "").Trim();
        Type found;
        if (text == "object") found = typeof(object);
        else if (text.EndsWith("[]")) found = TryNamed(text[..^2])?.MakeArrayType();
        else if (text.IndexOf('<') is var open && open >= 0 && text.EndsWith(">"))
        {
            var arguments = Split(text[(open + 1)..^1]).Select(TryNamed).ToArray();
            var definition = Plain(text[..open] + "`" + arguments.Length);
            found = arguments.Any(a => a == null) ? null : definition?.MakeGenericType(arguments);
        }
        else found = Plain(text);
        if (found != null) Types[name] = found;
        return found;
    }

    private static IEnumerable<string> Split(string arguments)
    {
        int depth = 0, start = 0;
        for (var i = 0; i < arguments.Length; i++)
        {
            if (arguments[i] == '<') depth++;
            else if (arguments[i] == '>') depth--;
            else if (arguments[i] == ',' && depth == 0)
            {
                yield return arguments[start..i];
                start = i + 1;
            }
        }
        yield return arguments[start..];
    }

    private static Type Plain(string name)
    {
        var assemblies = AppDomain.CurrentDomain.GetAssemblies();
        while (true)
        {
            foreach (var assembly in assemblies)
            {
                var type = assembly.GetType(name);
                if (type != null) return type;
            }
            // The next dot from the right may separate a nested type.
            var dot = name.LastIndexOf('.');
            if (dot < 0) return null;
            name = name[..dot] + "+" + name[(dot + 1)..];
        }
    }

    public static object Reflect(object target, Type type, int operation, string name, object[] values)
    {
        type ??= target.GetType();
        switch (operation)
        {
            case 0:
                var candidates = Methods(type, name, target == null);
                var tick = name.IndexOf('`');
                if (tick >= 0)
                {
                    var count = int.Parse(name[(tick + 1)..]);
                    var typeArguments = values.Take(count).Cast<Type>().ToArray();
                    candidates = GenericMethods(type, name[..tick], target == null, typeArguments);
                    values = values.Skip(count).ToArray();
                }
                var (method, arguments) = Choose(candidates, values, $"{type}.{name}");
                return method.Invoke(target, arguments);
            case 1:
                return Member(type, name) switch
                {
                    FieldInfo field => field.GetValue(target),
                    PropertyInfo property => property.GetValue(target),
                    _ => throw new MissingMemberException(type.FullName, name),
                };
            case 2:
                switch (Member(type, name))
                {
                    case FieldInfo field: field.SetValue(target, Convert(values[0], field.FieldType)); break;
                    case PropertyInfo property: property.SetValue(target, Convert(values[0], property.PropertyType)); break;
                    default: throw new MissingMemberException(type.FullName, name);
                }
                return null;
            case 3:
                var constructors = type.GetConstructors(BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic);
                if (values.Length == 0 && type.IsValueType) return Activator.CreateInstance(type);
                var (constructor, given) = Choose(constructors, values, type.FullName);
                return ((ConstructorInfo)constructor).Invoke(given);
            default:
                return type.MakeGenericType(values.Cast<Type>().ToArray());
        }
    }

    private static IEnumerable<MethodBase> Methods(Type type, string name, bool isStatic)
    {
        for (var current = type; current != null; current = current.BaseType)
        {
            foreach (var method in current.GetMethods(Everything | BindingFlags.DeclaredOnly))
            {
                if (method.Name == name && method.IsStatic == isStatic && !method.ContainsGenericParameters) yield return method;
            }
        }
    }

    private static IEnumerable<MethodBase> GenericMethods(Type type, string name, bool isStatic, Type[] typeArguments)
    {
        for (var current = type; current != null; current = current.BaseType)
        {
            foreach (var method in current.GetMethods(Everything | BindingFlags.DeclaredOnly))
            {
                if (method.Name == name && method.IsStatic == isStatic && method.IsGenericMethodDefinition
                    && method.GetGenericArguments().Length == typeArguments.Length)
                {
                    yield return method.MakeGenericMethod(typeArguments);
                }
            }
        }
    }

    private static MemberInfo Member(Type type, string name)
    {
        for (var current = type; current != null; current = current.BaseType)
        {
            var found = current.GetMember(name, Everything | BindingFlags.DeclaredOnly)
                .FirstOrDefault(m => m is FieldInfo or PropertyInfo);
            if (found != null) return found;
        }
        return null;
    }

    private static (MethodBase, object[]) Choose(IEnumerable<MethodBase> candidates, object[] values, string what)
    {
        foreach (var candidate in candidates.OrderBy(c => c.GetParameters().Length))
        {
            var parameters = candidate.GetParameters();
            if (parameters.Length < values.Length || parameters.Skip(values.Length).Any(p => !p.HasDefaultValue)) continue;
            var arguments = new object[parameters.Length];
            var fits = true;
            for (var i = 0; fits && i < parameters.Length; i++)
            {
                var wanted = parameters[i].ParameterType;
                if (i >= values.Length) arguments[i] = parameters[i].DefaultValue;
                else if (values[i] == null) fits = !wanted.IsValueType || Nullable.GetUnderlyingType(wanted) != null;
                else
                {
                    try
                    {
                        arguments[i] = Convert(values[i], wanted.IsByRef ? wanted.GetElementType() : wanted);
                    }
                    catch (Exception e) when (e is InvalidCastException or FormatException or OverflowException or ArgumentException)
                    {
                        fits = false;
                    }
                }
            }
            if (fits) return (candidate, arguments);
        }
        throw new MissingMethodException($"nothing called {what} takes these {values.Length} arguments");
    }

    // ---- `base.` calls of generic overrides ----

    private static readonly ConcurrentDictionary<(Type, MethodInfo), Func<object, object[], object>> Bases = new();

    // Reflection would dispatch back to the override, so the base method is called by hand.
    public static object CallBase(object self, string name, Type[] types, object[] values)
    {
        MethodInfo found = null;
        for (var current = self.GetType().BaseType; found == null && current != null; current = current.BaseType)
        {
            found = current.GetMethods(BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.DeclaredOnly)
                .FirstOrDefault(m => m.Name == name && m.IsGenericMethodDefinition
                    && m.GetGenericArguments().Length == types.Length && m.GetParameters().Length == values.Length);
        }
        if (found == null || found.IsAbstract) return null;
        var method = found.MakeGenericMethod(types);
        var parameters = method.GetParameters();
        for (var i = 0; i < values.Length; i++) values[i] = Convert(values[i], parameters[i].ParameterType);
        return Bases.GetOrAdd((self.GetType(), method), key => Caller(key.Item1, key.Item2))(self, values);
    }

    private static Func<object, object[], object> Caller(Type type, MethodInfo method)
    {
        var caller = new DynamicMethod("base", typeof(object), new[] { typeof(object), typeof(object[]) }, type, true);
        var il = caller.GetILGenerator();
        il.Emit(OpCodes.Ldarg_0);
        il.Emit(OpCodes.Castclass, type);
        var parameters = method.GetParameters();
        for (var i = 0; i < parameters.Length; i++)
        {
            il.Emit(OpCodes.Ldarg_1);
            il.Emit(OpCodes.Ldc_I4, i);
            il.Emit(OpCodes.Ldelem_Ref);
            il.Emit(OpCodes.Unbox_Any, parameters[i].ParameterType);
        }
        il.Emit(OpCodes.Call, method);
        if (method.ReturnType == typeof(void)) il.Emit(OpCodes.Ldnull);
        else if (method.ReturnType.IsValueType || method.ReturnType.IsGenericParameter) il.Emit(OpCodes.Box, method.ReturnType);
        il.Emit(OpCodes.Ret);
        return caller.CreateDelegate<Func<object, object[], object>>();
    }

    // ---- Generic methods the bindings call with a type chosen in Rust ----

    // One place in Rust that calls a generic method. The method closed over its type arguments is
    // kept, so that only the first call with each pays for finding and building it.
    public sealed class OpenMethod
    {
        private sealed record Closed(string[] Types, MethodInvoker Invoker, ParameterInfo[] Expected);

        private readonly Type type;
        private readonly string name, parameters;
        private Closed[] known = System.Array.Empty<Closed>();

        public OpenMethod(Type type, string name, string parameters)
        {
            this.type = type;
            this.name = name;
            this.parameters = parameters;
        }

        public object Call(object target, string[] typeArguments, ref object[] values)
        {
            var closed = Find(typeArguments);
            var expected = closed.Expected;
            for (var i = 0; i < values.Length; i++)
            {
                var wanted = expected[i].ParameterType;
                values[i] = Convert(values[i], wanted.IsByRef ? wanted.GetElementType() : wanted);
            }
            if (values.Length < expected.Length)
            {
                var all = new object[expected.Length];
                values.CopyTo(all, 0);
                for (var i = values.Length; i < all.Length; i++) all[i] = expected[i].DefaultValue;
                values = all;
            }
            return closed.Invoker.Invoke(target, values.AsSpan());
        }

        private Closed Find(string[] typeArguments)
        {
            foreach (var closed in known)
            {
                if (closed.Types.AsSpan().SequenceEqual(typeArguments)) return closed;
            }
            var method = type.GetMethods(Everything)
                .Where(m => m.Name == name && m.IsGenericMethodDefinition && m.GetGenericArguments().Length == typeArguments.Length)
                .First(m => Describe(m) == parameters)
                .MakeGenericMethod(typeArguments.Select(Named).ToArray());
            var made = new Closed(typeArguments, MethodInvoker.Create(method), method.GetParameters());
            // Two threads may both add it, which costs a repeat and nothing else.
            known = known.Append(made).ToArray();
            return made;
        }
    }

    public static Type CodeType(string name) => name switch
    {
        "bool" => typeof(bool),
        "sbyte" => typeof(sbyte),
        "byte" => typeof(byte),
        "short" => typeof(short),
        "ushort" => typeof(ushort),
        "int" => typeof(int),
        "uint" => typeof(uint),
        "long" => typeof(long),
        "ulong" => typeof(ulong),
        "float" => typeof(float),
        "double" => typeof(double),
        "char" => typeof(char),
        "string" => typeof(string),
        _ => Named(name) is { IsGenericTypeDefinition: false } type ? type : typeof(object),
    };

    private static string Describe(MethodInfo method) =>
        string.Join(",", method.GetParameters().Select(p => p.ParameterType.Name));
}
