//! The session on arbitrary text (CAS-121): running it never panics, every
//! output and message lies within the text on character boundaries, and
//! every result it shows in input form parses and lowers without errors.
//!
//! Each input runs with small limits, and a watchdog interrupts it after
//! 100 ms and then every millisecond: a program can branch without end,
//! which no limit stops (CAS-DOC-4 R8), and the session goes on with the
//! next statement after an interrupted one (each statement clears the
//! interrupt, so the watchdog repeats it). Until CAS-690 the first wait was
//! a second and the repeat 10 ms: inputs that ran into them kept the seed
//! pass past FUZZ_TIME.
#![no_main]

use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, mpsc};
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
// [count, us] per time bucket, then per length bucket
static TB: [AtomicU64; 16] = [const { AtomicU64::new(0) }; 16];
static LB: [AtomicU64; 10] = [const { AtomicU64::new(0) }; 10];
// fired count, fired total us, us after the first fire, outputs of fired, run us, check us
static S: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];

fn v(a: &[AtomicU64]) -> String {
    a.chunks(2)
        .map(|c| format!("{}/{}ms", c[0].load(Relaxed), c[1].load(Relaxed) / 1000))
        .collect::<Vec<_>>()
        .join(" ")
}

fn stat(us: u64, len: usize, first: Option<u64>, outputs: usize, run: u64, check: u64) {
    let t = [5_000, 10_000, 20_000, 50_000, 100_000, 200_000, 1_000_000]
        .iter()
        .position(|&b| us < b)
        .unwrap_or(7);
    let l = [64, 256, 1024, 2048].iter().position(|&b| len < b).unwrap_or(4);
    TB[t * 2].fetch_add(1, Relaxed);
    TB[t * 2 + 1].fetch_add(us, Relaxed);
    LB[l * 2].fetch_add(1, Relaxed);
    LB[l * 2 + 1].fetch_add(us, Relaxed);
    if let Some(f) = first {
        S[0].fetch_add(1, Relaxed);
        S[1].fetch_add(us, Relaxed);
        S[2].fetch_add(us.saturating_sub(f), Relaxed);
        S[3].fetch_add(outputs as u64, Relaxed);
    }
    S[4].fetch_add(run, Relaxed);
    S[5].fetch_add(check, Relaxed);
    let n = N.fetch_add(1, Relaxed) + 1;
    if n % 2048 == 0 {
        let s: Vec<u64> = S.iter().map(|x| x.load(Relaxed)).collect();
        eprintln!(
            "LSTAT n={n} time[<5,<10,<20,<50,<100,<200,<1000,>=1000ms]: {} len[<64,<256,<1k,<2k,>=2k]: {} fired: {} total {}ms after-first {}ms outputs {} | run {}ms check {}ms",
            v(&TB),
            v(&LB),
            s[0],
            s[1] / 1000,
            s[2] / 1000,
            s[3],
            s[4] / 1000,
            s[5] / 1000
        );
    }
}

fuzz_target!(|data: &[u8]| {
    let start = Instant::now();
    let first = Arc::new(Mutex::new(None::<u64>));
    let first_w = first.clone();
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
            first_w
                .lock()
                .unwrap()
                .get_or_insert(start.elapsed().as_micros() as u64);
            wait = Duration::from_millis(1); // was from_millis(10) (CAS-690)
        }
    });
    let outputs = session.run(&text);
    let run_us = start.elapsed().as_micros() as u64;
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
    let check_us = start.elapsed().as_micros() as u64 - run_us;
    drop(done);
    watchdog.join().unwrap();
    let f = *first.lock().unwrap();
    let total = start.elapsed().as_micros() as u64;
    if total >= 300_000 {
        let head = &data[..data.len().min(240)];
        eprintln!(
            "LSLOW {}ms after-first {}ms outputs {} len {} {:?}",
            total / 1000,
            f.map_or(0, |f| total.saturating_sub(f) / 1000),
            outputs.len(),
            data.len(),
            String::from_utf8_lossy(head)
        );
    }
    stat(start.elapsed().as_micros() as u64, data.len(), f, outputs.len(), run_us, check_us);
});
