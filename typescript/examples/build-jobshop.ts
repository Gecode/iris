import { readFileSync } from "node:fs";
import { basename } from "node:path";
import { IrisError } from "gecode-iris";
import { distinct, p, range, spec, until, word, type SpecBuilder } from "gecode-iris/build";

/**
 * Reads OR-Library and JSPLIB files: instances of a header line with the
 * numbers of jobs and machines, then one line per job of machine and
 * duration pairs. An OR-Library instance has a name.
 */
export function jobshop(b: SpecBuilder) {
  b.comment("#", "+++");
  b.ignoreBlankLines();
  return b.instances((i) => {
    const nJobs = i.capture("n_jobs", range(1));
    const nMachines = i.capture("n_machines", range(1));
    const name = i.sections(until(p`${nJobs} ${nMachines}`), { skipOther: true }, (s) =>
      s.arm("name", ["instance"]).optional().read(word()),
    );
    const [, { machine, duration }] = i
      .field("jobs")
      .each(nJobs)
      .line()
      .block((job) => {
        const [, step] = job
          .field("steps")
          .each(nMachines)
          .block((s) => ({
            machine: s.field("machine").read(range(0).below(nMachines)),
            duration: s.field("duration").read(range(0)),
          }));
        job.check(distinct(step.machine), "a job uses a machine twice");
        return step;
      });
    i.key(name);
    return { name, nJobs, nMachines, machine, duration };
  });
}

if (import.meta.main) {
  const [shop, { name, nJobs, nMachines, machine, duration }] = spec(jobshop);
  const cases = [
    ["or-library", { selector: { key: "handmade-or" } }],
    ["jsplib", {}],
  ] as const;
  for (const [example, options] of cases) {
    const path = `formats/jobshop/cases/${example}/input.txt`;
    const data = shop.read(readFileSync(path), path, options);
    const size = `${data.get(nJobs)} jobs on ${data.get(nMachines)} machines`;
    console.log(`${data.get(name) ?? "unnamed"}: ${size}`);
    const durations = data.get(duration);
    for (const [job, machines] of data.get(machine).entries()) {
      const pairs = machines.map((m, step) => `(${m}, ${durations[job]?.[step]})`);
      console.log(`  job ${job}: ${pairs.join(" ")}`);
    }
  }

  const invalid = "formats/jobshop/cases/duplicate-machine/input.txt";
  try {
    shop.read(readFileSync(invalid), invalid, { selector: { key: "handmade-invalid" } });
  } catch (error) {
    if (!(error instanceof IrisError)) throw error;
    const at = error.inputSpan;
    console.log(`\n${error.code} at ${at?.origin}:${at?.line}:${at?.column}`);
    console.log(`path ${JSON.stringify(error.path)}`);
    // The call site is the line of the distinct check in jobshop().
    console.log(`call site: ${basename(error.callSite?.file ?? "")}:${error.callSite?.line}`);
  }
}
