//! cas-lsp as a child process (CAS-DOC-62 §2): finding the binary, the LSP
//! base-protocol framing, and the two commands the page calls.
//!
//! The web view only ever sees whole JSON strings: the reader thread parses
//! the `Content-Length` framing and sends each message body on the page's
//! Channel, then one synthetic `cas-app/serverExited` message when the server
//! ends.

use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};

/// The running server, if any, in `tauri::State`.
#[derive(Default)]
pub struct AppState {
    server: Mutex<Option<Server>>,
    next_id: AtomicU64,
}

/// One cas-lsp child. `id` tells a reader whether the child it reads is still
/// the current one, or was replaced by a restart.
struct Server {
    id: u64,
    child: Child,
    stdin: ChildStdin,
}

impl Server {
    /// Closes stdin, kills the child and reaps it, so no process is left behind.
    fn stop(self) {
        let Server {
            mut child, stdin, ..
        } = self;
        drop(stdin);
        let _ = child.kill();
        let _ = child.wait();
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The cas-lsp binary: `CAS_LSP_PATH` when set and not empty, otherwise
/// `cas-lsp` beside the app's own executable (where the sidecar is copied).
/// Takes its inputs as arguments so tests need no `std::env::set_var`.
pub fn server_path(env: Option<OsString>, exe: &Path) -> PathBuf {
    match env {
        Some(path) if !path.is_empty() => PathBuf::from(path),
        _ => exe.parent().unwrap_or(Path::new(".")).join("cas-lsp"),
    }
}

/// Reads one LSP base-protocol message. `Ok(None)` is a clean end of stream
/// before any header; every malformed input is `Err("bad message: …")`.
pub fn read_message(reader: &mut impl BufRead) -> Result<Option<String>, String> {
    let mut length = None;
    let mut first = true;
    loop {
        let mut line = Vec::new();
        let read = reader
            .read_until(b'\n', &mut line)
            .map_err(|error| format!("bad message: {error}"))?;
        if read == 0 {
            if first {
                return Ok(None);
            }
            return Err("bad message: end of stream in the header".to_string());
        }
        first = false;
        let Some(line) = line.strip_suffix(b"\r\n") else {
            return Err("bad message: a header line without \\r\\n".to_string());
        };
        if line.is_empty() {
            break;
        }
        let line = std::str::from_utf8(line)
            .map_err(|_| "bad message: a header line that is not UTF-8".to_string())?;
        let Some((name, value)) = line.split_once(':') else {
            return Err(format!("bad message: header line {line:?}"));
        };
        if name.trim().eq_ignore_ascii_case("Content-Length") {
            let n = value
                .trim()
                .parse::<usize>()
                .map_err(|_| format!("bad message: Content-Length {:?}", value.trim()))?;
            length = Some(n);
        }
    }
    let Some(length) = length else {
        return Err("bad message: no Content-Length".to_string());
    };
    let mut body = vec![0; length];
    Read::read_exact(reader, &mut body).map_err(|error| format!("bad message: {error}"))?;
    String::from_utf8(body)
        .map(Some)
        .map_err(|_| "bad message: the body is not UTF-8".to_string())
}

/// Writes one message with its `Content-Length` header and flushes.
fn write_message(writer: &mut impl Write, message: &str) -> std::io::Result<()> {
    write!(writer, "Content-Length: {}\r\n\r\n", message.len())?;
    writer.write_all(message.as_bytes())?;
    writer.flush()
}

/// A JSON string literal's contents for `text`.
fn json_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if u32::from(c) < 0x20 => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out
}

/// The synthetic message the reader sends when the server ends.
fn exit_message(code: Option<i32>, reason: &str) -> String {
    let code = code.map_or_else(|| "null".to_string(), |code| code.to_string());
    format!(
        r#"{{"jsonrpc":"2.0","method":"cas-app/serverExited","params":{{"code":{code},"reason":"{}"}}}}"#,
        json_escape(reason)
    )
}

/// The reader thread: every message to the channel in order, then, if this
/// child is still the current one, reap it and send the exit message.
fn read_loop(app: &AppHandle, id: u64, stdout: ChildStdout, channel: &Channel<String>) {
    let mut reader = BufReader::new(stdout);
    let failure = loop {
        match read_message(&mut reader) {
            Ok(Some(message)) => {
                let _ = channel.send(message);
            }
            Ok(None) => break None,
            Err(error) => break Some(error),
        }
    };
    let state = app.state::<AppState>();
    let server = lock(&state.server).take_if(|server| server.id == id);
    // A restart or the app's exit already reaped a replaced child.
    let Some(Server {
        mut child, stdin, ..
    }) = server
    else {
        return;
    };
    drop(stdin);
    if failure.is_some() {
        let _ = child.kill();
    }
    let status = child.wait().ok();
    let code = status.and_then(|status| status.code());
    let reason = match failure {
        Some(error) => error,
        None if status.is_some() && code.is_none() => "signal".to_string(),
        None => "eof".to_string(),
    };
    let _ = channel.send(exit_message(code, &reason));
}

/// Starts cas-lsp (killing and reaping one still running: the restart path)
/// and returns the path of the binary it started.
#[tauri::command]
pub fn server_start(
    app: AppHandle,
    state: State<'_, AppState>,
    on_message: Channel<String>,
) -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let path = server_path(std::env::var_os("CAS_LSP_PATH"), &exe);
    let mut guard = lock(&state.server);
    if let Some(old) = guard.take() {
        old.stop();
    }
    let mut child = Command::new(&path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|error| format!("{}: {error}", path.display()))?;
    let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
        let _ = child.kill();
        let _ = child.wait();
        return Err("cas-lsp started without piped stdio".to_string());
    };
    let id = state.next_id.fetch_add(1, Ordering::Relaxed);
    std::thread::spawn(move || read_loop(&app, id, stdout, &on_message));
    *guard = Some(Server { id, child, stdin });
    Ok(path.display().to_string())
}

