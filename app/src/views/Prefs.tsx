import { useState } from 'react';
import { LANGUAGES, preference, setPreference, type Preference, type Translate } from '../lib/i18n';
import { Relay } from './Relay';
import { Shortcuts } from './Shortcuts';

interface Props { t: Translate; onChange: () => void }

/** The app's own settings, apart from any one tournament's. */
export function Prefs({ t, onChange }: Props) {
  const [chosen, setChosen] = useState(() => ({ language: preference('language'), materials: preference('materials'), screenLanguage: preference('screenLanguage') }));
  const rows: [Exclude<Preference, 'jumpToMissing' | 'keyHint' | 'requireCheck' | 'showChecks' | 'crossNumbers' | 'crossColours' | 'confirmOverwrite'>, 'interfaceLanguage' | 'materialsLanguage' | 'screenLanguage', 'followSystem' | 'followApp'][] = [
    ['language', 'interfaceLanguage', 'followSystem'],
    ['materials', 'materialsLanguage', 'followApp'],
    ['screenLanguage', 'screenLanguage', 'followApp'],
  ];
  return (
    <>
      <h1>{t('appSettings')}</h1>
      <h2 className="group">{t('language')}</h2>
      <section className="settings">
        {rows.map(([key, label, unset]) => (
          <label key={key}>{t(label)}
            <select value={chosen[key]} onChange={(e) => { setPreference(key, e.target.value); setChosen({ ...chosen, [key]: e.target.value }); onChange(); }}>
              <option value="">{t(unset)}</option>
              {Object.entries(LANGUAGES).map(([code, entry]) => <option key={code} value={code}>{entry.name}</option>)}
            </select>
          </label>
        ))}
      </section>
      <Shortcuts t={t} />
      {'__TAURI_INTERNALS__' in window && <Relay t={t} />}
    </>
  );
}
