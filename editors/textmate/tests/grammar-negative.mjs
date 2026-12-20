import { readFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';

// conformance/README.md, "Checking the formal grammar": primary rejection codes.
const rejectionCodes = new Set([
  'E-SPEC-STRING', 'E-SPEC-NUMBER', 'E-SPEC-CHARACTER', 'E-SPEC-UTF8',
  'E-SPEC-SYNTAX', 'E-SPEC-PLACEMENT', 'E-SPEC-PATTERN',
  'E-SPEC-UNKNOWN-TYPE', 'E-SPEC-NESTING',
]);
const draftRejectionCodes = new Set([
  'E-SPEC-UTF8', 'E-SOURCE-CHARACTER', 'E-SOURCE-STRING', 'E-SOURCE-SYNTAX',
]);

// The 1.0 suite, the format library and the skill's evaluation readers are
// Iris 1.0; the rest of the conformance cases are Iris 0.1.
export function isDraftCase(path) {
  return path.startsWith('conformance/cases/1.0/') || path.startsWith('formats/')
    || path.startsWith('skill/');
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
  const codes = isDraftCase(path) ? draftRejectionCodes : rejectionCodes;
  return codes.has(JSON.parse(expected).code);
}
