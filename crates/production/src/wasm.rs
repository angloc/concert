use crate::{Request, Stereo};
use std::cell::RefCell;

#[derive(Default)]
struct Worker {
    transfer: Vec<u8>,
    requests: Vec<Request>,
    output: Stereo,
}

thread_local! {
    static WORKER: RefCell<Worker> = RefCell::new(Worker::default());
}

// The worker writes into this buffer before calling prepare().
#[unsafe(no_mangle)]
pub extern "C" fn reserve(bytes: usize) -> *mut u8 {
    WORKER.with_borrow_mut(|worker| {
        worker.transfer.resize(bytes, 0);
        worker.transfer.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn prepare() -> bool {
    WORKER.with_borrow_mut(|worker| {
        let transfer = std::mem::take(&mut worker.transfer);
        match Request::decode(&transfer) {
            Ok(request) => {
                worker.requests.push(request);
                true
            }
            Err(_) => false,
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn render(index: usize) -> usize {
    WORKER.with_borrow_mut(|worker| {
        worker.output = [Vec::new(), Vec::new()];
        let Some(request) = worker.requests.get(index) else {
            return 0;
        };
        let Ok(output) = request.try_render() else {
            return 0;
        };
        worker.output = output;
        worker.output[0].len()
    })
}

// The returned channel is readable until the next call to render().
#[unsafe(no_mangle)]
pub extern "C" fn channel_ptr(side: usize) -> *const f64 {
    WORKER.with_borrow(|worker| worker.output[side].as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn channel_count() -> usize {
    2
}

#[unsafe(no_mangle)]
pub extern "C" fn sample_rate() -> usize {
    crate::RATE
}

#[unsafe(no_mangle)]
pub extern "C" fn first_sample() -> u32 {
    0
}
