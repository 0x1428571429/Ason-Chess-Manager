// S28 R16: the local network mode and its self-check.
import { useEffect, useRef, useState } from 'react';
import { invoke } from '../lib/api';
import type { Key, Translate } from '../lib/i18n';
import { Btn } from '../components/ui';

interface Adapter { name: string; address: string; link: 'wifi' | 'wired' | 'virtual' | 'other' }
interface Check { adapters: Adapter[]; preferred: string | null; firewall: 'open' | 'blocked' | 'unknown'; port: number }
interface Status { url: string; devices: number }
interface Card { number: number; white: string; black: string; url: string; qr: string }

/** No phone after this long points at the network. */
const WAIT = 10_000;
/** A count that has stood this long, at a size where hotspots stop. */
const STILL = 60_000;
const HOTSPOT = 5;
const LINKS: Record<Adapter['link'], Key> = { wifi: 'phWifi', wired: 'phWired', virtual: 'phVirtual', other: 'phOther' };
const picture = (svg: string) => `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;

export function PhoneLan({ t, index }: { t: Translate; index: number }) {
  const [open, setOpen] = useState(false);
  const [check, setCheck] = useState<Check>();
  const [address, setAddress] = useState<string | null>(null);
  const [status, setStatus] = useState<Status | null>(null);
  const [test, setTest] = useState('');
  const [cards, setCards] = useState<Card[]>([]);
  const [hint, setHint] = useState<Key | null>(null);
  const [failed, setFailed] = useState(false);
  const since = useRef({ devices: 0, at: 0 });

  const look = () => void invoke<Check>('lan_check').then((found) => { setCheck(found); setAddress((a) => a ?? found.preferred); setFailed(false); }, () => setFailed(true));
  const took = (next: Status | null) => {
    setStatus(next);
    if (!next) { setHint(null); return; }
    const last = since.current;
    if (next.devices !== last.devices || !last.at) since.current = { devices: next.devices, at: Date.now() };
    const still = Date.now() - since.current.at;
    setHint(next.devices === 0 && still >= WAIT ? 'phNoDevice' : next.devices >= HOTSPOT && still >= STILL ? 'phLimit' : null);
  };
  const run = (on: boolean, chosen = address) => {
    since.current = { devices: 0, at: 0 };
    void invoke<Status | null>('set_lan', { index: on ? index : null, address: chosen }).then(took, () => setFailed(true));
    if (!on) setCards([]);
  };
  useEffect(() => { void invoke<Status | null>('lan_status').then((s) => { took(s); if (s) { setOpen(true); look(); } }, () => {}); }, [index]);
  useEffect(() => {
    if (!status) return;
    const timer = setInterval(() => void invoke<Status | null>('lan_status').then(took), 500);
    return () => clearInterval(timer);
  }, [!status]);
  useEffect(() => {
    if (status) void invoke<string>('qr_code', { text: `${status.url}r#test` }).then(setTest);
  }, [status?.url]);

  if (!open) return <p><Btn onClick={() => { setOpen(true); look(); }}>{t('phLan')}</Btn></p>;
  return (
    <div className="lan-check">
      <h3>{t('phLanCheck')}</h3>
      {failed && <p className="error" role="alert">{t('phDesktopOnly')}</p>}
      {check && (
        <>
          <fieldset>
            <legend>1 · {t('phAdapter')}</legend>
            {check.adapters.map((a) => (
              <label key={a.address} className="check">
                <input type="radio" name="adapter" checked={address === a.address} onChange={() => { setAddress(a.address); if (status) run(true, a.address); }} />
                {t(LINKS[a.link])} {a.address} <small>{a.name}</small>
              </label>
            ))}
          </fieldset>
          <p className={check.firewall === 'blocked' ? 'error' : ''}>2 · {t('phFirewall')}: {t(check.firewall === 'open' ? 'phFwOk' : check.firewall === 'blocked' ? 'phFwBlocked' : 'phFwUnknown', check.port)}</p>
          {check.firewall === 'blocked' && <p>{t('phFwSteps')}</p>}
        </>
      )}
      {status && (
        <>
          <p>3 · {t('phReach')}: {t('phScanTest')}</p>
          <div className="shared">{test && <img alt="" src={picture(test)} />}<code>{status.url}r#test</code></div>
          <p role="status">4 · {t('phConnected', status.devices)}</p>
          {hint && <p className="error" role="alert">{t(hint)}</p>}
          <p>{t('phDeputyLink')}: <code>{status.url}r</code></p>
        </>
      )}
      <p>
        <Btn onClick={look}>{t('phRecheck')}</Btn>{' '}
        <Btn variant={status ? undefined : 'primary'} onClick={() => run(!status)}>{t(status ? 'phStop' : 'phStart')}</Btn>{' '}
        {status && <Btn onClick={() => void invoke<Card[]>('table_cards', { index }).then(setCards)}>{t('phCards')}</Btn>}
      </p>
      {cards.length > 0 && (
        <>
          <p><Btn onClick={() => window.print()}>{t('print')}</Btn></p>
          <div className="table-cards">
            {cards.map((c) => (
              <figure key={c.number} data-card={c.number}>
                <img alt={c.url} src={picture(c.qr)} />
                <figcaption><b>{t('board')} {c.number}</b><br />{c.white} – {c.black}</figcaption>
              </figure>
            ))}
          </div>
        </>
      )}
    </div>
  );
}
