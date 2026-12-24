import { useEffect, useState, type ReactNode } from 'react';
import { invoke, type Statistics as Numbers, type Tournament } from '../lib/api';
import type { Key, Translate } from '../lib/i18n';
import { pairingTimes } from '../lib/timing';
import { Btn } from '../components/ui';

const percent = (n: number, of: number) => (of ? `${((n * 100) / of).toFixed(1)}%` : '—');

/** The event in numbers, the round being played with it: how far that one
 *  has come is among them. */
export function Statistics({ t, index, tournament, toggle, onPrint }: {
  t: Translate; index: number; tournament: Tournament; toggle: ReactNode; onPrint: () => void;
}) {
  const [numbers, setNumbers] = useState<Numbers>();
  useEffect(() => {
    let current = true;
    void invoke<Numbers>('statistics', { index, rounds: tournament.rounds.length, today: String(new Date().getFullYear()) }).then((made) => { if (current) setNumbers(made); });
    return () => { current = false; };
  }, [index, tournament]);
  // Until a round is finished there is only who takes part.
  const finished = tournament.rounds.some((r) => r.boards.every((b) => b.result !== null));
  const times = pairingTimes(tournament.name);
  const group = (name: Key, list: { of: string; count: number }[]) => list.length > 0 && (
    <section key={name}>
      <h3>{t(name)}</h3>
      <dl>{list.map(({ of, count }) => <div key={of}><dt>{name === 'sex' ? of.toUpperCase() : of}</dt><dd>{count} · {percent(count, numbers!.players)}</dd></div>)}</dl>
    </section>
  );
  return (
    <>
      <div className="toolbar">
        {toggle}
        <span className="spacer" />
        <Btn onClick={onPrint}>{t('print')}</Btn>
      </div>
      {numbers && (
        <div className="statistics">
          <section>
            <h3>{t('players')}</h3>
            <dl>
              <div><dt>{t('stat_players')}</dt><dd>{numbers.players}</dd></div>
              {finished && <div><dt>{t('stat_rated')}</dt><dd>{numbers.rated}</dd></div>}
              {finished && numbers.average !== null && <div><dt>{t('stat_averageRating')}</dt><dd>{numbers.average}</dd></div>}
              {finished && numbers.highest !== null && <div><dt>{t('stat_highestRating')}</dt><dd>{numbers.highest}</dd></div>}
            </dl>
          </section>
          {group('sex', numbers.sexes)}{group('federation', numbers.federations)}{group('title', numbers.titles)}{group('colAgeGroup', numbers.ages)}
          {finished && (
            <section>
              <h3>{t('result')}</h3>
              <dl>
                <div><dt>{t('stat_games')}</dt><dd>{numbers.games}</dd></div>
                {([['stat_whiteWins', numbers.whiteWins], ['stat_draws', numbers.draws], ['stat_blackWins', numbers.blackWins]] as const).map(([key, n]) => (
                  <div key={key}><dt>{t(key)}</dt><dd>{n} · {percent(n, numbers.games)}</dd></div>
                ))}
                <div><dt>{t('stat_forfeits')}</dt><dd>{numbers.forfeits}</dd></div>
              </dl>
            </section>
          )}
          {finished && (
            <table>
              <thead><tr><th>{t('roundColumn')}</th><th>{t('stat_entered')}</th><th>{t('stat_pairingTime')}</th><th>{t('stat_changes')}</th></tr></thead>
              <tbody>
                {numbers.rounds.map((r, i) => (
                  <tr key={i}>
                    <td>{i + 1}</td>
                    <td>{r.done} / {r.boards} · {percent(r.done, r.boards)}</td>
                    <td>{times[i + 1] === undefined ? '—' : t('seconds', (times[i + 1] / 1000).toFixed(2))}</td>
                    <td>{r.changes}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>
      )}
    </>
  );
}
