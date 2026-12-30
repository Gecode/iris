//! Phase measurements of the reader without instrumentation; driven by
//! `scripts/reader-benchmark.py`.
mod api;
mod phases;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    phases::main(None)
}
