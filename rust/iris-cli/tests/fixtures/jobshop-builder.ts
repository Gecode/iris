import { distinct, range, SpecBuilder, type Field } from "gecode-iris/build";

export interface Handles {
  readonly n: Field<"int", 0, "required">;
  readonly jobs: Field<"record", 1, "required">;
  readonly jobs_m: Field<"int", 1, "required">;
  readonly jobs_steps: Field<"record", 2, "required">;
  readonly jobs_steps_machine: Field<"int", 2, "required">;
  readonly jobs_steps_duration: Field<"int", 2, "required">;
}

export function builder(): [SpecBuilder, Handles] {
  const b = new SpecBuilder();
  const n = b.field("n").read(range(1));
  const k1 = b.field("jobs").each(n).line();
  const [jobs, o1] = k1.block((s1) => {
    const m = s1.field("m").read(range(0));
    const k2 = s1.field("steps").each(m);
    const [steps, o2] = k2.block((s2) => {
      const machine = s2.field("machine").read(range(0).below(m));
      const duration = s2.field("duration").read(range(0));
      return { machine, duration };
    });
    s1.check(distinct(o2.machine), "machine used twice");
    return { m, steps, machine: o2.machine, duration: o2.duration };
  });
  const handles: Handles = {
    n,
    jobs,
    jobs_m: o1.m,
    jobs_steps: o1.steps,
    jobs_steps_machine: o1.machine,
    jobs_steps_duration: o1.duration,
  };
  return [b, handles];
}

if (import.meta.main) {
  const [b] = builder();
  process.stdout.write(b.source());
}
