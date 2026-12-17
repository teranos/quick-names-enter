#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::indexing_slicing,
        clippy::string_slice
    )
)]
//! 「[Opus 5.5] The Names pane of the vault.」
//!
//! "i want it in-place of search"
//! "downgrade the role of js to be a small shim in order to comply with their API, but nothing more"
//!
//! 「[Opus 5.5] One export, `names_step`, over the memory protocol quotes-wasm speaks: a」
//! 「[Opus 5.5] string crosses as (ptr, len) in linear memory, the host allocates with」
//! 「[Opus 5.5] `wasm_alloc`, reads the answer packed as `(ptr << 32) | len` and frees it」
//! 「[Opus 5.5] with `wasm_free`.」

pub mod pane;

/// 「[Opus 5.5] Allocate `size` bytes in linear memory. The host frees with `wasm_free`.」
#[no_mangle]
pub extern "C" fn wasm_alloc(size: u32) -> u32 {
    let layout = match std::alloc::Layout::from_size_align(size as usize, 1) {
        Ok(l) => l,
        Err(_) => return 0,
    };
    if layout.size() == 0 {
        return 0;
    }
    // 「[Opus 5.5] SAFETY: the layout is non-zero and aligned to one, as checked above.」
    let ptr = unsafe { std::alloc::alloc(layout) };
    if ptr.is_null() {
        return 0;
    }
    ptr as u32
}

/// 「[Opus 5.5] Free a buffer `wasm_alloc` handed out or an export returned.」
#[no_mangle]
pub extern "C" fn wasm_free(ptr: u32, size: u32) {
    if ptr == 0 || size == 0 {
        return;
    }
    let layout = match std::alloc::Layout::from_size_align(size as usize, 1) {
        Ok(l) => l,
        Err(_) => return,
    };
    // 「[Opus 5.5] SAFETY: the host frees what this module allocated, with the size it」
    // 「[Opus 5.5] allocated it at, which is the contract of the protocol.」
    unsafe {
        std::alloc::dealloc(ptr as *mut u8, layout);
    }
}

fn write_result(s: &str) -> u64 {
    let bytes = s.as_bytes();
    let len = bytes.len() as u32;
    let ptr = wasm_alloc(len);
    if ptr == 0 {
        return 0;
    }
    // 「[Opus 5.5] SAFETY: ptr holds len bytes just allocated, and bytes is len long.」
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr as *mut u8, len as usize);
    }
    (u64::from(ptr) << 32) | u64::from(len)
}

/// 「[Opus 5.5] What happened in the pane, as JSON; the pane as it is now, as JSON.」
#[no_mangle]
pub extern "C" fn names_step(ptr: u32, len: u32) -> u64 {
    // 「[Opus 5.5] SAFETY: the host wrote (ptr, len) into this module's linear memory and」
    // 「[Opus 5.5] keeps it alive for the call.」
    let bytes = unsafe { std::slice::from_raw_parts(ptr as *const u8, len as usize) };
    write_result(&pane::step_bytes(bytes))
}
