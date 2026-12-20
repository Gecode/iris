import { readFileSync } from "node:fs";
import {
  discardCapture,
  distinct,
  int,
  p,
  range,
  size,
  spec,
  trackCaller,
  ty,
  word,
  type Field,
  type Index,
  type Scope,
  type SpecBuilder,
} from "gecode-iris/build";

type Count = Field<"int", 0, "required">;

/**
 * `_: [count as i] { expect "R", k: int, check k == i + 1 "wrong R" }`:
 * the labels "R 1", "R 2" and so on of one kind of resource.
 */
const labels = trackCaller((scope: Scope<0, "required">, count: Count, letter: string): void => {
  const [label, i] = scope.discard().eachAs(count);
  label.block((l) => {
    l.expect(letter);
    const k = l.field("k").read(int());
    l.check(k.eq(i.plus(1)), `wrong ${letter}`);
  });
});

/** The job number that starts a line of a job, `i + 1`, and its single mode. */
const jobNumber = trackCaller((job: Scope<1, "required">, i: Index): void => {
  const id = job.field("id").read(int());
  job.check(id.eq(i.plus(1)), "wrong job number");
  job.discard().read(range(1).to(1));
});

/**
 * Reads a single-mode resource-constrained project scheduling instance from
 * PSPLIB: a header with the numbers of jobs and resources, the successors of
 * each job, the duration and resource requests of each job, and the
 * capacity of each resource. Jobs 1 and the last are the source and the
 * sink of the project.
 */
export function psplib(b: SpecBuilder) {
  const count = b.defineType("Count", (r) => r.read(range(0)));
  // A count captured by a pattern of the header.
  const number = trackCaller((name: string): Count => b.capture(name, ty(count).scalar()));
  b.lineOf("*");
  const basedata = b.capture("basedata", word());
  b.line(p`file with basedata : ${basedata}`);
  const seed = b.capture("seed", int());
  b.line(p`initial value random generator : ${seed}`);
  b.lineOf("*");
  b.line(p`projects : ${discardCapture(range(1).to(1))}`);
  const jobs = number("jobs");
  b.line(p`jobs (incl. supersource/sink ) : ${jobs}`);
  b.check(jobs.ge(3), "project needs a job");
  const horizon = number("horizon");
  b.line(p`horizon : ${horizon}`);
  b.line(p`RESOURCES`);
  const renewable = number("renewable");
  b.line(p`- renewable : ${renewable} R`);
  const nonrenewable = number("nonrenewable");
  b.line(p`- nonrenewable : ${nonrenewable} N`);
  const doubly = number("doubly");
  b.line(p`- doubly constrained : ${doubly} D`);
  const resources = b.let("resources", renewable.plus(nonrenewable).plus(doubly));
  b.lineOf("*");
  b.line(p`PROJECT INFORMATION:`);
  b.line(p`pronr. #jobs rel.date duedate tardcost MPM-Time`);
  const actual = number("actual");
  const release = number("release");
  const due = number("due");
  const cost = number("cost");
  const mpm = number("mpm");
  b.line(p`${discardCapture(range(1).to(1))} ${actual} ${release} ${due} ${cost} ${mpm}`);
  b.check(actual.eq(jobs.minus(2)), "wrong job count");
  b.lineOf("*");
  b.line(p`PRECEDENCE RELATIONS:`);
  b.line(p`jobnr. #modes #successors successors`);
  const [precedenceJobs, i] = b.field("precedence").eachAs(jobs);
  const [precedence, successors] = precedenceJobs.line().block((job) => {
    jobNumber(job, i);
    const next = job.field("successors").count(range(0).below(jobs)).read(range(2).to(jobs));
    job.check(distinct(next), "duplicate successor");
    return next;
  });
  b.check(size(precedence.at(jobs.minus(1)).get(successors)).eq(0), "sink has successors");
  b.lineOf("*");
  const resourceLabels = b.defineType(
    "ResourceLabels",
    (r) =>
      r.block((t) => {
        labels(t, renewable, "R");
        labels(t, nonrenewable, "N");
        labels(t, doubly, "D");
      })[0],
  );
  b.line(p`REQUESTS/DURATIONS:`);
  b.lineBlock((l) => {
    l.expect("jobnr.");
    l.expect("mode");
    l.expect("duration");
    l.discard().read(ty(resourceLabels));
  });
  b.lineOf("-");
  const [requestJobs, j] = b.field("requests").eachAs(jobs);
  const [requests, { duration, demand }] = requestJobs.line().block((job) => {
    jobNumber(job, j);
    return {
      duration: job.field("duration").read(ty(count)),
      demand: job.field("demand").each(resources).read(ty(count)),
    };
  });
  b.check(
    requests
      .at(0)
      .get(duration)
      .eq(0)
      .and(requests.at(jobs.minus(1)).get(duration).eq(0)),
    "nonzero endpoint",
  );
  b.lineOf("*");
  b.line(p`RESOURCEAVAILABILITIES:`);
  b.discard().line().read(ty(resourceLabels));
  const capacity = b.field("capacity").line().each(resources).read(ty(count));
  b.lineOf("*");
  return {
    basedata,
    seed,
    jobs,
    horizon,
    renewable,
    nonrenewable,
    doubly,
    successors,
    duration,
    demand,
    capacity,
  };
}

if (import.meta.main) {
  const [project, { jobs, horizon, successors, duration, demand, capacity }] = spec(psplib);
  for (const example of ["four-jobs", "nonrenewable"]) {
    const path = `formats/psplib/cases/${example}/input.txt`;
    const data = project.read(readFileSync(path), path);
    console.log(`${example}: ${data.get(jobs)} jobs, horizon ${data.get(horizon)}`);
    console.log(`  resource capacities ${data.get(capacity).join(" ")}`);
    const [durations, demands, next] = [data.get(duration), data.get(demand), data.get(successors)];
    for (const [job, time] of durations.entries()) {
      const requests = `requests [${demands[job]?.join(", ")}]`;
      console.log(
        `  job ${job + 1}: duration ${time}, ${requests}, successors [${next[job]?.join(", ")}]`,
      );
    }
  }
}
