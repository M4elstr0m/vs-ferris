// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

using System;
using System.Buffers.Binary;
using System.Collections;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.Linq;
using System.Linq.Expressions;
using System.Reflection;
using System.Reflection.Emit;

namespace VsFerrisMod;

// A Rust closure on its way to becoming a delegate of a type only known at run time.
internal sealed class RustCallback
{
    private readonly Closure closure;
    private readonly int arity;

    public RustCallback(int closure, int arity)
    {
        this.closure = new Closure(closure);
        this.arity = arity;
    }

    public Delegate As(Type type)
    {
        var invoke = type.GetMethod("Invoke");
        var parameters = invoke.GetParameters().Select(p => Expression.Parameter(p.ParameterType)).ToArray();
        if (parameters.Length != arity) throw new InvalidCastException($"a closure of {arity} arguments is not a {type}");
        Expression body = Expression.Call(Expression.Constant(this), nameof(Run), null,
            Expression.NewArrayInit(typeof(object), parameters.Select(p => Expression.Convert(p, typeof(object)))));
        if (invoke.ReturnType != typeof(void))
            body = Expression.Call(typeof(Vsf), nameof(Vsf.As), new[] { invoke.ReturnType }, body);
        return Expression.Lambda(type, body, parameters).Compile();
    }

    public object Run(object[] arguments)
    {
        lock (Vsf.Gate)
        {
            var call = Vsf.Begin(arguments.Length + 1);
            try
            {
                for (var i = 0; i < arguments.Length; i++) Vsf.PutObject(call.Slots + i * 8, arguments[i]);
                Vsf.Put(call.Slots + arguments.Length * 8, 0);
                Vsf.Invoke(closure.Id, call.Slots);
                var result = Vsf.SlotInt(call.Slots + arguments.Length * 8);
                return result == 0 ? null : Vsf.Take(result);
            }
            catch (Exception e)
            {
                Vsf.Fail(call, "a callback", e);
                return null;
            }
            finally
            {
                Vsf.End(call);
            }
        }
    }
}

// Members of generic types, generic methods, and whatever the compiled C# cannot name.
internal static partial class Vsf
{
    private const BindingFlags Exact = BindingFlags.Instance | BindingFlags.Static | BindingFlags.Public
        | BindingFlags.NonPublic | BindingFlags.DeclaredOnly;

    public enum Operation { Call, Subscribe, GetField, SetField, Construct }

    // What one call site in Rust asks for: its static strings, by address and length.
    public readonly record struct SiteKey(long Type, long Member, long Signature, long First, long Second, long Third);

    // A member found and closed over its type arguments, so that only the first call pays for it.
    public sealed class Site
    {
        public Operation Operation;
        public FieldInfo Field;
        public EventInfo Event;
        public MethodInvoker Method;
        public ConstructorInvoker Constructor;
        public Func<object, object[], object> Spans;
        public Type[] Wanted;
        public bool[] ByReference;
        public bool[] Out;
        public string Name;
    }

    public static readonly ConcurrentDictionary<SiteKey, Site> Sites = new();

    private sealed record Seen(SiteKey Key, Site Site);

    private static readonly Seen[] RecentSites = new Seen[256];

    // Hashing the whole key on every call would cost more than the call it finds.
    public static Site Known(in SiteKey key)
    {
        ref var recent = ref RecentSites[(uint)((key.Member >> 32) * 31 + key.First) % 256];
        var seen = recent;
        if (seen != null && seen.Key.Equals(key)) return seen.Site;
        if (!Sites.TryGetValue(key, out var site)) return null;
        recent = new Seen(key, site);
        return site;
    }

