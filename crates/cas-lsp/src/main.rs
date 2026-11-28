//! `cas-lsp`: the language server over stdin and stdout.

use std::process::ExitCode;

fn main() -> ExitCode {
    cas_lsp::run_stdio()
}
