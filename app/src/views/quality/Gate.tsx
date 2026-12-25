import { useCallback, useEffect, useRef, useState } from 'react';
import type { Tournament } from '../../lib/api';
import type { Translate } from '../../lib/i18n';
import { findings, guarding, type Exit, type Finding } from '../../lib/quality';
import { Btn } from '../../components/ui';
import { Items, type Hands } from './Items';
import { unread } from './shown';

/** The panel before a way out (S34, 5.1). With nothing to say it steps aside;
 *  what must be put right keeps the way closed. */
export function QualityGate({ t, tournament, exit, label, hands, onContinue, onCancel }: {
  t: Translate; tournament: Tournament; exit: Exit | 'trf'; label: string; hands: Hands; onContinue: () => void; onCancel: () => void;
}) {
  const [list, setList] = useState<Finding[]>();
  const [tick, setTick] = useState(0);
  const shown = useRef(false);
  const again = useCallback(() => setTick((n) => n + 1), []);

  useEffect(() => {
    let current = true;
    void findings(hands.index).then((all) => {
      if (!current) return;
      const mine = guarding(all, exit);
      // Nothing to say, and nothing was said: straight through.
      // Pairing goes on by itself once the plan has room for the round (P09).
      if (!mine.length && (!shown.current || exit === 'pairing')) return onContinue();
      // Advice already read at this way out is not said again (4.4); what must be
      // put right always is. A round with every result in is only good news (P43).
      const asked = mine.filter((f) => !(f.id === 'p43' && !f.params.missing));
      if (!shown.current && !asked.some((f) => f.level === 'must') && !unread(tournament, exit, asked)) return onContinue();
      shown.current = true;
      setList(mine);
    }, (reason) => hands.fail(String(reason)));
    return () => { current = false; };
    // The event changes under the panel when a button puts something right.
  }, [tournament, tick]);

  if (!list) return null;
  const closed = list.some((f) => f.level === 'must');
  // Leaving for another page closes the panel.
  const inside = { ...hands, go: (...to: Parameters<Hands['go']>) => { onCancel(); hands.go(...to); }, ratings: () => { onCancel(); hands.ratings(); } };
  return (
    <div className="ask wide quality-gate">
      <div role="dialog" aria-modal="true" aria-label={t('qcTitle')} onKeyDown={(e) => { if (e.key === 'Escape') { e.stopPropagation(); onCancel(); } }}>
        <h2>{t('qcTitle')}</h2>
        <Items {...{ t, tournament, list }} hands={inside} focus={closed} done={again} />
        <div className="row">
          <span className="spacer" />
          <Btn onClick={onCancel}>{t('qcCancel')}</Btn>
          <Btn key={String(closed)} variant="primary" autoFocus={!closed} disabled={closed} onClick={onContinue}>{label}</Btn>
        </div>
      </div>
    </div>
  );
}
