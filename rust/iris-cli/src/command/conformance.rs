use super::diagnostics::{print_diagnostic, write_output};
use clap::Args;
use gecode_iris_conformance::RunOptions;
use std::{path::PathBuf, time::Duration};

#[derive(Args)]
pub struct Arguments {
    /// Driver executable and optional prefix arguments, using shell quoting (no shell runs).
    driver: String,
    /// Case roots, relative to the current directory.
    #[arg(default_value = "conformance/cases/1.0")]
    roots: Vec<PathBuf>,
    /// Select this driver's known-failure annotations; omitted means no exemptions.
    #[arg(long)]
    driver_id: Option<String>,
    /// Select cases whose paths contain this text.
    #[arg(long)]
    filter: Option<String>,
    /// Report cases whose paths contain this text as skipped instead of running them; repeatable.
    #[arg(long)]
    skip: Vec<String>,
    /// Language version used by the cases and driver.
    #[arg(long, default_value = "1.0")]
    version: String,
    /// Positive timeout in seconds per case.
    #[arg(long, default_value = "30", value_parser = parse_timeout)]
    timeout: Duration,
    /// Write the counts by operation and area to this file as JSON.
    #[arg(long, value_name = "PATH")]
    counts_json: Option<PathBuf>,
}

pub fn run(arguments: Arguments) -> u8 {
    let options = RunOptions {
        driver: arguments.driver,
        driver_id: arguments.driver_id,
        roots: arguments.roots,
        filter: arguments.filter,
        skip: arguments.skip,
        version: arguments.version,
        timeout: arguments.timeout,
    };
    match gecode_iris_conformance::run_with_counts(&options) {
        Ok(run) => {
            // A run whose report is lost has no result to give.
            if write_output("conformance", run.report.render().as_bytes()) != 0 {
                return 2;
            }
            if let Some(path) = arguments.counts_json
                && let Err(error) = std::fs::write(&path, run.counts.to_json())
            {
                print_diagnostic(format_args!(
                    "iris conformance: {}: {error}",
                    path.display()
                ));
                return 2;
            }
            run.report.exit_code()
        }
        Err(error) => {
            print_diagnostic(format_args!("iris conformance: {error}"));
            2
        }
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
