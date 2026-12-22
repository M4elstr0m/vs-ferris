using System.Collections.Generic;
using ProtoBuf;
using Vintagestory.API.Server;

namespace VsFerrisMod;

[ProtoContract]
public sealed class Envelope
{
    [ProtoMember(1)]
    public string Json;
}

internal sealed partial class ModHost
{
    private readonly Dictionary<string, uint> messageHandlers = new();

    private void RegisterChannel(string name)
    {
        if (sapi != null)
        {
            sapi.Network.RegisterChannel(name)
                .RegisterMessageType<Envelope>()
                .SetMessageHandler<Envelope>((player, envelope) =>
                {
                    if (messageHandlers.TryGetValue(name, out var handler))
                        Dispatch(handler, WritePlayer(new Writer(), player).Str(envelope.Json));
                });
            return;
        }

        capi.Network.RegisterChannel(name)
            .RegisterMessageType<Envelope>()
            .SetMessageHandler<Envelope>(envelope =>
            {
                if (messageHandlers.TryGetValue(name, out var handler))
                    Dispatch(handler, new Writer().Str(envelope.Json));
            });
    }

    private void SendToPlayer(IServerPlayer player, string channel, string json) =>
        sapi.Network.GetChannel(channel).SendPacket(new Envelope { Json = json }, player);

    private void Broadcast(string channel, string json) =>
        sapi.Network.GetChannel(channel).BroadcastPacket(new Envelope { Json = json });

    private void SendToServer(string channel, string json)
    {
        if (capi == null)
        {
            Error("SendToServer is only available on the client");
            return;
        }
        capi.Network.GetChannel(channel).SendPacket(new Envelope { Json = json });
    }
}
