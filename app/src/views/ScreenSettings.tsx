import { useEffect, useState } from 'react';
import { invoke } from '../lib/api';
import { screenLanguage, translator } from '../lib/i18n';
import type { ViewProps } from './Players';
import { loadPromo, savePromo, type Promo } from '../lib/promo';
import { Btn } from '../components/ui';
import { ShowPanel } from './ShowPanel';

interface Props extends ViewProps { registering: boolean; setRegistering: (on: boolean) => void }

export function ScreenSettings({ t, index, registering, setRegistering }: Props) {
  const [promo, setPromo] = useState<Promo>(() => loadPromo(translator(screenLanguage())('promoCaption')));
  const [shared, setShared] = useState<{ url: string; code: string }>();
  const [failed, setFailed] = useState('');
  const [form, setForm] = useState('');
  const show = async (url: string | null) => setShared(url ? { url, code: await invoke<string>('qr_code', { text: url }) } : undefined);
  const qr = async (url: string) => setForm(await invoke<string>('qr_code', { text: url }));
  const share = (next: number | null, registration = registering) => void invoke<string | null>('set_sharing', { index: next, registration, utcOffset: -new Date().getTimezoneOffset() }).then(
    (url) => { setFailed(''); setForm(''); if (url && registration) void qr(`${url}register`); return show(url); },
    (reason) => setFailed(String(reason)),
  );
  useEffect(() => {
    void invoke<string | null>('sharing', { index }).then((url) => { if (url && registering) void qr(`${url}register`); return show(url); });
  }, [index]);
  const change = (next: Promo) => { setPromo(next); savePromo(next, translator(screenLanguage())('promoCaption')); };
  return (
    <section className="settings">
      <p className="hint">{t('screenHint')}</p>
      <label className="check">
        <input type="checkbox" checked={promo.show} onChange={(e) => change({ ...promo, show: e.target.checked })} />{t('showQr')}
      </label>
      <label>{t('link')}<input value={promo.link} disabled={!promo.show} onChange={(e) => change({ ...promo, link: e.target.value })} /></label>
      <label>{t('caption')}<input value={promo.caption} disabled={!promo.show} onChange={(e) => change({ ...promo, caption: e.target.value })} /></label>
      <Btn variant="primary" onClick={() => void invoke('open_screen', { index })}>{t('openScreen')}</Btn>
      <ShowPanel {...{ t, index }} />
      <h2>{t('share')}</h2>
      <p className="hint">{t('shareHint')}</p>
      <Btn onClick={() => share(shared ? null : index)}>{t(shared ? 'shareStop' : 'shareStart')}</Btn>
      <label className="check">
        <input type="checkbox" checked={registering} onChange={(e) => { setRegistering(e.target.checked); if (shared) share(index, e.target.checked); }} />{t('takeRegistrations')}
      </label>
      {shared && form && (
        <div className="shared">
          <img src={`data:image/svg+xml;utf8,${encodeURIComponent(form)}`} alt="" />
          <span>{t('registerCaption')}<br /><code>{shared.url}register</code></span>
        </div>
      )}
      {shared && (
        <div className="shared">
          <img src={`data:image/svg+xml;utf8,${encodeURIComponent(shared.code)}`} alt="" />
          <code>{shared.url}</code>
        </div>
      )}
      {failed && <p className="error" role="alert">{failed}</p>}
    </section>
  );
}
