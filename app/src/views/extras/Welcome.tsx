import { useEffect, useRef, useState } from 'react';
import { LANGUAGES, preference, setPreference, type Language, type Translate } from '../../lib/i18n';
import { loadBindings, PRESETS, saveBindings, withPreset, type Preset } from '../../lib/shortcuts';
import { Btn } from '../../components/ui';

/** Asked once, at the first start: what was used before, and the language. */
export function Welcome({ t, language, onLanguage, onDone }: {
  t: Translate; language: Language; onLanguage: () => void; onDone: (firstTime: boolean) => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [used, setUsed] = useState<Preset | 'other' | 'new'>('Swiss-Manager');
  useEffect(() => dialog.current?.showModal(), []);
  const start = () => {
    localStorage.setItem('welcomed', '1');
    localStorage.setItem('usedBefore', used);
    if (used in PRESETS) saveBindings(withPreset(loadBindings(), used as Preset));
    onDone(used === 'new');
  };
  const choices: [typeof used, string][] = [
    ['Swiss-Manager', 'Swiss-Manager'], ['Vega', 'Vega'], ['Tornelo', 'Tornelo'], ['other', t('wcOther')], ['new', t('wcNew')],
  ];
  return (
    <dialog ref={dialog} className="confirm" aria-label={t('wcTitle')} onCancel={(e) => { e.preventDefault(); start(); }}>
      <h2>{t('wcTitle')}</h2>
      <fieldset>
        <legend>{t('wcBefore')}</legend>
        {choices.map(([value, label]) => (
          <label key={value} style={{ display: 'block' }}>
            <input type="radio" name="usedBefore" checked={used === value} onChange={() => setUsed(value)} /> {label}
          </label>
        ))}
      </fieldset>
      <label>{t('interfaceLanguage')}{' '}
        <select value={preference('language') || language} onChange={(e) => { setPreference('language', e.target.value); onLanguage(); }}>
          {Object.entries(LANGUAGES).map(([code, entry]) => <option key={code} value={code}>{entry.name}</option>)}
        </select>
      </label>
      <div><Btn variant="primary" autoFocus onClick={start}>{t('wcStart')}</Btn></div>
    </dialog>
  );
}
