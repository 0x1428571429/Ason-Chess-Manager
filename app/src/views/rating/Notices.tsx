import type { Translate } from '../../lib/i18n';
import { Btn } from '../../components/ui';
import * as store from '../../lib/ratingStore';
import { National } from './National';
import { FileButton } from './Modal';
import { dayOf, failureOf } from './words';

/** What has to be said about the lists: none yet, too old, a new one, a
 *  download under way or gone wrong. */
export function Notices({ t }: { t: Translate }) {
  const { state, busy, failed, offered, said } = store.useRatings();
  const failure = failed ? failureOf(t, failed) : '';
  return (
    <div className="rating-notices">
      {busy && (
        <p className="note" role="status">
          {busy.percent === null ? t('ratingImporting') : t('ratingDownloading', busy.percent)}
          {busy.percent !== null && <Btn onClick={store.cancel}>{t('cancel')}</Btn>}
        </p>
      )}
      {!busy && failure && (
        <p className="error" role="alert">
          {failure}
          <Btn onClick={() => void store.download()}>{t('retry')}</Btn>
          <FileButton label={t('ratingChooseFile')} accept=".zip,.txt" onFile={(file) => void store.chooseFile(file)} />
        </p>
      )}
      {said && <p className="note" role="status">{t(said.key, said.n ?? '', said.date ? dayOf(t, said.date) : '')}</p>}
      {state && !state.meta.versions.length && !busy && (
        <p className="note">
          {t('ratingEmpty')}
          <Btn onClick={() => void store.download()}>{t('ratingDownloadFide')}</Btn>
          <National t={t} />
        </p>
      )}
      {offered && !busy && (
        <p className="note" role="status">
          {t('ratingNewMonth', offered)}
          <Btn variant="primary" onClick={() => void store.download()}>{t('ratingDownload')}</Btn>
          <Btn onClick={store.notNow}>{t('ratingNotNow')}</Btn>
        </p>
      )}
      {state?.stale && <p className="warning">{t('ratingStale', state.stale)}</p>}
      {state?.excess.map((e) => <p key={e.source} className="warning">{t('ratingExcess', e.count, e.oldest)}</p>)}
    </div>
  );
}
