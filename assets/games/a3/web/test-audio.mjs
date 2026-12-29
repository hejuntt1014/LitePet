// Decode shipped effects and per-line Opus slices with the browser's own codec.
// OfflineAudioContext never routes decoded samples to a physical output.
import assert from 'node:assert/strict';
import { join } from 'node:path';
import { readFileSync, readdirSync } from 'node:fs';
import { game, web, players, read } from './config.mjs';
import { harness } from './browser.mjs';

const file=join(game,'index.html');
const html=read(file);
const lines=JSON.parse(read('src/say/mandarin/index.json'));
assert.deepEqual(Object.keys(lines).sort(),[...players].sort());
const clips=[];
function base64(path,mime) {
  const bytes=readFileSync(join(web,'src',path));
  const data=bytes.toString('base64');
  assert(html.includes('data:'+mime+';base64,'+data),'missing '+path);
  return bytes;
}
const effects=readdirSync(join(web,'src/sound'));
assert(!effects.some(n=>/table|lobby/i.test(n)));
for (const name of effects) clips.push(base64('sound/'+name,'audio/mpeg').toString('base64'));
for (const id of players){
  const data=base64('say/mandarin/'+id+'.opus.bin','audio/ogg');
  let pos=0;
  for(const [, , , size] of lines[id]){
    clips.push(data.subarray(pos,pos+size).toString('base64'));
    pos+=size;
  }
  assert.equal(pos,data.length);
}
const app=await harness({file});
try{
  const frame=await app.open();
  const parsed=await frame.evaluate(async clips=>{
    const audio=new OfflineAudioContext(1,44100,44100);
    let count=0;
    for(let i=0;i<clips.length;i+=8) {
      const group=await Promise.all(clips.slice(i,i+8).map(async encoded=>{
        const text=atob(encoded);
        const data=new Uint8Array(text.length);
        for(let j=0;j<data.length;j++)data[j]=text.charCodeAt(j);
        return audio.decodeAudioData(data.buffer);
      }));
      count+=group.filter(x=>x.duration>0&&x.numberOfChannels>0).length;
    }
    return count;
  },clips);
  assert.equal(parsed,clips.length);
  await app.verify();
  console.log('A3 audio verified:',effects.length,'effects and',parsed-effects.length,'character lines');
} finally {await app.close();}
