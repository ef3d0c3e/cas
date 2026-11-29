//! The built `cas-lsp` over stdio (CAS-DOC-61 §11, §21): initialize,
//! initialized, didOpen, codeAction, a run, a cancelled spin, shutdown while a
//! spin runs and exit, then exit status 0. Every wait is
//! bounded: a stuck server is killed and the test fails in about 20 s
//! instead of hanging the job (C0078).

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

const WAIT: Duration = Duration::from_secs(20);

/// Writes one framed message.
fn send(stdin: &mut ChildStdin, message: &Value) {
    let body = message.to_string();
    write!(stdin, "Content-Length: {}\r\n\r\n{body}", body.len()).unwrap();
    stdin.flush().unwrap();
}

/// Reads `Content-Length` frames from `stdout` into a channel until it ends.
fn reader(stdout: impl Read + Send + 'static) -> Receiver<Value> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut stdout = BufReader::new(stdout);
        loop {
            let mut length = None;
            loop {
                let mut line = String::new();
                if stdout.read_line(&mut line).unwrap_or(0) == 0 {
                    return;
                }
                let line = line.trim_end();
                if line.is_empty() {
                    break;
                }
                if let Some(n) = line.strip_prefix("Content-Length: ") {
                    length = n.parse::<usize>().ok();
                }
            }
            let Some(length) = length else { return };
            let mut body = vec![0; length];
            if stdout.read_exact(&mut body).is_err() {
                return;
            }
            let Ok(value) = serde_json::from_slice(&body) else {
                return;
            };
            if sender.send(value).is_err() {
                return;
            }
        }
    });
    receiver
}

/// The next message, or the child killed and a panic after [`WAIT`].
fn receive(messages: &Receiver<Value>, child: &mut Child, waiting_for: &str) -> Value {
    if let Ok(message) = messages.recv_timeout(WAIT) {
        message
    } else {
        let _ = child.kill();
        let _ = child.wait();
        panic!("no {waiting_for} from cas-lsp within {WAIT:?}");
    }
}

#[test]
#[allow(clippy::too_many_lines)] // One session, from initialize to exit.
fn a_session_over_stdio() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_cas-lsp"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let messages = reader(child.stdout.take().unwrap());
    let uri = "file:///stdio.cas";

    send(
        &mut stdin,
        &json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize",
                 "params": { "processId": null, "capabilities": {} } }),
    );
    let answer = receive(&messages, &mut child, "initialize response");
    assert_eq!(answer["id"], 1, "{answer}");
    assert_eq!(
        answer["result"]["capabilities"]["positionEncoding"], "utf-16",
        "{answer}"
    );

    send(
        &mut stdin,
        &json!({ "jsonrpc": "2.0", "method": "initialized", "params": {} }),
    );
    send(
        &mut stdin,
        &json!({ "jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {
            "textDocument": { "uri": uri, "languageId": "cas", "version": 1, "text": ".5" }
        } }),
    );
    let published = receive(&messages, &mut child, "publishDiagnostics");
    assert_eq!(
        published["method"], "textDocument/publishDiagnostics",
        "{published}"
    );
    assert_eq!(
        published["params"]["diagnostics"][0]["code"], "LeadingPoint",
        "{published}"
    );

    send(
        &mut stdin,
        &json!({ "jsonrpc": "2.0", "id": 2, "method": "textDocument/codeAction", "params": {
            "textDocument": { "uri": uri },
            "range": { "start": { "line": 0, "character": 0 },
                       "end": { "line": 0, "character": 0 } },
            "context": { "diagnostics": [] }
        } }),
    );
    let answer = receive(&messages, &mut child, "codeAction response");
    assert_eq!(answer["id"], 2, "{answer}");
    assert_eq!(answer["result"][0]["title"], "Insert `0`", "{answer}");

    // A run and its answer, then the spin (§23) in a second document,
    // cancelled at once: its flag is per job, so it answers -32800 whether
    // it had started or not (§18).
    let run = "file:///run.cas";
    let spin = "file:///spin.cas";
    for (uri, text) in [
        (run, "1/2"),
        (spin, "begin k := 0; while true do k := k + 1 end; k end"),
    ] {
        send(
            &mut stdin,
            &json!({ "jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {
                "textDocument": { "uri": uri, "languageId": "cas", "version": 1, "text": text }
            } }),
        );
        let published = receive(&messages, &mut child, "publishDiagnostics");
        assert_eq!(published["params"]["uri"], uri, "{published}");
    }
    send(
        &mut stdin,
        &json!({ "jsonrpc": "2.0", "id": 3, "method": "cas/run",
                 "params": { "textDocument": { "uri": run } } }),
    );
    let answer = receive(&messages, &mut child, "cas/run response");
    assert_eq!(answer["id"], 3, "{answer}");
    assert_eq!(answer["result"]["stopped"], Value::Null, "{answer}");
    assert_eq!(
        answer["result"]["statements"][0]["result"]["input"], "1/2",
        "{answer}"
    );
    send(
        &mut stdin,
        &json!({ "jsonrpc": "2.0", "id": 4, "method": "cas/run",
                 "params": { "textDocument": { "uri": spin } } }),
    );
    send(
        &mut stdin,
        &json!({ "jsonrpc": "2.0", "method": "$/cancelRequest", "params": { "id": 4 } }),
    );
    let answer = receive(&messages, &mut child, "cancelled cas/run response");
    assert_eq!(answer["id"], 4, "{answer}");
    assert_eq!(answer["error"]["code"], -32800, "{answer}");
    assert_eq!(
        answer["error"]["data"]["stopped"], "interrupted",
        "{answer}"
    );

    // Shutdown while the spin runs again: answered at once, the spin
    // stopped; exit then ends the process without waiting for the worker.
    send(
        &mut stdin,
        &json!({ "jsonrpc": "2.0", "id": 5, "method": "cas/run",
                 "params": { "textDocument": { "uri": spin } } }),
    );
    send(
        &mut stdin,
        &json!({ "jsonrpc": "2.0", "id": 6, "method": "shutdown" }),
    );
    let answer = receive(&messages, &mut child, "shutdown response");
    assert_eq!(answer["id"], 6, "{answer}");
    assert_eq!(answer["result"], Value::Null, "{answer}");
    send(&mut stdin, &json!({ "jsonrpc": "2.0", "method": "exit" }));
    drop(stdin);

    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if start.elapsed() > WAIT {
            let _ = child.kill();
            let _ = child.wait();
            panic!("cas-lsp did not exit within {WAIT:?} of exit");
        }
        thread::sleep(Duration::from_millis(20));
    };
    assert_eq!(status.code(), Some(0), "{status}");
}
