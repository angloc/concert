//! Worker-owned buffers for transporting one resolved phrase.

use std::cell::RefCell;

use crate::{Phrase, Request, SAMPLE_RATE, is_stem, render_stem};

#[derive(Default)]
struct Worker {
    packet: Vec<u8>,
    edits: Vec<u8>,
    request: Option<Request>,
    output: Option<Phrase>,
}

thread_local! {
    static WORKER: RefCell<Worker> = RefCell::new(Worker::default());
}

/// JavaScript fills this buffer before calling prepare.
#[unsafe(no_mangle)]
pub extern "C" fn reserve(bytes: usize) -> *mut u8 {
    WORKER.with_borrow_mut(|worker| {
        worker.packet.resize(bytes, 0);
        worker.packet.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn prepare() -> bool {
    WORKER.with_borrow_mut(|worker| {
        worker.request = None;
        if is_stem(&worker.packet) {
            return true;
        }
        worker.request = Request::decode(&std::mem::take(&mut worker.packet)).ok();
        if let Some(request) = &mut worker.request {
            request.prepare();
        }
        worker.request.is_some()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn render() -> usize {
    WORKER.with_borrow_mut(|worker| {
        worker.output = None;
        let output = if is_stem(&worker.packet) {
            render_stem(&worker.packet).ok()
        } else {
            worker.request.as_ref().map(Request::render)
        };
        let Some(output) = output else {
            return 0;
        };
        let frames = output.samples.len();
        worker.output = Some(output);
        frames
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn sample_rate() -> u32 {
    SAMPLE_RATE
}

#[unsafe(no_mangle)]
pub extern "C" fn first_sample() -> i32 {
    WORKER.with_borrow(|worker| worker.output.as_ref().map_or(0, |output| output.first))
}

/// The pointer stays valid until the next render.
#[unsafe(no_mangle)]
pub extern "C" fn samples_ptr() -> *const f64 {
    WORKER.with_borrow(|worker| {
        worker
            .output
            .as_ref()
            .map_or(std::ptr::null(), |output| output.samples.as_ptr())
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn reserve_edits(bytes: usize) -> *mut u8 {
    WORKER.with_borrow_mut(|worker| {
        worker.edits.resize(bytes, 0);
        worker.edits.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn render_edit(step: u32) -> usize {
    WORKER.with_borrow_mut(|worker| {
        worker.output = crate::edit::render(&worker.packet, &worker.edits, step).ok();
        worker
            .output
            .as_ref()
            .map_or(0, |output| output.samples.len())
    })
}
