import { useEffect, useRef } from 'react';
import type { Key, Translate } from '../lib/i18n';
import { Btn } from './ui';

/** Kept as keys, so that a change of language reaches an open question. */
export interface Question {
  text: Key; n: number | string; action: Key; run: () => void;
  /** Further lines under the first, each with its own numbers. */
  more?: [Key, number?, number?, number?][];
}

/** Asks before something that loses work. The system's own `confirm` is not
 *  available in the desktop window. */
export function Confirm({ t, question, onClose }: { t: Translate; question: Question; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => dialog.current?.showModal(), []);
  return (
    <dialog ref={dialog} className="confirm" onClose={onClose}>
      <p>{t(question.text, question.n)}</p>
      {question.more?.map((line) => <p key={line[0]}>{t(...line)}</p>)}
      <div>
        <Btn onClick={onClose}>{t('back')}</Btn>
        <Btn variant="danger-soft" onClick={() => { question.run(); onClose(); }}>{t(question.action)}</Btn>
      </div>
    </dialog>
  );
}
