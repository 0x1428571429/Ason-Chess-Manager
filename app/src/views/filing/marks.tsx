/** What the chosen federation still wants of each player, and expired
 *  memberships, as marks on the lists (S22). Warnings only. */
import { useEffect, useState } from 'react';
import type { Tournament } from '../../lib/api';
import { deadlineText, filingView, filled, problemText, type FilingView } from '../../lib/filing';
import type { Translate } from '../../lib/i18n';
import './filing.css';

export function useFiling(index: number, tournament: Tournament) {
  const [view, setView] = useState<FilingView>();
  const wanted = !!tournament.filing;
  useEffect(() => {
    if (!wanted) return setView(undefined);
    void filingView(index).then(setView, () => setView(undefined));
  }, [index, tournament, wanted]);
  return view;
}

/** The line above the players list: who lacks something, and a way to see only them. */
export function FilingBanner({ t, view, federation, onOnly }: { t: Translate; view?: FilingView; federation: string; onOnly: (players: number[]) => void }) {
  const lacking = view?.problems.filter((p) => p.number > 0) ?? [];
  if (!lacking.length) return null;
  const who = [...new Set(lacking.map((p) => p.number))];
  const births = lacking.every((p) => p.field === 'birth');
  return (
    <p role="alert">
      <button type="button" className="statusbar-link" onClick={() => onOnly(who)}>
        {federation === 'FIDE' && births ? t('flBanner', who.length) : filled(t, 'flBannerOther', { m: federation, n: who.length })}
      </button>
    </p>
  );
}

export function PlayerMarks({ t, view, federation, number }: { t: Translate; view?: FilingView; federation: string; number: number }) {
  const expired = view?.expired.find(([n]) => n === number);
  const lacking = view?.problems.filter((p) => p.number === number) ?? [];
  return (
    <>
      {expired && <span className="expired-mark" title={t('flExpiredOn', expired[1])}>{t('flExpired')}</span>}
      {lacking.map((p) => <span key={p.field} className="overdue filing-mark" title={problemText(t, federation, p)}>!</span>)}
    </>
  );
}

export function FilingDeadline({ t, index, tournament }: { t: Translate; index: number; tournament: Tournament }) {
  const view = useFiling(index, tournament);
  const days = view?.daysLeft;
  if (days === undefined || days === null) return null;
  return <> <span className={days < 0 ? 'overdue' : ''}>{deadlineText(t, tournament.filing!.federation, days)}</span></>;
}

export function ExpiredList({ t, index, tournament }: { t: Translate; index: number; tournament: Tournament }) {
  const view = useFiling(index, tournament);
  if (!view?.expired.length) return null;
  const names = view.expired.map(([n, date]) => `${tournament.players[n - 1]?.name} (${date})`).join(', ');
  return <p role="alert" className="expired-mark">{t('flExpired')}: {names}</p>;
}
