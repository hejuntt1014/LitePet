import { createRequire } from 'node:module';
import { readFileSync } from 'node:fs';
import { resolve, dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

export const web = dirname(fileURLToPath(import.meta.url));
export const game = resolve(web, '..');
export const qa = resolve(game, 'qa');
export const read = (...parts) => readFileSync(resolve(web, ...parts), 'utf8');
export const config = JSON.parse(read('package.json'));
const from = process.argv.slice(2).find(arg => !arg.startsWith('--'));
const local = join(web, 'node_modules');
export const modules = from ? resolve(from, 'node_modules') : local;

const requireA3 = createRequire(join(modules, '..', 'package.json'));
export function tool(name) {
  const installed = JSON.parse(read(modules, name, 'package.json')).version;
  const pinned = config.dependencies[name] || config.devDependencies[name];
  if (installed !== pinned) throw Error(name + ': expected ' + pinned + ', found ' + installed);
  return requireA3(name);
}
export const players = ['deepseek', 'claude', 'gpt', 'gemini', 'grok', 'doubao'];
