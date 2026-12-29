//! Differential fuzzing: generate cases, run every driver on them, and fail
//! on the first difference in canonical outcome.
//!
//! Case `index` of a run with `seed` depends on those two numbers and the
//! case roots alone, so a failure replays with `--seed S --start I --cases 1`.
//! For Iris 0.1 each case runs five requests: parse, read, catalog as JSON
//! and as dzn, and dzn. For Iris 1.0 read_all takes the place of the dzn
//! catalog. Outcomes compare as the conformance runner compares them: 0.1
//! errors by code, location and record path, 1.0 errors by every member except
//! the message (which counts for a failed check), data by canonical value. Any
//! difference, and any status that is neither success nor a language error, is
//! a failure, unless one of the `rules` for the open questions of Iris 1.0
//! excuses it. A 1.0 reader that stops at a maximum of its own, of work or of
//! nesting, says nothing about the case; such requests count apart from the
//! compared ones. The tool then reduces a failing case and writes it in the
//! conformance case layout, without an expectation, which the conformance
//! process chooses.

mod generate;
mod generate_1_0;
mod mutate;
mod mutate_1_0;
mod reduce;
mod rng;
mod rules;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::canonical::{Outcome, OutcomeKind};
use crate::case::{Case, Operation, OutputFormat, Selector};
use crate::driver::{DriverCommand, DriverFailure, DriverServer};
use mutate::Seed;
use rng::Rng;
use rules::Rule;

#[derive(Debug)]
pub struct Options {
    /// Driver commands
    pub drivers: Vec<String>,
    /// Commands of drivers that answer many requests in one process, after
    /// `drivers`; at least two commands in all
    pub servers: Vec<String>,
    pub seed: u64,
    /// Index of the first case
    pub start: u64,
    pub limit: Limit,
    pub jobs: usize,
    /// Limit for one driver request
    pub timeout: Duration,
    /// Directory for the reproducer of a failure
    pub keep: Option<PathBuf>,
    pub version: String,
    /// Conformance case roots that seed the `mutate` strategy
    pub roots: Vec<PathBuf>,
}

/// When a run stops: after a number of cases, or once a duration has passed.
#[derive(Clone, Copy, Debug)]
pub enum Limit {
    Cases(u64),
    Duration(Duration),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Strategy {
    Generate,
    Mutate,
}

impl Strategy {
    fn label(self) -> &'static str {
        match self {
            Self::Generate => "generate",
            Self::Mutate => "mutate",
        }
    }
}

/// A reader spec, its input, its parameters as a JSON object and, for Iris
/// 1.0, its library declarations and the selector of its reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeneratedCase {
    pub strategy: Strategy,
    pub spec: Vec<u8>,
    pub input: Vec<u8>,
    pub params: Option<String>,
    /// Portable library declarations, in registration order
    pub libraries: Vec<Vec<u8>>,
    pub selector: Option<Selector>,
}

/// Generate case `index` of a run with `seed` with the `generate` strategy.
pub fn generate(seed: u64, index: u64) -> GeneratedCase {
    let generated = generate::generate(Rng::for_case(seed, index));
    GeneratedCase {
        strategy: Strategy::Generate,
        spec: generated.spec.into_bytes(),
        input: generated.input,
        params: generated.params,
        libraries: Vec::new(),
        selector: None,
    }
}

/// Generate Iris 1.0 case `index` of a run with `seed` with the `generate`
/// strategy, before any perturbation: a reader spec that is valid but for rare
/// slips and an input that it reads but for rare faults.
pub fn generate_1_0(seed: u64, index: u64) -> GeneratedCase {
    generate_1_0::generate(&mut Rng::for_case(seed, index))
}

/// Case `index` of a run with `seed`: generated, or a mutated seed when there
/// are seeds and the case's generator chooses one.
fn case_for(version: &str, seed: u64, index: u64, seeds: &[Seed]) -> GeneratedCase {
    let mut rng = Rng::for_case(seed, index);
    if version == "1.0" {
        if !seeds.is_empty() && rng.chance(50) {
            return mutate_1_0::mutate(&mut rng, seeds);
        }
        let case = generate_1_0::generate(&mut rng);
        return mutate_1_0::perturb(&mut rng, case);
    }
    if seeds.is_empty() || rng.chance(50) {
        return generate(seed, index);
    }
    mutate::mutate(&mut rng, seeds)
}

