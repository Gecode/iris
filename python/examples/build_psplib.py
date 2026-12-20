from __future__ import annotations

from typing import NamedTuple

import gecode_iris as iris
import gecode_iris.build as ib


class Psplib(NamedTuple):
    """A PSPLIB reader for single-mode resource-constrained project
    scheduling: the jobs between a source and a sink, with their successors,
    durations and resource requests, and the capacity of each resource."""

    spec: iris.Spec
    jobs: ib.IntField[int]
    horizon: ib.IntField[int]
    successors: ib.IntField[list[list[int]]]
    duration: ib.IntField[list[int]]
    demand: ib.IntField[list[list[int]]]
    capacity: ib.IntField[list[int]]


def read_count(reader: ib.Read0[ib.Required]) -> ib.IntField[int]:
    return reader.read(ib.int_range(0))


@ib.track_caller
def read_job_number(job: ib.Scope1[ib.Required], index: ib.IntExpr) -> None:
    """The job's number, which counts from 1, and its single mode."""
    number = job.field("id").read(ib.int_)
    job.check(number == index + 1, "wrong job number")
    job.discard().read(ib.int_range(1, 1))


@ib.track_caller
def read_labels(labels: ib.Scope0[ib.Required], letter: str, count: ib.IntExpr) -> None:
    """``count`` resource labels such as ``R 1  R 2``, numbered from 1."""
    group, index = labels.discard().each_as(count)
    with group.block() as label:
        label.expect(letter)
        number = label.field("k").read(ib.int_)
        label.check(number == index + 1, f"wrong {letter}")


def psplib() -> Psplib:
    b = ib.SpecBuilder("psplib")
    count = b.define_type("Count", read_count)
    b.line_of("*")
    b.line(("file with basedata : ", b.capture("basedata", ib.word)))
    b.line(("initial value random generator : ", b.capture("seed", ib.int_)))
    b.line_of("*")
    b.line(("projects : ", ib.discard_capture(ib.int_range(1, 1))))
    jobs = b.capture("jobs", count)
    b.line(("jobs (incl. supersource/sink ) : ", jobs))
    b.check(jobs >= 3, "project needs a job")
    horizon = b.capture("horizon", count)
    b.line(("horizon : ", horizon))
    b.line("RESOURCES")
    renewable = b.capture("renewable", count)
    b.line(("- renewable : ", renewable, " R"))
    nonrenewable = b.capture("nonrenewable", count)
    b.line(("- nonrenewable : ", nonrenewable, " N"))
    doubly = b.capture("doubly", count)
    b.line(("- doubly constrained : ", doubly, " D"))
    resources = b.let("resources", renewable + nonrenewable + doubly)
    b.line_of("*")

    b.line("PROJECT INFORMATION:")
    b.line("pronr. #jobs rel.date duedate tardcost MPM-Time")
    project_number = ib.discard_capture(ib.int_range(1, 1))
    actual = b.capture("actual", count)
    release = b.capture("release", count)
    due = b.capture("due", count)
    cost = b.capture("cost", count)
    mpm = b.capture("mpm", count)
    b.line((project_number, " ", actual, " ", release, " ", due, " ", cost, " ", mpm))
    b.check(actual == jobs - 2, "wrong job count")
    b.line_of("*")

    b.line("PRECEDENCE RELATIONS:")
    b.line("jobnr. #modes #successors successors")
    precedence, index = b.field("precedence").each_as(jobs)
    with precedence.line().block() as job:
        read_job_number(job, index)
        successors = job.field("successors").count(0, below=jobs).read(ib.int_range(2, jobs))
        job.check(ib.distinct(successors), "duplicate successor")
    sink = job.record.at(jobs - 1)
    b.check(ib.size(sink.get(successors)) == 0, "sink has successors")
    b.line_of("*")

    def read_resource_labels(reader: ib.Read0[ib.Required]) -> ib.RecordField[iris.Record]:
        with reader.block() as labels:
            read_labels(labels, "R", renewable)
            read_labels(labels, "N", nonrenewable)
            read_labels(labels, "D", doubly)
        return labels.record

    resource_labels = b.define_type("ResourceLabels", read_resource_labels)
    b.line("REQUESTS/DURATIONS:")
    with b.line_block() as header:
        for title in ["jobnr.", "mode", "duration"]:
            header.expect(title)
        header.discard().read(resource_labels)
    b.line_of("-")
    requests, index = b.field("requests").each_as(jobs)
    with requests.line().block() as request:
        read_job_number(request, index)
        duration = request.field("duration").read(count)
        demand = request.field("demand").each(resources).read(count)
    first, last = request.record.at(0), request.record.at(jobs - 1)
    b.check((first.get(duration) == 0) & (last.get(duration) == 0), "nonzero endpoint")
    b.line_of("*")

    b.line("RESOURCEAVAILABILITIES:")
    b.discard().line().read(resource_labels)
    capacity = b.field("capacity").line().each(resources).read(count)
    b.line_of("*")
    return Psplib(b.build(), jobs, horizon, successors, duration, demand, capacity)


def main() -> None:
    project = psplib()
    data = project.spec.read("formats/psplib/cases/four-jobs/input.txt")
    print(f"{data[project.jobs]} jobs, horizon {data[project.horizon]}")
    print(f"capacities {data[project.capacity]}")
    jobs = zip(data[project.successors], data[project.duration], data[project.demand], strict=True)
    for number, (successors, duration, demand) in enumerate(jobs, start=1):
        print(f"job {number}: duration {duration}, demand {demand}, successors {successors}")


if __name__ == "__main__":
    main()
