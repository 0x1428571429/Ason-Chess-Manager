// S34 T-Q-14: the published results that were changed, as readers of the data see them.
import type { GameResult, Tournament } from '../../lib/api';
import type { Translate } from '../../lib/i18n';

const SHOWN: Partial<Record<string, string>> = { whiteWins: '1-0', draw: '½-½', blackWins: '0-1', whiteForfeitWin: '+-', blackForfeitWin: '-+', doubleForfeit: '--', zeroZero: '0-0', whiteWinUnrated: '1-0', drawUnrated: '½-½', blackWinUnrated: '0-1' };

export function Corrections({ t, tournament }: { t: Translate; tournament: Tournament }) {
  const list = (tournament.office?.quality?.corrections ?? []).filter((c) => c.board);
  if (!list.length) return null;
  const word = (result?: string) => SHOWN[result as GameResult] ?? result ?? '';
  return (
    <section className="corrections">
      <h3>{t('qcCorrections')}</h3>
      <ul>
        {list.map((c, i) => (
          <li key={i}>{t('qcCorrectionLine', c.round, c.board, `${word(c.old)} → ${word(c.new)}`)}{c.reason && ` · ${c.reason}`}{c.at ? ` · ${new Date(c.at).toLocaleString()}` : ''}</li>
        ))}
      </ul>
    </section>
  );
}
