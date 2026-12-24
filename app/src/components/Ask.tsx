import { useEffect, useEffectEvent, useState } from 'react';
import type { Key, Translate } from '../lib/i18n';
import { Btn } from './ui';

export type Choice = { label: string; run: () => void };

/** A question kept as keys, so that a change of language reaches it. */
export interface Asked { title: [Key, (number | string)?, (number | string)?, (number | string)?]; choices: { label: Key; k?: string; run: () => void }[] }

export const Translated = ({ t, asked }: { t: Translate; asked: Asked }) => (
  <Ask title={t(...asked.title)} choices={asked.choices.map(({ label, k, run }) => ({ label: t(label, undefined, undefined, k), run }))} />
);

/**
 * A question in the middle of the window: ↑↓ move between the answers, Enter
 * takes the marked one, Esc the last one (cancel). Other keys do nothing.
 */
export function Ask({ title, body, choices }: { title: string; body?: string; choices: Choice[] }) {
  const [at, setAt] = useState(0);
  const onKey = useEffectEvent((event: KeyboardEvent) => {
    const step = event.key === 'ArrowUp' ? -1 : event.key === 'ArrowDown' ? 1 : 0;
    if (step) setAt((at + step + choices.length) % choices.length);
    else if (event.key === 'Enter') choices[at].run();
    else if (event.key === 'Escape') choices[choices.length - 1].run();
    else if (event.key === 'Tab') return;
    event.preventDefault();
  });
  useEffect(() => {
    const listen = (event: KeyboardEvent) => onKey(event);
    window.addEventListener('keydown', listen);
    return () => window.removeEventListener('keydown', listen);
  }, []);
  return (
    <div className="ask">
      <div role="alertdialog" aria-modal="true" aria-label={title}>
        <h2>{title}</h2>
        {body && <p>{body}</p>}
        <div className="column">
          {choices.map((choice, i) => (
            <Btn key={choice.label} variant={i === at ? 'primary' : 'secondary'} onClick={choice.run}>{choice.label}</Btn>
          ))}
        </div>
      </div>
    </div>
  );
}
