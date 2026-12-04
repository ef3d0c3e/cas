//! The session (CAS-DOC-7 §4): a program run one statement at a time
//! against a [`Context`].
//!
//! [`Session::run`] parses and lowers a text, then runs each statement in
//! order, in the state the ones before it left:
//!
//! - an expression is evaluated, and its result printed in input form;
//! - `x := e` evaluates `e` once and assigns it (`define`); `[a, b] := e`
//!   assigns the elements of a list in order, and `v[k] := e` a copy of `v`
//!   with an element replaced;
//! - `f(x) := …` is a delayed rule (`define_delayed`), and a definition of a
//!   builtin an up-rule on each user name at level 1 (`define_up_delayed`);
//! - `assume(…)` replaces the context with a scope that assumes the facts,
//!   and keeps it; `purge(…)` clears the names and forgets the assumptions
//!   on them, as in Xcas;
//! - `Digits := n` sets the working precision (CAS-151), and
//!   `all_trig_solutions := v`, `with_sqrt := v` or giac's calls
//!   `all_trig_solutions(v)`, `with_sqrt(v)` the context's flags, `v` 0 or
//!   1 (CAS-545);
//! - Xcas's settings of phase 1.6 (CAS-617, CAS-618) are set the same ways,
//!   `name := v` or `name(v)`, and `name()` reads one: `approx_mode`,
//!   `complex_mode`, `complex_variables` (the domain), `keep_algext`,
//!   `increasing_power` (0 or 1), `angle_radian` (0 degrees, 1 radians, 2
//!   grads), `epsilon` (a positive number), `eval_level` (a positive
//!   integer), `autosimplify` (0 none, 1 `regroup`, 2 `simplify`, or a
//!   command's name; it answers 1), and giac's `rur_certify`,
//!   `gbasis_max_pairs`, `gbasis_simult_primes`, answered as giac does
//!   (solve.cc). `keep_algext`, `eval_level`, `rur_certify` and the
//!   `gbasis_*` are stored only: this CAS evaluates to a fixpoint, and its
//!   Gröbner bases and rational univariate representations are exact.
//!   `cas_setup(l)`, a list of at least 7 elements or as many arguments,
//!   sets giac's elements 0 to 10 (`approx_mode`, `complex_variables`,
//!   `complex_mode`, `angle_radian`, -, `epsilon`, `Digits`, `[…,
//!   eval_level]`, `increasing_power`, `with_sqrt`, `all_trig_solutions`)
//!   and answers `l`; `cas_setup()` lists them;
//! - an expression's result goes through the `autosimplify` command when
//!   one is set, then `N` when `approx_mode` is 1;
//! - Xcas's session commands (CAS-619, CAS-620) run as statements:
//!   `restart` or `restart()` gives the context a new start, every setting
//!   its default (its limits and language stay), and answers the user names
//!   it had; `rm_all_vars()` clears and forgets each user name, as `purge`
//!   does, and answers them; `rm_a_z()` the same for those of one lowercase
//!   letter but `e` and `i`, answering nothing; `VARS()` answers the user
//!   names (those with a value, attributes or rules, or in an assumption),
//!   by spelling as giac orders them; `time(e)` evaluates `e` and answers
//!   the seconds it took, one decimal where giac lists real and CPU time;
//!   `monotonic()` the seconds since the session began. Nested in an
//!   expression, they stay with a warning.
//!
//! The session keeps a history (CAS-620) that `ans(n)` and `quest(n)`
//! (`entry(n)`) read: each statement that ran, its text without the
//! trailing `;` and the answer it shows, or would show without `;` (`Null`
//! for definitions, `assume`, `purge` and failed statements). It holds the
//! 256 last statements and at most 1 MiB of their text, the oldest dropped
//! first; `ans(0)` is the oldest kept, `ans(-1)`, `ans()`, the last. It
//! survives `restart`.
//!
//! Each statement gives an [`Output`]: the result unless `;` follows it or
//! it is a definition, and [`Message`]s: the parser's and lowering's
//! diagnostics, evaluation's warnings and errors. An evaluation error points
//! at the part of the statement that fails: the smallest part whose own
//! evaluation fails the same way.
//!
//! A run can be stopped from another thread with the session's
//! [`Interrupt`]: the statement in progress ends with the error
//! "interrupted", and the statements after it do not run (CAS-692). Each
//! [`Output`] says how far its statement got ([`Progress`]).
//!
//! The session keeps the user definitions its statements made (CAS-693):
//! [`Session::definitions`] lists those in force.

use std::ops::Range;
use std::sync::Arc;
use std::time::Instant;

use cas_core::{
    Angle, Attributes, Context, DefineError, EvalError, EvalOptions, Expr, Interrupt, Limits,
    Symbol, View,
};
use cas_num::ball::{Ball, Float};
use rowan::NodeOrToken;

use crate::hook::Hook;
use crate::literal::decimal_balls;
use crate::lower::{Severity, Statement, lower};
use crate::names::{Names, Target, unescape_name};
use crate::parser::{Fix, parse};
use crate::print::{Balls, PrintError, power_order, print_capped, print_with};
use crate::syntax::SyntaxKind;

/// Messages write out an expression of at most this many parts, as
/// cas-core's do: a larger one could take long, sharing parts that its text
/// repeats.
const MAX_WRITTEN: u32 = 1000;

/// The settings `cas_setup(l)` sets, at giac's positions in `l` (prog.cc):
/// `Null` for the one ignored.
const CAS_SETUP: [Symbol; 11] = [
    Symbol::APPROX_MODE,
    Symbol::COMPLEX_VARIABLES,
    Symbol::COMPLEX_MODE,
    Symbol::ANGLE_RADIAN,
    Symbol::NULL,
    Symbol::EPSILON,
    Symbol::DIGITS,
    Symbol::EVAL_LEVEL,
    Symbol::INCREASING_POWER,
    Symbol::WITH_SQRT,
    Symbol::ALL_TRIG_SOLUTIONS,
];

