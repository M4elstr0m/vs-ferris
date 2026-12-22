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
}

// One Harmony patch per method, fanning out to whatever Rust registered for it.
internal static class Patching
{
    private static readonly Dictionary<(MethodBase, bool), List<Closure>> Handlers = new();
    private static Harmony harmony;

    private static Harmony Instance => harmony ??= new Harmony("vsferris." + Vsf.ModId);

    public static Subscription Add(string typeName, string name, string[] parameters, bool postfix, int handler)
    {
        var type = Vsf.Named(typeName);
        var types = parameters?.Select(Vsf.Named).ToArray();
        var original = name == ".ctor"
            ? AccessTools.DeclaredConstructor(type, types ?? Type.EmptyTypes)
            : (MethodBase)AccessTools.DeclaredMethod(type, name, types) ?? AccessTools.Method(type, name, types);
        if (original == null) throw new MissingMethodException(typeName, name);
        var key = (original, postfix);
        if (!Handlers.TryGetValue(key, out var list))
        {
            Handlers[key] = list = new List<Closure>();
            var returns = original is MethodInfo info && info.ReturnType != typeof(void);
            var patch = new HarmonyMethod(typeof(Patching).GetMethod(
                (postfix ? "After" : "Before") + (returns ? "Value" : ""), BindingFlags.Static | BindingFlags.NonPublic));
            Instance.Patch(original, postfix ? null : patch, postfix ? patch : null);
        }
        // The list owns the closure: a patch stays even when Rust drops its subscription.
        var closure = new Closure(handler);
        list.Add(closure);
        return new Subscription(() => list.Remove(closure));
    }

    public static void Clear()
    {
        harmony?.UnpatchAll(harmony.Id);
        Handlers.Clear();
    }

    private static bool Run(object instance, object[] arguments, MethodBase original, ref object result, bool postfix)
    {
        lock (Vsf.Gate)
        {
            if (!Handlers.TryGetValue((original, postfix), out var list)) return true;
            var proceed = true;
            foreach (var handler in list.ToArray())
            {
                var context = new PatchContext { Instance = instance, Arguments = arguments, Result = result };
                var call = Vsf.Begin(2);
                try
                {
                    Vsf.PutObject(call.Slots, context);
                    Vsf.PutBool(call.Slots + 8, true);
                    Vsf.Invoke(handler.Id, call.Slots);
                    proceed &= postfix || Vsf.Slot(call.Slots + 8) != 0;
                    result = context.Result;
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

    private static bool Before(object __instance, object[] __args, MethodBase __originalMethod)
    {
        object result = null;
        return Run(__instance, __args, __originalMethod, ref result, false);
    }

    private static bool BeforeValue(object __instance, object[] __args, MethodBase __originalMethod, ref object __result) =>
        Run(__instance, __args, __originalMethod, ref __result, false);

    private static void After(object __instance, object[] __args, MethodBase __originalMethod)
    {
        object result = null;
        Run(__instance, __args, __originalMethod, ref result, true);
    }

    private static void AfterValue(object __instance, object[] __args, MethodBase __originalMethod, ref object __result) =>
        Run(__instance, __args, __originalMethod, ref __result, true);
}

internal sealed partial class GuestModule
{
    private int rt_patch(int typeName, int typeLength, int name, int nameLength, int parameters, int count, int postfix, int handler) =>
        Vsf.Add(Patching.Add(Vsf.Str(typeName, typeLength), Vsf.Str(name, nameLength), Vsf.Strings(parameters, count), postfix != 0, handler));

    private int rt_patch_get(int call, int index)
    {
        var context = (PatchContext)Vsf.Get(call);
        return Vsf.Add(index switch
        {
            -1 => context.Instance,
            -2 => context.Result,
            _ => context.Arguments[index],
        });
    }

    private void rt_patch_set(int call, int index, int value)
    {
        var context = (PatchContext)Vsf.Get(call);
        if (index == -2) context.Result = Object(value);
        else context.Arguments[index] = Object(value);
    }
}
