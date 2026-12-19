use gecode_iris::build::{D1, D2, Field, Int, Record, SpecBuilder, distinct, lit, range};

pub struct Handles {
    pub n: Field<Int>,
    pub jobs: Field<Record, D1>,
    pub jobs_m: Field<Int, D1>,
    pub jobs_steps: Field<Record, D2>,
    pub jobs_steps_machine: Field<Int, D2>,
    pub jobs_steps_duration: Field<Int, D2>,
}

pub fn builder() -> (SpecBuilder, Handles) {
    let b = SpecBuilder::new();
    let n = b.field("n").read(range(lit(1)..));
    let (jobs, (m, steps, machine, duration)) = b.field("jobs").each(n).line().block(|s| {
        let m = s.field("m").read(range(lit(0)..));
        let (steps, (machine, duration)) = s.field("steps").each(m).block(|s| {
            let machine = s.field("machine").read(range(lit(0)..lit(m)));
            let duration = s.field("duration").read(range(lit(0)..));
            (machine, duration)
        });
        s.check(distinct(machine), "machine used twice");
        (m, steps, machine, duration)
    });
    let handles = Handles {
        n,
        jobs,
        jobs_m: m,
        jobs_steps: steps,
        jobs_steps_machine: machine,
        jobs_steps_duration: duration,
    };
    (b, handles)
}

fn main() {
    let (b, _) = builder();
    print!("{}", b.source());
}
