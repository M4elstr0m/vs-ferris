use std::ops::{Add, Mul, Sub};

use vsferris_abi::{Reader, Writer};

/// A position or direction in the world, in blocks.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    /// East.
    pub x: f64,
    /// Up.
    pub y: f64,
    /// South.
    pub z: f64,
}

impl Vec3 {
    /// A vector from its components.
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    /// Straight-line distance to another position.
    pub fn distance_to(self, other: Self) -> f64 {
        let delta = self - other;
        (delta.x * delta.x + delta.y * delta.y + delta.z * delta.z).sqrt()
    }

    /// The block containing this position.
    pub fn block_pos(self) -> BlockPos {
        BlockPos::new(
            self.x.floor() as i32,
            self.y.floor() as i32,
            self.z.floor() as i32,
        )
    }

    pub(crate) fn write(self, writer: Writer) -> Writer {
        writer.f64(self.x).f64(self.y).f64(self.z)
    }

    pub(crate) fn read(reader: &mut Reader<'_>) -> Self {
        Self::new(reader.read_f64(), reader.read_f64(), reader.read_f64())
    }
}

impl Add for Vec3 {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y, self.z + other.z)
    }
}

impl Sub for Vec3 {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y, self.z - other.z)
    }
}

impl Mul<f64> for Vec3 {
    type Output = Self;
    fn mul(self, factor: f64) -> Self {
        Self::new(self.x * factor, self.y * factor, self.z * factor)
    }
}

/// The position of one block.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct BlockPos {
    /// East.
    pub x: i32,
    /// Up.
    pub y: i32,
    /// South.
    pub z: i32,
}

impl BlockPos {
    /// A block position from its coordinates.
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }

    /// The block `y` above this one.
    pub const fn up(self, y: i32) -> Self {
        Self::new(self.x, self.y + y, self.z)
    }

    /// The middle of the block.
    pub fn center(self) -> Vec3 {
        Vec3::new(
            f64::from(self.x) + 0.5,
            f64::from(self.y) + 0.5,
            f64::from(self.z) + 0.5,
        )
    }

    pub(crate) fn write(self, writer: Writer) -> Writer {
        writer.i32(self.x).i32(self.y).i32(self.z)
    }

    pub(crate) fn read(reader: &mut Reader<'_>) -> Self {
        Self::new(reader.read_i32(), reader.read_i32(), reader.read_i32())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negative_positions_round_down_to_their_block() {
        assert_eq!(
            Vec3::new(-0.5, 2.9, -1.0).block_pos(),
            BlockPos::new(-1, 2, -1)
        );
    }
}
