import { AVATARS, PERSONAS, type Avatar as AvatarId } from '@a3/core';
import { sfx } from '../audio.ts';
import { Avatar } from './kit.tsx';

interface CastProps {
  value: AvatarId;
  self?: AvatarId;
  busy?: boolean;
  onPick: (avatar: AvatarId) => void;
}

export function CharacterArt({ value, self, busy, onPick }: CastProps) {
  return (
    <div className="cast" role="radiogroup" aria-label="角色">
      {AVATARS.map((id) => (
        <button
          type="button"
          key={id}
          data-avatar={id}
          role="radio"
          aria-checked={value === id}
          disabled={busy || self === id}
          onClick={() => {
            sfx.click();
            onPick(id);
          }}
        >
          <Avatar id={id} />
          <b>{PERSONAS[id].name}</b>
        </button>
      ))}
    </div>
  );
}
