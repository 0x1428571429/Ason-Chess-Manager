/** Who sits out which round, as `op_core` reads it. */
import type { ByeType, Player, Tournament } from './api';

export const outIn = (player: Player, round: number) => player.withdrawnFromRound !== undefined && round >= player.withdrawnFromRound;

/** A player's entry in a round (from 1), if they are not to play in it. */
export function entryOf(tournament: Tournament, number: number, round: number): ByeType | undefined {
  const paired = tournament.rounds[round - 1];
  if (paired) return paired.byes.find((b) => b.player === number)?.kind;
  const player = tournament.players[number - 1];
  return player.requested[String(round)] ?? (outIn(player, round) ? 'zero' : undefined);
}

export type State = 'playing' | 'withdrawn' | 'late';

export function stateOf(tournament: Tournament, player: Player): State {
  if (outIn(player, tournament.rounds.length + 1) || (player.withdrawnFromRound !== undefined && player.withdrawnFromRound <= tournament.roundsPlanned)) return 'withdrawn';
  return (player.enteredAtRound ?? 0) > 1 ? 'late' : 'playing';
}

/** The starting numbers in each group for the round about to be paired. */
export function nextRoundSummary(tournament: Tournament) {
  const round = tournament.rounds.length + 1;
  const sum = { playing: [] as number[], half: [] as number[], zero: [] as number[], full: [] as number[], pairing: [] as number[], withdrawn: [] as number[] };
  tournament.players.forEach((player, i) => {
    const kind = entryOf(tournament, i + 1, round);
    if (outIn(player, round) && !player.requested[String(round)]) sum.withdrawn.push(i + 1);
    else sum[kind ?? 'playing'].push(i + 1);
  });
  return sum;
}

/** Up to `limit` players whose starting number is the text, or whose name holds it. */
export function findPlayers(players: Player[], text: string, limit = 20): number[] {
  const wanted = text.trim().toLowerCase();
  if (!wanted) return [];
  if (/^\d+$/.test(wanted)) return players[Number(wanted) - 1] ? [Number(wanted)] : [];
  return players.flatMap((p, i) => (p.name.toLowerCase().includes(wanted) ? [i + 1] : [])).slice(0, limit);
}

/** Round robin: games a player has finished, of those the schedule gives them. */
export function gamesPlayed(tournament: Tournament, number: number) {
  const field = tournament.players.length;
  const forfeit = ['whiteForfeitWin', 'blackForfeitWin', 'doubleForfeit'];
  const played = tournament.rounds.flatMap((r) => r.boards)
    .filter((b) => (b.white === number || b.black === number) && b.result && !forfeit.includes(b.result)).length;
  return { played, scheduled: (field - 1) * Math.max(tournament.cycles, 1) };
}
