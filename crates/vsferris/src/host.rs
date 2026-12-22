use vsferris_abi::{Op, Reader, Writer};

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "vsferris")]
unsafe extern "C" {
    fn call(op: i32, pointer: *const u8, length: usize) -> usize;
    fn take(pointer: *mut u8);
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn request(op: Op, arguments: Writer) -> Vec<u8> {
    let bytes = arguments.into_bytes();
    // SAFETY: the host only reads `bytes` during the call.
    let length = unsafe { call(op as i32, bytes.as_ptr(), bytes.len()) };
    let mut reply = vec![0; length];
    if length > 0 {
        // SAFETY: `reply` holds exactly the number of bytes the host announced.
        unsafe { take(reply.as_mut_ptr()) };
    }
    reply
}

/// Outside the game there is no host: every request gets an empty reply, which the API turns
/// into "nothing found". This lets mod logic run under `cargo test`.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn request(_op: Op, _arguments: Writer) -> Vec<u8> {
    Vec::new()
}

pub(crate) fn send(op: Op, arguments: Writer) {
    request(op, arguments);
}

pub(crate) fn flag(op: Op, arguments: Writer) -> bool {
    Reader::new(&request(op, arguments)).read_bool()
}

/// Reads a reply shaped as a presence byte followed by the value.
pub(crate) fn optional<T>(
    op: Op,
    arguments: Writer,
    read: impl FnOnce(&mut Reader<'_>) -> T,
) -> Option<T> {
    let reply = request(op, arguments);
    let mut reader = Reader::new(&reply);
    reader.read_bool().then(|| read(&mut reader))
}

/// Reads a reply shaped as a count followed by that many values.
pub(crate) fn list<T>(
    op: Op,
    arguments: Writer,
    mut read: impl FnMut(&mut Reader<'_>) -> T,
) -> Vec<T> {
    let reply = request(op, arguments);
    let mut reader = Reader::new(&reply);
    (0..reader.read_u32()).map(|_| read(&mut reader)).collect()
}
