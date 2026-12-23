// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! How values are laid out in the 8-byte slots that carry arguments between C# and Rust, and the
//! forms in which strings and arrays cross.
//!
//! `load` takes ownership of what the host put in a slot, `lend` shows a value to the host while
//! keeping it, and `store` hands it over.

use std::alloc::{Layout, alloc, dealloc};
use std::mem::ManuallyDrop;

use super::{Object, ObjectType};
use crate::math::{BlockPos, Vec3d, Vec3f, Vec3i};

/// The length that stands for C#'s `null` string or array.
const NULL: u32 = u32::MAX;

/// A type that occupies a fixed number of slots.
#[doc(hidden)]
pub trait Slot: Sized {
    const WIDTH: usize = 1;
    const CODE: &'static str;
    /// # Safety
    /// `slots` must hold `WIDTH` slots written by the host for this type.
    unsafe fn load(slots: *const u64) -> Self;
    /// # Safety
    /// `slots` must have room for `WIDTH` slots.
    unsafe fn lend(&self, slots: *mut u64);
    /// # Safety
    /// `slots` must have room for `WIDTH` slots.
    unsafe fn store(self, slots: *mut u64);
}

/// A type that can also be absent: C#'s nullable references and nullable values.
#[doc(hidden)]
pub trait OptionSlot: Sized {
    const WIDTH: usize;
    const CODE: &'static str;
    /// The C# name of the type.
    const TYPE: &'static str;
    /// # Safety
    /// As [`Slot::load`].
    unsafe fn load_option(slots: *const u64) -> Option<Self>;
    /// # Safety
    /// As [`Slot::lend`].
    unsafe fn lend_value(&self, slots: *mut u64);
    /// # Safety
    /// As [`Slot::store`].
    unsafe fn store_value(self, slots: *mut u64);
    /// # Safety
    /// As [`Slot::store`].
    unsafe fn store_none(slots: *mut u64);
}

impl<T: OptionSlot> Slot for Option<T> {
    const WIDTH: usize = T::WIDTH;
    const CODE: &'static str = T::CODE;
    unsafe fn load(slots: *const u64) -> Self {
        unsafe { T::load_option(slots) }
    }
    unsafe fn lend(&self, slots: *mut u64) {
        match self {
            Some(value) => unsafe { value.lend_value(slots) },
            None => unsafe { T::store_none(slots) },
        }
    }
    unsafe fn store(self, slots: *mut u64) {
        match self {
            Some(value) => unsafe { value.store_value(slots) },
            None => unsafe { T::store_none(slots) },
        }
    }
}

macro_rules! scalars {
    ($($type:ty, $code:literal, $cs:literal, $value:ident => $to:expr, $slot:ident => $from:expr;)+) => {
        $(
            impl Slot for $type {
                const CODE: &'static str = $code;
                unsafe fn load(slots: *const u64) -> Self {
                    let $slot = unsafe { *slots };
                    $from
                }
                unsafe fn lend(&self, slots: *mut u64) {
                    let $value = *self;
                    unsafe { *slots = $to }
                }
                unsafe fn store(self, slots: *mut u64) {
                    let $value = self;
                    unsafe { *slots = $to }
                }
            }
            impl OptionSlot for $type {
                const WIDTH: usize = 2;
                const CODE: &'static str = $code;
                const TYPE: &'static str = $cs;
                unsafe fn load_option(slots: *const u64) -> Option<Self> {
                    unsafe { (*slots != 0).then(|| <$type as Slot>::load(slots.add(1))) }
                }
                unsafe fn lend_value(&self, slots: *mut u64) {
                    unsafe {
                        *slots = 1;
                        Slot::lend(self, slots.add(1));
                    }
                }
                unsafe fn store_value(self, slots: *mut u64) {
                    unsafe { self.lend_value(slots) }
                }
                unsafe fn store_none(slots: *mut u64) {
                    unsafe { *slots = 0 }
                }
            }
        )+
    };
}

scalars! {
    bool, "z", "bool", v => v as u64, s => s != 0;
    i8, "b", "sbyte", v => v as u64, s => s as i8;
    u8, "B", "byte", v => v as u64, s => s as u8;
    i16, "h", "short", v => v as u64, s => s as i16;
    u16, "H", "ushort", v => v as u64, s => s as u16;
    i32, "i", "int", v => v as u64, s => s as i32;
    u32, "I", "uint", v => v as u64, s => s as u32;
    i64, "l", "long", v => v as u64, s => s as i64;
    u64, "L", "ulong", v => v, s => s;
    f32, "f", "float", v => u64::from(v.to_bits()), s => f32::from_bits(s as u32);
    f64, "d", "double", v => v.to_bits(), s => f64::from_bits(s);
    char, "c", "char", v => u64::from(u32::from(v)), s => char::from_u32(s as u32).unwrap_or_default();
}

