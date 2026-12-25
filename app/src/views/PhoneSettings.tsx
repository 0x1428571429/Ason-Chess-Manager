// S28: who may send results from a phone, and the local network they use.
import { useEffect, useState } from 'react';
import type { Deputy, PhoneSettings as Saved } from '../lib/phone';
import type { ViewProps } from './Players';
import { Btn } from '../components/ui';
import { PhoneLan } from './PhoneLan';

// No 0/o or 1/l: the codes are read aloud and typed on a phone.
const LETTERS = 'abcdefghijkmnpqrstuvwxyz23456789';
const code = () => Array.from(crypto.getRandomValues(new Uint8Array(12)), (b) => LETTERS[b % LETTERS.length]).join('');

export function PhoneSettings({ t, index, tournament, run }: ViewProps) {
  const saved: Saved = { selfReport: false, cardDirect: false, deputyReview: false, deputies: [], ...tournament.phone };
  const [deputies, setDeputies] = useState<Deputy[]>(saved.deputies);
  useEffect(() => setDeputies(tournament.phone?.deputies ?? []), [index, tournament.phone?.deputies.length]);
  const save = (change: Partial<Saved>) => {
    const { selfReport, cardDirect, deputyReview } = saved;
    void run('set_phone', { index, settings: { selfReport, cardDirect, deputyReview, deputies: saved.deputies, ...change } });
  };
  const edit = (at: number, change: Partial<Deputy>) => setDeputies(deputies.map((d, i) => (i === at ? { ...d, ...change } : d)));
  return (
    <section className="settings phone-settings">
      <h2>{t('phSettings')}</h2>
      <label className="check"><input type="checkbox" checked={saved.selfReport} onChange={(e) => save({ selfReport: e.target.checked })} />{t('phSelfReport')}</label>
      <label className="check"><input type="checkbox" checked={saved.cardDirect} disabled={!saved.selfReport} onChange={(e) => save({ cardDirect: e.target.checked })} />{t('phCardDirect')}</label>
      <label className="check"><input type="checkbox" checked={!saved.deputyReview} onChange={(e) => save({ deputyReview: !e.target.checked })} />{t('phDeputyDirect')}</label>
      <h3>{t('phDeputies')}</h3>
      {deputies.map((d, i) => (
        <div key={d.code} className="deputy">
          <input value={d.name} aria-label={t('phDeputyName')} placeholder={t('phDeputyName')} maxLength={80} onChange={(e) => edit(i, { name: e.target.value })} />
          <input type="number" min={1} value={d.from} aria-label={t('phFrom')} onChange={(e) => edit(i, { from: Number(e.target.value) })} />
          <input type="number" min={1} value={d.to} aria-label={t('phTo')} onChange={(e) => edit(i, { to: Number(e.target.value) })} />
          <span>{t('phCode')} <code>{d.code}</code></span>
          <Btn onClick={() => { const rest = deputies.filter((_, at) => at !== i); setDeputies(rest); save({ deputies: rest }); }}>{t('phRemove')}</Btn>
        </div>
      ))}
      <p>
        <Btn onClick={() => setDeputies([...deputies, { name: '', from: 1, to: 30, code: code() }])}>{t('phAdd')}</Btn>{' '}
        {deputies.length > 0 && <Btn variant="primary" onClick={() => save({ deputies })}>{t('save')}</Btn>}
      </p>
      <PhoneLan {...{ t, index }} />
    </section>
  );
}
