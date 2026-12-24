import { useEffect, useState } from 'react';
import { invoke } from '../lib/api';
import type { Translate } from '../lib/i18n';
import type { Key } from '../locales/en';
import { Btn } from '../components/ui';

interface Shown { state: 'off' | 'sending' | 'sent' | 'waiting' | 'refused' | 'withdrawing' | 'withdrawn'; code: string | null }
const SAYS: Record<Exclude<Shown['state'], 'off'>, Key> = {
  sending: 'onlineSending', sent: 'onlineSent', waiting: 'onlineWaiting', refused: 'onlineRefused',
  withdrawing: 'onlineWithdrawing', withdrawn: 'onlineWithdrawn',
};

/** Puts the event on the web. Shown only on a computer with the keys and the upload settings. */
export function Online({ t, index }: { t: Translate; index: number }) {
  const [now, setNow] = useState<Shown | null>(null);
  const [picture, setPicture] = useState('');
  const [asking, setAsking] = useState(false);
  const [failed, setFailed] = useState('');
  useEffect(() => {
    let current = true;
    setNow(null);
    setAsking(false);
    setFailed('');
    const look = () => void invoke<Shown | null>('online', { index }).then(
      (found) => { if (current) setNow(found); },
      (reason) => { if (current) setFailed(String(reason)); },
    );
    look();
    const timer = setInterval(look, 2000);
    return () => { current = false; clearInterval(timer); };
  }, [index]);
  useEffect(() => {
    let current = true;
    if (!now?.code) setPicture('');
    else void invoke<string>('qr_code', { text: now.code }).then((svg) => { if (current) setPicture(svg); }, () => {});
    return () => { current = false; };
  }, [now?.code]);
  const set = (on: boolean) => {
    setAsking(false);
    void invoke<Shown | null>('set_online', { index, on }).then(
      (found) => { setFailed(''); setNow(found); },
      (reason) => setFailed(String(reason)),
    );
  };
  const error = failed && <p className="error" role="alert">{failed === 'badUploadSettings' || failed === 'badPublishKeys' ? t(failed) : failed}</p>;
  if (!now) return error || null;
  const on = now.state !== 'off' && now.state !== 'withdrawn' && now.state !== 'withdrawing';
  return (
    <>
      <p className="hint">{t('onlineHint')}</p>
      {!on && <Btn onClick={() => set(true)}>{t('onlinePublish')}</Btn>}
      {on && !asking && <Btn onClick={() => setAsking(true)}>{t('onlineWithdraw')}</Btn>}
      {on && asking && (
        <>
          <p className="hint">{t('onlineConfirm')}</p>
          <Btn onClick={() => set(false)}>{t('onlineWithdraw')}</Btn>
          <Btn onClick={() => setAsking(false)}>{t('back')}</Btn>
        </>
      )}
      {now.state !== 'off' && <p className="hint" role="status">{t(SAYS[now.state])}</p>}
      {now.code && picture && (
        <div className="shared">
          <img src={`data:image/svg+xml;utf8,${encodeURIComponent(picture)}`} alt="" />
          <span>{t('onlineScan')}<br /><code>{now.code}</code></span>
        </div>
      )}
      {error}
    </>
  );
}
