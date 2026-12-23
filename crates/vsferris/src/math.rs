// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! Positions and vectors, as plain Rust values: arithmetic on them never leaves the mod.
//!
//! Where C# holds the same thing as an object, `...Ref` types in [`crate::api::math_tools`]
//! reach that object and its remaining members.
//!
//! # Examples
//!
//! ```rust
//! use vsferris::math::{BlockPos, Vec3d};
//!
//! let from = Vec3d::new(0.0, 0.0, 0.0);
//! let to = Vec3d::new(3.0, 4.0, 0.0);
//! assert_eq!(from.distance_to(to), 5.0);
//! assert_eq!((to - from).normalized() * 10.0, Vec3d::new(6.0, 8.0, 0.0));
//!
//! let block: BlockPos = to.block_pos();
//! assert_eq!(block.neighbours().len(), 6);
//! ```

use std::ops::{Add, AddAssign, Div, Mul, Neg, Sub, SubAssign};

macro_rules! vector {
    ($name:ident, $scalar:ty, $doc:literal) => {
        #[doc = $doc]
        #[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
        pub struct $name {
            pub x: $scalar,
            pub y: $scalar,
            pub z: $scalar,
        }

        impl $name {
            /// All three components zero.
            pub const ZERO: Self = Self::new(0 as $scalar, 0 as $scalar, 0 as $scalar);

            /// A vector of these components.
            pub const fn new(x: $scalar, y: $scalar, z: $scalar) -> Self {
                Self { x, y, z }
            }

            /// The dot product.
            pub fn dot(self, other: Self) -> $scalar {
                self.x * other.x + self.y * other.y + self.z * other.z
            }

            /// The length squared, which is enough to compare distances.
            pub fn length_squared(self) -> $scalar {
                self.dot(self)
            }
        }

        impl Add for $name {
            type Output = Self;
            fn add(self, other: Self) -> Self {
                Self::new(self.x + other.x, self.y + other.y, self.z + other.z)
            }
        }

        impl Sub for $name {
            type Output = Self;
            fn sub(self, other: Self) -> Self {
                Self::new(self.x - other.x, self.y - other.y, self.z - other.z)
            }
        }

        impl Mul<$scalar> for $name {
            type Output = Self;
            fn mul(self, factor: $scalar) -> Self {
                Self::new(self.x * factor, self.y * factor, self.z * factor)
            }
        }

        impl Div<$scalar> for $name {
            type Output = Self;
            fn div(self, divisor: $scalar) -> Self {
                Self::new(self.x / divisor, self.y / divisor, self.z / divisor)
            }
        }

        impl AddAssign for $name {
            fn add_assign(&mut self, other: Self) {
                *self = *self + other;
            }
        }

        impl SubAssign for $name {
            fn sub_assign(&mut self, other: Self) {
                *self = *self - other;
            }
        }

        impl From<($scalar, $scalar, $scalar)> for $name {
            fn from((x, y, z): ($scalar, $scalar, $scalar)) -> Self {
                Self::new(x, y, z)
            }
        }
    };
}

vector!(
    Vec3d,
    f64,
    "A position or direction in the world, C#'s `Vec3d`."
);
vector!(Vec3f, f32, "A small direction or offset, C#'s `Vec3f`.");
vector!(Vec3i, i32, "Three integers, C#'s `Vec3i`.");

macro_rules! real_vector {
    ($name:ident, $scalar:ty) => {
        impl $name {
            /// The length of the vector.
            pub fn length(self) -> $scalar {
                self.length_squared().sqrt()
            }

            /// The distance between two points.
            pub fn distance_to(self, other: Self) -> $scalar {
                (self - other).length()
            }

            /// This direction with length one, or zero if it has no length.
            pub fn normalized(self) -> Self {
                let length = self.length();
                if length == 0.0 {
                    Self::ZERO
                } else {
                    self / length
                }
            }
        }

        impl Neg for $name {
            type Output = Self;
            fn neg(self) -> Self {
                Self::new(-self.x, -self.y, -self.z)
            }
        }
    };
}

real_vector!(Vec3d, f64);
real_vector!(Vec3f, f32);

impl Vec3d {
    /// The block containing this point.
    pub fn block_pos(self) -> BlockPos {
        BlockPos::new(
            self.x.floor() as i32,
            self.y.floor() as i32,
            self.z.floor() as i32,
        )
    }

    /// The same vector in single precision.
    pub fn to_vec3f(self) -> Vec3f {
        Vec3f::new(self.x as f32, self.y as f32, self.z as f32)
    }
}

impl Vec3f {
    /// The same vector in double precision.
    pub fn to_vec3d(self) -> Vec3d {
        Vec3d::new(self.x.into(), self.y.into(), self.z.into())
    }
}

/// A block position, C#'s `BlockPos`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BlockPos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub dimension: i32,
}

impl BlockPos {
    /// A position in the overworld.
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        Self {
            x,
            y,
            z,
            dimension: 0,
        }
    }

    /// The position this far away, in the same dimension.
    pub const fn offset(self, x: i32, y: i32, z: i32) -> Self {
        Self {
            x: self.x + x,
            y: self.y + y,
            z: self.z + z,
            dimension: self.dimension,
        }
    }

    /// The position above.
    pub const fn up(self) -> Self {
        self.offset(0, 1, 0)
    }

    /// The position below.
    pub const fn down(self) -> Self {
        self.offset(0, -1, 0)
    }

    /// The six positions sharing a face with this one.
    pub const fn neighbours(self) -> [Self; 6] {
        [
            self.offset(0, 0, -1),
            self.offset(1, 0, 0),
            self.offset(0, 0, 1),
            self.offset(-1, 0, 0),
            self.up(),
            self.down(),
        ]
    }

    /// The middle of the block.
    pub fn center(self) -> Vec3d {
        Vec3d::new(
            f64::from(self.x) + 0.5,
            f64::from(self.y) + 0.5,
            f64::from(self.z) + 0.5,
        )
    }

    /// Steps needed walking along the axes.
    pub fn manhattan_distance(self, other: Self) -> i32 {
        (self.x - other.x).abs() + (self.y - other.y).abs() + (self.z - other.z).abs()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_of_a_negative_point_rounds_down() {
        assert_eq!(
            Vec3d::new(-0.5, 1.5, -2.0).block_pos(),
            BlockPos::new(-1, 1, -2)
        );
    }

    #[test]
    fn distances() {
        assert_eq!(Vec3d::ZERO.distance_to(Vec3d::new(3.0, 4.0, 0.0)), 5.0);
        assert_eq!(
            BlockPos::new(1, 2, 3).manhattan_distance(BlockPos::default()),
            6
        );
        assert_eq!(Vec3f::ZERO.normalized(), Vec3f::ZERO);
    }
}
