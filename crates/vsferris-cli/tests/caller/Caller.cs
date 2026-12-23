// A C# mod built on a Rust one: it calls what `rockpool` exports and logs what came back.

using System;
using VsFerris.rockpool;
using Vintagestory.API.Common;
using Vintagestory.API.MathTools;
using Vintagestory.API.Server;

public sealed class Caller : ModSystem
{

    private ICoreServerAPI api;

    public override void StartServerSide(ICoreServerAPI api)
    {
        this.api = api;
        api.Event.ServerRunPhase(EnumServerRunPhase.RunGame, Call);
    }

    private void Check(string name, Func<bool> passed)
    {
        try
        {
            if (passed()) api.Logger.Notification("CALLER ok: " + name);
            else api.Logger.Error("CALLER FAIL: " + name);
        }
        catch (Exception exception)
        {
            api.Logger.Error("CALLER FAIL: " + name + ": " + exception);
        }
    }

    private static string Refusal(Action call)
    {
        try
        {
            call();
        }
        catch (InvalidOperationException refused)
        {
            return refused.Message;
        }
        return null;
    }

    private void Call()
    {
        Check("text in, a number back, state kept", () =>
        {
            RockpoolApi.EmptyThePool();
            return RockpoolApi.AddCrab("Ferris") == 1 && RockpoolApi.AddCrab("Corro") == 2;
        });
        Check("a list of text", () => string.Join(",", RockpoolApi.CrabNames()) == "Ferris,Corro");
        Check("text that may be null", () => RockpoolApi.CrabAt(1) == "Corro" && RockpoolApi.CrabAt(7) == null);
        Check("an array and a nullable number", () =>
            RockpoolApi.Measure(new[] { 1, 2, 3 }, null) == 6 && RockpoolApi.Measure(new[] { 4 }, 0.5) == 2);
        Check("a block position", () =>
            RockpoolApi.Deeper(new BlockPos(1, 10, 3, 0), 4).Equals(new BlockPos(1, 6, 3, 0)));
        Check("a vector that may be null", () =>
            RockpoolApi.Surface(new Vec3d(1, 9, 2)).Equals(new Vec3d(1, 0, 2)) && RockpoolApi.Surface(null) == null);
        Check("a nullable answer", () =>
        {
            long? high = RockpoolApi.Tide(true, 40, 2.5f);
            return high == 42 && RockpoolApi.Tide(false, 40, 2.5f) == null;
        });
        Check("a game enum", () =>
            RockpoolApi.OtherSide(EnumAppSide.Server) == EnumAppSide.Client
                && RockpoolApi.OtherSide(EnumAppSide.Universal) == null);
        Check("game objects both ways", () =>
        {
            ItemStack sticks = RockpoolApi.StackOf("game:stick", 3);
            return RockpoolApi.Describe(sticks, "!") == "game:stick x3!" && RockpoolApi.Describe(null, null) == "nothing";
        });
        Check("an error is an exception", () =>
            Refusal(() => RockpoolApi.StackOf("game:nosuchthing", null)) == "no item is called game:nosuchthing"
                && Refusal(() => RockpoolApi.Sink()) == "the pool has a leak");
        // Logs the panic, which is expected.
        Check("a panic is an exception, and the mod goes on", () =>
            Refusal(() => RockpoolApi.Pinch()) == "rockpool: pinch failed" && RockpoolApi.CrabAt(0) == "Ferris");
        Check("events reach their subscribers, who may call back", () =>
        {
            string heard = null;
            int emptied = 0, living = 0;
            CrabAddedHandler handler = (crabName, total) =>
            {
                heard = crabName + " " + total;
                living = RockpoolApi.CrabNames().Length;
            };
            RockpoolApi.CrabAdded += (crabName, total) => throw new Exception("a crab nobody wanted");
            RockpoolApi.CrabAdded += handler;
            RockpoolApi.PoolEmptied += () => emptied++;
            RockpoolApi.EmptyThePool();
            RockpoolApi.AddCrab("Sebastian");
            return heard == "Sebastian 1" && living == 1 && emptied == 1;
        });
        Check("an event carries objects and what may be missing", () =>
        {
            string tossed = null;
            RockpoolApi.Tossed += (stack, depth, note, at) =>
                tossed = stack.StackSize + " " + (depth == null) + " " + (note == null) + " " + at.Z;
            RockpoolApi.Toss(RockpoolApi.StackOf("game:stick", 2), null);
            return tossed == "2 True True 3";
        });
        api.Logger.Notification("CALLER done");
    }
}
