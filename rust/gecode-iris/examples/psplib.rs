use gecode_iris::build::{
    BuildError, D1, D2, Field, Int, Pattern, SpecBuilder, discard, distinct, gecode, int, lit,
    over, pattern, rest_of_line, sum_over, ty, validate, word,
};
use gecode_iris::{Params, Spec};

/// A PSPLIB reader for single-mode resource-constrained project scheduling:
/// each job's successors, duration and resource requests, and the capacity of
/// each resource. Jobs are numbered from 1; the first is the supersource and
/// the last the supersink.
pub struct Psplib {
    pub spec: Spec,
    pub n_jobs: Field<Int>,
    pub horizon: Field<Int>,
    pub n_resources: Field<Int>,
    pub successor: Field<Int, D2>,
    pub duration: Field<Int, D1>,
    pub request: Field<Int, D2>,
    pub capacity: Field<Int, D1>,
}

/// A line of asterisks between the parts of a file.
fn stars() -> Pattern {
    pattern!("*{rest}", rest = rest_of_line())
}

pub fn psplib() -> Result<Psplib, BuildError> {
    let mut b = SpecBuilder::new("psplib");
    b.line(stars());
    let basedata = b.capture("basedata", word());
    b.line(pattern!("file with basedata : {basedata}"));
    let seed = b.capture("seed", int());
    b.line(pattern!("initial value random generator : {seed}"));
    b.line(stars());
    let project_one = validate(1..=1); // a file holds one project, number 1
    b.line(pattern!(
        "projects : {project_one}",
        project_one = project_one.clone()
    ));
    let n_jobs = b.capture("n_jobs", 3..);
    b.line(pattern!("jobs (incl. supersource/sink ) : {n_jobs}"));
    let horizon = b.capture("horizon", 0..);
    b.line(pattern!("horizon : {horizon}"));
    b.line("RESOURCES");
    let n_renewable = b.capture("n_renewable", 0..);
    b.line(pattern!("- renewable : {n_renewable} R"));
    let n_nonrenewable = b.capture("n_nonrenewable", 0..);
    b.line(pattern!("- nonrenewable : {n_nonrenewable} N"));
    let n_doubly = b.capture("n_doubly", 0..);
    b.line(pattern!("- doubly constrained : {n_doubly} D"));
    b.line(stars());

    b.line("PROJECT INFORMATION:");
    b.line("pronr. #jobs rel.date duedate tardcost MPM-Time");
    let n_project_jobs = b.capture("n_project_jobs", int());
    let release_date = b.capture("release_date", 0..);
    let due_date = b.capture("due_date", 0..);
    let tardiness_cost = b.capture("tardiness_cost", 0..);
    let mpm_time = b.capture("mpm_time", 0..);
    b.line(pattern!(
        "{project_one} {n_project_jobs} {release_date} {due_date} {tardiness_cost} {mpm_time}"
    ));
    b.check(n_project_jobs.eq(n_jobs - 2))
        .message("#jobs must be the number of jobs without the supersource and the supersink");

    b.line(stars());
    b.line("PRECEDENCE RELATIONS:");
    b.line("jobnr. #modes #successors successors");
    let (jobs, n_successors, successor) = b.repeat(n_jobs, |job| {
        job.each_name("job");
        job.as_name("jobs");
        job.index(1);
        job.read(discard(), 1..=1); // the number of modes
        let n_successors = job.read("n_successors", lit(0)..=n_jobs - 1);
        let successor = job.read("successor", ty(lit(2)..=n_jobs.ex()).dim(n_successors));
        (job.record(), n_successors, successor)
    });
    b.check(distinct(jobs.get(successor)))
        .message("a job lists a successor twice");
    b.check(jobs.at(n_jobs - 1).get(n_successors).eq(0))
        .message("the supersink must have no successors");

    b.line(stars());
    b.line("REQUESTS/DURATIONS:");
    b.line(pattern!(
        "jobnr. mode duration {rest}",
        rest = rest_of_line()
    ));
    b.line(pattern!("-{rest}", rest = rest_of_line()));
    let n_resources = b.let_("n_resources", n_renewable + n_nonrenewable + n_doubly);
    let (requests, duration, request) = b.repeat(n_jobs, |job| {
        job.as_name("requests");
        job.index(1);
        job.read(discard(), 1..=1); // the mode
        let duration = job.read("duration", 0..);
        let request = job.read("request", ty(0..).dim(n_resources));
        (job.record(), duration, request)
    });
    let first = requests.at(0).get(duration);
    let last = requests.at(n_jobs - 1).get(duration);
    b.check(first.eq(0) & last.eq(0))
        .message("the supersource and the supersink must have duration 0");
    b.check(sum_over(over(duration).named("d"), |d| d).le(gecode::INT_MAX))
        .message("the total duration is too large");

    b.line(stars());
    b.line("RESOURCEAVAILABILITIES:");
    b.line(pattern!("{rest}", rest = rest_of_line()));
    let capacity = b.read("capacity", ty(0..).dim(n_resources));
    b.line(stars());
    Ok(Psplib {
        spec: b.build()?,
        n_jobs,
        horizon,
        n_resources,
        successor,
        duration,
        request,
        capacity,
    })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let psplib = psplib()?;
    let path = "formats/psplib/cases/four-jobs/input.txt";
    let data = psplib.spec.read_path(path, &Params::new())?;
    let n_jobs: i64 = data.get(psplib.n_jobs);
    let horizon: i64 = data.get(psplib.horizon);
    let n_resources: i64 = data.get(psplib.n_resources);
    println!("{n_jobs} jobs, horizon {horizon}");
    println!(
        "{n_resources} resources with capacities {:?}",
        data.get(psplib.capacity)
    );
    let successors = data.get(psplib.successor).rows();
    let requests = data.get(psplib.request).rows();
    let jobs = successors.zip(data.get(psplib.duration)).zip(requests);
    for (number, ((successors, duration), requests)) in (1..).zip(jobs) {
        println!(
            "job {number}: duration {duration}, requests {requests:?}, successors {successors:?}"
        );
    }
    Ok(())
}
