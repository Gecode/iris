import { readFileSync } from "node:fs";
import {
  distinct,
  int,
  matrix,
  over,
  p,
  range,
  spec,
  ty,
  type SpecBuilder,
} from "gecode-iris/build";

const FLOW_SHOP = "number of jobs, number of machines, initial seed, upper bound and lower bound :";
const JOB_SHOP = "Nb of jobs, Nb of Machines, Time seed, Machine seed, Upper bound, Lower bound";

/**
 * Reads Taillard's flow shop and job shop instances. A file holds several
 * instances, each keyed by its (time) seed, and the label line before the
 * counts tells the two kinds apart. A flow shop instance has durations by
 * machine; a job shop instance has durations and machine orders by job.
 */
export function taillard(b: SpecBuilder) {
  const count = b.defineType("Count", (r) => r.read(range(1)));
  return b.instances((i) => {
    const [shop, arms] = i.field("shop").choice((c) => ({
      flow: c.line("flow", (s) => {
        s.pattern(p`${FLOW_SHOP}`);
        const jobs = s.capture("jobs", ty(count).scalar());
        const machines = s.capture("machines", ty(count).scalar());
        const seed = s.capture("seed", int());
        const upper = s.capture("upper", int());
        const lower = s.capture("lower", int());
        s.line(p`${jobs} ${machines} ${seed} ${upper} ${lower}`);
        s.line(p`processing times :`);
        return s.field("duration_by_machine").read(matrix(machines, jobs, range(0)).strict());
      }),
      job: c.line("job", (s) => {
        s.pattern(p`${JOB_SHOP}`);
        const jobs = s.capture("jobs", ty(count).scalar());
        const machines = s.capture("machines", ty(count).scalar());
        const seed = s.capture("seed", int());
        const machineSeed = s.capture("machine_seed", int());
        const upper = s.capture("upper", int());
        const lower = s.capture("lower", int());
        s.line(p`${jobs} ${machines} ${seed} ${machineSeed} ${upper} ${lower}`);
        s.line(p`Times`);
        const durationByJob = s
          .field("duration_by_job")
          .read(matrix(jobs, machines, range(0)).strict());
        s.line(p`Machines`);
        const order = s
          .field("order")
          .read(matrix(jobs, machines, range(1).to(machines).subtract(1)).strict());
        s.check(
          over(order)
            .named("row")
            .all((row) => distinct(row)),
          "machine repeated",
        );
        return { jobs, machines, seed, machineSeed, upper, lower, durationByJob, order };
      }),
    }));
    const { job } = arms;
    // Both arms read these fields, so each has one path, such as shop.seed,
    // and a value whichever arm matched.
    const jobs = i.required(job.jobs);
    const machines = i.required(job.machines);
    const seed = i.required(job.seed);
    const upper = i.required(job.upper);
    const lower = i.required(job.lower);
    i.check(lower.le(upper), "bounds reversed");
    i.key(seed);
    const { machineSeed, durationByJob, order } = job;
    return {
      shop,
      jobs,
      machines,
      seed,
      machineSeed,
      upper,
      lower,
      durationByMachine: arms.flow,
      durationByJob,
      order,
    };
  });
}

if (import.meta.main) {
  const [shops, handles] = spec(taillard);
  const { jobs, machines, seed, upper, lower, durationByMachine, durationByJob, order } = handles;
  const examples = [
    ["flow-shop-second", { selector: { index: 1 } }],
    ["job-shop", {}],
  ] as const;
  for (const [example, options] of examples) {
    const path = `formats/taillard/cases/${example}/input.txt`;
    const data = shops.read(readFileSync(path), path, options);
    const bounds = `bounds ${data.get(lower)}..${data.get(upper)}`;
    const size = `${data.get(jobs)} jobs on ${data.get(machines)} machines`;
    console.log(`instance ${data.get(seed)}: ${size}, ${bounds}`);
    // A flow shop instance has durations by machine, a job shop instance by job.
    for (const row of data.get(durationByMachine) ?? []) {
      console.log(`  machine durations ${row.join(" ")}`);
    }
    for (const row of data.get(durationByJob) ?? []) {
      console.log(`  job durations ${row.join(" ")}`);
    }
    for (const row of data.get(order) ?? []) {
      console.log(`  machine order ${row.join(" ")}`);
    }
  }

  // The catalog keys each instance by its seed and keeps its first failed check.
  const path = "formats/taillard/cases/job-shop-catalog/input.txt";
  for (const { key, rejection } of shops.catalog(readFileSync(path), path)) {
    const verdict = rejection === null ? "accepted" : `rejected, ${rejection.message}`;
    console.log(`seed ${key?.value}: ${verdict}`);
    if (rejection !== null) {
      console.log(
        `  at ${JSON.stringify(rejection.path)}, input line ${rejection.inputSpan?.line}`,
      );
    }
  }
}
