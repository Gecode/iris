import { readFileSync } from "node:fs";
import {
  atLeast,
  discard,
  distinct,
  gecode,
  int,
  over,
  p,
  pattern,
  range,
  restOfLine,
  spec,
  sum,
  validate,
  word,
} from "gecode-iris/build";

/** A line of asterisks between the parts of a file. */
const STARS = pattern("*", restOfLine);

/**
 * Reads a PSPLIB file for single-mode resource-constrained project
 * scheduling: each job's successors, duration and resource requests, and the
 * capacity of each resource. Jobs are numbered from 1; the first is the
 * supersource and the last the supersink.
 */
export function psplib() {
  return spec("psplib", (b) => {
    b.line(STARS);
    const basedata = b.capture("basedata", word);
    b.line(p`file with basedata : ${basedata}`);
    const seed = b.capture("seed", int);
    b.line(p`initial value random generator : ${seed}`);
    b.line(STARS);
    const projectOne = validate(range(1, 1)); // a file holds one project, number 1
    b.line(p`projects : ${projectOne}`);
    const nJobs = b.capture("n_jobs", atLeast(3));
    b.line(p`jobs (incl. supersource/sink ) : ${nJobs}`);
    const horizon = b.capture("horizon", atLeast(0));
    b.line(p`horizon : ${horizon}`);
    b.line("RESOURCES");
    const nRenewable = b.capture("n_renewable", atLeast(0));
    b.line(p`- renewable : ${nRenewable} R`);
    const nNonrenewable = b.capture("n_nonrenewable", atLeast(0));
    b.line(p`- nonrenewable : ${nNonrenewable} N`);
    const nDoubly = b.capture("n_doubly", atLeast(0));
    b.line(p`- doubly constrained : ${nDoubly} D`);
    b.line(STARS);

    b.line("PROJECT INFORMATION:");
    b.line("pronr. #jobs rel.date duedate tardcost MPM-Time");
    const nProjectJobs = b.capture("n_project_jobs", int);
    const releaseDate = b.capture("release_date", atLeast(0));
    const dueDate = b.capture("due_date", atLeast(0));
    const tardinessCost = b.capture("tardiness_cost", atLeast(0));
    const mpmTime = b.capture("mpm_time", atLeast(0));
    b.line(p`${projectOne} ${nProjectJobs} ${releaseDate} ${dueDate} ${tardinessCost} ${mpmTime}`);
    b.check(
      nProjectJobs.eq(nJobs.minus(2)),
      "#jobs must be the number of jobs without the supersource and the supersink",
    );

    b.line(STARS);
    b.line("PRECEDENCE RELATIONS:");
    b.line("jobnr. #modes #successors successors");
    const jobs = b.repeat(nJobs, (job) => {
      job.asName("jobs");
      job.eachName("job");
      job.index(1);
      job.read(discard(), range(1, 1)); // the number of modes
      const nSuccessors = job.read("n_successors", range(0, nJobs.minus(1)));
      const successor = job.read("successor", range(2, nJobs).dims(nSuccessors));
      return { record: job.record, nSuccessors, successor };
    });
    b.check(distinct(jobs.record.get(jobs.successor)), "a job lists a successor twice");
    b.check(
      jobs.record.list.at(nJobs.minus(1)).get(jobs.nSuccessors).eq(0),
      "the supersink must have no successors",
    );

    b.line(STARS);
    b.line("REQUESTS/DURATIONS:");
    b.line(p`jobnr. mode duration ${restOfLine}`);
    b.line(p`-${restOfLine}`);
    const nResources = b.let("n_resources", nRenewable.plus(nNonrenewable).plus(nDoubly));
    const requests = b.repeat(nJobs, (job) => {
      job.asName("requests");
      job.index(1);
      job.read(discard(), range(1, 1)); // the mode
      const duration = job.read("duration", atLeast(0));
      const request = job.read("request", atLeast(0).dims(nResources));
      return { record: job.record, duration, request };
    });
    const { duration, request } = requests;
    const [first, last] = [requests.record.list.at(0), requests.record.list.at(nJobs.minus(1))];
    b.check(
      first.get(duration).eq(0).and(last.get(duration).eq(0)),
      "the supersource and the supersink must have duration 0",
    );
    b.check(
      sum(over(duration, "d"), (d) => d).le(gecode.intMax),
      "the total duration is too large",
    );

    b.line(STARS);
    b.line("RESOURCEAVAILABILITIES:");
    b.line(pattern(restOfLine));
    const capacity = b.read("capacity", atLeast(0).dims(nResources));
    b.line(STARS);
    const { successor } = jobs;
    return { nJobs, horizon, nResources, successor, duration, request, capacity };
  });
}

if (import.meta.main) {
  const data = psplib().read(readFileSync("formats/psplib/cases/four-jobs/input.txt"));
  console.log(`${data.nJobs} jobs, horizon ${data.horizon}`);
  console.log(`${data.nResources} resources with capacities ${data.capacity.join(" ")}`);
  for (const [index, successors] of data.successor.entries()) {
    const requests = data.request[index] ?? [];
    console.log(
      `job ${index + 1}: duration ${data.duration[index]}, requests [${requests.join(", ")}], ` +
        `successors [${successors.join(", ")}]`,
    );
  }
}
