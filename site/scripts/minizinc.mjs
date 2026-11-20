import { spawnSync } from 'node:child_process';

// The site's MiniZinc examples run only where `minizinc` is on PATH. Elsewhere
// the page shows the recorded output, and each check says once that it
// skipped running them.
let found;
export function hasMinizinc() {
  found ??= !spawnSync('minizinc', ['--version'], { encoding: 'utf8' }).error;
  return found;
}

export function minizincSkipped(what) {
  console.log(`Skipped running ${what}: minizinc is not on PATH, so its recorded output is not checked against MiniZinc.`);
}
