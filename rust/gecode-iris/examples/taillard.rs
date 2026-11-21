use gecode_iris::build::{
    BuildError, D0, D2, Field, Int, Maybe, SpecBuilder, bind, distinct, gecode, int, lit, pattern,
    sum, ty,
};
use gecode_iris::{Params, Spec};

/// A reader for Taillard's flow shop and job shop instances. A file holds
/// several instances, each named by its (time) seed; the label line before the
/// counts tells the two kinds apart. A flow shop instance has no machine
/// orders.
pub struct Taillard {
    pub spec: Spec,
    pub name: Field<Int, D0, Maybe>,
    pub n_jobs: Field<Int, D0, Maybe>,
    pub n_machines: Field<Int, D0, Maybe>,
    pub upper_bound: Field<Int, D0, Maybe>,
    pub lower_bound: Field<Int, D0, Maybe>,
    pub duration: Field<Int, D2, Maybe>,
    pub machine: Field<Int, D2, Maybe>,
}

/// The label line before the counts of a flow shop instance.
const FLOW_SHOP: &str =
    "number of jobs, number of machines, initial seed, upper bound and lower bound :";

/// The label line before the counts of a job shop instance.
const JOB_SHOP: &str =
    "Nb of jobs, Nb of Machines, Time seed, Machine seed, Upper bound, Lower bound";

pub fn taillard() -> Result<Taillard, BuildError> {
    let mut b = SpecBuilder::new("taillard");
    let (name, n_jobs, n_machines, upper_bound, lower_bound, duration, machine) =
        b.instances(|i| {
            // Both kinds of instance define these entries, each in its own
            // optional arm, so none of them is required.
            let name: Field<Int, D0, Maybe> = i.forward("name");
            let n_jobs: Field<Int, D0, Maybe> = i.forward("n_jobs");
            let n_machines: Field<Int, D0, Maybe> = i.forward("n_machines");
            let upper_bound: Field<Int, D0, Maybe> = i.forward("upper_bound");
            let lower_bound: Field<Int, D0, Maybe> = i.forward("lower_bound");
            let duration: Field<Int, D2, Maybe> = i.forward("duration");
            let machine = i.sections().body(|s| {
                s.arm(FLOW_SHOP).optional().last().body(|a| {
                    let seed = a.capture("seed", int());
                    a.line(pattern!(
                        "{jobs} {machines} {seed} {upper} {lower}",
                        jobs = bind(n_jobs, 1..),
                        machines = bind(n_machines, 1..),
                        upper = bind(upper_bound, int()),
                        lower = bind(lower_bound, int()),
                    ));
                    a.set(name, seed);
                    a.line("processing times :");
                    // One row per machine, one column per job
                    a.read(duration, ty(0..).dim(n_machines).dim(n_jobs));
                });
                s.arm(JOB_SHOP).optional().last().body(|a| {
                    let time_seed = a.capture("time_seed", int());
                    let machine_seed = a.capture("machine_seed", int());
                    a.line(pattern!(
                        "{jobs} {machines} {time_seed} {machine_seed} {upper} {lower}",
                        jobs = bind(n_jobs, 1..),
                        machines = bind(n_machines, 1..),
                        upper = bind(upper_bound, int()),
                        lower = bind(lower_bound, int()),
                    ));
                    a.set(name, time_seed);
                    a.line("Times");
                    a.read(duration, ty(0..).dim(n_jobs).dim(n_machines));
                    a.line("Machines");
                    let (job, machine) = a.repeat(n_jobs, |job| {
                        job.each_name("job");
                        job.as_name("jobs");
                        let machines = ty(lit(1)..=n_machines.ex()).dim(n_machines).offset(-1);
                        (job.record(), job.read("machine", machines))
                    });
                    a.check(distinct(job.get(machine))).message(
                        "a job uses a machine twice; each job must use every machine once",
                    );
                    machine
                })
            });

            i.check(lower_bound.le(upper_bound))
                .message("the lower bound exceeds the upper bound");
            i.check(sum(duration).le(gecode::INT_MAX))
                .message("the total duration is too large");
            (
                name,
                n_jobs,
                n_machines,
                upper_bound,
                lower_bound,
                duration,
                machine,
            )
        });
    Ok(Taillard {
        spec: b.build()?,
        name,
        n_jobs,
        n_machines,
        upper_bound,
        lower_bound,
        duration,
        machine,
    })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let taillard = taillard()?;
    // A number selects an instance by its position, so a seed is no selector.
    let mut second = Params::new();
    second.set("instance", "2");
    for (case, params) in [("flow-shop-second", second), ("job-shop", Params::new())] {
        let path = format!("formats/taillard/cases/{case}/input.txt");
        let data = taillard.spec.read_path(&path, &params)?;
        // Each kind of instance defines every entry but the machines.
        let defined = "each kind of instance defines it";
        let name = data.get(taillard.name).expect(defined);
        let jobs = data.get(taillard.n_jobs).expect(defined);
        let machines = data.get(taillard.n_machines).expect(defined);
        let lower = data.get(taillard.lower_bound).expect(defined);
        let upper = data.get(taillard.upper_bound).expect(defined);
        println!("instance {name}: {jobs} jobs on {machines} machines, bounds {lower}..{upper}");
        for row in data.get(taillard.duration).expect(defined).rows() {
            println!("  durations {row:?}");
        }
        if let Some(machine) = data.get(taillard.machine) {
            for row in machine.rows() {
                println!("  machines {row:?}");
            }
        }
    }
    Ok(())
}
