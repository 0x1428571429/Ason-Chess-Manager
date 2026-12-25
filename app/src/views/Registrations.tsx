import { useState } from 'react';
import type { Player } from '../lib/api';
import type { Key } from '../lib/i18n';
import { expired, money, type Signup } from '../lib/signup';
import type { ViewProps } from './Players';
import { RegistrationFollowUp } from './RegistrationFollowUp';
import { Btn } from '../components/ui';

export const PAY: Record<Signup['pay'], Key> = { free: 'suFree', unpaid: 'suUnpaid', pending: 'suPending', paid: 'suPaid', refunded: 'suRefunded' };
const SOURCE: Record<Signup['origin'], Key> = { online: 'suOnline', onsite: 'suOnsite', import: 'suImport' };

/** Players who registered and wait for the arbiter. */
export function Registrations({ t, index, tournament, run }: Pick<ViewProps, 't' | 'index' | 'tournament' | 'run'>) {
  const [picked, setPicked] = useState<number[]>([]);
  const [pay, setPay] = useState<Signup['pay'] | ''>('');
  const all = tournament.registrations;
  const follow = <RegistrationFollowUp {...{ t, index, tournament, run }} />;
  if (!all.length) return follow;
  const listed = all.map((player, place) => ({ player, place })).filter(({ player }) => !pay || (player.signup?.pay ?? 'free') === pay);
  const queue = all.flatMap((p) => (p.signup?.waiting ? [p.signup.number] : [])).sort((a, b) => a - b);
  const act = (action: Record<string, unknown>) => void run('signup', { index, action }).then((ok) => { if (ok) setPicked([]); });
  const decide = (verdict: string) => act({ do: 'decide', places: picked, verdict });
  const status = (p: Player) => {
    const s = p.signup;
    if (!s) return '';
    if (s.waiting) return t('suWaiting', queue.indexOf(s.number) + 1);
    if (s.held) return t('suHeld');
    if (expired(tournament, p)) return t('suExpired');
    return s.confirmed ? t('suConfirmed') : '';
  };
  // A place is free: who is next (S21, 7).
  const taken = tournament.players.length + all.filter((p) => !p.signup?.waiting && !expired(tournament, p)).length;
  const next = tournament.form.cap && taken < tournament.form.cap && queue.length ? all.find((p) => p.signup?.number === queue[0]) : undefined;
  return (
    <section className="registrations">
      <h2>{t('registrations')} · {all.length}</h2>
      {next && <p className="hint" role="status">{t('suPromote', next.name)}</p>}
      <div className="toolbar">
        <label>{t('suPayment')} <select value={pay} onChange={(e) => { setPay(e.target.value as Signup['pay'] | ''); setPicked([]); }}>
          <option value="">{t('suAll')}</option>
          {Object.entries(PAY).map(([value, key]) => <option key={value} value={value}>{t(key)}</option>)}
        </select></label>
        <span className="spacer" />
        <Btn disabled={!picked.length} onClick={() => decide('accept')}>{t('suAcceptPicked')}</Btn>
        <Btn disabled={!picked.length} onClick={() => decide('reject')}>{t('suRejectPicked')}</Btn>
        <Btn disabled={!picked.length} onClick={() => decide('wait')}>{t('suWaitPicked')}</Btn>
        <Btn disabled={!picked.length} onClick={() => decide('hold')}>{t('suHoldPicked')}</Btn>
      </div>
      <table>
        <thead>
          <tr>
            <th><input type="checkbox" aria-label={t('suAll')} checked={!!listed.length && picked.length === listed.length}
              onChange={(e) => setPicked(e.target.checked ? listed.map((r) => r.place) : [])} /></th>
            <th>{t('name')}</th><th>{t('rating')}</th><th>{t('fideId')}</th><th>{t('federation')}</th><th>{t('club')}</th><th>{t('birth')}</th>
            <th /><th>{t('contact')}</th><th>{t('suPayment')}</th><th>{t('suSource')}</th><th>{t('suMinor')}</th><th /><th />
          </tr>
        </thead>
        <tbody>
          {listed.map(({ player, place }) => {
            const s = player.signup;
            return (
              <tr key={s?.number ?? place}>
                <td><input type="checkbox" aria-label={player.name} checked={picked.includes(place)}
                  onChange={(e) => setPicked(e.target.checked ? [...picked, place] : picked.filter((p) => p !== place))} /></td>
                <td>{player.title && <b className="title">{player.title}</b>}{player.name}</td>
                <td>{player.rating ?? '—'}</td><td>{player.fideId ?? ''}</td><td>{player.federation}</td>
                <td>{[player.club, player.group].filter(Boolean).join(' · ')}</td><td>{player.birth}</td><td><code>{player.reference}</code></td>
                <td>{[player.contact, ...Object.entries(player.answers).map(([q, a]) => `${q}: ${a}`), ...(s?.extras ?? [])].filter(Boolean).join(' · ')}
                  {s?.mail === 'undelivered' && <Resend {...{ t, contact: player.contact }} send={(contact) => act({ do: 'resend', number: s.number, contact })} />}</td>
                <td>{s && <>{t(PAY[s.pay])}{s.dueCents > 0 && ` · ${money(s.dueCents)}`}
                  {(s.pay === 'unpaid' || s.pay === 'pending') && <Btn onClick={() => act({ do: 'paid', number: s.number })}>{t('suMarkPaid')}</Btn>}
                  {s.pay === 'paid' && <Btn onClick={() => act({ do: 'refunded', number: s.number })}>{t('suMarkRefunded')}</Btn>}</>}</td>
                <td>{s && t(SOURCE[s.origin])}</td>
                <td>{s?.minor && <span title={s.guardian}>{t(s.guardianConsent ? 'suConsented' : 'suNoConsent')}</span>}</td>
                <td>{status(player)}</td>
                <td>
                  <Btn variant="primary" onClick={() => act({ do: 'decide', places: [place], verdict: 'accept' })}>{t('accept')}</Btn>
                  <Btn onClick={() => act({ do: 'decide', places: [place], verdict: 'reject' })}>{t('reject')}</Btn>
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
      {follow}
    </section>
  );
}

function Resend({ t, contact, send }: { t: ViewProps['t']; contact: string; send: (contact: string) => void }) {
  const [value, setValue] = useState(contact);
  return (
    <form className="resend" onSubmit={(e) => { e.preventDefault(); send(value); }}>
      <span className="error">{t('suUndelivered')}</span>
      <input aria-label={t('contact')} value={value} dir="ltr" onChange={(e) => setValue(e.target.value)} />
      <Btn type="submit">{t('suResend')}</Btn>
    </form>
  );
}
