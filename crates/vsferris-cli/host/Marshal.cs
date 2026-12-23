// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

using System;
using System.Collections.Concurrent;
using System.Buffers.Binary;
using System.Collections;
using System.Collections.Generic;
using System.Reflection;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using System.Text;
using Vintagestory.API.MathTools;

namespace VsFerrisMod;

// The layouts shared with the Rust side: slots, strings and arrays in the module's memory.
internal static partial class Vsf
{
    private const int Null = -1;

    // Set in the length of an array Rust lends as writable.
    private const int Writable = 1 << 30;

    private static Span<byte> At(int address, int length) => guest.Memory.AsSpan(address, length);

    // Allocating runs guest code, which may move the memory: take the span afterwards.
    private static int Allocate(int size, int align) => guest.export_vsf_alloc(size, align);

    public static void Put(int slot, long value) => BinaryPrimitives.WriteInt64LittleEndian(At(slot, 8), value);

    public static long Slot(int slot) => BinaryPrimitives.ReadInt64LittleEndian(At(slot, 8));

    public static int SlotInt(int slot) => unchecked((int)Slot(slot));

    public static void PutBool(int slot, bool value) => Put(slot, value ? 1 : 0);

    public static void PutFloat(int slot, float value) => Put(slot, unchecked((uint)BitConverter.SingleToInt32Bits(value)));

    public static float SlotFloat(int slot) => BitConverter.Int32BitsToSingle(SlotInt(slot));

    public static void PutDouble(int slot, double value) => Put(slot, BitConverter.DoubleToInt64Bits(value));

    public static double SlotDouble(int slot) => BitConverter.Int64BitsToDouble(Slot(slot));

    public static void PutObject(int slot, object value) => Put(slot, Add(value));

    // ---- Strings ----

    // Strings cannot change in C#, and a mod often passes the same text again, so the last one
    // made at an address is handed out again while the bytes there still spell it.
    private static readonly string[] Recent = new string[1024];
    private const int LongestKept = 4096;

    /// <summary>Reads a string Rust keeps ownership of.</summary>
    public static string Str(int pointer, int length)
    {
        if (length == Null) return null;
        if (length == 0) return "";
        var bytes = At(pointer, length);
        ref var recent = ref Recent[(uint)(pointer * 31 + length) % 1024];
        var held = recent;
        // True only when the bytes are ASCII and equal, so anything else is decoded.
        if (held != null && held.Length == length && Ascii.Equals(bytes, held)) return held;
        var made = Encoding.UTF8.GetString(bytes);
        if (length <= LongestKept) recent = made;
        return made;
    }

    private sealed record Decoded(long Key, string Value);

    private static readonly Decoded[] RecentLiterals = new Decoded[512];
    private static readonly ConcurrentDictionary<long, string> Literals = new();

    // For what Rust declares `&'static str`: it never moves or changes, so it is decoded once.
    public static string Literal(int pointer, int length)
    {
        var key = (long)pointer << 32 | (uint)length;
        ref var recent = ref RecentLiterals[(uint)(pointer ^ length) % 512];
        var held = recent;
        if (held != null && held.Key == key) return held.Value;
        var value = Literals.GetOrAdd(key, _ => Str(pointer, length));
        recent = new Decoded(key, value);
        return value;
    }

    public static string[] LiteralList(int pointer, int length)
    {
        var result = new string[length];
        for (var i = 0; i < length; i++)
        {
            var packed = Slot(pointer + i * 8);
            result[i] = Literal((int)(packed >> 32), unchecked((int)packed));
        }
        return result;
    }

    private static long PackString(string value)
    {
        if (value == null) return unchecked((uint)Null);
        var length = Encoding.UTF8.GetByteCount(value);
        if (length == 0) return 0;
        var pointer = Allocate(length, 1);
        Encoding.UTF8.GetBytes(value, At(pointer, length));
        return ((long)pointer << 32) | (uint)length;
    }

