using System.Collections.Generic;
using Vintagestory.API.Common;
using Vintagestory.API.Datastructures;
using Vintagestory.API.Server;

namespace VsFerrisMod;

internal sealed partial class ModHost
{
    private readonly Dictionary<uint, (long Id, bool Repeating)> timers = new();

    private void Subscribe(uint handler, string kind)
    {
        if (kind.StartsWith("Message:"))
        {
            messageHandlers[kind.Substring("Message:".Length)] = handler;
            return;
        }

        switch (kind)
        {
            case "EntitySpawn":
                api.Event.OnEntitySpawn += entity => Dispatch(handler, new Writer().I64(entity.EntityId));
                return;
            case "EntityDespawn":
                api.Event.OnEntityDespawn += (entity, _) => Dispatch(handler, new Writer().I64(entity.EntityId));
                return;
            case "LevelFinalize" when capi != null:
                capi.Event.LevelFinalize += () => Dispatch(handler);
                return;
        }

        if (sapi == null)
        {
            Error($"{kind} is only available on the server");
            return;
        }

        void OnPlayer(IServerPlayer player) => Dispatch(handler, WritePlayer(new Writer(), player));

        switch (kind)
        {
            case "PlayerJoin":
                sapi.Event.PlayerJoin += OnPlayer;
                break;
            case "PlayerNowPlaying":
                sapi.Event.PlayerNowPlaying += OnPlayer;
                break;
            case "PlayerLeave":
                sapi.Event.PlayerLeave += OnPlayer;
                break;
            case "PlayerDeath":
                sapi.Event.PlayerDeath += (player, _) => OnPlayer(player);
                break;
            case "PlayerChat":
                sapi.Event.PlayerChat += (IServerPlayer player, int _, ref string message, ref string _, BoolRef _) =>
                    Dispatch(handler, WritePlayer(new Writer(), player).Str(message));
                break;
            case "DidBreakBlock":
                sapi.Event.DidBreakBlock += (player, _, selection) =>
                    Dispatch(handler, WriteBlockPos(WritePlayer(new Writer(), player), selection.Position));
                break;
            case "DidPlaceBlock":
                sapi.Event.DidPlaceBlock += (player, _, selection, _) =>
                    Dispatch(handler, WriteBlockPos(WritePlayer(new Writer(), player), selection.Position));
                break;
            default:
                Error($"unknown event {kind}");
                break;
        }
    }

    private void RegisterCommand(uint handler, string name, string description, string privilege)
    {
        api.ChatCommands.Create(name)
            .WithDescription(description)
            .RequiresPrivilege(privilege)
            .WithArgs(api.ChatCommands.Parsers.OptionalAll("args"))
            .HandleWith(call =>
            {
                var payload = new Writer();
                var player = call.Caller.Player;
                payload.Bool(player != null);
                if (player != null) WritePlayer(payload, player);
                var words = ((call[0] as string) ?? "").Split(' ', System.StringSplitOptions.RemoveEmptyEntries);
                payload.U32((uint)words.Length);
                foreach (var word in words) payload.Str(word);

                var result = Dispatch(handler, payload);
                if (result.IsEmpty) return TextCommandResult.Error("The command failed; see the server log.");
                var success = result.Bool();
                var message = result.Str();
                return success ? TextCommandResult.Success(message) : TextCommandResult.Error(message);
            });
    }

    private void RegisterTickListener(uint handler, int milliseconds)
    {
        var id = api.Event.RegisterGameTickListener(
            deltaTime => Dispatch(handler, new Writer().F32(deltaTime)), milliseconds);
        timers[handler] = (id, true);
    }

    private void RegisterCallback(uint handler, int milliseconds)
    {
        var id = api.Event.RegisterCallback(_ =>
        {
            timers.Remove(handler);
            Dispatch(handler);
        }, milliseconds);
        timers[handler] = (id, false);
    }

    private void Unregister(uint handler)
    {
        if (!timers.Remove(handler, out var timer)) return;
        if (timer.Repeating) api.Event.UnregisterGameTickListener(timer.Id);
        else api.Event.UnregisterCallback(timer.Id);
    }
}