/// One driver request of a case.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Request {
    Parse,
    Read,
    ReadAll,
    Catalog,
    CatalogDzn,
    Dzn,
}

impl Request {
    /// The requests of each case, parse first.
    fn all(version: &str) -> [Self; 5] {
        // Iris 1.0 gives catalog data no dzn form, and 0.1 has no read_all.
        if version == "1.0" {
            [
                Self::Parse,
                Self::Read,
                Self::ReadAll,
                Self::Catalog,
                Self::Dzn,
            ]
        } else {
            [
                Self::Parse,
                Self::Read,
                Self::Catalog,
                Self::CatalogDzn,
                Self::Dzn,
            ]
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Parse => "parse",
            Self::Read => "read",
            Self::ReadAll => "read_all",
            Self::Catalog => "catalog",
            Self::CatalogDzn => "catalog-dzn",
            Self::Dzn => "dzn",
        }
    }

    fn operation(self) -> Operation {
        match self {
            Self::Parse => Operation::Parse,
            Self::Read => Operation::Read,
            Self::ReadAll => Operation::ReadAll,
            Self::Catalog | Self::CatalogDzn => Operation::Catalog,
            Self::Dzn => Operation::Dzn,
        }
    }

    fn output(self) -> OutputFormat {
        match self {
            Self::CatalogDzn | Self::Dzn => OutputFormat::Dzn,
            _ => OutputFormat::Json,
        }
    }

    /// Whether the request selects an instance.
    fn selects(self) -> bool {
        matches!(self, Self::Read | Self::Dzn)
    }
}

/// What one driver returned for one request, and its decoded outcome or
/// the reason it is a hard failure.
#[derive(Debug)]
pub struct Reply {
    pub status: String,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub outcome: Result<Outcome, String>,
    /// The request file that each span of a 1.0 error names, or null, in
    /// document order. Origin strings take no part in conformance, but all
    /// drivers get the same paths here, so two that name different files
    /// point at different texts.
    pub origins: Vec<Option<String>>,
    /// Whether the driver reported a host failure, which a resource stop is
    pub host_failure: bool,
    /// Whether the driver was killed at the time limit
    pub timed_out: bool,
}

impl Reply {
    /// What kind of answer this is, which reduction keeps: the kind of the
    /// outcome, or the error code, or why it is a hard failure.
    fn signature(&self) -> String {
        match &self.outcome {
            Ok(outcome) => outcome
                .error_code()
                .unwrap_or_else(|| kind_label(outcome.kind()))
                .into(),
            Err(error) => format!("hard failure: {error}"),
        }
    }
}

/// The first failing case of a run, with its reduced form.
#[derive(Debug)]
pub struct Disagreement {
    pub index: u64,
    pub request: Request,
    pub original: GeneratedCase,
    pub reduced: GeneratedCase,
    /// The drivers' replies to the reduced case
    pub replies: Vec<Reply>,
    /// Where the reproducer was written, with `--keep`
    pub kept: Option<PathBuf>,
}

/// Counts of what a run compared.
#[derive(Debug, Default)]
pub struct Tally {
    pub cases: u64,
    pub comparisons: u64,
    pub strategies: BTreeMap<&'static str, u64>,
    pub requests: BTreeMap<&'static str, u64>,
    pub outcomes: BTreeMap<&'static str, u64>,
    /// How many cases each rule excused a difference in
    pub excused: BTreeMap<&'static str, u64>,
    /// How many cases a driver answered in part with a resource stop
    pub stopped: u64,
}

impl Tally {
    fn add(&mut self, other: Self) {
        self.cases += other.cases;
        self.comparisons += other.comparisons;
        self.stopped += other.stopped;
        for (target, source) in [
            (&mut self.strategies, other.strategies),
            (&mut self.requests, other.requests),
            (&mut self.outcomes, other.outcomes),
            (&mut self.excused, other.excused),
        ] {
            for (label, count) in source {
                *target.entry(label).or_default() += count;
            }
        }
    }
}

