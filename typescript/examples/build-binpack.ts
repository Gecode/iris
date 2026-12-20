import { readFileSync } from "node:fs";
import { basename } from "node:path";
import { decimal, over, p, range, spec, sum, ty, word, type SpecBuilder } from "gecode-iris/build";

/**
 * Reads bin packing instances in the format of the OR-Library: the number
 * of instances, then for each its name, a line with the bin capacity, the
 * number of items and the best known number of bins, and one item size per
 * line. Sizes are decimals with one place, read in tenths.
 */
export function binpack(b: SpecBuilder) {
  const count = b.defineType("Count", (r) => r.read(range(1)));
  const tenthsType = b.defineType("Tenths", (r) => r.read(decimal(1).gt(0)));
  const problems = b.field("problems").line().read(ty(count));
  return b.instances((i) => {
    i.count(problems);
    const name = i.field("name").line().read(word());
    const capacity = i.capture("capacity", ty(tenthsType).scalar());
    const n = i.capture("n", ty(count).scalar());
    const bestBins = i.capture("best_bins", ty(count).scalar());
    i.line(p`${capacity} ${n} ${bestBins}`);
    i.check(bestBins.le(n), "more bins than items");
    const sizes = i.field("sizes").each(n).line().read(ty(tenthsType));
    i.check(
      over(sizes)
        .named("s")
        .all((s) => s.le(capacity)),
      "item does not fit",
    );
    i.check(sum(sizes).le(bestBins.times(capacity)), "too much for the stated bins");
    i.key(name);
    return { name, capacity, n, bestBins, sizes };
  });
}

/** A size or capacity in tenths, as a decimal. */
function tenths(value: number): string {
  return String(value / 10);
}

if (import.meta.main) {
  const [packing, { name, capacity, n, bestBins, sizes }] = spec(binpack);
  const triplets = "formats/binpack/cases/triplets/input.txt";
  const data = packing.read(readFileSync(triplets), triplets);
  console.log(`${data.get(name)}: ${data.get(n)} items`);
  console.log(`  capacity ${tenths(data.get(capacity))}, at best ${data.get(bestBins)} bins`);
  console.log(`  sizes ${data.get(sizes).map(tenths).join(" ")}`);

  // A catalog lists every instance with its key, and the first failed check of each.
  const path = "formats/binpack/cases/catalog/input.txt";
  for (const entry of packing.catalog(readFileSync(path), path)) {
    const { rejection } = entry;
    console.log(`${entry.key?.value}: ${rejection === null ? "accepted" : rejection.message}`);
    if (rejection !== null) {
      const at = rejection.inputSpan;
      console.log(
        `  ${rejection.code} at ${at?.line}:${at?.column}, path ${JSON.stringify(rejection.path)}`,
      );
      console.log(
        `  call site: ${basename(rejection.callSite?.file ?? "")}:${rejection.callSite?.line}`,
      );
    }
  }
}
