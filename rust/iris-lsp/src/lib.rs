//! Language server for Iris reader specs, shared by stdio and in-process clients.
//!
//! This is an implementation crate of the Iris tools, published for them.
//! It is outside the API contract of `gecode-iris`, which callers use:
//! its items can change in any release.
mod assist;
mod builtins;
mod diagnostic;
mod document;
mod formatting;
mod libraries;
mod model;
mod navigation;
mod sample;
mod sample_worker;
mod semantic_tokens;
mod server;
mod structure;

use lsp_server::Connection;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

/// Serve one LSP connection until an orderly shutdown and exit.
pub fn run(connection: Connection) -> Result<()> {
    server::run(connection)
}

/// Serve framed LSP messages on stdin/stdout. Callers report errors on stderr.
pub fn run_stdio() -> Result<()> {
    let (connection, threads) = Connection::stdio();
    // On failure, stdin may still be blocked. Let the CLI terminate instead of
    // joining that reader; an orderly exit notification stops it normally.
    run(connection)?;
    threads.join()?;
    Ok(())
}

#[cfg(test)]
extern crate self as gecode_iris_lsp;

#[cfg(test)]
#[allow(dead_code)]
#[path = "../tests/support/mod.rs"]
mod test_support;
