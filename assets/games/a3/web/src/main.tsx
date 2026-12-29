import './ui/styles.css';
import { createRoot } from 'react-dom/client';
import { initAudio, setAudioPaused } from './audio.ts';
import { initSay, stopLines } from './say.ts';
import { loadOpen, resume, watchLink } from './net.ts';
import { set, toast, useStore } from './store.ts';
import { App } from './ui/App.tsx';
import { prepareCards } from './ui/cards.tsx';

function start(): void {
  initAudio(stopLines);
  initSay();
  useStore.subscribe((state, before) => {
    const paused = state.hidden || state.paused;
    if (paused === (before.hidden || before.paused)) return;
    setAudioPaused(paused);
    if (paused) stopLines();
  });
  createRoot(document.getElementById('root')!).render(<App />);
  watchLink();
  void loadOpen();
  void resume();
  const splash = document.getElementById('splash');
  const stage = document.getElementById('stage') as HTMLCanvasElement;
  void prepareCards().catch(() => toast('牌面加载失败，请重新进入游戏。', 'bad'));
  void import('./stage/index.ts')
    .then(({ startStage }) => startStage(stage))
    .then(() => stage.classList.add('ready'))
    .catch((error: unknown) => {
      console.error('场景启动失败', error);
      set({ stage: { progress: 1, failed: true }, settled: true, dealing: null });
      toast('海岛场景无法加载，已切换为平面牌桌。', 'bad');
    })
    .finally(() => {
      splash?.classList.add('gone');
      setTimeout(() => splash?.remove(), 600);
    });
}

start();
