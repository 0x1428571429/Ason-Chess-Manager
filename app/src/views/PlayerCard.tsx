import { useEffect, useState } from 'react';
import { invoke, points, type Card, type Tournament } from '../lib/api';
import { crossText } from '../lib/cells';
import type { Translate } from '../lib/i18n';
import { postReport, rated, signed, type Changed } from '../lib/office';
import { Btn } from '../components/ui';

const BYES = { pairing: 'bye', full: 'byeFull', half: 'byeHalf', zero: 'byeZero' } as const;

/** A game that does not count says so, rather than showing nothing gained. */
function gameChange(t: Translate, changed: Changed, round: number) {
  const game = changed.rounds.find((g) => g.round === round);
  if (!game) return '';
  if (!game.counted) return game.score === null && game.opponent !== null ? '' : t('rpNotCounted');
  return signed(game.change);
}

/** One player's rounds. The rating change has its column once ratings are
 *  worked out (S18). PageUp and PageDown go through the ranking. */
export function PlayerCard({ t, index, tournament, number, onNumber, onPrint, onClose }: {
  t: Translate; index: number; tournament: Tournament; number: number;
  onNumber: (number: number) => void; onPrint: () => void; onClose: () => void;
}) {
  const [card, setCard] = useState<Card>();
  const rounds = tournament.rounds.length;
  useEffect(() => {
    let current = true;
    void invoke<Card>('player_card', { index, number, rounds }).then((made) => { if (current) setCard(made); });
    return () => { current = false; };
  }, [index, number, rounds, tournament]);
  // The estimate of what the event does to the rating (S18), where it is rated.
  const counts = rated(tournament);
  const [changed, setChanged] = useState<Changed>();
  useEffect(() => {
    let current = true;
    if (counts) void postReport(index).then((made) => { if (current) setChanged(made.changes.find((c) => c.number === number)); });
    return () => { current = false; };
  }, [index, number, counts, tournament]);
  const estimate = counts && changed?.number === number ? changed : undefined;
  // Someone struck out of a round robin has no place, and comes last.
  const ranked = tournament.standings.map((s) => s.number);
  const order = [...ranked, ...tournament.players.map((_, i) => i + 1).filter((n) => !ranked.includes(n))];
  const at = order.indexOf(number);
  const before = order[at - 1];
  const after = order[at + 1];
  useEffect(() => {
    const listen = (event: KeyboardEvent) => {
      if (event.key === 'Escape') onClose();
      else if (event.key === 'PageDown') { if (after) onNumber(after); }
      else if (event.key === 'PageUp') { if (before) onNumber(before); }
      else return;
      event.preventDefault();
      event.stopPropagation();
    };
    window.addEventListener('keydown', listen, true);
    return () => window.removeEventListener('keydown', listen, true);
  }, [after, before, onNumber, onClose]);

  const player = tournament.players[number - 1];
  const about = [player.title, player.federation, player.rating].filter(Boolean).join(', ');
  const mine = card?.number === number ? card : undefined;
  return (
    <div className="ask wide">
      <div role="dialog" aria-modal="true" aria-label={t('listPlayerCards')} className="player-card">
        <h2>{t('listPlayerCards')} · {player.name}{about && ` (${about})`}</h2>
        <p className="hint">{[t('startNumber', number), mine?.rank && t('rankNow', mine.rank)].filter(Boolean).join(' · ')}</p>
        {mine?.rows.length ? (
          <table>
            <thead>
              <tr>
                <th>{t('roundColumn')}</th><th>{t('board')}</th><th>{t('colour')}</th><th>{t('opponent')}</th><th>{t('rating')}</th>
                <th>{t('result')}</th><th>{t('opponentPoints')}</th>
                {estimate && <th>{t('rpChange')}</th>}
              </tr>
            </thead>
            <tbody>
              {mine.rows.map((row) => {
                const other = row.opponent === null ? undefined : tournament.players[row.opponent - 1];
                return (
                  <tr key={row.round}>
                    <td>{row.round}</td>
                    <td>{row.board ?? ''}</td>
                    <td>{other && t(row.white ? 'sideWhite' : 'sideBlack')}</td>
                    <td>{other ? `${row.opponent} ${other.name}` : t(BYES[row.bye!])}</td>
                    <td>{other && (other.rating ?? '—')}</td>
                    <td>{other ? row.score : crossText({ opponent: null, color: '', score: '', bye: row.bye! }, 0, tournament)}</td>
                    <td>{row.opponentPoints === null ? '' : points(row.opponentPoints)}</td>
                    {estimate && <td>{gameChange(t, estimate, row.round)}</td>}
                  </tr>
                );
              })}
            </tbody>
          </table>
        ) : <p>{mine ? t('noScoresYet') : t('updating')}</p>}
        {mine && mine.rows.length > 0 && (
          <p className="summary">
            {[
              mine.opponentAverage && `${t('averageOpponent')} ${Math.round(mine.opponentAverage)}`,
              mine.performance && `${t('colPerformance')} ${Math.round(mine.performance)}`,
              `${t('colours')} ${mine.colours}`,
            ].filter(Boolean).join(' · ')}
          </p>
        )}
        {estimate && estimate.games > 0 && (
          <p className="summary estimate">
            {`${t('rpGames')} ${estimate.games} · ${t('rpScore')} ${points(estimate.score)} · ${t('rpPerf')} ${estimate.performance ?? '—'} · ${t('rpChange')} ${signed(estimate.change)}`}
          </p>
        )}
        <div className="row">
          <Btn disabled={!before} onClick={() => onNumber(before)}>{t('previousPlayer')}</Btn>
          <Btn disabled={!after} onClick={() => onNumber(after)}>{t('nextPlayer')}</Btn>
          <span className="spacer" />
          <Btn onClick={onPrint}>{t('print')}</Btn>
          <Btn autoFocus onClick={onClose}>{t('close')}</Btn>
        </div>
      </div>
    </div>
  );
}
