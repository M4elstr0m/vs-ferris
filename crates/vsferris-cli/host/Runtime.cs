// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

using System;
using System.Collections.Concurrent;
using System.Collections.Generic;
using Vintagestory.API.Client;
using Vintagestory.API.Common;
using Vintagestory.API.Datastructures;
using Vintagestory.API.Server;

namespace VsFerrisMod;

// Owns the one instance of the Rust module, the objects it holds, and every way into it.
internal static partial class Vsf
{
    // The module is single threaded and the game is not: all entry goes through this lock.
    public static readonly System.Threading.Lock Gate = new();

    private static GuestModule guest;
    private static int slotBase;
    private static int slotTop;
    private static int depth;
    private static readonly ConcurrentQueue<(bool Closure, int Id)> Released = new();
    // Asked on every call, where looking into the queue would cost more than the call.
    private static volatile bool releasing;
    // Where the module keeps the object whose method is running.
    private static int current;

    public static string ModId = "vsferris";
    public static ICoreServerAPI Server;
    public static ICoreClientAPI Client;

    public static ICoreAPI Any => (ICoreAPI)Server ?? Client;

    public static GuestModule Guest => guest ?? Start();

    private static GuestModule Start()
    {
        guest = new GuestModule();
        guest.export_vsf_init();
        slotBase = guest.export_vsf_slots();
        current = guest.export_vsf_current();
        return guest;
    }

    public readonly struct Call
    {
        public readonly GuestModule.Checkpoint Checkpoint;
        public readonly long Mark;
        public readonly int Top;
        public readonly int Slots;

        public Call(GuestModule.Checkpoint checkpoint, long mark, int top, int slots)
        {
            Checkpoint = checkpoint;
            Mark = mark;
            Top = top;
            Slots = slots;
        }
    }

    /// <summary>Reserves slots for one call into Rust. Must be paired with <see cref="End"/>.</summary>
    public static Call Begin(int slots)
    {
        var module = Guest;
        if (releasing && depth == 0) Release();
        var checkpoint = module.Save();
        var mark = Slot(current);
        var top = slotTop;
        if (top + slots > 16 * 1024) throw new InvalidOperationException("calls between C# and Rust are nested too deeply");
        slotTop += slots;
        depth++;
        return new Call(checkpoint, mark, top, slotBase + top * 8);
    }

    public static void End(Call call)
    {
        slotTop = call.Top;
        depth--;
    }

    /// <summary>A call into Rust that the game did not ask for by name.</summary>
    public static void Run(string what, Action call) => Run(what, _ => call());

    private static void Run(string what, Action<Call> call)
    {
        lock (Gate)
        {
            var started = Begin(1);
            try
            {
                call(started);
            }
            catch (Exception exception)
            {
                Fail(started, what, exception);
            }
            finally
            {
                End(started);
            }
        }
    }

    /// <summary>A call into Rust about one object of the game's.</summary>
    public static void Run(string what, object about, Action<int> call) => Run(what, started =>
    {
        PutObject(started.Slots, about);
        call(started.Slots);
    });

#if !VSF_BEFORE_1_23
    public delegate void SpanAction(ref BinarySpanReader reader);

    public delegate T SpanFunc<out T>(ref BinarySpanReader reader);

    // The game's own adapter reads a MemoryStream from its start and leaves its position alone.
    public static T ReadSpan<T>(System.IO.BinaryReader reader, SpanFunc<T> read)
    {
        var stream = reader.BaseStream;
        var start = stream.Position;
        ReadOnlySpan<byte> rest;
        if (stream is System.IO.MemoryStream memory && memory.TryGetBuffer(out var held)) rest = held.AsSpan((int)start);
        else
        {
            var copy = new byte[stream.Length - start];
            stream.ReadExactly(copy);
            rest = copy;
        }
        var span = new BinarySpanReader(rest);
        var result = read(ref span);
        stream.Position = start + span.CurrentOffset;
        return result;
    }

    public static void ReadSpan(System.IO.BinaryReader reader, SpanAction read) =>
        ReadSpan(reader, (ref BinarySpanReader span) =>
        {
            read(ref span);
            return 0;
        });
#endif

