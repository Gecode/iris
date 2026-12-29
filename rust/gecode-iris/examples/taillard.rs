use gecode_iris::build::{
    BuildError, D0, ExprExt, Field, Int, Matrix, Maybe, Record, SpecBuilder, distinct, int, lit,
    matrix, over, pattern, range, ty,
};
use gecode_iris::{Failure, InstanceKey, Params, ReadOptions, Selector, Spec, display_path};
use std::{error::Error, fs};

/// A reader for Taillard's flow shop and job shop instances and the entries a
/// scheduler needs. `shop` is a choice: its tag says which kind of shop an
/// instance is, and only a job shop has a machine seed and machine orders.
pub struct Taillard {
    pub spec: Spec,
    pub shop: Field<Record>,
    pub jobs: Field<Int>,
    pub machines: Field<Int>,
    pub seed: Field<Int>,
    pub upper: Field<Int>,
    pub lower: Field<Int>,
    pub duration_by_machine: Field<Matrix<Int>, D0, Maybe>,
    pub machine_seed: Field<Int, D0, Maybe>,
    pub duration_by_job: Field<Matrix<Int>, D0, Maybe>,
    pub order: Field<Matrix<Int>, D0, Maybe>,
}

/// The label line before the counts of a flow shop instance.
const FLOW_SHOP: &str =
    "number of jobs, number of machines, initial seed, upper bound and lower bound :";

/// The label line before the counts of a job shop instance.
const JOB_SHOP: &str =
    "Nb of jobs, Nb of Machines, Time seed, Machine seed, Upper bound, Lower bound";

/// Reads the files of Taillard's benchmarks. A file holds instances of one
/// kind after another, each keyed by its (time) seed. A flow shop instance has
/// a matrix of durations by machine; a job shop instance has durations by job
/// and the order of the machines of each job, numbered from 1 in the file.
pub fn taillard() -> Result<Taillard, BuildError> {
    let b = SpecBuilder::new();
    let count = b.define_type("Count", |r| r.read(range(lit(1)..)));
    let (shop, jobs, machines, seed, upper, lower, by_machine, machine_seed, by_job, order) = b
        .instances(|i| {
            let (shop, (flow, job)) = i.field("shop").choice(|shop| {
                let flow = shop.line("flow", |flow| {
                    flow.pattern(FLOW_SHOP.into());
                    let jobs = flow.capture("jobs", ty(&count).scalar());
                    let machines = flow.capture("machines", ty(&count).scalar());
                    let seed = flow.capture("seed", int());
                    let upper = flow.capture("upper", int());
                    let lower = flow.capture("lower", int());
                    flow.line(pattern!("{jobs} {machines} {seed} {upper} {lower}"));
                    flow.line(pattern!("processing times :"));
                    let durations = matrix(machines, jobs, range(lit(0)..)).strict();
                    let by_machine = flow.field("duration_by_machine").read(durations);
                    (jobs, machines, by_machine)
                });
                let job = shop.line("job", |job| {
                    job.pattern(JOB_SHOP.into());
                    let jobs = job.capture("jobs", ty(&count).scalar());
                    let machines = job.capture("machines", ty(&count).scalar());
                    let seed = job.capture("seed", int());
                    let machine_seed = job.capture("machine_seed", int());
                    let upper = job.capture("upper", int());
                    let lower = job.capture("lower", int());
                    job.line(pattern!(
                        "{jobs} {machines} {seed} {machine_seed} {upper} {lower}"
                    ));
                    job.line(pattern!("Times"));
                    let durations = matrix(jobs, machines, range(lit(0)..)).strict();
                    let by_job = job.field("duration_by_job").read(durations);
                    job.line(pattern!("Machines"));
                    let machine = range(lit(1)..=lit(machines)).subtract(1);
                    let order = job
                        .field("order")
                        .read(matrix(jobs, machines, machine).strict());
                    job.check(over(order).all(distinct), "machine repeated");
                    (seed, machine_seed, upper, lower, by_job, order)
                });
                (flow, job)
            });
            let ((jobs, machines, by_machine), (seed, machine_seed, upper, lower, by_job, order)) =
                (flow, job);
            i.check(lower.le(upper), "bounds reversed");
            i.key(seed);
            // Both kinds of shop have the counts, the seed and the bounds, so
            // they are present whichever arm an instance takes.
            (
                shop,
                i.required(jobs),
                i.required(machines),
                i.required(seed),
                i.required(upper),
                i.required(lower),
                by_machine,
                machine_seed,
                by_job,
                order,
            )
        });
    Ok(Taillard {
        spec: b.build()?,
        shop,
        jobs,
        machines,
        seed,
        upper,
        lower,
        duration_by_machine: by_machine,
        machine_seed,
        duration_by_job: by_job,
        order,
    })
}

fn main() -> Result<(), Box<dyn Error>> {
    let taillard = taillard()?;
    let (params, options) = (Params::new(), ReadOptions::default());
    let reads = [
        ("flow-shop-second", Selector::Index(1)),
        ("seed-selector", Selector::Key(InstanceKey::Int(5678))),
        ("job-shop", Selector::Index(0)),
    ];
    for (case, selector) in reads {
        let path = format!("formats/taillard/cases/{case}/input.txt");
        let input = fs::read(&path)?;
        let data = taillard
            .spec
            .read_instance(&input, &path, &params, &selector, &options)?;
        let shop = data.get(taillard.shop).arm()?.tag.as_str();
        let (seed, jobs) = (data.get(taillard.seed), data.get(taillard.jobs));
        let (machines, lower) = (data.get(taillard.machines), data.get(taillard.lower));
        let upper = data.get(taillard.upper);
        println!("{selector:?}: {shop} shop {seed}, {jobs} jobs on {machines} machines");
        println!(
            "  bounds {lower}..{upper}, machine seed {:?}",
            data.get(taillard.machine_seed)
        );
        // Each kind of shop has its own fields; the other kind's are absent.
        for (label, field) in [
            ("by machine", data.get(taillard.duration_by_machine)),
            ("by job", data.get(taillard.duration_by_job)),
            ("machine order", data.get(taillard.order)),
        ] {
            match field {
                Some(matrix) => {
                    let rows: Vec<&[i64]> = matrix.rows().collect();
                    println!("  {label} {rows:?}");
                }
                None => println!("  {label} None"),
            }
        }
    }

    // A catalog keys every instance by its seed and rejects the ones that fail
    // a check.
    let path = "formats/taillard/cases/job-shop-catalog/input.txt";
    for entry in taillard.spec.catalog_path(path, &params)?.entries() {
        let Some(InstanceKey::Int(seed)) = entry.key() else {
            return Err("every instance has a seed".into());
        };
        match entry.rejection() {
            Some(error) => println!("{seed}: rejected, {}", error.code.as_str()),
            None => println!("{seed}: accepted"),
        }
    }

    let path = "formats/taillard/cases/repeated-machine/input.txt";
    let input = fs::read(path)?;
    let selector = Selector::Index(1);
    let Err(Failure::Language(error)) = taillard
        .spec
        .read_instance(&input, path, &params, &selector, &options)
    else {
        return Err("a job that uses a machine twice must fail".into());
    };
    println!("\n{error}");
    let path = display_path(error.path().unwrap_or_default());
    println!("code {}, path {path}", error.code.as_str());
    Ok(())
}
