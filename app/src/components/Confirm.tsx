import { useEffect, useRef, useState } from 'react';
import type { Key, Translate } from '../lib/i18n';
import { Btn } from './ui';

/** Kept as keys, so that a change of language reaches an open question. */
export interface Question {
  text: Key; n: number | string; action: Key; run: () => void;
  /** Further lines under the first, each with its own numbers. */
  more?: [Key, number?, number?, number?][];
  /** What has to be typed before the action can be taken. */
  type?: string;
}

/** Asks before something that loses work. The system's own `confirm` is not
 *  available in the desktop window. */
export function Confirm({ t, question, onClose }: { t: Translate; question: Question; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [typed, setTyped] = useState('');
  useEffect(() => dialog.current?.showModal(), []);
  return (
    <dialog ref={dialog} className="confirm" onClose={onClose}>
      <p>{t(question.text, question.n)}</p>
      {question.more?.map((line) => <p key={line[0]}>{t(...line)}</p>)}
      {question.type && <label className="typed">{t('typeRound', question.type)}<input inputMode="numeric" value={typed} onChange={(e) => setTyped(e.target.value)} /></label>}
      <div>
        <Btn onClick={onClose}>{t('back')}</Btn>
        <Btn variant="danger-soft" disabled={!!question.type && typed.trim() !== question.type} onClick={() => { question.run(); onClose(); }}>{t(question.action)}</Btn>
      </div>
    </dialog>
  );
}
