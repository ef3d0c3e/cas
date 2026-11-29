//! TEMPORARY (2.4 T12, CAS-703): where large float factorials spend their
//! time, under the `lang_session` fuzz target's limits. Fails on purpose to
//! print its table on CI; removed by the fix.
#![allow(missing_docs, reason = "test binary")]

use std::fmt::Write as _;
use std::time::Instant;

use cas_core::Limits;
use cas_lang::Session;

#[test]
fn factorial_timing() {
    let steps = [
        "500.0!",
        "a := 500.0!",
        "b := a + 1",
        "Gamma(b)",
        "b!",
        "a!",
        "05e2!!",
        "111e1!!",
        "4126.0!",
        "c := 4126.0!",
        "c*60",
        "4874.930!",
        "1e300!",
        "1e5!",
    ];
    let mut session = Session::new();
    let mut limits = Limits::default();
    limits.recursion = 200;
    limits.iterations = 256;
    limits.match_steps = 20_000;
    limits.number_bits = 1 << 12;
    session.set_limits(limits);
    let mut report = String::new();
    for s in steps {
        let t = Instant::now();
        let outputs = session.run(s);
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        let shown: String = outputs
            .iter()
            .filter_map(|o| {
                o.result
                    .as_ref()
                    .map(|r| r.text().chars().take(60).collect::<String>())
            })
            .collect::<Vec<_>>()
            .join(" | ");
        writeln!(report, "TIMING {s:>12}: {ms:10.1} ms  {shown}").unwrap();
    }
    panic!("factorial timings (CAS-703):\n{report}");
}