#[derive(Debug)]
pub struct Report {
    pub seed: u64,
    pub tally: Tally,
    pub disagreement: Option<Disagreement>,
    /// The command that replays the failing case
    pub replay: Option<String>,
}

impl Report {
    pub fn exit_code(&self) -> u8 {
        u8::from(self.disagreement.is_some())
    }

    pub fn render(&self) -> String {
        let mut text = String::new();
        if let (Some(disagreement), Some(replay)) = (&self.disagreement, &self.replay) {
            render_disagreement(&mut text, self.seed, disagreement, replay);
        }
        let tally = &self.tally;
        writeln!(
            text,
            "Differential: seed={} cases={} comparisons={} disagreements={}",
            self.seed,
            tally.cases,
            tally.comparisons,
            u8::from(self.disagreement.is_some())
        )
        .expect("writing to String cannot fail");
        for (label, counts) in [
            ("strategies", &tally.strategies),
            ("requests", &tally.requests),
            ("outcomes", &tally.outcomes),
        ] {
            let counts: Vec<String> = counts
                .iter()
                .map(|(name, count)| format!("{name}={count}"))
                .collect();
            writeln!(text, "  {label}: {}", counts.join(" "))
                .expect("writing to String cannot fail");
        }
        if tally.stopped > 0 {
            writeln!(
                text,
                "  resource stops: cases={}, whose stopped requests compare nothing",
                tally.stopped
            )
            .expect("writing to String cannot fail");
        }
        for rule in &rules::RULES {
            if let Some(count) = tally.excused.get(rule.name) {
                writeln!(
                    text,
                    "  excused {}={count} ({:?} in docs/1.0-open-questions.md)",
                    rule.name,
                    rule.question.trim_start_matches(['#', ' '])
                )
                .expect("writing to String cannot fail");
            }
        }
        text
    }
}

fn render_disagreement(text: &mut String, seed: u64, disagreement: &Disagreement, replay: &str) {
    let mut line = |line: String| {
        text.push_str(&line);
        text.push('\n');
    };
    line(format!(
        "DISAGREEMENT seed={seed} index={} strategy={} request={}",
        disagreement.index,
        disagreement.original.strategy.label(),
        disagreement.request.label()
    ));
    for (number, reply) in disagreement.replies.iter().enumerate() {
        let outcome = match &reply.outcome {
            Ok(outcome) => format!("{outcome:?}"),
            Err(error) => format!("hard failure: {error}"),
        };
        line(format!(
            "  driver {}: {}; {outcome}",
            number + 1,
            reply.status
        ));
    }
    match &disagreement.kept {
        Some(path) => line(format!("  reproducer: {}", path.display())),
        None => {
            let reduced = &disagreement.reduced;
            line(format!(
                "  reduced spec: {:?}",
                String::from_utf8_lossy(&reduced.spec)
            ));
            line(format!(
                "  reduced input: {:?}",
                String::from_utf8_lossy(&reduced.input)
            ));
            line(format!("  params: {:?}", reduced.params));
            for library in &reduced.libraries {
                line(format!("  library: {:?}", String::from_utf8_lossy(library)));
            }
            if let Some(selector) = &reduced.selector {
                line(format!("  selector: {selector:?}"));
            }
        }
    }
    line(format!("  replay: {replay}"));
}

/// Calls of the failure predicate that reduction may spend.
const REDUCTION_BUDGET: usize = 1000;
/// The time after which reduction keeps what it has.
const REDUCTION_TIME: Duration = Duration::from_secs(300);
/// The most time a driver gets for one request while a case that hangs is
/// reduced.
const HANG_TIMEOUT: Duration = Duration::from_secs(3);

