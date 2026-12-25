// S34 4.4: what still waits for the organiser, and what was waved through, to
// be had back.
import { useEffect, useState } from 'react';
import { invoke, type Tournament } from '../../lib/api';
import type { Translate } from '../../lib/i18n';
import { hub, sentence, type Hub } from '../../lib/quality';
import { Btn } from '../../components/ui';
import { Items, type Hands } from './Items';

export function QualityBell({ t, tournament, hands }: { t: Translate; tournament: Tournament; hands: Hands }) {
  const [found, setFound] = useState<Hub>({ open: [], ignored: [] });
  const [open, setOpen] = useState(false);
  const [tick, setTick] = useState(0);
  const again = () => setTick((n) => n + 1);

  useEffect(() => {
    let current = true;
    void hub(hands.index).then((next) => current && setFound(next), () => current && setFound({ open: [], ignored: [] }));
    return () => { current = false; };
  }, [tournament, tick, hands.index]);

  const count = found.open.filter((f) => f.level === 'should').length;
  const leave = { ...hands, go: (...to: Parameters<Hands['go']>) => { setOpen(false); hands.go(...to); }, ratings: () => { setOpen(false); hands.ratings(); } };
  const restore = async (keys: string[]) => {
    hands.onData(await invoke<Tournament[]>('quality_act', { index: hands.index, act: { do: 'restore', keys } }));
    again();
  };
  return (
    <>
      <button type="button" className="cloud bell" aria-label={`${t('qcHub')} ${count}`} onClick={() => setOpen(true)}>
        <span aria-hidden="true">🔔</span>{count > 0 && <span className="badge" data-testid="quality-badge">{count}</span>}
      </button>
      {open && (
        <div className="ask wide quality-gate">
          <div role="dialog" aria-modal="true" aria-label={t('qcHub')} onKeyDown={(e) => { if (e.key === 'Escape') { e.stopPropagation(); setOpen(false); } }}>
            <h2>{t('qcHub')}</h2>
            <h3>{t('qcHubOpen')}</h3>
            {found.open.length ? <Items {...{ t, tournament, list: found.open }} hands={leave} done={again} /> : <p className="hint">{t('qcHubEmpty')}</p>}
            {found.ignored.length > 0 && (
              <>
                <h3>{t('qcHubIgnored')}</h3>
                <ul className="quality-list">
                  {found.ignored.map((f, i) => (
                    <li key={`${f.keys.join()} ${i}`} data-ignored={f.id}>
                      <span /><span>{sentence(t, f, tournament)}</span>
                      <Btn onClick={() => void restore(f.keys).catch((reason) => hands.fail(String(reason)))}>{t('qcRestore')}</Btn>
                    </li>
                  ))}
                </ul>
              </>
            )}
            <div className="row">
              <span className="spacer" />
              <Btn autoFocus onClick={() => setOpen(false)}>{t('close')}</Btn>
            </div>
          </div>
        </div>
      )}
    </>
  );
}
