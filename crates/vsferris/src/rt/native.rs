// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! Memory outside the mod: what C# reaches through `IntPtr` and pointers.

use std::marker::PhantomData;

use super::{OptionSlot, Primitive, Slot, rt_import};

/// A native address: C#'s `IntPtr` and pointer types, such as the pixels of a bitmap.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NativePtr(pub u64);

impl NativePtr {
    pub const NULL: Self = Self(0);

    pub fn is_null(self) -> bool {
        self.0 == 0
    }

    /// The address `bytes` further on.
    pub fn offset(self, bytes: i64) -> Self {
        Self(self.0.wrapping_add_signed(bytes))
    }

    /// Copies from the address into `into`.
    ///
    /// # Safety
    /// The address must be that of at least `into.len()` values, as for a pointer in C#. Anything
    /// else crashes the game.
    pub unsafe fn read<T: Primitive>(self, into: &mut [T]) {
        let host = rt_import!("native_read", fn(from: i64, to: u32, bytes: u32));
        let bytes = size_of_val(into) as u32;
        unsafe { host(self.0 as i64, into.as_mut_ptr() as usize as u32, bytes) }
    }

    /// Copies `from` to the address.
    ///
    /// # Safety
    /// As [`NativePtr::read`].
    pub unsafe fn write<T: Primitive>(self, from: &[T]) {
        let host = rt_import!("native_write", fn(to: i64, from: u32, bytes: u32));
        let bytes = size_of_val(from) as u32;
        unsafe { host(self.0 as i64, from.as_ptr() as usize as u32, bytes) }
    }
}

/// Native memory of the mod's own, for calls that take a pointer. Freed when dropped.
///
/// ```ignore
/// let mut pixels = NativeBuffer::from_slice(&[0_u32; 64]);
/// bitmap.fill(pixels.ptr());
/// let filled = pixels.to_vec();
/// ```
pub struct NativeBuffer<T: Primitive> {
    ptr: NativePtr,
    length: usize,
    values: PhantomData<T>,
}

impl<T: Primitive + Default> NativeBuffer<T> {
    /// Room for `length` values, all zero.
    pub fn new(length: usize) -> Self {
        let host = rt_import!("native_alloc", fn(bytes: u32) -> i64);
        let bytes = length
            .checked_mul(size_of::<T>())
            .and_then(|bytes| u32::try_from(bytes).ok())
            .expect("a buffer under 4 GiB");
        Self {
            ptr: NativePtr(unsafe { host(bytes) } as u64),
            length,
            values: PhantomData,
        }
    }

    pub fn from_slice(values: &[T]) -> Self {
        let mut buffer = Self::new(values.len());
        buffer.copy_from_slice(values);
        buffer
    }

    pub fn ptr(&self) -> NativePtr {
        self.ptr
    }

    pub fn len(&self) -> usize {
        self.length
    }

    pub fn is_empty(&self) -> bool {
        self.length == 0
    }

    pub fn copy_from_slice(&mut self, values: &[T]) {
        assert_eq!(values.len(), self.length, "the buffer's length");
        // SAFETY: the buffer holds `length` values.
        unsafe { self.ptr.write(values) }
    }

    pub fn to_vec(&self) -> Vec<T> {
        let mut values = vec![T::default(); self.length];
        // SAFETY: the buffer holds `length` values.
        unsafe { self.ptr.read(&mut values) };
        values
    }
}

impl<T: Primitive> Drop for NativeBuffer<T> {
    fn drop(&mut self) {
        let host = rt_import!("native_free", fn(ptr: i64));
        unsafe { host(self.ptr.0 as i64) }
    }
}

const CODE: &str = "p{global::System.IntPtr}";

impl Slot for NativePtr {
    const CODE: &'static str = CODE;
    unsafe fn load(slots: *const u64) -> Self {
        Self(unsafe { *slots })
    }
    unsafe fn lend(&self, slots: *mut u64) {
        unsafe { *slots = self.0 }
    }
    unsafe fn store(self, slots: *mut u64) {
        unsafe { *slots = self.0 }
    }
}

impl OptionSlot for NativePtr {
    const WIDTH: usize = 2;
    const CODE: &'static str = CODE;
    const TYPE: &'static str = "global::System.IntPtr";
    unsafe fn load_option(slots: *const u64) -> Option<Self> {
        unsafe { (*slots != 0).then(|| Self(*slots.add(1))) }
    }
    unsafe fn lend_value(&self, slots: *mut u64) {
        unsafe {
            *slots = 1;
            *slots.add(1) = self.0;
        }
    }
    unsafe fn store_value(self, slots: *mut u64) {
        unsafe { self.lend_value(slots) }
    }
    unsafe fn store_none(slots: *mut u64) {
        unsafe { *slots = 0 }
    }
}
