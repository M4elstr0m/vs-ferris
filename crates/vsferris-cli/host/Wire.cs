using System;
using System.IO;
using System.Text;

namespace VsFerrisMod;

internal sealed class Writer
{
    private readonly MemoryStream stream = new();
    private readonly BinaryWriter binary;

    public Writer() => binary = new BinaryWriter(stream);

    public Writer U8(byte value) { binary.Write(value); return this; }
    public Writer Bool(bool value) => U8(value ? (byte)1 : (byte)0);
    public Writer I32(int value) { binary.Write(value); return this; }
    public Writer U32(uint value) { binary.Write(value); return this; }
    public Writer I64(long value) { binary.Write(value); return this; }
    public Writer F32(float value) { binary.Write(value); return this; }
    public Writer F64(double value) { binary.Write(value); return this; }

    public Writer Str(string value)
    {
        var bytes = Encoding.UTF8.GetBytes(value ?? "");
        binary.Write((uint)bytes.Length);
        binary.Write(bytes);
        return this;
    }

    public byte[] ToArray() => stream.ToArray();
}

internal sealed class Reader
{
    private readonly BinaryReader binary;
    private readonly long length;

    public Reader(byte[] bytes)
    {
        binary = new BinaryReader(new MemoryStream(bytes));
        length = bytes.Length;
    }

    public bool IsEmpty => binary.BaseStream.Position >= length;

    public byte U8() => IsEmpty ? (byte)0 : binary.ReadByte();
    public bool Bool() => U8() != 0;
    public int I32() => IsEmpty ? 0 : binary.ReadInt32();
    public uint U32() => IsEmpty ? 0 : binary.ReadUInt32();
    public long I64() => IsEmpty ? 0 : binary.ReadInt64();
    public float F32() => IsEmpty ? 0 : binary.ReadSingle();
    public double F64() => IsEmpty ? 0 : binary.ReadDouble();
    public string Str() => Encoding.UTF8.GetString(binary.ReadBytes(checked((int)U32())));
}
