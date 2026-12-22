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

    private enum Operation { Call, Subscribe, GetField, SetField, Construct }

    private static readonly ConcurrentDictionary<(Type, string, string, int), MethodBase> Found = new();
    private static readonly ConcurrentDictionary<MethodInfo, Func<object, object[], object>> SpanCallers = new();

    // `values` holds the arguments on the way in and, for `ref` and `out` ones, the results on the way out.
    public static object Dynamic(int operation, string typeName, string member, string signature, string[] typeNames,
        object target, object[] values, out bool[] byReference)
    {
        byReference = new bool[values.Length];
        var definition = Named(typeName);
        var arity = definition.IsGenericTypeDefinition ? definition.GetGenericArguments().Length : 0;
        var chosen = typeNames.Select(CodeType).ToArray();
        var type = arity > 0 ? definition.MakeGenericType(chosen[..arity]) : definition;
        switch ((Operation)operation)
        {
            case Operation.Subscribe:
                var handled = type.GetEvent(member, Exact);
                var handler = (Delegate)Convert(values[0], handled.EventHandlerType);
                handled.AddEventHandler(target, handler);
                return new Subscription(() => handled.RemoveEventHandler(target, handler));
            case Operation.GetField:
                return type.GetField(member, Exact).GetValue(target);
            case Operation.SetField:
                var field = type.GetField(member, Exact);
                field.SetValue(target, Convert(values[0], field.FieldType));
                return null;
        }

        var methodArguments = chosen[arity..];
        var found = Found.GetOrAdd((definition, member, signature, methodArguments.Length), Find);
        if (arity > 0) found = MethodBase.GetMethodFromHandle(found.MethodHandle, type.TypeHandle);
        if (found is MethodInfo generic && generic.IsGenericMethodDefinition) found = generic.MakeGenericMethod(methodArguments);

        var parameters = found.GetParameters();
        var arguments = new object[parameters.Length];
        var spans = false;
        for (var i = 0; i < parameters.Length; i++)
        {
            var wanted = parameters[i].ParameterType;
            if (wanted.IsByRef)
            {
                wanted = wanted.GetElementType();
                byReference[i] = true;
            }
            if (parameters[i].IsOut) continue;
            if (wanted.IsByRefLike)
            {
                spans = true;
                wanted = wanted.GetGenericArguments()[0].MakeArrayType();
            }
            arguments[i] = Convert(values[i], wanted);
        }

        object result;
        if (found is ConstructorInfo constructor)
            result = constructor.Invoke(BindingFlags.DoNotWrapExceptions, null, arguments, null);
        else if (spans)
            result = SpanCallers.GetOrAdd((MethodInfo)found, SpanCaller)(target, arguments);
        else
            result = found.Invoke(target, BindingFlags.DoNotWrapExceptions, null, arguments, null);

        for (var i = 0; i < parameters.Length; i++)
        {
            if (byReference[i]) values[i] = arguments[i];
            // A list converted on the way in gets back what the game did to the copy.
            else if (arguments[i] is IList made && values[i] is IList given && !ReferenceEquals(made, given)
                && made.Count == given.Count && !given.IsReadOnly)
            {
                for (var j = 0; j < made.Count; j++) given[j] = made[j];
            }
        }
        return result;
    }

    private static MethodBase Find((Type Definition, string Member, string Signature, int Generics) key)
    {
        IEnumerable<MethodBase> candidates = key.Member == ".ctor"
            ? key.Definition.GetConstructors(Exact)
            : key.Definition.GetMethods(Exact).Where(m => m.Name == key.Member
                && (m.IsGenericMethodDefinition ? m.GetGenericArguments().Length : 0) == key.Generics);
        return candidates.FirstOrDefault(m => string.Join(",", m.GetParameters().Select(p => p.ParameterType.ToString())) == key.Signature)
            ?? throw new MissingMethodException(key.Definition.FullName, key.Member);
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
            else il.Emit(OpCodes.Unbox_Any, wanted);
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
        var given = new object[count];
        for (var i = 0; i < count; i++)
            given[i] = Object(BinaryPrimitives.ReadInt32LittleEndian(memory.AsSpan(values + i * 4, 4)));
        var typeName = Vsf.Literal(type, typeLength);
        var memberName = Vsf.Literal(member, memberLength);
        try
        {
            var result = Vsf.Dynamic(operation, typeName, memberName, Vsf.Literal(signature, signatureLength),
                Vsf.LiteralList(types, typeCount), Object(target), given, out var byReference);
            for (var i = 0; i < count; i++)
            {
                if (byReference[i]) BinaryPrimitives.WriteInt32LittleEndian(memory.AsSpan(outs + i * 4, 4), Vsf.Add(given[i]));
            }
            return Vsf.Add(result);
        }
        catch (Exception e)
        {
            Vsf.Threw(typeName + "." + memberName, e);
            return default;
        }
    }
}
