//! Randomness for the `getrandom` crate, and so for `rand`, which have none of their own in
//! WebAssembly. The build tool selects this backend.

use std::num::NonZeroU32;

use crate::rt::rt_import;

// The layout of `getrandom::Error`, which this never returns.
#[repr(transparent)]
pub struct Unused(NonZeroU32);

/// The function `getrandom` 0.3 and 0.4 look for with `getrandom_backend = "custom"`.
#[unsafe(no_mangle)]
unsafe extern "Rust" fn __getrandom_v03_custom(
    destination: *mut u8,
    length: usize,
) -> Result<(), Unused> {
    let host = rt_import!("random", fn(destination: u32, length: u32));
    // SAFETY: the caller passes `length` writable bytes, which the host fills.
    unsafe { host(destination as usize as u32, length as u32) };
    Ok(())
}
