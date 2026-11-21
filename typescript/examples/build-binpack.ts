import { readFileSync } from "node:fs";
import { atLeast, num, p, range, spec } from "gecode-iris/build";

/**
 * Reads an OR-Library bin packing file. A file holds several problems, and
 * each is an instance named by its identifier, such as `u120_00`.
 */
export function binpack() {
  return spec("binpack", (b) => {
    const problems = b.capture("problems", atLeast(1));
    b.line(p`${problems}`);
    return b.instances((i) => {
      const name = i.capture("name");
      i.line(p`${name}`);
      // The triplet files write the capacity and the sizes with one decimal,
      // so both are num: int in the uniform files and float in the triplet
      // files.
      const capacity = i.capture("capacity", num);
      const nItems = i.capture("n_items", atLeast(1));
      const bestBins = i.capture("best_bins", range(1, nItems));
      i.line(p`${capacity} ${nItems} ${bestBins}`);
      const items = i.repeat(nItems, (item) => {
        const size = item.capture("size", num);
        item.line(p`${size}`);
        item.check(
          size.gt(0).and(size.le(capacity)),
          "an item must be larger than 0 and fit in a bin",
        );
        return { size };
      });
      return { name, capacity, nItems, bestBins, size: items.size };
    });
  });
}

if (import.meta.main) {
  const problem = binpack();
  for (const [example, params] of [
    ["uniform-by-name", { instance: "u8_01" }],
    ["triplets", {}],
  ] as const) {
    const data = problem.read(readFileSync(`formats/binpack/cases/${example}/input.txt`), params);
    console.log(`${data.name}: ${data.nItems} items`);
    console.log(`  capacity ${data.capacity}, at best ${data.bestBins} bins`);
    console.log(`  sizes ${data.size.join(" ")}`);
  }
}
