using Vintagestory.API.Common;
using Vintagestory.API.Server;
using Vintagestory.API.Client;

namespace VsFerrisMod;

public sealed class ModEntry : ModSystem
{
    private ModHost host;

    public override void Start(ICoreAPI api) => host = new ModHost(api, Mod.Info.ModID);

    public override void AssetsLoaded(ICoreAPI api) => host?.AssetsLoaded();

    public override void StartServerSide(ICoreServerAPI api) => host?.StartSide();

    public override void StartClientSide(ICoreClientAPI api) => host?.StartSide();

    public override void Dispose()
    {
        host?.Dispose();
        host = null;
    }
}
