//! Running documents (CAS-DOC-61 §16, §18): jobs, the `cas-run` worker
//! loop, panics, the watchdog and what a job reports. A session never
//! crosses threads: a worker makes its own, and inline the thread calling
//! `Server::settle` owns them. Only jobs and reports cross.

use std::ops::Range;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use cas_lang::analysis::lines::Encoding;
use cas_lang::{Interrupt, Limits, Session};
use crossbeam_channel::{Receiver, Sender};
use lsp_server::RequestId;
use lsp_types::Uri;
use serde_json::Value;

use crate::run;

/// How a server runs documents (§16).
#[derive(Clone, Debug, Default)]
pub struct Runs {
    /// false (the default): a worker thread per document. true: jobs queue and run
    /// on the caller's thread, in `Server::settle`.
    pub inline: bool,
    /// The limits of each new session; None keeps `Session::new()`'s (`Limits::deep`).
    pub limits: Option<Limits>,
    /// Each run is interrupted after this long; None (the default): never.
    pub time: Option<Duration>,
}

/// What a job gave, from a worker to the main loop; opaque.
#[derive(Debug)]
pub struct Report {
    /// The request it answers.
    pub(crate) id: RequestId,
    pub(crate) outcome: Outcome,
}

/// How a job ended.
#[derive(Debug)]
pub(crate) enum Outcome {
    /// A run: its result (§17) and whether it was stopped (`stopped` is
    /// `"interrupted"`).
    Ran { result: Value, stopped: bool },
    /// A reset: the session is a fresh one.
    Reset,
    /// The job panicked with this message; the session is a fresh one.
    Panicked(String),
}

/// A job for a document's session.
#[derive(Debug)]
pub(crate) struct Job {
    /// The request it answers, `cas/run` or `cas/reset`.
    pub(crate) id: RequestId,
    pub(crate) uri: Uri,
    pub(crate) what: What,
    /// Set by the server to stop the job, running or queued (§18).
    pub(crate) interrupt: Interrupt,
}

/// What a [`Job`] does.
#[derive(Debug)]
pub(crate) enum What {
    /// Runs `text[range]`, `text` being the document at `version`.
    Run {
        text: String,
        range: Range<usize>,
        version: i32,
        encoding: Encoding,
    },
    /// Drops the session and makes a fresh one.
    Reset,
}

/// The message of a panicked job's `InternalError` (§16).
pub(crate) fn failure(panic: &str) -> String {
    format!("the run failed: {panic}; the document's session was reset")
}

/// A session with `limits`, or `Session::new()`'s.
pub(crate) fn session(limits: Option<Limits>) -> Session {
    let mut session = Session::new();
    if let Some(limits) = limits {
        session.set_limits(limits);
    }
    session
}

/// Runs a run job on `session` and builds its report; a reset job reports
/// `Reset` and leaves the session to [`step`].
pub(crate) fn run_job(session: &mut Session, job: &Job) -> Report {
    let outcome = match &job.what {
        What::Run {
            text,
            range,
            version,
            encoding,
        } => {
            session.set_interrupt(job.interrupt.clone());
            let outputs = session.run(&text[range.clone()]);
            let (result, stopped) =
                run::result(&outputs, session, text, range.start, *version, *encoding);
            Outcome::Ran { result, stopped }
        }
        What::Reset => Outcome::Reset,
    };
    Report {
        id: job.id.clone(),
        outcome,
    }
}

/// One job on `session` through `work`, as both modes run it: inside
/// `catch_unwind`, with the watchdog of `runs.time`. After a panic or a
/// reset, `session` is a fresh one.
pub(crate) fn step(
    session: &mut Session,
    job: &Job,
    runs: &Runs,
    work: &impl Fn(&mut Session, &Job) -> Report,
) -> Report {
    let ran = match runs.time {
        Some(time) if matches!(job.what, What::Run { .. }) => watched(time, &job.interrupt, || {
            catch_unwind(AssertUnwindSafe(|| work(session, job)))
        }),
        _ => catch_unwind(AssertUnwindSafe(|| work(session, job))),
    };
    match ran {
        Ok(report) => {
            if matches!(report.outcome, Outcome::Reset) {
                renew(session, runs.limits);
            }
            report
        }
        Err(payload) => {
            let message = payload
                .downcast_ref::<&str>()
                .map(|s| (*s).to_owned())
                .or_else(|| payload.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "a panic without a message".to_owned());
            // Dropping a payload can panic too.
            std::mem::forget(payload);
            renew(session, runs.limits);
            Report {
                id: job.id.clone(),
                outcome: Outcome::Panicked(message),
            }
        }
    }
}