/// The most bytes of a [`Definition`]'s text, the "…" of a cut one
/// included.
pub const MAX_DEFINITION_TEXT: usize = 4096;

/// What a [`Definition`]'s text is printed with: the cap of `print_capped`
/// before the text is cut to [`MAX_DEFINITION_TEXT`].
const MAX_DEFINITION_PRINT: usize = 1 << 20;

/// A context, the names of the language, the handle that interrupts its
/// runs, and the records of the user definitions its statements made.
#[derive(Debug)]
pub struct Session {
    context: Context,
    names: Names,
    interrupt: Interrupt,
    /// The runs so far: the one in progress, or the last (CAS-693).
    runs: u64,
    /// The user definitions made, in the order they were first made.
    records: Vec<Record>,
    /// Tests raise the interrupt after this many more statements ran.
    #[cfg(test)]
    interrupt_after: Option<usize>,
    /// When the session began, for `monotonic()` (CAS-620).
    started: Instant,
    /// The answer of the statement in progress, recorded in the history
    /// once it ran: `Null` unless it gives one.
    answer: Expr,
}

/// What one statement of a program gave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    /// The text of the statement.
    pub range: Range<usize>,
    /// Its result, if it shows one: not when `;` follows, nor for
    /// definitions, `assume`, `purge` and `Null`.
    pub result: Option<Shown>,
    /// What there is to say about it, in order: the diagnostics of the
    /// parser and of lowering by position, then those of evaluation.
    pub messages: Vec<Message>,
    /// The value `result` shows, as it was printed, for printing it again in other
    /// notations (`latex`, `export_mathml`, `print_capped`) without evaluating it again.
    /// Some exactly when `result` is.
    pub value: Option<ShownValue>,
    /// How far the statement got.
    pub progress: Progress,
}

/// A shown value, and how its balls were shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShownValue {
    /// After `power_order`, as the session printed it.
    pub expr: Expr,
    /// `Balls::Shown` at the working precision in force when it was shown;
    /// a later `Digits := …` does not change it.
    pub balls: Balls,
}

/// How far a statement of a run got.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    /// It ran, to its end or to an error of its own.
    Ran,
    /// Nothing to run: a stray message, or a statement lowering refused.
    Skipped,
    /// The interrupt stopped it; its last message is the Error "interrupted".
    Interrupted,
    /// Not run: the interrupt came before it.
    NotRun,
}

/// A user definition in force ([`Session::definitions`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Definition {
    /// The symbol's spelling in the session's names.
    pub name: String,
    pub kind: DefinitionKind,
    /// At most `MAX_DEFINITION_TEXT` = 4096 bytes, cut at a character boundary with "…":
    /// Value: `print_capped` of the value (the evaluator's notation where it does not print);
    /// Rule: the defining statement's text as the history keeps it (trimmed, without
    /// its `;`); Assumption: the fact, printed as a value is.
    pub text: String,
    /// The defining statement's bytes, in the text of the run that made it.
    pub range: Range<usize>,
    /// That run: a session counts its runs from 1, and `restart` does not reset the count.
    pub run: u64,
}

/// What a [`Definition`] defines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DefinitionKind {
    /// A symbol's own value: `x := e`, each name of `[a, b] := l`.
    Value,
    /// A delayed definition, `f(x) := e` or `f(0) := 1`, or an up-rule,
    /// listed under each of its user tags: one entry per rule.
    Rule,
    /// An `assume` fact, listed under each user symbol free in it.
    Assumption,
}

/// A definition a statement made, as the session keeps it.
#[derive(Clone, Debug)]
struct Record {
    /// The symbol it is listed under.
    symbol: Symbol,
    what: Recorded,
    range: Range<usize>,
    run: u64,
}

/// What a [`Record`] holds.
#[derive(Clone, Debug)]
enum Recorded {
    /// The symbol's value, read from the context when listed.
    Value,
    /// A rule: up (on a tag) or not, its key ([`rule_key`]) and its
    /// statement's text.
    Rule { up: bool, key: Expr, text: String },
    /// A fact, held while the context still assumes it.
    Assumption(Expr),
}

/// A result as the session shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shown {
    /// In input form, which reads back as the result.
    Input(String),
    /// In the evaluator's notation, where the language cannot write the
    /// result; a note says why.
    Evaluator(String),
}

impl Shown {
    /// The text, in either notation.
    #[must_use]
    pub fn text(&self) -> &str {
        match self {
            Shown::Input(text) | Shown::Evaluator(text) => text,
        }
    }
}

/// An error, a warning or a note about part of a program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    /// How serious it is.
    pub level: Level,
    /// The text it is about.
    pub range: Range<usize>,
    /// What it says.
    pub text: String,
    /// A replacement that fixes it, from the parser or from lowering.
    pub fix: Option<Fix>,
}

/// How serious a [`Message`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// The statement did not run, or stopped.
    Error,
    /// Evaluation went past something wrong: `1/0`.
    Warning,
    /// A remark: the product reading of `x(x + 1)`.
    Note,
}

impl Default for Session {
    fn default() -> Session {
        Session::new()
    }
}

impl Session {
    /// A session with the English names and the limits for deep evaluation
    /// ([`Limits::deep`]).
    #[must_use]
    pub fn new() -> Session {
        Session::with_names(Names::english().clone())
    }

    /// A session with the names of a locale ([`Names::with_locale`]),
    /// which its context's language hook ([`Hook`]) uses too.
    #[must_use]
    pub fn with_names(names: Names) -> Session {
        let mut context = Context::new();
        context.set_limits(Limits::deep());
        context.set_language(Some(Arc::new(Hook::new(names.clone()))));
        let interrupt = Interrupt::new();
        context.set_interrupt(interrupt.clone());
        Session {
            context,
            names,
            interrupt,
            runs: 0,
            records: Vec::new(),
            #[cfg(test)]
            interrupt_after: None,
            started: Instant::now(),
            answer: Expr::from(Symbol::NULL),
        }
    }

