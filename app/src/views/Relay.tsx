import { useEffect, useState } from 'react';
import { invoke } from '../lib/api';
import type { Translate } from '../lib/i18n';
import type { Key } from '../locales/en';
import { Btn } from '../components/ui';

interface Relayed { code: string; live: boolean }
const LAST = 'relay-code';

/** Lets this computer pass on an event that another one publishes. */
export function Relay({ t }: { t: Translate }) {
  const [code, setCode] = useState(() => localStorage.getItem(LAST) ?? '');
  const [now, setNow] = useState<Relayed | null>(null);
  const [picture, setPicture] = useState('');
  const [failed, setFailed] = useState('');
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    const look = () => void invoke<Relayed | null>('relay').then(setNow, () => {});
    look();
    const timer = setInterval(look, 5000);
    return () => clearInterval(timer);
  }, []);
  useEffect(() => {
    let current = true;
    if (!now?.code) setPicture('');
    else void invoke<string>('qr_code', { text: now.code }).then((svg) => { if (current) setPicture(svg); }, () => {});
    return () => { current = false; };
  }, [now?.code]);
  const set = async (next: string | null) => {
    setBusy(true);
    setFailed('');
    try {
      setNow(await invoke<Relayed | null>('set_relay', { code: next }));
      if (next) localStorage.setItem(LAST, next);
    } catch (reason) {
      setNow(null);
      setFailed(String(reason));
    }
    setBusy(false);
  };
  const known: Key[] = ['relayBadCode', 'relayNoAnswer'];
  return (
    <>
      <h2 className="group">{t('relay')}</h2>
      <section className="settings">
        <p className="hint">{t('relayHint')}</p>
        {!now && <label>{t('relayCode')}<input value={code} placeholder="chess://event/…?lan=…" onChange={(e) => setCode(e.target.value)} /></label>}
        <Btn disabled={busy || (!now && !code.trim())} onClick={() => void set(now ? null : code.trim())}>{t(now ? 'relayStop' : 'relayStart')}</Btn>
        {now && <p className="hint" role="status">{t(now.live ? 'relayLive' : 'relayAlone')}</p>}
        {now && picture && (
          <div className="shared">
            <img src={`data:image/svg+xml;utf8,${encodeURIComponent(picture)}`} alt="" />
            <span>{t('phoneAppScan')}<br /><code>{now.code}</code></span>
          </div>
        )}
        {failed && <p className="error" role="alert">{known.includes(failed as Key) ? t(failed as Key) : failed}</p>}
      </section>
    </>
  );
}
