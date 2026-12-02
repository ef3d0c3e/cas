//! The language server of the surface language (CAS-DOC-61): a thin
//! translator from cas-lang's parse, lowering and line index to LSP 3.17.
//!
//! [`Server`] is the core, with no I/O: one incoming message in, the
//! messages it causes out. [`run_stdio`] runs it over stdin and stdout, and
//! is all the `cas-lsp` binary calls. Documents run on request (`cas/run`,
//! CAS-DOC-61 §16-§18), each in its own session on a worker thread.

mod code_action;
mod completion;
mod convert;
mod definitions;
mod diagnostics;
mod documents;
mod graphics;
mod hover;
mod inlay_hints;
mod navigation;
mod outline;
mod run;
mod semantic_tokens;
mod server;
mod signature_help;
mod worker;

use std::process::ExitCode;

use crossbeam_channel::select;
use lsp_server::{Connection, Message};

pub use server::Server;
pub use worker::{Report, Runs};

/// Serves one client over stdin and stdout until `exit`, and returns the
/// exit code: 0 after `shutdown`, 1 without it or when stdin closes first.
#[must_use = "the process exits with this code"]
pub fn run_stdio() -> ExitCode {
    let (connection, threads) = Connection::stdio();
    let mut server = Server::new();
    let reports = server.reports();
    let mut code = 1;
    loop {
        // A client message to `handle`, a worker's report to `finished`;
        // only this thread writes to the client (§16).
        let out: Vec<Message> = select! {
            recv(connection.receiver) -> message => match message {
                Ok(message) => server.handle(message),
                Err(_) => break,
            },
            recv(reports) -> report => match report {
                Ok(report) => server.finished(report),
                Err(_) => break,
            },
        };
        for out in out {
            if connection.sender.send(out).is_err() {
                break;
            }
        }
        if let Some(c) = server.exit_code() {
            code = c;
            break;
        }
    }
    // The job senders go with the server; workers are never joined.
    drop(server);
    drop(connection);
    // The code is settled: a transport error (a malformed frame, a closed
    // pipe) has already ended the loop, as a closed stdin does.
    let _ = threads.join();
    ExitCode::from(u8::try_from(code).unwrap_or(1))
}
