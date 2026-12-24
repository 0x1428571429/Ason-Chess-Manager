import { useState } from 'react';
import type { Key, Translate } from '../../lib/i18n';
import { listUrl, manage, setListUrl } from '../../lib/ratings';
import * as store from '../../lib/ratingStore';
import { Btn } from '../../components/ui';
import { Modal, FileButton } from './Modal';
import { National } from './National';
import { Notices } from './Notices';
import { dayOf } from './words';

/** The versions kept, where new ones come from, and which list comes first. */
export function Library({ t, onClose }: { t: Translate; onClose: () => void }) {
  const { state, busy } = store.useRatings();
  const [url, setUrl] = useState(listUrl);
  const [remind, setRemind] = useState(store.reminds);
  const [error, setError] = useState('');
  const change = (what: object) => manage(what).then(() => { setError(''); return store.reload(); }, (e) => setError(String(e)));
  const meta = state?.meta;
  return (
    <Modal label={t('ratingLibrary')} onClose={onClose}>
      <Notices t={t} />
      <label>{t('ratingUrl')} <input type="url" size={50} value={url} onChange={(e) => { setUrl(e.target.value); setListUrl(e.target.value); }} /></label>
      <div className="actions">
        <Btn disabled={!!busy} onClick={() => void store.download()}>{t('ratingDownloadFide')}</Btn>
        <Btn disabled={!!busy} onClick={() => void store.check()}>{t('ratingCheck')}</Btn>
        <FileButton label={t('ratingChooseFile')} accept=".zip,.txt" onFile={(file) => void store.chooseFile(file)} />
        <National t={t} />
      </div>
      <label><input type="checkbox" checked={remind} onChange={(e) => { setRemind(e.target.checked); store.setReminds(e.target.checked); }} /> {t('ratingRemind')}</label>
      {!!meta?.versions.length && (
        <table aria-label={t('ratingVersions')}>
          <thead><tr><th>{t('ratingListSource')}</th><th>{t('ratingMonth')}</th><th>{t('ratingDate')}</th><th>{t('ratingPeople')}</th><th>SHA-256</th><th /></tr></thead>
          <tbody>
            {[...meta.versions].reverse().map((version) => {
              const current = meta.current[version.source] === version.id;
              return (
                <tr key={version.id} data-version={version.month}>
                  <td title={version.url}>{version.source}</td><td>{version.month}</td>
                  <td>{version.date && dayOf(t, version.date)}</td>
                  <td>{version.count}{!!version.skipped && <span className="hint"> {t('ratingSkipped', version.skipped)}</span>}</td>
                  <td title={version.sha256}><code>{version.sha256.slice(0, 8)}</code></td>
                  <td>
                    {current ? <b>{t('ratingCurrent')}</b> : <Btn onClick={() => void change({ kind: 'use', id: version.id })}>{t('ratingUse')}</Btn>}
                    <span title={current ? t('versionInUse') : undefined}>
                      <Btn variant="danger-soft" disabled={current} onClick={() => void change({ kind: 'delete', id: version.id })}>{t('ratingDelete')}</Btn>
                    </span>
                    {current && <span className="hint">{t('versionInUse')}</span>}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      )}
      {(state?.sources.length ?? 0) > 1 && (
        <>
          <h3>{t('ratingOrder')}</h3>
          <ol>
            {state!.sources.map((source, i) => (
              <li key={source}>{source}
                {i > 0 && <Btn label={`${t('ratingUp')} ${source}`} onClick={() => {
                  const order = [...state!.sources];
                  [order[i - 1], order[i]] = [order[i], order[i - 1]];
                  void change({ kind: 'order', order });
                }}>↑</Btn>}
              </li>
            ))}
          </ol>
        </>
      )}
      {error && <p className="error" role="alert">{t(error as Key)}</p>}
      <div className="actions"><Btn onClick={onClose}>{t('close')}</Btn></div>
    </Modal>
  );
}
