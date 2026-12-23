// The C# half of `just bench`: each operation here has a twin of the same name in ../src/lib.rs,
// written against the official API. This half runs first and times both.

using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Text;
using Vintagestory.API.Common;
using Vintagestory.API.Common.Entities;
using Vintagestory.API.Datastructures;
using Vintagestory.API.MathTools;
using Vintagestory.API.Server;
using Vintagestory.API.Util;
using Vintagestory.GameContent;

public sealed class BenchCs : ModSystem
{
    // `just bench <part of a name>` times only those rows, and BENCH_PASSES gives a profiler longer.
    private static readonly string Only = Environment.GetEnvironmentVariable("BENCH_ONLY") ?? "";
    private static readonly int Passes =
        int.TryParse(Environment.GetEnvironmentVariable("BENCH_PASSES"), out var passes) ? passes : 15;

    private ICoreServerAPI api;
    private Entity entity;
    private BlockPos spot;
    private double sink;

    public override bool ShouldLoad(EnumAppSide side) => side == EnumAppSide.Server;

    public override void StartServerSide(ICoreServerAPI api)
    {
        this.api = api;
        api.RegisterEntityBehaviorClass("BenchCounterCs", typeof(BenchCounterCs));
        api.Event.RegisterCallback(_ => Run(), 3000);
    }

    private void Run()
    {
        spot = api.World.DefaultSpawnPosition.AsBlockPos.UpCopy(20);
        var kind = api.World.GetEntityType(new AssetLocation("game:drifter-normal"));
        for (var i = 0; i < 10; i++)
        {
            var spawned = api.World.ClassRegistry.CreateEntity(kind);
            spawned.Pos.SetPos(api.World.DefaultSpawnPosition.XYZ.AddCopy(i % 5, 0, i / 5));
            api.World.SpawnEntity(spawned);
            entity = spawned;
        }

        // Once to let the runtime optimise both halves, then again for the numbers.
        for (var round = 0; round < 2; round++)
        {
            var report = round == 1;
            Compare(report);
            Callbacks(report);
        }
        api.Logger.Notification("BENCH done {0}", sink > 0 ? "" : " ");
        api.Server.ShutDown();
    }

    private static double Measure(int count, Action<int> work)
    {
        var best = double.MaxValue;
        for (var pass = 0; pass < Passes; pass++)
        {
            var watch = Stopwatch.StartNew();
            work(count);
            best = Math.Min(best, watch.Elapsed.TotalNanoseconds);
        }
        return best / count;
    }

    private void Report(bool report, string group, string name, double csharp, double rust)
    {
        if (!report) return;
        api.Logger.Notification(
            FormattableString.Invariant($"BENCH|{group}|{name}|{csharp:0.0}|{rust:0.0}"));
    }

    // Times `work` here, then asks the Rust half to time its twin.
    private void Both(bool report, string group, string name, int count, Action<int> work)
    {
        if (!name.Contains(Only)) return;
        var csharp = Measure(count, work);
        var request = new TreeAttribute();
        request.SetInt("passes", Passes);
        request.SetString("name", name);
        request.SetInt("count", count);
        api.Event.PushEvent("bench:run", request);
        Report(report, group, name, csharp, request.GetDouble("ns", double.NaN));
    }

