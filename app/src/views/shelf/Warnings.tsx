import type { Tournament } from '../../lib/api';
import type { Translate } from '../../lib/i18n';
import { boardNumber } from '../../lib/seats';
import { itemText, moment, resultText, type Item, type Warning } from '../../lib/shelf';
import { Btn } from '../../components/ui';

/** What stands in the way of withdrawing one step, and the ways past it.
 *  Cancel has the focus. */
export function Warnings({ t, tournament, warnings, onAnyway, onBeforePairing, onCancel }: {
  t: Translate; tournament: Tournament; warnings: Warning[];
  onAnyway: () => void; onBeforePairing?: (round: number) => void; onCancel: () => void;
}) {
  const place = (item: Item) => {
    if (item.kind !== 'result') return itemText(t, tournament, item);
    const paired = tournament.rounds[item.round];
    return t('boardAt', item.round + 1, paired ? boardNumber(paired, item.board) : item.board + 1);
  };
  const paired = warnings.find((w) => w.kind === 'paired');
  return (
    <div className="warnings" role="alertdialog" aria-label={t('revertOne')}>
      {warnings.map((w, i) => {
        if (w.kind === 'paired') return <p key={i}>{t('warnPaired', w.round)}</p>;
        if (w.kind === 'entered') return <p key={i}>{t('warnEntered', w.round, w.results)}</p>;
        const who = `${w.who} ${moment(w.at)}`.trim();
        const now = w.now.kind === 'result' ? resultText(t, w.now.now) : itemText(t, tournament, w.now);
        return (
          <p key={i}>
            {t('warnChangedBy', who, place(w.now), now)}
            {w.was.kind === 'result' && t('warnRevertTo', resultText(t, w.was.was))}
          </p>
        );
      })}
      <div className="row-end">
        {!warnings.some((w) => w.kind === 'entered') && <Btn variant="danger-soft" onClick={onAnyway}>{t('revertAnyway')}</Btn>}
        {paired?.kind === 'paired' && onBeforePairing && <Btn onClick={() => onBeforePairing(paired.round)}>{t('backBeforePairing', paired.round)}</Btn>}
        <Btn autoFocus onClick={onCancel}>{t('cancel')}</Btn>
      </div>
    </div>
  );
}