fn pack(pointer: *const u8, length: u32) -> u64 {
    (u64::from(pointer as usize as u32) << 32) | u64::from(length)
}

fn unpack<T>(packed: u64) -> (*mut T, u32) {
    ((packed >> 32) as usize as *mut T, packed as u32)
}

/// Takes a string the host allocated.
#[doc(hidden)]
pub fn string(packed: i64) -> String {
    let (pointer, length) = unpack::<u8>(packed as u64);
    if length == NULL || length == 0 {
        return String::new();
    }
    // SAFETY: the host allocates exactly `length` bytes of UTF-8 through `vsf_alloc`.
    unsafe { String::from_raw_parts(pointer, length as usize, length as usize) }
}

#[doc(hidden)]
pub fn str_parts(value: &str) -> (u32, u32) {
    (value.as_ptr() as usize as u32, value.len() as u32)
}

#[doc(hidden)]
pub fn optional_str(value: Option<&str>) -> (u32, u32) {
    value.map_or((0, NULL), str_parts)
}

/// A value with the same representation in Rust and C# arrays.
pub trait Primitive: Copy + Slot {
    const ARRAY: &'static str;
    const ARRAY_TYPE: &'static str;
}

macro_rules! primitives {
    ($($type:ty => $array:literal $cs:literal),+) => {
        $(impl Primitive for $type {
            const ARRAY: &'static str = $array;
            const ARRAY_TYPE: &'static str = $cs;
        })+
    };
}

primitives!(
    bool => "az" "bool[]", i8 => "ab" "sbyte[]", u8 => "aB" "byte[]", i16 => "ah" "short[]",
    u16 => "aH" "ushort[]", i32 => "ai" "int[]", u32 => "aI" "uint[]", i64 => "al" "long[]",
    u64 => "aL" "ulong[]", f32 => "af" "float[]", f64 => "ad" "double[]", char => "ac" "char[]"
);

#[doc(hidden)]
pub fn slice_parts<T: Primitive>(value: &[T]) -> (u32, u32) {
    (value.as_ptr() as usize as u32, value.len() as u32)
}

#[doc(hidden)]
pub fn optional_slice<T: Primitive>(value: Option<&[T]>) -> (u32, u32) {
    value.map_or((0, NULL), slice_parts)
}

// Set in the length of an array the host is to write back.
const WRITABLE: u32 = 1 << 30;

/// An element the game can write into a Rust array: anything but `char`, which holds fewer values
/// than C#'s.
pub trait Writable: Primitive {}

macro_rules! writable {
    ($($type:ty),+) => {
        $(impl Writable for $type {})+
    };
}

writable!(bool, i8, u8, i16, u16, i32, u32, i64, u64, f32, f64);

/// An array passed to the game. A shared one is copied in; a `&mut` one also receives whatever
/// the game wrote into it, as C# code filling a buffer expects.
///
/// ```ignore
/// let mut pixels = vec![0_i32; 16];
/// bitmap.fill(&mut pixels);
/// ```
pub trait ArrayArg<T: Primitive> {
    #[doc(hidden)]
    fn parts(&mut self) -> (u32, u32);
}

macro_rules! array_args {
    ($($target:ty),+) => {
        $(
            impl<T: Primitive> ArrayArg<T> for $target {
                #[inline]
                fn parts(&mut self) -> (u32, u32) {
                    slice_parts(&self[..])
                }
            }
        )+
    };
}

array_args!(&[T], &Vec<T>, Vec<T>);

macro_rules! writable_args {
    ($($target:ty),+) => {
        $(
            impl<T: Writable> ArrayArg<T> for $target {
                #[inline]
                fn parts(&mut self) -> (u32, u32) {
                    let length = self.len() as u32;
                    (self.as_mut_ptr() as usize as u32, length | WRITABLE)
                }
            }
        )+
    };
}

writable_args!(&mut [T], &mut Vec<T>);

impl<T: Primitive, const N: usize> ArrayArg<T> for [T; N] {
    #[inline]
    fn parts(&mut self) -> (u32, u32) {
        slice_parts(self)
    }
}

impl<T: Primitive, const N: usize> ArrayArg<T> for &[T; N] {
    #[inline]
    fn parts(&mut self) -> (u32, u32) {
        slice_parts(&self[..])
    }
}

impl<T: Writable, const N: usize> ArrayArg<T> for &mut [T; N] {
    #[inline]
    fn parts(&mut self) -> (u32, u32) {
        (self.as_mut_ptr() as usize as u32, N as u32 | WRITABLE)
    }
}

