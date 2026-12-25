import { entryOf, stateOf } from '../lib/byes';
import { useEffect, useState } from 'react';
import { invoke, points, type Tournament } from '../lib/api';
import { cells } from '../lib/cells';
import type { Key, Translate } from '../lib/i18n';
import { usePage } from '../components/Pager';
import { Btn } from '../components/ui';
import { ExpiredList } from './filing/marks';

interface Check { preference: 'white' | 'black' | ''; strength: 'absolute' | 'strong' | 'mild' | ''; floats: ('up' | 'down' | '')[] }

const ARROWS = { up: '↑', down: '↓', '': '' } as const;

/** What the pairing engine holds about each player, for the arbiter to check. */
export function Checklist({ t, index, tournament, onClose }: { t: Translate; index: number; tournament: Tournament; onClose: () => void }) {
  const [checks, setChecks] = useState<Check[]>([]);
  useEffect(() => { void invoke<Check[]>('checklist', { index }).then(setChecks); }, [index, tournament]);
  const { shown, pager, print } = usePage(tournament.standings);
  const table = cells(tournament);
  const wanted = (check: Check) => check.preference && check.strength
    ? `${t(check.preference)} · ${t(check.strength as Key)}` : '—';
  const away = (number: number) => {
    const next = tournament.rounds.length + 1;
    if (stateOf(tournament, tournament.players[number - 1]) === 'withdrawn') return t('withdrawn');
    const bye = entryOf(tournament, number, next);
    return bye ? t(({ half: 'byeHalf', zero: 'byeZero', full: 'byeFull', pairing: 'bye' } as const)[bye]) : '';
  };
  return (
    <>
      <h2 className="print-only">{tournament.name} · {t('checklist')} · {t('round', tournament.rounds.length)}</h2>
      <div className="toolbar">
        <Btn onClick={onClose}>‹</Btn>
        <strong>{t('checklist')}</strong>
        <span className="spacer" />
        <Btn onClick={print}>{t('print')}</Btn>
      </div>
      <ExpiredList {...{ t, index, tournament }} />
      <div className="wide">
        <table>
          <thead>
            <tr>
              <th>#</th><th>{t('name')}</th><th>{t('points')}</th>
              {tournament.rounds.map((_, i) => <th key={i}>R{i + 1}</th>)}
              <th>{t('colorWanted')}</th><th>{t('floatLast')}</th><th>{t('floatBefore')}</th><th>{t('nextRound')}</th>
            </tr>
          </thead>
          <tbody>
            {shown.map((row) => {
              const check = checks[row.number - 1];
              return (
                <tr key={row.number}>
                  <td>{row.number}</td>
                  <td>{tournament.players[row.number - 1].name}</td>
                  <td>{points(row.points)}</td>
                  {tournament.rounds.map((_, i) => {
                    const c = table[row.number - 1][i];
                    return <td key={i}>{c && (c.opponent === null ? '—' : `${c.opponent}${c.color}`)}</td>;
                  })}
                  <td>{check && wanted(check)}</td>
                  <td>{check && ARROWS[check.floats[0]]}</td>
                  <td>{check && ARROWS[check.floats[1]]}</td>
                  <td>{away(row.number)}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      {pager}
    </>
  );
}