pub fn run(options: &Options) -> Result<Report, String> {
    validate(options)?;
    let drivers = commands(&options.drivers)?;
    let servers = commands(&options.servers)?;
    let panel = Panel {
        version: &options.version,
        drivers: &drivers,
        servers: &servers,
    };
    let seeds = mutate::load_seeds(&options.roots, &options.version)?;
    let session = Session {
        options,
        panel,
        seeds: &seeds,
        next: AtomicU64::new(options.start),
        stop: AtomicBool::new(false),
        started: Instant::now(),
        failure: Mutex::new(None),
    };
    let tallies: Vec<Result<Tally, String>> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..options.jobs)
            .map(|_| scope.spawn(|| session.work()))
            .collect();
        workers
            .into_iter()
            .map(|worker| worker.join().expect("a worker panicked"))
            .collect()
    });
    let mut tally = Tally::default();
    if options.version == "1.0" {
        // Count every rule, so that a rule which excuses nothing shows.
        tally.excused = rules::RULES.iter().map(|rule| (rule.name, 0)).collect();
    }
    for worker in tallies {
        tally.add(worker?);
    }
    let failure = session
        .failure
        .into_inner()
        .expect("no worker panicked holding the lock");
    let Some(failure) = failure else {
        return Ok(Report {
            seed: options.seed,
            tally,
            disagreement: None,
            replay: None,
        });
    };
    let disagreement = settle(options, panel, failure)?;
    Ok(Report {
        seed: options.seed,
        tally,
        replay: Some(replay_command(options, disagreement.index)),
        disagreement: Some(disagreement),
    })
}

fn commands(commands: &[String]) -> Result<Vec<DriverCommand>, String> {
    commands
        .iter()
        .map(|command| DriverCommand::parse(command))
        .collect()
}

fn validate(options: &Options) -> Result<(), String> {
    if !["0.1", "1.0"].contains(&options.version.as_str()) {
        return Err(format!(
            "unsupported language version {:?}; supported: 0.1, 1.0",
            options.version
        ));
    }
    if options.drivers.len() + options.servers.len() < 2 {
        return Err("differential needs at least two --driver or --server commands".into());
    }
    if options.jobs == 0 {
        return Err("jobs must be positive".into());
    }
    if options.timeout.is_zero() {
        return Err("timeout must be positive".into());
    }
    if let Some(keep) = &options.keep
        && keep.exists()
        && fs::read_dir(keep)
            .map_err(|error| format!("{}: {error}", keep.display()))?
            .next()
            .is_some()
    {
        return Err(format!(
            "{}: --keep directory must be empty",
            keep.display()
        ));
    }
    Ok(())
}

/// A failure as a worker found it, before reduction.
struct Failure {
    index: u64,
    request: Request,
    case: GeneratedCase,
}

/// The state the workers share.
struct Session<'a> {
    options: &'a Options,
    panel: Panel<'a>,
    seeds: &'a [Seed],
    next: AtomicU64,
    stop: AtomicBool,
    started: Instant,
    failure: Mutex<Option<Failure>>,
}

impl Session<'_> {
    /// Compare cases until the limit, or until a worker finds a failure.
    fn work(&self) -> Result<Tally, String> {
        let mut bench = Bench::new(self.panel)?;
        let mut tally = Tally::default();
        while !self.stop.load(Ordering::Relaxed) {
            let index = self.next.fetch_add(1, Ordering::Relaxed);
            let admitted = match self.options.limit {
                Limit::Cases(cases) => index - self.options.start < cases,
                Limit::Duration(duration) => self.started.elapsed() < duration,
            };
            if !admitted {
                break;
            }
            let case = case_for(&self.options.version, self.options.seed, index, self.seeds);
            match bench.compare(&case, self.options.timeout)? {
                Ok(compared) => {
                    tally.add(compared);
                    *tally.strategies.entry(case.strategy.label()).or_default() += 1;
                }
                Err(request) => {
                    self.stop.store(true, Ordering::Relaxed);
                    let mut failure = self.failure.lock().expect("no worker panicked");
                    // Keep the first failing index, whichever worker finds it first.
                    if failure.as_ref().is_none_or(|known| index < known.index) {
                        *failure = Some(Failure {
                            index,
                            request,
                            case,
                        });
                    }
                }
            }
        }
        Ok(tally)
    }
}

/// The drivers under comparison, in the order of their replies: first those
/// that answer one request per process.
#[derive(Clone, Copy)]
struct Panel<'a> {
    version: &'a str,
    drivers: &'a [DriverCommand],
    servers: &'a [DriverCommand],
}

