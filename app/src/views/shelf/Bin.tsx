import { useState } from 'react';
import type { Tournament } from '../../lib/api';
import { errorText, type Translate } from '../../lib/i18n';
import { change, moment } from '../../lib/shelf';
import { Btn } from '../../components/ui';
import { Modal } from './Modal';

/** What was deleted and can still be brought back. */
export function Bin({ t, all, locked, onData, onClose }: { t: Translate; all: Tournament[]; locked: boolean; onData: (all: Tournament[]) => void; onClose: () => void }) {
  const [asked, setAsked] = useState<number>();
  const [typed, setTyped] = useState('');
  const [error, setError] = useState('');
  const act = (call: unknown) => void change(call).then(
    (next) => { onData(next); setAsked(undefined); setTyped(''); setError(''); }, (reason) => setError(String(reason)));
  const items = all.map((item, index) => ({ item, index })).filter(({ item }) => item.trashed);
  const title = t('recycleBin', items.length);
  return (
    <Modal title={title} onClose={onClose}>
      {error && <p className="error" role="alert">{errorText(t, error)}</p>}
      <ul className="steps shelf-steps">
        {items.map(({ item, index }) => {
          const wanted = [...item.name].slice(0, 2).join('');
          return (
            <li key={item.id ?? index}>
              <span>{item.name}</span><small> {moment(item.trashed!)}</small>
              <Btn disabled={locked} onClick={() => act({ untrash: { index } })}>{t('restore')}</Btn>
              <Btn variant="danger-soft" disabled={locked} onClick={() => { setAsked(index); setTyped(''); }}>{t('deleteForGood')}</Btn>
              {asked === index && (
                <form onSubmit={(e) => { e.preventDefault(); act({ delete_for_good: { index, typed } }); }}>
                  <label>{t('typeToDeleteConfirm', wanted)}<input autoFocus value={typed} onChange={(e) => setTyped(e.target.value)} /></label>
                  <Btn type="submit" variant="danger-soft">{t('deleteForGood')}</Btn>
                </form>
              )}
            </li>
          );
        })}
      </ul>
      <div className="column"><Btn onClick={onClose}>{t('close')}</Btn></div>
    </Modal>
  );
}
