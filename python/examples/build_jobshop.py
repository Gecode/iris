from __future__ import annotations

from pathlib import Path
from typing import NamedTuple

import gecode_iris as iris
import gecode_iris.build as ib


class Jobshop(NamedTuple):
    """A job shop reader and the entries a scheduler needs."""

    spec: iris.Spec
    name: ib.StrField[str | None]
    n_jobs: ib.IntField[int]
    n_machines: ib.IntField[int]
    machine: ib.IntField[list[list[int]]]
    duration: ib.IntField[list[list[int]]]


def jobshop() -> Jobshop:
    """Reads OR-Library and JSPLIB files, one or more instances to a file:
    wrapper lines, an optional name, a header line with the numbers of jobs
    and machines, then one line per job of machine and duration pairs."""
    b = ib.SpecBuilder("jobshop")
    b.comment("#", "+++")
    b.ignore_blank_lines()
    with b.instances() as instance:
        n_jobs = instance.capture("n_jobs", ib.int_range(1))
        n_machines = instance.capture("n_machines", ib.int_range(1))
        header = ib.until((n_jobs, " ", n_machines))
        with instance.sections(header, skip_other=True) as arms:
            name = arms.arm("name", "instance").optional().read(ib.word)
        with instance.field("jobs").each(n_jobs).line().block() as job:
            with job.field("steps").each(n_machines).block() as step:
                machine = step.field("machine").read(ib.int_range(0, below=n_machines))
                duration = step.field("duration").read(ib.int_range(0))
            job.check(ib.distinct(machine), "a job uses a machine twice")
        instance.key(name)
    return Jobshop(b.build(), name, n_jobs, n_machines, machine, duration)


def main() -> None:
    shop = jobshop()
    named = shop.spec.read("formats/jobshop/cases/or-library/input.txt", key="handmade-or")
    unnamed = shop.spec.read("formats/jobshop/cases/jsplib/input.txt")
    for data in [named, unnamed]:
        name = data[shop.name] or "unnamed"
        print(f"{name}: {data[shop.n_jobs]} jobs on {data[shop.n_machines]} machines")
        jobs = zip(data[shop.machine], data[shop.duration], strict=True)
        for job, (machines, durations) in enumerate(jobs):
            steps = zip(machines, durations, strict=True)
            print(f"  job {job}: " + ", ".join(f"m{m} for {d}" for m, d in steps))

    path = "formats/jobshop/cases/duplicate-machine/input.txt"
    try:
        shop.spec.read(path, key="handmade-invalid")
    except iris.Error as error:
        print(f"\n{error.code} at {error.origin}:{error.line}:{error.column}")
        print(error.message)
        print(f"path {error.path}")
        if error.input_span is not None:
            span = error.input_span
            token = Path(path).read_bytes()[span.start : span.stop].decode()
            print(f"token {token!r}")
        # The statement's call site: the line of the job.check call above.
        site = error.call_site
        assert site is not None
        print(f"call site: {Path(site.filename).name}:{site.line}, in {site.function}()")


if __name__ == "__main__":
    main()