/// A list of borrowed strings laid out for the host.
#[doc(hidden)]
pub struct StrArray(Option<Vec<u64>>);

impl StrArray {
    pub fn ptr(&self) -> u32 {
        self.0
            .as_ref()
            .map_or(0, |items| items.as_ptr() as usize as u32)
    }

    pub fn len(&self) -> u32 {
        self.0.as_ref().map_or(NULL, |items| items.len() as u32)
    }
}

#[doc(hidden)]
pub fn str_array(values: &[&str]) -> StrArray {
    StrArray(Some(
        values
            .iter()
            .map(|value| pack(value.as_ptr(), value.len() as u32))
            .collect(),
    ))
}

#[doc(hidden)]
pub fn optional_strs(values: Option<&[&str]>) -> StrArray {
    values.map_or(StrArray(None), str_array)
}

impl Slot for String {
    const CODE: &'static str = "$";
    unsafe fn load(slots: *const u64) -> Self {
        string(unsafe { *slots } as i64)
    }
    unsafe fn lend(&self, slots: *mut u64) {
        unsafe { *slots = pack(self.as_ptr(), self.len() as u32) }
    }
    unsafe fn store(self, slots: *mut u64) {
        // The host frees it after reading.
        let text = ManuallyDrop::new(self.into_boxed_str());
        unsafe { *slots = pack(text.as_ptr(), text.len() as u32) }
    }
}

impl OptionSlot for String {
    const WIDTH: usize = 1;
    const CODE: &'static str = "$";
    const TYPE: &'static str = "string";
    unsafe fn load_option(slots: *const u64) -> Option<Self> {
        unsafe { (*slots as u32 != NULL).then(|| <String as Slot>::load(slots)) }
    }
    unsafe fn lend_value(&self, slots: *mut u64) {
        unsafe { Slot::lend(self, slots) }
    }
    unsafe fn store_value(self, slots: *mut u64) {
        unsafe { Slot::store(self, slots) }
    }
    unsafe fn store_none(slots: *mut u64) {
        unsafe { *slots = u64::from(NULL) }
    }
}

macro_rules! array_option {
    ($cs:expr) => {
        const TYPE: &'static str = $cs;
        const WIDTH: usize = 1;
        const CODE: &'static str = <Self as Slot>::CODE;
        unsafe fn load_option(slots: *const u64) -> Option<Self> {
            unsafe { (*slots as u32 != NULL).then(|| <Self as Slot>::load(slots)) }
        }
        unsafe fn lend_value(&self, slots: *mut u64) {
            unsafe { Slot::lend(self, slots) }
        }
        unsafe fn store_value(self, slots: *mut u64) {
            unsafe { Slot::store(self, slots) }
        }
        unsafe fn store_none(slots: *mut u64) {
            unsafe { *slots = u64::from(NULL) }
        }
    };
}

fn take_vec<T>(packed: u64) -> Vec<T> {
    let (pointer, length) = unpack::<T>(packed);
    if length == NULL || length == 0 {
        return Vec::new();
    }
    // SAFETY: the host allocates exactly `length` elements through `vsf_alloc`.
    unsafe { Vec::from_raw_parts(pointer, length as usize, length as usize) }
}

fn give_vec<T>(values: Vec<T>) -> u64 {
    let values = ManuallyDrop::new(values.into_boxed_slice());
    pack(values.as_ptr().cast(), values.len() as u32)
}

impl<T: Primitive> Slot for Vec<T> {
    const CODE: &'static str = T::ARRAY;
    unsafe fn load(slots: *const u64) -> Self {
        take_vec(unsafe { *slots })
    }
    unsafe fn lend(&self, slots: *mut u64) {
        unsafe { *slots = pack(self.as_ptr().cast(), self.len() as u32) }
    }
    unsafe fn store(self, slots: *mut u64) {
        unsafe { *slots = give_vec(self) }
    }
}

impl<T: Primitive> OptionSlot for Vec<T> {
    array_option!(T::ARRAY_TYPE);
}

impl Slot for Vec<String> {
    const CODE: &'static str = "a$";
    unsafe fn load(slots: *const u64) -> Self {
        take_vec::<u64>(unsafe { *slots })
            .into_iter()
            .map(|packed| string(packed as i64))
            .collect()
    }
    unsafe fn lend(&self, slots: *mut u64) {
        // Lent strings cannot be borrowed through a temporary list, so copies are handed over.
        unsafe { Slot::store(self.clone(), slots) }
    }
    unsafe fn store(self, slots: *mut u64) {
        let packed: Vec<u64> = self
            .into_iter()
            .map(|text| {
                let mut slot = 0;
                unsafe { Slot::store(text, &mut slot) };
                slot
            })
            .collect();
        unsafe { *slots = give_vec(packed) }
    }
}

