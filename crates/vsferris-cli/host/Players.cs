// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

using System;
using System.Collections.Generic;
using System.Linq;
using Vintagestory.API.Common;
using Vintagestory.API.Common.Entities;
using Vintagestory.API.Config;
using Vintagestory.API.MathTools;
using Vintagestory.API.Server;
using Vintagestory.API.Util;
using Vintagestory.Client;
using Vintagestory.Common;

namespace VsFerrisMod;

// A player of the tests: it speaks the game's own protocol to the server it runs in, over the
// loopback interface, so that what it does takes the same road as what a person does.
internal sealed class TestPlayer
{
    private const int HeldAttack = 1;
    private const int HeldInteract = 2;
    private const int BlockInteract = 3;
    private const int RightButton = 2;

    public static readonly List<TestPlayer> All = new();

    private readonly TcpNetClient connection = new();
    private readonly Dictionary<string, int> channelIds = new();
    private readonly Dictionary<int, string> channelNames = new();
    private readonly Dictionary<string, Queue<string>> messages = new();
    private readonly string name;
    private readonly string uid;
    private volatile bool connected;
    private volatile string lost;
    private bool identified;
    private bool loaded;
    private long marks;

    public readonly List<string> Heard = new();
    public long Acknowledged;

    public TestPlayer(string name, string uid, int port)
    {
        this.name = name;
        this.uid = uid;
        connection.Connect("127.0.0.1", port, result =>
        {
            if (result.connected) connected = true;
            else lost = result.errorMessage ?? "could not connect";
        }, error => lost ??= error?.Message ?? "the connection closed");
        All.Add(this);
    }

    public string Lost => lost;

    public IServerPlayer Player =>
        Vsf.Server.World.AllOnlinePlayers.OfType<IServerPlayer>().FirstOrDefault(player => player.PlayerUID == uid);

    public bool Playing => Player?.ConnectionState == EnumClientState.Playing;

    public void Pump()
    {
        if (connected && !identified)
        {
            identified = true;
#if !VSF_BEFORE_1_23
            // Since 1.23 the server ignores a new connection until it has asked for a token.
            Send(new Packet_Client { Id = 33, LoginTokenQuery = new Packet_LoginTokenQuery() });
#endif
            Send(new Packet_Client
            {
                Id = 1,
                Identification = new Packet_ClientIdentification
                {
                    Playername = name,
                    PlayerUID = uid,
                    MdProtocolVersion = GameVersion.ShortGameVersion,
                    NetworkVersion = GameVersion.NetworkVersion,
                    ShortGameVersion = GameVersion.ShortGameVersion,
                    ViewDistance = 64,
                },
            });
        }
#if VSF_BEFORE_1_23
        NetIncomingMessage incoming;
        while (lost == null && (incoming = connection.ReadMessage()) != null)
#else
        while (lost == null && connection.TryReadMessage(out var incoming))
#endif
        {
            var packet = new Packet_Server();
            Packet_ServerSerializer.DeserializeBuffer(incoming.message, incoming.messageLength, packet);
            Read(packet);
        }
    }

    private void Read(Packet_Server packet)
    {
        switch (packet.Id)
        {
            case 1:
                Send(new Packet_Client { Id = 11, RequestJoin = new Packet_ClientRequestJoin { Language = "en" } });
                break;
            case 2:
                Send(new Packet_Client { Id = 2, PingReply = new Packet_ClientPingReply() });
                break;
            case 8:
                Heard.Add(packet.Chatline.Message);
                break;
            case 9:
                lost = packet.DisconnectPlayer?.DisconnectReason ?? "disconnected";
                break;
            case 41 when !loaded && packet.PlayerData?.PlayerUID == uid:
                loaded = true;
                Send(new Packet_Client { Id = 26 });
                Send(new Packet_Client { Id = 29 });
                break;
            case 55:
                Receive(packet.CustomPacket);
                break;
            case 56:
                var channels = packet.NetworkChannels;
                for (var i = 0; i < channels.ChannelIdsCount; i++)
                {
                    channelIds[channels.ChannelNames[i]] = channels.ChannelIds[i];
                    channelNames[channels.ChannelIds[i]] = channels.ChannelNames[i];
                }
                break;
        }
    }

