import { spawnSync } from 'node:child_process';

/**
 * The commands and options of an `iris` binary, read from its help.
 *
 * The result maps each command path (`''` for `iris` itself, `'read'`,
 * `'gen builder'`) to its options, and each long option to the values it
 * accepts; an option that takes any value, or none, has an empty list.
 */
export function cliSurface(binary) {
  const commands = {};
  const visit = path => {
    const help = parseHelp(runHelp(binary, path));
    commands[path.join(' ')] = { options: help.options };
    for (const name of help.commands) visit([...path, name]);
  };
  visit([]);
  return { version: runVersion(binary), commands };
}

function runHelp(binary, path) {
  const result = spawnSync(binary, [...path, '--help'], { encoding: 'utf8', env: { ...process.env, COLUMNS: '1000' } });
  if (result.status !== 0) throw new Error(`${binary} ${[...path, '--help'].join(' ')} failed:\n${result.stderr}`);
  return result.stdout;
}

function runVersion(binary) {
  const result = spawnSync(binary, ['--version'], { encoding: 'utf8' });
  if (result.status !== 0) throw new Error(`${binary} --version failed:\n${result.stderr}`);
  return result.stdout.trim();
}

/** Reads the `Commands:` and `Options:` sections of clap's help text. */
function parseHelp(text) {
  const commands = [];
  const entries = [];
  let section = null;
  for (const line of text.split('\n')) {
    const heading = /^(\w[\w ]*):$/.exec(line);
    if (heading) {
      section = heading[1];
      continue;
    }
    if (!line.trim()) continue;
    if (section === 'Commands') {
      const name = /^ {2}(\S+)/.exec(line)?.[1];
      if (name && name !== 'help') commands.push(name);
    } else if (section === 'Options') {
      // An option starts with a dash; deeper lines continue its description.
      if (/^\s+-/.test(line)) entries.push(line);
      else if (entries.length > 0) entries[entries.length - 1] += ` ${line.trim()}`;
    }
  }
  const options = {};
  for (const entry of entries) {
    const name = /--[\w-]+/.exec(entry)?.[0];
    if (!name) continue;
    const values = /\[possible values: ([^\]]*)\]/.exec(entry)?.[1];
    options[name] = values ? values.split(',').map(value => value.trim()) : [];
  }
  return { commands, options };
}
