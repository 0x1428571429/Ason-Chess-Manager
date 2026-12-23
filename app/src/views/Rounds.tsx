import { useCallback, useRef, useState, type KeyboardEvent } from 'react';
import { SHOWN, type ByeType, type GameResult } from '../lib/api';
import type { ViewProps } from './Players';
import { usePage } from '../components/Pager';
import { Checklist } from './Checklist';
import { Sheets, type Sheet } from './Sheets';
import { Btn } from '../components/ui';
import { KEYS, readSlip, waiting } from '../lib/entry';

const BYES: Record<ByeType, 'bye' | 'byeFull' | 'byeHalf' | 'byeZero'> = { pairing: 'bye', full: 'byeFull', half: 'byeHalf', zero: 'byeZero' };

/** One game per line as "white black"; a single number is a bye. */
function readHandPairing(text: string) {
  const boards: [number, number][] = [];
  const byes: [number, ByeType][] = [];
  for (const line of text.split('\n')) {
    const [white, black] = line.split(/[^0-9]+/).filter(Boolean).map(Number);
    if (black !== undefined) boards.push([white, black]);
    else if (white !== undefined) byes.push([white, 'pairing']);
  }
  return { boards, byes };
}

export function Rounds({ t, index, tournament, run }: ViewProps) {
  const [round, setRound] = useState(tournament.rounds.length - 1);
  const [hand, setHand] = useState<string | null>(null);
  const [first, setFirst] = useState('');
  const [second, setSecond] = useState('');
  const [checking, setChecking] = useState(false);
  const [sheet, setSheet] = useState<Sheet | null>(null);
  const done = useCallback(() => setSheet(null), []);
  const rows = useRef<(HTMLTableRowElement | null)[]>([]);
  const current = tournament.rounds[round];
  const [onlyOpen, setOnlyOpen] = useState(false);
  const [slip, setSlip] = useState('');
  // The game just entered, or false for a slip that could not be read.
  const [entered, setEntered] = useState<string | false>('');
  const open = waiting(current?.boards ?? []);
  const { shown, pager, print } = usePage(onlyOpen ? open : (current?.boards ?? []).map((_, i) => i));
  const name = (number: number) => `${number}. ${tournament.players[number - 1].name}`;
  const set = (board: number, result: GameResult | null) => void run('set_result', { index, round, board, result });
  // What was typed is read back, so that a wrong board is seen at once.
  const enter = () => {
    const read = readSlip(slip, current.boards);
    if (!read) { setEntered(false); return; }
    const { white, black, result } = current.boards[read.board];
    // A slip that changes a result already entered says what it was.
    const was = result && result !== read.result ? `${SHOWN[result]} → ` : '';
    set(read.board, read.result);
    setEntered(`${read.board + 1}.  ${name(white)}  ${was}${SHOWN[read.result]}  ${name(black)}`);
    setSlip('');
  };
  const onKey = (event: KeyboardEvent, row: number) => {
    const enters = event.key in KEYS;
    if (enters) set(shown[row], KEYS[event.key]);
    const step = event.key === 'ArrowUp' ? -1 : event.key === 'ArrowDown' || event.key === '0' || (enters && event.key !== 'Backspace') ? 1 : 0;
    if (step) rows.current[row + step]?.focus();
    if (step || enters) event.preventDefault();
  };
  const handPanel = tournament.system === 'swiss' && (hand === null
    ? <Btn onClick={() => setHand('')}>{t('handPairing')}</Btn>
    : (
      <div className="paste">
        <textarea rows={6} value={hand} placeholder={t('handHint')} onChange={(e) => setHand(e.target.value)} />
        <div className="column">
          <Btn onClick={() => void run('pair_by_hand', { index, ...readHandPairing(hand) }).then((ok) => { if (ok) setHand(null); })}>{t('create')}</Btn>
          <Btn onClick={() => setHand(null)}>{t('cancel')}</Btn>
        </div>
      </div>
    ));
  if (checking && current) return <section><Checklist {...{ t, index, tournament }} onClose={() => setChecking(false)} /></section>;
  if (!current) return <section><p className="hint">{t('noRounds')}</p>{handPanel}</section>;
  const last = round === tournament.rounds.length - 1;
  return (
    <section className={sheet ? 'printing-sheet' : undefined}>
      <h2 className="print-only">{tournament.name} · {t('round', round + 1)}</h2>
      <div className="toolbar">
        {tournament.rounds.map((_, i) => (
          <Btn key={i} selected={i === round} onClick={() => setRound(i)}>{t('round', i + 1)}</Btn>
        ))}
        <span className="spacer" />
        <Btn onClick={() => { setOnlyOpen(false); print(); }}>{t('print')}</Btn>
        <Btn onClick={() => setSheet('names')}>{t('printByName')}</Btn>
        <Btn onClick={() => setSheet('slips')}>{t('printSlips')}</Btn>
        {tournament.system === 'swiss' && <Btn selected={checking} onClick={() => setChecking(!checking)}>{t('checklist')}</Btn>}
        {last && <Btn onClick={() => void run('delete_last_round', { index })}>{t('deleteRound')}</Btn>}
      </div>
      <form className="toolbar slip" onSubmit={(e) => { e.preventDefault(); enter(); }}>
        <input type="text" aria-label={t('slipEntry')} placeholder={t('slipHint')} value={slip} onChange={(e) => { setSlip(e.target.value); setEntered(''); }} />
        <output>{entered === false ? t('noBoard') : entered}</output>
        <span className="spacer" />
        <Btn selected={onlyOpen} onClick={() => setOnlyOpen(!onlyOpen)}>{t('unfinishedOnly', open.length)}</Btn>
      </form>
      <table>
        <thead><tr><th>{t('board')}</th><th>{t('white')}</th><th>{t('result')}</th><th>{t('black')}</th><th /></tr></thead>
        <tbody>
          {shown.map((i, row) => {
            const board = current.boards[i];
            return (
              <tr key={i} tabIndex={0} ref={(el) => { rows.current[row] = el; }} onKeyDown={(e) => onKey(e, row)}>
                <td>{i + 1}{board.manual && <span title={t('manual')}> ✎</span>}</td>
                <td>{name(board.white)}</td>
                <td>
                  <select aria-label={t('result')} value={board.result ?? ''} onChange={(e) => set(i, (e.target.value || null) as GameResult | null)}>
                    <option value="">–</option>
                    {Object.entries(SHOWN).map(([value, label]) => <option key={value} value={value}>{label}</option>)}
                  </select>
                </td>
                <td>{name(board.black)}</td>
                <td>{!board.result && <Btn label={t('swapColors')} onClick={() => void run('swap_colors', { index, round, board: i })}>⇄</Btn>}</td>
              </tr>
            );
          })}
          {!onlyOpen && current.byes.map((bye) => (
            <tr key={`bye-${bye.player}`}><td>—</td><td>{name(bye.player)}</td><td>{t(BYES[bye.kind])}</td><td /><td /></tr>
          ))}
        </tbody>
      </table>
      {pager}
      <p className="hint">{t('keys')}</p>
      {last && (
        <div className="toolbar">
          <span>{t('swapPlayers')}</span>
          <input className="number" inputMode="numeric" value={first} onChange={(e) => setFirst(e.target.value)} />
          <span>⇄</span>
          <input className="number" inputMode="numeric" value={second} onChange={(e) => setSecond(e.target.value)} />
          <Btn onClick={() => void run('swap_players', { index, a: Number(first), b: Number(second) })}>{t('swap')}</Btn>
        </div>
      )}
      {handPanel}
      {sheet && <Sheets t={t} sheet={sheet} round={current} number={round + 1} title={tournament.name} name={(n) => tournament.players[n - 1].name} onDone={done} />}
    </section>
  );
}
