// A player's own page, reached by the secret link (S21).
import { useEffect, useState } from 'react';
import { web } from './form';
import { ask, money } from './server';
import type { More } from './signupStrings';
import type { Strings } from './strings';

type Status = {
  kind: 'player' | 'seeker' | 'captain'; number?: number; name: string; group?: string; club?: string; state?: keyof typeof STATES; position?: number;
  pay?: string; dueCents?: number; payLink?: string; code?: string; qr?: string; changePending?: boolean; remoteAt?: string; arrivedAt?: string;
  team?: string; agreed?: boolean; contact?: string | null; invites?: { team: string; agreed: boolean; contact: string | null }[];
};
const STATES = { pending: 'st_pending', confirmed: 'st_confirmed', accepted: 'st_accepted', waiting: 'st_waiting', expired: 'st_expired' } as const;

export function StatusPage({ token, T, M }: { token: string; T: Strings; M: More }) {
  const [status, setStatus] = useState<Status | { gone: string }>();
  const send = (request: Record<string, unknown>) => void ask<Status & { withdrawn?: boolean }>({ token, ...request })
    .then((r) => setStatus('failure' in r ? { gone: r.failure === 'busy' ? M.busy : M.notFound } : r.ok.withdrawn ? { gone: M.withdrawn } : r.ok));
  useEffect(() => send({ do: 'status' }), [token]);
  if (!status) return null;
  if ('gone' in status) return <p role="status">{status.gone}</p>;
  if (status.kind === 'seeker') {
    return (
      <section className="card">
        <h2>{status.name}</h2>
        {status.invites?.map((invite, n) => (
          <p key={n}>{invite.team} {invite.agreed ? <span dir="auto">{invite.contact}</span> : <button type="button" onClick={() => send({ do: 'agree', invite: n })}>{M.agree}</button>}</p>
        ))}
      </section>
    );
  }
  if (status.kind === 'captain') {
    return <section className="card"><h2>{status.team}</h2><p>{status.name} · {status.agreed ? status.contact : M.st_pending}</p></section>;
  }
  return (
    <section className="card">
      <h2 dir="auto">{status.name}</h2>
      <p>{M.number} <b>{status.number}</b></p>
      <p role="status">{M[STATES[status.state ?? 'pending']]}{status.position ? ` · ${M.onWaitlist.replace('{n}', String(status.position))}` : ''}</p>
      {!!status.dueCents && (
        <p>{T.fee}: {money(status.dueCents)}{status.pay === 'paid' ? ` · ${M.paid}` : ''}
          {status.pay === 'unpaid' && web(status.payLink) && <> · <a href={status.payLink} target="_blank" rel="noreferrer">{T.payNow}</a></>}</p>
      )}
      <p>{M.checkInCode}</p>
      {status.qr && <img className="qr" alt={M.checkInCode} src={`data:image/svg+xml;utf8,${encodeURIComponent(status.qr)}`} />}
      <p className="code" dir="ltr">{status.code}</p>
      {status.arrivedAt ? <p role="status">{M.arrived.replace('{n}', status.arrivedAt.slice(11, 16))}</p>
        : !status.remoteAt && <button type="button" onClick={() => send({ do: 'confirm' })}>{M.coming}</button>}
      <form onSubmit={(e) => { e.preventDefault(); send({ do: 'change', ...Object.fromEntries(new FormData(e.currentTarget)) }); }}>
        <fieldset>
          <label className="row"><span>{M.group}</span><input name="group" maxLength={80} defaultValue={status.group} /></label>
          <label className="row"><span>{T.club}</span><input name="club" maxLength={80} defaultValue={status.club} /></label>
          <label className="row"><span>{T.contact}</span><input name="contact" maxLength={80} /></label>
        </fieldset>
        {status.changePending && <p role="status">{M.changeSent}</p>}
        <button>{M.change}</button>
      </form>
      <button type="button" className="quiet" onClick={() => send({ do: 'change', withdraw: true })}>{M.withdraw}</button>
    </section>
  );
}
