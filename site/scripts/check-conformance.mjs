// Checks that conformance/results holds a well-formed counts file for every
// implementation, and that each still describes the current case tree: the
// same cases per operation and per area, and the same case digest. It runs no
// driver; each implementation's CI workflow checks the counts themselves.
import { currentCaseSet, loadConformanceResults, staleness } from './conformance-results.mjs';

const caseSet = await currentCaseSet();
const results = await loadConformanceResults();
const failures = results.flatMap(({ path, counts }) =>
  staleness(counts, caseSet).map(problem => `${path}: ${problem}; run the suite again with --counts-json`));
console.log(`Checked ${results.length} conformance counts against ${caseSet.total} cases (${caseSet.digest}).`);
if (failures.length > 0) {
  console.error(failures.join('\n'));
  process.exitCode = 1;
}
