// The types of checked.js, which the fixtures load as JavaScript.
import type * as iris from "gecode-iris";

export declare function checkedConversions(
  module: Pick<typeof iris, "NarrowingError" | "Spec" | "narrow">,
  data: iris.Data,
): unknown;