    /// The context, with what the statements so far defined and assumed.
    #[must_use]
    pub fn context(&self) -> &Context {
        &self.context
    }

    /// Sets the limits of evaluation, [`Limits::deep`] in a new session.
    pub fn set_limits(&mut self, limits: Limits) {
        self.context.set_limits(limits);
    }

    /// The bits balls are made with, 53 in a new session (CAS-DOC-5 §6.4):
    /// decimal literals are read at it, and balls shown and compared at it.
    #[must_use]
    pub fn working_precision(&self) -> u64 {
        self.context.working_precision()
    }

    /// Sets the working precision, for the statements run after it.
    pub fn set_working_precision(&mut self, bits: u64) {
        self.context.set_working_precision(bits);
    }

    /// The names of the language in this session.
    #[must_use]
    pub fn names(&self) -> &Names {
        &self.names
    }

    /// A handle that stops the run in progress from another thread: the
    /// statement in progress ends with the error "interrupted", and the
    /// later ones do not run. Runs never clear it; whoever holds it does
    /// ([`Interrupt::reset`]), and until then every statement of a run is
    /// [`Progress::NotRun`].
    #[must_use]
    pub fn interrupt(&self) -> Interrupt {
        self.interrupt.clone()
    }

    /// Makes `interrupt` the handle this session's runs poll (its context's too);
    /// `interrupt()` returns it from then on.
    pub fn set_interrupt(&mut self, interrupt: Interrupt) {
        self.context.set_interrupt(interrupt.clone());
        self.interrupt = interrupt;
    }

    /// The user definitions in force, in the order they were first made:
    /// values, rules and assumptions (CAS-693). A value's text is printed
    /// now, from the context.
    #[must_use = "the definitions are only listed"]
    pub fn definitions(&self) -> Vec<Definition> {
        let mut definitions = Vec::new();
        for record in &self.records {
            let (kind, text) = match &record.what {
                Recorded::Value => match self.context.value(record.symbol) {
                    Some(value) => (DefinitionKind::Value, self.definition_text(value)),
                    None => continue,
                },
                Recorded::Rule { text, .. } => (DefinitionKind::Rule, cut(text.clone())),
                Recorded::Assumption(fact) => {
                    if !self.context.assumptions().contains(fact) {
                        continue;
                    }
                    (DefinitionKind::Assumption, self.definition_text(fact))
                }
            };
            definitions.push(Definition {
                name: spelling(record.symbol).to_owned(),
                kind,
                text,
                range: record.range.clone(),
                run: record.run,
            });
        }
        definitions
    }

    /// `e` as a definition's text: in input form, or the evaluator's
    /// notation where it does not print, cut to [`MAX_DEFINITION_TEXT`].
    fn definition_text(&self, e: &Expr) -> String {
        let ordered = power_order(e, self.context.increasing_power());
        let text = print_capped(&ordered, &self.names, self.shown(), MAX_DEFINITION_PRINT)
            .unwrap_or_else(|_| e.to_string());
        cut(text)
    }

    /// How balls are shown: as the decimals they show at the working
    /// precision (D2).
    fn shown(&self) -> Balls {
        Balls::Shown {
            working_precision: self.context.working_precision(),
        }
    }

    /// Runs the statements of `text` in order, and says what each gave.
    ///
    /// Before each statement it checks the session's interrupt: once that
    /// is set, the statement and every later one are [`Progress::NotRun`],
    /// listed with their parse and lowering messages but neither run nor
    /// kept in the history. A statement the interrupt stops is
    /// [`Progress::Interrupted`]. The run never clears the interrupt.
    /// Parsing and lowering do not poll it: a flag set during them stops
    /// the run before its first statement.
    ///
    /// ```
    /// use cas_lang::Session;
    ///
    /// let mut session = Session::new();
    /// let outputs = session.run("f(x) := x^2 + 1\ny := f(3);\nf(y) - 1");
    /// let results: Vec<_> = outputs
    ///     .iter()
    ///     .map(|o| o.result.as_ref().map(|r| r.text()))
    ///     .collect();
    /// assert_eq!(results, [None, None, Some("100")]);
    /// ```
    pub fn run(&mut self, text: &str) -> Vec<Output> {
        let parse = parse(text);
        let lowered = lower(&parse, &self.names);
        let mut diagnostics: Vec<Message> = parse
            .errors()
            .iter()
            .map(|e| Message {
                level: Level::Error,
                range: e.range.clone(),
                text: e.to_string(),
                fix: e.fix.clone(),
            })
            .chain(lowered.diagnostics.iter().map(|d| Message {
                level: match d.severity {
                    Severity::Error => Level::Error,
                    Severity::Note => Level::Note,
                },
                range: d.range.clone(),
                text: d.to_string(),
                fix: d.fix.clone(),
            }))
            .collect();
        diagnostics.sort_by_key(|m| m.range.start);
        let mut diagnostics = diagnostics.into_iter().peekable();
        let mut statements = lowered.statements.iter().peekable();
        let mut outputs = Vec::new();
        self.runs += 1;
        let mut stopped = false;
        for node in parse.syntax().children() {
            let range =
                usize::from(node.text_range().start())..usize::from(node.text_range().end());
            // Once set, the flag stops the rest of the run, even if it is
            // cleared meanwhile.
            stopped = stopped || self.interrupt.is_interrupted();
            let mut output = Output {
                range: range.clone(),
                result: None,
                messages: Vec::new(),
                value: None,
                progress: if stopped {
                    Progress::NotRun
                } else {
                    Progress::Skipped
                },
            };
            // A diagnostic before this statement, past the last one, is its own.
            while let Some(d) = diagnostics.next_if(|d| d.range.start < range.start) {
                outputs.push(stray(d));
            }
            // So is one past its text before the next significant token, or at
            // the end of the text: `z := 1 +` at the end is one statement with
            // its error (CAS-718).
            let mut gap = range.end;
            let mut next = node.next_sibling_or_token();
            while let Some(NodeOrToken::Token(t)) = &next
                && (t.kind().is_trivia() || t.kind() == SyntaxKind::Newline)
            {
                gap = usize::from(t.text_range().end());
                next = t.next_sibling_or_token();
            }
            let last = next.is_none();
            while let Some(d) =
                diagnostics.next_if(|d| d.range.start < gap || last && d.range.start == gap)
            {
                output.messages.push(d);
            }
            if let Some(statement) = statements.next_if(|s| {
                range.start <= s.spans.range().start && s.spans.range().end <= range.end
            }) && !stopped
            {
                // Its decimals are made balls now, at the precision in force
                // (CAS-148).
                let statement = Statement {
                    expr: decimal_balls(&statement.expr, self.context.working_precision()),
                    quiet: statement.quiet,
                    spans: statement.spans.clone(),
                };
                // The history keeps its text, without the trailing `;`.
                let input = text[range.clone()].trim();
                let input = input.strip_suffix(';').unwrap_or(input).trim_end();
                self.answer = Expr::from(Symbol::NULL);
                self.execute(&statement, input, &mut output);
                let answer = std::mem::replace(&mut self.answer, Expr::from(Symbol::NULL));
                self.context.record(input, answer);
                let interrupted = EvalError::Interrupted.to_string();
                output.progress = if self.interrupt.is_interrupted()
                    && output
                        .messages
                        .last()
                        .is_some_and(|m| m.level == Level::Error && m.text == interrupted)
                {
                    Progress::Interrupted
                } else {
                    Progress::Ran
                };
                #[cfg(test)]
                self.count_down_interrupt();
            }
            outputs.push(output);
        }
        for d in diagnostics {
            outputs.push(stray(d));
        }
        outputs
    }

