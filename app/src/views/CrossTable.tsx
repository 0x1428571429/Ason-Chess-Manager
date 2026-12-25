import { useState, type ReactNode } from 'react';
import { points, type Standing, type Tournament } from '../lib/api';
import { cells, crossText, robinText, type Cell } from '../lib/cells';
import { preference, setPreference, type Key, type Language, type Translate } from '../lib/i18n';
import { column, aboutKey } from '../lib/ties';
import { Btn } from '../components/ui';

const OUTCOMES: Record<string, Key> = { '1': 'scoreWin', '½': 'scoreDraw', '0': 'scoreLoss', '+': 'scoreForfeitWin', '−': 'scoreForfeitLoss', '*': 'adjournedGame' };
/** Longer tables draw only the lines in view, each `LINE` high. */
const LONG = 100;
const LINE = 41;

const BYES = { pairing: 'bye', full: 'byeFull', half: 'byeHalf', zero: 'byeZero' } as const;

interface Props {
  t: Translate; tournament: Tournament; language: Language; toggle: ReactNode;
  /** The ranking after `after` rounds, and what picks that number. */
  ranking: Standing[]; after: number; rounds: ReactNode;
  onPrint: () => void; onGame: (round: number, board: number) => void;
}

/** Swiss: one line per player, one column per round. Round robin: everyone
 *  against everyone, in starting order. */
