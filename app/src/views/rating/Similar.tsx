import { useState } from 'react';
import type { Translate } from '../../lib/i18n';
import type { Similar } from '../../lib/ratings';
import { Btn } from '../../components/ui';
import { Modal } from './Modal';

/** Before adding someone who looks like a player already on the list, asks.
 *  Gives back the places of the candidates to leave out. */
export function useSimilar(t: Translate) {
  const [asking, setAsking] = useState<{ all: Similar[]; at: number; skip: number[]; done: (skip: number[] | null) => void } | null>(null);
  const confirm = (all: Similar[]) => (all.length
    ? new Promise<number[] | null>((done) => setAsking({ all, at: 0, skip: [], done }))
    : Promise.resolve<number[] | null>([]));
  const answer = (same: boolean) => {
    if (!asking) return;
    const { all, at, done } = asking;
    const skip = same ? [...asking.skip, all[at].place] : asking.skip;
    if (at + 1 < all.length) { setAsking({ ...asking, at: at + 1, skip }); return; }
    setAsking(null);
    done(skip);
  };
  const one = asking?.all[asking.at];
  const window = asking && one && (
    <Modal label={t('ratingSimilarTitle')} onClose={() => { setAsking(null); asking.done(null); }}>
      <p>{t('ratingSimilar', one.name, one.birth || '—', one.number)}</p>
      <div className="actions">
        <Btn autoFocus onClick={() => answer(true)}>{t('ratingSame')}</Btn>
        <Btn onClick={() => answer(false)}>{t('ratingOther')}</Btn>
      </div>
    </Modal>
  );
  return { confirm, window };
}
