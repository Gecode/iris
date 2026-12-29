/** The package's exports that the check uses. */
type Iris = Pick<typeof import("gecode-iris"), "IrisError" | "ResourceStop" | "Spec">;

/**
 * Checks every form of nesting in `table`, the text of
 * `conformance/nesting.toml`, and returns the number of forms and the
 * failures.
 */
export function checkNesting(
  iris: Iris,
  table: string,
): { readonly forms: number; readonly failures: readonly string[] };