    /// <summary>A string handed to Rust, which frees it.</summary>
    public static long Pack(string value) => PackString(value);

    public static void PutString(int slot, string value)
    {
        var packed = PackString(value);
        Put(slot, packed);
    }

    public static string BorrowString(int slot)
    {
        var packed = Slot(slot);
        return Str((int)(packed >> 32), unchecked((int)packed));
    }

    public static string TakeString(int slot)
    {
        var packed = Slot(slot);
        int pointer = (int)(packed >> 32), length = unchecked((int)packed);
        var value = Str(pointer, length);
        if (length > 0) guest.export_vsf_free(pointer, length, 1);
        return value;
    }

    // ---- Arrays ----

    /// <summary>Copies an array Rust keeps ownership of.</summary>
    public static T[] ReadArray<T>(int pointer, int length) where T : unmanaged
    {
        if (length == Null) return null;
        length &= ~Writable;
        if (length == 0) return System.Array.Empty<T>();
        return MemoryMarshal.Cast<byte, T>(At(pointer, length * Unsafe.SizeOf<T>())).ToArray();
    }

    public static void CopyBack<T>(T[] values, int pointer, int length) where T : unmanaged
    {
        if (length == Null || (length & Writable) == 0 || values == null || values.Length == 0) return;
        var bytes = MemoryMarshal.AsBytes(values.AsSpan());
        bytes.CopyTo(At(pointer, bytes.Length));
    }

    public static void CopyBack(char[] values, int pointer, int length)
    {
        if (length == Null || (length & Writable) == 0 || values == null) return;
        CopyBack(System.Array.ConvertAll(values, c => (int)c), pointer, length);
    }

    public static char[] Chars(int pointer, int length) =>
        length == Null ? null : System.Array.ConvertAll(ReadArray<int>(pointer, length), c => (char)c);

    public static string[] Strings(int pointer, int length)
    {
        if (length == Null) return null;
        var result = new string[length];
        for (var i = 0; i < length; i++) result[i] = BorrowString(pointer + i * 8);
        return result;
    }

    private static long PackArray<T>(T[] values) where T : unmanaged
    {
        if (values == null) return unchecked((uint)Null);
        if (values.Length == 0) return 0;
        var size = values.Length * Unsafe.SizeOf<T>();
        var pointer = Allocate(size, Unsafe.SizeOf<T>());
        MemoryMarshal.AsBytes(values.AsSpan()).CopyTo(At(pointer, size));
        return ((long)pointer << 32) | (uint)values.Length;
    }

    public static void PutArray<T>(int slot, T[] values) where T : unmanaged
    {
        var packed = PackArray(values);
        Put(slot, packed);
    }

    public static void PutChars(int slot, char[] values) =>
        PutArray(slot, values == null ? null : System.Array.ConvertAll(values, c => (int)c));

    public static void PutStrings(int slot, string[] values)
    {
        if (values == null)
        {
            Put(slot, unchecked((uint)Null));
            return;
        }
        if (values.Length == 0)
        {
            Put(slot, 0);
            return;
        }
        var pointer = Allocate(values.Length * 8, 8);
        for (var i = 0; i < values.Length; i++) PutString(pointer + i * 8, values[i]);
        Put(slot, ((long)pointer << 32) | (uint)values.Length);
    }

    public static T[] BorrowArray<T>(int slot) where T : unmanaged
    {
        var packed = Slot(slot);
        return ReadArray<T>((int)(packed >> 32), unchecked((int)packed));
    }

    public static T[] TakeArray<T>(int slot) where T : unmanaged
    {
        var packed = Slot(slot);
        int pointer = (int)(packed >> 32), length = unchecked((int)packed);
        var values = ReadArray<T>(pointer, length);
        if (length > 0) guest.export_vsf_free(pointer, length * Unsafe.SizeOf<T>(), Unsafe.SizeOf<T>());
        return values;
    }

    public static char[] BorrowChars(int slot)
    {
        var values = BorrowArray<int>(slot);
        return values == null ? null : System.Array.ConvertAll(values, c => (char)c);
    }

