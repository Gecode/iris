// The forms in which a reader spec nests, on the stack that Node.js gives by
// default. The browser and workerd smoke tests check them on theirs.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import * as iris from "gecode-iris";
import { checkNesting } from "./smoke/nesting.js";
import { nestingPath } from "./smoke/opening.ts";

test("every form reads at the maximum of nesting and stops above it", () => {
  const { forms, failures } = checkNesting(iris, readFileSync(nestingPath, "utf8"));
  assert.ok(forms > 0);
  assert.deepEqual(failures, []);
});