impl OptionSlot for Vec<String> {
    array_option!("string[]");
}

impl<T: ObjectType> Slot for T {
    const CODE: &'static str = "o";
    unsafe fn load(slots: *const u64) -> Self {
        unsafe { T::load_option(slots) }.expect("the game passed null where an object was expected")
    }
    unsafe fn lend(&self, slots: *mut u64) {
        unsafe { self.lend_value(slots) }
    }
    unsafe fn store(self, slots: *mut u64) {
        unsafe { self.store_value(slots) }
    }
}

impl<T: ObjectType> OptionSlot for T {
    const WIDTH: usize = 1;
    const CODE: &'static str = "o";
    const TYPE: &'static str = T::CS_NAME;
    unsafe fn load_option(slots: *const u64) -> Option<Self> {
        Object::from_raw(unsafe { *slots } as u32).map(T::from_object)
    }
    unsafe fn lend_value(&self, slots: *mut u64) {
        unsafe { *slots = u64::from(self.as_object().handle()) }
    }
    unsafe fn store_value(self, slots: *mut u64) {
        unsafe { *slots = u64::from(self.into_object().release()) }
    }
    unsafe fn store_none(slots: *mut u64) {
        unsafe { *slots = 0 }
    }
}

macro_rules! vectors {
    ($($type:ident, $code:literal, $($field:ident as $scalar:ty),+;)+) => {
        $(
            impl OptionSlot for $type {
                const WIDTH: usize = 5;
                const CODE: &'static str = concat!("V{global::Vintagestory.API.MathTools.", $code, "}");
                const TYPE: &'static str = concat!("global::Vintagestory.API.MathTools.", $code);
                unsafe fn load_option(slots: *const u64) -> Option<Self> {
                    unsafe {
                        if *slots == 0 {
                            return None;
                        }
                        let mut next = slots;
                        $(
                            next = next.add(1);
                            let $field = <$scalar as Slot>::load(next);
                        )+
                        Some($type { $($field),+ })
                    }
                }
                unsafe fn lend_value(&self, slots: *mut u64) {
                    unsafe {
                        *slots = 1;
                        let mut next = slots;
                        $(
                            next = next.add(1);
                            Slot::lend(&self.$field, next);
                        )+
                    }
                }
                unsafe fn store_value(self, slots: *mut u64) {
                    unsafe { self.lend_value(slots) }
                }
                unsafe fn store_none(slots: *mut u64) {
                    unsafe { *slots = 0 }
                }
            }
            impl Slot for $type {
                const WIDTH: usize = 5;
                const CODE: &'static str = <$type as OptionSlot>::CODE;
                unsafe fn load(slots: *const u64) -> Self {
                    unsafe { $type::load_option(slots) }
                        .expect("the game passed null where a vector was expected")
                }
                unsafe fn lend(&self, slots: *mut u64) {
                    unsafe { self.lend_value(slots) }
                }
                unsafe fn store(self, slots: *mut u64) {
                    unsafe { self.lend_value(slots) }
                }
            }
        )+
    };
}

vectors! {
    Vec3d, "Vec3d", x as f64, y as f64, z as f64;
    Vec3f, "Vec3f", x as f32, y as f32, z as f32;
    Vec3i, "Vec3i", x as i32, y as i32, z as i32;
    BlockPos, "BlockPos", x as i32, y as i32, z as i32, dimension as i32;
}

// Memory the host allocates in order to hand strings and arrays over.
#[unsafe(no_mangle)]
extern "C" fn vsf_alloc(size: u32, align: u32) -> *mut u8 {
    if size == 0 {
        return align as usize as *mut u8;
    }
    // SAFETY: the size is not zero and the host passes a power of two.
    unsafe {
        alloc(Layout::from_size_align_unchecked(
            size as usize,
            align as usize,
        ))
    }
}

#[unsafe(no_mangle)]
extern "C" fn vsf_free(pointer: *mut u8, size: u32, align: u32) {
    if size != 0 {
        // SAFETY: the host returns exactly what a `store` leaked.
        unsafe {
            dealloc(
                pointer,
                Layout::from_size_align_unchecked(size as usize, align as usize),
            )
        }
    }
}

const SCRATCH: usize = 16 * 1024;
static mut SLOTS: [u64; SCRATCH] = [0; SCRATCH];

/// Where the host writes the arguments of calls into Rust; it manages the space as a stack.
#[unsafe(no_mangle)]
extern "C" fn vsf_slots() -> *mut u64 {
    (&raw mut SLOTS).cast()
}
