// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

using System;
using System.Runtime.InteropServices;

namespace VsFerrisMod;

// Memory outside the module, for the game's members that take and give addresses.
internal sealed unsafe partial class GuestModule
{
    private void rt_native_read(long from, int to, int bytes) =>
        new ReadOnlySpan<byte>((void*)(nint)from, bytes).CopyTo(Memory.AsSpan(to, bytes));

    private void rt_native_write(long to, int from, int bytes) =>
        Memory.AsSpan(from, bytes).CopyTo(new Span<byte>((void*)(nint)to, bytes));

    private long rt_native_alloc(int bytes)
    {
        var address = Marshal.AllocHGlobal(Math.Max(bytes, 1));
        new Span<byte>((void*)address, bytes).Clear();
        return (long)address;
    }

    private void rt_native_free(long address) => Marshal.FreeHGlobal((IntPtr)address);
}
