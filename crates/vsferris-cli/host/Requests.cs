using System;
using System.Collections.Generic;
using System.IO;
using System.Text;
using Vintagestory.API.Common;
using Vintagestory.API.Common.Entities;
using Vintagestory.API.Config;
using Vintagestory.API.Datastructures;
using Vintagestory.API.MathTools;
using Vintagestory.API.Server;

namespace VsFerrisMod;

internal sealed partial class ModHost
{
    private const string AttributePrefix = "vsferris:";

    private readonly List<string> players = new();

    private IWorldAccessor World => api.World;

    public byte[] Request(Op op, Reader arguments)
    {
        try
        {
            var reply = new Writer();
            Handle(op, arguments, reply);
            return reply.ToArray();
        }
        catch (Exception exception)
        {
            Error($"{op} failed: {exception.Message}");
            return Array.Empty<byte>();
        }
    }

    // An empty reply reads as "false" or "nothing" on the Rust side.
    private bool ServerOnly(Op op)
    {
        if (sapi != null) return true;
        Error($"{op} is only available on the server");
        return false;
    }

    // Events build their payloads outside the guest lock, so the handle table has its own.
    private Writer WritePlayer(Writer writer, IPlayer player)
    {
        lock (players)
        {
            var handle = players.IndexOf(player.PlayerUID);
            if (handle < 0)
            {
                handle = players.Count;
                players.Add(player.PlayerUID);
            }
            return writer.U32((uint)handle);
        }
    }

    private IPlayer ReadPlayer(Reader reader)
    {
        var handle = (int)reader.U32();
        string uid;
        lock (players) uid = handle >= 0 && handle < players.Count ? players[handle] : null;
        return uid == null ? null : World.PlayerByUid(uid);
    }

    private Entity ReadEntity(Reader reader) => World.GetEntityById(reader.I64());

    private static BlockPos ReadBlockPos(Reader reader) => new(reader.I32(), reader.I32(), reader.I32(), 0);

    private static Vec3d ReadVec(Reader reader) => new(reader.F64(), reader.F64(), reader.F64());

    private static Writer WriteVec(Writer writer, Vec3d vector) => writer.F64(vector.X).F64(vector.Y).F64(vector.Z);

    private static Writer WriteBlockPos(Writer writer, BlockPos pos) => writer.I32(pos.X).I32(pos.Y).I32(pos.Z);

    private CollectibleObject Collectible(string code)
    {
        var location = new AssetLocation(code);
        var collectible = (CollectibleObject)World.GetItem(location) ?? World.GetBlock(location);
        if (collectible == null) Error($"no item or block has the code {code}");
        return collectible;
    }

    private static Writer WriteStack(Writer writer, ItemStack stack) =>
        writer.Str(stack.Collectible.Code.ToString()).I32(stack.StackSize);

    private static string ConfigPath(string name) => Path.Combine(GamePaths.ModConfig, Path.GetFileName(name));

