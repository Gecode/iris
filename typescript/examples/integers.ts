import { Spec } from "gecode-iris";

const spec = Spec.parse("big: int\nrow: [2] int\n");
const data = spec.read("9007199254740993 1 -9223372036854775808");

try {
  data.get(["big"]);
} catch (error) {
  if (!(error instanceof RangeError)) throw error;
  console.log(error.message);
}
console.log(data.get(["big"], { bigint: true }));
console.log(data.get(["row"], { bigint: true }));
console.log(data.toObject({ bigint: true }));
