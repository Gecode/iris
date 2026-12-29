use gecode_iris::build::{
    BuildError, D1, D2, ExprExt, Field, Int, Scope, SpecBuilder, Str, discard_capture, distinct,
    int, lit, pattern, range, size, ty, word,
};
use gecode_iris::{Failure, Params, Spec, display_path};
use std::error::Error;

/// A PSPLIB reader and the entries a project scheduler needs. Jobs are
/// numbered from 1 in the file and from 0 in the arrays.
pub struct Psplib {
    pub spec: Spec,
    pub basedata: Field<Str>,
    pub jobs: Field<Int>,
    pub horizon: Field<Int>,
    pub renewable: Field<Int>,
    pub nonrenewable: Field<Int>,
    pub successors: Field<Int, D2>,
    pub duration: Field<Int, D1>,
    pub demand: Field<Int, D2>,
    pub capacity: Field<Int, D1>,
}

/// Reads the single-mode files (`.sm`) of PSPLIB: a fixed header, the
/// project's line, the successors of each job, the duration and resource
/// demands of each job, and the capacity of each resource. Renewable,
/// nonrenewable and doubly constrained resources are labelled `R 1`, `N 1`
/// and `D 1` in that order.
pub fn psplib() -> Result<Psplib, BuildError> {
    let b = SpecBuilder::new();
    let count = b.define_type("Count", |r| r.read(range(lit(0)..)));
    let only = || discard_capture(range(lit(1)..=lit(1)));
    b.line_of("*");
    let basedata = b.capture("basedata", word());
    b.line(pattern!("file with basedata : {basedata}"));
    let seed = b.capture("seed", int());
    b.line(pattern!("initial value random generator : {seed}"));
    b.line_of("*");
    b.line(pattern!("projects : {project}", project = only()));
    let jobs = b.capture("jobs", ty(&count).scalar());
    b.line(pattern!("jobs (incl. supersource/sink ) : {jobs}"));
    b.check(jobs.ge(3), "project needs a job");
    let horizon = b.capture("horizon", ty(&count).scalar());
    b.line(pattern!("horizon : {horizon}"));
    b.line(pattern!("RESOURCES"));
    let renewable = b.capture("renewable", ty(&count).scalar());
    b.line(pattern!("- renewable : {renewable} R"));
    let nonrenewable = b.capture("nonrenewable", ty(&count).scalar());
    b.line(pattern!("- nonrenewable : {nonrenewable} N"));
    let doubly = b.capture("doubly", ty(&count).scalar());
    b.line(pattern!("- doubly constrained : {doubly} D"));
    let resources = b.let_("resources", renewable + nonrenewable + doubly);
    b.line_of("*");
    b.line(pattern!("PROJECT INFORMATION:"));
    b.line(pattern!("pronr. #jobs rel.date duedate tardcost MPM-Time"));
    let actual = b.capture("actual", ty(&count).scalar());
    let release = b.capture("release", ty(&count).scalar());
    let due = b.capture("due", ty(&count).scalar());
    let cost = b.capture("cost", ty(&count).scalar());
    let mpm = b.capture("mpm", ty(&count).scalar());
    b.line(pattern!(
        "{project} {actual} {release} {due} {cost} {mpm}",
        project = only(),
    ));
    b.check(actual.eq(jobs - 2), "wrong job count");
    b.line_of("*");
    b.line(pattern!("PRECEDENCE RELATIONS:"));
    b.line(pattern!("jobnr. #modes #successors successors"));
    let (precedence, job) = b.field("precedence").each_as(jobs);
    let (precedence, successors) = precedence.line().block(|row| {
        let id = row.field("id").read(int());
        row.check(id.eq(job + 1), "wrong job number");
        row.discard().read(range(lit(1)..=lit(1)));
        let successors = row
            .field("successors")
            .count(lit(0)..lit(jobs))
            .read(range(lit(2)..=lit(jobs)));
        row.check(distinct(successors), "duplicate successor");
        successors
    });
    b.check(
        size(precedence.at(jobs - 1).get(successors)).eq(0),
        "sink has successors",
    );
    b.line_of("*");
    let resource_labels = b.define_type("ResourceLabels", |r| {
        r.block(|kinds| {
            labels(kinds, "R", renewable);
            labels(kinds, "N", nonrenewable);
            labels(kinds, "D", doubly);
        })
        .0
    });
    b.line(pattern!("REQUESTS/DURATIONS:"));
    b.line_block(|header| {
        header.expect("jobnr.");
        header.expect("mode");
        header.expect("duration");
        header.discard().read(ty(&resource_labels));
    });
    b.line_of("-");
    let (requests, job) = b.field("requests").each_as(jobs);
    let (requests, (duration, demand)) = requests.line().block(|row| {
        let id = row.field("id").read(int());
        row.check(id.eq(job + 1), "wrong job number");
        row.discard().read(range(lit(1)..=lit(1)));
        let duration = row.field("duration").read(ty(&count));
        let demand = row.field("demand").each(resources).read(ty(&count));
        (duration, demand)
    });
    b.check(
        requests.at(0).get(duration).eq(0) & requests.at(jobs - 1).get(duration).eq(0),
        "nonzero endpoint",
    );
    b.line_of("*");
    b.line(pattern!("RESOURCEAVAILABILITIES:"));
    b.discard().line().read(ty(&resource_labels));
    let capacity = b.field("capacity").line().each(resources).read(ty(&count));
    b.line_of("*");
    Ok(Psplib {
        spec: b.build()?,
        basedata,
        jobs,
        horizon,
        renewable,
        nonrenewable,
        successors,
        duration,
        demand,
        capacity,
    })
}

