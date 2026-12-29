use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use clap::{ArgGroup, Parser, Subcommand};
use gecode_iris_conformance::RunOptions;
use gecode_iris_conformance::compare;
use gecode_iris_conformance::differential::{self, Limit};
use gecode_iris_conformance::gaps;

#[derive(Parser)]
#[command(
    version,
    about = "Run Iris conformance cases against an implementation driver"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Check complete 0.1-to-1.0 accounting in TARGET/from-0.1.toml.
    CheckLedger {
        source: PathBuf,
        target: PathBuf,
        /// Live 0.1 format root, when not already archived below SOURCE/formats.
        #[arg(long)]
        source_formats: Option<PathBuf>,
        /// Live 1.0 format root, when separate from TARGET.
        #[arg(long)]
        target_formats: Option<PathBuf>,
        /// Resolve decision links against this checkout.
        #[arg(long)]
        repository: Option<PathBuf>,
    },
    /// Print a JSON filename-to-text map for a supported integer-read case.
    /// Dry run only: never writes or overwrites a case.
    ConvertCase {
        source: PathBuf,
        #[arg(long)]
        carried_from: String,
    },
    /// Check reader specs against the formal grammar, independently of drivers.
    CheckGrammar {
        #[arg(long, default_value = "0.1")]
        version: String,
        /// Read the formal grammar from this Specification directory.
        #[arg(long)]
        spec_dir: Option<PathBuf>,
        paths: Vec<PathBuf>,
    },
    /// Compare two reader specs as syntax trees, or each line of a manifest.
    /// Exits 0 when they agree, 1 on a difference and 2 when a spec cannot be
    /// read or recognized.
    #[command(group(ArgGroup::new("input").required(true).args(["left", "manifest"])))]
    Compare {
        #[arg(requires = "right")]
        left: Option<PathBuf>,
        right: Option<PathBuf>,
        /// A file of `ORIGINAL TAB PRINTED` lines, or `ORIGINAL` alone for a skip.
        #[arg(long, conflicts_with = "right")]
        manifest: Option<PathBuf>,
        /// The language version: 0.1 through the embedded grammar, 1.0
        /// through the Specification's Lark grammar and uv.
        #[arg(long, default_value = "0.1", value_parser = ["0.1", "1.0"])]
        version: String,
        /// Read the 1.0 grammar from this Specification directory.
        #[arg(long)]
        spec_dir: Option<PathBuf>,
    },
    /// Generate conformance cases from executable Specification examples.
    ExtractExamples {
        source: PathBuf,
        destination: PathBuf,
        #[arg(long)]
        check: bool,
    },
    Run {
        #[arg(long)]
        driver: String,
        #[arg(long)]
        driver_id: Option<String>,
        #[arg(long)]
        filter: Option<String>,
        /// Report cases whose paths contain this text as skipped; repeatable.
        #[arg(long)]
        skip: Vec<String>,
        #[arg(long, default_value = "0.1")]
        version: String,
        #[arg(long, default_value = "30", value_parser = parse_timeout)]
        timeout: Duration,
        /// Write the counts by operation and area to this file as JSON.
        #[arg(long, value_name = "PATH")]
        counts_json: Option<PathBuf>,
        /// Account for every failure with this manifest of unfinished cases
        /// in conformance/gaps/; exit 0 when the run agrees with it. This
        /// is development accounting, not a conformance pass.
        #[arg(long, value_name = "MANIFEST")]
        gaps: Option<PathBuf>,
        #[arg(required = true)]
        cases_dir: Vec<PathBuf>,
    },
    /// Compare drivers on generated and mutated cases until the first
    /// difference in canonical outcome.
    #[command(group(ArgGroup::new("limit").required(true).args(["cases", "duration"])))]
    Differential {
        /// A driver command; give two or more drivers in all.
        #[arg(long = "driver")]
        drivers: Vec<String>,
        /// The command of a driver that answers many requests in one process:
        /// the arguments of each as a JSON array on one line of standard input.
        #[arg(long = "server")]
        servers: Vec<String>,
        /// The run's seed; by default one from the clock, which the summary prints.
        #[arg(long)]
        seed: Option<u64>,
        /// The index of the first case.
        #[arg(long, default_value_t = 0)]
        start: u64,
        /// Stop after this many cases.
        #[arg(long)]
        cases: Option<u64>,
        /// Stop starting cases after this many seconds.
        #[arg(long, value_parser = parse_seconds)]
        duration: Option<Duration>,
        /// Cases compared at the same time.
        #[arg(long, default_value_t = 1)]
        jobs: usize,
        /// Seconds each driver may take for one request.
        #[arg(long, default_value = "30", value_parser = parse_timeout)]
        timeout: Duration,
        /// Write the original and reduced failing case to this empty directory.
        #[arg(long)]
        keep: Option<PathBuf>,
        #[arg(long, default_value = "0.1")]
        version: String,
        /// Conformance case roots whose cases the mutate strategy changes.
        cases_dir: Vec<PathBuf>,
    },
}

/// The Specification directory whose grammar a 1.0 comparison reads.
fn specification(spec_dir: Option<PathBuf>) -> PathBuf {
    spec_dir.unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/1.0"))
}

fn compare_files(left: &Path, right: &Path, specification: Option<&Path>) -> ExitCode {
    let read =
        |path: &Path| std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()));
    let result = match specification {
        Some(specification) => {
            compare::compare_1_0(left, right, specification).map_err(|failure| failure.to_string())
        }
        None => read(left).and_then(|left_bytes| {
            let right_bytes = read(right)?;
            compare::compare(&left_bytes, &right_bytes).map_err(|failure| failure.to_string())
        }),
    };
    match result {
        Ok(None) => ExitCode::SUCCESS,
        Ok(Some(difference)) => {
            println!("{difference}");
            ExitCode::from(1)
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(2)
        }
    }
}

