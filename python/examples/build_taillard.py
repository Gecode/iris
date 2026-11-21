from __future__ import annotations

from typing import NamedTuple

import gecode_iris as iris
import gecode_iris.build as ib


class Taillard(NamedTuple):
    """A reader for Taillard's flow shop and job shop instances. A file holds
    several instances, each named by its (time) seed; the label line before the
    counts tells the two kinds apart. A flow shop instance has no machine
    orders."""

    spec: iris.Spec
    name: ib.IntField[int | None]
    n_jobs: ib.IntField[int | None]
    n_machines: ib.IntField[int | None]
    upper_bound: ib.IntField[int | None]
    lower_bound: ib.IntField[int | None]
    duration: ib.IntField[list[list[int]] | None]
    machine: ib.IntField[list[list[int]] | None]


FLOW_SHOP = "number of jobs, number of machines, initial seed, upper bound and lower bound :"
JOB_SHOP = "Nb of jobs, Nb of Machines, Time seed, Machine seed, Upper bound, Lower bound"


def taillard() -> Taillard:
    b = ib.SpecBuilder("taillard")
    with b.instances() as i:
        # Both kinds of instance define these entries, each in its own arm.
        name = i.forward("name", ib.IntField[int | None])
        n_jobs = i.forward("n_jobs", ib.IntField[int | None])
        n_machines = i.forward("n_machines", ib.IntField[int | None])
        upper_bound = i.forward("upper_bound", ib.IntField[int | None])
        lower_bound = i.forward("lower_bound", ib.IntField[int | None])
        duration = i.forward("duration", ib.IntField[list[list[int]] | None])
        counts = (ib.bind(n_jobs, ib.at_least(1)), " ", ib.bind(n_machines, ib.at_least(1)), " ")
        bounds = (ib.bind(upper_bound, ib.int_), " ", ib.bind(lower_bound, ib.int_))
        with i.sections() as s:
            with s.arm(FLOW_SHOP, optional=True, last=True) as a:
                seed = a.capture("seed", ib.int_)
                a.line((*counts, seed, " ", *bounds))
                a.let(name, seed)
                a.line("processing times :")
                # One row per machine, one column per job
                a.read(duration, ib.at_least(0).dims(n_machines, n_jobs))
            with s.arm(JOB_SHOP, optional=True, last=True) as a:
                time_seed = a.capture("time_seed", ib.int_)
                machine_seed = a.capture("machine_seed", ib.int_)
                a.line((*counts, time_seed, " ", machine_seed, " ", *bounds))
                a.let(name, time_seed)
                a.line("Times")
                a.read(duration, ib.at_least(0).dims(n_jobs, n_machines))
                a.line("Machines")
                with a.repeat(n_jobs) as job:
                    job.as_name("jobs")
                    machines = ib.int_range(1, n_machines).dims(n_machines).offset(-1)
                    machine = job.read("machine", machines)
                a.check(
                    ib.distinct(job.record[machine]),
                    "a job uses a machine twice; each job must use every machine once",
                )

        i.check(lower_bound <= upper_bound, "the lower bound exceeds the upper bound")
        i.check(ib.sum(duration) <= ib.gecode.INT_MAX, "the total duration is too large")
    return Taillard(
        b.build(), name, n_jobs, n_machines, upper_bound, lower_bound, duration, machine
    )


def main() -> None:
    problem = taillard()
    # A number selects an instance by its position, so a seed is no selector.
    reads = [("flow-shop-second", {"instance": "2"}), ("job-shop", {})]
    for case, params in reads:
        data = problem.spec.read(f"formats/taillard/cases/{case}/input.txt", params=params)
        size = f"{data[problem.n_jobs]} jobs on {data[problem.n_machines]} machines"
        bounds = f"{data[problem.lower_bound]}..{data[problem.upper_bound]}"
        print(f"instance {data[problem.name]}: {size}, bounds {bounds}")
        durations = data[problem.duration]
        assert durations is not None  # each kind of instance reads them
        for row in durations:
            print(f"  durations {row}")
        machines = data[problem.machine]
        if machines is not None:
            for row in machines:
                print(f"  machines {row}")


if __name__ == "__main__":
    main()
