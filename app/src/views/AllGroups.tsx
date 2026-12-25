/** Every group of one event on one screen (S33): the current round's tables and
 *  the leading places, a block a group. ↑↓ move between tables, Ctrl+↑↓ from
 *  group to group. Each group is still its own event, reported on its own. */
import type { KeyboardEvent } from 'react';
import { points, shownResult, type GameResult, type Tournament } from '../lib/api';
import type { Translate } from '../lib/i18n';
import { shownName } from '../lib/names';
import { Btn } from '../components/ui';

/** The groups of the event `at` belongs to: made by splitting, or filed together. */
export const groupsOf = (all: Tournament[], at: number) =>
  all.map((t, index) => ({ t, index })).filter(({ t }) => !!t.group && t.group === all[at]?.group && !t.trashed);

const KEYS: Record<string, GameResult> = { 1: 'whiteWins', 0: 'blackWins', 5: 'draw', '=': 'draw' };

export function AllGroups({ t, all, at, language, run, onOpen }: {
  t: Translate; all: Tournament[]; at: number; language: string;
  run: (command: string, args?: Record<string, unknown>) => Promise<unknown>;
  onOpen: (index: number) => void;
}) {
  const move = (e: KeyboardEvent<HTMLButtonElement>, group: number, board: number) => {
    const root = e.currentTarget.closest('.all-groups')!;
    const cell = (g: number, b: number) => root.querySelector<HTMLButtonElement>(`[data-cell="${g}:${b}"]`);
    const by = e.key === 'ArrowDown' ? 1 : -1;
    if (e.ctrlKey || e.metaKey) {
      // The next group that has a table to go to.
      for (let g = group + by; root.querySelector(`[data-group="${g}"]`); g += by) {
        if (cell(g, 0)) return cell(g, 0)!.focus();
      }
    } else cell(group, board + by)?.focus();
  };
  return (
    <div className="all-groups">
      {groupsOf(all, at).map(({ t: event, index }, group) => {
        const round = event.rounds.length - 1;
        const name = (n: number) => `${n}. ${shownName(event.players[n - 1]!, language)}`;
        const set = (board: number, result: GameResult | null) => void run('set_result', { index, round, board, result });
        return (
          <section key={event.id || index} data-group={group} aria-label={event.name}>
            <h3>{event.name} <Btn onClick={() => onOpen(index)}>{t('openGroup')}</Btn></h3>
            {round < 0 ? <p>{t('noPairingsYet', 1)}</p> : (
              <table>
                <thead><tr><th>{t('board')}</th><th>{t('white')}</th><th>{t('result')}</th><th>{t('black')}</th></tr></thead>
                <tbody>
                  {event.rounds[round]!.boards.map((b, i) => (
                    <tr key={i}>
                      <td>{i + 1}</td><td>{name(b.white)}</td>
                      <td>
                        <button type="button" className="cell" data-cell={`${group}:${i}`} aria-label={`${event.name} ${t('board')} ${i + 1}`}
                          onKeyDown={(e) => {
                            if (e.key === 'ArrowDown' || e.key === 'ArrowUp') move(e, group, i);
                            else if (e.key in KEYS) { set(i, KEYS[e.key]!); move({ ...e, key: 'ArrowDown', ctrlKey: false, metaKey: false, currentTarget: e.currentTarget }, group, i); }
                            else if (e.key === 'Delete' || e.key === 'Backspace') set(i, null);
                            else return;
                            e.preventDefault();
                          }}>
                          {b.result ? shownResult(b.result, t('adjourned')) : '—'}
                        </button>
                      </td>
                      <td>{name(b.black)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
            <ol className="leaders">
              {event.standings.slice(0, 8).map((row) => <li key={row.number} value={row.rank}>{name(row.number)} — {points(row.points)}</li>)}
            </ol>
          </section>
        );
      })}
    </div>
  );
}
