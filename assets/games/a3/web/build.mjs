// One IIFE, inline CSS, and embedded local media for an opaque srcdoc frame.
import { gzipSync } from 'node:zlib';
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { extname, join, relative, resolve, sep } from 'node:path';
import { web, game, qa, config, read, modules, tool, players } from './config.mjs';

const dev = process.argv.includes('--qa');
const candidate = process.argv.includes('--candidate');
const esbuild = tool('esbuild');
mkdirSync(qa, { recursive: true });

function uri(mime, bytes) {
  return 'data:' + mime + ';base64,' + bytes.toString('base64');
}

function media() {
  const speech = {}, sounds = {};
  const pack = JSON.parse(read('src/say/mandarin/index.json'));
  for (const id of players) {
    const bytes = readFileSync(join(web, 'src/say/mandarin', id + '.opus.bin'));
    if (pack[id].reduce((sum, row) => sum + row[3], 0) !== bytes.length) throw Error('Invalid Opus pack ' + id);
    speech[id] = uri('audio/ogg', bytes);
  }
  const names = readdirSync(join(web, 'src/sound')).sort();
  const effects = /^(?:bar[0-3]|bomb|charge|click|coin|cut(?:Declare|Flop|Four|Royal|Solo|Spade3|SpadeA|Triumph)|deal|done|first|flush|full|glint|heave|lose|pass|pop|royal|select[0-4]|slap[0-2]|smack|snap|start|straight|sweep|swish|thud[01]|tick[01]|triple|turn|unselect|win)\.mp3$/;
  for (const name of names) {
    if (!effects.test(name)) throw Error('Unexpected effect ' + name);
    sounds[name.slice(0, -4)] = uri('audio/mpeg', readFileSync(join(web, 'src/sound', name)));
  }
  return 'export const speech=' + JSON.stringify(speech) + ', sounds=' + JSON.stringify(sounds) + ';';
}

const mime = {'.svg':'image/svg+xml','.jpg':'image/jpeg','.png':'image/png','.webp':'image/webp','.woff2':'font/woff2'};
const embedded = {
  name: 'a3-media',
  setup(build) {
    build.onResolve({ filter: /^a3:media$/ }, () => ({ path: 'media', namespace: 'a3' }));
    build.onLoad({ filter: /.*/, namespace: 'a3' }, () => ({ contents: media(), loader: 'js' }));
    build.onResolve({ filter: /\.(?:svg|png|webp|jpg|woff2)(?:\?.*)?$/ }, args => {
      const [path, query] = args.path.split('?');
      const full = resolve(args.resolveDir, path);
      const local = relative(resolve(web,'src/art'), full).split(sep).join('/');
      if (local.startsWith('..')) throw Error('Asset outside web/src/art: ' + path);
      const bytes = readFileSync(full);
      if (query === 'raw') return { path: full, namespace: 'raw' };
      const compressed = /^characters\/[^/]+\.svg$|^props\.svg$/.test(local) && args.kind !== 'url-token';
      const url = compressed
        ? uri('image/svg+xml;compression=gzip', gzipSync(bytes, {level: 9}))
        : uri(mime[extname(full)], bytes);
      if (args.kind === 'url-token') return { path: url, external: true };
      return { path: full, namespace: 'image', pluginData: url };
    });
    build.onLoad({ filter: /.*/, namespace: 'image' }, args => ({ contents: args.pluginData, loader: 'text' }));
    build.onLoad({ filter: /.*/, namespace: 'raw' }, args => ({ contents: read(args.path), loader: 'text' }));
  }
};
const bundle = await esbuild.build({
  absWorkingDir: web,
  stdin: {
    contents: "import './src/main.tsx';" + (dev ? "import * as S from './src/store.ts';window.S=S;" : ''),
    sourcefile: 'entry.ts', resolveDir: web, loader: 'ts',
  },
  outfile: 'bundle.js', write: false, bundle: true, platform: 'browser',
  format: 'iife', target: 'es2022', jsx: 'automatic', charset: 'utf8',
  minify: true, legalComments: 'none', metafile: true,
  alias: { '@a3/core': resolve(web, 'core/index.ts') },
  plugins: [embedded], nodePaths: [modules],
  define: { 'process.env.NODE_ENV': '"production"', 'import.meta.env.DEV': 'false', 'import.meta.env.PROD': 'true' },
});
const script = bundle.outputFiles.find(f => f.path.endsWith('.js')).text;
const css = bundle.outputFiles.find(f => f.path.endsWith('.css')).text;
for (const file of Object.keys(bundle.metafile.inputs)) {
  if (file.includes('node_modules/') && !/node_modules\/(react|react-dom|scheduler|zustand)\//.test(file)) throw Error('Unexpected runtime dependency: ' + file);
}
for (const pattern of [/\b(?:eval|fetch|importScripts)\s*\(/, /\b(?:localStorage|sessionStorage|XMLHttpRequest|WebSocket|RTCPeerConnection|getUserMedia|MediaRecorder)\b/]) {
  if (pattern.test(script)) throw Error('Disallowed external capability: ' + pattern);
}
if (!css.includes('data:font/woff2;base64,') || !css.includes('ZCOOL KuaiLe') || !css.includes('Baloo 2')) throw Error('A3 fonts missing');
if (dev !== script.includes('window.S=')) throw Error('Unexpected QA export');
if (bundle.outputFiles.length !== 2) throw Error('Expected exactly CSS and JS');
const licenses = Object.keys(config.dependencies).map(name =>
  '## ' + name + ' ' + config.dependencies[name] + '\n\n' + read(modules,name,'LICENSE').trim()
);
for (const file of ['LICENSE-baloo-2','LICENSE-zcool-kuaile']) licenses.push('## ' + file.slice(8) + '\n\n' + read('src/art/fonts',file).trim());
licenses.push(read('licenses/SOUND.md').trim());
const notices = '# A3 third-party notices\n\n'+licenses.join('\n\n')+'\n';
const page = read('index.html')
  .replace('</head>', () => '<style>' + css + '</style>\n  </head>')
  .replace('<script type="module" src="/src/main.tsx"></script>', () =>
    '<script type="application/json" id="credits">' + JSON.stringify(notices).replaceAll('<','\\u003c') +
    '</script>\n    <script>' + script.replace(/<\/script/gi,'<\\/script') + '</script>');
if (/<script[^>]+\bsrc=|<iframe|<link\b/i.test(page)) throw Error('External content in the generated page');
const target = dev ? join(qa,'react.html') : candidate ? join(qa,'candidate.html') : join(game,'index.html');
if (!dev && !candidate) writeFileSync(join(web,'THIRD_PARTY.md'), notices);
writeFileSync(target,page);
console.log(JSON.stringify({file:relative(game,target),bytes:Buffer.byteLength(page),sha256:createHash('sha256').update(page).digest('hex')}));
