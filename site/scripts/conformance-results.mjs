// The conformance counts that each implementation records in
// conformance/results, written by `iris-conformance run --counts-json`. The
// conformance page renders them, and check-conformance.mjs compares them with
// the case tree without running a driver.
import { lstat, readFile, readdir } from 'node:fs/promises';
import { resolve } from 'node:path';
import { parse as parseToml } from 'smol-toml';
import { repository } from './markdown-sources.mjs';

export const resultsDirectory = 'conformance/results';
export const operations = ['parse', 'read', 'catalog', 'dzn'];
const statuses = ['passed', 'failed', 'exempted', 'skipped'];
/** Each case root by the directory name that the counts record. */
const roots = { '0.1': 'conformance/cases/0.1', formats: 'formats' };
const gecodeDriverId = 'gecode-6.5.0-599f977b7855';

/** The implementations in table order, with the workflow that keeps each file current. */
export const implementations = [
  { id: 'rust', name: 'Rust', role: 'Reference implementation', driverId: null, workflow: 'conformance.yml' },
  { id: 'python', name: 'Python', role: 'Binds the Rust crate', driverId: null, workflow: 'python.yml' },
  { id: 'typescript', name: 'TypeScript', role: 'Runs Rust as WebAssembly', driverId: null, workflow: 'typescript.yml' },
  { id: 'cpp', name: 'C++', role: 'Native implementation', driverId: null, workflow: 'cpp.yml' },
  { id: 'java', name: 'Java and Kotlin', role: 'Native implementation; Kotlin uses the Java library', driverId: null, workflow: 'java.yml' },
  { id: 'gecode', name: 'Gecode 6.5.0', role: 'Reference, through the conformance adapter', driverId: gecodeDriverId, workflow: 'conformance.yml' },
];

/** The cases in a tally, whatever their status. */
export function caseCount(tally) {
  return statuses.reduce((sum, status) => sum + tally[status], 0);
}

/**
 * Reads every implementation's counts, in table order. Throws when a file is
 * missing, malformed or unexpected.
 */
export async function loadConformanceResults() {
  const directory = resolve(repository, resultsDirectory);
  const expected = new Set(implementations.map(({ id }) => `${id}.json`));
  const unexpected = (await readdir(directory)).filter(name => name !== 'README.md' && !expected.has(name));
  if (unexpected.length > 0) throw new Error(`${resultsDirectory}: unexpected ${unexpected.join(', ')}; add the implementation to scripts/conformance-results.mjs`);
  const results = [];
  for (const implementation of implementations) {
    const path = `${resultsDirectory}/${implementation.id}.json`;
    let text;
    try {
      text = await readFile(resolve(repository, path), 'utf8');
    } catch (error) {
      throw new Error(`${path}: missing; write it with iris-conformance run --counts-json (${error.code})`);
    }
    let counts;
    try {
      counts = JSON.parse(text);
    } catch (error) {
      throw new Error(`${path}: ${error.message}`);
    }
    const problems = malformations(counts, implementation);
    if (problems.length > 0) throw new Error(`${path}: ${problems.join('; ')}`);
    results.push({ implementation, path, counts });
  }
  return results;
}

function malformations(counts, implementation) {
  const problems = [];
  const isTally = value => isObject(value) && sameKeys(value, statuses) && statuses.every(status => Number.isSafeInteger(value[status]) && value[status] >= 0);
  if (!isObject(counts)) return ['not a JSON object'];
  if (!sameKeys(counts, ['schema', 'version', 'suite_version', 'driver_id', 'roots', 'case_digest', 'total', 'operations', 'areas'])) problems.push('unexpected or missing fields');
  if (counts.schema !== 1) problems.push(`schema ${JSON.stringify(counts.schema)} is not 1`);
  if (counts.version !== '0.1') problems.push(`version ${JSON.stringify(counts.version)} is not "0.1"`);
  if (typeof counts.suite_version !== 'string' || !/^0\.1\.(0|[1-9][0-9]*)$/.test(counts.suite_version)) problems.push('suite_version is not a 0.1 suite version');
  if (counts.driver_id !== implementation.driverId) problems.push(`driver_id ${JSON.stringify(counts.driver_id)} is not ${JSON.stringify(implementation.driverId)}`);
  if (JSON.stringify(counts.roots) !== JSON.stringify(Object.keys(roots))) problems.push(`roots ${JSON.stringify(counts.roots)} are not ${JSON.stringify(Object.keys(roots))}`);
  if (typeof counts.case_digest !== 'string' || !/^fnv1a64:[0-9a-f]{16}$/.test(counts.case_digest)) problems.push('case_digest is not fnv1a64: and 16 hexadecimal digits');
  if (!isTally(counts.total)) problems.push('total is not a tally');
  if (!isObject(counts.operations) || !sameKeys(counts.operations, operations) || !operations.every(operation => isTally(counts.operations[operation]))) problems.push('operations are not a tally per operation');
  if (!isObject(counts.areas) || !Object.values(counts.areas).every(isTally)) problems.push('areas are not tallies');
  if (problems.length > 0) return problems;
  for (const [name, parts] of [['operations', Object.values(counts.operations)], ['areas', Object.values(counts.areas)]]) {
    for (const status of statuses) {
      const sum = parts.reduce((total, tally) => total + tally[status], 0);
      if (sum !== counts.total[status]) problems.push(`${name} sum to ${sum} ${status}, not the total's ${counts.total[status]}`);
    }
  }
  if (implementation.driverId === null && counts.total.exempted > 0) problems.push('exemptions without a driver ID');
  return problems;
}