    private void Compare(bool report)
    {
        var world = api.World;
        var blocks = world.BlockAccessor;
        var shortText = "12345678";
        var longText = new string('x', 1000);
        var bytes = new byte[1024];
        var tree = new TreeAttribute();
        tree.SetString("short", shortText);
        tree.SetString("long", longText);
        tree.SetBytes("bytes", bytes);
        var stack = new ItemStack(world.GetBlock(new AssetLocation("game:rock-granite")));
        var numbers = new RefList<int>(4);
        var one = 1;
        numbers.Add(one);
        var names = new List<string> { "a", "b", "c", "d" };
        var crabs = new List<string>();
        for (var i = 0; i < 10; i++) crabs.Add("crab number " + i);
        var around = world.DefaultSpawnPosition.XYZ;

        const string computation = "Computation";
        Both(report, computation, "integer arithmetic on an array", 1_000_000, count =>
        {
            var values = new uint[4096];
            var total = 0.0;
            for (var i = 0; i < count; i++)
            {
                var slot = i * 31 & 4095;
                values[slot] = unchecked(values[slot] * 1_664_525 + (uint)i);
                total += Math.Sqrt(values[slot] >> 8);
            }
            sink += total;
        });
        Both(report, computation, "sin and cos", 200_000, count =>
        {
            var total = 0.0;
            for (var i = 0; i < count; i++) total += Math.Sin(i * 0.001) + Math.Cos(i * 0.002);
            sink += total;
        });
        Both(report, computation, "distance between two points", 200_000, count =>
        {
            var total = 0.0;
            var origin = new Vec3d(1, 2, 3);
            for (var i = 0; i < count; i++) total += new Vec3d(i, 0, i).SubCopy(origin).Length();
            sink += total;
        });
        Both(report, computation, "hash map insert and look up", 100_000, count =>
        {
            var map = new Dictionary<int, int>();
            for (var i = 0; i < count; i++)
            {
                map[i % 1000] = i;
                sink += map[(i * 7) % 1000 % (i + 1)];
            }
        });
        Both(report, computation, "the same with a FastMap", 100_000, count =>
        {
            var map = new Dictionary<int, int>();
            for (var i = 0; i < count; i++)
            {
                map[i % 1000] = i;
                sink += map[(i * 7) % 1000 % (i + 1)];
            }
        });
        Both(report, computation, "sort, per number", 100_000, count =>
        {
            var values = new int[1000];
            for (var round = 0; round < count / 1000; round++)
            {
                for (var i = 0; i < 1000; i++) values[i] = (i * 7919 + round) % 1009;
                Array.Sort(values);
                sink += values[0];
            }
        });
        Both(report, computation, "build a short string", 100_000, count =>
        {
            for (var i = 0; i < count; i++) sink += $"crab {i} of {count}".Length;
        });

        const string text = "Strings across the boundary";
        Both(report, text, "read text, 8 characters", 100_000, count =>
        {
            for (var i = 0; i < count; i++) sink += tree.GetString("short").Length;
        });
        Both(report, text, "read text, 1000 characters", 20_000, count =>
        {
            for (var i = 0; i < count; i++) sink += tree.GetString("long").Length;
        });
        Both(report, text, "write text, 8 characters", 100_000, count =>
        {
            for (var i = 0; i < count; i++) tree.SetString("written", shortText);
        });
        Both(report, text, "write text, 1000 characters", 20_000, count =>
        {
            for (var i = 0; i < count; i++) tree.SetString("written", longText);
        });
        Both(report, text, "name of an item stack", 20_000, count =>
        {
            for (var i = 0; i < count; i++) sink += stack.GetName().Length;
        });
        Both(report, text, "read 1 kB of bytes", 20_000, count =>
        {
            for (var i = 0; i < count; i++) sink += tree.GetBytes("bytes").Length;
        });
        Both(report, text, "write 1 kB of bytes", 20_000, count =>
        {
            for (var i = 0; i < count; i++) tree.SetBytes("written", bytes);
        });

        const string objects = "Game objects";
        Both(report, objects, "read a property", 200_000, count =>
        {
            var calendar = world.Calendar;
            for (var i = 0; i < count; i++) sink += calendar.HourOfDay;
        });
        Both(report, objects, "read through two objects", 200_000, count =>
        {
            for (var i = 0; i < count; i++) sink += entity.Pos.X;
        });
        Both(report, objects, "get an object", 200_000, count =>
        {
            for (var i = 0; i < count; i++) sink += world.Calendar == null ? 0 : 1;
        });
        Both(report, objects, "read a position", 100_000, count =>
        {
            for (var i = 0; i < count; i++) sink += entity.Pos.XYZ.Y;
        });
        Both(report, objects, "write a field", 200_000, count =>
        {
            var y = entity.Pos.Y;
            for (var i = 0; i < count; i++) entity.Pos.Y = y;
        });
        Both(report, objects, "block id at a position", 100_000, count =>
        {
            for (var i = 0; i < count; i++) sink += blocks.GetBlockId(spot);
        });
        Both(report, objects, "block at a position", 100_000, count =>
        {
            for (var i = 0; i < count; i++) sink += blocks.GetBlock(spot).Id;
        });
        Both(report, objects, "set a block", 5_000, count =>
        {
            for (var i = 0; i < count; i++) blocks.SetBlock(0, spot);
        });

        const string generic = "Generics and lists";
        Both(report, generic, "generic method, GetBehavior<T>", 100_000, count =>
        {
            for (var i = 0; i < count; i++)
                sink += entity.GetBehavior<EntityBehaviorHealth>() == null ? 0 : 1;
        });
        Both(report, generic, "method of a generic class", 100_000, count =>
        {
            for (var i = 0; i < count; i++) sink += numbers[0];
        });
        Both(report, generic, "element of a game list", 100_000, count =>
        {
            for (var i = 0; i < count; i++) sink += names[i % 4].Length;
        });
        Both(report, generic, "10 entities around a point", 5_000, count =>
        {
            for (var i = 0; i < count; i++)
                foreach (var found in world.GetEntitiesAround(around, 8, 8))
                    sink += found.EntityId;
        });
        Both(report, generic, "the same, with a filter", 5_000, count =>
        {
            for (var i = 0; i < count; i++)
                foreach (var found in world.GetEntitiesAround(around, 8, 8, e => e.Alive))
                    sink += found.EntityId;
        });

        const string saving = "Saving";
        Both(report, saving, "save a number", 100_000, count =>
        {
            for (var i = 0; i < count; i++) tree.SetInt("most", i);
        });
        Both(report, saving, "save a list of 10 strings", 10_000, count =>
        {
            for (var i = 0; i < count; i++) tree.SetBytes("names", SerializerUtil.Serialize(crabs));
        });
    }

