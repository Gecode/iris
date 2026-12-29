use gecode_iris::build::{
    BuildError, D0, D2, Field, Int, Maybe, SpecBuilder, Str, distinct, lit, pattern, range, until,
    word,
};
use gecode_iris::{Failure, InstanceKey, Params, ReadOptions, Selector, Spec, display_path};
use std::{error::Error, fs};

/// A job shop reader and the entries a scheduler needs.
pub struct Jobshop {
    pub spec: Spec,
    pub name: Field<Str, D0, Maybe>,
    pub n_jobs: Field<Int>,
    pub n_machines: Field<Int>,
    pub machine: Field<Int, D2>,
    pub duration: Field<Int, D2>,
}

/// Reads OR-Library and JSPLIB files: one instance or more, each a line with
/// the numbers of jobs and machines, then one line per job of machine and
/// duration pairs. An OR-Library instance is named by its `instance` line.
pub fn jobshop() -> Result<Jobshop, BuildError> {
    let b = SpecBuilder::new();
    b.comment(&["#", "+++"]);
    b.ignore_blank_lines();
    let (name, n_jobs, n_machines, machine, duration) = b.instances(|i| {
        let n_jobs = i.capture("n_jobs", range(lit(1)..));
        let n_machines = i.capture("n_machines", range(lit(1)..));
        let header = i.sections(until(pattern!("{n_jobs} {n_machines}")));
        let name = header
            .skip_other()
            .arms(|a| a.arm("name", &["instance"]).optional().read(word()));
        let (_, (machine, duration)) = i.field("jobs").each(n_jobs).line().block(|job| {
            let (_, (machine, duration)) = job.field("steps").each(n_machines).block(|step| {
                let machine = step.field("machine").read(range(lit(0)..lit(n_machines)));
                let duration = step.field("duration").read(range(lit(0)..));
                (machine, duration)
            });
            job.check(distinct(machine), "a job uses a machine twice");
            (machine, duration)
        });
        i.key(name);
        (name, n_jobs, n_machines, machine, duration)
    });
    Ok(Jobshop {
        spec: b.build()?,
        name,
        n_jobs,
        n_machines,
        machine,
        duration,
    })
}

/// Selects the instance named `key`.
fn named(key: &str) -> Selector {
    Selector::Key(InstanceKey::String(key.into()))
}

fn main() -> Result<(), Box<dyn Error>> {
    let jobshop = jobshop()?;
    let (params, options) = (Params::new(), ReadOptions::default());

    let path = "formats/jobshop/cases/or-library/input.txt";
    let input = fs::read(path)?;
    let selector = named("handmade-or");
    let data = jobshop
        .spec
        .read_instance(&input, path, &params, &selector, &options)?;
    let name: Option<&str> = data.get(jobshop.name);
    let jobs: i64 = data.get(jobshop.n_jobs);
    let machines: i64 = data.get(jobshop.n_machines);
    println!("{name:?}: {jobs} jobs on {machines} machines");
    let durations = data.get(jobshop.duration);
    for (job, machines) in data.get(jobshop.machine).iter().enumerate() {
        let steps: Vec<(i64, i64)> = machines.iter().zip(durations.row(job).iter()).collect();
        println!("job {job}: (machine, duration) {steps:?}");
    }

    let path = "formats/jobshop/cases/duplicate-machine/input.txt";
    let input = fs::read(path)?;
    let selector = named("handmade-invalid");
    let Err(Failure::Language(error)) = jobshop
        .spec
        .read_instance(&input, path, &params, &selector, &options)
    else {
        return Err("a job with a repeated machine must fail".into());
    };
    println!("\n{error}");
    let path = display_path(error.path().unwrap_or_default());
    println!("code {}, path {path}", error.code.as_str());
    Ok(())
}
