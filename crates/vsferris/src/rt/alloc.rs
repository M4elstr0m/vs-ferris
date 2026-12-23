// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! Most of what a mod allocates is small and short lived: text from the game, a `format!`, a list.
//! Those come from free lists by size, which cost a few instructions where the standard allocator,
//! translated to C#, costs tens of nanoseconds.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::UnsafeCell;
use std::ptr::{copy_nonoverlapping, null_mut};

// Blocks are multiples of this, so every one is aligned to it.
const STEP: usize = 16;
const CLASSES: usize = 64;
const CHUNK: usize = 16 * 1024;

struct Pool {
    free: [*mut u8; CLASSES],
    unused: *mut u8,
    left: usize,
}

struct Small(UnsafeCell<Pool>);

// SAFETY: a module built without atomics has a single thread, and so does each background job's,
// which is an instance of its own with memory of its own.
unsafe impl Sync for Small {}

#[global_allocator]
static SMALL: Small = Small(UnsafeCell::new(Pool {
    free: [null_mut(); CLASSES],
    unused: null_mut(),
    left: 0,
}));

fn class(size: usize, align: usize) -> Option<usize> {
    (size <= STEP * CLASSES && align <= STEP).then(|| size.max(1).div_ceil(STEP) - 1)
}

// SAFETY: a block belongs to the class its layout gives, on the way out and on the way back, and
// is as large and as aligned as anything of that class can ask.
unsafe impl GlobalAlloc for Small {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let Some(class) = class(layout.size(), layout.align()) else {
            return unsafe { System.alloc(layout) };
        };
        // SAFETY: one thread, and nothing here calls back into the allocator's pool.
        let pool = unsafe { &mut *self.0.get() };
        let head = pool.free[class];
        if !head.is_null() {
            // SAFETY: a freed block holds the one freed before it.
            pool.free[class] = unsafe { head.cast::<*mut u8>().read() };
            return head;
        }
        let size = (class + 1) * STEP;
        if pool.left < size {
            // SAFETY: the layout has a size and a power of two alignment.
            let chunk = unsafe { System.alloc(Layout::from_size_align_unchecked(CHUNK, STEP)) };
            if chunk.is_null() {
                return chunk;
            }
            pool.unused = chunk;
            pool.left = CHUNK;
        }
        let block = pool.unused;
        // SAFETY: the chunk has at least `size` bytes left.
        pool.unused = unsafe { block.add(size) };
        pool.left -= size;
        block
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        let Some(class) = class(layout.size(), layout.align()) else {
            return unsafe { System.dealloc(pointer, layout) };
        };
        // SAFETY: as in `alloc`; the block is at least a pointer wide and aligned for one.
        unsafe {
            let pool = &mut *self.0.get();
            pointer.cast::<*mut u8>().write(pool.free[class]);
            pool.free[class] = pointer;
        }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let old = class(layout.size(), layout.align());
        let new = class(new_size, layout.align());
        if old.is_some() && old == new {
            return pointer;
        }
        // SAFETY: the caller's promises are the ones each of these asks for.
        unsafe {
            if old.is_none() && new.is_none() {
                return System.realloc(pointer, layout, new_size);
            }
            let moved = self.alloc(Layout::from_size_align_unchecked(new_size, layout.align()));
            if !moved.is_null() {
                copy_nonoverlapping(pointer, moved, layout.size().min(new_size));
                self.dealloc(pointer, layout);
            }
            moved
        }
    }
}
