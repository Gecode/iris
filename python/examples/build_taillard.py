from __future__ import annotations

from typing import NamedTuple

import gecode_iris as iris
import gecode_iris.build as ib


class Taillard(NamedTuple):
    """A reader for Taillard's flow shop and job shop instances. A file holds
    several instances, each keyed by its (time) seed; the label line before
    the counts tells the two kinds apart. Only a job shop has a machine seed
    and machine orders, and the two kinds store durations transposed."""

    spec: iris.Spec
    shop: ib.RecordField[iris.Record]
    jobs: ib.IntField[int]
    machines: ib.IntField[int]
    seed: ib.IntField[int]
    upper: ib.IntField[int]
    lower: ib.IntField[int]
    machine_seed: ib.IntField[int | None]
    duration_by_machine: ib.MatrixField[iris.Matrix[int] | None]
    duration_by_job: ib.MatrixField[iris.Matrix[int] | None]
    order: ib.MatrixField[iris.Matrix[int] | None]


FLOW_SHOP = "number of jobs, number of machines, initial seed, upper bound and lower bound :"
JOB_SHOP = "Nb of jobs, Nb of Machines, Time seed, Machine seed, Upper bound, Lower bound"


def read_count(reader: ib.Read0[ib.Required]) -> ib.IntField[int]:
    return reader.read(ib.int_range(1))


def taillard() -> Taillard:
    b = ib.SpecBuilder("taillard")
    count = b.define_type("Count", read_count)
    with b.instances() as instance:
        with instance.field("shop").choice() as shop:
            with shop.line("flow") as flow:
                flow.pattern(FLOW_SHOP)
                jobs = flow.capture("jobs", count)
                machines = flow.capture("machines", count)
                seed = flow.capture("seed", ib.int_)
                upper = flow.capture("upper", ib.int_)
                lower = flow.capture("lower", ib.int_)
                flow.line((jobs, " ", machines, " ", seed, " ", upper, " ", lower))
                flow.line("processing times :")
                durations = ib.matrix(machines, jobs, ib.int_range(0), strict=True)
                duration_by_machine = flow.field("duration_by_machine").read(durations)
            with shop.line("job") as job:
                job.pattern(JOB_SHOP)
                # The same fields as a flow shop's, so their handles read either kind.
                jobs = job.capture("jobs", count)
                machines = job.capture("machines", count)
                seed = job.capture("seed", ib.int_)
                machine_seed = job.capture("machine_seed", ib.int_)
                upper = job.capture("upper", ib.int_)
                lower = job.capture("lower", ib.int_)
                job.line(
                    (jobs, " ", machines, " ", seed, " ", machine_seed, " ", upper, " ", lower)
                )
                job.line("Times")
                durations = ib.matrix(jobs, machines, ib.int_range(0), strict=True)
                duration_by_job = job.field("duration_by_job").read(durations)
                job.line("Machines")
                machine = ib.int_range(1, machines).subtract(1)
                order = job.field("order").read(ib.matrix(jobs, machines, machine, strict=True))
                job.check(ib.over(order).all(ib.distinct), "machine repeated")
        instance.check(lower <= upper, "bounds reversed")
        instance.key(seed)
    return Taillard(
        b.build(),
        shop.record,
        b.required(jobs),
        b.required(machines),
        b.required(seed),
        b.required(upper),
        b.required(lower),
        machine_seed,
        duration_by_machine,
        duration_by_job,
        order,
    )


def main() -> None:
    problem = taillard()
    # A seed is an int key; index=1 selects the same, second, instance.
    second = problem.spec.read("formats/taillard/cases/flow-shop-second/input.txt", key=5678)
    job_shop = problem.spec.read("formats/taillard/cases/job-shop/input.txt")
    for data in [second, job_shop]:
        kind = iris.tag(data[problem.shop])
        size = f"{data[problem.jobs]} jobs on {data[problem.machines]} machines"
        bounds = f"{data[problem.lower]}..{data[problem.upper]}"
        print(f"{kind} shop {data[problem.seed]}: {size}, bounds {bounds}")
        print(f"  machine seed {data[problem.machine_seed]}")
        for name, handle in [
            ("by machine", problem.duration_by_machine),
            ("by job", problem.duration_by_job),
            ("machine order", problem.order),
        ]:
            matrix = data[handle]
            if matrix is not None:
                print(f"  {name} {matrix.to_list()}")

    print("catalog:")
    for entry in problem.spec.catalog("formats/taillard/cases/job-shop-catalog/input.txt"):
        rejection = entry.rejection
        verdict = "ok" if rejection is None else f"{rejection.code} {rejection.message}"
        print(f"  {entry.index} seed {entry.key}: {verdict}")


if __name__ == "__main__":
    main()