fn compare_manifest(manifest: &Path, specification: Option<&Path>) -> ExitCode {
    let batch = match specification {
        Some(specification) => compare::compare_manifest_1_0(manifest, specification),
        None => compare::compare_manifest(manifest),
    };
    match batch {
        Ok(batch) => {
            for difference in &batch.differences {
                println!("DIFF {difference}");
            }
            println!("{}", batch.summary());
            ExitCode::from(u8::from(!batch.differences.is_empty()))
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(2)
        }
    }
}

fn main() -> ExitCode {
    match Cli::parse().command {
        Commands::CheckLedger {
            source,
            target,
            source_formats,
            target_formats,
            repository,
        } => {
            let options = gecode_iris_conformance::ledger::Options {
                source,
                target,
                source_formats,
                target_formats,
                repository: repository
                    .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")),
            };
            match gecode_iris_conformance::ledger::check(&options) {
                Ok(report) => {
                    print!("{report}");
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("error: {error}");
                    ExitCode::from(2)
                }
            }
        }
        Commands::ConvertCase {
            source,
            carried_from,
        } => match gecode_iris_conformance::conversion::converted_files(&source, &carried_from) {
            Ok(files) => {
                println!("{}", serde_json::to_string_pretty(&files).unwrap());
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("error: {error}");
                ExitCode::from(2)
            }
        },
        Commands::CheckGrammar {
            paths,
            version,
            spec_dir,
        } => {
            match gecode_iris_conformance::grammar::check_grammar_for_version(
                &paths,
                &version,
                spec_dir.as_deref(),
            ) {
                Ok(report) => {
                    print!("{}", report.render());
                    ExitCode::from(report.exit_code())
                }
                Err(error) => {
                    eprintln!("error: {error}");
                    ExitCode::from(2)
                }
            }
        }
        Commands::Compare {
            left,
            right,
            manifest,
            version,
            spec_dir,
        } => {
            let specification = (version == "1.0").then(|| specification(spec_dir));
            match manifest {
                Some(manifest) => compare_manifest(&manifest, specification.as_deref()),
                None => compare_files(
                    &left.expect("clap requires left without a manifest"),
                    &right.expect("clap requires right with left"),
                    specification.as_deref(),
                ),
            }
        }
        Commands::ExtractExamples {
            source,
            destination,
            check,
        } => match gecode_iris_conformance::examples::extract(&source, &destination, check) {
            Ok(report) => {
                println!("{report}");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("error: {error}");
                ExitCode::from(1)
            }
        },
        Commands::Run {
            driver,
            driver_id,
            filter,
            skip,
            version,
            timeout,
            counts_json,
            gaps,
            cases_dir,
        } => {
            let manifest = match gaps.as_deref().map(gaps::Manifest::load).transpose() {
                Ok(manifest) => manifest,
                Err(error) => {
                    eprintln!("error: {error}");
                    return ExitCode::from(2);
                }
            };
            let options = RunOptions {
                driver,
                driver_id,
                roots: cases_dir,
                filter,
                skip,
                version,
                timeout,
            };
            match gecode_iris_conformance::run_with_counts(&options) {
                Ok(run) => {
                    print!("{}", run.report.render());
                    if let Some(path) = counts_json
                        && let Err(error) = std::fs::write(&path, run.counts.to_json())
                    {
                        eprintln!("error: {}: {error}", path.display());
                        return ExitCode::from(2);
                    }
                    match &manifest {
                        Some(manifest) => {
                            let accounting = gaps::account(manifest, &run.report);
                            print!("{}", accounting.render());
                            ExitCode::from(accounting.exit_code())
                        }
                        None => ExitCode::from(run.report.exit_code()),
                    }
                }
                Err(error) => {
                    eprintln!("error: {error}");
                    ExitCode::from(2)
                }
            }
        }
        Commands::Differential {
            drivers,
            servers,
            seed,
            start,
            cases,
            duration,
            jobs,
            timeout,
            keep,
            version,
            cases_dir,
        } => {
            let limit = match (cases, duration) {
                (Some(cases), _) => Limit::Cases(cases),
                (None, Some(duration)) => Limit::Duration(duration),
                (None, None) => unreachable!("clap requires --cases or --duration"),
            };
            let options = differential::Options {
                drivers,
                servers,
                seed: seed.unwrap_or_else(clock_seed),
                start,
                limit,
                jobs,
                timeout,
                keep,
                version,
                roots: cases_dir,
            };
            match differential::run(&options) {
                Ok(report) => {
                    print!("{}", report.render());
                    ExitCode::from(report.exit_code())
                }
                Err(error) => {
                    eprintln!("error: {error}");
                    ExitCode::from(2)
                }
            }
        }
    }
}

fn clock_seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos() as u64)
}

fn parse_seconds(text: &str) -> Result<Duration, String> {
    let seconds: f64 = text
        .parse()
        .map_err(|_| "duration must be positive seconds".to_string())?;
    match Duration::try_from_secs_f64(seconds) {
        Ok(duration) if !duration.is_zero() => Ok(duration),
        _ => Err("duration must be finite, positive seconds".into()),
    }
}

fn parse_timeout(text: &str) -> Result<Duration, String> {
    let seconds: f64 = text
        .parse()
        .map_err(|_| "timeout must be positive seconds".to_string())?;
    let duration = Duration::try_from_secs_f64(seconds)
        .map_err(|_| "timeout must be finite, positive seconds".to_string())?;
    if duration.is_zero() {
        return Err("timeout must be positive".into());
    }
    Ok(duration)
}
