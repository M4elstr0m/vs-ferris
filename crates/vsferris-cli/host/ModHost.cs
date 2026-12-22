using System;
using System.Collections.Generic;
using Vintagestory.API.Client;
using Vintagestory.API.Common;
using Vintagestory.API.Server;

namespace VsFerrisMod;

// Owns one side's instance of the Rust mod and every registration it made.
internal sealed partial class ModHost
{
    // Behaviors are constructed by the game, so they look their host up by side.
    private static readonly Dictionary<EnumAppSide, ModHost> BySide = new();

    private readonly object gate = new();
    private readonly ICoreAPI api;
    private readonly ICoreServerAPI sapi;
    private readonly ICoreClientAPI capi;
    private readonly string modId;
    private GuestModule guest;

    public static ModHost For(EnumAppSide side)
    {
        lock (BySide) return BySide.GetValueOrDefault(side);
    }

    public ModHost(ICoreAPI api, string modId)
    {
        this.api = api;
        this.modId = modId;
        sapi = api as ICoreServerAPI;
        capi = api as ICoreClientAPI;
        lock (BySide) BySide[api.Side] = this;

        lock (gate)
        {
            guest = new GuestModule(this);
            var built = unchecked((uint)guest.export_vsferris_fingerprint());
            if (built != Protocol.Fingerprint)
            {
                Error("built with a vsferris crate that does not match the vsferris tool; update both and rebuild");
                guest = null;
                return;
            }
            Guarded("start", () => guest.export_vsferris_load(api.Side == EnumAppSide.Server ? 0 : 1));
        }
    }

    public void AssetsLoaded() => Guarded("assets loaded", () => guest.export_vsferris_assets_loaded());

    public void StartSide() => Guarded("start side", () => guest.export_vsferris_start_side());

    public void Dispose()
    {
        Guarded("dispose", () => guest.export_vsferris_dispose());
        lock (gate) guest = null;
        lock (BySide)
        {
            if (BySide.GetValueOrDefault(api.Side) == this) BySide.Remove(api.Side);
        }
    }

    // Runs guest code, containing panics so that they never take the game down.
    private void Guarded(string what, Action run)
    {
        lock (gate)
        {
            if (guest == null) return;
            var checkpoint = guest.Save();
            var mark = guest.export_vsferris_mark();
            try
            {
                run();
            }
            catch (Exception exception)
            {
                guest.Restore(checkpoint);
                guest.export_vsferris_recover(mark);
                Error($"{what} failed: {exception}");
            }
        }
    }

    public Reader Dispatch(uint handler, Writer payload = null)
    {
        var reply = Array.Empty<byte>();
        Guarded("event handler", () =>
        {
            var bytes = payload?.ToArray() ?? Array.Empty<byte>();
            var input = guest.export_vsferris_input(bytes.Length);
            bytes.CopyTo(guest.Memory.AsSpan(input));
            var packed = unchecked((ulong)guest.export_vsferris_dispatch(unchecked((int)handler)));
            reply = guest.Memory.AsSpan((int)(packed >> 32), (int)(uint)packed).ToArray();
        });
        return new Reader(reply);
    }

    private void Error(string message) => api.Logger.Error("{0}", $"[{modId}] {message}");
}
