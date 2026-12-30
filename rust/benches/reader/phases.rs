//! The phases that `scripts/reader-benchmark.py` measures, one per process.
//!
//! `SPEC INPUT OPERATION PHASE MODE`, where MODE is `print`, `once`, `count`
//! or the number of samples, writes the document of the phase or one line of
//! JSON. The programs of the other languages take the same arguments.
use crate::api::{self, Operation, Output};
use serde_json::{Value, json};
use std::{env, error::Error, fs, hint::black_box, io::Write as _, time::Duration, time::Instant};

/// The least time of one sample, which repeats a short operation.
const SAMPLE: Duration = Duration::from_millis(20);

/// Run an operation once and describe its allocations.
pub type Count = fn(&mut dyn FnMut()) -> Value;

/// What a phase needs before it starts, which no measurement includes.
struct Subject {
    source: Vec<u8>,
    input: Vec<u8>,
    operation: Operation,
}

/// What a phase produces. Its destruction is outside every timed region.
// A box would count as one more allocation of the operation.
#[allow(clippy::large_enum_variant)]
enum Produced {
    Spec(#[allow(dead_code)] api::Prepared),
    Output(Output),
    Sum(i64),
    Document(Vec<u8>),
}

pub fn main(count: Option<Count>) -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    if args.is_empty() || args == ["--bench"] {
        eprintln!("Run scripts/reader-benchmark.py from the repository root");
        return Ok(());
    }
    let [spec, input, operation, phase, mode] = &args[..] else {
        return Err("usage: SPEC INPUT OPERATION PHASE print|once|count|SAMPLES".into());
    };
    let subject = Subject {
        source: fs::read(spec)?,
        input: fs::read(input)?,
        operation: Operation::parse(operation)?,
    };
    match phase.as_str() {
        // The memory of a process that has only loaded its files.
        "idle" => {
            black_box(&subject);
            println!("{}", json!({"phase": phase}));
            Ok(())
        }
        "prepare" => run(phase, mode, count, &mut || {
            Produced::Spec(api::prepare(black_box(&subject.source)))
        }),
        "read" => {
            let spec = api::prepare(&subject.source);
            run(phase, mode, count, &mut || {
                let input = black_box(&subject.input);
                Produced::Output(api::read(&spec, input, subject.operation).expect("a valid input"))
            })
        }
        "error" => {
            let spec = api::prepare(&subject.source);
            run(phase, mode, count, &mut || {
                let input = black_box(&subject.input);
                match api::read(&spec, input, subject.operation) {
                    Ok(_) => panic!("the input has no error"),
                    Err(document) => Produced::Document(document),
                }
            })
        }
        "column" | "handles" | "json" | "dzn" => {
            let spec = api::prepare(&subject.source);
            let output = api::read(&spec, &subject.input, subject.operation);
            let output = output.expect("a valid input");
            run(phase, mode, count, &mut || match phase.as_str() {
                "column" => Produced::Sum(api::columns(black_box(&output))),
                "handles" => Produced::Sum(api::handles(black_box(&output))),
                "json" => Produced::Document(api::json(black_box(&output))),
                _ => Produced::Document(api::dzn(black_box(&output))),
            })
        }
        other => Err(format!("unknown phase {other}").into()),
    }
}

fn run(
    phase: &str,
    mode: &str,
    count: Option<Count>,
    operation: &mut dyn FnMut() -> Produced,
) -> Result<(), Box<dyn Error>> {
    let report = match mode {
        "print" => {
            match operation() {
                Produced::Document(document) => std::io::stdout().write_all(&document)?,
                Produced::Output(output) => println!("{}", api::columns(&output)),
                Produced::Sum(sum) => println!("{sum}"),
                Produced::Spec(_) => println!("prepared"),
            }
            return Ok(());
        }
        // One operation, for the peak memory of the process.
        "once" => {
            black_box(operation());
            json!({"phase": phase})
        }
        "count" => {
            let count = count.ok_or("this program does not count allocations")?;
            // Once before, so that memory kept for the process is not counted.
            drop(operation());
            let mut kept = None;
            let allocations = count(&mut || kept = Some(operation()));
            drop(kept);
            json!({"phase": phase, "allocations": allocations})
        }
        samples => measure(phase, samples.parse()?, operation),
    };
    println!("{report}");
    Ok(())
}

/// Time `samples` samples of one or more operations each.
fn measure(phase: &str, samples: usize, operation: &mut dyn FnMut() -> Produced) -> Value {
    let start = Instant::now();
    drop(black_box(operation()));
    let once = start.elapsed().max(Duration::from_nanos(1));
    let iterations = SAMPLE.as_nanos().div_ceil(once.as_nanos()).clamp(1, 1000);
    let iterations = usize::try_from(iterations).expect("at most 1000");
    let mut wall = Vec::with_capacity(samples);
    let mut cpu = Vec::with_capacity(samples);
    let mut kept = Vec::with_capacity(iterations);
    for _ in 0..samples {
        let cpu_start = cpu_nanoseconds();
        let start = Instant::now();
        for _ in 0..iterations {
            kept.push(black_box(operation()));
        }
        let elapsed = start.elapsed().as_nanos();
        let cpu_end = cpu_nanoseconds();
        wall.push(per_iteration(elapsed, iterations));
        if let (Some(start), Some(end)) = (cpu_start, cpu_end) {
            cpu.push(per_iteration(end - start, iterations));
        }
        kept.clear();
    }
    json!({"phase": phase, "iterations": iterations, "wall_ns": wall, "cpu_ns": cpu})
}

fn per_iteration(nanoseconds: u128, iterations: usize) -> f64 {
    nanoseconds as f64 / iterations as f64
}

/// The CPU time of this thread, in user and system mode.
#[cfg(unix)]
fn cpu_nanoseconds() -> Option<u128> {
    let time = rustix::time::clock_gettime(rustix::time::ClockId::ThreadCPUTime);
    Some(u128::try_from(time.tv_sec).ok()? * 1_000_000_000 + u128::try_from(time.tv_nsec).ok()?)
}

#[cfg(not(unix))]
fn cpu_nanoseconds() -> Option<u128> {
    None
}
