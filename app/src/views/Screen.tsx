import { useEffect, useState } from 'react';
import { invoke } from '../lib/api';
import { screenLanguage, translator } from '../lib/i18n';
import { loadPromo } from '../lib/promo';
import { loadSettings, type LiveBoard, type ShowData } from '../lib/show';
import { loadControl, saveControl } from '../lib/showControl';
import { Show } from './screen/Show';
import { sampleData } from './screen/sample';

/** What the hall sees, turning pages on its own. */
export function Screen({ index }: { index: number }) {
  const [data, setData] = useState<ShowData>();
  const [live, setLive] = useState<{ boards: LiveBoard[]; connected: boolean }>();
  const [checkin, setCheckin] = useState('');
  const [shared, setShared] = useState('');
  const [code, setCode] = useState('');
  // Read again on every refresh, so a change in settings reaches an open screen.
  const [settings, setSettings] = useState(loadSettings);
  const [language, setLanguage] = useState(screenLanguage);
  const [control, setControl] = useState(loadControl);
  const sample = new URLSearchParams(location.search).has('sample');

  useEffect(() => {
    const load = () => {
      const s = loadSettings();
      setSettings(s);
      setLanguage(screenLanguage());
      if (sample) return setData(sampleData);
      void invoke<ShowData>('screen_data', { index, options: { hide: s.hide } }).then(setData);
      if (s.boards.length) {
        void invoke<{ boards: LiveBoard[]; connected: boolean }>('live_boards', { index, path: s.eboard, boards: s.boards }).then(setLive, () => setLive((l) => l && { ...l, connected: false }));
      } else setLive(undefined);
      // Shown only while the arbiter shares this tournament on the local network.
      void invoke<string | null>('sharing', { index })
        .then((url) => Promise.all(url ? [invoke<string>('qr_code', { text: url }), invoke<string>('qr_code', { text: `${url}register` })] : ['', '']))
        .then(([results, register]) => { setShared(results); setCheckin(register); }, () => { setShared(''); setCheckin(''); });
    };
    load();
    const refresh = setInterval(load, 2000);
    const controlled = () => setControl(loadControl());
    const stored = setInterval(controlled, 500);
    return () => { clearInterval(refresh); clearInterval(stored); };
  }, [index]);

  // Space pauses, → turns the page, F11 fills the display, Esc leaves.
  useEffect(() => {
    const keys = (e: KeyboardEvent) => {
      const c = loadControl();
      if (e.key === ' ') setControl(saveControl({ ...c, paused: !c.paused }));
      else if (e.key === 'ArrowRight') setControl(saveControl({ ...c, skip: c.skip + 1 }));
      else if (e.key === 'F11') void invoke('screen_fullscreen', { on: null });
      else if (e.key === 'Escape') void invoke('screen_fullscreen', { on: false });
      else return;
      e.preventDefault();
    };
    window.addEventListener('keydown', keys);
    return () => window.removeEventListener('keydown', keys);
  }, []);

  const promo = loadPromo(translator(language)('promoCaption'));
  useEffect(() => {
    if (promo.show && promo.link) void invoke<string>('qr_code', { text: promo.link }).then(setCode, () => setCode(''));
    else setCode('');
  }, [promo.show, promo.link]);

  if (!data) return null;
  const footer = [
    ...(shared ? [{ code: shared, caption: translator(language)('shareCaption') }] : []),
    ...(code ? [{ code, caption: promo.caption }] : []),
  ];
  return <Show {...{ data, settings, language, live, checkin, footer }} paused={control.paused} skip={control.skip} />;
}
