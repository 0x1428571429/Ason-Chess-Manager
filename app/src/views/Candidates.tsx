import { useEffect, useState } from 'react';
import { invoke, type Tournament } from '../lib/api';
import type { Translate } from '../lib/i18n';
import type { Candidate } from '../lib/pairingTrace';
import { nameOf } from '../lib/adjust';
import './cycle.css';

/** Who could take the other seat, the best first (S27 7). */
export function Candidates({ t, index, tournament, round, player, among, pick }: {
  t: Translate; index: number; tournament: Tournament; round: number; player: number;
  /** Those still waiting; only they can be chosen. */
  among: number[];
  /** `barred`: they have met or are set not to, so the pairing has to be forced. */
  pick: (other: number, barred: boolean) => void;
}) {
  const [list, setList] = useState<Candidate[]>([]);
  useEffect(() => {
    void invoke<Candidate[]>('pairing_candidates', { index, round, player }).then(setList, () => setList([]));
  }, [index, round, player, tournament]);
  const name = (n: number) => `${n}. ${nameOf(tournament.players, n)}`;
  const shown = list.filter((c) => among.includes(c.player));
  if (!shown.length) return null;
  return (
    <section className="candidates" aria-label={t('cdTitle', name(player))}>
      <table>
        <thead><tr>
          <th>{t('cdName')}</th><th>{t('cdFit')}</th><th>{t('cdDiff')}</th><th>{t('cdColour')}</th><th>{t('cdMet')}</th><th>{t('cdFloat')}</th>
          <th title={t('cdRestHint')}>{t('cdRest')}</th>
        </tr></thead>
        <tbody>
          {shown.map((c) => {
            const barred = c.met !== null || c.forbidden;
            return (
              <tr key={c.player} className={barred ? 'barred' : ''}>
                <td><button type="button" className="seat" onClick={() => pick(c.player, barred)}>{name(c.player)}</button></td>
                <td>{c.suitability === null ? '—' : `${c.suitability}%`}</td>
                <td>{c.diff > 0 ? `+${c.diff}` : c.diff}</td>
                <td>{c.colourOk ? '✓' : '✗'}</td>
                <td>{c.met === null ? t('cdNo') : t('cdRound', c.met)}</td>
                <td>{c.floats ? t('cdDown') : '—'}</td>
                <td>{c.rest ? t('cdYes') : t('cdNo')}</td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </section>
  );
}