    private void Receive(Packet_CustomPacket packet)
    {
        if (packet?.Data == null || !channelNames.TryGetValue(packet.ChannelId, out var channel)) return;
        try
        {
            var envelope = SerializerUtil.Deserialize<Envelope>(packet.Data);
            if (envelope?.Json == null) return;
            if (!messages.TryGetValue(channel, out var queue)) messages[channel] = queue = new();
            queue.Enqueue(envelope.Json);
        }
        catch (Exception)
        {
            // Another mod's channel, with messages of a shape of its own.
        }
    }

    public string NextMessage(string channel) =>
        messages.TryGetValue(channel, out var queue) && queue.Count > 0 ? queue.Dequeue() : null;

    private void Send(Packet_Client packet)
    {
        // The serializer's own array ends in unused zeros, which 1.23 refuses.
        var stream = new CitoMemoryStream();
        Packet_ClientSerializer.Serialize(stream, packet);
        var bytes = stream.GetBuffer()[..stream.Position()];
#if VSF_BEFORE_1_23
        connection.Send(bytes);
#else
        connection.SendUncompressed(bytes);
#endif
    }

    public void SendMessage(string channel, string json)
    {
        if (!channelIds.TryGetValue(channel, out var id))
        {
            throw new InvalidOperationException($"the server has no channel {channel}; register it when the mod starts");
        }
        Send(new Packet_Client
        {
            Id = 23,
            CustomPacket = new Packet_CustomPacket { ChannelId = id, Data = SerializerUtil.Serialize(new Envelope { Json = json }) },
        });
    }

    // Packets are handled in the order sent: once the server has this one, it has done the rest.
    public long Mark()
    {
        SendMessage(Vsf.MarkChannel, (++marks).ToString());
        return marks;
    }

    public void Chat(string message) => Send(new Packet_Client
    {
        Id = 4,
        Chatline = new Packet_ChatLine { Message = message, Groupid = GlobalConstants.GeneralChatGroup },
    });

    public void SelectSlot(int slot) =>
        Send(new Packet_Client { Id = 13, SelectedHotbarSlot = new Packet_SelectedHotbarSlot { SlotNumber = slot } });

    public void UseBlock(bool stop, BlockPos at, int face) => Send(new Packet_Client
    {
        Id = 25,
        HandInteraction = new Packet_ClientHandInteraction
        {
            UseType = BlockInteract,
            MouseButton = RightButton,
            EnumHandInteract = (int)(stop ? EnumHandInteractNw.StopBlockUse : EnumHandInteractNw.StartBlockUse),
            X = at.X,
            Y = at.InternalY,
            Z = at.Z,
            OnBlockFace = face,
            HitX = CollectibleNet.SerializeDoublePrecise(0.5),
            HitY = CollectibleNet.SerializeDoublePrecise(0.5),
            HitZ = CollectibleNet.SerializeDoublePrecise(0.5),
            FirstEvent = 1,
        },
    });

    public void UseItem(bool stop, bool attack, BlockPos at, int face)
    {
        var slot = Player.InventoryManager.ActiveHotbarSlot;
        Send(new Packet_Client
        {
            Id = 25,
            HandInteraction = new Packet_ClientHandInteraction
            {
                UseType = attack ? HeldAttack : HeldInteract,
                MouseButton = RightButton,
                EnumHandInteract = (int)(stop ? EnumHandInteractNw.StopHeldItemUse : EnumHandInteractNw.StartHeldItemUse),
                InventoryId = slot.Inventory.InventoryID,
                SlotId = Player.InventoryManager.ActiveHotbarSlotNumber,
                X = at?.X ?? 0,
                Y = at?.InternalY ?? 0,
                Z = at?.Z ?? 0,
                OnBlockFace = face,
                HitX = CollectibleNet.SerializeDoublePrecise(0.5),
                HitY = CollectibleNet.SerializeDoublePrecise(0.5),
                HitZ = CollectibleNet.SerializeDoublePrecise(0.5),
                FirstEvent = 1,
            },
        });
    }

