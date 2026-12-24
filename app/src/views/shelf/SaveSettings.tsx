import { useEffect, useState } from 'react';
import { invoke } from '../../lib/api';
import type { Translate } from '../../lib/i18n';
import { look, type Status } from '../../lib/shelf';
import { DEFAULT_MINUTES, operator } from '../../lib/shelfState';
import { Btn } from '../../components/ui';

const DESKTOP = '__TAURI_INTERNALS__' in window;

/** Where the second copy goes, how often one is taken, and who is working. */
export function SaveSettings({ t }: { t: Translate }) {
  const [backup, setBackup] = useState<string | null>(null);
  const [path, setPath] = useState('');
  const [minutes, setMinutes] = useState(() => localStorage.getItem('snapshotMinutes') ?? String(DEFAULT_MINUTES));
  const [who, setWho] = useState(operator);
  const [error, setError] = useState('');
  const read = () => void invoke<Status | null>('save_status').then((s) => setBackup(s?.backup ?? null), () => {});
  useEffect(read, []);
  const set = (folder: string | null) => void invoke('set_backup', { folder }).then(
    () => { setError(''); setPath(''); read(); }, (reason) => setError(String(reason)));
  const note = (key: 'operator' | 'device', value: string) => {
    localStorage.setItem(key, value);
    const next = operator();
    setWho(next);
    void look({ operator: next }).catch(() => {});
  };
  return (
    <>
      <h2 className="group">{t('historyTitle')}</h2>
      <section className="settings">
        {(DESKTOP || 'showDirectoryPicker' in window) && (
          <>
            <p>{t('backupFolder')}: <span>{backup ?? '—'}</span></p>
            <p className="hint">{t('backupHint')}</p>
            {error && <p className="error" role="alert">{error}</p>}
            {DESKTOP ? (
              <form onSubmit={(e) => { e.preventDefault(); if (path.trim()) set(path.trim()); }}>
                <input aria-label={t('folderPath')} placeholder={t('folderPath')} value={path} onChange={(e) => setPath(e.target.value)} />
                <Btn type="submit">{t('save')}</Btn>
              </form>
            ) : <Btn onClick={() => set('pick')}>{t('chooseFolder')}</Btn>}
            {backup && <Btn variant="ghost" onClick={() => set(null)}>{t('stopBackup')}</Btn>}
          </>
        )}
        <label>{t('snapshotEvery')}
          <input type="number" min={1} value={minutes} onChange={(e) => { setMinutes(e.target.value); localStorage.setItem('snapshotMinutes', e.target.value); }} />
        </label>
        <label>{t('operatorName')}<input value={who.who} onChange={(e) => note('operator', e.target.value)} /></label>
        <label>{t('deviceName')}<input value={who.device} onChange={(e) => note('device', e.target.value)} /></label>
      </section>
    </>
  );
}
