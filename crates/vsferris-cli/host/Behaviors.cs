using System;
using System.Collections.Generic;
using System.Text;
using Vintagestory.API.Common;
using Vintagestory.API.Common.Entities;
using Vintagestory.API.MathTools;

namespace VsFerrisMod;

internal enum BehaviorKind
{
    Collectible,
    Block,
    Entity
}

// The game identifies a behavior by its class, so each registered name needs a distinct type.
// A chain of generic instantiations supplies as many as required.
internal sealed class FirstSlot { }

internal sealed class NextSlot<T> { }

internal static class Slots
{
    private static readonly List<(Type Slot, string Name)> Taken = new();

    public static Type For(BehaviorKind kind, string name)
    {
        lock (Taken)
        {
            var key = $"{kind}:{name}";
            foreach (var entry in Taken)
                if (entry.Name == key) return entry.Slot;

            var slot = Taken.Count == 0 ? typeof(FirstSlot) : typeof(NextSlot<>).MakeGenericType(Taken[^1].Slot);
            Taken.Add((slot, key));
            return slot;
        }
    }

    public static string NameOf(Type slot)
    {
        lock (Taken)
        {
            foreach (var entry in Taken)
                if (entry.Slot == slot) return entry.Name.Substring(entry.Name.IndexOf(':') + 1);
            return null;
        }
    }
}

internal sealed partial class ModHost
{
    private readonly Dictionary<(BehaviorKind, string), uint> behaviors = new();

    private void RegisterBehavior(BehaviorKind kind, uint handler, string name)
    {
        behaviors[(kind, name)] = handler;
        var slot = Slots.For(kind, name);
        switch (kind)
        {
            case BehaviorKind.Collectible:
                api.RegisterCollectibleBehaviorClass(name, typeof(RustCollectibleBehavior<>).MakeGenericType(slot));
                break;
            case BehaviorKind.Block:
                api.RegisterBlockBehaviorClass(name, typeof(RustBlockBehavior<>).MakeGenericType(slot));
                break;
            default:
                api.RegisterEntityBehaviorClass(name, typeof(RustEntityBehavior<>).MakeGenericType(slot));
                break;
        }
    }

    public bool TryBehavior(BehaviorKind kind, string name, out uint handler) =>
        behaviors.TryGetValue((kind, name), out handler);

    private static void WriteOptionalStack(Writer writer, ItemStack stack)
    {
        writer.Bool(stack != null);
        if (stack != null) WriteStack(writer, stack);
    }

    public bool Interaction(uint handler, byte hook, IPlayer player, ItemStack held, BlockSelection block,
        EntitySelection entity)
    {
        var payload = WritePlayer(new Writer().U8(hook), player);
        WriteOptionalStack(payload, held);
        payload.Bool(block != null);
        if (block != null) WriteBlockPos(payload, block.Position);
        payload.Bool(entity?.Entity != null);
        if (entity?.Entity != null) payload.I64(entity.Entity.EntityId);
        return Dispatch(handler, payload).Bool();
    }

    public string HeldItemInfo(uint handler, ItemStack stack) =>
        Dispatch(handler, WriteStack(new Writer().U8(2), stack)) is { IsEmpty: false } reply ? reply.Str() : "";

    public bool BlockEvent(uint handler, byte hook, IPlayer player, BlockPos position)
    {
        var payload = new Writer().U8(hook).Bool(player != null);
        if (player != null) WritePlayer(payload, player);
        return Dispatch(handler, WriteBlockPos(payload, position)).Bool();
    }
}

internal sealed class RustCollectibleBehavior<TSlot> : CollectibleBehavior
{
    private static readonly string Name = Slots.NameOf(typeof(TSlot));

    public RustCollectibleBehavior(CollectibleObject collectible) : base(collectible) { }

    private static bool Find(EnumAppSide side, out ModHost host, out uint handler)
    {
        handler = 0;
        host = ModHost.For(side);
        return host != null && host.TryBehavior(BehaviorKind.Collectible, Name, out handler);
    }

