// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

using System;
using System.Collections.Concurrent;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using Vintagestory.API.Common;

namespace VsFerrisMod;

// Rust computations on other cores. Each runs in an instance of the module of its own, so it
// shares no memory with the game's and needs no lock.
internal static class Jobs
{
    private static readonly ConcurrentBag<GuestModule> Idle = new();
    private static readonly SemaphoreSlim Running = new(Math.Max(1, Environment.ProcessorCount / 2));

    public static void Start(ICoreAPI api, int trampoline, int work, byte[] input, Closure done) =>
        Task.Run(async () =>
        {
            await Running.WaitAsync();
            byte[] output;
            try
            {
                if (!Idle.TryTake(out var worker)) worker = GuestModule.Worker();
                output = worker.RunJob(trampoline, work, input);
                Idle.Add(worker);
            }
            catch (Exception exception)
            {
                // The instance is left mid-job, so it is not used again.
                api.Logger.Error("{0}", $"[{Vsf.ModId}] a background job failed: {exception}");
                return;
            }
            finally
            {
                Running.Release();
            }
            api.Event.EnqueueMainThreadTask(() => Vsf.Deliver(done, output), "vsferris job");
        });
}

internal static partial class Vsf
{
    public static void Deliver(Closure done, byte[] output)
    {
        lock (Gate)
        {
            var call = Begin(1);
            try
            {
                PutArray<byte>(call.Slots, output);
                Invoke(done.Id, call.Slots);
            }
            catch (Exception exception)
            {
                Fail(call, "the result of a background job", exception);
            }
            finally
            {
                End(call);
            }
        }
    }
}

internal sealed partial class GuestModule
{
    // An instance that runs jobs: of everything the host offers it may only log.
    private bool apart;

    internal static GuestModule Worker()
    {
        var module = new GuestModule { apart = true };
        module.export_vsf_init();
        return module;
    }

    // The throw is apart so that the check itself is small enough to inline.
    private void Together()
    {
        if (apart) Refuse();
    }

    private static void Refuse() => throw new InvalidOperationException("a background job cannot use the game");

    internal byte[] RunJob(int trampoline, int work, byte[] input)
    {
        var pointer = export_vsf_alloc(input.Length, 1);
        input.CopyTo(memory.AsSpan(pointer));
        var packed = export_vsf_job(trampoline, work, pointer, input.Length);
        var (start, length) = ((int)(packed >> 32), unchecked((int)packed));
        var output = memory.AsSpan(start, length).ToArray();
        export_vsf_free(start, length, 1);
        return output;
    }

    private void rt_job(int api, int trampoline, int work, int input, int length, int done) =>
        Jobs.Start((ICoreAPI)Vsf.Get(api), trampoline, work, memory.AsSpan(input, length).ToArray(), new Closure(done));
}