export function CrossTable({ t, tournament, language, toggle, ranking, after, rounds, onPrint, onGame }: Props) {
  const robin = tournament.system === 'roundRobin';
  const chinese = language.startsWith('zh');
  const [byStart, setByStart] = useState(() => preference('crossNumbers') === 'start');
  const [words, setWords] = useState(() => preference('crossColours') === 'words');
  // Someone struck out of a round robin has no standing but keeps a line here.
  const rows = robin
    ? tournament.players.map((_, i) => ranking.find((s) => s.number === i + 1) ?? { number: i + 1, points: null, rank: null, values: [] })
    : ranking;
  const gone = (number: number) => tournament.players[number - 1].withdrawnFromRound !== undefined;
  const struck = (number: number) => robin && gone(number) && !tournament.players[number - 1].rrWithdrawalCounts;
  const long = rows.length > LONG;
  const [scroll, setScroll] = useState({ top: 0, height: 900 });
  const first = long ? Math.min(Math.max(0, Math.floor(scroll.top / LINE) - 10), rows.length - 1) : 0;
  const end = long ? Math.min(rows.length, Math.ceil((scroll.top + scroll.height) / LINE) + 10) : rows.length;
  const shown = rows.slice(first, end);
  const scored = tournament.rounds.slice(0, after).some((r) => r.boards.some((b) => b.result !== null));
  const table = cells({ ...tournament, rounds: tournament.rounds.slice(0, after) });
  const columns = robin ? tournament.players.map((_, i) => i + 1) : Array.from({ length: after }, (_, i) => i + 1);
  // By rank, opponents are named by their line in this table.
  const line = new Map(rows.map((row, i) => [row.number, i + 1]));
  const letters = chinese && words ? { w: t('letterWhite'), b: t('letterBlack') } : { w: 'w', b: 'b' };

  const about = (c: Cell, round: number) => {
    const parts = [t('round', round)];
    if (c.opponent === null) parts.push(t(BYES[c.bye!]));
    else {
      const other = tournament.players[c.opponent - 1];
      parts.push(t(c.color === 'w' ? 'sideWhite' : 'sideBlack'), t('versus', other.rating ? `${other.name} (${other.rating})` : other.name));
      if (c.score) parts.push(t(OUTCOMES[c.score]));
    }
    return parts.join(' · ');
  };
  const game = (number: number, c: Cell, round: number, text: string) => (c.opponent === null
    ? <span key={round} title={about(c, round)}>{text}</span>
    : (
      <button key={round} type="button" className="value game-cell" title={about(c, round)}
        onClick={() => onGame(round, tournament.rounds[round - 1].boards.findIndex((b) => b.white === number || b.black === number))}>{text}</button>
    ));
  const swissCell = (number: number, round: number) => {
    const c = table[number - 1][round - 1];
    if (!c) return null;
    const opponent = c.opponent === null ? 0 : byStart ? c.opponent : line.get(c.opponent)!;
    return game(number, c, round, crossText(c, opponent, tournament, letters));
  };
  const robinCell = (number: number, other: number) => {
    if (number === other) return '×';
    const out = struck(number) || struck(other);
    const met = table[number - 1].flatMap((c, i) => (c?.opponent === other
      ? [game(number, c, i + 1, robinText(c.score || (gone(number) || gone(other) ? t('outMark') : ''), out))] : []));
    if (tournament.cycles < 2) return met;
    // Each half is one of the two games.
    return <span className="halves">{Array.from({ length: tournament.cycles }, (_, i) => <span key={i}>{met[i]}</span>)}</span>;
  };
  return (
    <>
      <div className="toolbar">
        {toggle}
        {rounds}
        <span className="spacer" />
        {!robin && (
          <select aria-label={t('opponentNumbers')} value={byStart ? 'start' : 'rank'}
            onChange={(e) => { setPreference('crossNumbers', e.target.value); setByStart(e.target.value === 'start'); }}>
            <option value="rank">{t('numbersByRank')}</option>
            <option value="start">{t('numbersByStart')}</option>
          </select>
        )}
        {!robin && chinese && (
          <label className="check"><input type="checkbox" checked={words}
            onChange={(e) => { setPreference('crossColours', e.target.checked ? 'words' : ''); setWords(e.target.checked); }} />{t('coloursInWords')}</label>
        )}
        <Btn onClick={onPrint}>{t('print')}</Btn>
      </div>
      <div className={long ? 'wide long' : 'wide'} onScroll={long ? (e) => setScroll({ top: e.currentTarget.scrollTop, height: e.currentTarget.clientHeight }) : undefined}>
          <table className="cross">
            <thead>
              <tr>
                {!robin && <th>{t('rank')}</th>}<th>#</th><th className="held-column">{t('name')}</th><th>{t('rating')}</th>
                {columns.map((column) => <th key={column}>{column}</th>)}
                <th>{t('points')}</th>
                {tournament.tieBreakList.map((spec, i) => { const head = column(spec, t, language, t(aboutKey(spec.code))); return <th key={`t${i}`} title={head.title}>{head.text}</th>; })}
                {robin && <th>{t('rank')}</th>}
              </tr>
            </thead>
            {scored && <tbody>
              {first > 0 && <tr aria-hidden="true" style={{ height: first * LINE }} />}
              {shown.map((row) => (
                <tr key={row.number} data-player={row.number}>
                  {!robin && <td>{line.get(row.number)}</td>}
                  <td>{row.number}</td>
                  <td className="held-column">{tournament.players[row.number - 1].name}{gone(row.number) && <span className="mark">{t('outMark')}</span>}</td>
                  <td>{tournament.players[row.number - 1].rating ?? '—'}</td>
                  {columns.map((column) => (
                    <td key={column} className={robin && column === row.number ? 'self' : undefined}>{robin ? robinCell(row.number, column) : swissCell(row.number, column)}</td>
                  ))}
                  <td><b>{row.points === null ? '—' : points(row.points)}</b></td>
                  {tournament.tieBreakList.map((_, i) => <td key={`t${i}`}>{row.values[i] === undefined ? '—' : points(row.values[i])}</td>)}
                  {robin && <td>{row.rank ?? '—'}</td>}
                </tr>
              ))}
              {end < rows.length && <tr aria-hidden="true" style={{ height: (rows.length - end) * LINE }} />}
            </tbody>}
          </table>
        {!scored && <p className="hint">{t('noScoresYet')}</p>}
      </div>
    </>
  );
}
