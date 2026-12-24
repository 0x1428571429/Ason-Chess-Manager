import { useState } from 'react';
import type { Translate } from '../../lib/i18n';
import type { Tournament } from '../../lib/api';
import { Btn } from '../../components/ui';
import { Batch } from './Batch';
import { Library } from './Library';
import { Update } from './Update';

export type Window = 'update' | 'batch' | 'library';

/** The rating list windows, whichever button or menu opened one. */
export function RatingWindow({ t, index, tournament, open, onData, onClose }: {
  t: Translate; index: number; tournament: Tournament; open: Window; onData: () => Promise<unknown>; onClose: () => void;
}) {
  if (open === 'library') return <Library t={t} onClose={onClose} />;
  const Which = open === 'update' ? Update : Batch;
  return <Which {...{ t, index, tournament, onData, onClose }} />;
}

/** The "rating list" menu of the bar above the tabs. */
export function RatingMenu({ t, onOpen, canAdd }: { t: Translate; onOpen: (window: Window) => void; canAdd: boolean }) {
  const [shown, setShown] = useState(false);
  const item = (window: Window, label: string) => (
    <li role="none"><button type="button" role="menuitem" onClick={() => { setShown(false); onOpen(window); }}>{label}</button></li>
  );
  return (
    <>
      <Btn onClick={() => setShown(!shown)}>{t('ratingMenu')} ▾</Btn>
      {shown && (
        <ul role="menu" aria-label={t('ratingMenu')} onKeyDown={(e) => { if (e.key === 'Escape') setShown(false); }}>
          {item('update', t('ratingUpdate'))}
          {canAdd && item('batch', t('ratingBatch'))}
          {item('library', t('ratingVersions'))}
        </ul>
      )}
    </>
  );
}
