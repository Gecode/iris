import { readFile, readdir, mkdtemp, writeFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { resolve } from 'node:path';
import { strictEqual, ok, deepStrictEqual } from 'node:assert';
import { repository } from './markdown-sources.mjs';
import { hasMinizinc, minizincSkipped } from './minizinc.mjs';

export const siteOrigin = 'https://iris.gecode.dev';

const readingIds = id => [`${id}-spec`, `${id}-input`, id];
// Each of these pages is a workspace: its commands use bare file names and addCommand
// in an empty directory holding only the files the site serves for that page,
// at /examples/PAGE/. The page shows the command that downloads them, and these
// examples.
const workspaceExamples = {
  'introduction': ['install-binary', 'introduction-read', 'introduction-rejected'],
  'tutorial/dimacs': [...readingIds('dimacs-header'), ...readingIds('dimacs-clauses'), ...readingIds('dimacs-nonempty'), 'dimacs-empty-input', 'dimacs-empty', ...readingIds('dimacs-library')],
  'tutorial/tsplib': [...readingIds('tsplib-headers'), ...readingIds('tsplib-coordinates'), ...readingIds('tsplib-library')],
  'tutorial/job-shop': [...readingIds('jobshop-records'), ...readingIds('jobshop-checks'), 'jobshop-invalid-input', 'jobshop-invalid', ...readingIds('jobshop-library')],
  'guides/patterns': [...readingIds('patterns'), 'patterns-invalid-input', 'patterns-invalid'],
  'guides/sections': [...readingIds('tsplib-coordinates'), 'sections-repeated-input', 'sections-repeated'],
  'guides/records-and-checks': [...readingIds('jobshop-checks'), 'jobshop-invalid-input', 'jobshop-invalid'],
  'guides/instances': ['instances-spec', 'instances-input', 'instances-list', 'instances-catalog', 'instances-number', 'instances-name', 'instances-unselected', 'instances-rejected'],
  'guides/parameters': [...readingIds('parameters'), 'parameters-default', 'parameters-type'],
  'guides/errors': ['jobshop-checks-spec', 'jobshop-invalid-input', 'jobshop-invalid', 'jobshop-error-json'],
  'guides/performance': [...readingIds('empty-rows'), 'empty-rows-budget'],
  'guides/gecode': ['jobshop-library-spec', 'jsplib-input', 'gecode-dzn', 'gecode-save', 'gecode-model', 'gecode-solve'],
};
export const workspacePages = Object.keys(workspaceExamples);
export const downloadExampleId = page => `${page.replaceAll('/', '-')}-files`;
export const learningPages = {
  'tutorial/index.html': [],
  'guides/index.html': [],
  ...Object.fromEntries(workspacePages.map(page => [`${page}/index.html`, [downloadExampleId(page), ...workspaceExamples[page]]])),
};

// Library files keep their repository contents under a name that is unique in a workspace.
const librarySources = {
  'dimacs-cnf.iris': 'formats/dimacs-cnf/dimacs-cnf.iris',
  'three-variables.txt': 'formats/dimacs-cnf/cases/three-variables/input.txt',
  'literal-out-of-range.txt': 'formats/dimacs-cnf/cases/literal-out-of-range/input.txt',
  'tsplib.iris': 'formats/tsplib/tsplib.iris',
  'euc-2d-five.txt': 'formats/tsplib/cases/euc-2d-five/input.txt',
  'jobshop.iris': 'formats/jobshop/jobshop.iris',
  'or-library.txt': 'formats/jobshop/cases/or-library/input.txt',
  'jsplib.txt': 'formats/jobshop/cases/jsplib/input.txt',
};

// Source files and commands share the documentation collector's CLI and markers.
// Returns the examples and the files to serve, keyed by their path below /examples/.
export async function collectLearningExamples({ tools, execute, command }) {
  execute(tools.iris, ['fmt', '--check', 'site/examples/'], 0);
  const sources = await workspaceSources();
  const examples = {};
  const files = new Map();
  const collectedPages = [];
  const record = (id, example) => {
    if (id in examples) deepStrictEqual(example, examples[id], `${id}: differs between workspaces`);
    examples[id] = example;
  };

  await inWorkspace('introduction', async ({ addCommand }) => {
    await addCommand('introduction-read', ['read', 'dimacs-cnf.iris', 'three-variables.txt', '--dzn']);
    await addCommand('introduction-rejected', ['read', 'dimacs-cnf.iris', 'literal-out-of-range.txt', '--dzn'], 'E-EXPECTED-VALUE');
  });
  await inWorkspace('tutorial/dimacs', async ({ addReading, addSource, addCommand }) => {
    await addReading('dimacs-header', 'dimacs-header.iris', 'dimacs-header.txt');
    await addReading('dimacs-clauses', 'dimacs-clauses.iris', 'dimacs-clauses.txt');
    await addReading('dimacs-nonempty', 'dimacs-nonempty.iris', 'dimacs-clauses.txt');
    await addSource('dimacs-empty-input', 'dimacs-empty.txt', 'text');
    await addCommand('dimacs-empty', ['read', 'dimacs-nonempty.iris', 'dimacs-empty.txt', '--dzn'], 'E-CHECK-FAILED');
    await addReading('dimacs-library', 'dimacs-cnf.iris', 'three-variables.txt');
  });
  await inWorkspace('tutorial/tsplib', async ({ addReading }) => {
    await addReading('tsplib-headers', 'tsplib-headers.iris', 'tsplib-headers.txt');
    await addReading('tsplib-coordinates', 'tsplib-coordinates.iris', 'tsplib-coordinates.txt');
    await addReading('tsplib-library', 'tsplib.iris', 'euc-2d-five.txt');
  });
  await inWorkspace('tutorial/job-shop', async ({ addReading, addInvalidJobshop }) => {
    await addReading('jobshop-records', 'jobshop-records.iris', 'jobshop.txt');
    await addReading('jobshop-checks', 'jobshop-checks.iris', 'jobshop.txt');
    await addInvalidJobshop();
    await addReading('jobshop-library', 'jobshop.iris', 'or-library.txt', ['--param', 'instance=handmade-or']);
  });
  await inWorkspace('guides/patterns', async ({ addReading, addSource, addCommand }) => {
    await addReading('patterns', 'patterns.iris', 'patterns.txt');
    await addSource('patterns-invalid-input', 'patterns-invalid.txt', 'text');
    await addCommand('patterns-invalid', ['read', 'patterns.iris', 'patterns-invalid.txt', '--dzn'], 'E-LINE-MATCH');
  });
  await inWorkspace('guides/sections', async ({ addReading, addSource, addCommand }) => {
    await addReading('tsplib-coordinates', 'tsplib-coordinates.iris', 'tsplib-coordinates.txt');
    await addSource('sections-repeated-input', 'sections-repeated.txt', 'text');
    await addCommand('sections-repeated', ['read', 'tsplib-coordinates.iris', 'sections-repeated.txt', '--dzn'], 'E-SECTIONS-REPEATED');
  });
  await inWorkspace('guides/records-and-checks', async ({ addReading, addInvalidJobshop }) => {
    await addReading('jobshop-checks', 'jobshop-checks.iris', 'jobshop.txt');
    await addInvalidJobshop();
  });
  await inWorkspace('guides/instances', async ({ checkSpec, addSource, addCommand }) => {
    const instances = ['instances.iris', 'instances.txt'];
    await addSource('instances-spec', instances[0], 'iris');
    checkSpec(instances[0]);
    await addSource('instances-input', instances[1], 'text');
    await addCommand('instances-list', ['list', ...instances]);
    await addCommand('instances-catalog', ['list', ...instances, '--dzn']);
    await addCommand('instances-number', ['read', ...instances, '--dzn', '--param', 'instance=3']);
    await addCommand('instances-name', ['read', ...instances, '--dzn', '--param', 'instance=large']);
    await addCommand('instances-unselected', ['read', ...instances, '--dzn'], 'E-INSTANCE-SELECTION');
    await addCommand('instances-rejected', ['read', ...instances, '--dzn', '--param', 'instance=broken'], 'E-CHECK-FAILED');
  });
  await inWorkspace('guides/parameters', async ({ addReading, addCommand }) => {
    await addReading('parameters', 'parameters.iris', 'parameters.txt', ['--param', 'capacity=12']);
    await addCommand('parameters-default', ['read', 'parameters.iris', 'parameters.txt', '--dzn'], 'E-CHECK-FAILED');
    await addCommand('parameters-type', ['read', 'parameters.iris', 'parameters.txt', '--dzn', '--param', 'capacity=12.5'], 'E-PARAM-TYPE');
  });
  await inWorkspace('guides/errors', async ({ addSource, addInvalidJobshop, addCommand }) => {
    await addSource('jobshop-checks-spec', 'jobshop-checks.iris', 'iris');
    await addInvalidJobshop();
    await addCommand('jobshop-error-json', ['read', 'jobshop-checks.iris', 'jobshop-invalid.txt', '--error-format', 'json'], 'E-CHECK-FAILED');
  });
  await inWorkspace('guides/performance', async ({ addReading, addCommand }) => {
    await addReading('empty-rows', 'empty-rows.iris', 'empty.txt');
    await addCommand('empty-rows-budget', ['read', 'empty-rows.iris', 'empty.txt', '--dzn', '--param', 'rows=1048577'], 'E-BUDGET');
  });
  await inWorkspace('guides/gecode', async ({ checkSpec, addSource, addCommand, addSaved, addMinizinc }) => {
    await addSource('jobshop-library-spec', 'jobshop.iris', 'iris');
    checkSpec('jobshop.iris');
    await addSource('jsplib-input', 'jsplib.txt', 'text');
    await addCommand('gecode-dzn', ['read', 'jobshop.iris', 'jsplib.txt', '--dzn']);
    await addSaved('gecode-save', ['read', 'jobshop.iris', 'jsplib.txt', '--dzn'], 'data.dzn');
    await addSource('gecode-model', 'jobshop.mzn', 'text');
    await addMinizinc('gecode-solve', ['--solver', 'gecode', 'jobshop.mzn', 'data.dzn'], 'site/examples/minizinc/jobshop.out');
  });
  deepStrictEqual(collectedPages, workspacePages, 'Collect every workspace page once, in order');
  return { examples, files };

  // Stages the files the page's commands name in an empty directory, runs them
  // there, and records the page's download command for exactly those files.
  async function inWorkspace(page, collect) {
    collectedPages.push(page);
    const directory = await mkdtemp(resolve(tmpdir(), 'iris-site-workspace-'));
    const names = [];
    try {
      const provide = async name => {
        if (names.includes(name)) return;
        const path = sources.get(name);
        ok(path, `${page}: no source for ${name}`);
        const bytes = await readFile(resolve(repository, path));
        await writeFile(resolve(directory, name), bytes);
        files.set(`${page}/${name}`, bytes);
        names.push(name);
      };
      const inDirectory = (executable, args, status, allowStderr = false) => execute(executable, args, status, allowStderr, { cwd: directory });
      const checkSpec = name => inDirectory(tools.iris, ['check', name], 0);
      const addSource = async (id, name, language) => {
        await provide(name);
        record(id, { code: (await readFile(resolve(directory, name), 'utf8')).replace(/\n$/, ''), language });
      };
      // Every command names its reader spec and input as its first two operands.
      const addCommand = async (id, args, errorCode) => {
        ok(['read', 'list'].includes(args[0]), `${id}: unsupported command`);
        await provide(args[1]);
        await provide(args[2]);
        const result = inDirectory(tools.iris, args, errorCode ? 1 : 0, Boolean(errorCode));
        if (errorCode) checkFailure(id, args, errorCode, result, inDirectory);
        record(id, { code: command(args), language: 'sh', output: errorCode ? result.stderr : result.stdout });
      };
      const addReading = async (id, spec, input, params = []) => {
        await provide(spec);
        checkSpec(spec);
        await addSource(`${id}-spec`, spec, 'iris');
        await addSource(`${id}-input`, input, 'text');
        await addCommand(id, ['read', spec, input, '--dzn', ...params]);
      };
      const addInvalidJobshop = async () => {
        await addSource('jobshop-invalid-input', 'jobshop-invalid.txt', 'text');
        await addCommand('jobshop-invalid', ['read', 'jobshop-checks.iris', 'jobshop-invalid.txt', '--dzn'], 'E-CHECK-FAILED');
      };
      // A successful read whose output the shell saves to `file` in the workspace.
      const addSaved = async (id, args, file) => {
        ok(args[0] === 'read', `${id}: unsupported command`);
        await provide(args[1]);
        await provide(args[2]);
        await writeFile(resolve(directory, file), inDirectory(tools.iris, args, 0).stdout);
        record(id, { code: `${command(args)} > ${file}`, language: 'sh', output: '' });
      };
      // A MiniZinc command shows the output recorded in `recording`, which
      // MiniZinc must reproduce in the workspace when it is installed.
      const addMinizinc = async (id, args, recording) => {
        for (const name of args.filter(arg => arg.endsWith('.mzn'))) await provide(name);
        const output = await readFile(resolve(repository, recording), 'utf8');
        if (hasMinizinc()) strictEqual(inDirectory('minizinc', args, 0).stdout, output, `${id}: MiniZinc output differs from ${recording}`);
        else minizincSkipped(`${id} in ${page}`);
        record(id, { code: command(args, 'minizinc'), language: 'sh', output });
      };
      await collect({ addReading, addSource, addCommand, addSaved, addMinizinc, checkSpec, addInvalidJobshop });
    } finally {
      await rm(directory, { recursive: true, force: true });
    }
    const url = `${siteOrigin}/examples/${page}/{${names.join(',')}}`;
    record(downloadExampleId(page), { code: command(['-fsSL', '--remote-name-all', url], 'curl'), language: 'sh', downloads: names.map(name => `/examples/${page}/${name}`) });
  }

  // A failed command prints no data, and the conformance driver reports the expected error.
  function checkFailure(id, args, errorCode, result, inDirectory) {
    strictEqual(result.stdout, '', `${id}: failed read must not print partial data`);
    ok(result.stderr, `${id}: missing diagnostic`);
    if (args.includes('--error-format')) {
      strictEqual(JSON.parse(result.stderr).code, errorCode, `${id}: wrong error kind`);
      return;
    }
    const parameters = {};
    for (let i = 0; i < args.length; i++) {
      if (args[i] !== '--param') continue;
      const assignment = args[++i];
      const separator = assignment.indexOf('=');
      parameters[assignment.slice(0, separator)] = assignment.slice(separator + 1);
    }
    const driver = inDirectory(tools.driver, ['read', args[1], args[2], '--params', JSON.stringify(parameters)], 1);
    strictEqual(JSON.parse(driver.stdout).code, errorCode, `${id}: wrong error kind`);
  }
}

// Maps each served file name to its repository path; a name must not be ambiguous.
async function workspaceSources() {
  const sources = new Map(Object.entries(librarySources));
  for (const directory of ['site/examples/tutorial', 'site/examples/guides']) {
    for (const name of await readdir(resolve(repository, directory))) {
      ok(!sources.has(name), `${directory}/${name}: file name already used`);
      sources.set(name, `${directory}/${name}`);
    }
  }
  return sources;
}
