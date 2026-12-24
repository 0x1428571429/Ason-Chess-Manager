import type { Tournament } from '../lib/api';
import type { ViewProps } from './Players';
import type { Translate } from '../lib/i18n';

export function TwoGamesSetting({ t, index, tournament, run }: Pick<ViewProps, 't' | 'index' | 'tournament' | 'run'>) {
  return (
    <>
      <label className="check"><input type="checkbox" checked={!!tournament.twoGames} disabled={tournament.rounds.length > 0} onChange={(e) => void run('set_two_games', { index, on: e.target.checked })} />{t('dsTwoGames')}</label>
      {tournament.twoGames && <p className="hint">{t('dsRoundsHint')}</p>}
    </>
  );
}

/** Which match and game the round shown is. */
export function LegHint({ t, tournament, round }: { t: Translate; tournament: Tournament; round: number }) {
  return tournament.twoGames ? <p className="hint">{t('dsLeg', Math.floor(round / 2) + 1, (round % 2) + 1)}</p> : null;
}

/** The match points behind the order of a double Swiss. */
export function MatchPoints({ t, tournament }: { t: Translate; tournament: Tournament }) {
  if (!tournament.twoGames || !tournament.matchPoints) return null;
  const listed = tournament.players.map((p, i) => ({ name: p.name, points: tournament.matchPoints![i] ?? 0 }));
  return <p className="hint">{t('dsMatchRank', listed.sort((a, b) => b.points - a.points).map((p) => `${p.name} ${p.points}`).join(t('listComma')))}</p>;
}