/// Runs `f`, setting `interrupt` once `time` has passed (`lang_session`'s
/// watchdog); the watchdog is joined when `f` returns.
fn watched<T>(time: Duration, interrupt: &Interrupt, f: impl FnOnce() -> T) -> T {
    let (done, finished) = mpsc::channel::<()>();
    let interrupt = interrupt.clone();
    let watchdog = thread::spawn(move || {
        if finished.recv_timeout(time) == Err(mpsc::RecvTimeoutError::Timeout) {
            interrupt.interrupt();
        }
    });
    let value = f();
    drop(done);
    let _ = watchdog.join();
    value
}

/// Replaces `session` with a fresh one; the old one is dropped inside
/// `catch_unwind`, and what a panicking drop leaves is leaked.
fn renew(session: &mut Session, limits: Option<Limits>) {
    let old = std::mem::replace(session, self::session(limits));
    if let Err(payload) = catch_unwind(AssertUnwindSafe(move || drop(old))) {
        std::mem::forget(payload);
    }
}

/// Spawns a document's `cas-run` worker (8 MiB of stack) and gives its job
/// sender; the worker ends when that sender is dropped.
pub(crate) fn spawn(runs: Runs, reports: Sender<Report>) -> std::io::Result<Sender<Job>> {
    let (jobs, receiver) = crossbeam_channel::unbounded();
    thread::Builder::new()
        .name("cas-run".to_owned())
        .stack_size(8 << 20)
        .spawn(move || serve(&receiver, &reports, &runs, &run_job))?;
    Ok(jobs)
}

/// The worker's loop: its session made here, each job through [`step`] in
/// order, each report sent; it ends when the jobs or the reports disconnect.
fn serve(
    jobs: &Receiver<Job>,
    reports: &Sender<Report>,
    runs: &Runs,
    work: &impl Fn(&mut Session, &Job) -> Report,
) {
    let mut session = session(runs.limits);
    for job in jobs {
        if reports.send(step(&mut session, &job, runs, work)).is_err() {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use cas_lang::analysis::lines::Encoding;
    use cas_lang::{Interrupt, Session};
    use lsp_server::RequestId;
    use lsp_types::Uri;
    use serde_json::json;

    use super::{Job, Outcome, Report, Runs, What, failure, run_job, serve};

    fn job(id: i32, text: &str) -> Job {
        Job {
            id: RequestId::from(id),
            uri: Uri::from_str("file:///p.cas").unwrap(),
            what: What::Run {
                text: text.to_owned(),
                range: 0..text.len(),
                version: 1,
                encoding: Encoding::Utf16,
            },
            interrupt: Interrupt::new(),
        }
    }

    /// A job that panics gets its message, and the next job a fresh session
    /// on the same worker (§21 "A panic").
    #[test]
    fn a_panic_resets_the_session() {
        let work = |session: &mut Session, job: &Job| -> Report {
            let report = run_job(session, job);
            if let What::Run { text, .. } = &job.what
                && text.contains("boom")
            {
                panic!("boom");
            }
            report
        };
        let (jobs, receiver) = crossbeam_channel::unbounded();
        let (reports, reported) = crossbeam_channel::unbounded();
        jobs.send(job(1, "a := 1\nboom")).unwrap();
        jobs.send(job(2, "a")).unwrap();
        drop(jobs);
        serve(&receiver, &reports, &Runs::default(), &work);
        let got: Vec<Report> = reported.try_iter().collect();
        assert_eq!(got.len(), 2, "{got:?}");
        assert_eq!(got[0].id, RequestId::from(1));
        assert!(
            matches!(&got[0].outcome, Outcome::Panicked(m) if m == "boom"),
            "{:?}",
            got[0].outcome
        );
        assert_eq!(
            failure("boom"),
            "the run failed: boom; the document's session was reset"
        );
        assert_eq!(got[1].id, RequestId::from(2));
        let Outcome::Ran { result, stopped } = &got[1].outcome else {
            panic!("{:?}", got[1].outcome);
        };
        assert!(!stopped);
        // `a` has no value in the fresh session.
        assert_eq!(
            result["statements"][0]["result"]["input"],
            json!("a"),
            "{result}"
        );
    }
}