    /// Raises the interrupt once `interrupt_after` statements more ran.
    #[cfg(test)]
    fn count_down_interrupt(&mut self) {
        match self.interrupt_after {
            Some(1) => {
                self.interrupt.interrupt();
                self.interrupt_after = None;
            }
            Some(n) => self.interrupt_after = Some(n.saturating_sub(1)),
            None => {}
        }
    }

    /// Runs one statement, `input` its text as the history keeps it.
    fn execute(&mut self, statement: &Statement, input: &str, out: &mut Output) {
        let e = &statement.expr;
        if e.as_symbol() == Some(Symbol::RESTART) {
            return self.restart(statement, out);
        }
        match (e.head().and_then(Expr::as_symbol), e.args()) {
            (Some(Symbol::SET), [target, _]) => self.assign(statement, target, out),
            (Some(Symbol::SET_DELAYED), [lhs, rhs]) => {
                let result = self.context.define_delayed(lhs, rhs);
                if defined(statement.spans.range(), result, out) {
                    if let Some(owner) = owner(lhs) {
                        self.record_rule(owner, false, rule_key(lhs, rhs), input, out);
                    }
                }
            }
            (Some(Symbol::UP_SET_DELAYED), [lhs, rhs]) => {
                for tag in tags(lhs) {
                    let result = self.context.define_up_delayed(tag, lhs, rhs);
                    if !defined(statement.spans.range(), result, out) {
                        break;
                    }
                    self.record_rule(tag, true, rule_key(lhs, rhs), input, out);
                }
            }
            // `all_trig_solutions(v)`, `with_sqrt(v)`: giac's form of
            // setting them (CAS-545), and of phase 1.6's (CAS-617, CAS-618).
            (Some(s), [_]) if is_setting(s) => {
                if let Some(value) = self.evaluate(statement, &[1], out) {
                    self.set(statement, s, &value, &[1], out);
                }
            }
            // `name()` reads a setting: the head alone would evaluate to
            // its value before a native could see the call.
            (Some(s), []) if is_setting(s) => {
                if let Ok(value) = self.context.eval(&Expr::from(s)) {
                    self.give(statement, value, out);
                }
            }
            (Some(Symbol::CAS_SETUP), [_, ..]) => self.cas_setup(statement, out),
            (Some(Symbol::ASSUME), facts) => {
                for fact in facts {
                    self.context = self.context.assuming(fact.clone());
                    self.record_assumption(fact, out);
                }
            }
            // giac's `addtable(kind, f(x), F(s), x, s)` (CAS-641): the pair
            // goes in the context, the answer 1.
            (Some(Symbol::ADD_TABLE), [kind, f, image, x, s])
                if matches!(
                    kind.as_symbol(),
                    Some(Symbol::LAPLACE_TRANSFORM | Symbol::FOURIER_TRANSFORM)
                ) && [x, s]
                    .iter()
                    .all(|v| v.as_symbol().is_some_and(|v| !v.is_builtin())) =>
            {
                let kind = kind.as_symbol().expect("a transform");
                let (f, image) = (f.clone(), image.clone());
                self.context
                    .add_transform(kind, f, image, x.clone(), s.clone());
                self.give(statement, Expr::from(1), out);
            }
            (Some(Symbol::CLEAR), names) => {
                for s in names.iter().filter_map(Expr::as_symbol) {
                    self.purge(statement, s, out);
                }
            }
            // Xcas's session commands (CAS-619, CAS-620).
            (Some(Symbol::RESTART), []) => self.restart(statement, out),
            (Some(Symbol::REMOVE_ALL_VARIABLES), []) => {
                let names = self.user_names();
                for &s in &names {
                    self.purge(statement, s, out);
                }
                self.give(statement, list(&names), out);
            }
            (Some(Symbol::REMOVE_A_TO_Z), []) => {
                for s in self.user_names() {
                    if matches!(spelling(s).as_bytes(), [c] if c.is_ascii_lowercase() && !matches!(c, b'e' | b'i'))
                    {
                        self.purge(statement, s, out);
                    }
                }
            }
            (Some(Symbol::VARIABLES), []) => {
                let names = self.user_names();
                self.give(statement, list(&names), out);
            }
            (Some(Symbol::TIME), [_]) => {
                let start = Instant::now();
                if self.evaluate(statement, &[1], out).is_some() {
                    let seconds = Self::seconds(start.elapsed().as_secs_f64());
                    self.give(statement, seconds, out);
                }
            }
            (Some(Symbol::MONOTONIC), []) => {
                let seconds = Self::seconds(self.started.elapsed().as_secs_f64());
                self.give(statement, seconds, out);
            }
            _ => self.expression(statement, out),
        }
    }

