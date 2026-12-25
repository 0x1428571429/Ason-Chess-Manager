import { useState } from 'react';
import type { Tournament } from '../../lib/api';
import type { Key, Translate } from '../../lib/i18n';
import { LINK, type Answer } from '../../lib/office';
import { Btn } from '../../components/ui';

const PLAIN: Record<string, Key> = {
  needLogin: 'ofNeedLogin', timeout: 'ofTimeout', notAllowed: 'ofNotAllowed', older: 'ofOlder', noService: 'ofNoService',
};
export const day = (at: number) => { const d = new Date(at); return `${d.getMonth() + 1}-${d.getDate()}`; };

/** Why nothing was sent, and what can be done about it. */
export function Refused({ t, tournament, refusal, rename, run, onCancel }: {
  t: Translate; tournament: Tournament; refusal: Answer; rename: (title: string) => Promise<void>;
  run: (call: Record<string, unknown>) => Promise<Answer>; onCancel: () => void;
}) {
  const { refused, year, month, events = [] } = refusal;
  const dated = /\d{4}|第|\d(st|nd|rd|th)/i.test(tournament.name) ? tournament.name : `${year} ${tournament.name}`;
  const [title, setTitle] = useState(dated);
  const own = events.find((e) => e.own);
  const cancel = <Btn onClick={onCancel}>{t('ofCancel')}</Btn>;
  const retitle = (
    <>
      <label className="typed">{t('ofTitle')}<input value={title} onChange={(e) => setTitle(e.target.value)} /></label>
      <div className="row">
        {cancel}
        <Btn variant="primary" disabled={!title.trim() || title.trim() === tournament.name} onClick={() => void rename(title.trim())}>{t('ofWithTitle')}</Btn>
      </div>
    </>
  );
  if (refused === 'needsYear') return <div role="alertdialog" aria-label={t('ofTitle')}><p>{t('ofYearWhy')}</p>{retitle}</div>;
  if (refused === 'sameTitle') {
    const withYear = `${year} ${tournament.name}`;
    const withMonth = t('ofMonthTitle', year, month, tournament.name);
    return (
      <div role="alertdialog" aria-label={t('ofTitle')}>
        <p>{t(own ? 'ofSameMine' : 'ofSameOther')}</p>
        {events.map((e) => <p key={e.number}>{[e.title, e.date, e.place, e.publisher, `${LINK}${e.number.replace('acm-', '')}`].filter(Boolean).join(' · ')}</p>)}
        <div className="row">
          <Btn onClick={() => void rename(withYear)}>{t('ofAddYear', withYear)}</Btn>
          <Btn onClick={() => void rename(withMonth)}>{t('ofAddMonth', withMonth)}</Btn>
        </div>
        {own ? <div className="row">{cancel}<Btn variant="primary" onClick={() => void run({ op: 'adopt', number: own.number })}>{t('ofAdopt')}</Btn></div> : retitle}
      </div>
    );
  }
  if (refused === 'deleted' || refused === 'inBin') {
    const gone = refused === 'deleted';
    return (
      <div role="alertdialog" aria-label={t('ofPublish')}>
        <p>{gone ? t('ofDeleted', day(refusal.removed ?? 0)) : t('ofInBin')}</p>
        <div className="row">{cancel}<Btn variant="primary" onClick={() => void run({ op: gone ? 'renew' : 'restore' })}>{t(gone ? 'ofRenew' : 'ofRestore')}</Btn></div>
      </div>
    );
  }
  return <p role="alert" className="error">{t(PLAIN[refused ?? ''] ?? 'ofFailed')}</p>;
}
