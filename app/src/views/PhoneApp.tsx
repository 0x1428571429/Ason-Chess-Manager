import { useEffect, useState } from 'react';
import { invoke } from '../lib/api';
import type { Translate } from '../lib/i18n';
import { Btn } from '../components/ui';
import { Online } from './Online';
import { HiddenNames } from './HiddenNames';
import { Withdraw } from './Withdraw';

/** The event for the phone app, with no internet needed. Shown only on a computer that holds the publishing keys. */
export function PhoneApp({ t, index, address }: { t: Translate; index: number; address?: string }) {
  const [here, setHere] = useState(false);
  const [picture, setPicture] = useState('');
  const [code, setCode] = useState('');
  const [saved, setSaved] = useState('');
  const [failed, setFailed] = useState('');
  const fail = (reason: unknown) => setFailed(String(reason));
  useEffect(() => {
    let current = true;
    setSaved('');
    void (async () => {
      const found = await invoke<{ code: string | null } | null>('event_code', { index });
      const drawn = found?.code ? await invoke<string>('qr_code', { text: found.code }) : '';
      if (!current) return;
      setHere(!!found);
      setPicture(drawn);
      setCode(found?.code ?? '');
      setFailed('');
    })().catch((reason) => { if (current) fail(reason); });
    return () => { current = false; };
  }, [index, address]);
  const save = () => void invoke<string>('save_event', { index }).then((path) => { setFailed(''); setSaved(path); }, fail);
  const error = failed && <p className="error" role="alert">{failed === 'badPublishKeys' ? t('badPublishKeys') : failed}</p>;
  if (!here) return error || null;
  return (
    <>
      <h2>{t('phoneApp')}</h2>
      <p className="hint">{t('phoneAppHint')}</p>
      <Btn onClick={save}>{t('phoneAppSave')}</Btn>
      {saved && <p className="hint" role="status">{t('saved')} {saved}</p>}
      {picture && (
        <div className="shared">
          <img src={`data:image/svg+xml;utf8,${encodeURIComponent(picture)}`} alt="" />
          <span>{t('phoneAppScan')}<br /><code>{code}</code></span>
        </div>
      )}
      {error}
      <Online {...{ t, index }} />
      <Withdraw {...{ t, index }} made={code + saved} />
      <HiddenNames key={index} {...{ t, index }} />
    </>
  );
}