    /// `restart`: the context made anew ([`Context::restarted`]), and the
    /// user names it had as the answer.
    fn restart(&mut self, statement: &Statement, out: &mut Output) {
        let names = self.user_names();
        self.context = self.context.restarted();
        self.records.clear();
        self.give(statement, list(&names), out);
    }

    /// `purge(s)`: `s` cleared, and the assumptions on it forgotten; its
    /// records dropped, and those of the facts forgotten.
    fn purge(&mut self, statement: &Statement, s: Symbol, out: &mut Output) {
        match self.context.clear(s) {
            Ok(()) => {
                self.context = self.context.forgetting(s);
                let assumptions = self.context.assumptions();
                self.records.retain(|r| {
                    r.symbol != s
                        && match &r.what {
                            Recorded::Assumption(fact) => assumptions.contains(fact),
                            _ => true,
                        }
                });
            }
            Err(e) => out
                .messages
                .push(error(statement.spans.range(), e.to_string())),
        }
    }

    /// Records the fact `fact` that its statement assumed, under each user
    /// symbol free in it.
    fn record_assumption(&mut self, fact: &Expr, out: &Output) {
        for s in fact.symbols() {
            if !s.is_builtin() {
                self.records.push(Record {
                    symbol: s,
                    what: Recorded::Assumption(fact.clone()),
                    range: out.range.clone(),
                    run: self.runs,
                });
            }
        }
    }

    /// Records a rule of `owner` that its statement, `input`, made: in place
    /// of an earlier one with the same key, as cas-core replaces it.
    fn record_rule(&mut self, owner: Symbol, up: bool, key: Expr, input: &str, out: &Output) {
        let earlier = self.records.iter().position(|r| {
            r.symbol == owner
                && matches!(&r.what, Recorded::Rule { up: u, key: k, .. } if *u == up && *k == key)
        });
        let record = Record {
            symbol: owner,
            what: Recorded::Rule {
                up,
                key,
                text: input.to_owned(),
            },
            range: out.range.clone(),
            run: self.runs,
        };
        match earlier.map(|i| &mut self.records[i]) {
            Some(earlier) => *earlier = record,
            None => self.records.push(record),
        }
    }

    /// The user names of the context, by spelling, as giac's `VARS()`
    /// orders them.
    fn user_names(&self) -> Vec<Symbol> {
        let mut names = self.context.user_symbols();
        names.sort_by(|&a, &b| spelling(a).cmp(spelling(b)));
        names
    }

    /// `seconds` as a decimal, the exact ball of the double, shown at the
    /// working precision.
    fn seconds(seconds: f64) -> Expr {
        Float::from_f64(seconds).map_or_else(|| Expr::from(0), |f| Expr::from(Ball::exact(f)))
    }

    /// The answer of a statement: recorded in the history, and shown
    /// unless `;` follows it.
    fn give(&mut self, statement: &Statement, value: Expr, out: &mut Output) {
        if !statement.quiet {
            self.show(&value, statement.spans.range(), out);
        }
        self.answer = value;
    }

    /// An expression statement: its value, through the `autosimplify`
    /// command when one is set, then `N` when `approx_mode` is 1
    /// (CAS-617).
    fn expression(&mut self, statement: &Statement, out: &mut Output) {
        let Some(mut value) = self.evaluate(statement, &[], out) else {
            return;
        };
        let mut commands = Vec::new();
        commands.extend(self.context.autosimplify().cloned());
        if self.context.approx_mode() {
            commands.push(Expr::from(Symbol::N));
        }
        for command in commands {
            match self.context.eval(&Expr::apply(&command, &[value])) {
                Ok(next) => value = next,
                Err(e) => {
                    out.messages
                        .push(error(statement.spans.range(), e.to_string()));
                    return;
                }
            }
        }
        self.give(statement, value, out);
    }

    /// `cas_setup(l)`, giac's (prog.cc): `l` a list of at least 7 elements,
    /// or as many arguments, sets the settings at giac's positions 0 to 10
    /// and is the answer; others are left to evaluation, where they stay.
    fn cas_setup(&mut self, statement: &Statement, out: &mut Output) {
        let args = statement.expr.args();
        let elements = if let [_] = args {
            let Some(value) = self.evaluate(statement, &[1], out) else {
                return;
            };
            if !has_head(&value, Symbol::LIST) || value.args().len() < 7 {
                return self.expression(statement, out);
            }
            value
        } else if args.len() >= 7 {
            let mut values = Vec::with_capacity(args.len());
            for i in 1..=args.len() {
                let Some(value) = self.evaluate(statement, &[i], out) else {
                    return;
                };
                values.push(value);
            }
            Expr::call(Symbol::LIST, values)
        } else {
            return self.expression(statement, out);
        };
        let mut context = self.context.clone();
        for (&s, element) in CAS_SETUP.iter().zip(elements.args()) {
            let value = match s {
                Symbol::NULL => continue,
                Symbol::EPSILON if has_head(element, Symbol::LIST) => match element.args() {
                    [first, ..] => first,
                    [] => continue,
                },
                Symbol::EVAL_LEVEL => match element.args() {
                    [_, _, _, level, ..] if has_head(element, Symbol::LIST) => level,
                    _ => continue,
                },
                _ => element,
            };
            match changed(&context, &self.names, s, value) {
                Ok((next, _)) => context = next,
                Err(message) => {
                    out.messages.push(error(statement.spans.range(), message));
                    return;
                }
            }
        }
        self.context = context;
        self.give(statement, elements, out);
    }

