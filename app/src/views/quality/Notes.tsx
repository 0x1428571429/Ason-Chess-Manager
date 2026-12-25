import { useCallback, useEffect, useState } from 'react';
import type { Tournament } from '../../lib/api';
import type { Translate } from '../../lib/i18n';
import { findings, type Finding } from '../../lib/quality';
import { Items, type Hands } from './Items';

const SETTINGS = ['p03', 'p04', 'p05', 'p06', 'p07', 'p10', 'p11', 'p16', 'p17'];

/** The small text shown while things are entered: no window, nothing in the way. */
export function QualityNotes({ t, tournament, tab, hands }: { t: Translate; tournament: Tournament; tab: string; hands: Hands }) {
  const [list, setList] = useState<Finding[]>([]);
  const [tick, setTick] = useState(0);
  const again = useCallback(() => setTick((n) => n + 1), []);

  useEffect(() => {
    let current = true;
    void findings(hands.index).then((all) => {
      // P19 and P31 are said once, when they are done (see `Saved`).
      if (current) setList(all.filter((f) => f.when.includes('entry') && f.id !== 'p19' && f.id !== 'p31' && f.id !== 'p45' && (tab === 'settings' ? SETTINGS.includes(f.id) : tab === 'players' ? !SETTINGS.includes(f.id) || f.id === 'p16' : f.id === 'p16')));
    }, () => current && setList([]));
    return () => { current = false; };
  }, [tournament, tab, tick, hands.index]);

  if (!list.length) return null;
  return <div className="quality-notes" role="status"><Items {...{ t, tournament, list, hands }} done={again} /></div>;
}