/// `_: [count as i] { expect "R", k: int, check k == i + 1 "wrong R" }`: the
/// labels `R 1`, `R 2`, ... of one kind of resource, numbered in order.
#[track_caller]
fn labels(kinds: &Scope, letter: &str, count: Field<Int>) {
    let (label, i) = kinds.discard().each_as(count);
    label.block(|label| {
        label.expect(letter);
        let k = label.field("k").read(int());
        label.check(k.eq(i + 1), &format!("wrong {letter}"));
    });
}

fn main() -> Result<(), Box<dyn Error>> {
    let psplib = psplib()?;
    for case in ["four-jobs", "nonrenewable"] {
        let path = format!("formats/psplib/cases/{case}/input.txt");
        let data = psplib.spec.read_path(&path, &Params::new())?;
        let (jobs, horizon) = (data.get(psplib.jobs), data.get(psplib.horizon));
        println!(
            "{}: {jobs} jobs, horizon {horizon}",
            data.get(psplib.basedata)
        );
        let (renewable, nonrenewable) = (data.get(psplib.renewable), data.get(psplib.nonrenewable));
        let capacity: Vec<i64> = data.get(psplib.capacity).iter().collect();
        println!("  {renewable} renewable, {nonrenewable} nonrenewable, capacities {capacity:?}");
        let successors = data.get(psplib.successors);
        let demand = data.get(psplib.demand);
        for (job, duration) in data.get(psplib.duration).iter().enumerate() {
            let requests: Vec<i64> = demand.row(job).iter().collect();
            let next: Vec<i64> = successors.row(job).iter().collect();
            println!(
                "  job {}: duration {duration}, requests {requests:?}, successors {next:?}",
                job + 1
            );
        }
    }

    let path = "formats/psplib/cases/unknown-successor/input.txt";
    let Err(Failure::Language(error)) = psplib.spec.read_path(path, &Params::new()) else {
        return Err("a successor beyond the jobs must fail".into());
    };
    println!("\n{error}");
    let path = display_path(error.path().unwrap_or_default());
    println!("code {}, path {path}", error.code.as_str());
    Ok(())
}
