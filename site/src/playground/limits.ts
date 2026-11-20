/**
 * Host limits around the Rust reader. The size limits restate the constants in
 * `rust/iris-wasm/src/lib.rs` and the memory cap restates the link flag in
 * `scripts/build-wasm.mjs`; `npm run check:wasm` checks both against the build.
 * They do not alter the work budgets of the Language Specification.
 */
/** Bytes of UTF-8 in each of the reader spec and the input. */
export const SOURCE_BYTES = 1 << 20;
/** Bytes of UTF-8 in each origin label. */
export const ORIGIN_BYTES = 256;
/** Bytes of UTF-8 in all parameter names and values together. */
export const PARAMETER_BYTES = 64 << 10;
/** Bytes of each complete output: JSON, dzn or summary. */
export const OUTPUT_BYTES = 1 << 20;
/** Bytes of WebAssembly memory. */
export const MEMORY_BYTES = 256 << 20;
/** Milliseconds a check, read or format may take before the worker is stopped. */
export const OPERATION_MS = 5000;
/** Milliseconds the worker may take to load the reader. */
export const STARTUP_MS = 15000;
