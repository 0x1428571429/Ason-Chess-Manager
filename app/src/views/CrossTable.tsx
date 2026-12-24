import type { ReactNode } from 'react';
import { points, type Tournament } from '../lib/api';
import { cells } from '../lib/cells';
import type { Translate } from '../lib/i18n';
import { usePage } from '../components/Pager';
import { Btn } from '../components/ui';

/** Swiss: one line per player, one column per round. Round robin: everyone
 *  against everyone, in starting order. */
export function CrossTable({ t, tournament, toggle }: { t: Translate; tournament: Tournament; toggle: ReactNode }) {
  const robin = tournament.system === 'roundRobin';
  // Someone struck out of a round robin has no standing but keeps a line here.
  const rows = robin
    ? tournament.players.map((_, i) => tournament.standings.find((s) => s.number === i + 1) ?? { number: i + 1, points: null, rank: null })
    : tournament.standings;
  const gone = (number: number) => tournament.players[number - 1].withdrawnFromRound !== undefined;
  const struck = (number: number) => robin && gone(number) && !tournament.players[number - 1].rrWithdrawalCounts;
  const { shown, pager, print } = usePage(rows);
  const table = cells(tournament);
  const columns = robin ? tournament.players.map((_, i) => i + 1) : tournament.rounds.map((_, i) => i + 1);
  // By rank, opponents are named by their line in this table.
  const line = new Map(rows.map((row, i) => [row.number, i + 1]));
  const cell = (number: number, column: number) => {
    if (robin) {
      if (number === column) return '×';
      const games = table[number - 1].filter((c) => c?.opponent === column)
        .map((c) => c.score || (gone(number) || gone(column) ? t('outMark') : '·')).join(' ');
      return games && (struck(number) || struck(column)) ? `(${games})` : games;
    }
    const c = table[number - 1][column - 1];
    if (!c) return '';
    if (c.opponent !== null) return `${line.get(c.opponent)}${c.color} ${c.score}`;
    return c.bye === 'pairing' ? t('bye') : c.bye === 'full' ? '+' : c.bye === 'half' ? '½' : '−';
  };
  return (
    <>
      <h2 className="print-only">{tournament.name} · {t('crossTable')} · {t('round', tournament.rounds.length)}</h2>
      <div className="toolbar">
        {toggle}
        <span className="spacer" />
        <Btn onClick={print}>{t('print')}</Btn>
      </div>
      <div className="wide">
        <table>
          <thead>
            <tr>
              <th>{robin ? '#' : t('rank')}</th><th>{t('name')}</th><th>{t('rating')}</th>
              {columns.map((column) => <th key={column}>{robin ? column : `R${column}`}</th>)}
              <th>{t('points')}</th>{robin && <th>{t('rank')}</th>}
            </tr>
          </thead>
          <tbody>
            {shown.map((row) => (
              <tr key={row.number}>
                <td>{line.get(row.number) && (robin ? row.number : line.get(row.number))}</td>
                <td>{tournament.players[row.number - 1].name}{gone(row.number) && <span className="mark">{t('outMark')}</span>}</td>
                <td>{tournament.players[row.number - 1].rating ?? '—'}</td>
                {columns.map((column) => <td key={column}>{cell(row.number, column)}</td>)}
                <td><b>{row.points === null ? '—' : points(row.points)}</b></td>
                {robin && <td>{row.rank ?? '—'}</td>}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {pager}
    </>
  );
}
