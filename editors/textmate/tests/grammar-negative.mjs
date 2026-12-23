import { readFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';

// conformance/README.md, "Checking the formal grammar": primary rejection codes.
const rejectionCodes01 = new Set([
  'E-SPEC-STRING', 'E-SPEC-NUMBER', 'E-SPEC-CHARACTER', 'E-SPEC-UTF8',
  'E-SPEC-SYNTAX', 'E-SPEC-PLACEMENT', 'E-SPEC-PATTERN',
  'E-SPEC-UNKNOWN-TYPE', 'E-SPEC-NESTING',
]);
const rejectionCodes10 = new Set([
  'E-SPEC-UTF8', 'E-SOURCE-CHARACTER', 'E-SOURCE-STRING', 'E-SOURCE-SYNTAX',
]);

// Reader specs are Iris 1.0 unless they lie under one of these roots, which
// still hold Iris 0.1: the frozen suite, Gecode's examples, the suspended
// Java modules, the site's examples and this grammar's 0.1 corpus and
// assertions. The corpus's 1.0 directory is Iris 1.0.
const iris01Roots = [
  'conformance/cases/0.1/',
  'rust/iris-syntax/tests/fixtures/gecode/',
  'java/release-check/',
  'java/iris-views/',
  'site/examples/',
  'editors/textmate/tests/corpus/',
  'editors/textmate/tests/assertions/scopes.iris',
];
const iris10Roots = ['editors/textmate/tests/corpus/1.0/'];

/** The language version, '0.1' or '1.0', of the reader spec at a repository path. */
export function languageVersion(path) {
  const under = roots => roots.some(root => path.startsWith(root));
  return under(iris10Roots) || !under(iris01Roots) ? '1.0' : '0.1';
}

export async function isGrammarNegative(root, path) {
  if (!path.startsWith('conformance/cases/') && !path.startsWith('formats/')) return false;
  let expected;
  try {
    expected = await readFile(join(root, dirname(path), 'error.json'), 'utf8');
  } catch (error) {
    if (error.code === 'ENOENT') return false;
    throw error;
  }
  const codes = languageVersion(path) === '1.0' ? rejectionCodes10 : rejectionCodes01;
  return codes.has(JSON.parse(expected).code);
}
