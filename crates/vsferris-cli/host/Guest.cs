using System;

namespace VsFerrisMod;

// The hand-written half of the translated module: the functions the Rust code imports.
internal sealed partial class GuestModule
{
    private readonly ModHost host;
    private byte[] reply = Array.Empty<byte>();

    internal GuestModule(ModHost host)
    {
        this.host = host;
        Initialize();
    }

    private int vsferris_call(int op, int pointer, int length)
    {
        var arguments = new Reader(Memory.AsSpan(pointer, length).ToArray());
        // Assigned only after the request: it may dispatch events that make their own requests.
        var result = host.Request((Op)op, arguments);
        reply = result;
        return result.Length;
    }

    private void vsferris_take(int pointer) => reply.CopyTo(Memory.AsSpan(pointer));
}
