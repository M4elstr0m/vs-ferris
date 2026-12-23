// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

    private const int PageSize = 65536;
    private const int MaxCallDepth = 2048;

    private byte[] memory;
    private int depth;

    private static Exception Trap(string reason) => new WasmTrapException(reason);

    [MethodImpl(MethodImplOptions.AggressiveInlining)]
    private void Enter()
    {
        if (++depth > MaxCallDepth) throw Trap("call stack exhausted");
    }

    private static int Address(int baseAddress, uint offset) =>
        checked((int)((ulong)unchecked((uint)baseAddress) + offset));

    // Every machine the game runs on is little endian, as WebAssembly is, so a value is read
    // straight from the bytes once it is known to lie within them.
    [MethodImpl(MethodImplOptions.AggressiveInlining)]
    private ref byte Cell(int a, int size)
    {
        var bytes = memory;
        if ((uint)a > (long)bytes.Length - size) OutOfBounds();
        return ref Unsafe.Add(ref MemoryMarshal.GetArrayDataReference(bytes), (nint)(uint)a);
    }

    private static void OutOfBounds() => throw Trap("out of bounds memory access");

    private byte Load8(int a) => memory[a];
    [MethodImpl(MethodImplOptions.AggressiveInlining)]
    private short LoadI16(int a) => Unsafe.ReadUnaligned<short>(ref Cell(a, 2));
    [MethodImpl(MethodImplOptions.AggressiveInlining)]
    private int LoadI32(int a) => Unsafe.ReadUnaligned<int>(ref Cell(a, 4));
    [MethodImpl(MethodImplOptions.AggressiveInlining)]
    private long LoadI64(int a) => Unsafe.ReadUnaligned<long>(ref Cell(a, 8));
    [MethodImpl(MethodImplOptions.AggressiveInlining)]
    private float LoadF32(int a) => Unsafe.ReadUnaligned<float>(ref Cell(a, 4));
    [MethodImpl(MethodImplOptions.AggressiveInlining)]
    private double LoadF64(int a) => Unsafe.ReadUnaligned<double>(ref Cell(a, 8));

    private void Store8(int a, byte v) => memory[a] = v;
    [MethodImpl(MethodImplOptions.AggressiveInlining)]
    private void StoreI16(int a, short v) => Unsafe.WriteUnaligned(ref Cell(a, 2), v);
    [MethodImpl(MethodImplOptions.AggressiveInlining)]
    private void StoreI32(int a, int v) => Unsafe.WriteUnaligned(ref Cell(a, 4), v);
    [MethodImpl(MethodImplOptions.AggressiveInlining)]
    private void StoreI64(int a, long v) => Unsafe.WriteUnaligned(ref Cell(a, 8), v);
    [MethodImpl(MethodImplOptions.AggressiveInlining)]
    private void StoreF32(int a, float v) => Unsafe.WriteUnaligned(ref Cell(a, 4), v);
    [MethodImpl(MethodImplOptions.AggressiveInlining)]
    private void StoreF64(int a, double v) => Unsafe.WriteUnaligned(ref Cell(a, 8), v);

    private int MemorySize() => memory.Length / PageSize;

    private int MemoryGrow(int pages)
    {
        int previous = MemorySize();
        long requested = (long)previous + unchecked((uint)pages);
        if (requested > MaximumPages) return -1;
        Array.Resize(ref memory, (int)(requested * PageSize));
        return previous;
    }

    private void MemoryCopy(int target, int source, int length) =>
        memory.AsSpan(source, length).CopyTo(memory.AsSpan(target, length));

    private void MemoryFill(int target, int value, int length) =>
        memory.AsSpan(target, length).Fill(unchecked((byte)value));

    private static int RemS(int a, int b) => b == -1 ? 0 : a % b;
    private static long RemS(long a, long b) => b == -1 ? 0 : a % b;

    private static int TruncI32S(double x) =>
        x > -2147483649.0 && x < 2147483648.0 ? (int)x : throw Trap("invalid conversion to integer");

    private static int TruncI32U(double x) =>
        x > -1.0 && x < 4294967296.0 ? unchecked((int)(uint)x) : throw Trap("invalid conversion to integer");

    private static long TruncI64S(double x) =>
        x >= -9223372036854775808.0 && x < 9223372036854775808.0 ? (long)x : throw Trap("invalid conversion to integer");

    private static long TruncI64U(double x) =>
        x > -1.0 && x < 18446744073709551616.0 ? unchecked((long)(ulong)x) : throw Trap("invalid conversion to integer");

    /// <summary>Guest linear memory. Re-read after any guest call, because growing replaces it.</summary>
    internal byte[] Memory => memory;
