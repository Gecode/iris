import { mkdir, readFile, readdir, writeFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import { siteDirectory } from './markdown-sources.mjs';

// `npm run dev:docs` passes --docs-only to every prepare script. The scripts
// then need Node alone: each one skips the toolchain it would run and writes a
// placeholder that keeps the pages it feeds, and the links to them, working.
// Nothing else turns this on, so a normal dev or build still needs every tool.
export const docsOnly = process.argv.includes('--docs-only');

export const placeholderNote = 'Documentation-only development (npm run dev:docs) leaves this out; npm run dev or npm run build generates it.';

export async function writeGenerated(name, content) {
  await mkdir(resolve(siteDirectory, 'src/generated'), { recursive: true });
  await writeFile(resolve(siteDirectory, 'src/generated', name), content);
}

// A placeholder reference: its index page and every page of it that the site's
// own sources link to, so that those links resolve.
export async function placeholderReference(path) {
  const pattern = new RegExp(`${path.replaceAll('/', '\\/')}([a-z0-9/-]*)`, 'g');
  const slugs = new Set(['']);
  for (const file of await sourceFiles(resolve(siteDirectory, 'src'))) {
    for (const [, slug] of (await readFile(file, 'utf8')).matchAll(pattern)) slugs.add(slug.replace(/\/+$/, ''));
  }
  return [...slugs].sort().map(slug => ({
    slug,
    title: slug === '' ? 'API reference' : slug,
    headings: [],
    html: `<p>${placeholderNote}</p>`,
  }));
}

async function sourceFiles(directory) {
  const entries = await readdir(directory, { recursive: true, withFileTypes: true });
  return entries
    .filter(entry => entry.isFile() && /\.(astro|mdx?|ts)$/.test(entry.name) && !entry.parentPath.includes('generated'))
    .map(entry => resolve(entry.parentPath, entry.name));
}
