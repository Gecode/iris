//! Links the WebAssembly module with a stack of `STACK_BYTES`, in place of
//! the target's 1 MiB, so that a reader spec at the nesting maximum parses,
//! reads and exports with room to spare.

/// The stack of the WebAssembly module.
const STACK_BYTES: u32 = 8 << 20;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("wasm32") {
        println!("cargo:rustc-link-arg-cdylib=-zstack-size={STACK_BYTES}");
    }
}