    public static string[] BorrowStrings(int slot)
    {
        var packed = Slot(slot);
        return Strings((int)(packed >> 32), unchecked((int)packed));
    }

    public static char[] TakeChars(int slot)
    {
        var values = TakeArray<int>(slot);
        return values == null ? null : System.Array.ConvertAll(values, c => (char)c);
    }

    public static string[] TakeStrings(int slot)
    {
        var packed = Slot(slot);
        int pointer = (int)(packed >> 32), length = unchecked((int)packed);
        if (length == Null) return null;
        var result = new string[length];
        for (var i = 0; i < length; i++) result[i] = TakeString(pointer + i * 8);
        if (length > 0) guest.export_vsf_free(pointer, length * 8, 8);
        return result;
    }

    // ---- Vectors ----

    public static void PutValue(int slot, Vec3d value)
    {
        PutBool(slot, value != null);
        if (value == null) return;
        PutDouble(slot + 8, value.X);
        PutDouble(slot + 16, value.Y);
        PutDouble(slot + 24, value.Z);
    }

    public static void PutValue(int slot, Vec3f value)
    {
        PutBool(slot, value != null);
        if (value == null) return;
        PutFloat(slot + 8, value.X);
        PutFloat(slot + 16, value.Y);
        PutFloat(slot + 24, value.Z);
    }

    public static void PutValue(int slot, Vec3i value)
    {
        PutBool(slot, value != null);
        if (value == null) return;
        Put(slot + 8, value.X);
        Put(slot + 16, value.Y);
        Put(slot + 24, value.Z);
    }

    public static void PutValue(int slot, BlockPos value)
    {
        PutBool(slot, value != null);
        if (value == null) return;
        Put(slot + 8, value.X);
        Put(slot + 16, value.Y);
        Put(slot + 24, value.Z);
        Put(slot + 32, value.dimension);
    }

    public static Vec3d SlotVec3d(int slot) =>
        Slot(slot) == 0 ? null : new Vec3d(SlotDouble(slot + 8), SlotDouble(slot + 16), SlotDouble(slot + 24));

    public static Vec3f SlotVec3f(int slot) =>
        Slot(slot) == 0 ? null : new Vec3f(SlotFloat(slot + 8), SlotFloat(slot + 16), SlotFloat(slot + 24));

    public static Vec3i SlotVec3i(int slot) =>
        Slot(slot) == 0 ? null : new Vec3i(SlotInt(slot + 8), SlotInt(slot + 16), SlotInt(slot + 24));

    public static BlockPos SlotBlockPos(int slot) =>
        Slot(slot) == 0 ? null : new BlockPos(SlotInt(slot + 8), SlotInt(slot + 16), SlotInt(slot + 24), SlotInt(slot + 32));

    // ---- Conversions ----

    /// <summary>The object as the type a signature asks for, converting collections built in Rust.</summary>
    public static T As<T>(object value)
    {
        if (value is T typed) return typed;
        if (value == null) return default;
        return (T)Convert(value, typeof(T));
    }

    public static object Convert(object value, Type to)
    {
        if (value == null || to.IsInstanceOfType(value)) return value;
        var target = Nullable.GetUnderlyingType(to) ?? to;
        if (target.IsInstanceOfType(value)) return value;
        if (value is RustCallback callback && typeof(Delegate).IsAssignableFrom(target)) return callback.As(target);
        if (target.IsEnum) return Enum.ToObject(target, value);
        if (target.IsPointer) return value;
        if (value is IntPtr handle && target == typeof(UIntPtr)) return unchecked((UIntPtr)(ulong)(long)handle);
        if (value is IConvertible && typeof(IConvertible).IsAssignableFrom(target)) return System.Convert.ChangeType(value, target);

