import { spawnSync } from 'node:child_process';
import { readFile, readdir, realpath } from 'node:fs/promises';
import { resolve } from 'node:path';
import { deepStrictEqual, strictEqual } from 'node:assert';

import { parse as parseToml } from 'smol-toml';
import { collectDocumentationExamples } from './documentation-examples.mjs';
import { discoverFormatSources, repository, siteDirectory } from './format-sources.mjs';

export { repository, siteDirectory };

export function buildExampleTools() {
  const build = run('cargo', ['build', '--locked', '--manifest-path', resolve(repository, 'rust/Cargo.toml'), '-p', 'gecode-iris-cli', '-p', 'iris-driver', '--bin', 'iris', '--bin', 'iris-driver', '--message-format=json'], { cwd: resolve(repository, 'rust') });
  if (build.status !== 0) throw new Error(`Cannot build Iris examples:\n${build.stderr}`);
  const artifacts = build.stdout.trim().split('\n').map(line => JSON.parse(line));
  const binary = name => {
    const path = artifacts.find(item => item.reason === 'compiler-artifact' && item.target.name === name && item.executable)?.executable;
    if (!path) throw new Error(`Cargo did not report executable ${name}`);
    return path;
  };
  return { iris: binary('iris'), driver: binary('iris-driver') };
}

