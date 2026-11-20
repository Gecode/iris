// Checks that the guides mark what no release has yet.
//
// Every `iris` command in the built guides is compared with the recorded
// command line of the release that the page's readers run: the Python
// package's `iris` on the Python pages, the Rust CLI elsewhere. A command,
// option or option value that release lacks must sit inside an <Unreleased>
// marker for that component. The API references describe main and are not
// guides, so their pages are skipped.
//
// src/data/releases.json records each component's latest release. A tag newer
// than that release fails the check until the markers of what it ships are
// removed and the entry is updated, as RELEASING.md says.
import { readFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import { parse } from 'parse5';
import { buildDirectory, builtHtmlFiles } from './built-pages.mjs';
import { cliSurface } from './cli-surface.mjs';
import { buildExampleTools } from './format-examples.mjs';
import { descendants } from './markdown-sources.mjs';
import { cliReleasesDirectory, compareVersions, gitTags, isCliTag, latestVersion, recordedCliTags, releaseComponents } from './releases.mjs';

const tags = gitTags();
if (!tags.some(isCliTag)) throw new Error('No rust-v or python-v tag found; fetch the repository\'s tags');
const failures = [...staleReleases(await releaseComponents(), tags)];
const releases = await latestCliReleases(tags, await recordedCliTags());
failures.push(...releases.failures);
const mainCli = cliSurface(buildExampleTools().iris);
const counts = { commands: 0, unreleased: 0, markers: 0 };

for (const file of await builtHtmlFiles()) {
  const route = `/${file.replace(/index\.html$/, '').replace(/\.html$/, '/')}`;
  if (isApiReference(route)) continue;
  const document = parse(await readFile(new URL(file, buildDirectory), 'utf8'));
  const component = cliComponent(route);
  const release = releases.byComponent.get(component);
  for (const element of descendants(document)) {
    if (attribute(element, 'data-unreleased') !== undefined) counts.markers++;
    if (element.nodeName !== 'code' || hasAncestor(element, 'code')) continue;
    for (const command of irisCommands(codeText(element))) {
      counts.commands++;
      const missing = missingFeatures(parseCommand(command, mainCli), release);
      if (missing.length === 0) continue;
      counts.unreleased++;
      if (!hasMarker(element, component)) {
        failures.push(`${route}: \`${command}\` uses ${missing.join(', ')}, which ${release.tag} lacks; mark the section with <Unreleased component="${component}">`);
      }
    }
  }
}

const compared = [...releases.byComponent.values()].map(release => release.tag).join(' and ');
console.log(`Checked ${counts.commands} iris commands against ${compared}: ${counts.unreleased} not in those releases; ${counts.markers} markers.`);
if (failures.length > 0) {
  console.error(failures.join('\n'));
  process.exitCode = 1;
}

/** The component whose `iris` command readers of the page run. */
function cliComponent(route) {
  return route.startsWith('/using/python/') ? 'python' : 'rust';
}

function isApiReference(route) {
  return /^\/using\/[^/]+\/(?:api|kotlin-api)\//.test(route);
}

/** A failure for each component with a tag newer than the release src/data/releases.json records. */
function* staleReleases(components, tags) {
  for (const [id, component] of Object.entries(components)) {
    const latest = latestVersion(tags, component.tagPrefix);
    const released = component.released ?? undefined;
    if (compareVersions(latest, released) > 0) {
      yield `src/data/releases.json: ${id} records ${released ?? 'no release'}, but ${component.tagPrefix}${latest} exists; remove the markers of what it ships and update the entry (RELEASING.md)`;
    }
  }
}

/**
 * The newest recording of each component with an `iris` command. A recording
 * newer than every tag is a release being prepared; a tag newer than every
 * recording is a failure.
 */
async function latestCliReleases(tags, recorded) {
  const byComponent = new Map();
  const failures = [];
  for (const component of ['rust', 'python']) {
    const prefix = `${component}-v`;
    const version = latestVersion(recorded, prefix);
    const tagged = latestVersion(tags.filter(isCliTag), prefix);
    if (compareVersions(tagged, version) > 0) failures.push(`releases/cli: no recording of ${prefix}${tagged}; run node scripts/record-cli-release.mjs ${prefix}${tagged} in site/`);
    if (version === undefined) throw new Error(`releases/cli: no recording of a ${prefix} release`);
    byComponent.set(component, JSON.parse(await readFile(resolve(cliReleasesDirectory, `${prefix}${version}.json`), 'utf8')));
  }
  return { byComponent, failures };
}

/** The text of a code element, with a line break after each Expressive Code line. */
function codeText(node) {
  if (node.nodeName === '#text') return node.value;
  const text = (node.childNodes ?? []).map(codeText).join('');
  return attribute(node, 'class')?.split(' ').includes('ec-line') ? `${text}\n` : text;
}

/**
 * The `iris ...` invocations in a code text, each up to the end of its shell
 * command. A backslash at the end of a line continues the command on the next.
 */
function irisCommands(text) {
  const joined = text.replace(/[ \t]*\\\r?\n[ \t]*/g, ' ');
  return [...joined.matchAll(/(?<![\w./$"'-])iris(?=[ \t])[^\n|;&<>#`()]*/g)].map(match => match[0].trim());
}

/** The command path, options and option values of an invocation, as main's command line reads them. */
function parseCommand(command, mainCli) {
  const words = command.split(/\s+/).slice(1);
  const path = [];
  while (words.length > 0 && mainCli.commands[[...path, words[0]].join(' ')]) path.push(words.shift());
  const name = path.join(' ');
  const options = [];
  for (let index = 0; index < words.length; index++) {
    if (!words[index].startsWith('--')) continue;
    const [option, inline] = words[index].split('=', 2);
    const takesListedValue = mainCli.commands[name]?.options[option]?.length > 0;
    options.push({ option, value: takesListedValue ? (inline ?? words[++index]) : undefined });
  }
  return { path: name, options };
}

/** What a parsed invocation uses that the release's command line lacks. */
function missingFeatures({ path, options }, release) {
  const command = release.commands[path];
  const shown = `iris ${path}`.trim();
  if (!command) return [`\`${shown}\``];
  const missing = [];
  for (const { option, value } of options) {
    const values = command.options[option];
    if (!values) missing.push(`\`${shown} ${option}\``);
    else if (value !== undefined && values.length > 0 && !values.includes(value)) missing.push(`\`${shown} ${option} ${value}\``);
  }
  return missing;
}

function hasMarker(element, component) {
  for (let node = element.parentNode; node; node = node.parentNode) {
    if (attribute(node, 'data-unreleased') === component) return true;
  }
  return false;
}

function hasAncestor(element, name) {
  for (let node = element.parentNode; node; node = node.parentNode) if (node.nodeName === name) return true;
  return false;
}

function attribute(node, name) {
  return node.attrs?.find(item => item.name === name)?.value;
}