/// The drivers with the request files and server processes of one worker.
struct Bench<'a> {
    panel: Panel<'a>,
    scratch: tempfile::TempDir,
    servers: Vec<DriverServer<'a>>,
}

impl<'a> Bench<'a> {
    fn new(panel: Panel<'a>) -> Result<Self, String> {
        Ok(Self {
            panel,
            scratch: tempfile::tempdir().map_err(|error| error.to_string())?,
            servers: panel.servers.iter().map(DriverServer::new).collect(),
        })
    }

    /// Run every request of `case` on every driver. Returns the tally of the
    /// agreeing case, or the first request on which the drivers fail to agree.
    /// Requests after a parse error that every driver reports are skipped, and
    /// so are those after a parse that a driver stops or that a rule excuses.
    fn compare(
        &mut self,
        case: &GeneratedCase,
        timeout: Duration,
    ) -> Result<Result<Tally, Request>, String> {
        let mut tally = Tally {
            cases: 1,
            ..Tally::default()
        };
        let mut excused = BTreeSet::new();
        for request in Request::all(self.panel.version) {
            let replies = self.ask_all(case, request, timeout)?;
            let (label, parsed) = match judge(self.panel.version, case, &replies) {
                Verdict::Agree(kind) => (kind_label(kind), kind == OutcomeKind::Parse),
                Verdict::Excused(rules) => {
                    excused.extend(rules.iter().map(|rule| rule.name));
                    ("excused", false)
                }
                Verdict::Stopped => {
                    tally.stopped = 1;
                    ("stop", false)
                }
                Verdict::Differ => return Ok(Err(request)),
            };
            if label != "stop" {
                tally.comparisons += 1;
            }
            *tally.requests.entry(request.label()).or_default() += 1;
            *tally.outcomes.entry(label).or_default() += 1;
            if request == Request::Parse && !parsed {
                break;
            }
        }
        tally.excused = excused.into_iter().map(|name| (name, 1)).collect();
        Ok(Ok(tally))
    }

    fn ask_all(
        &mut self,
        case: &GeneratedCase,
        request: Request,
        timeout: Duration,
    ) -> Result<Vec<Reply>, String> {
        let case =
            write_request(self.scratch.path(), case, request).map_err(|error| error.to_string())?;
        let version = self.panel.version;
        let mut replies: Vec<Reply> = self
            .panel
            .drivers
            .iter()
            .map(|driver| {
                let answer = driver.invoke(&case, version, timeout).map(|output| Answer {
                    code: output.status.code(),
                    status: output.status.to_string(),
                    stdout: output.stdout,
                    stderr: output.stderr,
                });
                reply(&case, version, answer)
            })
            .collect();
        replies.extend(self.servers.iter_mut().map(|server| {
            let answer = server.invoke(&case, version, timeout).map(|answer| Answer {
                code: Some(answer.status),
                status: format!("status {}", answer.status),
                stdout: answer.stdout.into_bytes(),
                stderr: answer.stderr.into_bytes(),
            });
            reply(&case, version, answer)
        }));
        Ok(replies)
    }
}

