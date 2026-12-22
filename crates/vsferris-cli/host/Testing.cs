// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

using System;
using System.Collections.Generic;
using System.Linq;
using Vintagestory.API.Common;
using Vintagestory.API.Common.Entities;
using Vintagestory.API.MathTools;
using Vintagestory.API.Server;

namespace VsFerrisMod;

// Runs what a test build marked `#[vsferris::test]`, once the world is up. A test is stepped on
// each server tick until it is done, so that the world goes on while it waits.
internal static partial class Vsf
{
    private const string Turns = "vsferris:test-turns";
    private const int Spacing = 24;
    private const int Rows = 7;
    private const int SettleTicks = 5;

    public static readonly Dictionary<int, TestPlayer> TestPlayers = new();
    public static BlockPos Origin = new(0, 0, 0);
    public static string MarkChannel => "vsfmark:" + ModId;

    private static int currentTest;
    private static int joined;

    public static int Join(string name)
    {
        var port = int.Parse(Environment.GetEnvironmentVariable("VSFERRIS_TEST_PORT")
            ?? throw new InvalidOperationException("test players only exist under `vsferris test`"));
        var id = ++joined;
        // The same name joins as the same player within a test, and as a new one in the next.
        TestPlayers[id] = new TestPlayer(name, $"vsf-{ModId}-{currentTest}-{name}", port);
        return id;
    }

    public static void RunTests(ICoreServerAPI api, (string Name, int Limit, Func<bool> Step)[] tests)
    {
        api.Network.RegisterChannel(MarkChannel)
            .RegisterMessageType<Envelope>()
            .SetMessageHandler<Envelope>((player, envelope) =>
            {
                foreach (var bot in TestPlayer.All)
                {
                    if (bot.Player?.PlayerUID == player.PlayerUID) bot.Acknowledged = long.Parse(envelope.Json);
                }
            });

        var filter = Environment.GetEnvironmentVariable("VSFERRIS_TEST_FILTER") ?? "";
        var only = Environment.GetEnvironmentVariable("VSFERRIS_TEST_ONLY");
        var selected = tests.Where(test => only == null ? test.Name.Contains(filter) : test.Name == only).ToArray();

        // Test mods take turns: they share the world and the report.
        if (!api.ObjectCache.TryGetValue(Turns, out var cached)) api.ObjectCache[Turns] = cached = new Queue<string>();
        var turns = (Queue<string>)cached;
        turns.Enqueue(ModId);

        api.Event.ServerRunPhase(EnumServerRunPhase.RunGame, () => api.Event.RegisterCallback(_ =>
        {
            var index = -1;
            var passed = 0;
            var settle = 0;
            var ok = true;
            var running = false;
            long listener = 0;
            listener = api.Event.RegisterGameTickListener(_ =>
            {
                if (turns.Count == 0 || turns.Peek() != ModId) return;
                if (settle > 0)
                {
                    settle--;
                    return;
                }
                if (index < 0)
                {
                    index = 0;
                    api.Logger.Notification("{0}", $"vsferris tests of {ModId} start");
                }
                if (index == selected.Length)
                {
                    api.Logger.Notification("{0}", $"vsferris tests of {ModId} done: {passed} passed; {selected.Length - passed} failed");
                    turns.Dequeue();
                    api.Event.UnregisterGameTickListener(listener);
                    return;
                }
                var test = selected[index];
                if (!running)
                {
                    running = true;
                    ok = true;
                    Begin(api);
                    api.Logger.Notification("{0}", $"vsferris test {test.Name} begins, limit {test.Limit} s");
                }
                if (!Step(test.Name, test.Step, ref ok)) return;
                Clean(api);
                running = false;
                settle = SettleTicks;
                index++;
                if (ok) passed++;
                api.Logger.Notification("{0}", $"vsferris test {test.Name} ... {(ok ? "ok" : "FAILED")}");
            }, 20);
        }, 500));
    }

    // Each test gets ground of its own near spawn, which stays loaded. The count is shared
    // between mods, as the blocks a test leaves behind are.
    private static void Begin(ICoreServerAPI api)
    {
        var index = api.ObjectCache.TryGetValue("vsferris:tests", out var begun) ? (int)begun : 0;
        api.ObjectCache["vsferris:tests"] = index + 1;
        currentTest = index;
        var spawn = api.World.DefaultSpawnPosition.AsBlockPos;
        var cell = index % (Rows * Rows);
        Origin = spawn.AddCopy((cell % Rows - Rows / 2) * Spacing, 0, (cell / Rows - Rows / 2) * Spacing);
    }

    private static bool Step(string name, Func<bool> step, ref bool ok)
    {
        foreach (var bot in TestPlayer.All.ToArray()) bot.Pump();
        lock (Gate)
        {
            var unhandled = Unhandled;
            var call = Begin(0);
            var done = true;
            try
            {
                done = step();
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
            return done;
        }
    }

    private static void Clean(ICoreServerAPI api)
    {
        foreach (var bot in TestPlayer.All.ToArray()) bot.Leave();
        TestPlayers.Clear();
        foreach (var entity in api.World.LoadedEntities.Values.ToArray())
        {
            if (entity is not EntityPlayer) api.World.DespawnEntity(entity, new EntityDespawnData { Reason = EnumDespawnReason.Removed });
        }
    }
}
