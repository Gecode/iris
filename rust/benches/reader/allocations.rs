//! The phases of `main.rs` with an allocator that counts. A program that
//! links the counting allocator pays for it, so the timings have their own.
mod api;
mod phases;

use serde_json::{Value, json};

fn count(operation: &mut dyn FnMut()) -> Value {
    let info = allocation_counter::measure(operation);
    json!({
        "count": info.count_total,
        "bytes": info.bytes_total,
        "peak_bytes": info.bytes_max,
        "retained_bytes": info.bytes_current,
    })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    phases::main(Some(count))
}
