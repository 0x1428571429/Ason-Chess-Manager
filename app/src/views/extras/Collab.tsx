import { useEffect, useState } from 'react';
import { invoke } from '../../lib/api';
import type { Key, Translate } from '../../lib/i18n';
import { Btn } from '../../components/ui';

type Role = 'deputy' | 'reviewer' | 'registrar' | 'viewer';
interface Member { id: string; name: string; role: Role; from: number; to: number; invite: string; key: string; seen: number }
interface Crew { on: boolean; members: Member[] }

const ROLE: Record<Role, Key> = { deputy: 'roleDeputy', reviewer: 'roleReviewer', registrar: 'roleRegistrar', viewer: 'roleViewer' };
const secret = () => Array.from(crypto.getRandomValues(new Uint8Array(16)), (b) => b.toString(16).padStart(2, '0')).join('');

/** Settings → collaboration (S31). The local server that members talk to is the desktop app's. */
export function Collab({ t, index }: { t: Translate; index: number }) {
  const desktop = '__TAURI_INTERNALS__' in window;
  const [crew, setCrew] = useState<Crew>();
  const [form, setForm] = useState({ name: '', role: 'deputy' as Role, from: '', to: '' });
  const change = (what: Record<string, unknown>) => void invoke<Crew>('crew_manage', { index, change: what }).then(setCrew, () => {});
  useEffect(() => {
    if (!desktop) return;
    const load = () => void invoke<Crew>('crew_state', { index }).then(setCrew, () => {});
    load();
    // Who has been heard from lately.
    const timer = setInterval(load, 3000);
    return () => clearInterval(timer);
  }, [desktop, index]);
  // The link is served with the phone pages, so only while those are on.
  const [url, setUrl] = useState('');
  useEffect(() => {
    if (!desktop) return;
    const load = () => void invoke<{ url: string } | null>('lan_status').then((s) => setUrl(s?.url ?? ''), () => {});
    load();
    const timer = setInterval(load, 3000);
    return () => clearInterval(timer);
  }, [desktop]);
  return (
    <section className="settings" aria-label={t('cbTitle')}>
      <h2 className="group">{t('cbTitle')}</h2>
      {!desktop && <p>{t('cbDesktopOnly')}</p>}
      {crew && (
        <>
          <label><input type="checkbox" checked={crew.on} onChange={(e) => change({ do: 'switch', on: e.target.checked })} /> {t('cbOn')}</label>
          {crew.on && (
            <>
              <ul>
                {crew.members.map((m) => (
                  <li key={m.id}>
                    <span aria-hidden>{Date.now() - m.seen < 10_000 ? '●' : '○'}</span> {m.name} · {t(ROLE[m.role])}{m.to ? ` · ${m.from}–${m.to}` : ''}
                    <Btn onClick={() => change({ do: 'remove', id: m.id })}>{t('cbRemove')}</Btn>
                    {!m.key && m.invite && <div>{url ? <>{t('cbLink')}: <code>{url}team#{m.invite}</code></> : t('cbNeedLan')}</div>}
                  </li>
                ))}
              </ul>
              <label>{t('cbName')}<input value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} /></label>
              <label>{t('cbRole')}
                <select value={form.role} onChange={(e) => setForm({ ...form, role: e.target.value as Role })}>
                  {(Object.keys(ROLE) as Role[]).map((r) => <option key={r} value={r}>{t(ROLE[r])}</option>)}
                </select>
              </label>
              <label>{t('cbFrom')}<input inputMode="numeric" value={form.from} onChange={(e) => setForm({ ...form, from: e.target.value })} /></label>
              <label>{t('cbTo')}<input inputMode="numeric" value={form.to} onChange={(e) => setForm({ ...form, to: e.target.value })} /></label>
              <Btn disabled={!form.name.trim()} onClick={() => {
                change({ do: 'invite', name: form.name, role: form.role, from: Number(form.from) || 0, to: Number(form.to) || 0, token: secret(), now: Date.now() });
                setForm({ ...form, name: '' });
              }}>{t('cbInvite')}</Btn>
            </>
          )}
        </>
      )}
    </section>
  );
}