    public static Site Resolve(Operation operation, string typeName, string member, string signature, string[] typeNames)
    {
        var definition = Named(typeName);
        var arity = definition.IsGenericTypeDefinition ? definition.GetGenericArguments().Length : 0;
        var chosen = typeNames.Select(CodeType).ToArray();
        var type = arity > 0 ? definition.MakeGenericType(chosen[..arity]) : definition;
        var site = new Site { Operation = operation, Name = typeName + "." + member, ByReference = Array.Empty<bool>() };
        switch (operation)
        {
            case Operation.Subscribe:
                site.Event = type.GetEvent(member, Exact);
                return site;
            case Operation.GetField:
            case Operation.SetField:
                site.Field = type.GetField(member, Exact);
                return site;
        }

        var methodArguments = chosen[arity..];
        var found = Find(definition, member, signature, methodArguments.Length);
        if (arity > 0) found = MethodBase.GetMethodFromHandle(found.MethodHandle, type.TypeHandle);
        if (found is MethodInfo generic && generic.IsGenericMethodDefinition) found = generic.MakeGenericMethod(methodArguments);

        var parameters = found.GetParameters();
        site.Wanted = new Type[parameters.Length];
        site.ByReference = new bool[parameters.Length];
        site.Out = new bool[parameters.Length];
        var spans = false;
        for (var i = 0; i < parameters.Length; i++)
        {
            var wanted = parameters[i].ParameterType;
            if (wanted.IsByRef)
            {
                wanted = wanted.GetElementType();
                site.ByReference[i] = true;
            }
            site.Out[i] = parameters[i].IsOut;
            if (wanted.IsByRefLike)
            {
                spans = true;
                wanted = wanted.GetGenericArguments()[0].MakeArrayType();
            }
            site.Wanted[i] = wanted;
        }
        if (found is ConstructorInfo constructor) site.Constructor = ConstructorInvoker.Create(constructor);
        else if (spans) site.Spans = SpanCaller((MethodInfo)found);
        else site.Method = MethodInvoker.Create(found);
        return site;
    }

    // `values` holds the arguments on the way in and, for `ref` and `out` ones, the results on the way out.
    public static object Run(Site site, object target, object[] values)
    {
        switch (site.Operation)
        {
            case Operation.Subscribe:
                var handled = site.Event;
                var handler = (Delegate)Convert(values[0], handled.EventHandlerType);
                handled.AddEventHandler(target, handler);
                return new Subscription(() => handled.RemoveEventHandler(target, handler));
            case Operation.GetField:
                return site.Field.GetValue(target);
            case Operation.SetField:
                site.Field.SetValue(target, Convert(values[0], site.Field.FieldType));
                return null;
        }

        var arguments = new object[site.Wanted.Length];
        for (var i = 0; i < arguments.Length; i++)
        {
            if (!site.Out[i]) arguments[i] = Convert(values[i], site.Wanted[i]);
        }

        var result = site.Constructor != null ? site.Constructor.Invoke(arguments.AsSpan())
            : site.Spans != null ? site.Spans(target, arguments)
            : site.Method.Invoke(target, arguments.AsSpan());

        for (var i = 0; i < arguments.Length; i++)
        {
            if (site.ByReference[i]) values[i] = arguments[i];
            // A list converted on the way in gets back what the game did to the copy.
            else if (arguments[i] is IList made && values[i] is IList given && !ReferenceEquals(made, given)
                && made.Count == given.Count && !given.IsReadOnly)
            {
                for (var j = 0; j < made.Count; j++) given[j] = made[j];
            }
        }
        return result;
    }

    private static MethodBase Find(Type definition, string member, string signature, int generics)
    {
        IEnumerable<MethodBase> candidates = member == ".ctor"
            ? definition.GetConstructors(Exact)
            : definition.GetMethods(Exact).Where(m => m.Name == member
                && (m.IsGenericMethodDefinition ? m.GetGenericArguments().Length : 0) == generics);
        return candidates.FirstOrDefault(m => string.Join(",", m.GetParameters().Select(p => p.ParameterType.ToString())) == signature)
            ?? throw new MissingMethodException(definition.FullName, member);
    }

