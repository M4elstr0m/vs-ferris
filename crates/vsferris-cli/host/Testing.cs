// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

using System;
using Vintagestory.API.Server;

namespace VsFerrisMod;

// Runs what a test build marked `#[vsferris::test]`, once the world is up.
internal static partial class Vsf
{
    // Failed calls into the game that no `try_call` asked about.
    public static int Unhandled;

    public static void RunTests(ICoreServerAPI api, (string Name, Action Run)[] tests)
    {
        api.Event.ServerRunPhase(EnumServerRunPhase.RunGame, () => api.Event.RegisterCallback(_ => RunAll(api, tests), 500));
    }

    private static void RunAll(ICoreServerAPI api, (string Name, Action Run)[] tests)
    {
        var passed = 0;
        api.Logger.Notification("{0}", $"vsferris tests of {ModId} start");
        foreach (var (name, run) in tests)
        {
            var ok = true;
            lock (Gate)
            {
                var unhandled = Unhandled;
                var call = Begin(0);
                try
                {
                    run();
                }
                catch (Exception exception)
                {
                    Fail(call, name, exception);
                    ok = false;
                }
                finally
                {
                    End(call);
                }
                ok &= Unhandled == unhandled;
            }
            if (ok) passed++;
            api.Logger.Notification("{0}", $"vsferris test {name} ... {(ok ? "ok" : "FAILED")}");
        }
        api.Logger.Notification("{0}", $"vsferris tests of {ModId} done: {passed} passed; {tests.Length - passed} failed");
    }
}
