// The lineups of the round to be paired.
import { useState, type KeyboardEvent } from 'react';
import type { TeamView } from '../../lib/team';
import type { ViewProps } from '../Players';
import { Btn } from '../../components/ui';
import { orderError, said, type Refusal } from './order';

/** Arrow keys walk the boxes: left and right along a team, up and down between teams. */
function walk(e: KeyboardEvent<HTMLInputElement>) {
  const step = { ArrowLeft: [0, -1], ArrowRight: [0, 1], ArrowUp: [-1, 0], ArrowDown: [1, 0] }[e.key];
  if (!step) return;
  e.preventDefault();
  const rows = [...e.currentTarget.closest('.lineups')!.querySelectorAll('[data-team]')];
  const row = e.currentTarget.closest('[data-team]')!;
  const boxes = (at: Element) => [...at.querySelectorAll('input')];
  const next = boxes(rows[rows.indexOf(row) + step[0]] ?? row);
  next[Math.min(Math.max(boxes(row).indexOf(e.currentTarget) + step[1], 0), next.length - 1)]?.focus();
}

export function Lineups({ t, index, tournament, run, view }: ViewProps & { view: TeamView }) {
  const event = tournament.teams!;
  const round = tournament.rounds.length + 1;
  const boards = event.rules.boards;
  const name = (n: number) => tournament.players[n - 1]?.name ?? '';
  const submitted = view.next.filter((l) => l.source === 'submitted').length;
  const [refusal, setRefusal] = useState<Refusal | null>(null);
  const change = (c: unknown) => { setRefusal(null); void run('team_change', { index, change: c }); };

  const toggle = (team: number, chosen: number[], member: number, on: boolean) => {
    const members = event.teams[team - 1].members;
    // In team order: ticking and unticking cannot put anyone out of place.
    const next = members.filter((n) => (n === member ? on : chosen.includes(n)));
    if (next.length > boards) return setRefusal(['tmLineupFull', boards]);
    change({ lineup: { round, team, boards: next } });
  };

  /** Names the player of one board; someone already seated changes places. */
  const seat = (team: number, chosen: number[], board: number, player: number) => {
    const next = [...chosen];
    const from = next.indexOf(player);
    const at = Math.min(board, next.length);
    if (from >= 0 && from !== at) next[from] = next[at];
    next[at] = player;
    const wrong = event.rules.lineupLocked ? orderError(event.teams[team - 1].members, next, name) : null;
    if (wrong) return setRefusal(wrong);
    change({ lineup: { round, team, boards: next } });
  };

  return (
    <div className="lineups">
      <div className="toolbar">
        <strong>{t('tmLineupHead', round, submitted, view.next.length)}</strong>
        <span className="spacer" />
        <Btn onClick={() => change({ default_lineups: { round } })}>{t('tmAllDefault')}</Btn>
      </div>
      {refusal && <p className="error" role="alert">{said(t, refusal)}</p>}
      {view.next.map((line) => {
        const team = event.teams[line.team - 1];
        return (
          <fieldset key={line.team} data-team={line.team}>
            <legend>{team.name} · {t(line.source === 'submitted' ? 'tmSubmitted' : line.source === 'previous' ? 'tmPrevious' : 'tmByOrder')}</legend>
            <div className="actions">
              {team.members.map((n, i) => (
                <label key={n} className="check">
                  <input type="checkbox" checked={line.boards.includes(n)} disabled={!view.teams[line.team - 1].members[i].free}
                    onKeyDown={walk} onChange={(e) => toggle(line.team, line.boards, n, e.target.checked)} />
                  {line.boards.includes(n) ? `${line.boards.indexOf(n) + 1}. ` : ''}{name(n)}
                </label>
              ))}
              {line.source === 'submitted' && <Btn onClick={() => change({ clear_lineup: { round, team: line.team } })}>{t('tmClear')}</Btn>}
            </div>
            <div className="actions">
              {Array.from({ length: Math.min(boards, line.boards.length + 1) }, (_, board) => (
                <label key={board} className="check">{t('tmBoardN', board + 1)}
                  <select aria-label={`${team.name} ${t('tmBoardN', board + 1)}`} value={line.boards[board] ?? ''} onChange={(e) => seat(line.team, line.boards, board, Number(e.target.value))}>
                    {line.boards[board] === undefined && <option value="">{t('tmSeatEmpty')}</option>}
                    {team.members.filter((_, i) => view.teams[line.team - 1].members[i].free).map((n) => <option key={n} value={n}>{name(n)}</option>)}
                  </select>
                </label>
              ))}
            </div>
            {line.boards.length < boards && (
              <p className="error">{t('tmShortLineup', team.name, line.boards.length, Array.from({ length: boards - line.boards.length }, (_, i) => line.boards.length + i + 1).join(t('listComma')))}</p>
            )}
          </fieldset>
        );
      })}
    </div>
  );
}
