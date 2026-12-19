// Checked number conversions that the smoke tests of every runtime make: a
// column of the opening job shop as an Int32Array, narrowed scalars, a view's
// bigint, and the NarrowingError of an int beyond the safe range of number.
// Each fixture passes the module it loaded, so that ESM, require(), browser
// and workerd entries are each checked through their own exports.
export function checkedConversions(iris, data) {
  const { NarrowingError, Spec, narrow } = iris;
  const durations = data.column(["jobs", "steps", "duration"]);
  const wide = Spec.parse("x: int", "wide.iris").read("9007199254740993", "wide.txt");
  let misfit = null;
  try {
    wide.get(["x"]);
  } catch (error) {
    if (error instanceof NarrowingError) {
      misfit = { path: error.path, target: error.target, value: String(error.value) };
    }
  }
  return {
    durations: Array.from(durations.toTypedArray("int32")),
    offsets: durations.offsets.map((bounds) => Array.from(bounds)),
    n: narrow(data.root, "n", "uint8"),
    wide: String(narrow(wide.root, "x", "int64")),
    view: typeof wide.root.x,
    misfit,
  };
}
