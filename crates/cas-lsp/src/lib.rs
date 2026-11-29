//! The language server of the surface language (CAS-DOC-61): a thin
//! translator from cas-lang's parse, lowering and line index to LSP 3.17.
//!
//! [`Server`] is the core, with no I/O: one incoming message in, the
//! messages it causes out. [`run_stdio`] runs it over stdin and stdout, and
//! is all the `cas-lsp` binary calls. Nothing is evaluated.

mod code_action;
mod completion;
mod convert;
mod diagnostics;
mod documents;
mod hover;
mod navigation;
mod outline;
mod semantic_tokens;
mod server;
mod signature_help;

use std::process::ExitCode;

use lsp_server::Connection;

pub use server::Server;

/// Serves one client over stdin and stdout until `exit`, and returns the
/// exit code: 0 after `shutdown`, 1 without it or when stdin closes first.
#[must_use = "the process exits with this code"]
pub fn run_stdio() -> ExitCode {
    let (connection, threads) = Connection::stdio();
    let mut server = Server::new();
    let mut code = 1;
    for message in &connection.receiver {
        for out in server.handle(message) {
            if connection.sender.send(out).is_err() {
                break;
            }
        }
        if let Some(c) = server.exit_code() {
            code = c;
            break;
        }
    }
    drop(connection);
    // The code is settled: a transport error (a malformed frame, a closed
    // pipe) has already ended the loop, as a closed stdin does.
    let _ = threads.join();
    ExitCode::from(u8::try_from(code).unwrap_or(1))
}
