import { useStore } from '../store.ts';
import { CutTitle } from './Cut.tsx';
import { Title } from './Lobby.tsx';
import { Modals } from './Modals.tsx';
import { Table } from './Table.tsx';

export function App() {
  const phase = useStore((s) => s.phase);
  const inRoom = useStore((s) => !!s.room);
  return (
    <>
      {phase === 'ready' && (inRoom ? <Table /> : <Title />)}
      <CutTitle />
      <Modals />
      <Toasts />
    </>
  );
}

function Toasts() {
  const toasts = useStore((s) => s.toasts);
  return (
    <div className="toasts" aria-live="polite">
      {toasts.map((toast) => (
        <p key={toast.id} className={toast.tone}>
          {toast.text}
        </p>
      ))}
    </div>
  );
}
