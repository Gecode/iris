import { NarrowingError, Spec, narrow } from "gecode-iris";

const spec = Spec.parse("big: int\nrow: [2] int\n");
const data = spec.read("9007199254740993 1 -9223372036854775808");

// Copies give numbers, and an int beyond Number.MAX_SAFE_INTEGER throws.
try {
  data.get(["big"]);
} catch (error) {
  if (!(error instanceof NarrowingError)) throw error;
  console.log(error.message);
  console.log(error.path, error.value, error.target);
}
console.log(data.get(["big"], { bigint: true }));
console.log(data.toObject({ bigint: true }));

// Views give bigints, and narrow checks one value against a target type.
console.log(data.root.big, narrow(data.root, ["row", 0], "int8"));
try {
  data.column(["row"]).toTypedArray("int32");
} catch (error) {
  if (!(error instanceof NarrowingError)) throw error;
  console.log(error.message);
}
console.log(data.column(["row"]).toTypedArray());
