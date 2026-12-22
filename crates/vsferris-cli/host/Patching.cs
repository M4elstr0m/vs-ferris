// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using HarmonyLib;
using Vintagestory.API.Common;

namespace VsFerrisMod;

internal sealed class PatchContext
{
    public object Instance;
    public object[] Arguments;
    public object Result;
    public Exception Exception;
}

// One Harmony patch per method and kind, fanning out to whatever Rust registered for it.
internal static class Patching
{
    private enum Kind { Prefix, Postfix, Finalizer, Transpiler }

    private static readonly Dictionary<(MethodBase, Kind), List<Closure>> Handlers = new();
    private static Harmony harmony;

    private static Harmony Instance => harmony ??= new Harmony("vsferris." + Vsf.ModId);

    public static Subscription Add(string typeName, string name, string[] parameters, int kindIndex, int handler)
    {
        var kind = (Kind)kindIndex;
        var type = Vsf.Named(typeName);
        var types = parameters?.Select(Vsf.Named).ToArray();
        var original = name == ".ctor"
            ? AccessTools.DeclaredConstructor(type, types ?? Type.EmptyTypes)
            : (MethodBase)AccessTools.DeclaredMethod(type, name, types) ?? AccessTools.Method(type, name, types);
        if (original == null) throw new MissingMethodException(typeName, name);
        var key = (original, kind);
        var patched = Handlers.TryGetValue(key, out var list);
        if (!patched) Handlers[key] = list = new List<Closure>();
        // The list owns the closure: a patch stays even when Rust drops its subscription.
        var closure = new Closure(handler);
        list.Add(closure);
        // A transpiler only runs while patching, so a new one means patching again.
        if (kind == Kind.Transpiler) Rewrite(original, patched);
        else if (!patched) Apply(original, kind);
        return new Subscription(() =>
        {
            list.Remove(closure);
            if (kind == Kind.Transpiler) Rewrite(original, true);
        });
    }

    private static HarmonyMethod Method(string name) =>
        new(typeof(Patching).GetMethod(name, BindingFlags.Static | BindingFlags.NonPublic));

    private static void Apply(MethodBase original, Kind kind)
    {
        var suffix = original is MethodInfo info && info.ReturnType != typeof(void) ? "Value" : "";
        switch (kind)
        {
            case Kind.Prefix: Instance.Patch(original, prefix: Method("Before" + suffix)); break;
            case Kind.Postfix: Instance.Patch(original, postfix: Method("After" + suffix)); break;
            case Kind.Finalizer: Instance.Patch(original, finalizer: Method("Finally" + suffix)); break;
            default: Instance.Patch(original, transpiler: Method("Transpile")); break;
        }
    }

    private static void Rewrite(MethodBase original, bool patched)
    {
        if (patched) Instance.Unpatch(original, Method("Transpile").method);
        Apply(original, Kind.Transpiler);
    }

    public static void Clear()
    {
        harmony?.UnpatchAll(harmony.Id);
        Handlers.Clear();
    }

    private static bool Run(PatchContext context, MethodBase original, Kind kind)
    {
        lock (Vsf.Gate)
        {
            if (!Handlers.TryGetValue((original, kind), out var list)) return true;
            var proceed = true;
            foreach (var handler in list.ToArray())
            {
                var call = Vsf.Begin(2);
                try
                {
                    Vsf.PutObject(call.Slots, context);
                    Vsf.PutBool(call.Slots + 8, true);
                    Vsf.Invoke(handler.Id, call.Slots);
                    proceed &= kind != Kind.Prefix || Vsf.Slot(call.Slots + 8) != 0;
                }
                catch (Exception exception)
                {
                    Vsf.Fail(call, "patch of " + original.Name, exception);
                }
                finally
                {
                    Vsf.End(call);
                }
            }
            return proceed;
        }
    }

    private static bool Before(object __instance, object[] __args, MethodBase __originalMethod) =>
        Run(new PatchContext { Instance = __instance, Arguments = __args }, __originalMethod, Kind.Prefix);

    private static bool BeforeValue(object __instance, object[] __args, MethodBase __originalMethod, ref object __result)
    {
        var context = new PatchContext { Instance = __instance, Arguments = __args, Result = __result };
        var proceed = Run(context, __originalMethod, Kind.Prefix);
        __result = context.Result;
        return proceed;
    }

    private static void After(object __instance, object[] __args, MethodBase __originalMethod) =>
        Run(new PatchContext { Instance = __instance, Arguments = __args }, __originalMethod, Kind.Postfix);

    private static void AfterValue(object __instance, object[] __args, MethodBase __originalMethod, ref object __result)
    {
        var context = new PatchContext { Instance = __instance, Arguments = __args, Result = __result };
        Run(context, __originalMethod, Kind.Postfix);
        __result = context.Result;
    }

    private static Exception Finally(object __instance, object[] __args, MethodBase __originalMethod, Exception __exception)
    {
        var context = new PatchContext { Instance = __instance, Arguments = __args, Exception = __exception };
        Run(context, __originalMethod, Kind.Finalizer);
        return context.Exception;
    }

    private static Exception FinallyValue(object __instance, object[] __args, MethodBase __originalMethod, Exception __exception,
        ref object __result)
    {
        var context = new PatchContext { Instance = __instance, Arguments = __args, Result = __result, Exception = __exception };
        Run(context, __originalMethod, Kind.Finalizer);
        __result = context.Result;
        return context.Exception;
    }

    private static IEnumerable<CodeInstruction> Transpile(IEnumerable<CodeInstruction> instructions, MethodBase __originalMethod)
    {
        var code = instructions.Cast<object>().ToList();
        Run(new PatchContext { Instance = code }, __originalMethod, Kind.Transpiler);
        return code.Cast<CodeInstruction>().ToList();
    }
}

internal sealed partial class GuestModule
{
    private int rt_patch(int typeName, int typeLength, int name, int nameLength, int parameters, int count, int kind, int handler) =>
        Vsf.Add(Patching.Add(Vsf.Str(typeName, typeLength), Vsf.Str(name, nameLength), Vsf.Strings(parameters, count), kind, handler));

    private int rt_patch_get(int call, int index)
    {
        var context = (PatchContext)Vsf.Get(call);
        return Vsf.Add(index switch
        {
            -1 => context.Instance,
            -2 => context.Result,
            -3 => context.Exception,
            _ => context.Arguments[index],
        });
    }

    private void rt_patch_set(int call, int index, int value)
    {
        var context = (PatchContext)Vsf.Get(call);
        if (index == -2) context.Result = Object(value);
        else if (index == -3) context.Exception = (Exception)Object(value);
        else context.Arguments[index] = Object(value);
    }
}
