//! A worker writes authored input into the transfer buffer, then reads the
//! resolved phrase (or a diagnostic) from the same buffer until the next call.
use std::cell::RefCell;
thread_local! {
    static TRANSFER: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

#[unsafe(no_mangle)]
pub extern "C" fn reserve(bytes: usize) -> *mut u8 {
    TRANSFER.with_borrow_mut(|buffer| {
        buffer.resize(bytes, 0);
        buffer.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn resolve_phrase() -> bool {
    TRANSFER.with_borrow_mut(|buffer| {
        let resolved = serde_json::from_slice(buffer)
            .map_err(|e| e.to_string())
            .and_then(|source| {
                serde_json::to_vec(&crate::resolve(&source)?).map_err(|e| e.to_string())
            });
        let ok = resolved.is_ok();
        *buffer = resolved.unwrap_or_else(String::into_bytes);
        ok
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn phrase_ptr() -> *const u8 {
    TRANSFER.with_borrow(|buffer| buffer.as_ptr())
}
#[unsafe(no_mangle)]
pub extern "C" fn phrase_len() -> usize {
    TRANSFER.with_borrow(Vec::len)
}
