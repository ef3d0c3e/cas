//! TEMPORARY (2.4 T12, CAS-703): where large float factorials spend their
//! time, under the `lang_session` fuzz target's limits. Fails on purpose to
//! print its table on CI; removed by the fix.
#![allow(missing_docs, reason = "test binary")]

use std::fmt::Write as _;
use std::time::Instant;

use cas_core::Limits;
use cas_lang::Session;

fn session() -> Session {
    let mut session = Session::new();
    let mut limits = Limits::default();
    limits.recursion = 200;
    limits.iterations = 256;
    limits.match_steps = 20_000;
    limits.number_bits = 1 << 12;
    session.set_limits(limits);
    session
}

#[test]
fn factorial_timing() {
    let inputs = [
        "05e2!!",
        "05e2!!",
        "111e1!!",
        "4126.0!",
        "4874.930!",
        "Gamma(500.0! + 1)",
        "500.0!",
        "1e300!",
        "2.5^1e1000",
        "exp(1e1000)",
        "05e2!!",
    ];
    let mut report = String::new();
    for s in inputs {
        let t = Instant::now();
        let mut fresh = session();
        let made = t.elapsed().as_secs_f64() * 1000.0;
        let t = Instant::now();
        let first = fresh.run(s);
        let one = t.elapsed().as_secs_f64() * 1000.0;
        let t = Instant::now();
        let _ = fresh.run(s);
        let two = t.elapsed().as_secs_f64() * 1000.0;
        let shown: String = first
            .iter()
            .filter_map(|o| {
                o.result
                    .as_ref()
                    .map(|r| r.text().chars().take(40).collect::<String>())
            })
            .collect::<Vec<_>>()
            .join(" | ");
        writeln!(
            report,
            "TIMING {s:>18}: new {made:8.1} first {one:8.1} again {two:8.1} ms  {shown}"
        )
        .unwrap();
    }
    panic!("factorial timings (CAS-703):\n{report}");
}
