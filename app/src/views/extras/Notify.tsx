import { useCallback, useEffect, useState } from 'react';
import type { Tournament } from '../../lib/api';
import type { Key, Language, Translate } from '../../lib/i18n';
import { read, send } from '../../lib/office';
import { messageText, type Message } from '../../lib/messageText';
import { Btn } from '../../components/ui';

type Kind = 'pairing' | 'result' | 'reminder' | 'announcement' | 'registration';
type Channel = 'webPush' | 'email' | 'wechat' | 'sms';
interface State {
  published: boolean; on: boolean; kinds: { kind: Kind; on: boolean }[]; channels: { channel: Channel; ready: boolean }[];
  audience: number; sent: number; failed: number; starts: Record<string, number>;
  log: { id: number; channel: Channel; message: Message; at: number; ok: boolean }[];
}

const KIND: Record<Kind, Key> = { pairing: 'nfPairing', result: 'nfResult', reminder: 'nfReminder', announcement: 'nfAnnounce', registration: 'nfRegistration' };
const CHANNEL: Record<Channel, Key> = { webPush: 'chWebPush', email: 'chEmail', wechat: 'chWechat', sms: 'chSms' };

/** Settings → notifications (S30): switches, channels, announcements and the send log. */
export function Notify({ t, language, index, tournament, onData }: {
  t: Translate; language: Language; index: number; tournament: Tournament; onData: (all: Tournament[]) => void;
}) {
  const [state, setState] = useState<State>();
  const [text, setText] = useState('');
  const [confirming, setConfirming] = useState(false);
  const [key, setKey] = useState<Partial<Record<Channel, string>>>({});
  const ask = useCallback((what: Record<string, unknown>) => send(index, { op: 'notify', ask: what }, onData), [index, onData]);
  const load = useCallback(() => void read<State>(index, { op: 'notify', ask: { do: 'state' } }).then(setState, () => {}), [index]);
  useEffect(load, [load, tournament.name]);
  // The clock drives the waiting minute and the reminder before a round.
  const running = !!state?.on && state.published;
  useEffect(() => {
    if (!running) return;
    const timer = setInterval(() => void ask({ do: 'tick', now: Date.now() }).then(load, () => {}), 15_000);
    return () => clearInterval(timer);
  }, [ask, load, running]);
  if (!state?.kinds) return null;
  const set = (on: boolean, off: Kind[]) => void ask({ do: 'settings', on, off }).then(load);
  const off = state.kinds.filter((k) => !k.on).map((k) => k.kind);
  const next = tournament.rounds.length || 1;
  const start = state.starts[String(next)];
  const local = (at: number) => new Date(at - new Date(at).getTimezoneOffset() * 60_000).toISOString().slice(0, 16);
  return (
    <section className="settings" aria-label={t('nfTitle')}>
      <h2 className="group">{t('nfTitle')}</h2>
      {!state.published && <p>{t('nfNeedPublish')}</p>}
      <label><input type="checkbox" checked={state.on} onChange={(e) => set(e.target.checked, off)} /> {t('nfOn')}</label>
      {state.kinds.map((k) => (
        <label key={k.kind}>
          <input type="checkbox" checked={k.on} disabled={!state.on} onChange={(e) => set(state.on, e.target.checked ? off.filter((o) => o !== k.kind) : [...off, k.kind])} /> {t(KIND[k.kind])}
        </label>
      ))}
      {state.channels.map((c) => (
        <div key={c.channel} data-channel={c.channel} style={{ opacity: c.ready ? 1 : 0.6 }}>
          <span>{t(CHANNEL[c.channel])}</span>
          {!c.ready && <small> {t(c.channel === 'sms' ? 'nfNotSetSms' : 'nfNotSetWechat')}</small>}
          {(c.channel === 'sms' || c.channel === 'wechat') && (
            <>
              <input type="password" aria-label={`${t(CHANNEL[c.channel])} ${t('nfKey')}`} placeholder={t('nfKey')} value={key[c.channel] ?? ''} onChange={(e) => setKey({ ...key, [c.channel]: e.target.value })} />
              <Btn onClick={() => void ask({ do: 'channel', channel: c.channel, key: key[c.channel] ?? '' }).then(() => { setKey({ ...key, [c.channel]: '' }); load(); })}>{t('nfSave')}</Btn>
            </>
          )}
        </div>
      ))}
      <label>{t('nfStart', next)}
        <input type="datetime-local" value={start ? local(start) : ''} disabled={!state.published}
          onChange={(e) => void ask({ do: 'start', round: next, at: e.target.value ? new Date(e.target.value).getTime() : 0 }).then(load)} />
      </label>
      <label>{t('nfAnnText')}<textarea rows={2} value={text} onChange={(e) => { setText(e.target.value); setConfirming(false); }} /></label>
      {confirming ? (
        <p role="alert">{t('nfConfirm', state.audience)}{' '}
          <Btn variant="primary" onClick={() => void ask({ do: 'announce', text, now: Date.now() }).then(() => { setText(''); setConfirming(false); load(); })}>{t('nfSend')}</Btn>
        </p>
      ) : <Btn disabled={!state.published || !state.on || !text.trim()} onClick={() => setConfirming(true)}>{t('nfSend')}</Btn>}
      <p>{t('nfCounts', state.sent, state.failed)}</p>
      <ul>
        {state.log.slice(-50).reverse().map((e) => (
          <li key={e.id} style={{ color: e.ok ? undefined : 'var(--danger)' }}>
            {t(CHANNEL[e.channel])}: {messageText(language, e.message)}
            {!e.ok && <Btn onClick={() => void ask({ do: 'retry', id: e.id, now: Date.now() }).then(load)}>{t('nfRetry')}</Btn>}
          </li>
        ))}
      </ul>
    </section>
  );
}
