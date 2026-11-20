// Follows each workspace page as a reader would: in an empty directory, run the
// page's download command against the built site, then every iris command it
// shows, with only the locally built iris on PATH, and compare the output shown.
// A minizinc command runs too when minizinc is on PATH, and is skipped otherwise.
import { spawn } from 'node:child_process';
import { mkdtemp, readFile, readdir, rm, symlink } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { resolve } from 'node:path';
import { deepStrictEqual, ok, strictEqual } from 'node:assert';
import { parse } from 'parse5';
import { buildExampleTools } from './format-examples.mjs';
import { buildDirectory } from './built-pages.mjs';
import { downloadExampleId, siteOrigin, workspacePages } from './learning-examples.mjs';
import { descendants, nodeText } from './markdown-sources.mjs';
import { hasMinizinc, minizincSkipped } from './minizinc.mjs';
import { serveBuild } from './static-server.mjs';

const tools = buildExampleTools();
const server = await serveBuild();
const bin = await mkdtemp(resolve(tmpdir(), 'iris-site-bin-'));
let commandCount = 0;
let fileCount = 0;
try {
  await symlink(tools.iris, resolve(bin, 'iris'));
  for (const page of workspacePages) await checkWorkspace(page);
} finally {
  await server.close();
  await rm(bin, { recursive: true, force: true });
}
console.log(`Workspaces: ${workspacePages.length} pages downloaded ${fileCount} files into empty directories and ran ${commandCount} commands with the output shown.`);

async function checkWorkspace(page) {
  const document = parse(await readFile(new URL(`${page}/index.html`, buildDirectory), 'utf8'));
  const examples = shownExamples(document);
  const download = examples.get(downloadExampleId(page));
  ok(download, `${page}: missing download command`);
  ok(download.code.startsWith(`curl -fsSL --remote-name-all '${siteOrigin}/examples/${page}/{`), `${page}: download command must fetch the page's files from the site`);
  const commands = [...examples].filter(([, example]) => example.code.startsWith('iris ') || example.code.startsWith('minizinc '));
  ok(commands.some(([, example]) => example.code.startsWith('iris ')), `${page}: no iris commands`);
  const directory = await mkdtemp(resolve(tmpdir(), 'iris-site-reader-'));
  try {
    const downloaded = await shell(download.code.replaceAll(siteOrigin, server.origin), directory);
    strictEqual(downloaded.status, 0, `${page}: download failed\n${downloaded.stderr}`);
    await checkDownloadedFiles(page, document, directory);
    for (const [id, { code, output }] of commands) {
      ok(output !== undefined, `${page}: ${id} shows no output`);
      if (code.startsWith('minizinc ') && !hasMinizinc()) {
        minizincSkipped(`${id} in ${page}`);
        continue;
      }
      const result = await shell(code, directory);
      ok([0, 1].includes(result.status), `${page}: ${id} exited with ${result.status}\n${result.stderr}`);
      const [shown, other] = result.status === 0 ? [result.stdout, result.stderr] : [result.stderr, result.stdout];
      strictEqual(other, '', `${page}: ${id} printed to the other stream`);
      strictEqual(shown, output, `${page}: ${id} gives other output than the page shows`);
      commandCount++;
    }
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
}

// The directory holds exactly the files the page links to, as the site serves them.
async function checkDownloadedFiles(page, document, directory) {
  const list = descendants(document).find(node => attribute(node, 'data-doc-downloads') === downloadExampleId(page));
  ok(list, `${page}: missing file links`);
  const links = descendants(list).filter(node => node.tagName === 'a').map(node => attribute(node, 'href'));
  const names = links.map(href => href.split('/').at(-1));
  deepStrictEqual(links, names.map(name => `/examples/${page}/${name}`), `${page}: file links must lead to the page's files`);
  deepStrictEqual((await readdir(directory)).sort(), [...names].sort(), `${page}: downloaded files differ from the linked files`);
  for (const name of names) {
    const served = await readFile(new URL(`examples/${page}/${name}`, buildDirectory));
    ok(served.equals(await readFile(resolve(directory, name))), `${page}: ${name} differs from the served file`);
    fileCount++;
  }
}

// Maps each documentation example on the page to its command or source text and its output.
function shownExamples(document) {
  const examples = new Map();
  for (const node of descendants(document)) {
    const id = attribute(node, 'data-doc-example');
    if (!id) continue;
    const example = examples.get(id) ?? {};
    switch (attribute(node, 'data-doc-part')) {
      case 'code': example.code = highlightedText(node); break;
      case 'empty-source': example.code = ''; break;
      case 'output': example.output = nodeText(node); break;
      case 'empty-output': example.output = ''; break;
    }
    examples.set(id, example);
  }
  return examples;
}

function highlightedText(node) {
  const code = descendants(node).find(child => child.tagName === 'code');
  return descendants(code).filter(child => (attribute(child, 'class') ?? '').split(' ').includes('ec-line')).map(line => nodeText(line).replace(/\n$/, '')).join('\n');
}

// Runs asynchronously: the build server answers the download in this process.
function shell(command, cwd) {
  return new Promise((resolve, reject) => {
    const child = spawn('/bin/sh', ['-c', command], { cwd, env: { ...process.env, PATH: `${bin}:${process.env.PATH}` } });
    const stdout = [], stderr = [];
    child.stdout.on('data', chunk => stdout.push(chunk));
    child.stderr.on('data', chunk => stderr.push(chunk));
    child.on('error', reject);
    child.on('close', status => resolve({ status, stdout: Buffer.concat(stdout).toString('utf8'), stderr: Buffer.concat(stderr).toString('utf8') }));
  });
}

function attribute(node, name) { return node.attrs?.find(attr => attr.name === name)?.value; }