    private static bool Interact(byte hook, ItemSlot slot, EntityAgent byEntity, BlockSelection block,
        EntitySelection entity) =>
        byEntity is EntityPlayer { Player: { } player }
        && Find(byEntity.World.Side, out var host, out var handler)
        && host.Interaction(handler, hook, player, slot?.Itemstack, block, entity);

    public override void OnHeldInteractStart(ItemSlot slot, EntityAgent byEntity, BlockSelection blockSel,
        EntitySelection entitySel, bool firstEvent, ref EnumHandHandling handHandling, ref EnumHandling handling)
    {
        if (!firstEvent || !Interact(0, slot, byEntity, blockSel, entitySel)) return;
        handHandling = EnumHandHandling.PreventDefault;
        handling = EnumHandling.PreventDefault;
    }

    public override void OnHeldAttackStart(ItemSlot slot, EntityAgent byEntity, BlockSelection blockSel,
        EntitySelection entitySel, ref EnumHandHandling handHandling, ref EnumHandling handling)
    {
        if (!Interact(1, slot, byEntity, blockSel, entitySel)) return;
        handHandling = EnumHandHandling.PreventDefault;
        handling = EnumHandling.PreventDefault;
    }

    public override void GetHeldItemInfo(ItemSlot inSlot, StringBuilder dsc, IWorldAccessor world,
        bool withDebugInfo)
    {
        if (inSlot?.Itemstack == null || !Find(world.Side, out var host, out var handler)) return;
        var line = host.HeldItemInfo(handler, inSlot.Itemstack);
        if (line.Length > 0) dsc.AppendLine(line);
    }
}

internal sealed class RustBlockBehavior<TSlot> : BlockBehavior
{
    private static readonly string Name = Slots.NameOf(typeof(TSlot));

    public RustBlockBehavior(Block block) : base(block) { }

    private static bool Send(IWorldAccessor world, byte hook, IPlayer player, BlockPos position)
    {
        var host = ModHost.For(world.Side);
        return host != null
            && host.TryBehavior(BehaviorKind.Block, Name, out var handler)
            && host.BlockEvent(handler, hook, player, position);
    }

    public override bool OnBlockInteractStart(IWorldAccessor world, IPlayer byPlayer, BlockSelection blockSel,
        ref EnumHandling handling)
    {
        if (!Send(world, 0, byPlayer, blockSel.Position)) return false;
        handling = EnumHandling.PreventDefault;
        return true;
    }

    public override void OnBlockPlaced(IWorldAccessor world, BlockPos blockPos, ref EnumHandling handling) =>
        Send(world, 1, null, blockPos);

    public override void OnBlockRemoved(IWorldAccessor world, BlockPos pos, ref EnumHandling handling) =>
        Send(world, 2, null, pos);
}

internal sealed class RustEntityBehavior<TSlot> : EntityBehavior
{
    private static readonly string Name = Slots.NameOf(typeof(TSlot));

    public RustEntityBehavior(Entity entity) : base(entity) { }

    public override string PropertyName() => Name;

    private Writer Payload(byte hook) => new Writer().U8(hook).I64(entity.EntityId);

    private Reader Send(Writer payload)
    {
        var host = ModHost.For(entity.World.Side);
        return host != null && host.TryBehavior(BehaviorKind.Entity, Name, out var handler)
            ? host.Dispatch(handler, payload)
            : null;
    }

    public override void OnEntitySpawn() => Send(Payload(0));

    public override void OnEntityLoaded() => Send(Payload(0));

    public override void OnGameTick(float deltaTime) => Send(Payload(1).F32(deltaTime));

    public override void OnEntityReceiveDamage(DamageSource damageSource, ref float damage)
    {
        var source = damageSource.GetCauseEntity() ?? damageSource.SourceEntity;
        var payload = Payload(2).F32(damage).Bool(source != null);
        if (source != null) payload.I64(source.EntityId);
        if (Send(payload) is { IsEmpty: false } reply) damage = reply.F32();
    }

    public override void OnEntityDeath(DamageSource damageSourceForDeath) => Send(Payload(3));

    public override void OnEntityDespawn(EntityDespawnData despawn) => Send(Payload(4));
}
