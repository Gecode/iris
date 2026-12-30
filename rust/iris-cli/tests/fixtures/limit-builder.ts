import { int, name, range, SpecBuilder, type Field } from "gecode-iris/build";

export interface Handles {
  readonly n: Field<"int", 0, "required">;
  readonly values: Field<"int", 1, "required">;
}

export function builder(): [SpecBuilder, Handles] {
  const b = new SpecBuilder();
  const limit = b.paramOr("limit", range(1), name("Gecode").member("max_int"));
  const n = b.field("n").read(range(1).to(limit));
  const values = b.field("values").each(n).read(int());
  const handles: Handles = {
    n,
    values,
  };
  return [b, handles];
}

if (import.meta.main) {
  const [b] = builder();
  process.stdout.write(b.source());
}
