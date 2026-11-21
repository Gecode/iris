import { readFileSync } from "node:fs";
import { atLeast, bind, distinct, gecode, int, pattern, range, spec, sum } from "gecode-iris/build";

const FLOW_SHOP = "number of jobs, number of machines, initial seed, upper bound and lower bound :";
const JOB_SHOP = "Nb of jobs, Nb of Machines, Time seed, Machine seed, Upper bound, Lower bound";

/**
 * Reads Taillard's flow shop and job shop instances. A file holds several
 * instances, each named by its (time) seed; the label line before the counts
 * tells the two kinds apart. A flow shop instance has no machine orders.
 */
export function taillard() {
  return spec("taillard", (b) =>
    b.instances((i) => {
      // Both kinds of instance define these entries, each in its own arm.
      const maybe = { optional: true } as const;
      const name = i.forward("name", "int", maybe);
      const nJobs = i.forward("n_jobs", "int", maybe);
      const nMachines = i.forward("n_machines", "int", maybe);
      const upperBound = i.forward("upper_bound", "int", maybe);
      const lowerBound = i.forward("lower_bound", "int", maybe);
      const duration = i.forward("duration", "int", { depth: 2, optional: true });
      const counts = [bind(nJobs, atLeast(1)), " ", bind(nMachines, atLeast(1)), " "];
      const bounds = [bind(upperBound, int), " ", bind(lowerBound, int)];
      const jobShop = i.sections((s) => {
        s.arm(FLOW_SHOP, { optional: true, last: true }, (a) => {
          const seed = a.capture("seed", int);
          a.line(pattern(...counts, seed, " ", ...bounds));
          a.let(name, seed);
          a.line("processing times :");
          // One row per machine, one column per job
          a.read(duration, atLeast(0).dims(nMachines, nJobs));
        });
        return s.arm(JOB_SHOP, { optional: true, last: true }, (a) => {
          const timeSeed = a.capture("time_seed", int);
          const machineSeed = a.capture("machine_seed", int);
          a.line(pattern(...counts, timeSeed, " ", machineSeed, " ", ...bounds));
          a.let(name, timeSeed);
          a.line("Times");
          a.read(duration, atLeast(0).dims(nJobs, nMachines));
          a.line("Machines");
          const { job, machine } = a.repeat(nJobs, (r) => {
            r.asName("jobs");
            r.eachName("job");
            const machines = range(1, nMachines).dims(nMachines).offset(-1);
            return { job: r.record, machine: r.read("machine", machines) };
          });
          a.check(
            distinct(job.get(machine)),
            "a job uses a machine twice; each job must use every machine once",
          );
          return { machine };
        });
      });

      i.check(lowerBound.le(upperBound), "the lower bound exceeds the upper bound");
      i.check(sum(duration).le(gecode.intMax), "the total duration is too large");
      return { name, nJobs, nMachines, upperBound, lowerBound, duration, machine: jobShop.machine };
    }),
  );
}

if (import.meta.main) {
  const problem = taillard();
  // A number selects an instance by its position, so a seed is no selector.
  for (const [example, params] of [
    ["flow-shop-second", { instance: "2" }],
    ["job-shop", {}],
  ] as const) {
    const data = problem.read(readFileSync(`formats/taillard/cases/${example}/input.txt`), params);
    const size = `${data.nJobs} jobs on ${data.nMachines} machines`;
    console.log(`instance ${data.name}: ${size}, bounds ${data.lowerBound}..${data.upperBound}`);
    for (const row of data.duration ?? []) {
      console.log(`  durations ${row.join(" ")}`);
    }
    for (const row of data.machine ?? []) {
      console.log(`  machines ${row.join(" ")}`);
    }
  }
}
