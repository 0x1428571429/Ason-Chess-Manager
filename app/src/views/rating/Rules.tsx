import type { Translate } from '../../lib/i18n';
import type { Tournament } from '../../lib/api';
import type { Kind } from '../../lib/ratings';

/** Which rating the event goes by, and the list its ratings came from. */
export function RatingRules({ t, index, tournament, run }: {
  t: Translate; index: number; tournament: Tournament; run: (command: string, args?: Record<string, unknown>) => Promise<unknown>;
}) {
  const rules = tournament.ratingRules;
  const kind = rules?.kind ?? 'standard';
  const fallback = rules?.standardFallback ?? false;
  const change = (rating: Kind, standardFallback: boolean) => void run('rating_edit', { index, edit: { kind: 'rating', rating, standardFallback } });
  return (
    <fieldset>
      <label>{t('ratingKind')} <select value={kind} onChange={(e) => change(e.target.value as Kind, fallback)}>
        {(['standard', 'rapid', 'blitz'] as const).map((k) => <option key={k} value={k}>{t(k)}</option>)}
      </select></label>
      {kind !== 'standard' && (
        <label className="check"><input type="checkbox" checked={fallback} onChange={(e) => change(kind, e.target.checked)} />{t(kind === 'rapid' ? 'ratingFallback' : 'ratingFallbackBlitz')}</label>
      )}
      {kind !== 'standard' && fallback && <p className="note">{t('ratingRuleNote')}</p>}
      {rules?.version && <p>{t('infoRatings').replace('{v}', rules.version)}</p>}
    </fieldset>
  );
}