// Without tools (documentation-only development), the cases take their JSON
// from the checked-in expectations, the other outputs are placeholders, and no
// documentation examples are collected.
export async function collectFormatExamples(tools) {
  const sources = await discoverFormatSources();
  if (tools) execute(tools.iris, ['fmt', '--check', 'formats/'], 0);
  const files = new Map();
  const formats = [];
  async function copy(source, destination) {
    const bytes = await readFile(resolve(repository, source));
    files.set(destination, bytes);
    return { path: source, text: bytes.toString('utf8') };
  }
  for (const format of sources) {
    const source = `formats/${format.id}`;
    const spec = await copy(`${source}/${format.id}.iris`, `${source}/${format.id}.iris`);
    await copy(format.readme.path, format.readme.path);
    const cases = [];
    const caseIds = (await readdir(resolve(repository, source, 'cases'), { withFileTypes: true })).filter(entry => entry.isDirectory()).map(entry => entry.name).sort();
    for (const id of caseIds) {
      cases.push(await collectCase(format, spec, id, source));
    }
    const shownAtHome = example => example.result.kind === 'success' && example.operation === 'read';
    const homeCase = format.homeCase ?? cases.find(shownAtHome)?.id ?? null;
    if (homeCase && !cases.some(example => example.id === homeCase && shownAtHome(example))) throw new Error(`${source}: home case must be a successful read`);
    formats.push({ ...format, homeCase, spec, cases });
  }
  await copy('formats/GECODE-LICENSE.md', 'GECODE-LICENSE.md');
  await copy('LICENSE', 'LICENSE');
  if (!tools) return { formats, files, documentation: null };
  const documentation = await collectDocumentationExamples({ tools, formats, execute, command });
  for (const [path, bytes] of documentation.files) files.set(path, bytes);
  return { formats, files, documentation: documentation.examples };

  async function collectCase(format, spec, id, source) {
    const path = `${source}/cases/${id}`;
    const names = await readdir(resolve(repository, path));
    if (!names.includes('case.toml')) throw new Error(`${path}: missing case.toml`);
    strictEqual(await realpath(resolve(repository, path, 'spec.iris')), await realpath(resolve(repository, spec.path)), `${path}: reader spec must link to the format spec`);
    strictEqual(Number(names.includes('expected.json')) + Number(names.includes('error.json')), 1, `${path}: require one expectation`);
    const input = await copy(`${path}/input.txt`, `${path}/input.txt`);
    const manifest = parseToml((await copy(`${path}/case.toml`, `${path}/case.toml`)).text);
    if (typeof manifest.title !== 'string' || !manifest.title.trim()) throw new Error(`${path}: require a case title`);
    // A catalog case is shown through `iris list`, which has no JSON form; its JSON comes from the driver.
    const operation = manifest.operation ?? 'read';
    if (!['read', 'catalog'].includes(operation)) throw new Error(`${path}: the site shows read and catalog cases, not ${operation}`);
    if (operation === 'catalog' && !names.includes('expected.json')) throw new Error(`${path}: the site shows only successful catalog cases`);
    const paramsText = names.includes('params.json') ? (await copy(`${path}/params.json`, `${path}/params.json`)).text : '{}';
    const parameters = JSON.parse(paramsText);
    if (!parameters || Array.isArray(parameters) || typeof parameters !== 'object' || Object.values(parameters).some(value => typeof value !== 'string')) throw new Error(`${path}: parameters must be strings`);
    const params = Object.entries(parameters).map(([name, value]) => ({ name, value }));
    const paramArgs = params.flatMap(({ name, value }) => ['--param', `${name}=${value}`]);
    const args = operation === 'catalog'
      ? mode => ['list', spec.path, input.path, ...(mode === 'dzn' ? ['--dzn'] : []), ...paramArgs]
      : mode => ['read', spec.path, input.path, `--${mode}`, ...paramArgs];
    const errorArgs = ['read', spec.path, input.path, '--error-format', 'json', ...paramArgs];
    const commands = { readJson: operation === 'catalog' ? null : command(args('json')), readDzn: command(args('dzn')), readSummary: command(args('summary')), errorJson: names.includes('error.json') ? command(errorArgs) : null };
    const result = tools
      ? await readCaseResult(tools, { path, operation, spec, input, parameters, args, errorArgs, names })
      : await placeholderCaseResult(path, names);
    let catalog = null;
    if (['jobshop', 'sudoku'].includes(format.id) && !tools) {
      catalog = { command: command(['list', spec.path, input.path]), text: placeholderOutput, dznCommand: command(['list', spec.path, input.path, '--dzn']), dzn: placeholderOutput };
    } else if (['jobshop', 'sudoku'].includes(format.id)) {
      const listArgs = ['list', spec.path, input.path];
      catalog = { command: command(listArgs), text: execute(tools.iris, listArgs, 0).stdout, dznCommand: command([...listArgs, '--dzn']), dzn: execute(tools.iris, [...listArgs, '--dzn'], 0).stdout };
    }
    const downloads = {};
    const save = (name, content) => {
      const destination = `${path}/${name}`;
      files.set(destination, Buffer.from(content));
      downloads[name] = `/examples/${destination}`;
    };
    downloads.input = `/examples/${path}/input.txt`;
    downloads.spec = `/examples/${spec.path}`;
    if (result.kind === 'success') {
      save('data.json', result.json);
      save('data.dzn', result.dzn);
      save('summary.txt', result.summary);
    } else {
      save('error.json', result.json);
      save('error.txt', result.diagnostic);
    }
    if (catalog) { save('catalog.txt', catalog.text); save('catalog.dzn', catalog.dzn); }
    downloads.case = `/examples/${path}/case.json`;
    const example = { id, title: manifest.title, operation, input, params, commands, result, catalog, downloads };
    files.set(`${path}/case.json`, Buffer.from(`${JSON.stringify({ ...example, spec }, null, 2)}\n`));
    return example;
  }
}

export function generatedModule(formats) {
  return `// Generated by scripts/prepare-examples.mjs.\nimport type { Format } from '../data/formats';\nexport const formats: readonly Format[] = ${JSON.stringify(formats, null, 2)};\n`;
}

