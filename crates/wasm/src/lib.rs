//! The engine as a WebAssembly module with three functions, so that no generated glue is needed.

use rrtisan_engine::api::call_bytes;
use std::cell::RefCell;

#[link(wasm_import_module = "host")]
unsafe extern "C" {
    /// Milliseconds of the browser's clock.
    safe fn now() -> f64;
    /// Tells how far a run is; 0 ends it.
    safe fn progress(samples: f64, best: f64) -> i32;
}

thread_local! {
    static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static OUTPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Room for a request of `n` bytes.
#[unsafe(no_mangle)]
pub extern "C" fn room(n: usize) -> *mut u8 {
    INPUT.with_borrow_mut(|v| {
        v.clear();
        v.resize(n, 0);
        v.as_mut_ptr()
    })
}

/// Answers the request; returns the length of the answer.
#[unsafe(no_mangle)]
pub extern "C" fn call() -> usize {
    let input = INPUT.take();
    let out = call_bytes(&input, &|| now(), &|samples, best| progress(samples as f64, best) != 0);
    let n = out.len();
    OUTPUT.set(out);
    n
}

/// Where the answer is, until the next call.
#[unsafe(no_mangle)]
pub extern "C" fn answer() -> *const u8 {
    OUTPUT.with_borrow(|v| v.as_ptr())
}