    /// `name := v` or `name(v)` for a setting `s` (`Digits`, CAS-151; the
    /// flags of CAS-545; phase 1.6's, CAS-617, CAS-618): the context
    /// changed for the statements after it, and the answer shown; a value
    /// the setting does not take is an error at `path`, and nothing is set.
    fn set(
        &mut self,
        statement: &Statement,
        s: Symbol,
        value: &Expr,
        path: &[usize],
        out: &mut Output,
    ) {
        match changed(&self.context, &self.names, s, value) {
            Ok((context, answer)) => {
                self.context = context;
                self.give(statement, answer, out);
            }
            Err(message) => out
                .messages
                .push(error(statement.spans.find(path), message)),
        }
    }

    /// `Set[target, value]`: the value evaluated once, then assigned to a
    /// name, or element by element to a list of names.
    fn assign(&mut self, statement: &Statement, target: &Expr, out: &mut Output) {
        let Some(value) = self.evaluate(statement, &[2], out) else {
            return;
        };
        if let Some(s) = target
            .as_symbol()
            .filter(|&s| s == Symbol::DIGITS || is_setting(s))
        {
            self.set(statement, s, &value, &[2], out);
            return;
        }
        let spans = &statement.spans;
        if let View::Symbol(s) = target.view() {
            if has_head(&statement.expr.args()[1], Symbol::REPLACE_AT)
                && has_head(&value, Symbol::REPLACE_AT)
            {
                let message = format!(
                    "{} is not a list, or the index is neither an integer nor a slice",
                    spelling(s)
                );
                out.messages.push(error(spans.find(&[1]), message));
                return;
            }
            if !self.assign_one(s, &value, spans.find(&[1]), out) {
                return;
            }
        } else {
            let names = target.args();
            let fits = has_head(&value, Symbol::LIST) && value.args().len() == names.len();
            if !fits {
                let message = format!("this is not a list of {} elements", names.len());
                out.messages.push(error(spans.find(&[2]), message));
                return;
            }
            for (i, (name, element)) in names.iter().zip(value.args()).enumerate() {
                let Some(s) = name.as_symbol() else {
                    continue;
                };
                if !self.assign_one(s, element, spans.find(&[1, i + 1]), out) {
                    return;
                }
            }
        }
        self.give(statement, value, out);
    }

    /// `s := value`, unless `value` refers to `s` while `s` has no value:
    /// evaluating it would not end (giac's "recursive definition").
    fn assign_one(
        &mut self,
        s: Symbol,
        value: &Expr,
        range: Range<usize>,
        out: &mut Output,
    ) -> bool {
        let symbol = Expr::from(s);
        if self.context.value(s).is_none() && !value.free_of(&symbol) {
            out.messages.push(error(
                range,
                format!(
                    "recursive definition: the value refers to {}, which has no value",
                    spelling(s)
                ),
            ));
            return false;
        }
        let result = self.context.define(&symbol, value);
        if !defined(range, result, out) {
            return false;
        }
        let record = Record {
            symbol: s,
            what: Recorded::Value,
            range: out.range.clone(),
            run: self.runs,
        };
        match self
            .records
            .iter_mut()
            .find(|r| r.symbol == s && matches!(r.what, Recorded::Value))
        {
            Some(earlier) => *earlier = record,
            None => self.records.push(record),
        }
        true
    }

    /// Evaluates the part of `statement` at `path`, with its warnings; on an
    /// error, says where it comes from.
    fn evaluate(&self, statement: &Statement, path: &[usize], out: &mut Output) -> Option<Expr> {
        let e = statement.expr.part(path)?;
        let (result, report) = self.context.eval_with(e, &EvalOptions::default());
        let range = statement.spans.find(path);
        for w in &report.warnings {
            out.messages.push(Message {
                level: if w.is_note() {
                    Level::Note
                } else {
                    Level::Warning
                },
                range: range.clone(),
                text: w.message(|e| self.written(e)),
                fix: None,
            });
        }
        match result {
            Ok(value) => Some(value),
            Err(e) => {
                let mut at = path.to_vec();
                if e != EvalError::Interrupted {
                    at.extend(self.failing(statement.expr.part(path)?, e));
                }
                out.messages
                    .push(error(statement.spans.find(&at), e.to_string()));
                None
            }
        }
    }

    /// The path in `e` to the smallest part whose own evaluation fails with
    /// `error`: down through the parts that are evaluated, while one of them
    /// fails alone. Those that evaluate are stamped, so trying them again is
    /// cheap.
    fn failing(&self, e: &Expr, error: EvalError) -> Vec<usize> {
        let mut path = Vec::new();
        let mut current = e.clone();
        'down: while let View::Apply { head, args } = current.view() {
            if self.context.eval(head) == Err(error) {
                path.push(0);
                current = head.clone();
                continue;
            }
            let attributes = head
                .as_symbol()
                .map_or(Attributes::NONE, |s| self.context.attributes(s));
            for (i, a) in args.iter().enumerate() {
                let held = if i == 0 {
                    Attributes::HOLD_FIRST
                } else {
                    Attributes::HOLD_REST
                };
                if !attributes.contains(held) && self.context.eval(a) == Err(error) {
                    path.push(i + 1);
                    current = a.clone();
                    continue 'down;
                }
            }
            break;
        }
        path
    }

    /// `e` for a message: in input form, or in the evaluator's notation
    /// where the language cannot write it; a large one by its head.
    fn written(&self, e: &Expr) -> String {
        if e.size() > MAX_WRITTEN {
            return match e.head() {
                Some(head) if head.size() <= MAX_WRITTEN => format!("{}(…)", self.written(head)),
                _ => "…".to_owned(),
            };
        }
        self.text(e).unwrap_or_else(|_| e.to_string())
    }

    /// `e` in input form, its sums of powers of one symbol in the order of
    /// the context's `increasing_power` ([`power_order`], CAS-618).
    fn text(&self, e: &Expr) -> Result<String, PrintError> {
        let ordered = power_order(e, self.context.increasing_power());
        print_with(&ordered, &self.names, self.shown())
    }

    /// The result of a statement in input form; nothing for `Null`, and the
    /// evaluator's notation, with a note, for what the language cannot
    /// write.
    fn show(&self, value: &Expr, range: Range<usize>, out: &mut Output) {
        if value.as_symbol() == Some(Symbol::NULL) {
            return;
        }
        let ordered = power_order(value, self.context.increasing_power());
        out.value = Some(ShownValue {
            expr: ordered.clone().into_owned(),
            balls: self.shown(),
        });
        match print_with(&ordered, &self.names, self.shown()) {
            Ok(text) => out.result = Some(Shown::Input(text)),
            Err(e) => {
                out.result = Some(Shown::Evaluator(value.to_string()));
                out.messages.push(Message {
                    level: Level::Note,
                    range,
                    text: format!("shown in the evaluator's notation: {e}"),
                    fix: None,
                });
            }
        }
    }
}

