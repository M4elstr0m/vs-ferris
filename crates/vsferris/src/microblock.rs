// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! The mesh builder of chiselled blocks. Its parameters are stack-only C# structs, which the
//! generator cannot bind, so they are written out here.

use crate::api::client::{ICoreClientAPI, MeshData};
use crate::api::math_tools::BlockFacing;
use crate::game_content::{BlockEntityMicroBlockVoxelMaterial, RefList};
use crate::math::Vec3i;
use crate::rt::{NativePtr, Object, ObjectType, closure, raw, rt_import};

/// C#'s `BlockEntityMicroBlock.GenFaceInfo`: the face being meshed.
pub struct MicroblockFace {
    pub api: ICoreClientAPI,
    pub mesh: MeshData,
    /// Four numbers in native memory: `originalBounds`.
    pub original_bounds: NativePtr,
    pub position: i32,
    pub width: i32,
    pub length: i32,
    pub face: i32,
    pub facing: BlockFacing,
    pub any_frostable: bool,
    pub sub_pixel_padding: (f32, f32),
    pub flags: i32,
}

/// C#'s `BlockEntityMicroBlock.GenPlaneInfo`: the plane of voxels the face lies in.
pub struct MicroblockPlane {
    pub block_materials: RefList<BlockEntityMicroBlockVoxelMaterial>,
    pub decor_materials: Option<RefList<BlockEntityMicroBlockVoxelMaterial>>,
    pub voxels: NativePtr,
    pub material_index: i32,
    pub from_a: i32,
    pub to_a: i32,
    pub from_b: i32,
    pub to_b: i32,
    pub c: i32,
    pub step_a: i32,
    pub step_b: i32,
    pub face_offset_z: i32,
}

/// `BlockEntityMicroBlock.GenCuboidMesh`. `converter` maps a face's width and length in voxels to
/// its texture coordinates, as the game's `SizeConverter` does.
pub fn generate_cuboid_mesh(
    face: &MicroblockFace,
    plane: &MicroblockPlane,
    from: Vec3i,
    to: Vec3i,
    converter: impl Fn(i32, i32) -> (f32, f32, f32) + 'static,
) {
    let host = rt_import!(
        "cuboid_mesh",
        fn(objects: u32, numbers: u32, addresses: u32, converter: u32)
    );
    let objects = [
        raw(&face.api),
        raw(&face.mesh),
        raw(&face.facing),
        raw(&plane.block_materials),
        plane
            .decor_materials
            .as_ref()
            .map_or(0, |materials| raw::<Object>(materials.as_object())),
    ];
    let numbers = [
        face.position,
        face.width,
        face.length,
        face.face,
        i32::from(face.any_frostable),
        face.flags,
        face.sub_pixel_padding.0.to_bits() as i32,
        face.sub_pixel_padding.1.to_bits() as i32,
        plane.material_index,
        plane.from_a,
        plane.to_a,
        plane.from_b,
        plane.to_b,
        plane.c,
        plane.step_a,
        plane.step_b,
        plane.face_offset_z,
        from.x,
        from.y,
        from.z,
        to.x,
        to.y,
        to.z,
    ];
    let addresses = [face.original_bounds.0, plane.voxels.0];
    let converter = closure(move |slots| {
        // SAFETY: the host passes the size in two slots and reads three back.
        unsafe {
            let (u, v, scale) = converter(*slots as i32, *slots.add(1) as i32);
            *slots.add(2) = u64::from(u.to_bits());
            *slots.add(3) = u64::from(v.to_bits());
            *slots.add(4) = u64::from(scale.to_bits());
        }
    });
    unsafe {
        host(
            objects.as_ptr() as usize as u32,
            numbers.as_ptr() as usize as u32,
            addresses.as_ptr() as usize as u32,
            converter,
        )
    }
}
