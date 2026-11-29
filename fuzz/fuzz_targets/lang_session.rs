//! The session on arbitrary text (CAS-121): running it never panics, every
//! output and message lies within the text on character boundaries, and
//! every result it shows in input form parses and lowers without errors.
//!
//! Each input runs with small limits, and a watchdog interrupts it after
//! 100 ms and then every 10 ms: a program can branch without end, which no
//! limit stops (CAS-DOC-4 R8), and the session goes on with the next
//! statement after an interrupted one. The first wait was a second until
//! CAS-690: inputs that ran into it kept the seed pass past FUZZ_TIME.
#![no_main]

use std::ops::Range;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use cas_core::Limits;
use cas_lang::{Session, Shown, lower, parse};
use libfuzzer_sys::fuzz_target;

fn within(text: &str, range: &Range<usize>) -> bool {
    range.start <= range.end
        && range.end <= text.len()
        && text.is_char_boundary(range.start)
        && text.is_char_boundary(range.end)
}

// TEMPORARY (CAS-690 measurement): cost histogram, removed by the lever commit.
static N: AtomicU64 = AtomicU64::new(0);
static TB: [AtomicU64; 16] = [const { AtomicU64::new(0) }; 16];
static LB: [AtomicU64; 16] = [const { AtomicU64::new(0) }; 16];
static FIRED: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

fn stat(start: Instant, len: usize, fired: bool, statements: usize) {
    let us = start.elapsed().as_micros() as u64;
    let t = [5_000, 10_000, 20_000, 50_000, 100_000, 200_000, 1_000_000]
        .iter()
        .position(|&b| us < b)
        .unwrap_or(7);
    let l = [64, 256, 1024, 2048].iter().position(|&b| len < b).unwrap_or(4);
    TB[t * 2].fetch_add(1, Relaxed);
    TB[t * 2 + 1].fetch_add(us, Relaxed);
    LB[l * 2].fetch_add(1, Relaxed);
    LB[l * 2 + 1].fetch_add(us, Relaxed);
    if fired {
        FIRED[0].fetch_add(1, Relaxed);
        FIRED[1].fetch_add(us, Relaxed);
        FIRED[2].fetch_add(statements as u64, Relaxed);
    }
    let n = N.fetch_add(1, Relaxed) + 1;
    if n % 2048 == 0 {
        let v = |a: &[AtomicU64]| {
            a.chunks(2)
                .map(|c| format!("{}/{}ms", c[0].load(Relaxed), c[1].load(Relaxed) / 1000))
                .collect::<Vec<_>>()
                .join(" ")
        };
        eprintln!(
            "LSTAT n={n} time[<5,<10,<20,<50,<100,<200,<1000,>=1000ms]: {} len[<64,<256,<1k,<2k,>=2k]: {} fired: {}/{}ms stmts {}",
            v(&TB),
            v(&LB[..10]),
            FIRED[0].load(Relaxed),
            FIRED[1].load(Relaxed) / 1000,
            FIRED[2].load(Relaxed)
        );
    }
}

fuzz_target!(|data: &[u8]| {
    let start = Instant::now();
    let fired = Arc::new(AtomicBool::new(false));
    let fired_w = fired.clone();
    let text = String::from_utf8_lossy(data);
    let mut session = Session::new();
    let mut limits = Limits::default();
    limits.recursion = 200;
    limits.iterations = 256;
    limits.match_steps = 20_000;
    limits.number_bits = 1 << 12;
    session.set_limits(limits);
    let interrupt = session.interrupt();
    let (done, finished) = mpsc::channel::<()>();
    let watchdog = std::thread::spawn(move || {
        let mut wait = Duration::from_millis(100); // was from_secs(1) (CAS-690)
        while finished.recv_timeout(wait) == Err(mpsc::RecvTimeoutError::Timeout) {
            interrupt.interrupt();
            fired_w.store(true, Relaxed);
            wait = Duration::from_millis(10);
        }
    });
    let outputs = session.run(&text);
    for o in &outputs {
        assert!(within(&text, &o.range), "{:?}", o.range);
        for m in &o.messages {
            assert!(within(&text, &m.range), "{m:?}");
            if let Some(fix) = &m.fix {
                assert!(within(&text, &fix.range), "{m:?}");
            }
        }
        if let Some(Shown::Input(result)) = &o.result {
            let parsed = parse(result);
            assert!(
                parsed.errors().is_empty(),
                "{result:?}: {:?}",
                parsed.errors()
            );
            let lowered = lower(&parsed, session.names());
            assert!(
                !lowered.has_errors(),
                "{result:?}: {:?}",
                lowered.diagnostics
            );
        }
    }
    drop(done);
    watchdog.join().unwrap();
    stat(start, data.len(), fired.load(Relaxed), outputs.len());
});
