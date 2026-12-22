// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

using System;
using System.Collections.Generic;
using System.Text;
using Newtonsoft.Json.Linq;
using ProtoBuf;
using Vintagestory.API.Client;
using Vintagestory.API.Common;
using Vintagestory.API.Datastructures;
using Vintagestory.API.Server;

namespace VsFerrisMod;

[ProtoContract]
public sealed class Envelope
{
    [ProtoMember(1)]
    public string Json;
}

internal static partial class Vsf
{
    private static readonly Dictionary<(EnumAppSide, string), List<Closure>> Receivers = new();

    public static void Register(ICoreAPI api, string channel)
    {
        if (api is ICoreServerAPI server)
        {
            server.Network.RegisterChannel(channel)
                .RegisterMessageType<Envelope>()
                .SetMessageHandler<Envelope>((player, envelope) => Deliver(EnumAppSide.Server, channel, player, envelope.Json));
            return;
        }
        ((ICoreClientAPI)api).Network.RegisterChannel(channel)
            .RegisterMessageType<Envelope>()
            .SetMessageHandler<Envelope>(envelope => Deliver(EnumAppSide.Client, channel, null, envelope.Json));
    }

    public static void Receive(ICoreAPI api, string channel, int closure)
    {
        if (!Receivers.TryGetValue((api.Side, channel), out var list)) Receivers[(api.Side, channel)] = list = new();
        list.Add(new Closure(closure));
    }

    private static void Deliver(EnumAppSide side, string channel, IServerPlayer player, string json)
    {
        lock (Gate)
        {
            if (!Receivers.TryGetValue((side, channel), out var list)) return;
            foreach (var receiver in list.ToArray())
            {
                var call = Begin(2);
                try
                {
                    if (player != null)
                    {
                        PutObject(call.Slots, player);
                        PutString(call.Slots + 8, json);
                    }
                    else PutString(call.Slots, json);
                    Invoke(receiver.Id, call.Slots);
                }
                catch (Exception exception)
                {
                    Fail(call, "message on " + channel, exception);
                }
                finally
                {
                    End(call);
                }
            }
        }
    }

    public static void Forget(EnumAppSide side)
    {
        foreach (var key in new List<(EnumAppSide, string)>(Receivers.Keys))
        {
            if (key.Item1 == side) Receivers.Remove(key);
        }
        // Harmony patches are process wide: keep them while the other side still runs.
        if ((side == EnumAppSide.Server ? (object)Client : Server) == null) Patching.Clear();
    }
}

internal sealed partial class GuestModule
{
    private void rt_net_register(int api, int name, int length) =>
        Vsf.Register((ICoreAPI)Vsf.Get(api), Vsf.Str(name, length));

    private void rt_net_receive(int api, int name, int length, int handler) =>
        Vsf.Receive((ICoreAPI)Vsf.Get(api), Vsf.Str(name, length), handler);

    private void rt_net_send(int operation, int name, int length, int player, int text, int textLength)
    {
        var channel = Vsf.Str(name, length);
        var envelope = new Envelope { Json = Vsf.Str(text, textLength) };
        switch (operation)
        {
            case 0: Vsf.Server.Network.GetChannel(channel).SendPacket(envelope, (IServerPlayer)Vsf.Get(player)); break;
            case 1: Vsf.Server.Network.GetChannel(channel).BroadcastPacket(envelope); break;
            default: Vsf.Client.Network.GetChannel(channel).SendPacket(envelope); break;
        }
    }

    private long rt_storage_read(int configuration, int name, int length, int found)
    {
        var key = Vsf.Str(name, length);
        string text = null;
        if (configuration != 0) text = Vsf.Any.LoadModConfig(key)?.ToString();
        else
        {
            var bytes = Vsf.Server.WorldManager.SaveGame.GetData($"{Vsf.ModId}:{key}");
            if (bytes != null) text = Encoding.UTF8.GetString(bytes);
        }
        Vsf.Put(found, text == null ? 0 : 1);
        return Vsf.Pack(text ?? "");
    }

    private void rt_storage_write(int configuration, int name, int length, int text, int textLength)
    {
        var key = Vsf.Str(name, length);
        var json = Vsf.Str(text, textLength);
        if (configuration != 0) Vsf.Any.StoreModConfig(new JsonObject(JToken.Parse(json)), key);
        else Vsf.Server.WorldManager.SaveGame.StoreData($"{Vsf.ModId}:{key}", Encoding.UTF8.GetBytes(json));
    }
}