        if (value is IDictionary map)
        {
            var arguments = DictionaryArguments(target) ?? new[] { typeof(object), typeof(object) };
            var concrete = target.IsInterface || target.IsAbstract ? typeof(Dictionary<,>).MakeGenericType(arguments) : target;
            var result = Activator.CreateInstance(concrete);
            var set = concrete.GetProperty("Item", arguments[1], new[] { arguments[0] });
            foreach (DictionaryEntry entry in map)
                set.SetValue(result, Convert(entry.Value, arguments[1]), new[] { Convert(entry.Key, arguments[0]) });
            return result;
        }

        if (value is IEnumerable items)
        {
            var list = new List<object>();
            foreach (var item in items) list.Add(item);
            if (target.IsArray)
            {
                var element = target.GetElementType();
                var array = System.Array.CreateInstance(element, list.Count);
                for (var i = 0; i < list.Count; i++) array.SetValue(Convert(list[i], element), i);
                return array;
            }
            var itemType = ElementType(target) ?? typeof(object);
            var concrete = !target.IsInterface && !target.IsAbstract
                ? target
                : (target.IsGenericType && target.GetGenericTypeDefinition() == typeof(ISet<>) ? typeof(HashSet<>) : typeof(List<>))
                    .MakeGenericType(itemType);
            var result = Activator.CreateInstance(concrete);
            var add = concrete.GetMethod("Add", new[] { itemType }) ?? concrete.GetMethod("Enqueue", new[] { itemType });
            if (add == null) throw new InvalidCastException($"cannot build a {target} from a Rust collection");
            foreach (var item in list) add.Invoke(result, new[] { Convert(item, itemType) });
            return result;
        }
        throw new InvalidCastException($"a {value.GetType()} is not a {target}");
    }

    public static Type ElementType(Type collection)
    {
        if (collection.IsArray) return collection.GetElementType();
        var sequence = Find(collection, typeof(IEnumerable<>));
        return sequence?.GetGenericArguments()[0];
    }

    public static Type[] DictionaryArguments(Type type) => Find(type, typeof(IDictionary<,>))?.GetGenericArguments();

    public static Type Find(Type type, Type open)
    {
        if (type.IsGenericType && type.GetGenericTypeDefinition() == open) return type;
        foreach (var candidate in type.GetInterfaces())
        {
            if (candidate.IsGenericType && candidate.GetGenericTypeDefinition() == open) return candidate;
        }
        return null;
    }

    // ---- Values described by a code ----

    /// <summary>Hands a value to Rust in the layout its code names.</summary>
    public static void Write(string code, int slot, object value)
    {
        switch (code[0])
        {
            case 'z': PutBool(slot, value is true); return;
            case 'b': case 'B': case 'h': case 'H': case 'i': case 'l':
                Put(slot, value is int small ? small : System.Convert.ToInt64(value)); return;
            case 'I': Put(slot, System.Convert.ToUInt32(value)); return;
            case 'L': Put(slot, unchecked((long)System.Convert.ToUInt64(value))); return;
            case 'c': Put(slot, System.Convert.ToChar(value)); return;
            case 'f': PutFloat(slot, value is float single ? single : System.Convert.ToSingle(value)); return;
            case 'd': PutDouble(slot, value is double number ? number : System.Convert.ToDouble(value)); return;
            case '$': PutString(slot, value?.ToString()); return;
            case 'e': case 'E': Put(slot, value == null ? 0 : System.Convert.ToInt64(value)); return;
            case 'p': Put(slot, value is UIntPtr unsigned ? unchecked((long)(ulong)unsigned) : value is IntPtr address ? (long)address : 0); return;
            case 'V':
                if (code.EndsWith("Vec3d}")) PutValue(slot, (Vec3d)value);
                else if (code.EndsWith("Vec3f}")) PutValue(slot, (Vec3f)value);
                else if (code.EndsWith("Vec3i}")) PutValue(slot, (Vec3i)value);
                else PutValue(slot, (BlockPos)value);
                return;
            case 'a':
                switch (code[1])
                {
                    case 'z': PutArray(slot, As<bool[]>(value)); return;
                    case 'b': PutArray(slot, As<sbyte[]>(value)); return;
                    case 'B': PutArray(slot, As<byte[]>(value)); return;
                    case 'h': PutArray(slot, As<short[]>(value)); return;
                    case 'H': PutArray(slot, As<ushort[]>(value)); return;
                    case 'i': PutArray(slot, As<int[]>(value)); return;
                    case 'I': PutArray(slot, As<uint[]>(value)); return;
                    case 'l': PutArray(slot, As<long[]>(value)); return;
                    case 'L': PutArray(slot, As<ulong[]>(value)); return;
                    case 'f': PutArray(slot, As<float[]>(value)); return;
                    case 'd': PutArray(slot, As<double[]>(value)); return;
                    case 'c': PutChars(slot, As<char[]>(value)); return;
                    default: PutStrings(slot, As<string[]>(value)); return;
                }
            default: PutObject(slot, value); return;
        }
    }

