// The matches of each round, board under board.
import { SwapHint } from '../RoundRobin';
import { useState, type ComponentProps } from 'react';
import { RESULTS, shownResult, type GameResult } from '../../lib/api';
import { halves, useTeamView, type Absent, type Match } from '../../lib/team';
import { Btn } from '../../components/ui';
import { Confirm, type Question } from '../../components/Confirm';
import type { Rounds } from '../Rounds';
import { Lineups } from './Lineups';
import { orderError, said, type Refusal } from './order';
import './team.css';

export function TeamMatches(props: ComponentProps<typeof Rounds>) {
  const { t, index, tournament, run, fail, onPair, onEnter, onPrint } = props;
  const event = tournament.teams!;
  const view = useTeamView(index, tournament, fail);
  const paired = tournament.rounds.length;
  const open = !tournament.cancelled && (tournament.system === 'roundRobin' || paired < tournament.roundsPlanned);
  const [chosen, setRound] = useState<number | null>(null);
  const round = Math.min(chosen ?? (paired ? paired - 1 : 0), open ? paired : paired - 1);
  const [question, setQuestion] = useState<Question | null>(null);
  const [refusal, setRefusal] = useState<Refusal | null>(null);
  const change = (c: unknown) => { setRefusal(null); void run('team_change', { index, change: c }); };
  if (!view) return <section />;
  const team = (n: number) => event.teams[n - 1].name;
  const name = (n: number) => tournament.players[n - 1]?.name ?? '';

  const toolbar = (
    <div className="toolbar">
      {tournament.rounds.map((_, i) => <Btn key={i} selected={i === round} onClick={() => setRound(i)}>{t('round', i + 1)}</Btn>)}
      {open && <Btn selected={round === paired} onClick={() => setRound(paired)}>{t('tmLineups')} · {t('round', paired + 1)}</Btn>}
      <span className="spacer" />
      {round === paired
        ? <Btn variant="primary" onClick={() => { setRound(null); onPair(); }}>{t('pairNext', paired + 1)}</Btn>
        : <>
          <Btn variant="primary" onClick={() => onEnter(round)}>{t('enterResults')}</Btn>
          <Btn onClick={() => onPrint('pairings', round + 1)}>{t('print')}</Btn>
          {round === paired - 1 && <Btn onClick={() => setQuestion({
            text: 'deleteRoundAsk', n: round + 1, action: 'deleteRound',
            run: () => { setRound(null); void run('delete_last_round', { index }); },
          })}>{t('deleteRound')}</Btn>}
        </>}
    </div>
  );
  if (round === paired || round < 0) {
    return <section>{toolbar}{open && <Lineups {...props} view={view} />}{question && <Confirm t={t} question={question} onClose={() => setQuestion(null)} />}</section>;
  }

  /** Puts `player` on a board of a paired match. */
  const substitute = (match: Match, side: 0 | 1, board: number, player: number) => {
    const number = side === 0 ? match.white : match.black!;
    if (match.seats[board].result) return setRefusal(['tmBoardHasResult', board + 1]);
    const lineup = match.seats.flatMap((s) => s.players[side] ?? []);
    lineup[Math.min(board, lineup.length)] = player;
    const wrong = event.rules.lineupLocked ? orderError(event.teams[number - 1].members, lineup, name) : null;
    if (wrong) return setRefusal(wrong);
    change({ lineup: { round: round + 1, team: number, boards: lineup } });
  };
  const seat = (match: Match, side: 0 | 1, board: number) => {
    const number = side === 0 ? match.white : match.black!;
    const current = match.seats[board].players[side];
    const taken = match.seats.map((s) => s.players[side]);
    return (
      <select aria-label={`${team(number)} ${t('tmBoardN', board + 1)}`} value={current ?? ''} onChange={(e) => substitute(match, side, board, Number(e.target.value))}>
        {current === null && <option value="">{t('tmSeatEmpty')}</option>}
        {event.teams[number - 1].members.filter((n) => n === current || !taken.includes(n)).map((n) => <option key={n} value={n}>{name(n)}</option>)}
      </select>
    );
  };
  const result = (match: Match, board: number) => {
    const { players, board: at, result: value } = match.seats[board];
    if (at === null) return players[0] === null && players[1] === null ? '–' : t('tmForfeitWin');
    // Which side has white changes from board to board.
    return (
      <select aria-label={`${t('result')} ${t('tmBoardN', board + 1)}`} value={value ?? ''}
        onChange={(e) => void run('set_result', { index, round, board: at, result: (e.target.value || null) as GameResult | null })}>
        <option value="">–</option>
        {RESULTS.map((r) => <option key={r} value={r}>{shownResult(r, t('adjournedMark'))}</option>)}
      </select>
    );
  };

  return (
    <section>
      {toolbar}
      <SwapHint t={t} tournament={tournament} />
      {refusal && <p className="error" role="alert">{said(t, refusal)}</p>}
      {view.rounds[round]?.map((match) => {
        if (match.black === null) return <p key={match.table} className="hint">{t('tmByeTeam', team(match.white))}</p>;
        const away = match.black;
        const signed = (side: 0 | 1, value: string) => {
          const score: [number, number] = [...(match.declared ?? match.gp)];
          score[side] = Math.round(Number(value) * 2);
          change({ declare: { round: round + 1, table: match.table, score: value === '' ? null : score } });
        };
        return (
          <article key={match.table} className="team-match" tabIndex={0} aria-label={`${t('tmTable', match.table)} ${team(match.white)} ${team(away)}`}
            onKeyDown={(e) => { if (e.key.toLowerCase() === 'f' && e.target === e.currentTarget) e.currentTarget.querySelector<HTMLSelectElement>('.team-forfeit')?.focus(); }}>
            <header>
              <strong>{t('tmTable', match.table)} {team(match.white)} {match.complete ? `${halves(match.gp[0])} : ${halves(match.gp[1])}` : '–'} {team(away)}</strong>
              <select className="team-forfeit" aria-label={t('tmForfeit')} value={match.forfeit ?? ''}
                onChange={(e) => change({ forfeit: { round: round + 1, table: match.table, absent: (e.target.value || null) as Absent | null } })}>
                <option value="">{t('tmForfeitNone')}</option>
                <option value="white">{t('tmForfeitSide', team(match.white))}</option>
                <option value="black">{t('tmForfeitSide', team(away))}</option>
                <option value="both">{t('tmForfeitBoth')}</option>
              </select>
              <label className="team-signed">{t('tmSigned')}
                {([0, 1] as const).map((side) => (
                  <input key={`${side}-${match.declared?.[side]}`} type="number" min={0} step={0.5} aria-label={`${t('tmSigned')} ${team(side ? away : match.white)}`}
                    defaultValue={match.declared ? match.declared[side] / 2 : ''} onBlur={(e) => signed(side, e.target.value)} />
                ))}
              </label>
            </header>
            {match.mismatch && match.declared && <p className="error" role="alert">{t('tmMismatch', `${halves(match.gp[0])} : ${halves(match.gp[1])}`, `${halves(match.declared[0])} : ${halves(match.declared[1])}`)}</p>}
            <table>
              <tbody>
                {match.seats.map((_, board) => (
                  <tr key={board}>
                    <td>{match.table}.{board + 1}</td>
                    <td>{board % 2 === 0 ? '□' : '■'} {seat(match, 0, board)}</td>
                    <td>{result(match, board)}</td>
                    <td>{board % 2 === 0 ? '■' : '□'} {seat(match, 1, board)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </article>
        );
      })}
      {question && <Confirm t={t} question={question} onClose={() => setQuestion(null)} />}
    </section>
  );
}