/// What a driver process or a server says to one request.
struct Answer {
    code: Option<i32>,
    status: String,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// How the replies to one request compare.
#[derive(Debug)]
enum Verdict {
    /// Every reply has this kind of outcome, and all are equal.
    Agree(OutcomeKind),
    /// Replies differ, each two as one of these rules allows.
    Excused(Vec<&'static Rule>),
    /// A driver stopped at a maximum of its own, and the others do not differ.
    Stopped,
    Differ,
}

fn judge(version: &str, case: &GeneratedCase, replies: &[Reply]) -> Verdict {
    if let Some(kind) = agreed_kind(replies) {
        return Verdict::Agree(kind);
    }
    if version != "1.0" {
        return Verdict::Differ;
    }
    let stops = |reply: &Reply| rules::stop(reply).is_some();
    // The readers share the maximum of nesting, so a stop there needs a stop
    // of the other reader too.
    let nested = |reply: &Reply| rules::stop(reply) == Some(rules::Stop::Nesting);
    let mut stopped = false;
    let mut excuses = Vec::new();
    for (index, left) in replies.iter().enumerate() {
        for right in &replies[index + 1..] {
            if agree(left, right) {
                continue;
            }
            let allowed = match (stops(left), stops(right)) {
                (true, true) => true,
                (true, false) => !nested(left) && right.outcome.is_ok(),
                (false, true) => !nested(right) && left.outcome.is_ok(),
                (false, false) => false,
            };
            if allowed {
                stopped = true;
                continue;
            }
            match rules::excuse(case, left, right) {
                Some(rule) => excuses.push(rule),
                None => return Verdict::Differ,
            }
        }
    }
    if stopped {
        Verdict::Stopped
    } else {
        Verdict::Excused(excuses)
    }
}

fn kind_label(kind: OutcomeKind) -> &'static str {
    match kind {
        OutcomeKind::Data => "data",
        OutcomeKind::Parse => "parse",
        OutcomeKind::Dzn => "dzn",
        OutcomeKind::Error => "error",
    }
}

/// The kind of outcome every reply has, when all decode and are equal.
fn agreed_kind(replies: &[Reply]) -> Option<OutcomeKind> {
    let first = replies.first()?;
    let kind = first.outcome.as_ref().ok()?.kind();
    replies[1..]
        .iter()
        .all(|reply| agree(first, reply))
        .then_some(kind)
}

/// Whether both replies decode, are equal, and name the same files.
fn agree(left: &Reply, right: &Reply) -> bool {
    matches!((&left.outcome, &right.outcome), (Ok(left), Ok(right)) if left == right)
        && same_origins(left, right)
}

/// Whether the spans of both replies name the same request files, as far as
/// both name one.
fn same_origins(left: &Reply, right: &Reply) -> bool {
    left.origins
        .iter()
        .zip(&right.origins)
        .all(|pair| !matches!(pair, (Some(left), Some(right)) if left != right))
}

/// The request file that each span in the JSON document `stdout` names, in
/// document order: the file name of an origin inside `directory`, or nothing
/// for a span that is null, so that the spans of two documents pair up.
fn origins(stdout: &[u8], directory: &Path) -> Vec<Option<String>> {
    fn collect(value: &serde_json::Value, directory: &Path, found: &mut Vec<Option<String>>) {
        match value {
            serde_json::Value::Object(members) => {
                if let Some(origin) = members.get("origin").filter(|_| members.len() == 5) {
                    let file = origin
                        .as_str()
                        .and_then(|origin| Path::new(origin).strip_prefix(directory).ok())
                        .map(|file| file.to_string_lossy().into_owned());
                    found.push(file);
                }
                for (name, member) in members {
                    if name.ends_with("_span") && member.is_null() {
                        found.push(None);
                    }
                    collect(member, directory, found);
                }
            }
            serde_json::Value::Array(elements) => {
                for element in elements {
                    collect(element, directory, found);
                }
            }
            _ => {}
        }
    }
    let mut found = Vec::new();
    if let Ok(document) = serde_json::from_slice(stdout) {
        collect(&document, directory, &mut found);
    }
    found
}

/// Write the files of `case` to `directory` and describe them as the
/// driver protocol's request. The expectation is a placeholder; the
/// drivers' outcomes are compared with each other.
fn write_request(
    directory: &Path,
    case: &GeneratedCase,
    request: Request,
) -> std::io::Result<Case> {
    let spec = directory.join("spec.bin");
    let input = directory.join("input.bin");
    fs::write(&spec, &case.spec)?;
    fs::write(&input, &case.input)?;
    let mut libraries = Vec::new();
    for (index, library) in case.libraries.iter().enumerate() {
        let path = directory.join(library_name(index));
        fs::write(&path, library)?;
        libraries.push(path);
    }
    let parse = request == Request::Parse;
    Ok(Case {
        path: directory.into(),
        display_path: "differential case".into(),
        operation: request.operation(),
        output: request.output(),
        spec,
        input: (!parse).then_some(input),
        params: case.params.clone().filter(|_| !parse),
        selector: case.selector.clone().filter(|_| request.selects()),
        libraries,
        requested_version: None,
        expected: Outcome::Parse,
        known_failures: Vec::new(),
    })
}

/// The name of the library file at `index`, as in the conformance cases.
fn library_name(index: usize) -> String {
    format!("library-{index}.iris-library")
}

fn reply(case: &Case, version: &str, answer: Result<Answer, DriverFailure>) -> Reply {
    match answer {
        Ok(answer) => {
            let outcome = match answer.code {
                Some(0) => Outcome::decode(case.success_kind(), &answer.stdout, version),
                Some(1) => Outcome::decode(OutcomeKind::Error, &answer.stdout, version),
                Some(code) => Err(format!("exit {code}")),
                None => Err("terminated by a signal".into()),
            };
            let language_error = version == "1.0" && matches!(&outcome, Ok(Outcome::DraftError(_)));
            let origins = if language_error {
                origins(&answer.stdout, &case.path)
            } else {
                Vec::new()
            };
            Reply {
                status: answer.status,
                stdout: answer.stdout,
                stderr: answer.stderr,
                outcome,
                origins,
                host_failure: answer.code == Some(3),
                timed_out: false,
            }
        }
        Err(failure) => Reply {
            timed_out: failure.message.starts_with("timeout "),
            status: failure.message.clone(),
            stdout: failure.stdout,
            stderr: failure.stderr,
            outcome: Err(failure.message),
            origins: Vec::new(),
            host_failure: false,
        },
    }
}

/// Reduce the failing case, collect the drivers' replies to the reduced
/// case, and write the reproducer when `--keep` asks for it.
fn settle(options: &Options, panel: Panel<'_>, failure: Failure) -> Result<Disagreement, String> {
    let mut bench = Bench::new(panel)?;
    let Failure {
        index,
        request,
        case: original,
    } = failure;
    let (reduced, replies) = reduced(&mut bench, &original, request, options.timeout)?;
    let mut disagreement = Disagreement {
        index,
        request,
        original,
        reduced,
        replies,
        kept: None,
    };
    if let Some(keep) = &options.keep {
        let original_replies = bench.ask_all(&disagreement.original, request, options.timeout)?;
        let title = format!(
            "Differential reproducer: seed={} index={index} request={}",
            options.seed,
            request.label()
        );
        for (directory, case, replies) in [
            ("original", &disagreement.original, &original_replies),
            ("reduced", &disagreement.reduced, &disagreement.replies),
        ] {
            let directory = keep.join(directory);
            write_reproducer(&directory, case, request, &title, options, replies)
                .map_err(|error| format!("{}: {error}", keep.display()))?;
        }
        disagreement.kept = Some(keep.clone());
    }
    Ok(disagreement)
}

/// The reduced case, with the drivers' replies to it. A case on which a driver
/// hangs is reduced under a short time limit, and the result is kept only if
/// it still fails under the full one.
fn reduced(
    bench: &mut Bench<'_>,
    original: &GeneratedCase,
    request: Request,
    timeout: Duration,
) -> Result<(GeneratedCase, Vec<Reply>), String> {
    // A candidate that fails in another way is another difference, which
    // could hide this one.
    let signatures = |replies: &[Reply]| replies.iter().map(Reply::signature).collect::<Vec<_>>();
    let first = bench.ask_all(original, request, timeout)?;
    let full = signatures(&first);
    let hangs = first.iter().any(|reply| reply.timed_out);
    let limit = if hangs {
        timeout.min(HANG_TIMEOUT)
    } else {
        timeout
    };
    let sought = if limit == timeout {
        full.clone()
    } else {
        signatures(&bench.ask_all(original, request, limit)?)
    };
    let version = bench.panel.version;
    let started = Instant::now();
    let mut io_error = None;
    let reduced = reduce::reduce(original, REDUCTION_BUDGET, |candidate| {
        if started.elapsed() > REDUCTION_TIME {
            return false;
        }
        match bench.ask_all(candidate, request, limit) {
            Ok(replies) => {
                matches!(judge(version, candidate, &replies), Verdict::Differ)
                    && signatures(&replies) == sought
            }
            Err(error) => {
                io_error.get_or_insert(error);
                false
            }
        }
    });
    if let Some(error) = io_error {
        return Err(error);
    }
    let replies = bench.ask_all(&reduced, request, timeout)?;
    if hangs && signatures(&replies) != full {
        return Ok((original.clone(), first));
    }
    Ok((reduced, replies))
}

/// Write `case` to `directory` in the conformance case layout, without an
/// expectation, and record each driver's reply in `drivers.txt`.
fn write_reproducer(
    directory: &Path,
    case: &GeneratedCase,
    request: Request,
    title: &str,
    options: &Options,
    replies: &[Reply],
) -> std::io::Result<()> {
    fs::create_dir_all(directory)?;
    let spec_name = if std::str::from_utf8(&case.spec).is_ok() {
        "spec.iris"
    } else {
        "spec.bin"
    };
    fs::write(directory.join(spec_name), &case.spec)?;
    for (index, library) in case.libraries.iter().enumerate() {
        fs::write(directory.join(library_name(index)), library)?;
    }
    if request != Request::Parse {
        let input_name = if std::str::from_utf8(&case.input).is_ok() {
            "input.txt"
        } else {
            "input.bin"
        };
        fs::write(directory.join(input_name), &case.input)?;
        if let Some(params) = &case.params {
            fs::write(directory.join("params.json"), params)?;
        }
    }
    let mut metadata = format!(
        "title = {}\noperation = \"{}\"\n",
        toml_string(title),
        request.operation().as_str()
    );
    if request.operation() == Operation::Catalog {
        let output = if request.output() == OutputFormat::Dzn {
            "dzn"
        } else {
            "json"
        };
        metadata.push_str(&format!("output = \"{output}\"\n"));
    }
    if let Some(selector) = case.selector.as_ref().filter(|_| request.selects()) {
        let (kind, value) = match selector {
            Selector::Index(index) => ("index", index.to_string()),
            Selector::KeyInt(key) => ("key_int", key.to_string()),
            Selector::KeyString(key) => ("key_string", toml_string(key)),
        };
        metadata.push_str(&format!("selector = {{ {kind} = {value} }}\n"));
    }
    if !case.libraries.is_empty() {
        let names: Vec<String> = (0..case.libraries.len())
            .map(|index| toml_string(&library_name(index)))
            .collect();
        metadata.push_str(&format!("libraries = [{}]\n", names.join(", ")));
    }
    fs::write(directory.join("case.toml"), metadata)?;
    let mut drivers = String::new();
    let commands = options.drivers.iter().chain(&options.servers);
    for (number, (command, reply)) in commands.zip(replies).enumerate() {
        let outcome = match &reply.outcome {
            Ok(outcome) => format!("{outcome:?}"),
            Err(error) => format!("hard failure: {error}"),
        };
        drivers.push_str(&format!(
            "driver {}: {command}\nstatus: {}\noutcome: {outcome}\nstdout:\n{}\nstderr:\n{}\n\n",
            number + 1,
            reply.status,
            String::from_utf8_lossy(&reply.stdout),
            String::from_utf8_lossy(&reply.stderr)
        ));
    }
    fs::write(directory.join("drivers.txt"), drivers)
}

fn toml_string(text: &str) -> String {
    toml::Value::String(text.into()).to_string()
}

/// The command that reruns case `index` alone, with the same drivers,
/// timeout, version and roots.
fn replay_command(options: &Options, index: u64) -> String {
    let mut words = vec!["iris-conformance".to_string(), "differential".to_string()];
    for (option, commands) in [
        ("--driver", &options.drivers),
        ("--server", &options.servers),
    ] {
        for command in commands {
            words.extend([option.into(), command.clone()]);
        }
    }
    words.extend(
        [
            "--seed",
            &options.seed.to_string(),
            "--start",
            &index.to_string(),
            "--cases",
            "1",
            "--timeout",
            &options.timeout.as_secs_f64().to_string(),
            "--version",
            &options.version,
        ]
        .map(String::from),
    );
    words.extend(
        options
            .roots
            .iter()
            .map(|root| root.to_string_lossy().into_owned()),
    );
    shell_words::join(words)
}