/**
 * The cases under the roots as the runner discovers them: case counts by
 * operation and by area, and the digest of their keys and operations.
 */
export async function currentCaseSet() {
  const cases = [];
  let suiteVersion;
  for (const [name, path] of Object.entries(roots)) {
    const manifest = parseToml(await readFile(resolve(repository, path, 'suite.toml'), 'utf8'));
    if (manifest.language !== '0.1' || !/^0\.1\.(0|[1-9][0-9]*)$/.test(manifest.version)) throw new Error(`${path}/suite.toml: expected a 0.1 suite`);
    if (suiteVersion !== undefined && suiteVersion !== manifest.version) throw new Error('case roots name different suite versions');
    suiteVersion = manifest.version;
    for (const relative of await discover(resolve(repository, path), [])) {
      const parts = relative.length === 0 ? [] : relative.split('/');
      cases.push({
        key: [name, ...parts].join('/'),
        area: parts.length >= 2 ? `${name}/${parts[0]}` : name,
        operation: await caseOperation(resolve(repository, path, relative), `${path}/${relative}`),
      });
    }
  }
  const byOperation = Object.fromEntries(operations.map(operation => [operation, 0]));
  const byArea = {};
  for (const { area, operation } of cases) {
    byOperation[operation]++;
    byArea[area] = (byArea[area] ?? 0) + 1;
  }
  return { suiteVersion, total: cases.length, operations: byOperation, areas: byArea, digest: caseDigest(cases) };
}

/** The ways in which `counts` no longer describe `caseSet`. */
export function staleness(counts, caseSet) {
  const problems = [];
  if (counts.suite_version !== caseSet.suiteVersion) problems.push(`suite_version ${counts.suite_version} differs from the tree's ${caseSet.suiteVersion}`);
  for (const operation of operations) {
    const recorded = caseCount(counts.operations[operation]);
    if (recorded !== caseSet.operations[operation]) problems.push(`${recorded} ${operation} cases recorded, ${caseSet.operations[operation]} in the tree`);
  }
  const areas = new Set([...Object.keys(counts.areas), ...Object.keys(caseSet.areas)]);
  for (const area of [...areas].sort()) {
    const recorded = counts.areas[area] ? caseCount(counts.areas[area]) : 0;
    const current = caseSet.areas[area] ?? 0;
    if (recorded !== current) problems.push(`${recorded} cases recorded in ${area}, ${current} in the tree`);
  }
  if (counts.case_digest !== caseSet.digest) problems.push(`case_digest ${counts.case_digest} differs from the tree's ${caseSet.digest}`);
  return problems;
}

/** Case directories below `directory`, relative to the root, as the runner finds them. */
async function discover(directory, parts) {
  const markers = await Promise.all(['spec.iris', 'spec.bin', 'case.toml'].map(name => lstat(resolve(directory, name)).then(() => true, () => false)));
  if (markers.some(Boolean)) return [parts.join('/')];
  const found = [];
  for (const entry of await readdir(directory, { withFileTypes: true })) {
    if (entry.isDirectory()) found.push(...await discover(resolve(directory, entry.name), [...parts, entry.name]));
  }
  return found;
}

async function caseOperation(directory, path) {
  let text;
  try {
    text = await readFile(resolve(directory, 'case.toml'), 'utf8');
  } catch (error) {
    if (error.code === 'ENOENT') return 'read';
    throw error;
  }
  const operation = parseToml(text).operation ?? 'read';
  if (!operations.includes(operation)) throw new Error(`${path}/case.toml: unknown operation ${JSON.stringify(operation)}`);
  return operation;
}

/** FNV-1a with 64 bits over one `KEY TAB OPERATION LF` line per case, in the byte order of the keys, as the runner computes it. */
function caseDigest(cases) {
  const lines = cases.map(({ key, operation }) => Buffer.from(`${key}\t${operation}\n`));
  const keys = cases.map(({ key }) => Buffer.from(key));
  const order = cases.map((_, index) => index).sort((left, right) => Buffer.compare(keys[left], keys[right]));
  let hash = 0xcbf29ce484222325n;
  for (const index of order) {
    for (const byte of lines[index]) hash = BigInt.asUintN(64, (hash ^ BigInt(byte)) * 0x100000001b3n);
  }
  return `fnv1a64:${hash.toString(16).padStart(16, '0')}`;
}

function isObject(value) {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function sameKeys(object, keys) {
  const actual = Object.keys(object);
  return actual.length === keys.length && keys.every(key => Object.hasOwn(object, key));
}