function run(executable, args, { cwd = repository, input } = {}) {
  const result = spawnSync(executable, args, { cwd, input, encoding: 'utf8', maxBuffer: 16 * 1024 * 1024 });
  if (result.error) throw result.error;
  return result;
}
function execute(executable, args, status, allowStderr = false, options) {
  const result = run(executable, args, options);
  if (result.status !== status || (!allowStderr && result.stderr)) throw new Error(`${executable} ${args.join(' ')}: expected exit ${status}, received ${result.status}\n${result.stderr}\n${result.stdout}`);
  return result;
}
function command(args, executable = 'iris') {
  return [executable, ...args].map(arg => /^[\w./=:-]+$/.test(arg) ? arg : `'${arg.replaceAll("'", "'\\''")}'`).join(' ');
}

const placeholderOutput = 'Documentation-only development (npm run dev:docs) does not run the Iris CLI; npm run dev or npm run build shows this output.\n';

async function placeholderCaseResult(path, names) {
  const checkedIn = name => readFile(resolve(repository, path, name), 'utf8');
  return names.includes('expected.json')
    ? { kind: 'success', json: await checkedIn('expected.json'), dzn: placeholderOutput, summary: placeholderOutput }
    : { kind: 'error', json: await checkedIn('error.json'), diagnostic: placeholderOutput };
}

// Every documentation example is a placeholder, whatever its id.
export function placeholderDocumentationModule() {
  return `// Generated by scripts/prepare-examples.mjs --docs-only.\nimport type { DocumentationExample } from '../data/documentation';\nconst placeholder: DocumentationExample = { code: ${JSON.stringify(placeholderOutput.trimEnd())}, language: 'text' };\nexport const documentation: Readonly<Record<string, DocumentationExample>> = new Proxy({}, { get: () => placeholder });\n`;
}

async function readCaseResult(tools, { path, operation, spec, input, parameters, args, errorArgs, names }) {
  let result;
  if (names.includes('expected.json')) {
    const json = operation === 'catalog'
      ? `${execute(tools.driver, ['catalog', spec.path, input.path, '--params', JSON.stringify(parameters)], 0).stdout.replace(/\n$/, '')}\n`
      : execute(tools.iris, args('json'), 0).stdout;
    strictEqual(json.replace(/\n$/, ''), (await readFile(resolve(repository, path, 'expected.json'), 'utf8')).replace(/\n$/, ''), `${path}: canonical JSON differs`);
    result = { kind: 'success', json, dzn: execute(tools.iris, args('dzn'), 0).stdout, summary: execute(tools.iris, args('summary'), 0).stdout };
  } else {
    const driver = execute(tools.driver, ['read', spec.path, input.path, '--params', JSON.stringify(parameters)], 1);
    const failure = execute(tools.iris, args('dzn'), 1, true);
    strictEqual(failure.stdout, '', `${path}: error printed stdout`);
    if (!failure.stderr) throw new Error(`${path}: missing diagnostic`);
    strictEqual(execute(tools.iris, errorArgs, 1, true).stderr, `${driver.stdout}\n`, `${path}: --error-format json differs from the driver`);
    const error = JSON.parse(driver.stdout);
    const expected = JSON.parse(await readFile(resolve(repository, path, 'error.json'), 'utf8'));
    for (const field of ['code', 'record_path']) deepStrictEqual(error[field], expected[field], `${path}: ${field}`);
    // A location may be null, as E-TRAILING-INPUT has no spec location; origins compare by real path.
    const resolvedLocation = async location => location && { ...location, origin: await realpath(resolve(repository, location.origin)) };
    for (const field of ['input_location', 'spec_location']) {
      deepStrictEqual(await resolvedLocation(error[field]), await resolvedLocation(expected[field]), `${path}: ${field}`);
    }
    result = { kind: 'error', json: driver.stdout, diagnostic: failure.stderr };
  }
  return result;
}

export function documentationModule(examples) {
  return `// Generated by scripts/prepare-examples.mjs.\nimport type { DocumentationExample } from '../data/documentation';\nexport const documentation: Readonly<Record<string, DocumentationExample>> = ${JSON.stringify(examples, null, 2)};\n`;
}