    // Rust's collections and boxes treat every value as optional; scalars and enums then take a
    // presence slot before the value, the other layouts mark absence themselves.
    private static bool Flagged(string code) => code[0] is not ('$' or 'a' or 'o' or 'V');

    public static void WriteOptional(string code, int slot, object value)
    {
        if (Flagged(code))
        {
            PutBool(slot, value != null);
            if (value != null) Write(code, slot + 8, value);
        }
        else if (value != null) Write(code, slot, value);
        else Put(slot, code[0] is '$' or 'a' ? uint.MaxValue : 0);
    }

    public static object ReadOptional(string code, int slot)
    {
        if (Flagged(code)) return Slot(slot) == 0 ? null : Read(code, slot + 8);
        if (code[0] is '$' or 'a' && unchecked((uint)Slot(slot)) == uint.MaxValue) return null;
        return Read(code, slot);
    }

    /// <summary>Reads a value Rust is lending, leaving Rust the owner.</summary>
    public static object Read(string code, int slot)
    {
        switch (code[0])
        {
            case 'z': return Slot(slot) != 0;
            case 'b': return unchecked((sbyte)Slot(slot));
            case 'B': return unchecked((byte)Slot(slot));
            case 'h': return unchecked((short)Slot(slot));
            case 'H': return unchecked((ushort)Slot(slot));
            case 'i': return SlotInt(slot);
            case 'I': return unchecked((uint)Slot(slot));
            case 'l': return Slot(slot);
            case 'L': return unchecked((ulong)Slot(slot));
            case 'c': return unchecked((char)Slot(slot));
            case 'f': return SlotFloat(slot);
            case 'd': return SlotDouble(slot);
            case '$': return BorrowString(slot);
            case 'e': case 'E': return Enum.ToObject(Named(code[2..^1]), Slot(slot));
            case 'p': return (IntPtr)Slot(slot);
            case 'V':
                if (code.EndsWith("Vec3d}")) return SlotVec3d(slot);
                if (code.EndsWith("Vec3f}")) return SlotVec3f(slot);
                if (code.EndsWith("Vec3i}")) return SlotVec3i(slot);
                return SlotBlockPos(slot);
            case 'a':
                switch (code[1])
                {
                    case 'z': return BorrowArray<bool>(slot);
                    case 'b': return BorrowArray<sbyte>(slot);
                    case 'B': return BorrowArray<byte>(slot);
                    case 'h': return BorrowArray<short>(slot);
                    case 'H': return BorrowArray<ushort>(slot);
                    case 'i': return BorrowArray<int>(slot);
                    case 'I': return BorrowArray<uint>(slot);
                    case 'l': return BorrowArray<long>(slot);
                    case 'L': return BorrowArray<ulong>(slot);
                    case 'f': return BorrowArray<float>(slot);
                    case 'd': return BorrowArray<double>(slot);
                    case 'c': return BorrowChars(slot);
                    default: return BorrowStrings(slot);
                }
            default: return Get(SlotInt(slot));
        }
    }
}