/// Sends one whole JSON-RPC message to the server.
#[tauri::command]
pub fn server_send(state: State<'_, AppState>, message: String) -> Result<(), String> {
    let mut guard = lock(&state.server);
    let Some(server) = guard.as_mut() else {
        return Err("cas-lsp is not running".to_string());
    };
    write_message(&mut server.stdin, &message).map_err(|error| format!("cas-lsp: {error}"))
}

/// Stops the server on the app's exit.
pub fn stop(app: &AppHandle) {
    let state = app.state::<AppState>();
    let server = lock(&state.server).take();
    if let Some(server) = server {
        server.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn frame(body: &[u8]) -> Vec<u8> {
        let mut out = format!("Content-Length: {}\r\n\r\n", body.len()).into_bytes();
        out.extend_from_slice(body);
        out
    }

    #[test]
    fn one_message() {
        let mut reader = Cursor::new(frame(br#"{"id":1}"#));
        assert_eq!(
            read_message(&mut reader),
            Ok(Some(r#"{"id":1}"#.to_string()))
        );
        assert_eq!(read_message(&mut reader), Ok(None));
    }

    #[test]
    fn two_messages_in_one_read() {
        let mut bytes = frame(b"[1]");
        bytes.extend(frame("\"é\"".as_bytes()));
        let mut reader = Cursor::new(bytes);
        assert_eq!(read_message(&mut reader), Ok(Some("[1]".to_string())));
        assert_eq!(read_message(&mut reader), Ok(Some("\"é\"".to_string())));
        assert_eq!(read_message(&mut reader), Ok(None));
    }

    #[test]
    fn a_message_split_across_reads() {
        let bytes = frame(br#"{"jsonrpc":"2.0","method":"x"}"#);
        let (head, tail) = bytes.split_at(10);
        // Three-byte reads over two chunks: every header line and the body
        // arrive in pieces.
        let mut reader = BufReader::with_capacity(3, head.chain(tail));
        assert_eq!(
            read_message(&mut reader),
            Ok(Some(r#"{"jsonrpc":"2.0","method":"x"}"#.to_string()))
        );
        assert_eq!(read_message(&mut reader), Ok(None));
    }

    #[test]
    fn an_extra_header_is_ignored() {
        let bytes = b"Content-Type: application/vscode-jsonrpc; charset=utf-8\r\nContent-Length: 2\r\n\r\n{}";
        let mut reader = Cursor::new(bytes.to_vec());
        assert_eq!(read_message(&mut reader), Ok(Some("{}".to_string())));
    }

    #[test]
    fn a_missing_length_is_an_error() {
        let mut reader = Cursor::new(b"Content-Type: x\r\n\r\n{}".to_vec());
        assert_eq!(
            read_message(&mut reader),
            Err("bad message: no Content-Length".to_string())
        );
    }

    #[test]
    fn a_bad_header_line_is_an_error() {
        let mut reader = Cursor::new(b"Content-Length 2\r\n\r\n{}".to_vec());
        let error = read_message(&mut reader).unwrap_err();
        assert!(error.starts_with("bad message: "), "{error}");
    }

    #[test]
    fn a_body_that_is_not_utf8_is_an_error() {
        let mut reader = Cursor::new(frame(b"\xff\xfe"));
        assert_eq!(
            read_message(&mut reader),
            Err("bad message: the body is not UTF-8".to_string())
        );
    }

    #[test]
    fn write_then_read() {
        let mut bytes = Vec::new();
        write_message(&mut bytes, "{\"a\":\"ü\"}").unwrap();
        assert_eq!(bytes, frame("{\"a\":\"ü\"}".as_bytes()));
    }

    #[test]
    fn exit_message_escapes_the_reason() {
        assert_eq!(
            exit_message(Some(1), "bad message: header line \"x\""),
            r#"{"jsonrpc":"2.0","method":"cas-app/serverExited","params":{"code":1,"reason":"bad message: header line \"x\""}}"#
        );
        assert_eq!(
            exit_message(None, "signal"),
            r#"{"jsonrpc":"2.0","method":"cas-app/serverExited","params":{"code":null,"reason":"signal"}}"#
        );
    }

    #[test]
    fn server_path_from_the_environment() {
        let path = server_path(
            Some(OsString::from("/opt/cas-lsp")),
            Path::new("/app/cas-app"),
        );
        assert_eq!(path, PathBuf::from("/opt/cas-lsp"));
    }

    #[test]
    fn server_path_ignores_an_empty_environment() {
        let path = server_path(Some(OsString::new()), Path::new("/app/cas-app"));
        assert_eq!(path, PathBuf::from("/app/cas-lsp"));
    }

    #[test]
    fn server_path_beside_the_executable() {
        let path = server_path(None, Path::new("/app/cas-app"));
        assert_eq!(path, PathBuf::from("/app/cas-lsp"));
    }
}
