// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

using System;
using System.Runtime.InteropServices;
using Vintagestory.API.Client;
using Vintagestory.API.MathTools;
using Vintagestory.GameContent;

namespace VsFerrisMod;

// GenCuboidMesh takes stack-only structs, which no generated code can build.
internal sealed unsafe partial class GuestModule
{
    private void rt_cuboid_mesh(int objects, int numbers, int addresses, int converter)
    {
        Together();
        var closure = new Closure(converter);
        try
        {
            var given = MemoryMarshal.Cast<byte, int>(Memory.AsSpan(objects, 5 * 4)).ToArray();
            var number = MemoryMarshal.Cast<byte, int>(Memory.AsSpan(numbers, 23 * 4)).ToArray();
            var address = MemoryMarshal.Cast<byte, long>(Memory.AsSpan(addresses, 2 * 8)).ToArray();

            var face = new BlockEntityMicroBlock.GenFaceInfo
            {
                capi = (ICoreClientAPI)Vsf.Get(given[0]),
                targetMesh = (MeshData)Vsf.Get(given[1]),
                originalBounds = (int*)(nint)address[0],
                posPacked = number[0],
                width = number[1],
                length = number[2],
                face = number[3],
                facing = (BlockFacing)Vsf.Get(given[2]),
                AnyFrostable = number[4] != 0,
                flags = number[5],
                subPixelPaddingx = BitConverter.Int32BitsToSingle(number[6]),
                subPixelPaddingy = BitConverter.Int32BitsToSingle(number[7]),
                converter = (int width, int length, out float u, out float v, out float scale) =>
                {
                    lock (Vsf.Gate)
                    {
                        var call = Vsf.Begin(5);
                        try
                        {
                            Vsf.Put(call.Slots, width);
                            Vsf.Put(call.Slots + 8, length);
                            Vsf.Invoke(closure.Id, call.Slots);
                            u = Vsf.SlotFloat(call.Slots + 16);
                            v = Vsf.SlotFloat(call.Slots + 24);
                            scale = Vsf.SlotFloat(call.Slots + 32);
                        }
                        catch (Exception e)
                        {
                            Vsf.Fail(call, "a size converter", e);
                            u = v = scale = 0;
                        }
                        finally
                        {
                            Vsf.End(call);
                        }
                    }
                },
            };
            var plane = new BlockEntityMicroBlock.GenPlaneInfo
            {
                blockMaterials = (RefList<BlockEntityMicroBlock.VoxelMaterial>)Vsf.Get(given[3]),
                decorMaterials = given[4] == 0 ? null : (RefList<BlockEntityMicroBlock.VoxelMaterial>)Vsf.Get(given[4]),
                voxels = (BlockEntityMicroBlock.VoxelInfo*)(nint)address[1],
                materialIndex = number[8],
                fromA = number[9],
                toA = number[10],
                fromB = number[11],
                toB = number[12],
                c = number[13],
                stepA = number[14],
                stepB = number[15],
                faceOffsetZ = number[16],
            };
            BlockEntityMicroBlock.GenCuboidMesh(ref face, ref plane,
                number[17], number[18], number[19], number[20], number[21], number[22]);
        }
        catch (Exception e)
        {
            Vsf.Threw("BlockEntityMicroBlock.GenCuboidMesh", e);
        }
    }
}
