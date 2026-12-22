// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

using System;
using System.Buffers.Binary;
using Vintagestory.API.Common;

namespace VsFerrisMod;

// The hand-written functions the Rust runtime imports.
internal sealed partial class GuestModule
{
    internal GuestModule() => Initialize();

    private static object Object(int handle) => handle == 0 ? null : Vsf.Get(handle);

    private int rt_is(int target, int name, int length) =>
        Vsf.Is(Vsf.Get(target), Vsf.Named(Vsf.Literal(name, length))) ? 1 : 0;

    private int rt_instance_of(int target) => Vsf.Get(target) is IVsfObject made ? made.Instance : 0;

    private int rt_type_of(int target) => Vsf.Add(Vsf.Get(target).GetType());

    private int rt_dup(int target) => Vsf.Add(Vsf.Get(target));

    private void rt_free(int target) => Vsf.Free(target);

    private int rt_equals(int a, int b) => Equals(Vsf.Get(a), Vsf.Get(b)) ? 1 : 0;

    private int rt_hash(int target) => Vsf.Get(target).GetHashCode();

    private long rt_to_string(int target) => Vsf.Pack(Vsf.Get(target).ToString());

    private int rt_class_type(int id, int length) => Vsf.Add(Vsf.ClassType(Vsf.Str(id, length)));

    private int rt_construct(int id, int length, int instance, int slots) =>
        Vsf.Add(Vsf.Construct(Vsf.Str(id, length), instance, slots));

    private void rt_log(int level, int text, int length)
    {
        var logger = Vsf.Any?.Logger;
        // A job's instance logs from its own memory.
        var message = $"[{Vsf.ModId}] {System.Text.Encoding.UTF8.GetString(memory, text, length)}";
        if (logger == null) Console.WriteLine(message);
        else logger.Log(level switch
        {
            0 => EnumLogType.Error,
            1 => EnumLogType.Warning,
            2 => EnumLogType.Notification,
            _ => EnumLogType.Debug,
        }, "{0}", message);
    }

    private long rt_try(int run)
    {
        var failures = Vsf.Failures;
        var unhandled = Vsf.Unhandled;
        var call = Vsf.Begin(0);
        try
        {
            export_vsf_run(run);
        }
        catch (Exception exception)
        {
            Vsf.Fail(call, "try_call", exception);
            Vsf.Remember(exception);
        }
        finally
        {
            Vsf.End(call);
        }
        Vsf.Unhandled = unhandled;
        return Vsf.Pack(Vsf.Failures == failures ? null : Vsf.LastFailure);
    }

    private void rt_random(int destination, int length) =>
        Random.Shared.NextBytes(memory.AsSpan(destination, length));

    private int rt_api(int side) => Vsf.Add(side == 0 ? (object)Vsf.Server : Vsf.Client);

    private void rt_unsubscribe(int subscription) => ((Subscription)Vsf.Get(subscription)).Cancel();

    private int rt_asset_location(int code, int length) => Vsf.Add(new AssetLocation(Vsf.Str(code, length)));

    private int rt_find_type(int name, int length) => Vsf.Add(Vsf.TryNamed(Vsf.Str(name, length)));

    private int rt_box(int code, int length, int slots) => Vsf.Add(Vsf.ReadOptional(Vsf.Literal(code, length), slots));

    private void rt_unbox(int target, int code, int length, int slots) =>
        Vsf.WriteOptional(Vsf.Literal(code, length), slots, Vsf.Get(target));

    private int rt_reflect(int target, int onType, int operation, int name, int length, int values, int count)
    {
        var arguments = new object[count];
        for (var i = 0; i < count; i++)
        {
            var handle = BinaryPrimitives.ReadInt32LittleEndian(memory.AsSpan(values + i * 4, 4));
            arguments[i] = Object(handle);
        }
        return Vsf.Add(Vsf.Reflect(Object(target), (Type)Object(onType), operation, Vsf.Str(name, length), arguments));
    }
}
