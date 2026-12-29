import { spawnSync } from 'node:child_process';
import { mkdirSync, writeFileSync, unlinkSync } from 'node:fs';
import { join } from 'node:path';
import { web, modules, qa, read } from './config.mjs';

const base = JSON.parse(read('tsconfig.json'));
const paths = { '@a3/core':[join(web,'core/index.ts')] };
for (const name of ['react','react-dom','zustand']) {
  const path = join(modules, name === 'zustand' ? name : '@types/'+name);
  paths[name]=[join(path,'index.d.ts')];
  paths[name+'/*']=[join(path,'*')];
}
mkdirSync(qa,{recursive:true});
const path = join(qa,'check-'+process.pid+'.json');
writeFileSync(path, JSON.stringify({
  compilerOptions: {...base.compilerOptions, paths, types: []},
  include: base.include.map(dir=>join(web,dir))
}));
try {
  const result = spawnSync(process.execPath,[join(modules,'typescript/bin/tsc'),'-p',path],{cwd:web,stdio:'inherit'});
  if (result.error) throw result.error;
  process.exitCode=result.status??1;
} finally {
  unlinkSync(path);
}
