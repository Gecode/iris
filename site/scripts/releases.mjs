import { spawnSync } from 'node:child_process';
import { readFile, readdir } from 'node:fs/promises';
import { resolve } from 'node:path';
import { repository, siteDirectory } from './markdown-sources.mjs';

/** Where record-cli-release.mjs writes one recording per CLI release tag. */
export const cliReleasesDirectory = resolve(siteDirectory, 'releases/cli');

/** The tags whose trees release an `iris` binary: the Rust CLI and the Python package's console script. */
export const isCliTag = tag => /^(rust|python)-v\d+\.\d+\.\d+$/.test(tag);

/** The components a marker can name, with their tag prefixes, latest releases and next versions. */
export async function releaseComponents() {
  return JSON.parse(await readFile(resolve(siteDirectory, 'src/data/releases.json'), 'utf8'));
}

export function gitTags() {
  const result = spawnSync('git', ['-C', repository, 'tag', '--list'], { encoding: 'utf8' });
  if (result.status !== 0) throw new Error(`git tag --list failed:\n${result.stderr}`);
  return result.stdout.split('\n').filter(Boolean);
}

/** The tags of recorded CLI releases, from the file names in cliReleasesDirectory. */
export async function recordedCliTags() {
  return (await readdir(cliReleasesDirectory)).filter(name => name.endsWith('.json')).map(name => name.slice(0, -'.json'.length));
}

/** The highest version among `tags` that start with `prefix`, or undefined. */
export function latestVersion(tags, prefix) {
  return tags.filter(tag => tag.startsWith(prefix)).map(tag => tag.slice(prefix.length)).sort(compareVersions).at(-1);
}

/** Orders `MAJOR.MINOR.PATCH` versions, with undefined, for no release, first. */
export function compareVersions(a, b) {
  if (a === undefined || b === undefined) return (a === undefined ? 0 : 1) - (b === undefined ? 0 : 1);
  const [left, right] = [a, b].map(version => version.split('.').map(Number));
  return left[0] - right[0] || left[1] - right[1] || left[2] - right[2];
}