    public void BreakOrPlace(bool place, BlockPos at, int face) => Send(new Packet_Client
    {
        Id = 3,
        BlockPlaceOrBreak = new Packet_ClientBlockPlaceOrBreak
        {
            X = at.X,
            Y = at.InternalY,
            Z = at.Z,
            Mode = place ? 1 : 0,
            BlockType = place ? Player.InventoryManager.ActiveHotbarSlot.Itemstack?.Id ?? 0 : 0,
            OnBlockFace = face,
            DidOffset = place ? 1 : 0,
            HitX = CollectibleNet.SerializeDouble(0.5),
            HitY = CollectibleNet.SerializeDouble(0.5),
            HitZ = CollectibleNet.SerializeDouble(0.5),
        },
    });

    public void TouchEntity(long id, bool attack)
    {
        var entity = Vsf.Server.World.GetEntityById(id) ?? throw new InvalidOperationException("there is no such entity");
        var away = entity.Pos.XYZ.DistanceTo(Player.Entity.Pos.XYZ);
        if (away > Player.WorldData.PickingRange + 1)
        {
            throw new InvalidOperationException($"the entity is {away:F1} blocks from the player, too far to reach");
        }
        Send(new Packet_Client
        {
            Id = 17,
            EntityInteraction = new Packet_EntityInteraction
            {
                EntityId = id,
                MouseButton = attack ? 0 : RightButton,
                OnBlockFace = BlockFacing.NORTH.Index,
                HitY = CollectibleNet.SerializeDouble(entity.SelectionBox?.Y2 / 2 ?? 0.5),
            },
        });
    }

    public void Respawn() => Send(new Packet_Client { Id = 12, SpecialKey_ = new Packet_ClientSpecialKey() });

    public void Leave()
    {
        if (lost == null && identified) Send(new Packet_Client { Id = 14, Leave = new Packet_ClientLeave() });
        lost ??= "left";
        connection.Dispose();
        All.Remove(this);
    }
}

internal sealed partial class GuestModule
{
    private static TestPlayer Bot(int id) => Vsf.TestPlayers[id];

    private static BlockPos At(int x, int y, int z) => new(x, y, z);

    private int rt_bot_join(int name, int length) => Vsf.Join(Vsf.Str(name, length));

    private int rt_bot_state(int id) => Bot(id).Lost != null ? 2 : Bot(id).Playing ? 1 : 0;

    private long rt_bot_lost(int id) => Vsf.Pack(Bot(id).Lost ?? "");

    private int rt_bot_player(int id) => Vsf.Add(Bot(id).Player);

    private void rt_bot_chat(int id, int text, int length) => Bot(id).Chat(Vsf.Str(text, length));

    private long rt_bot_heard(int id, int index, int found)
    {
        var heard = Bot(id).Heard;
        Vsf.Put(found, index < heard.Count ? 1 : 0);
        return Vsf.Pack(index < heard.Count ? heard[index] : "");
    }

    private void rt_bot_send(int id, int channel, int length, int json, int jsonLength) =>
        Bot(id).SendMessage(Vsf.Str(channel, length), Vsf.Str(json, jsonLength));

    private long rt_bot_receive(int id, int channel, int length, int found)
    {
        var message = Bot(id).NextMessage(Vsf.Str(channel, length));
        Vsf.Put(found, message == null ? 0 : 1);
        return Vsf.Pack(message ?? "");
    }

    private void rt_bot_select(int id, int slot) => Bot(id).SelectSlot(slot);

    private void rt_bot_use_block(int id, int stop, int x, int y, int z, int face) =>
        Bot(id).UseBlock(stop != 0, At(x, y, z), face);

    private void rt_bot_use_item(int id, int stop, int attack, int targeted, int x, int y, int z, int face) =>
        Bot(id).UseItem(stop != 0, attack != 0, targeted != 0 ? At(x, y, z) : null, face);

    private void rt_bot_break_or_place(int id, int place, int x, int y, int z, int face) =>
        Bot(id).BreakOrPlace(place != 0, At(x, y, z), face);

    private void rt_bot_touch(int id, long entity, int attack) => Bot(id).TouchEntity(entity, attack != 0);

    private void rt_bot_respawn(int id) => Bot(id).Respawn();

    private void rt_bot_leave(int id) => Bot(id).Leave();

    private long rt_bot_mark(int id) => Bot(id).Mark();

    private long rt_bot_acknowledged(int id) => Bot(id).Acknowledged;

    private int rt_test_origin(int axis) => axis switch
    {
        0 => Vsf.Origin.X,
        1 => Vsf.Origin.Y,
        _ => Vsf.Origin.Z,
    };
}
