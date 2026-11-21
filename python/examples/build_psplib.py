from __future__ import annotations

from typing import Any, NamedTuple

import gecode_iris as iris
import gecode_iris.build as ib


class Psplib(NamedTuple):
    """A PSPLIB reader for single-mode resource-constrained project scheduling:
    each job's successors, duration and resource requests, and the capacity of
    each resource. Jobs are numbered from 1; the first is the supersource and
    the last the supersink."""

    spec: iris.Spec
    n_jobs: ib.IntField[int]
    horizon: ib.IntField[int]
    n_resources: ib.IntField[int]
    successor: ib.IntField[list[list[int]]]
    duration: ib.IntField[list[int]]
    request: ib.IntField[list[list[int]]]
    capacity: ib.IntField[list[int]]


STARS = ("*", ib.rest_of_line)
"""A line of asterisks between the parts of a file."""

Column = ib.Field[Any] | ib.Part


def spaced(*columns: Column) -> tuple[str | Column, ...]:
    """A pattern of ``columns`` separated by spaces; a space in a pattern
    matches any run of white space."""
    pattern: list[str | Column] = []
    for column in columns:
        pattern += [" ", column] if pattern else [column]
    return tuple(pattern)


def psplib() -> Psplib:
    b = ib.SpecBuilder("psplib")
    b.line(STARS)
    basedata = b.capture("basedata", ib.word)
    b.line(("file with basedata : ", basedata))
    seed = b.capture("seed", ib.int_)
    b.line(("initial value random generator : ", seed))
    b.line(STARS)
    project_one = ib.validate(ib.int_range(1, 1))  # a file holds one project, number 1
    b.line(("projects : ", project_one))
    n_jobs = b.capture("n_jobs", ib.at_least(3))
    b.line(("jobs (incl. supersource/sink ) : ", n_jobs))
    horizon = b.capture("horizon", ib.at_least(0))
    b.line(("horizon : ", horizon))
    b.line("RESOURCES")
    n_renewable = b.capture("n_renewable", ib.at_least(0))
    b.line(("- renewable : ", n_renewable, " R"))
    n_nonrenewable = b.capture("n_nonrenewable", ib.at_least(0))
    b.line(("- nonrenewable : ", n_nonrenewable, " N"))
    n_doubly = b.capture("n_doubly", ib.at_least(0))
    b.line(("- doubly constrained : ", n_doubly, " D"))
    b.line(STARS)

    b.line("PROJECT INFORMATION:")
    b.line("pronr. #jobs rel.date duedate tardcost MPM-Time")
    n_project_jobs = b.capture("n_project_jobs", ib.int_)
    release_date = b.capture("release_date", ib.at_least(0))
    due_date = b.capture("due_date", ib.at_least(0))
    tardiness_cost = b.capture("tardiness_cost", ib.at_least(0))
    mpm_time = b.capture("mpm_time", ib.at_least(0))
    b.line(spaced(project_one, n_project_jobs, release_date, due_date, tardiness_cost, mpm_time))
    b.check(
        n_project_jobs == n_jobs - 2,
        "#jobs must be the number of jobs without the supersource and the supersink",
    )

    b.line(STARS)
    b.line("PRECEDENCE RELATIONS:")
    b.line("jobnr. #modes #successors successors")
    with b.repeat(n_jobs) as job:
        job.as_name("jobs")
        job.index(1)
        job.read(ib.discard(), ib.int_range(1, 1))  # the number of modes
        n_successors = job.read("n_successors", ib.int_range(0, n_jobs - 1))
        successor = job.read("successor", ib.int_range(2, n_jobs).dims(n_successors))
    jobs = job.record
    b.check(ib.distinct(jobs[successor]), "a job lists a successor twice")
    b.check(jobs.list[n_jobs - 1][n_successors] == 0, "the supersink must have no successors")

    b.line(STARS)
    b.line("REQUESTS/DURATIONS:")
    b.line(("jobnr. mode duration ", ib.rest_of_line))
    b.line(("-", ib.rest_of_line))
    n_resources = b.let("n_resources", n_renewable + n_nonrenewable + n_doubly)
    with b.repeat(n_jobs) as job:
        job.as_name("requests")
        job.index(1)
        job.read(ib.discard(), ib.int_range(1, 1))  # the mode
        duration = job.read("duration", ib.at_least(0))
        request = job.read("request", ib.at_least(0).dims(n_resources))
    requests = job.record
    b.check(
        (requests.list[0][duration] == 0) & (requests.list[n_jobs - 1][duration] == 0),
        "the supersource and the supersink must have duration 0",
    )
    b.check(ib.sum(duration, lambda d: d) <= ib.gecode.INT_MAX, "the total duration is too large")

    b.line(STARS)
    b.line("RESOURCEAVAILABILITIES:")
    b.line((ib.rest_of_line,))
    capacity = b.read("capacity", ib.at_least(0).dims(n_resources))
    b.line(STARS)
    return Psplib(b.build(), n_jobs, horizon, n_resources, successor, duration, request, capacity)


def main() -> None:
    project = psplib()
    data = project.spec.read("formats/psplib/cases/four-jobs/input.txt")
    print(f"{data[project.n_jobs]} jobs, horizon {data[project.horizon]}")
    print(f"{data[project.n_resources]} resources with capacities {data[project.capacity]}")
    jobs = zip(data[project.successor], data[project.duration], data[project.request], strict=True)
    for number, (successors, duration, requests) in enumerate(jobs, start=1):
        print(f"job {number}: duration {duration}, requests {requests}, successors {successors}")


if __name__ == "__main__":
    main()