    // Reflection cannot pass a Span, so those calls are compiled.
    private static Func<object, object[], object> SpanCaller(MethodInfo method)
    {
        var caller = new DynamicMethod("span", typeof(object), new[] { typeof(object), typeof(object[]) }, typeof(Vsf), true);
        var il = caller.GetILGenerator();
        if (!method.IsStatic)
        {
            il.Emit(OpCodes.Ldarg_0);
            il.Emit(OpCodes.Castclass, method.DeclaringType);
        }
        var parameters = method.GetParameters();
        for (var i = 0; i < parameters.Length; i++)
        {
            var wanted = parameters[i].ParameterType;
            il.Emit(OpCodes.Ldarg_1);
            il.Emit(OpCodes.Ldc_I4, i);
            il.Emit(OpCodes.Ldelem_Ref);
            if (wanted.IsByRefLike)
            {
                var array = wanted.GetGenericArguments()[0].MakeArrayType();
                il.Emit(OpCodes.Castclass, array);
                il.Emit(OpCodes.Call, wanted.GetMethod("op_Implicit", new[] { array }));
            }
            else il.Emit(OpCodes.Unbox_Any, wanted.IsPointer ? typeof(IntPtr) : wanted);
        }
        il.Emit(method.IsStatic ? OpCodes.Call : OpCodes.Callvirt, method);
        if (method.ReturnType == typeof(void)) il.Emit(OpCodes.Ldnull);
        else if (method.ReturnType.IsValueType || method.ReturnType.IsGenericParameter) il.Emit(OpCodes.Box, method.ReturnType);
        il.Emit(OpCodes.Ret);
        return caller.CreateDelegate<Func<object, object[], object>>();
    }

    public static bool Is(object value, Type type)
    {
        if (!type.IsGenericTypeDefinition) return type.IsInstanceOfType(value);
        if (value == null) return false;
        if (type.IsInterface)
            return value.GetType().GetInterfaces().Any(i => i.IsGenericType && i.GetGenericTypeDefinition() == type);
        for (var current = value.GetType(); current != null; current = current.BaseType)
        {
            if (current.IsGenericType && current.GetGenericTypeDefinition() == type) return true;
        }
        return false;
    }
}

internal sealed partial class GuestModule
{
    private int rt_callback(int closure, int arity) => Vsf.Add(new RustCallback(closure, arity));

    private int rt_invoke(int operation, int type, int typeLength, int member, int memberLength, int signature, int signatureLength,
        int types, int typeCount, int target, int values, int count, int outs)
    {
        Together();
        var given = count == 0 ? Array.Empty<object>() : new object[count];
        for (var i = 0; i < count; i++)
            given[i] = Object(BinaryPrimitives.ReadInt32LittleEndian(memory.AsSpan(values + i * 4, 4)));
        Vsf.Site site = null;
        try
        {
            long Chosen(int i) => i < typeCount ? BinaryPrimitives.ReadInt64LittleEndian(memory.AsSpan(types + i * 8, 8)) : 0;
            var key = new Vsf.SiteKey((long)type << 32 | (uint)typeLength, (long)member << 32 | (uint)memberLength,
                (long)signature << 32 | (uint)signatureLength, Chosen(0), Chosen(1), Chosen(2));
            site = typeCount > 3 ? null : Vsf.Known(key);
            if (site == null)
            {
                site = Vsf.Resolve((Vsf.Operation)operation, Vsf.Literal(type, typeLength), Vsf.Literal(member, memberLength),
                    Vsf.Literal(signature, signatureLength), Vsf.LiteralList(types, typeCount));
                if (typeCount <= 3) Vsf.Sites[key] = site;
            }
            var result = Vsf.Run(site, Object(target), given);
            for (var i = 0; i < site.ByReference.Length; i++)
            {
                if (site.ByReference[i]) BinaryPrimitives.WriteInt32LittleEndian(memory.AsSpan(outs + i * 4, 4), Vsf.Add(given[i]));
            }
            return Vsf.Add(result);
        }
        catch (Exception e)
        {
            Vsf.Threw(site?.Name ?? Vsf.Literal(type, typeLength) + "." + Vsf.Literal(member, memberLength), e);
            return default;
        }
    }
}