/// The user names an up-rule attaches to: those at level 1 of `lhs`, as
/// arguments or heads of arguments (CAS-DOC-4 §5.2).
fn tags(lhs: &Expr) -> Vec<Symbol> {
    let mut tags: Vec<Symbol> = Vec::new();
    for arg in lhs.args() {
        let symbol = match arg.view() {
            View::Symbol(s) => Some(s),
            View::Apply { head, .. } => head.as_symbol(),
            _ => None,
        };
        if let Some(s) = symbol.filter(|s| !s.is_builtin()) {
            if !tags.contains(&s) {
                tags.push(s);
            }
        }
    }
    tags
}

/// The symbol a rule of `lhs` attaches to, as cas-core's: `f` for `f(…)`,
/// `f(…)(…)` and `f(…) when c`.
fn owner(lhs: &Expr) -> Option<Symbol> {
    let mut e = lhs;
    loop {
        match e.view() {
            View::Symbol(s) => return Some(s),
            View::Apply { head, args } => {
                e = match (head.as_symbol(), args) {
                    (Some(Symbol::CONDITION | Symbol::HOLD_PATTERN), [inner, ..]) => inner,
                    _ => head,
                };
            }
            _ => return None,
        }
    }
}

/// The key cas-core files a rule `lhs := rhs` under (rules.rs `key`): its
/// pattern variables renamed `Slot[i]` by first occurrence, with the test of
/// a `Condition` right-hand side; an exact left-hand side alone. Two rules
/// of a symbol with equal keys are one, the later replacing the earlier.
/// This matches cas-core's key for left-hand sides that evaluation leaves
/// unchanged: cas-core keys the normalised one.
fn rule_key(lhs: &Expr, rhs: &Expr) -> Expr {
    if !lhs.has_pattern() {
        return lhs.clone();
    }
    let mut variables: Vec<Symbol> = Vec::new();
    for part in lhs.pre_order() {
        if let (Some(Symbol::PATTERN), [x, _]) =
            (part.head().and_then(Expr::as_symbol), part.args())
        {
            if let Some(x) = x.as_symbol() {
                if !variables.contains(&x) {
                    variables.push(x);
                }
            }
        }
    }
    let slots: Vec<(Expr, Expr)> = variables
        .iter()
        .zip(1i64..)
        .map(|(&x, i)| {
            (
                Expr::from(x),
                Expr::apply(&Symbol::SLOT.into(), &[i.into()]),
            )
        })
        .collect();
    let lhs = rename(lhs, &slots);
    match rhs.view() {
        View::Apply {
            head,
            args: [_, test],
        } if head.as_symbol() == Some(Symbol::CONDITION) => {
            Expr::apply(head, &[lhs, test.substitute(&slots)])
        }
        _ => lhs,
    }
}

/// `e` with the variables of its patterns renamed by `slots`, and those in
/// their tests: a literal symbol that shares a variable's name keeps it.
fn rename(e: &Expr, slots: &[(Expr, Expr)]) -> Expr {
    e.replace(|part| {
        if !part.has_pattern() {
            return Some(part.clone());
        }
        let View::Apply { head, args } = part.view() else {
            return Some(part.clone());
        };
        match (head.as_symbol(), args) {
            (Some(Symbol::PATTERN), [x, p]) => {
                let x = slots
                    .iter()
                    .find(|(v, _)| v == x)
                    .map_or_else(|| x.clone(), |(_, slot)| slot.clone());
                Some(Expr::apply(head, &[x, rename(p, slots)]))
            }
            (Some(Symbol::CONDITION), [p, test]) => Some(Expr::apply(
                head,
                &[rename(p, slots), test.substitute(slots)],
            )),
            _ => None,
        }
    })
}

/// `text` cut to [`MAX_DEFINITION_TEXT`] bytes at a character boundary,
/// "…" included, when it is longer.
fn cut(mut text: String) -> String {
    if text.len() > MAX_DEFINITION_TEXT {
        let mut end = MAX_DEFINITION_TEXT - '…'.len_utf8();
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
        text.push('…');
    }
    text
}

/// The output of a diagnostic outside the statements.
fn stray(d: Message) -> Output {
    Output {
        range: d.range.clone(),
        result: None,
        messages: vec![d],
        value: None,
        progress: Progress::Skipped,
    }
}

/// Reports a refused definition, about the text `range`; whether it was
/// made.
fn defined(range: Range<usize>, result: Result<(), DefineError>, out: &mut Output) -> bool {
    match result {
        Ok(()) => true,
        Err(e) => {
            out.messages.push(error(range, e.to_string()));
            false
        }
    }
}

