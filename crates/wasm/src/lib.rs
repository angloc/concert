#![cfg(target_arch = "wasm32")]
//! A worker writes authored input into the transfer buffer, then reads the
//! resolved phrase (or a diagnostic) from the same buffer until the next call.
use concert_engine::{SingerDesign, production::Session};
use std::cell::RefCell;
thread_local! {
    static SESSION: RefCell<Session> = RefCell::default();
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
pub extern "C" fn inspect_preview() -> bool {
    process(|request: &concert_engine::preview::Preview| {
        serde_json::to_vec(&concert_engine::preview::inspect(request.clone())?)
            .map_err(|e| e.to_string())
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn resolve_phrase() -> bool {
    process(|source| {
        serde_json::to_vec(&concert_engine::resolve(source)?).map_err(|e| e.to_string())
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn plan_phrase() -> bool {
    process(|source| {
        serde_json::to_vec(&concert_engine::timing::plan(source)?).map_err(|e| e.to_string())
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn fit_singer() -> bool {
    process(SingerDesign::fit)
}

fn process<T: serde::de::DeserializeOwned>(
    run: impl FnOnce(&T) -> Result<Vec<u8>, String>,
) -> bool {
    TRANSFER.with_borrow_mut(|buffer| {
        let resolved = serde_json::from_slice(buffer)
            .map_err(|e| e.to_string())
            .and_then(|source| run(&source));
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

thread_local! {static AUDIO:RefCell<Vec<f64>>=const {RefCell::new(Vec::new())};}
#[unsafe(no_mangle)]
pub extern "C" fn render_preview() -> usize {
    TRANSFER.with_borrow_mut(|buffer| {
        let result = serde_json::from_slice(buffer)
            .map_err(|e| e.to_string())
            .and_then(concert_engine::preview::render);
        match result {
            Ok(samples) => {
                let len = samples.len();
                AUDIO.replace(samples);
                len
            }
            Err(e) => {
                *buffer = e.into_bytes();
                0
            }
        }
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn audio_ptr() -> *const f64 {
    AUDIO.with_borrow(|samples| samples.as_ptr())
}

thread_local! {static RIGHT:RefCell<Vec<f64>>=const {RefCell::new(Vec::new())};}
#[unsafe(no_mangle)]
pub extern "C" fn right_ptr() -> *const f64 {
    RIGHT.with_borrow(|samples| samples.as_ptr())
}
#[unsafe(no_mangle)]
pub extern "C" fn render_mix() -> usize {
    TRANSFER.with_borrow_mut(|buffer| {
        let result = serde_json::from_slice(buffer)
            .map_err(|e| e.to_string())
            .and_then(|request| SESSION.with_borrow_mut(|session| session.plan(request)))
            .and_then(|plan| {
                let channels = plan.render()?;
                *buffer = serde_json::to_vec(&plan.events).map_err(|e| e.to_string())?;
                Ok(channels)
            });
        match result {
            Ok([left, right]) => {
                let n = left.len();
                AUDIO.replace(left);
                RIGHT.replace(right);
                n
            }
            Err(e) => {
                *buffer = e.into_bytes();
                0
            }
        }
    })
}

/// Read the worker's original ABC, MusicXML or MXL bytes without a network or filesystem.
#[unsafe(no_mangle)]
pub extern "C" fn score_catalogue() -> bool {
    TRANSFER.with_borrow_mut(|buffer| {
        let result = concert_engine::score::catalogue("input", buffer);
        let ok = result.is_ok();
        *buffer = result.unwrap_or_else(String::into_bytes);
        ok
    })
}
