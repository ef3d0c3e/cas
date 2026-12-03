//! Running documents (CAS-DOC-61 §16, §18): jobs, the `cas-run` worker
//! loop, panics, the watchdog and what a job reports; the last run's
//! graphics, kept for `cas/plot` (CAS-DOC-63 §7). A session never
//! crosses threads: a worker makes its own, and inline the thread calling
//! `Server::settle` owns them. Only jobs and reports cross.

use std::ops::Range;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use cas_core::graphic;
use cas_core::{EvalError, EvalOptions, Expr};
use cas_lang::analysis::lines::{Encoding, LineIndex};
use cas_lang::{Interrupt, Limits, Session};
use crossbeam_channel::{Receiver, Sender};
use lsp_server::RequestId;
use lsp_types::{InlayHint, Uri};
use serde_json::{Value, json};

use crate::definitions::{self, Symbol};
use crate::{graphics, inlay_hints, run};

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
    /// Its document's URI, as the server keys it.
    pub(crate) uri: String,
    pub(crate) outcome: Outcome,
}

/// How a job ended.
#[derive(Debug)]
pub(crate) enum Outcome {
    /// A run: its result (§17), whether it was stopped (`stopped` is
    /// `"interrupted"`), the version that ran, its hints (§19) and the
    /// session's definitions after it (§17 `cas/symbols`).
    Ran {
        result: Value,
        stopped: bool,
        version: i32,
        hints: Vec<InlayHint>,
        definitions: Vec<Symbol>,
    },
    /// A reset: the session is a fresh one.
    Reset,
    /// A plot: `{version, graphics}` (CAS-DOC-63 §7).
    Plotted(Value),
    /// A plot of a version, or an id, the session does not keep.
    Stale,
    /// A plot stopped by its interrupt, with no result.
    PlotStopped,
    /// The job panicked with this message; the session is a fresh one.
    Panicked(String),
}

/// A job for a document's session.
#[derive(Debug)]
pub(crate) struct Job {
    /// The request it answers, `cas/run`, `cas/reset` or `cas/plot`.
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
    /// Evaluates the kept commands `ids` of the run of `version` again for
    /// the window `x` (and `y`, and `z` for a 3D graphic), in `ids` order.
    Plot {
        version: i32,
        ids: Vec<i64>,
        x: (f64, f64),
        y: Option<(f64, f64)>,
        z: Option<(f64, f64)>,
    },
}

/// The message of a panicked job's `InternalError` (§16).
pub(crate) fn failure(panic: &str) -> String {
    format!("the run failed: {panic}; the document's session was reset")
}

/// The message of a panicked plot's `InternalError` (CAS-DOC-63 §7).
pub(crate) fn plot_failure(panic: &str) -> String {
    format!("the plot failed: {panic}; the document's session was reset")
}

/// A document's session, and where each of its runs ran.
#[derive(Debug)]
pub(crate) struct Live {
    pub(crate) session: Session,
    /// Run `n` of the session (counted from 1, §20) at `runs[n - 1]`: the
    /// version that ran and the start of its slice.
    pub(crate) runs: Vec<(i32, usize)>,
    /// The last run's version and the commands of its graphics, by id
    /// (at most 256), each with whether its graphic is 3D; None once a run
    /// or a reset starts.
    pub(crate) kept: Option<(i32, Vec<(Expr, bool)>)>,
}

/// A fresh session with `limits`, or `Session::new()`'s, and no runs.
pub(crate) fn session(limits: Option<Limits>) -> Live {
    let mut session = Session::new();
    if let Some(limits) = limits {
        session.set_limits(limits);
    }
    Live {
        session,
        runs: Vec::new(),
        kept: None,
    }
}

/// Runs a run or a plot job on `live` and builds its report; a reset job
/// reports `Reset` and leaves the session to [`step`].
pub(crate) fn run_job(live: &mut Live, job: &Job) -> Report {
    let outcome = match &job.what {
        What::Run {
            text,
            range,
            version,
            encoding,
        } => {
            live.kept = None;
            let session = &mut live.session;
            session.set_interrupt(job.interrupt.clone());
            let outputs = session.run(&text[range.clone()]);
            live.runs.push((*version, range.start));
            let index = LineIndex::new(text);
            let (result, stopped, kept) = run::result(
                &outputs,
                &live.session,
                &index,
                range.start,
                *version,
                *encoding,
            );
            live.kept = Some((*version, kept));
            let hints = inlay_hints::hints(&outputs, text, range, &index, *encoding);
            let definitions = definitions::symbols(
                live.session.definitions(),
                &live.runs,
                *version,
                &index,
                *encoding,
            );
            Outcome::Ran {
                result,
                stopped,
                version: *version,
                hints,
                definitions,
            }
        }
        What::Reset => {
            live.kept = None;
            Outcome::Reset
        }
        What::Plot {
            version,
            ids,
            x,
            y,
            z,
        } => plot(live, &job.interrupt, *version, ids, *x, *y, *z),
    };
    Report {
        id: job.id.clone(),
        uri: job.uri.as_str().to_owned(),
        outcome,
    }
}