/// Whether `s` is a setting giac sets by its call `s(v)` and reads by `s()`:
/// `all_trig_solutions`, `with_sqrt` (CAS-545) and phase 1.6's (CAS-617,
/// CAS-618).
fn is_setting(s: Symbol) -> bool {
    matches!(
        s,
        Symbol::ALL_TRIG_SOLUTIONS
            | Symbol::WITH_SQRT
            | Symbol::APPROX_MODE
            | Symbol::COMPLEX_MODE
            | Symbol::COMPLEX_VARIABLES
            | Symbol::ANGLE_RADIAN
            | Symbol::KEEP_ALGEXT
            | Symbol::INCREASING_POWER
            | Symbol::EPSILON
            | Symbol::EVAL_LEVEL
            | Symbol::AUTO_SIMPLIFY
            | Symbol::RUR_CERTIFY
            | Symbol::GBASIS_MAX_PAIRS
            | Symbol::GBASIS_SIMULT_PRIMES
    )
}

/// `context` with the setting `s` set from `value`, and the answer of
/// setting it: `value` itself, but `autosimplify`'s 1, and giac's answers
/// of `rur_certify` (the stored value, or `-n` for `n < 0`, unset) and of
/// `gbasis_max_pairs`, `gbasis_simult_primes` (the old value; solve.cc,
/// giac 2.0.0.21). An error message for a value `s` does not take.
fn changed(
    context: &Context,
    names: &Names,
    s: Symbol,
    value: &Expr,
) -> Result<(Context, Expr), String> {
    let name = names
        .spelling(&Target::Builtin(s))
        .unwrap_or_else(|| spelling(s));
    let mut context = context.clone();
    let flag = || match (value.as_i64(), value.as_symbol()) {
        (Some(0), _) | (_, Some(Symbol::FALSE)) => Ok(false),
        (Some(1), _) | (_, Some(Symbol::TRUE)) => Ok(true),
        _ => Err(format!("{name} takes 0 or 1, false or true")),
    };
    let integer = || {
        value
            .as_i64()
            .ok_or_else(|| format!("{name} takes an integer"))
    };
    let mut answer = value.clone();
    match s {
        Symbol::DIGITS => {
            let number_bits = context.limits().number_bits;
            let bits = value
                .as_i64()
                .and_then(|n| u64::try_from(n).ok())
                .filter(|&n| n >= 1)
                .map(cas_core::digits_bits)
                .filter(|&bits| bits <= number_bits)
                .ok_or_else(|| {
                    format!(
                        "Digits takes a positive integer, up to {}: the decimal digits balls are made and shown with",
                        cas_core::shown_digits(number_bits)
                    )
                })?;
            context.set_working_precision(bits);
        }
        Symbol::ALL_TRIG_SOLUTIONS => context.set_all_trig_solutions(flag()?),
        Symbol::WITH_SQRT => context.set_with_sqrt(flag()?),
        Symbol::APPROX_MODE => context.set_approx_mode(flag()?),
        Symbol::COMPLEX_MODE => context.set_complex_mode(flag()?),
        Symbol::COMPLEX_VARIABLES => context.set_complex_variables(flag()?),
        Symbol::KEEP_ALGEXT => context.set_keep_algext(flag()?),
        Symbol::INCREASING_POWER => context.set_increasing_power(flag()?),
        Symbol::ANGLE_RADIAN => context.set_angle(match value.as_i64() {
            Some(0) => Angle::Degree,
            Some(1) => Angle::Radian,
            Some(2) => Angle::Grad,
            _ => return Err(format!("{name} takes 0, 1 or 2: degrees, radians or grads")),
        }),
        Symbol::EPSILON => {
            let x = match value.view() {
                View::Ball(b) => Some(b.mid().to_f64()),
                _ => value
                    .to_rational()
                    .map(|q| Ball::from_rational(&q, 64).mid().to_f64()),
            };
            match x {
                Some(x) if x.is_finite() && x > 0.0 => context.set_epsilon(x),
                _ => return Err(format!("{name} takes a positive number")),
            }
        }
        Symbol::EVAL_LEVEL => match value.as_i64().and_then(|n| u64::try_from(n).ok()) {
            Some(n) if n >= 1 => context.set_eval_level(n),
            _ => return Err(format!("{name} takes a positive integer")),
        },
        Symbol::AUTO_SIMPLIFY => {
            context.set_autosimplify(match (value.as_i64(), value.as_symbol()) {
                (Some(0), _) => None,
                (Some(1), _) => Some(Expr::from(Symbol::REGROUP)),
                (Some(2), _) => Some(Expr::from(Symbol::SIMPLIFY)),
                (_, Some(command)) => Some(Expr::from(command)),
                _ => return Err(format!("{name} takes 0, 1, 2 or the name of a command")),
            });
            answer = Expr::from(1);
        }
        // solve.cc:8684: n ≥ 0 stores n - 1, n < 0 answers -n.
        Symbol::RUR_CERTIFY => {
            let n = integer()?;
            if n >= 0 {
                context.set_rur_certify(n - 1);
                answer = Expr::from(n - 1);
            } else {
                answer = Expr::from(n.saturating_neg());
            }
        }
        // solve.cc:9274.
        Symbol::GBASIS_MAX_PAIRS => {
            let n = integer()?;
            answer = Expr::from(context.gbasis_max_pairs());
            context.set_gbasis_max_pairs(if n < 256 { 1 << 30 } else { n });
        }
        // solve.cc:9289.
        Symbol::GBASIS_SIMULT_PRIMES => {
            let n = integer()?;
            answer = Expr::from(context.gbasis_simult_primes());
            context.set_gbasis_simult_primes(n.max(1));
        }
        _ => return Err(format!("{name} is not a setting")),
    }
    Ok((context, answer))
}

/// The list of `names`.
fn list(names: &[Symbol]) -> Expr {
    Expr::call(Symbol::LIST, names.iter().map(|&s| Expr::from(s)))
}

fn has_head(e: &Expr, s: Symbol) -> bool {
    e.head().and_then(Expr::as_symbol) == Some(s)
}

/// How the user writes the name of `s`.
fn spelling(s: Symbol) -> &'static str {
    unescape_name(s.name())
}

fn error(range: Range<usize>, text: String) -> Message {
    Message {
        level: Level::Error,
        range,
        text,
        fix: None,
    }
}

#[cfg(test)]
mod tests;
