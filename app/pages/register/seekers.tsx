// "I am looking for a team" (S21, team events): names only until both agree.
import { useEffect, useState } from 'react';
import { ask, statusLink } from './server';
import type { More } from './signupStrings';
import type { Strings } from './strings';

type Seeker = { number: number; name: string; rating: number | null; message: string };

export function Seekers({ T, M }: { T: Strings; M: More }) {
  const [list, setList] = useState<Seeker[]>([]);
  const [inviting, setInviting] = useState(0);
  const [token, setToken] = useState('');
  const [failure, setFailure] = useState('');
  const load = () => void ask<Seeker[]>({ do: 'seekers' }).then((r) => { if ('ok' in r) setList(r.ok); });
  useEffect(load, []);
  const send = (request: Record<string, unknown>) => void ask<{ token: string }>(request).then((r) => {
    if ('failure' in r) return setFailure((T as Record<string, string>)[r.failure] ?? (M as Record<string, string>)[r.failure] ?? T.failed);
    setFailure('');
    setToken(r.ok.token);
    setInviting(0);
    load();
  });
  const values = (form: HTMLFormElement) => Object.fromEntries(new FormData(form)) as Record<string, string>;
  return (
    <section className="seekers">
      <h2>{M.seekers}</h2>
      {token && <p role="status">{M.keepLink} <a href={statusLink(token)}>{M.statusLink}</a></p>}
      <ul>
        {list.map((s) => (
          <li key={s.number}>
            <span dir="auto">{[s.name, s.rating, s.message].filter(Boolean).join(' · ')}</span>
            {inviting === s.number ? (
              <form onSubmit={(e) => { e.preventDefault(); send({ do: 'invite', number: s.number, ...values(e.currentTarget) }); }}>
                <fieldset>
                  <label className="row"><span>{M.team}</span><input name="team" required maxLength={80} /></label>
                  <label className="row"><span>{T.contact}</span><input name="contact" required maxLength={80} /></label>
                </fieldset>
                <button>{M.invite}</button>
              </form>
            ) : <button type="button" className="quiet" onClick={() => setInviting(s.number)}>{M.invite}</button>}
          </li>
        ))}
      </ul>
      <details>
        <summary>{M.seek}</summary>
        <form onSubmit={(e) => { e.preventDefault(); const v = values(e.currentTarget); send({ do: 'seek', ...v, rating: Number(v.rating) || null }); }}>
          <fieldset>
            <label className="row"><span>{T.first} {T.last}</span><input name="name" required maxLength={80} /></label>
            <label className="row"><span>{T.rating}</span><input name="rating" inputMode="numeric" maxLength={4} /></label>
            <label className="row"><span>{M.message}</span><input name="message" maxLength={80} /></label>
            <label className="row"><span>{T.contact}</span><input name="contact" required maxLength={80} /></label>
          </fieldset>
          <button>{M.seek}</button>
        </form>
      </details>
      {failure && <p id="seek-error" role="alert">{failure}</p>}
    </section>
  );
}