    /// <summary>Keeps a mod system's fields with the world.</summary>
    public static void Keep(ICoreServerAPI api, string name, Action<ITreeAttribute> save, Action<ITreeAttribute> load)
    {
        var key = $"{ModId}:saved:{name}";
        api.Event.SaveGameLoaded += () =>
        {
            var bytes = api.WorldManager.SaveGame.GetData(key);
            if (bytes == null) return;
#if VSF_BEFORE_1_23
            load(TreeAttribute.CreateFromBytes(bytes));
#else
            load(TreeAttribute.CreateFromBytes(new ReadOnlySpan<byte>(bytes)));
#endif
        };
        api.Event.GameWorldSave += () =>
        {
            var tree = new TreeAttribute();
            save(tree);
            api.WorldManager.SaveGame.StoreData(key, tree.ToBytes());
        };
    }

    // A panic or an exception leaves the module mid-call: put its stack back and carry on.
    public static void Fail(Call call, string what, Exception exception)
    {
        guest.Restore(call.Checkpoint);
        Put(current, call.Mark);
        Any?.Logger.Error("{0}", $"[{ModId}] {what} failed: {exception}");
    }

    // A failed call into the game answers Rust with a default rather than unwinding through it,
    // which would leave whatever Rust was holding half done.
    public static void Threw(string what, Exception exception)
    {
        Remember(exception);
        Any?.Logger.Error("{0}", $"[{ModId}] {what} threw: {exception}");
    }

    // How many calls into the game have failed, and why the last one did, for `try_call`.
    public static int Failures;
    // Failed calls into the game that no `try_call` asked about.
    public static int Unhandled;
    public static string LastFailure;

    public static void Remember(Exception exception)
    {
        Failures++;
        Unhandled++;
        LastFailure = exception.InnerException?.Message ?? exception.Message;
    }

    public static T Increment<T>(T value)
    {
        dynamic copy = value;
        copy++;
        return (T)copy;
    }

    public static T Decrement<T>(T value)
    {
        dynamic copy = value;
        copy--;
        return (T)copy;
    }

    // Finalizers run on their own thread, so what they free waits for the next call.
    public static void QueueRelease(bool closure, int id)
    {
        Released.Enqueue((closure, id));
        releasing = true;
    }

    private static void Release()
    {
        releasing = false;
        while (Released.TryDequeue(out var released))
        {
            if (released.Closure) guest.export_vsf_release_closure(released.Id);
            else guest.export_vsf_release_instance(released.Id);
        }
    }

    public static void Invoke(int closure, int slots) => Guest.export_vsf_closure(closure, slots);

    // ---- Object handles ----

    private static object[] objects = new object[256];
    private static int[] free = new int[256];
    private static int freeCount;
    private static int next = 1;

    public static int Add(object value)
    {
        if (value == null) return 0;
        int handle;
        if (freeCount > 0) handle = free[--freeCount];
        else
        {
            if (next == objects.Length)
            {
                Array.Resize(ref objects, next * 2);
                Array.Resize(ref free, next * 2);
            }
            handle = next++;
        }
        objects[handle] = value;
        return handle;
    }

    public static object Get(int handle) => objects[handle];

    public static void Free(int handle)
    {
        if (handle == 0) return;
        objects[handle] = null;
        free[freeCount++] = handle;
    }

    /// <summary>The object behind a handle, which Rust gives up.</summary>
    public static object Take(int handle)
    {
        var value = objects[handle];
        Free(handle);
        return value;
    }
}

// An object whose state lives in Rust.
internal interface IVsfObject
{
    int Instance { get; }
}

// A Rust closure held by a C# delegate; collecting the delegate releases the closure.
internal sealed class Closure
{
    public readonly int Id;

    public Closure(int id) => Id = id;

    ~Closure() => Vsf.QueueRelease(true, Id);
}

internal sealed class Subscription
{
    private Action cancel;

    public Subscription(Action cancel) => this.cancel = cancel;

    public void Cancel()
    {
        cancel?.Invoke();
        cancel = null;
    }
}

// Notes the API objects before any other part of the mod starts.
public sealed class VsfRecorder : ModSystem
{
    private ICoreAPI api;

    public override double ExecuteOrder() => -1;

    public override void StartPre(ICoreAPI api)
    {
        this.api = api;
        lock (Vsf.Gate)
        {
            Vsf.ModId = Mod.Info.ModID;
            if (api is ICoreServerAPI server) Vsf.Server = server;
            if (api is ICoreClientAPI client) Vsf.Client = client;
        }
    }

    public override void Dispose()
    {
        if (api == null) return;
        lock (Vsf.Gate)
        {
            Vsf.Forget(api.Side);
            if (api.Side == EnumAppSide.Server) Vsf.Server = null;
            else Vsf.Client = null;
        }
    }
}
