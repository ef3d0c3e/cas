//! The session on arbitrary text (CAS-121): running it never panics, every
//! output and message lies within the text on character boundaries, and
//! every result it shows in input form parses and lowers without errors.
//!
//! Each input runs with small limits, and a watchdog interrupts it after
//! 100 ms and then every millisecond: a program can branch without end,
//! which no limit stops (CAS-DOC-4 R8). Since CAS-692 the first interrupt
//! ends the whole run: a run never clears the flag, and the statements after
//! the interrupted one do not run (the watchdog's repeats change nothing).
//! Until CAS-690 the first wait was a second and the repeat 10 ms: inputs
//! that ran into them kept the seed pass past FUZZ_TIME.
#![no_main]

use std::ops::Range;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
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

fuzz_target!(|data: &[u8]| {
    let text = String::from_utf8_lossy(data);
    let mut session = Session::new();
    let mut limits = Limits::default();
    limits.recursion = 200;
    limits.iterations = 256;
    limits.match_steps = 20_000;
    limits.number_bits = 1 << 12;
    session.set_limits(limits);
    let interrupt = session.interrupt();
    let start = Instant::now(); // TEMP T12 LSLOW
    let first: Arc<Mutex<Option<u128>>> = Arc::new(Mutex::new(None)); // TEMP T12
    let first_w = Arc::clone(&first); // TEMP T12
    let (done, finished) = mpsc::channel::<()>();
    let watchdog = std::thread::spawn(move || {
        let mut wait = Duration::from_millis(100); // was from_secs(1) (CAS-690)
        while finished.recv_timeout(wait) == Err(mpsc::RecvTimeoutError::Timeout) {
            interrupt.interrupt();
            first_w.lock().unwrap().get_or_insert(start.elapsed().as_millis()); // TEMP T12
            wait = Duration::from_millis(1); // was from_millis(10) (CAS-690)
        }
    });
    let outputs = session.run(&text);
    let ran = start.elapsed().as_millis(); // TEMP T12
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
    // TEMP T12 (CAS-703): inputs over 150 ms, with the time after the first interrupt.
    if ran >= 150 {
        let f = *first.lock().unwrap();
        eprintln!(
            "LSLOW {ran}ms after-first {}ms len {} {:?}",
            f.map_or(0, |f| ran.saturating_sub(f)),
            data.len(),
            String::from_utf8_lossy(&data[..data.len().min(160)])
        );
    }
});