/// A plot job's outcome: each kept command of `ids` evaluated again for the
/// window `x`, `y`, `z` under `interrupt` (`z` for a 3D graphic only, else
/// ignored), its graphic or its first message.
fn plot(
    live: &mut Live,
    interrupt: &Interrupt,
    version: i32,
    ids: &[i64],
    x: (f64, f64),
    y: Option<(f64, f64)>,
    z: Option<(f64, f64)>,
) -> Outcome {
    if interrupt.is_interrupted() {
        return Outcome::PlotStopped;
    }
    let Some((kept_version, kept)) = &live.kept else {
        return Outcome::Stale;
    };
    let commands: Option<Vec<&(Expr, bool)>> = ids
        .iter()
        .map(|&id| usize::try_from(id).ok().and_then(|id| kept.get(id)))
        .collect();
    let (Some(commands), true) = (commands, *kept_version == version) else {
        return Outcome::Stale;
    };
    let commands: Vec<(Expr, bool)> = commands.into_iter().cloned().collect();
    live.session.set_interrupt(interrupt.clone());
    let ctx = live.session.context();
    let mut budget = graphics::Budget::new();
    let mut drawn = Vec::with_capacity(ids.len());
    for (&id, (command, three_d)) in ids.iter().zip(&commands) {
        let z = z.filter(|_| *three_d);
        let (value, report) = ctx.eval_with(
            &graphic::resample(command, x, y, z),
            &EvalOptions::default(),
        );
        if interrupt.is_interrupted() || value == Err(EvalError::Interrupted) {
            return Outcome::PlotStopped;
        }
        let first = report.warnings.first().map(ToString::to_string);
        drawn.push(match value {
            Ok(answer) => match graphic::read(ctx, &answer) {
                Some(g) => graphics::json(&g, usize::try_from(id).ok(), &mut budget),
                None => graphics::failed(
                    id,
                    &first.unwrap_or_else(|| "the command gave no graphic".to_owned()),
                ),
            },
            Err(e) => graphics::failed(id, &e.to_string()),
        });
    }
    Outcome::Plotted(json!({ "version": version, "graphics": drawn }))
}

/// One job on `session` through `work`, as both modes run it: inside
/// `catch_unwind`, with the watchdog of `runs.time`. After a panic or a
/// reset, `session` is a fresh one.
pub(crate) fn step(
    session: &mut Live,
    job: &Job,
    runs: &Runs,
    work: &impl Fn(&mut Live, &Job) -> Report,
) -> Report {
    let ran = match runs.time {
        Some(time) if matches!(job.what, What::Run { .. } | What::Plot { .. }) => {
            watched(time, &job.interrupt, || {
                catch_unwind(AssertUnwindSafe(|| work(session, job)))
            })
        }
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
                uri: job.uri.as_str().to_owned(),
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
fn renew(session: &mut Live, limits: Option<Limits>) {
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
    work: &impl Fn(&mut Live, &Job) -> Report,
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

    use cas_lang::Interrupt;
    use cas_lang::analysis::lines::Encoding;
    use lsp_server::RequestId;
    use lsp_types::Uri;
    use serde_json::json;

    use super::{Job, Live, Outcome, Report, Runs, What, failure, run_job, serve, session};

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

    /// A run keeps its graphics' commands; a later run replaces them, a
    /// reset drops them, and a plot of another version is stale.
    #[test]
    fn a_run_or_a_reset_clears_the_kept_graphics() {
        let mut live = session(None);
        run_job(
            &mut live,
            &job(1, "plotfunc(x^2, x = -1 .. 1, xstep = 0.5)"),
        );
        assert!(
            matches!(&live.kept, Some((1, kept)) if kept.len() == 1),
            "{:?}",
            live.kept
        );
        run_job(&mut live, &job(2, "1"));
        assert!(
            matches!(&live.kept, Some((1, kept)) if kept.is_empty()),
            "{:?}",
            live.kept
        );
        let plot = |version| Job {
            id: RequestId::from(3),
            uri: Uri::from_str("file:///p.cas").unwrap(),
            what: What::Plot {
                version,
                ids: vec![0],
                x: (-2.0, 2.0),
                y: None,
                z: None,
            },
            interrupt: Interrupt::new(),
        };
        let stale = run_job(&mut live, &plot(1));
        assert!(matches!(stale.outcome, Outcome::Stale), "{stale:?}");
        run_job(
            &mut live,
            &job(4, "plotfunc(x^2, x = -1 .. 1, xstep = 0.5)"),
        );
        let stale = run_job(&mut live, &plot(2));
        assert!(matches!(stale.outcome, Outcome::Stale), "{stale:?}");
        let reset = Job {
            what: What::Reset,
            ..plot(1)
        };
        run_job(&mut live, &reset);
        assert!(live.kept.is_none(), "{:?}", live.kept);
    }

    /// A job that panics gets its message, and the next job a fresh session
    /// on the same worker (§21 "A panic").
    #[test]
    fn a_panic_resets_the_session() {
        let work = |session: &mut Live, job: &Job| -> Report {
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
        let Outcome::Ran {
            result, stopped, ..
        } = &got[1].outcome
        else {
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
