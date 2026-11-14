import { createServer } from 'node:http';
import { readFile, stat } from 'node:fs/promises';
import { resolve, extname } from 'node:path';
import { siteDirectory } from './markdown-sources.mjs';

const mediaTypes = { '.wasm': 'application/wasm', '.js': 'text/javascript', '.html': 'text/html', '.css': 'text/css', '.json': 'application/json', '.woff2': 'font/woff2', '.svg': 'image/svg+xml', '.png': 'image/png' };

// Serves the existing build on loopback, as the checks need it; close() stops it.
export async function serveBuild() {
  const dist = resolve(siteDirectory, 'dist');
  const server = createServer(async (req, res) => {
    try {
      const path = resolve(dist, '.' + decodeURIComponent(new URL(req.url, 'http://localhost').pathname));
      if (path !== dist && !path.startsWith(dist + '/')) { res.writeHead(403).end(); return; }
      const file = (await stat(path)).isDirectory() ? resolve(path, 'index.html') : path;
      const bytes = await readFile(file);
      res.writeHead(200, { 'Content-Type': mediaTypes[extname(file)] ?? 'application/octet-stream' }); res.end(bytes);
    } catch { res.writeHead(404).end(); }
  });
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  return {
    origin: `http://127.0.0.1:${server.address().port}`,
    close: () => new Promise(resolve => server.close(resolve)),
  };
}
