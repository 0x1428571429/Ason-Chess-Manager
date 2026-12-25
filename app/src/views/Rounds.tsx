import { Blocked, Bracket } from './Knockout';
import { LegHint } from './DoubleSwiss';
import { SwapHint } from './RoundRobin';
import { Arrange } from './Arrange';
import { StepBar } from './StepBar';
import { isFide } from '../lib/ties';
import { useState } from 'react';
import { RESULTS, shownResult, type ByeType, type GameResult } from '../lib/api';
import type { ViewProps } from './Players';
import { usePage } from '../components/Pager';
import { Checklist } from './Checklist';
import type { List } from '../lib/print';
import { Btn } from '../components/ui';
import { Confirm, type Question } from '../components/Confirm';
import { nextRoundSummary } from '../lib/byes';
import type { Key } from '../lib/i18n';
import { disagrees, gameOf, shownPgn } from '../lib/pgn';
import { BoardIcon } from '../components/icons';
import { PgnImport } from './PgnImport';
import { PgnViewer } from './PgnViewer';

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

export function Rounds({ t, index, tournament, run, exportFile, onEnter, byHand, onPrint, onPair, onForbid, onCheckIn, onAbsences }: ViewProps & { onCheckIn: () => void; onAbsences: () => void; onEnter: (round: number) => void; byHand?: boolean; onPrint: (list: List, round?: number) => void; onPair: () => void; onForbid: () => void }) {
  const [round, setRound] = useState(tournament.rounds.length - 1);
  const [hand, setHand] = useState<string | null>(byHand ? '' : null);
  const [checking, setChecking] = useState(false);
  const current = tournament.rounds[round];
  const [importing, setImporting] = useState(false);
  const [viewing, setViewing] = useState<number | null>(null);
  const [onlyOpen, setOnlyOpen] = useState(false);
  const [question, setQuestion] = useState<Question | null>(null);
  const boards = current?.boards ?? [];
  const { shown, pager } = usePage(boards.flatMap((b, i) => (onlyOpen && b.result ? [] : [i])));
  const name = (number: number) => `${number}. ${tournament.players[number - 1].name}`;
  const set = (board: number, result: GameResult | null) => { if (!tournament.seats) void run('set_result', { index, round, board, result }); };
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
  const sum = tournament.system === 'swiss' && tournament.rounds.length < tournament.roundsPlanned && tournament.players.length > 0
    ? nextRoundSummary(tournament) : null;
  const groups = sum && ([
    ['countPlaying', 'sumPlaying', sum.playing], ['countHalf', 'sumHalf', sum.half], ['countZero', 'sumZero', sum.zero],
    ['countFull', 'byeFull', sum.full], ['countWithdrawn', 'sumWithdrawn', sum.withdrawn],
  ] as const).filter(([count, , list]) => list.length || count === 'countPlaying');
  const listed = (key: 'sumPlaying' | 'sumHalf' | 'sumZero' | 'byeFull' | 'sumWithdrawn', n: number) => (key === 'byeFull' ? `${t(key)} ${n}` : t(key, n));
  const summary = groups && (
    <>
      <details className="presummary">
        <summary>{t('roundToPair', tournament.rounds.length + 1)} · {groups.map(([count, , list]) => `${t(count, list.length)}${count === 'countPlaying' ? '' : ' ▾'}`).join(' · ')}</summary>
        {groups.slice(1).map(([, key, list]) => (
          <p key={key}>{listed(key, list.length)}: {list.map(name).join(', ')}</p>
        ))}
      </details>
      <p className="hint precheck">{t('sumCheck', undefined, undefined, groups.map(([, key, list]) => listed(key, list.length)).join(t('listComma')))}</p>
    </>
  );
  if (checking && current) return <section><Checklist {...{ t, index, tournament }} onClose={() => setChecking(false)} /></section>;
  const next = tournament.system === 'swiss' && !tournament.cancelled && tournament.players.length > 0 && tournament.rounds.length < tournament.roundsPlanned
    ? tournament.rounds.length : -1;
  const presetButton = next >= 0 && <Btn selected={round === next} onClick={() => setRound(next)}>{t('presetRound', next + 1)}</Btn>;
  const roundButtons = <>
    {tournament.rounds.map((_, i) => (
      <Btn key={i} selected={i === round} onClick={() => setRound(i)}>{t('round', i + 1)}</Btn>
    ))}
    {presetButton}
  </>;
  const byeNote = (player: number) => {
    const bye = current?.byes.find((b) => b.player === player);
    if (!bye) return t(BYES.pairing);
    return `${t(BYES[bye.kind])}${bye.source === 'noShow' ? ` · ${t('suNoShow')}` : ''}${bye.source === 'arbiter' && tournament.players[player - 1].requested[String(round + 1)] === bye.kind ? ` · ${t('preEntered')}` : ''}`;
  };
  const stepBar = (r: number) => <StepBar {...{ t, tournament }} round={r + 1} go={{
    checkIn: onCheckIn, absences: onAbsences,
    pair: () => (tournament.rounds[r] ? setRound(r) : onPair()),
    review: () => setChecking(true), publish: () => onPrint('pairings', r + 1),
    results: () => { if (tournament.rounds[r]) onEnter(r); },
  }} />;
  const arrange = { t, index, tournament, run, round, setRound, byeNote, onPair, onForbid, fail: () => {} };
  if (round === next && next >= 0) {
    return (
      <section>
        {stepBar(round)}
        {summary}
        <div className="toolbar">{roundButtons}</div>
        <Arrange {...arrange} shown={[]} />
        {handPanel}
      </section>
    );
  }
  if (!current) return <section>{tournament.players.length > 0 && stepBar(0)}{summary}<p className="hint">{t('noRounds')}</p><div className="toolbar">{presetButton}</div>{handPanel}</section>;
  const last = round === tournament.rounds.length - 1;
  const recorded = boards.filter((b) => b.result).length;
  // What was entered for players stays for the next pairing of this round.
  const entered = (kind: ByeType) => current.byes.filter((b) => b.kind === kind && b.source !== 'pairing').length;
  const askDelete = () => setQuestion({
    text: 'deleteRoundAsk', n: round + 1, action: 'deleteRound',
    more: [
      ['deleteRoundLoses', boards.length, recorded],
      ...(entered('zero') + entered('half') + entered('full') ? [['deleteRoundKeeps', entered('zero'), entered('half'), entered('full')] as [Key, number, number, number]] : []),
    ],
    type: recorded ? String(round + 1) : undefined,
    run: () => void run('delete_last_round', { index }).then((all) => { if (all) setRound(all[index].rounds.length - 1); }),
  });
  return (
    <section>
      {stepBar(round)}
      {summary}
      <SwapHint t={t} tournament={tournament} />
      <LegHint {...{ t, tournament, round }} />
      <Blocked {...{ t, index, tournament, run }} />
      <Bracket t={t} tournament={tournament} />
      {!isFide(tournament.scoring) && <p className="hint">{t('notFideScoring')}</p>}
      {round === 0 && tournament.colourDrawn && <p className="hint">{t(tournament.blackFirst ? 'drawnBlack' : 'drawnWhite')}</p>}
      <div className="toolbar">
        {roundButtons}
        <span className="spacer" />
        {last && current.partial && <Btn variant="primary" onClick={onPair}>{t('pairRest', round + 1)}</Btn>}
        <Btn variant="primary" onClick={() => onEnter(round)}>{t('enterResults')}</Btn>
        <Btn selected={onlyOpen} onClick={() => setOnlyOpen(!onlyOpen)}>{t('viewMissing')}</Btn>
        <Btn onClick={() => onPrint('pairings', round + 1)}>{t('print')}</Btn>
        <Btn onClick={() => onPrint('alphaPairings', round + 1)}>{t('printByName')}</Btn>
        <Btn onClick={() => onPrint('gameCards', round + 1)}>{t('printSlips')}</Btn>
        <Btn onClick={() => setImporting(true)}>{t('pgnImport')}</Btn>
        <Btn onClick={() => exportFile(`pgn:${round + 1}`)}>{t('pgnExport')}</Btn>
        {tournament.system === 'swiss' && <Btn selected={checking} onClick={() => setChecking(!checking)}>{t('checklist')}</Btn>}
        {last && <Btn onClick={askDelete}>{t('deleteRound')}</Btn>}
      </div>
      <Arrange {...arrange} shown={shown} hideByes={onlyOpen}
        result={(i) => (
          <select aria-label={t('result')} disabled={!!tournament.seats || tournament.archived || (tournament.format ?? 0) > 1} value={boards[i].result ?? ''} onChange={(e) => set(i, (e.target.value || null) as GameResult | null)}>
            <option value="">–</option>
            {RESULTS.map((value) => <option key={value} value={value}>{shownResult(value, t('adjournedMark'))}</option>)}
          </select>
        )}
        extra={(i, flip) => {
          const board = current.boards[i];
          const game = gameOf(current, i);
          const other = game && disagrees(game, board.result);
          return <>
            {other && <span className="pgn-warn" role="img" aria-label={t('pgnMismatch', shownPgn(game.result), other)} title={t('pgnMismatch', shownPgn(game.result), other)}>!</span>}
            {game && <Btn label={t('pgnView')} onClick={() => setViewing(i)}><BoardIcon /></Btn>}
            {!board.result && <Btn label={t('swapColors')} onClick={() => (flip ? flip() : void run('swap_colors', { index, round, board: i }))}>⇄</Btn>}
          </>;
        }} />
      {pager}
      {question && <Confirm t={t} question={question} onClose={() => setQuestion(null)} />}
      {handPanel}
      {importing && <PgnImport {...{ t, index, tournament, run, round }} onClose={() => setImporting(false)} />}
      {viewing !== null && <PgnViewer {...{ t, index, round }} board={viewing} onClose={() => setViewing(null)} />}
    </section>
  );
}