    private void Handle(Op op, Reader arguments, Writer reply)
    {
        switch (op)
        {
            case Op.Log:
                Log(arguments.U8(), $"[{modId}] {arguments.Str()}");
                break;
            case Op.Subscribe:
                Subscribe(arguments.U32(), arguments.Str());
                break;
            case Op.RegisterCommand:
                RegisterCommand(arguments.U32(), arguments.Str(), arguments.Str(), arguments.Str());
                break;
            case Op.RegisterTickListener:
                RegisterTickListener(arguments.U32(), arguments.I32());
                break;
            case Op.RegisterCallback:
                RegisterCallback(arguments.U32(), arguments.I32());
                break;
            case Op.Unregister:
                Unregister(arguments.U32());
                break;
            case Op.RegisterCollectibleBehavior:
                RegisterBehavior(BehaviorKind.Collectible, arguments.U32(), arguments.Str());
                break;
            case Op.RegisterBlockBehavior:
                RegisterBehavior(BehaviorKind.Block, arguments.U32(), arguments.Str());
                break;
            case Op.RegisterEntityBehavior:
                RegisterBehavior(BehaviorKind.Entity, arguments.U32(), arguments.Str());
                break;

            case Op.BlockCode:
            {
                var pos = ReadBlockPos(arguments);
                if (World.BlockAccessor.GetChunkAtBlockPos(pos) == null) break;
                reply.Bool(true).Str(World.BlockAccessor.GetBlock(pos).Code.ToString());
                break;
            }
            case Op.SetBlock:
            {
                if (!ServerOnly(op)) break;
                var pos = ReadBlockPos(arguments);
                var code = arguments.Str();
                var block = World.GetBlock(new AssetLocation(code));
                if (block == null)
                {
                    Error($"no block has the code {code}");
                    break;
                }
                World.BlockAccessor.SetBlock(block.BlockId, pos);
                reply.Bool(true);
                break;
            }
            case Op.BreakBlock:
                if (ServerOnly(op)) World.BlockAccessor.BreakBlock(ReadBlockPos(arguments), null);
                break;
            case Op.SpawnEntity:
            {
                if (!ServerOnly(op)) break;
                var code = arguments.Str();
                var position = ReadVec(arguments);
                var type = World.GetEntityType(new AssetLocation(code));
                if (type == null)
                {
                    Error($"no entity has the code {code}");
                    break;
                }
                var entity = World.ClassRegistry.CreateEntity(type);
                entity.Pos.SetPos(position);
                World.SpawnEntity(entity);
                reply.Bool(true).I64(entity.EntityId);
                break;
            }
            case Op.SpawnItem:
            {
                if (!ServerOnly(op)) break;
                var collectible = Collectible(arguments.Str());
                var quantity = arguments.I32();
                if (collectible == null) break;
                World.SpawnItemEntity(new ItemStack(collectible, quantity), ReadVec(arguments));
                reply.Bool(true);
                break;
            }
            case Op.EntitiesAround:
            {
                var center = ReadVec(arguments);
                var radius = arguments.F32();
                var found = World.GetEntitiesAround(center, radius, radius,
                    entity => entity.Pos.XYZ.DistanceTo(center) <= radius);
                reply.U32((uint)found.Length);
                foreach (var entity in found) reply.I64(entity.EntityId);
                break;
            }
            case Op.OnlinePlayers:
            {
                var online = World.AllOnlinePlayers;
                reply.U32((uint)online.Length);
                foreach (var player in online) WritePlayer(reply, player);
                break;
            }
            case Op.PlaySound:
            {
                var sound = new AssetLocation(arguments.Str());
                var position = ReadVec(arguments);
                World.PlaySoundAt(sound, position.X, position.Y, position.Z);
                break;
            }
            case Op.HourOfDay:
                reply.F32(World.Calendar.HourOfDay);
                break;
            case Op.SpawnPosition:
            {
                var spawn = World.DefaultSpawnPosition;
                if (spawn != null) WriteVec(reply.Bool(true), spawn.XYZ);
                break;
            }

            case Op.EntityCode:
            {
                var entity = ReadEntity(arguments);
                if (entity != null) reply.Bool(true).Str(entity.Code.ToString());
                break;
            }
            case Op.EntityPosition:
            {
                var entity = ReadEntity(arguments);
                if (entity != null) WriteVec(reply.Bool(true), entity.Pos.XYZ);
                break;
            }
            case Op.EntityAlive:
                reply.Bool(ReadEntity(arguments)?.Alive ?? false);
                break;
            case Op.EntityHealth:
            {
                var health = ReadEntity(arguments)?.WatchedAttributes.GetTreeAttribute("health");
                if (health != null) reply.Bool(true).F32(health.GetFloat("currenthealth"));
                break;
            }
            case Op.EntitySetHealth:
            {
                if (!ServerOnly(op)) break;
                var entity = ReadEntity(arguments);
                var health = entity?.WatchedAttributes.GetTreeAttribute("health");
                if (health == null) break;
                health.SetFloat("currenthealth", arguments.F32());
                entity.WatchedAttributes.MarkPathDirty("health");
                break;
            }
            case Op.EntityDamage:
            {
                if (!ServerOnly(op)) break;
                var entity = ReadEntity(arguments);
                entity?.ReceiveDamage(
                    new DamageSource { Source = EnumDamageSource.Internal, Type = EnumDamageType.BluntAttack },
                    arguments.F32());
                break;
            }
            case Op.EntityDie:
                if (ServerOnly(op)) ReadEntity(arguments)?.Die();
                break;
            case Op.EntityTeleport:
            {
                if (!ServerOnly(op)) break;
                var entity = ReadEntity(arguments);
                var position = ReadVec(arguments);
                entity?.TeleportTo(position);
                break;
            }
            case Op.EntityAttribute:
            {
                var entity = ReadEntity(arguments);
                var value = entity?.WatchedAttributes.GetString(AttributePrefix + arguments.Str());
                if (value != null) reply.Bool(true).Str(value);
                break;
            }
            case Op.EntitySetAttribute:
            {
                var entity = ReadEntity(arguments);
                if (entity == null) break;
                var key = AttributePrefix + arguments.Str();
                entity.WatchedAttributes.SetString(key, arguments.Str());
                entity.WatchedAttributes.MarkPathDirty(key);
                break;
            }

            case Op.PlayerName:
            {
                var player = ReadPlayer(arguments);
                if (player != null) reply.Bool(true).Str(player.PlayerUID).Str(player.PlayerName);
                break;
            }
            case Op.PlayerEntity:
            {
                var entity = ReadPlayer(arguments)?.Entity;
                if (entity != null) reply.Bool(true).I64(entity.EntityId);
                break;
            }
            case Op.PlayerSendMessage:
            {
                var player = ReadPlayer(arguments);
                var message = arguments.Str();
                if (player is IServerPlayer serverPlayer)
                    serverPlayer.SendMessage(GlobalConstants.GeneralChatGroup, message, EnumChatType.Notification);
                else
                    capi?.ShowChatMessage(message);
                break;
            }
            case Op.PlayerHeldItem:
            {
                var stack = ReadPlayer(arguments)?.InventoryManager.ActiveHotbarSlot?.Itemstack;
                if (stack != null) WriteStack(reply.Bool(true), stack);
                break;
            }
            case Op.PlayerReplaceHeldItem:
            {
                if (!ServerOnly(op)) break;
                var slot = ReadPlayer(arguments)?.InventoryManager.ActiveHotbarSlot;
                var collectible = Collectible(arguments.Str());
                if (slot?.Itemstack == null || collectible == null) break;
                var replacement = new ItemStack(collectible, slot.Itemstack.StackSize)
                {
                    Attributes = slot.Itemstack.Attributes.Clone() as ITreeAttribute
                };
                slot.Itemstack = replacement;
                slot.MarkDirty();
                reply.Bool(true);
                break;
            }
            case Op.PlayerGiveItem:
            {
                if (!ServerOnly(op)) break;
                var player = ReadPlayer(arguments);
                var collectible = Collectible(arguments.Str());
                var quantity = arguments.I32();
                if (player?.Entity == null || collectible == null) break;
                var stack = new ItemStack(collectible, quantity);
                if (!player.InventoryManager.TryGiveItemstack(stack, true) || stack.StackSize > 0)
                {
                    if (stack.StackSize > 0) World.SpawnItemEntity(stack, player.Entity.Pos.XYZ);
                }
                reply.Bool(true);
                break;
            }
            case Op.PlayerHasPrivilege:
                reply.Bool((ReadPlayer(arguments) as IServerPlayer)?.HasPrivilege(arguments.Str()) ?? false);
                break;

            case Op.ConfigRead:
            {
                var path = ConfigPath(arguments.Str());
                if (File.Exists(path)) reply.Bool(true).Str(File.ReadAllText(path));
                break;
            }
            case Op.ConfigWrite:
            {
                var path = ConfigPath(arguments.Str());
                Directory.CreateDirectory(GamePaths.ModConfig);
                File.WriteAllText(path, arguments.Str());
                break;
            }
            case Op.SaveDataGet:
            {
                if (!ServerOnly(op)) break;
                var bytes = sapi.WorldManager.SaveGame.GetData($"{modId}:{arguments.Str()}");
                if (bytes != null) reply.Bool(true).Str(Encoding.UTF8.GetString(bytes));
                break;
            }
            case Op.SaveDataSet:
            {
                if (!ServerOnly(op)) break;
                var key = $"{modId}:{arguments.Str()}";
                sapi.WorldManager.SaveGame.StoreData(key, Encoding.UTF8.GetBytes(arguments.Str()));
                break;
            }

            case Op.RegisterChannel:
                RegisterChannel(arguments.Str());
                break;
            case Op.SendToPlayer:
            {
                if (!ServerOnly(op)) break;
                var player = ReadPlayer(arguments) as IServerPlayer;
                var channel = arguments.Str();
                if (player != null) SendToPlayer(player, channel, arguments.Str());
                break;
            }
            case Op.Broadcast:
                if (ServerOnly(op)) Broadcast(arguments.Str(), arguments.Str());
                break;
            case Op.SendToServer:
                SendToServer(arguments.Str(), arguments.Str());
                break;
            default:
                Error($"unknown operation {op}");
                break;
        }
    }

    private void Log(byte level, string message)
    {
        switch (level)
        {
            case 1: api.Logger.Error("{0}", message); break;
            case 2: api.Logger.Warning("{0}", message); break;
            case 3: api.Logger.Notification("{0}", message); break;
            default: api.Logger.Debug("{0}", message); break;
        }
    }
}
