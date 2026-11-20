// Records the commands and options of the `iris` binary of a release as
// site/releases/cli/TAG.json, for check-releases.mjs.
//
// Usage, from site/: node scripts/record-cli-release.mjs TAG [REF]
// TAG is a rust-v or python-v tag; the Python package's `iris` command runs
// the command line of the Rust crates in its tree. REF, which defaults to
// TAG, names the commit to build, so that a release commit can record itself
// before it is tagged.
import { spawnSync } from 'node:child_process';
import { mkdtemp, mkdir, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { cliSurface } from './cli-surface.mjs';
import { cliReleasesDirectory, isCliTag } from './releases.mjs';
import { repository } from './markdown-sources.mjs';

const [tag, ref = tag, ...rest] = process.argv.slice(2);
if (!tag || rest.length > 0 || !isCliTag(tag)) {
  console.error('usage: node scripts/record-cli-release.mjs TAG [REF]  (TAG is rust-vVERSION or python-vVERSION)');
  process.exit(2);
}
const recording = { tag, ...(await recordRef(ref)) };
await mkdir(cliReleasesDirectory, { recursive: true });
const path = resolve(cliReleasesDirectory, `${tag}.json`);
await writeFile(path, `${JSON.stringify(recording, null, 2)}\n`);
console.log(`Recorded ${Object.keys(recording.commands).length} commands of ${tag} from ${ref} in ${path}`);

/** Builds `iris` from the `rust/` tree of `ref` in a temporary directory and reads its help. */
async function recordRef(ref) {
  const directory = await mkdtemp(join(tmpdir(), 'iris-cli-release-'));
  try {
    return cliSurface(buildCli(ref, directory));
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
}

function buildCli(ref, directory) {
  run('sh', ['-c', 'git -C "$1" archive "$2" rust | tar -x -C "$3"', 'sh', repository, ref, directory]);
  // A target directory of its own: Cargo can take another tree of the same layout for fresh.
  const target = join(directory, 'target');
  run('cargo', ['build', '--locked', '-p', 'gecode-iris-cli', '--bin', 'iris'], { cwd: join(directory, 'rust'), env: { ...process.env, CARGO_TARGET_DIR: target } });
  return join(target, 'debug', 'iris');
}

function run(program, args, options = {}) {
  const result = spawnSync(program, args, { stdio: ['ignore', 'inherit', 'inherit'], ...options });
  if (result.status !== 0) throw new Error(`${program} ${args.join(' ')} failed with status ${result.status}`);
}
