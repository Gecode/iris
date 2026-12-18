//! Phase measurements for the 0.1 reader; driven by baseline.py.
use gecode_iris_core::{Data, Entry, Failure, Leaves, Params, Spec};
use serde_json::json;
use std::{env, fs, hint::black_box, time::Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    if args.is_empty() || args == ["--bench"] {
        eprintln!("Run python3 -I rust/benches/baseline.py OUTDIR from the repository root");
        return Ok(());
    }
    assert_eq!(
        args.len(),
        5,
        "SPEC INPUT read|catalog PHASE SAMPLES|EXPECTED"
    );
    let source = fs::read(&args[0])?;
    let input = fs::read(&args[1])?;
    let catalog = match args[2].as_str() {
        "read" => false,
        "catalog" => true,
        other => panic!("unknown operation {other}"),
    };
    let phase = args[3].as_str();
    if phase == "cold" {
        let params = Params::new();
        measure(phase, args[4].parse()?, || {
            let prepared = Spec::parse(black_box(&source), "spec").unwrap();
            if catalog {
                prepared
                    .catalog(black_box(&input), "input", &params)
                    .unwrap()
            } else {
                prepared.read(black_box(&input), "input", &params).unwrap()
            }
        });
        return Ok(());
    }
    if phase == "prepare" {
        measure(phase, args[4].parse()?, || {
            Spec::parse(black_box(&source), "spec").unwrap()
        });
        return Ok(());
    }
    let spec = Spec::parse(&source, "spec")?;
    let params = Params::new();
    let read = || {
        if catalog {
            spec.catalog(black_box(&input), "input", &params)
        } else {
            spec.read(black_box(&input), "input", &params)
        }
    };
    if phase == "validate" {
        return validate(read(), &args[4]);
    }
    let samples = args[4].parse()?;
    match phase {
        "read" => measure(phase, samples, || read().unwrap()),
        "failure" => measure(phase, samples, || read().unwrap_err()),
        "traverse" | "duration" | "render" => {
            let data = read()?;
            match phase {
                "traverse" => {
                    let entries = data
                        .flat_entries()
                        .ok_or("baseline requires the 0.1 reader")?;
                    measure(phase, samples, || checksum(black_box(entries)));
                }
                "duration" => {
                    let durations = data
                        .flat_entries()
                        .ok_or("baseline requires the 0.1 reader")?
                        .iter()
                        .find(|e| e.name() == "duration")
                        .unwrap();
                    let Leaves::Int(values) = durations.value().leaves() else {
                        panic!("integer durations");
                    };
                    measure(phase, samples, || black_box(values).iter().sum::<i64>());
                }
                "render" => measure(phase, samples, || data.to_json().unwrap()),
                _ => unreachable!(),
            }
        }
        other => panic!("unknown phase {other}"),
    }
    Ok(())
}

fn validate(
    result: Result<Data, Failure>,
    expected_path: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let expected: serde_json::Value = serde_json::from_slice(&fs::read(expected_path)?)?;
    match result {
        Ok(data) => {
            let entries = data
                .flat_entries()
                .ok_or("baseline requires the 0.1 reader")?;
            let encoded = data.to_json()?;
            let actual: serde_json::Value = serde_json::from_slice(&encoded)?;
            assert_eq!(actual, expected);
            println!(
                "{}",
                json!({"validated": true, "checksum": checksum(entries),
                    "leaf_and_offset_bytes": payload_bytes(entries),
                    "json_bytes": encoded.len()})
            );
        }
        Err(Failure::Language(error)) => {
            let actual: serde_json::Value = serde_json::from_slice(&error.to_json()?)?;
            assert_eq!(actual["code"], expected["code"]);
            assert_eq!(actual["input_location"], expected["input_location"]);
            println!("{}", json!({"validated": true}));
        }
        Err(other) => panic!("unexpected failure: {other}"),
    }
    Ok(())
}

// Borrow columns through the public API; visit every leaf, including names.
fn checksum(entries: &[Entry]) -> i64 {
    entries
        .iter()
        .map(|entry| match entry.value().leaves() {
            Leaves::Int(values) => values.iter().sum::<i64>(),
            Leaves::String(values) => values
                .iter()
                .flat_map(|value| value.bytes())
                .map(i64::from)
                .sum(),
            Leaves::Float(_) => panic!("baseline inputs contain no floats"),
        })
        .sum()
}

// Used lengths only: exclude spare capacity, Vec/String headers and names.
fn payload_bytes(entries: &[Entry]) -> usize {
    entries
        .iter()
        .map(|entry| {
            let value = entry.value();
            let leaves = match value.leaves() {
                Leaves::Int(values) => size_of_val(values),
                Leaves::Float(values) => size_of_val(values),
                Leaves::String(values) => values.iter().map(String::len).sum(),
            };
            leaves + value.levels().map(size_of_val).sum::<usize>()
        })
        .sum()
}

fn measure<T>(phase: &str, samples: usize, mut operation: impl FnMut() -> T) {
    assert!(samples > 0);
    // Warm up once. Result destruction happens outside every timed region.
    drop(black_box(operation()));
    let times: Vec<_> = (0..samples)
        .map(|_| {
            let start = Instant::now();
            let result = black_box(operation());
            let elapsed = start.elapsed().as_nanos();
            drop(result);
            elapsed
        })
        .collect();
    println!("{}", json!({"phase": phase, "samples_ns": times}));
}