    // Here C# is the caller for both, as the game is.
    private void Callbacks(bool report)
    {
        const string group = "The game calling the mod";
        var mine = api.World.ClassRegistry.CreateEntityBehavior(entity, "BenchCounterCs");
        var theirs = api.World.ClassRegistry.CreateEntityBehavior(entity, "BenchCounter");

        void Override(string name, int count, Action<EntityBehavior, int> call)
        {
            if (!name.Contains(Only)) return;
            Report(report, group, name,
                Measure(count, n => call(mine, n)),
                Measure(count, n => call(theirs, n)));
        }

        Override("override taking a number", 200_000, (behavior, count) =>
        {
            for (var i = 0; i < count; i++) behavior.OnGameTick(0.05f);
        });
        var source = new DamageSource { Type = EnumDamageType.BluntAttack };
        Override("override taking an object and a ref", 100_000, (behavior, count) =>
        {
            for (var i = 0; i < count; i++)
            {
                var damage = 2f;
                behavior.OnEntityReceiveDamage(source, ref damage);
                sink += damage;
            }
        });
        Override("override returning text", 100_000, (behavior, count) =>
        {
            for (var i = 0; i < count; i++) sink += behavior.PropertyName().Length;
        });

        if (!"event listener".Contains(Only)) return;
        var here = new SyncedTreeAttribute();
        var heard = 0;
        here.RegisterModifiedListener("bench", () => heard++);
        var there = new SyncedTreeAttribute();
        api.Event.PushEvent("bench:listen", there);
        Report(report, group, "event listener",
            Measure(100_000, count =>
            {
                for (var i = 0; i < count; i++) here.MarkPathDirty("bench");
            }),
            Measure(100_000, count =>
            {
                for (var i = 0; i < count; i++) there.MarkPathDirty("bench");
            }));
        sink += heard;
    }
}

public sealed class BenchCounterCs : EntityBehavior
{
    private uint ticks;

    public BenchCounterCs(Entity entity) : base(entity) { }

    public override void OnGameTick(float deltaTime) => ticks++;

    public override void OnEntityReceiveDamage(DamageSource damageSource, ref float damage) => damage *= 0.5f;

    public override string PropertyName() => "bench";
}
